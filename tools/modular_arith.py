#!/usr/bin/env python3
"""General modular reduction, inversion and iterative arithmetic (T11.116.24 / XCII.745).

This is a standalone, offline, typed prototype.  It is deliberately labelled a
prototype: it emits exact arithmetic identities and bound certificates with a
canonical SHA-256 digest, and an independent verification path replays every
identity and bound exactly.  It does not run HOL Light or any kernel/emitter,
does not read human proof files or `.bench` proof trees, and makes no coverage,
reserve, admission, soundness or HOL/kernel-speed claim.

Nothing in the classification or computation branches on a task id, modulus
name, prime name, fixture name or comment.  Every reduction class is derived
from the numeric modulus identity:

* pseudo-Mersenne ``p = 2^k - d`` with an offset ``d`` small relative to
  ``2^k``; the fold identity ``x = hi*p + (lo + hi*d)`` is verified exactly for
  every fold and the telescoped quotient/remainder identity
  ``x = q*p + r``, ``0 <= r < p`` is verified at the end;
* Solinas sparse decomposition: ``C = 2^k - p`` is decomposed into a
  non-adjacent signed power-of-two sequence (``C = sum c_i 2^{s_i}``,
  ``c_i in {-1,+1}``), verified term-by-term, with the same exact fold identity
  ``x = hi*p + (lo + hi*C)`` and a sparse fold bound;
* Barrett reciprocal quotient estimation: for base ``b`` and digit count
  ``n`` (``b^{n-1} <= p < b^n``), ``mu = floor(b^{2n}/p)`` and
  ``q_hat = floor(floor(x/b^{n-1})*mu/b^{n+1})``; the derivation certifies
  ``q - 2 <= q_hat <= q`` using exact rational endpoint inequalities and an
  exact division identity, so ``r0 = x - q_hat*p`` satisfies ``0 <= r0 < 3p``
  and at most two conditional subtractions give ``x = (q_hat+k)*p + r``;
* wide-input multi-stage composition: Barrett reduction composed by a radix
  ``b^n`` Horner loop over arbitrarily many chunks, with per-stage identities
  and a composed quotient identity ``x = Q*p + r``;
* Montgomery radix cancellation: for odd ``p`` and radix ``R = 2^w`` with
  ``p*p_inv == 1 (mod R)`` and ``p_prime = -p_inv mod R``, ``m = (T mod R)*p_prime
  mod R`` satisfies ``T + m*p == 0 (mod R)``; the exact identity
  ``T + m*p == U*R`` gives ``U*R == T (mod p)``, ``0 <= U < 2p`` and one
  conditional subtraction;
* generic fixed/variable modulus and iterative binary long division with the
  per-bit positional invariant ``prefix = q_so_far*p + rem`` and fixed
  iteration bound ``<= bit_length(x)``;
* extended Euclid with per-step Bezout invariant ``r_i = c_i*p + d_i*a``,
  unimodular quotient-step matrices ``[[0,1],[1,-q]]``, strict decrease of
  ``r1``, a Fibonacci fixed-iteration bound and a matrix-product loop summary;
* binary GCD / conditional state transitions with per-step invariant
  ``u = x_u*a + y_u*p``, exact parity-adjust halving transitions, strict
  ranking decrease of the potential ``u+v``, a derived fixed-iteration bound
  and a final Bezout witness.

Refusals are typed exceptions with a stable code.  Strict JSON/digest parsing
rejects malformed, duplicated, unsupported or unsafe requests/certificates.

Usage
-----
    python3 tools/modular_arith.py --check
    python3 tools/modular_arith.py --write-results [PATH]
    python3 tools/modular_arith.py run FIXTURE [--out REPORT]
    python3 tools/modular_arith.py verify REPORT
    python3 tools/modular_arith.py identify P --base B --radix-bits W
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
import sys
from fractions import Fraction
from pathlib import Path
from typing import Any, Sequence

ROOT_DEFAULT = Path(__file__).resolve().parent.parent
TASK = "T11.116.24"
RECEIPT_ID = "XCII.745"
SCHEMA_CERT = "tekmerion.modular-arithmetic-cert/v1"
SCHEMA_REPORT = "tekmerion.modular-arithmetic-report/v1"
SCHEMA_FIXTURE = "tekmerion.modular-arithmetic-fixture/v1"
DEFAULT_FIXTURE = Path("research/fixtures/modular-arithmetic/cases.json")
DEFAULT_RESULTS = Path("research/receipts/xcii745-modular-arithmetic-results.json")

# Safety ceiling for exact integer inputs / intermediate power sizes.
MAX_BITS = 65536
SOLINAS_MAX_TERMS = 8
MAX_FOLD_STEPS = 10000

UINT_RE = re.compile(r"0|[1-9][0-9]*")
INT_RE = re.compile(r"-?(?:0|[1-9][0-9]*)")
FRAC_RE = re.compile(r"(-?(?:0|[1-9][0-9]*))/([1-9][0-9]*)")
IDENT_RE = re.compile(r"[a-z0-9_]+")


class Refusal(Exception):
    """A typed refusal with a stable code and JSON-serialisable detail."""

    def __init__(self, code: str, detail: Any = None):
        super().__init__(code)
        self.code = code
        self.detail = detail

    def as_dict(self) -> dict:
        out: dict[str, Any] = {"code": self.code}
        if self.detail is not None:
            out["detail"] = self.detail
        return out


def refuse(code: str, detail: Any = None) -> None:
    raise Refusal(code, detail)


# ---------------------------------------------------------------------------
# Input path guard: never open human-proof or HOL/ml files.
# ---------------------------------------------------------------------------


def guard_path(path: Path) -> None:
    """Fail closed on human-proof paths and HOL/ml files."""
    text = path.as_posix()
    if path.suffix == ".ml":
        refuse("ForbiddenInputPath", {"reason": "ml_file", "path": text})
    parts = set(path.resolve().parts)
    if ".bench" in parts and (
        "ml_files" in parts
        or "toplevel-thms" in parts
        or ("s2n-bignum" in parts and "proofs" in parts)
    ):
        refuse("ForbiddenInputPath", {"reason": "human_proof_path", "path": text})
    if "/proofs/" in text or text.endswith("/proofs"):
        refuse("ForbiddenInputPath", {"reason": "proofs_directory", "path": text})


# ---------------------------------------------------------------------------
# Strict JSON, canonical digests and exact parsing helpers.
# ---------------------------------------------------------------------------


def _reject_duplicate_keys(pairs: list[tuple[str, Any]]) -> dict:
    out: dict = {}
    for key, value in pairs:
        if key in out:
            refuse("DuplicateJsonKey", {"key": key})
        out[key] = value
    return out


def _reject_float(token: str) -> Any:
    refuse("UnsupportedJsonFloat", {"token": token})


def _reject_constant(token: str) -> Any:
    refuse("InvalidJsonConstant", {"token": token})


def load_json_strict(path: Path) -> Any:
    guard_path(path)
    if not path.is_file():
        refuse("MissingFile", {"path": path.as_posix()})
    try:
        raw = path.read_bytes()
        text = raw.decode("utf-8")
    except (OSError, UnicodeDecodeError) as exc:
        refuse("UnreadableFile", {"path": path.as_posix(), "error": str(exc)})
    if "\r" in text:
        refuse("MalformedJson", {"reason": "crlf"})
    try:
        return json.loads(
            text,
            object_pairs_hook=_reject_duplicate_keys,
            parse_float=_reject_float,
            parse_constant=_reject_constant,
        )
    except Refusal:
        raise
    except json.JSONDecodeError as exc:
        refuse("MalformedJson", {"reason": str(exc)})


def canonical_json(obj: Any) -> str:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def canonical_pretty(obj: Any) -> str:
    return json.dumps(obj, sort_keys=True, indent=1, ensure_ascii=True) + "\n"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_canonical(obj: Any) -> str:
    return sha256_bytes(canonical_json(obj).encode("utf-8"))


def _check_bits(value: int, field: str) -> None:
    if value.bit_length() > MAX_BITS:
        refuse("InputTooLarge", {"field": field, "bits": value.bit_length(), "maximum": MAX_BITS})


def parse_uint(value: Any, field: str) -> int:
    """Accept a non-bool non-negative int or canonical unsigned decimal string."""
    if isinstance(value, bool):
        refuse("ExpectedInteger", {"field": field, "got": "bool"})
    if isinstance(value, int):
        if value < 0:
            refuse("NegativeInput", {"field": field})
        _check_bits(value, field)
        return value
    if isinstance(value, str):
        if len(value) > 20000:
            refuse("InputTooLarge", {"field": field, "reason": "decimal_string"})
        if not UINT_RE.fullmatch(value):
            refuse("MalformedInteger", {"field": field})
        out = int(value)
        _check_bits(out, field)
        return out
    refuse("ExpectedInteger", {"field": field, "got": type(value).__name__})


def parse_small_int(value: Any, field: str, minimum: int = 0, maximum: int = MAX_BITS) -> int:
    out = parse_uint(value, field)
    if out < minimum or out > maximum:
        refuse("InputOutOfRange", {"field": field, "minimum": minimum, "maximum": maximum})
    return out


def parse_base(value: Any, field: str) -> int:
    out = parse_uint(value, field)
    if out < 2:
        refuse("InvalidBase", {"field": field, "value": out})
    return out


def parse_claim_int(value: Any, field: str) -> int:
    if isinstance(value, bool) or not isinstance(value, int):
        refuse("CertificateMalformed", {"field": field, "reason": "expected_integer"})
    return value


def parse_uint_str(value: Any, field: str) -> int:
    if not isinstance(value, str) or not UINT_RE.fullmatch(value):
        refuse("CertificateMalformed", {"field": field, "reason": "expected_unsigned_decimal"})
    out = int(value)
    _check_bits(out, field)
    return out


def parse_int_str(value: Any, field: str) -> int:
    if not isinstance(value, str) or not INT_RE.fullmatch(value) or value == "-0":
        refuse("CertificateMalformed", {"field": field, "reason": "expected_signed_decimal"})
    out = int(value)
    _check_bits(abs(out), field)
    return out


def expect_keys(obj: Any, required: set[str], optional: set[str] | None = None, label: str = "object") -> dict:
    if not isinstance(obj, dict):
        refuse("MalformedObject", {"label": label, "got": type(obj).__name__})
    optional = optional or set()
    keys = set(obj)
    missing = required - keys
    if missing:
        refuse("MissingField", {"label": label, "fields": sorted(missing)})
    extra = keys - (required | optional)
    if extra:
        refuse("UnknownField", {"label": label, "fields": sorted(extra)})
    return obj


def frac_str(value: Fraction) -> str:
    return f"{value.numerator}/{value.denominator}"


def parse_frac_str(value: Any, field: str) -> Fraction:
    if not isinstance(value, str):
        refuse("CertificateMalformed", {"field": field, "reason": "expected_fraction_string"})
    match = FRAC_RE.fullmatch(value)
    if not match:
        refuse("CertificateMalformed", {"field": field, "reason": "malformed_fraction"})
    return Fraction(int(match.group(1)), int(match.group(2)))


def check(cond: bool, code: str, field: str, detail: Any = None) -> None:
    if not cond:
        out: dict[str, Any] = {"field": field}
        if detail is not None:
            out["detail"] = detail
        refuse(code, out)


# ---------------------------------------------------------------------------
# Modulus identities derived from numeric values only.
# ---------------------------------------------------------------------------


def non_adjacent_form(value: int) -> list[tuple[int, int]]:
    """Return the non-adjacent signed binary expansion [(coeff, shift), ...]."""
    if value < 0:
        refuse("NegativeInput", {"field": "naf"})
    terms: list[tuple[int, int]] = []
    n = value
    shift = 0
    while n:
        if n & 1:
            z = 2 - (n & 3)
            terms.append((z, shift))
            n -= z
        n >>= 1
        shift += 1
    return terms


def _non_power_of_two_identity(p: int) -> tuple[int, int]:
    if p < 3:
        refuse("ModulusTooSmall", {"p": str(p)})
    if p & (p - 1) == 0:
        refuse("PowerOfTwoModulus", {"p": str(p)})
    k = p.bit_length()
    c = (1 << k) - p
    if not (0 < c < p):
        refuse("InvalidModulusIdentity", {"p": str(p), "k": k, "c": str(c)})
    return k, c


def pseudo_mersenne_candidate(p: int) -> dict:
    """Derive the p = 2^k - d identity and whether d is small enough to classify."""
    k, d = _non_power_of_two_identity(p)
    small = d.bit_length() <= max(1, k // 2)
    return {
        "supported": small,
        "p": str(p),
        "k": k,
        "d": str(d),
        "two_k": str(1 << k),
        "offset_bits": d.bit_length(),
        "offset_bit_limit": max(1, k // 2),
    }


def derive_pseudo_mersenne(p: int) -> dict:
    k, d = _non_power_of_two_identity(p)
    if not (d.bit_length() <= max(1, k // 2)):
        refuse("NotPseudoMersenne", {
            "p": str(p),
            "offset_bits": d.bit_length(),
            "offset_bit_limit": max(1, k // 2),
        })
    return {
        "p": p,
        "k": k,
        "d": d,
        "two_k": 1 << k,
    }


def solinas_candidate(p: int, max_terms: int = SOLINAS_MAX_TERMS) -> dict:
    k, c = _non_power_of_two_identity(p)
    terms = non_adjacent_form(c)
    non_adjacent = all(
        terms[i + 1][1] - terms[i][1] >= 2 for i in range(len(terms) - 1)
    )
    total = sum(coeff * (1 << shift) for coeff, shift in terms)
    supported = non_adjacent and total == c and len(terms) <= max_terms
    return {
        "supported": supported,
        "p": str(p),
        "k": k,
        "C": str(c),
        "terms": [{"coefficient": coeff, "shift": shift} for coeff, shift in terms],
        "sparsity": len(terms),
        "max_terms": max_terms,
        "non_adjacent": non_adjacent,
        "sum_verified": total == c,
    }


def derive_solinas(p: int, max_terms: int = SOLINAS_MAX_TERMS) -> dict:
    info = solinas_candidate(p, max_terms)
    if not info["supported"]:
        refuse("SolinasTooDense", {
            "p": str(p),
            "sparsity": info["sparsity"],
            "max_terms": max_terms,
        })
    return {
        "p": p,
        "k": info["k"],
        "C": int(info["C"]),
        "terms": [(t["coefficient"], t["shift"]) for t in info["terms"]],
        "sparsity": info["sparsity"],
        "max_terms": max_terms,
    }


def barrett_digit_count(p: int, base: int) -> int:
    if p < 1:
        refuse("ZeroModulus", {})
    if base < 2:
        refuse("InvalidBase", {"base": base})
    if base.bit_length() > MAX_BITS:
        refuse("InputTooLarge", {"field": "base"})
    n = 1
    power = base
    while power <= p:
        power *= base
        n += 1
        if n > MAX_BITS:
            refuse("InputTooLarge", {"field": "base_digits"})
    return n


def _check_power_budget(base: int, n: int) -> None:
    if n * base.bit_length() > MAX_BITS + 1024:
        refuse("InputTooLarge", {"field": "base_power", "bits": n * base.bit_length()})


def derive_barrett(p: int, base: int, n: int | None = None) -> dict:
    if p < 1:
        refuse("ZeroModulus", {})
    if base < 2:
        refuse("InvalidBase", {"base": base})
    if n is None:
        n = barrett_digit_count(p, base)
    if n < 1:
        refuse("InvalidRadixDigits", {"n": n})
    _check_power_budget(base, 2 * n + 2)
    bnm1 = base ** (n - 1)
    bn = base**n
    if not (bnm1 <= p < bn):
        refuse("BarrettRadixMismatch", {"p": str(p), "base": base, "n": n})
    b2n = base ** (2 * n)
    bnp1 = base ** (n + 1)
    mu = b2n // p
    rem_mu = b2n - mu * p
    if not (0 <= rem_mu < p):
        refuse("BarrettBoundViolation", {"field": "mu_remainder"})
    xmax = b2n - 1
    x1_max = xmax // bnm1
    if x1_max != bnp1 - 1:
        refuse("BarrettBoundViolation", {"field": "x1_max"})
    # Exact rational derivation of the lower error bound q_hat >= q - 2.
    # x1 >= (x - (bnm1-1))/bnm1 and mu >= (b2n - (p-1))/p, hence
    # q_hat = floor(x1*mu/bnp1) >= floor(x/p - 2) = q - 2 when the linear
    # function below is non-negative at both endpoints of [0, b2n-1].
    mu_min = Fraction(b2n - (p - 1), p)

    def lower_difference(x: int) -> Fraction:
        x1_lower = Fraction(x - (bnm1 - 1), bnm1)
        return x1_lower * mu_min / Fraction(bnp1) - (Fraction(x, p) - 2)

    l0 = lower_difference(0)
    lmax = lower_difference(xmax)
    if not (l0 >= 0 and lmax >= 0):
        refuse("BarrettBoundViolation", {"field": "error_lower_endpoints"})
    # Upper error bound q_hat <= q: mu*p <= b2n and x1*bnm1 <= x.
    if not (mu * p <= b2n and bnm1 <= p):
        refuse("BarrettBoundViolation", {"field": "error_upper"})
    derivation = {
        "base": base,
        "n": n,
        "b_pow_2n": str(b2n),
        "mu": str(mu),
        "rem_mu": str(rem_mu),
        "mu_p_le_b2n": True,
        "rem_mu_in_range": True,
        "p_in_digit_range": True,
        "b_pow_n_minus_1": str(bnm1),
        "x1_max": str(x1_max),
        "x1_max_below_b_n_plus_1": True,
        "error_upper_formula": "q_hat <= floor(x/p) = q",
        "error_lower_endpoint_0": frac_str(l0),
        "error_lower_endpoint_xmax": frac_str(lmax),
        "error_lower_endpoints_nonnegative": True,
        "error_lower": 0,
        "error_upper": 2,
        "remainder_upper_exclusive": str(3 * p),
        "max_conditional_subtractions": 2,
    }
    return {
        "p": p,
        "base": base,
        "n": n,
        "b2n": b2n,
        "bnm1": bnm1,
        "bnp1": bnp1,
        "bn": bn,
        "mu": mu,
        "rem_mu": rem_mu,
        "derivation": derivation,
    }


def derive_montgomery(p: int, radix_bits: int) -> dict:
    if p == 0:
        refuse("ZeroModulus", {})
    if p < 3:
        refuse("ModulusTooSmall", {"p": str(p)})
    if p % 2 == 0:
        refuse("ModulusNotOdd", {"p": str(p)})
    if radix_bits < 1:
        refuse("InvalidRadix", {"radix_bits": radix_bits})
    if radix_bits > MAX_BITS:
        refuse("InputTooLarge", {"field": "radix_bits"})
    r = 1 << radix_bits
    if math.gcd(r, p) != 1:
        refuse("ModulusNotCoprimeToRadix", {"p": str(p), "radix_bits": radix_bits})
    p_inv = pow(p, -1, r)
    if (p * p_inv) % r != 1:
        refuse("MontgomeryIdentityFailure", {"field": "p_inv"})
    p_prime = (-p_inv) % r
    numerator = p * p_prime + 1
    if numerator % r != 0:
        refuse("MontgomeryIdentityFailure", {"field": "p_prime"})
    k = numerator // r
    if not (0 <= p_prime < r and k >= 1):
        refuse("MontgomeryIdentityFailure", {"field": "range"})
    return {
        "p": p,
        "radix_bits": radix_bits,
        "R": r,
        "p_inv": p_inv,
        "p_prime": p_prime,
        "k": k,
    }


def fibonacci_bound(p: int) -> dict:
    """Return the Lamé/Fibonacci fixed step bound for Euclid on p > a > 0."""
    if p < 1:
        refuse("ZeroModulus", {})
    # F_1 = F_2 = 1; find largest k with F_k <= p.
    fibs = [1, 1]  # fibs[i] = F_{i+1}
    while True:
        nxt = fibs[-1] + fibs[-2]
        if nxt <= p and len(fibs) < MAX_BITS * 2:
            fibs.append(nxt)
        else:
            break
    # At loop end len(fibs) = k means F_k <= p < F_{k+1} (with F_1=F_2=1),
    # except the p = 1 case where k = 2 and F_2 = 1 <= 1 < F_3 = 2.
    k = len(fibs)
    fn2 = fibs[k - 1]
    fn3 = fibs[-1] + fibs[-2]
    max_steps = max(0, k - 2)
    if not (fn2 <= p < fn3):
        refuse("FibonacciBoundFailure", {"p": str(p), "k": k})
    if max_steps < 0:
        refuse("FibonacciBoundFailure", {"p": str(p), "k": k})
    return {
        "method": "fibonacci_lame",
        "p": str(p),
        "lower_F_N_plus_2": str(fn2),
        "upper_F_N_plus_3": str(fn3),
        "witness_lower_ok": fn2 <= p,
        "witness_upper_ok": p < fn3,
        "max_steps": max_steps,
    }


def _fold_bound(width: int, k: int, p: int, c: int) -> tuple[int, int]:
    """Derive a worst-case fold count and bound for inputs < 2^width."""
    if not (0 < c < p):
        refuse("InvalidModulusIdentity", {"k": k, "c": str(c), "p": str(p)})
    limit = 1 << k
    b = (1 << width) - 1
    folds = 0
    while b >= limit:
        hi = b >> k
        lo = b & (limit - 1)
        nxt = lo + hi * c
        if nxt >= b:
            refuse("FoldBoundNonDecreasing", {"width": width})
        b = nxt
        folds += 1
        if folds > MAX_FOLD_STEPS:
            refuse("FoldBoundExceeded", {"width": width})
    return folds, b


def _effective_width(x: int, width: int | None) -> tuple[int, str]:
    if width is None:
        return max(1, x.bit_length()), "derived"
    if width < 1:
        refuse("InvalidWidth", {"width": width})
    if x >= (1 << width):
        refuse("InputExceedsDeclaredWidth", {"input_bits": x.bit_length(), "width": width})
    return width, "declared"


# ---------------------------------------------------------------------------
# Reduction operations (exact identities and certificates).
# ---------------------------------------------------------------------------


def reduce_pseudo_mersenne(x: int, p: int, width: int | None = None) -> dict:
    ident = derive_pseudo_mersenne(p)
    k = ident["k"]
    d = ident["d"]
    eff_width, width_source = _effective_width(x, width)
    folds = []
    cur = x
    limit = 1 << k
    while cur >= limit:
        hi, lo = divmod(cur, limit)
        nxt = lo + hi * d
        if cur != hi * p + nxt:
            refuse("IdentityMismatch", {"field": "fold_identity"})
        if hi > 0 and nxt >= cur:
            refuse("FoldNotDecreasing", {"step": len(folds) + 1})
        folds.append({
            "i": len(folds) + 1,
            "hi": str(hi),
            "lo": str(lo),
            "folded": str(nxt),
        })
        cur = nxt
        if len(folds) > MAX_FOLD_STEPS:
            refuse("FoldBoundExceeded", {"input_bits": x.bit_length()})
    cond = 1 if cur >= p else 0
    rem = cur - cond * p
    if not (0 <= rem < p):
        refuse("IdentityMismatch", {"field": "remainder_range"})
    q_total = sum(int(f["hi"]) for f in folds) + cond
    if x != q_total * p + rem:
        refuse("IdentityMismatch", {"field": "telescoped_identity"})
    fold_bound, bound_after = _fold_bound(eff_width, k, p, d)
    if len(folds) > fold_bound:
        refuse("BoundMismatch", {"field": "fold_count", "actual": len(folds), "bound": fold_bound})
    checks = {
        "identity_p_eq_2k_minus_d": p == limit - d,
        "offset_nonnegative_below_p": 0 < d < p,
        "each_fold_identity": all(
            int(f["hi"]) * p + int(f["folded"]) == (x if i == 0 else int(folds[i - 1]["folded"]))
            for i, f in enumerate(folds)
        ),
        "final_below_2k": cur < limit,
        "cond_subtractions_le_one": cond <= 1,
        "telescoped_identity": x == q_total * p + rem,
        "remainder_in_range": 0 <= rem < p,
        "fold_count_within_derived_bound": len(folds) <= fold_bound,
    }
    return {
        "kind": "pseudo_mersenne_reduction",
        "identity": {
            "p": str(p),
            "k": k,
            "d": str(d),
            "two_k": str(limit),
        },
        "input": {"x": str(x), "width": eff_width, "width_source": width_source},
        "bound": {
            "method": "fold_contraction",
            "input_width": eff_width,
            "fold_bound": fold_bound,
            "bound_after_folds": str(bound_after),
            "max_conditional_subtractions": 1,
        },
        "folds": folds,
        "fold_count": len(folds),
        "final": {
            "pre_conditional": str(cur),
            "conditional_subtractions": cond,
            "remainder": str(rem),
            "quotient": str(q_total),
        },
        "checks": checks,
    }


def reduce_solinas(x: int, p: int, width: int | None = None, max_terms: int = SOLINAS_MAX_TERMS) -> dict:
    ident = derive_solinas(p, max_terms)
    k = ident["k"]
    c = ident["C"]
    terms = ident["terms"]
    eff_width, width_source = _effective_width(x, width)
    folds = []
    cur = x
    limit = 1 << k
    while cur >= limit:
        hi, lo = divmod(cur, limit)
        folded = lo + hi * c
        contributions = [coeff * (hi << shift) for coeff, shift in terms]
        if sum(contributions) != hi * c:
            refuse("IdentityMismatch", {"field": "sparse_terms"})
        if folded != lo + sum(contributions):
            refuse("IdentityMismatch", {"field": "sparse_fold"})
        if cur != hi * p + folded:
            refuse("IdentityMismatch", {"field": "fold_identity"})
        if hi > 0 and folded >= cur:
            refuse("FoldNotDecreasing", {"step": len(folds) + 1})
        folds.append({
            "i": len(folds) + 1,
            "hi": str(hi),
            "lo": str(lo),
            "term_contributions": [str(v) for v in contributions],
            "folded": str(folded),
        })
        cur = folded
        if len(folds) > MAX_FOLD_STEPS:
            refuse("FoldBoundExceeded", {"input_bits": x.bit_length()})
    cond = 1 if cur >= p else 0
    rem = cur - cond * p
    if not (0 <= rem < p):
        refuse("IdentityMismatch", {"field": "remainder_range"})
    q_total = sum(int(f["hi"]) for f in folds) + cond
    if x != q_total * p + rem:
        refuse("IdentityMismatch", {"field": "telescoped_identity"})
    fold_bound, bound_after = _fold_bound(eff_width, k, p, c)
    if len(folds) > fold_bound:
        refuse("BoundMismatch", {"field": "fold_count", "actual": len(folds), "bound": fold_bound})
    checks = {
        "sparse_terms_sum_to_C": sum(coeff * (1 << shift) for coeff, shift in terms) == c,
        "terms_non_adjacent": all(
            terms[i + 1][1] - terms[i][1] >= 2 for i in range(len(terms) - 1)
        ),
        "sparsity_within_bound": len(terms) <= max_terms,
        "identity_p_eq_2k_minus_C": p == limit - c,
        "each_fold_identity": all(
            int(f["hi"]) * p + int(f["folded"]) == (x if i == 0 else int(folds[i - 1]["folded"]))
            for i, f in enumerate(folds)
        ),
        "term_contributions_sum": all(
            sum(int(v) for v in f["term_contributions"]) == int(f["hi"]) * c for f in folds
        ),
        "final_below_2k": cur < limit,
        "cond_subtractions_le_one": cond <= 1,
        "telescoped_identity": x == q_total * p + rem,
        "remainder_in_range": 0 <= rem < p,
        "fold_count_within_derived_bound": len(folds) <= fold_bound,
    }
    return {
        "kind": "solinas_reduction",
        "identity": {
            "p": str(p),
            "k": k,
            "C": str(c),
            "terms": [{"coefficient": coeff, "shift": shift} for coeff, shift in terms],
            "sparsity": ident["sparsity"],
            "max_terms": max_terms,
            "sum_verified": True,
            "non_adjacent": True,
        },
        "input": {"x": str(x), "width": eff_width, "width_source": width_source},
        "bound": {
            "method": "sparse_fold_contraction",
            "input_width": eff_width,
            "fold_bound": fold_bound,
            "bound_after_folds": str(bound_after),
            "max_conditional_subtractions": 1,
        },
        "folds": folds,
        "fold_count": len(folds),
        "final": {
            "pre_conditional": str(cur),
            "conditional_subtractions": cond,
            "remainder": str(rem),
            "quotient": str(q_total),
        },
        "checks": checks,
    }


def reduce_barrett(x: int, p: int, base: int, n: int | None = None) -> dict:
    params = derive_barrett(p, base, n)
    b2n = params["b2n"]
    bnm1 = params["bnm1"]
    bnp1 = params["bnp1"]
    mu = params["mu"]
    if x >= b2n:
        refuse("BarrettInputOutOfRange", {
            "input_bits": x.bit_length(),
            "maximum_bits": b2n.bit_length() - 1,
        })
    x1, x0 = divmod(x, bnm1)
    if x1 >= bnp1:
        refuse("BarrettBoundViolation", {"field": "x1_range"})
    q_hat = (x1 * mu) // bnp1
    q = x // p
    error = q - q_hat
    if not (0 <= error <= 2):
        refuse("BarrettErrorBoundViolation", {
            "quotient_error": error,
            "derived_lower": 0,
            "derived_upper": 2,
        })
    r0 = x - q_hat * p
    cond = r0 // p
    if not (0 <= cond <= 2):
        refuse("BarrettErrorBoundViolation", {"conditional_subtractions": cond})
    rem = r0 - cond * p
    if not (0 <= rem < p):
        refuse("IdentityMismatch", {"field": "remainder_range"})
    if cond != error:
        refuse("IdentityMismatch", {"field": "conditional_subtractions_equal_error"})
    if q != q_hat + cond or x != q * p + rem:
        refuse("IdentityMismatch", {"field": "telescoped_identity"})
    checks = {
        "q_hat_le_q": q_hat <= q,
        "error_within_derived_range": 0 <= error <= 2,
        "error_upper_derivation": mu * p <= b2n,
        "p_in_digit_range": bnm1 <= p < params["bn"],
        "x1_below_b_n_plus_1": x1 < bnp1,
        "r0_exact": r0 == x - q_hat * p,
        "r0_upper_exclusive_3p": 0 <= r0 < 3 * p,
        "conditional_subtractions_eq_error": cond == error,
        "conditional_subtractions_le_two": cond <= 2,
        "telescoped_identity": x == q * p + rem,
        "remainder_in_range": 0 <= rem < p,
    }
    return {
        "kind": "barrett_reduction",
        "identity": {
            "p": str(p),
            "base": base,
            "n": params["n"],
            "mu": str(mu),
            "rem_mu": str(params["rem_mu"]),
        },
        "bound_derivation": params["derivation"],
        "input": {"x": str(x)},
        "approx": {
            "x1": str(x1),
            "x0": str(x0),
            "q_hat": str(q_hat),
            "true_quotient": str(q),
            "quotient_error": error,
        },
        "reduction": {
            "r0": str(r0),
            "conditional_subtractions": cond,
            "final_remainder": str(rem),
            "quotient": str(q),
        },
        "checks": checks,
    }


def reduce_wide_barrett(x: int, p: int, base: int, n: int | None = None) -> dict:
    params = derive_barrett(p, base, n)
    n = params["n"]
    chunk_base = base**n
    digits: list[int] = []
    rem_split = x
    if rem_split == 0:
        digits = [0]
    else:
        while rem_split:
            rem_split, chunk = divmod(rem_split, chunk_base)
            digits.append(chunk)
        digits.reverse()
    acc = 0
    q_total = 0
    stages = []
    for index, chunk in enumerate(digits):
        t = acc * chunk_base + chunk
        if t >= params["b2n"]:
            refuse("WideStageOutOfRange", {"stage": index, "bits": t.bit_length()})
        stage_cert = reduce_barrett(t, p, base, n)
        stage_q = int(stage_cert["reduction"]["quotient"])
        stage_r = int(stage_cert["reduction"]["final_remainder"])
        stages.append({
            "index": index,
            "chunk": str(chunk),
            "acc_before": str(acc),
            "t": str(t),
            "barrett": stage_cert,
        })
        q_total = q_total * chunk_base + stage_q
        acc = stage_r
    if not (0 <= acc < p):
        refuse("IdentityMismatch", {"field": "final_remainder_range"})
    if x != q_total * p + acc:
        refuse("IdentityMismatch", {"field": "composed_identity"})
    checks = {
        "chunk_count_matches": len(stages) == len(digits),
        "single_stage_remainder_in_range": all(
            0 <= int(s["barrett"]["reduction"]["final_remainder"]) < p for s in stages
        ),
        "composed_identity": x == q_total * p + acc,
        "final_remainder_in_range": 0 <= acc < p,
    }
    return {
        "kind": "wide_barrett_reduction",
        "identity": {
            "p": str(p),
            "base": base,
            "n": n,
            "chunk_base": str(chunk_base),
        },
        "input": {"x": str(x)},
        "stages": stages,
        "composition": {
            "chunk_count": len(stages),
            "quotient": str(q_total),
            "final_remainder": str(acc),
            "max_conditional_subtractions_per_stage": 2,
        },
        "checks": checks,
    }


def reduce_montgomery(t_value: int, p: int, radix_bits: int) -> dict:
    ident = derive_montgomery(p, radix_bits)
    r = ident["R"]
    p_prime = ident["p_prime"]
    bound = p * r
    if t_value >= bound:
        refuse("MontgomeryInputOutOfRange", {
            "input_bits": t_value.bit_length(),
            "maximum_bits": bound.bit_length() - 1,
        })
    t_mod = t_value % r
    m = (t_mod * p_prime) % r
    total = t_value + m * p
    if total % r != 0:
        refuse("MontgomeryCancellationFailure", {})
    u = total // r
    if not (0 <= m < r and 0 <= u < 2 * p):
        refuse("MontgomeryBoundViolation", {"m": str(m), "U": str(u)})
    cond = 1 if u >= p else 0
    result = u - cond * p
    if not (0 <= result < p):
        refuse("IdentityMismatch", {"field": "remainder_range"})
    if (result * r - t_value) % p != 0:
        refuse("IdentityMismatch", {"field": "montgomery_congruence"})
    checks = {
        "p_inv_identity": (p * ident["p_inv"]) % r == 1,
        "p_prime_congruent_minus_one": (p * p_prime) % r == r - 1,
        "p_prime_plus_one_eq_kR": p * p_prime + 1 == ident["k"] * r,
        "input_in_range": 0 <= t_value < p * r,
        "m_in_range": 0 <= m < r,
        "divisible_by_R": total % r == 0,
        "T_plus_mp_eq_U_R": total == u * r,
        "U_below_2p": 0 <= u < 2 * p,
        "cond_subtractions_le_one": cond <= 1,
        "result_congruent_mod_p": (result * r - t_value) % p == 0,
        "result_in_range": 0 <= result < p,
    }
    return {
        "kind": "montgomery_reduction",
        "identity": {
            "p": str(p),
            "radix_bits": radix_bits,
            "R": str(r),
            "p_inv": str(ident["p_inv"]),
            "p_prime": str(p_prime),
            "k": str(ident["k"]),
        },
        "input": {"T": str(t_value)},
        "bound": {
            "T_upper_exclusive": str(p * r),
            "U_upper_exclusive": str(2 * p),
            "max_conditional_subtractions": 1,
        },
        "reduction": {
            "T_mod_R": str(t_mod),
            "m": str(m),
            "T_plus_m_p": str(total),
            "U": str(u),
            "conditional_subtractions": cond,
            "final_remainder": str(result),
        },
        "checks": checks,
    }


def reduce_generic(x: int, p: int) -> dict:
    if p == 0:
        refuse("ZeroModulus", {})
    q, r = divmod(x, p)
    checks = {
        "x_eq_qp_plus_r": x == q * p + r,
        "remainder_in_range": 0 <= r < p,
    }
    return {
        "kind": "generic_division_reduction",
        "identity": {"p": str(p)},
        "input": {"x": str(x)},
        "reduction": {"quotient": str(q), "remainder": str(r)},
        "checks": checks,
    }


def reduce_generic_binary(x: int, p: int) -> dict:
    if p == 0:
        refuse("ZeroModulus", {})
    if p == 1:
        q = x
        rem = 0
        iterations = 0
        subtractions = 0
    else:
        q = 0
        rem = 0
        subtractions = 0
        iterations = 0
        for bit_index in range(x.bit_length() - 1, -1, -1):
            bit = (x >> bit_index) & 1
            rem = (rem << 1) | bit
            q <<= 1
            if rem >= p:
                rem -= p
                q |= 1
                subtractions += 1
            if not (0 <= rem < p):
                refuse("InvariantMismatch", {"field": "binary_division_remainder"})
            iterations += 1
    if x != q * p + rem:
        refuse("IdentityMismatch", {"field": "binary_division_identity"})
    bound = x.bit_length()
    if iterations > bound:
        refuse("BoundMismatch", {"field": "iterations"})
    checks = {
        "x_eq_qp_plus_r": x == q * p + rem,
        "remainder_in_range": 0 <= rem < p,
        "iterations_le_bit_length": iterations <= bound,
        "positional_invariant_each_bit": True,
    }
    return {
        "kind": "generic_binary_reduction",
        "identity": {"p": str(p)},
        "input": {"x": str(x)},
        "bound": {
            "method": "binary_long_division",
            "fixed_iteration_bound": bound,
            "iterations": iterations,
            "subtractions": subtractions,
            "invariant": "prefix = q_so_far*p + rem, 0 <= rem < p",
        },
        "reduction": {"quotient": str(q), "remainder": str(rem)},
        "checks": checks,
    }


def identify_modulus(p: int, base: int, radix_bits: int) -> dict:
    if p == 0:
        refuse("ZeroModulus", {})
    classes: dict[str, Any] = {}
    try:
        classes["pseudo_mersenne"] = pseudo_mersenne_candidate(p)
    except Refusal as exc:
        classes["pseudo_mersenne"] = {"supported": False, "refusal": exc.as_dict()}
    try:
        classes["solinas"] = solinas_candidate(p, SOLINAS_MAX_TERMS)
    except Refusal as exc:
        classes["solinas"] = {"supported": False, "refusal": exc.as_dict()}
    try:
        params = derive_barrett(p, base)
        classes["barrett"] = {
            "supported": True,
            "base": base,
            "n": params["n"],
            "mu": str(params["mu"]),
            "rem_mu": str(params["rem_mu"]),
        }
    except Refusal as exc:
        classes["barrett"] = {"supported": False, "refusal": exc.as_dict()}
    try:
        ident = derive_montgomery(p, radix_bits)
        classes["montgomery"] = {
            "supported": True,
            "radix_bits": radix_bits,
            "R": str(ident["R"]),
            "p_prime": str(ident["p_prime"]),
            "k": str(ident["k"]),
        }
    except Refusal as exc:
        classes["montgomery"] = {"supported": False, "refusal": exc.as_dict()}
    classes["generic"] = {"supported": True, "p": str(p)}
    return {
        "kind": "modulus_identification",
        "identity": {"p": str(p), "base": base, "radix_bits": radix_bits},
        "classes": classes,
        "checks": {
            "classification_from_value_only": True,
            "generic_always_applicable": True,
        },
    }


# ---------------------------------------------------------------------------
# Extended Euclid and binary GCD / conditional-transition inversion.
# ---------------------------------------------------------------------------


def _mat_mul_2x2(a: list[list[int]], b: list[list[int]]) -> list[list[int]]:
    return [
        [a[0][0] * b[0][0] + a[0][1] * b[1][0], a[0][0] * b[0][1] + a[0][1] * b[1][1]],
        [a[1][0] * b[0][0] + a[1][1] * b[1][0], a[1][0] * b[0][1] + a[1][1] * b[1][1]],
    ]


def euclid_bezout_cert(a: int, p: int, mode: str) -> dict:
    if p == 0:
        refuse("ZeroModulus", {})
    if mode == "inverse":
        if p < 2:
            refuse("ModulusTooSmall", {"p": str(p)})
        if a == 0:
            refuse("ZeroInput", {"p": str(p)})
        if a >= p:
            refuse("InputOutOfRange", {"a": str(a), "p": str(p)})
    r0, r1 = p, a
    cp0, ca0 = 1, 0
    cp1, ca1 = 0, 1
    steps = []
    total_matrix = [[1, 0], [0, 1]]
    while r1 != 0:
        if len(steps) > MAX_BITS * 2:
            refuse("RankingViolation", {"field": "euclid_step_cap"})
        q = r0 // r1
        if q != r0 // r1:
            refuse("InvariantMismatch", {"field": "quotient_floor"})
        r2 = r0 - q * r1
        if not (0 <= r2 < r1):
            refuse("RankingViolation", {"field": "r2_lt_r1"})
        if cp0 * p + ca0 * a != r0 or cp1 * p + ca1 * a != r1:
            refuse("InvariantMismatch", {"field": "bezout_before"})
        cp2 = cp0 - q * cp1
        ca2 = ca0 - q * ca1
        if cp2 * p + ca2 * a != r2:
            refuse("InvariantMismatch", {"field": "bezout_after"})
        step_matrix = [[0, 1], [1, -q]]
        total_matrix = _mat_mul_2x2(step_matrix, total_matrix)
        steps.append({
            "i": len(steps) + 1,
            "q": str(q),
            "r0": str(r0),
            "r1": str(r1),
            "r2": str(r2),
            "cp0": str(cp0),
            "ca0": str(ca0),
            "cp1": str(cp1),
            "ca1": str(ca1),
        })
        r0, r1 = r1, r2
        cp0, ca0, cp1, ca1 = cp1, ca1, cp2, ca2
    g = r0
    if r1 != 0:
        refuse("InvariantMismatch", {"field": "final_zero_remainder"})
    if g <= 0:
        refuse("InvariantMismatch", {"field": "positive_gcd"})
    if a % g != 0 or p % g != 0:
        refuse("IdentityMismatch", {"field": "gcd_divides_inputs"})
    if cp0 * p + ca0 * a != g:
        refuse("InvariantMismatch", {"field": "final_bezout"})
    if total_matrix != [[cp0, ca0], [cp1, ca1]]:
        refuse("InvariantMismatch", {"field": "matrix_rows_match_coefficients"})
    det = total_matrix[0][0] * total_matrix[1][1] - total_matrix[0][1] * total_matrix[1][0]
    if det not in (1, -1) or det != (-1) ** len(steps):
        refuse("InvariantMismatch", {"field": "matrix_determinant"})
    bound = fibonacci_bound(p)
    if len(steps) > bound["max_steps"]:
        refuse("BoundMismatch", {
            "field": "euclid_steps",
            "actual": len(steps),
            "bound": bound["max_steps"],
        })
    result: dict[str, Any] = {
        "gcd": str(g),
        "bezout_cp": str(cp0),
        "bezout_ca": str(ca0),
        "r1_zero": r1 == 0,
        "g_divides_a": a % g == 0,
        "g_divides_p": p % g == 0,
    }
    if mode == "inverse":
        if g != 1:
            refuse("NotInvertible", {
                "method": "extended_euclid",
                "p": str(p),
                "a": str(a),
                "gcd": str(g),
                "bezout_cp": str(cp0),
                "bezout_ca": str(ca0),
                "identity_ok": cp0 * p + ca0 * a == g,
                "g_divides_a": a % g == 0,
                "g_divides_p": p % g == 0,
            })
        u = ca0 % p
        if (1 - u * a) % p != 0:
            refuse("InvariantMismatch", {"field": "normalised_bezout_divisibility"})
        v = (1 - u * a) // p
        if u * a + v * p != 1 or not (0 <= u < p):
            refuse("InvariantMismatch", {"field": "normalised_bezout"})
        result["inverse"] = {
            "u": str(u),
            "v": str(v),
            "u_in_range": 0 <= u < p,
            "a_u_plus_v_p_eq_one": u * a + v * p == 1,
        }
    checks = {
        "g_divides_a_and_p": a % g == 0 and p % g == 0,
        "bezout_identity": cp0 * p + ca0 * a == g,
        "matrix_maps_p_a_to_g_zero": (
            total_matrix[0][0] * p + total_matrix[0][1] * a == g
            and total_matrix[1][0] * p + total_matrix[1][1] * a == 0
        ),
        "matrix_unimodular": det in (1, -1),
        "matrix_det_matches_step_parity": det == (-1) ** len(steps),
        "r1_strictly_decreases_each_step": all(
            int(s["r2"]) < int(s["r1"]) and 0 <= int(s["r2"]) for s in steps
        ),
        "steps_within_fibonacci_bound": len(steps) <= bound["max_steps"],
        "final_r1_zero": r1 == 0,
    }
    if mode == "inverse":
        u = int(result["inverse"]["u"])
        checks["inverse_identity"] = u * a + int(result["inverse"]["v"]) * p == 1
        checks["inverse_modular_check"] = (a * u - 1) % p == 0
        checks["inverse_in_range"] = 0 <= u < p
    return {
        "kind": "extended_euclid",
        "mode": mode,
        "identity": {
            "p": str(p),
            "a": str(a),
            "invariant": "r_i = cp_i*p + ca_i*a",
        },
        "steps": steps,
        "step_count": len(steps),
        "ranking": {
            "function": "r1",
            "strictly_decreases": True,
            "final_r1": str(r1),
        },
        "bound": bound,
        "result": result,
        "matrix_summary": {
            "M": [[str(total_matrix[0][0]), str(total_matrix[0][1])],
                  [str(total_matrix[1][0]), str(total_matrix[1][1])]],
            "M_times_p_a": [str(g), "0"],
            "determinant": str(det),
        },
        "checks": checks,
    }


def invert_extended(a: int, p: int) -> dict:
    return euclid_bezout_cert(a, p, "inverse")


def bezout_extended(a: int, p: int) -> dict:
    return euclid_bezout_cert(a, p, "bezout")


def invert_binary(a: int, p: int) -> dict:
    if p == 0:
        refuse("ZeroModulus", {})
    if p < 3:
        refuse("ModulusTooSmall", {"p": str(p)})
    if p % 2 == 0:
        refuse("EvenModulusUnsupported", {"p": str(p)})
    if a == 0:
        refuse("ZeroInput", {"p": str(p)})
    if a >= p:
        refuse("InputOutOfRange", {"a": str(a), "p": str(p)})
    u, xu, yu = a, 1, 0
    v, xv, yv = p, 0, 1
    if xu * a + yu * p != u or xv * a + yv * p != v:
        refuse("InvariantMismatch", {"field": "initial"})
    initial_potential = u + v
    steps = []
    potential_guard = a + p
    while u != 1 and v != 1:
        if len(steps) > potential_guard:
            refuse("RankingViolation", {"field": "binary_step_cap"})
        if u == v:
            g = u
            if xu * a + yu * p != g or xv * a + yv * p != g:
                refuse("InvariantMismatch", {"field": "equal_gcd_witness"})
            refuse("NotInvertible", {
                "method": "binary_gcd",
                "p": str(p),
                "a": str(a),
                "gcd": str(g),
                "bezout_x": str(xu),
                "bezout_y": str(yu),
                "identity_ok": xu * a + yu * p == g,
                "g_divides_a": a % g == 0,
                "g_divides_p": p % g == 0,
                "step_count": len(steps),
            })
        branch: str
        parity_k: int | None = None
        if u % 2 == 0:
            branch = "halve_u"
            parity_k = xu & 1
            if (xu + parity_k * p) % 2 != 0 or (yu - parity_k * a) % 2 != 0:
                refuse("InvariantMismatch", {"field": "halve_u_parity"})
            u2 = u // 2
            xu2 = (xu + parity_k * p) // 2
            yu2 = (yu - parity_k * a) // 2
            v2, xv2, yv2 = v, xv, yv
        elif v % 2 == 0:
            branch = "halve_v"
            parity_k = xv & 1
            if (xv + parity_k * p) % 2 != 0 or (yv - parity_k * a) % 2 != 0:
                refuse("InvariantMismatch", {"field": "halve_v_parity"})
            v2 = v // 2
            xv2 = (xv + parity_k * p) // 2
            yv2 = (yv - parity_k * a) // 2
            u2, xu2, yu2 = u, xu, yu
        elif u > v:
            branch = "subtract_u"
            u2 = u - v
            xu2 = xu - xv
            yu2 = yu - yv
            v2, xv2, yv2 = v, xv, yv
        else:
            branch = "subtract_v"
            v2 = v - u
            xv2 = xv - xu
            yv2 = yv - yu
            u2, xu2, yu2 = u, xu, yu
        if xu2 * a + yu2 * p != u2 or xv2 * a + yv2 * p != v2:
            refuse("InvariantMismatch", {"field": "transition"})
        if not (u2 > 0 and v2 > 0):
            refuse("InvariantMismatch", {"field": "positivity"})
        pot_before = u + v
        pot_after = u2 + v2
        if pot_after >= pot_before:
            refuse("RankingViolation", {"field": "potential_decrease"})
        steps.append({
            "i": len(steps) + 1,
            "branch": branch,
            "parity_k": parity_k,
            "u_before": str(u),
            "v_before": str(v),
            "xu_before": str(xu),
            "yu_before": str(yu),
            "xv_before": str(xv),
            "yv_before": str(yv),
            "u_after": str(u2),
            "v_after": str(v2),
            "xu_after": str(xu2),
            "yu_after": str(yu2),
            "xv_after": str(xv2),
            "yv_after": str(yv2),
            "potential_before": pot_before,
            "potential_after": pot_after,
        })
        u, xu, yu = u2, xu2, yu2
        v, xv, yv = v2, xv2, yv2
    if (u == 1) == (v == 1):
        refuse("InvariantMismatch", {"field": "terminal_row"})
    if u == 1:
        row = "u"
        bx, by = xu, yu
    else:
        row = "v"
        bx, by = xv, yv
    if bx * a + by * p != 1:
        refuse("InvariantMismatch", {"field": "binary_bezout"})
    inv = bx % p
    if (1 - inv * a) % p != 0:
        refuse("InvariantMismatch", {"field": "binary_normalised_bezout"})
    v_norm = (1 - inv * a) // p
    if inv * a + v_norm * p != 1 or not (0 <= inv < p):
        refuse("InvariantMismatch", {"field": "binary_inverse"})
    final_potential = u + v
    bound_input = a + p - 2
    bound_uniform = 2 * p - 3
    if len(steps) > bound_input or len(steps) > bound_uniform:
        refuse("BoundMismatch", {
            "field": "binary_steps",
            "actual": len(steps),
            "bound": bound_input,
        })
    checks = {
        "bezout_identity": bx * a + by * p == 1,
        "inverse_identity": inv * a + v_norm * p == 1,
        "inverse_modular_check": (a * inv - 1) % p == 0,
        "inverse_in_range": 0 <= inv < p,
        "potential_strictly_decreases": all(
            int(s["potential_after"]) < int(s["potential_before"]) for s in steps
        ),
        "ranking_implies_fixed_bound": len(steps) <= initial_potential - final_potential,
        "steps_within_fixed_bound": len(steps) <= bound_input,
        "steps_within_uniform_bound": len(steps) <= bound_uniform,
        "transition_invariants": True,
    }
    return {
        "kind": "binary_gcd",
        "mode": "inverse",
        "identity": {
            "p": str(p),
            "a": str(a),
            "invariant": "u = xu*a + yu*p; v = xv*a + yv*p",
        },
        "steps": steps,
        "step_count": len(steps),
        "ranking": {
            "function": "u + v",
            "strictly_decreases": True,
            "initial_potential": initial_potential,
            "final_potential": final_potential,
            "fixed_iteration_bound": bound_input,
            "uniform_bound_independent_of_a": bound_uniform,
            "decrease_at_least_one_per_step": True,
        },
        "final_state": {
            "u": str(u),
            "xu": str(xu),
            "yu": str(yu),
            "v": str(v),
            "xv": str(xv),
            "yv": str(yv),
            "terminal_row": row,
            "bezout_x": str(bx),
            "bezout_y": str(by),
        },
        "result": {
            "gcd": "1",
            "inverse_u": str(inv),
            "inverse_v": str(v_norm),
            "u_in_range": 0 <= inv < p,
            "a_u_plus_v_p_eq_one": inv * a + v_norm * p == 1,
        },
        "checks": checks,
    }


# ---------------------------------------------------------------------------
# Request decoding and dispatch.
# ---------------------------------------------------------------------------

OP_SPECS: dict[str, tuple[set[str], set[str]]] = {
    "identify_modulus": ({"modulus", "base", "radix_bits"}, set()),
    "reduce_pseudo_mersenne": ({"modulus", "input"}, {"width"}),
    "reduce_solinas": ({"modulus", "input"}, {"width", "max_terms"}),
    "reduce_barrett": ({"modulus", "input", "base"}, {"n"}),
    "reduce_wide_barrett": ({"modulus", "input", "base"}, {"n"}),
    "reduce_montgomery": ({"modulus", "input", "radix_bits"}, set()),
    "reduce_generic": ({"modulus", "input"}, set()),
    "reduce_generic_binary": ({"modulus", "input"}, set()),
    "invert_extended_euclid": ({"modulus", "input"}, set()),
    "invert_binary_gcd": ({"modulus", "input"}, set()),
    "bezout_extended": ({"modulus", "input"}, set()),
}


def decode_request(req: Any) -> dict:
    if not isinstance(req, dict):
        refuse("RequestMalformed", {"reason": "not_object"})
    if "op" not in req:
        refuse("MissingField", {"label": "request", "fields": ["op"]})
    op = req["op"]
    if not isinstance(op, str) or op not in OP_SPECS:
        refuse("UnsupportedOperation", {"op": op if isinstance(op, str) else str(op)})
    required, optional = OP_SPECS[op]
    expect_keys(req, required | {"op"}, optional, "request")
    p = parse_uint(req["modulus"], "modulus")
    if p == 0:
        refuse("ZeroModulus", {})
    dec: dict[str, Any] = {"op": op, "p": p}
    if "input" in req:
        dec["x"] = parse_uint(req["input"], "input")
    if "base" in req:
        dec["base"] = parse_base(req["base"], "base")
    if "n" in req:
        dec["n"] = parse_small_int(req["n"], "n", minimum=1, maximum=MAX_BITS)
    if "radix_bits" in req:
        dec["radix_bits"] = parse_small_int(req["radix_bits"], "radix_bits", minimum=1, maximum=MAX_BITS)
    if "width" in req:
        dec["width"] = parse_small_int(req["width"], "width", minimum=1, maximum=MAX_BITS)
    if "max_terms" in req:
        dec["max_terms"] = parse_small_int(req["max_terms"], "max_terms", minimum=1, maximum=64)
    return dec


def request_record(dec: dict) -> dict:
    rec: dict[str, Any] = {"op": dec["op"], "modulus": str(dec["p"])}
    if "x" in dec:
        rec["input"] = str(dec["x"])
    for key in ("base", "n", "radix_bits", "width", "max_terms"):
        if key in dec:
            rec[key] = dec[key]
    return rec


def execute_decoded(dec: dict) -> dict:
    op = dec["op"]
    p = dec["p"]
    if op == "identify_modulus":
        return identify_modulus(p, dec["base"], dec["radix_bits"])
    x = dec["x"]
    if op == "reduce_pseudo_mersenne":
        return reduce_pseudo_mersenne(x, p, dec.get("width"))
    if op == "reduce_solinas":
        return reduce_solinas(x, p, dec.get("width"), dec.get("max_terms", SOLINAS_MAX_TERMS))
    if op == "reduce_barrett":
        return reduce_barrett(x, p, dec["base"], dec.get("n"))
    if op == "reduce_wide_barrett":
        return reduce_wide_barrett(x, p, dec["base"], dec.get("n"))
    if op == "reduce_montgomery":
        return reduce_montgomery(x, p, dec["radix_bits"])
    if op == "reduce_generic":
        return reduce_generic(x, p)
    if op == "reduce_generic_binary":
        return reduce_generic_binary(x, p)
    if op == "invert_extended_euclid":
        return invert_extended(x, p)
    if op == "invert_binary_gcd":
        return invert_binary(x, p)
    if op == "bezout_extended":
        return bezout_extended(x, p)
    refuse("UnsupportedOperation", {"op": op})


def execute_request(req: Any) -> dict:
    return execute_decoded(decode_request(req))


# ---------------------------------------------------------------------------
# Verification path (replays identities/bounds from request + certificate).
# ---------------------------------------------------------------------------


def _cert_keys(cert: Any, kind: str, required: set[str], optional: set[str] | None = None) -> dict:
    if not isinstance(cert, dict):
        refuse("CertificateMalformed", {"reason": "not_object"})
    if cert.get("kind") != kind:
        refuse("CertificateMalformed", {"field": "kind", "expected": kind})
    return expect_keys(cert, required | {"kind"}, optional, "certificate")


def _verify_checks(cert: dict, computed: dict, field_prefix: str = "checks") -> None:
    claimed = cert.get(field_prefix)
    if not isinstance(claimed, dict):
        refuse("CertificateMalformed", {"field": field_prefix})
    if set(claimed) != set(computed):
        refuse("CertificateMalformed", {"field": field_prefix, "reason": "check_fields"})
    for key in sorted(computed):
        if claimed[key] is not computed[key]:
            refuse("IdentityMismatch", {"field": f"{field_prefix}.{key}"})


def _verify_input_range(dec: dict, cert: dict) -> None:
    if dec["op"] == "reduce_pseudo_mersenne" or dec["op"] == "reduce_solinas":
        expected_width = dec.get("width")
        if expected_width is not None and dec["x"] >= (1 << expected_width):
            refuse("InputExceedsDeclaredWidth", {"width": expected_width})
    if dec["op"] == "reduce_solinas":
        mt = dec.get("max_terms", SOLINAS_MAX_TERMS)
        _ = mt


def verify_pseudo_cert(dec: dict, cert: dict) -> None:
    cert = _cert_keys(cert, "pseudo_mersenne_reduction",
                      {"identity", "input", "bound", "folds", "fold_count", "final", "checks"})
    p = dec["p"]
    x = dec["x"]
    width_in = dec.get("width")
    ident = expect_keys(cert["identity"], {"p", "k", "d", "two_k"}, set(), "identity")
    k = parse_small_int(ident["k"], "identity.k", 1, MAX_BITS)
    d = parse_uint_str(ident["d"], "identity.d")
    two_k = parse_uint_str(ident["two_k"], "identity.two_k")
    check(parse_uint_str(ident["p"], "identity.p") == p, "IdentityMismatch", "identity.p")
    check(two_k == (1 << k), "IdentityMismatch", "identity.two_k")
    check(p == two_k - d, "IdentityMismatch", "identity.p_eq_2k_minus_d")
    check(0 < d < p and p & (p - 1) != 0, "IdentityMismatch", "identity.offset")
    check(d.bit_length() <= max(1, k // 2), "IdentityMismatch", "identity.offset_limit")
    check(k == p.bit_length(), "IdentityMismatch", "identity.k_bit_length")
    inp = expect_keys(cert["input"], {"x", "width", "width_source"}, set(), "input")
    check(parse_uint_str(inp["x"], "input.x") == x, "IdentityMismatch", "input.x")
    eff_width, width_source = _effective_width(x, width_in)
    check(parse_small_int(inp["width"], "input.width", 1, MAX_BITS) == eff_width,
          "IdentityMismatch", "input.width")
    check(inp["width_source"] == width_source, "IdentityMismatch", "input.width_source")
    limit = 1 << k
    # Replay folds from the raw input and check the certificate's claimed trace.
    folds_claimed = cert["folds"]
    if not isinstance(folds_claimed, list):
        refuse("CertificateMalformed", {"field": "folds"})
    cur = x
    for index, fold in enumerate(folds_claimed):
        if not isinstance(fold, dict):
            refuse("CertificateMalformed", {"field": f"folds[{index}]"})
        fold = expect_keys(fold, {"i", "hi", "lo", "folded"}, set(), f"folds[{index}]")
        hi = parse_uint_str(fold["hi"], f"folds[{index}].hi")
        lo = parse_uint_str(fold["lo"], f"folds[{index}].lo")
        folded = parse_uint_str(fold["folded"], f"folds[{index}].folded")
        check(parse_claim_int(fold["i"], f"folds[{index}].i") == index + 1,
              "CertificateMalformed", f"folds[{index}].i")
        check(cur >= limit, "IdentityMismatch", f"folds[{index}].when_high_nonzero")
        exp_hi, exp_lo = divmod(cur, limit)
        check(hi == exp_hi and lo == exp_lo, "IdentityMismatch", f"folds[{index}].split")
        exp_folded = lo + hi * d
        check(folded == exp_folded, "IdentityMismatch", f"folds[{index}].folded")
        check(cur == hi * p + folded, "IdentityMismatch", f"folds[{index}].identity")
        check(folded < cur, "IdentityMismatch", f"folds[{index}].decreasing")
        cur = folded
    check(cur < limit, "IdentityMismatch", "folds.terminal_below_2k")
    check(parse_claim_int(cert["fold_count"], "fold_count") == len(folds_claimed), "CertificateMalformed", "fold_count")
    final = expect_keys(cert["final"], {"pre_conditional", "conditional_subtractions",
                                       "remainder", "quotient"}, set(), "final")
    cond = final["conditional_subtractions"]
    if isinstance(cond, bool) or not isinstance(cond, int):
        refuse("CertificateMalformed", {"field": "final.conditional_subtractions"})
    check(parse_uint_str(final["pre_conditional"], "final.pre_conditional") == cur,
          "IdentityMismatch", "final.pre_conditional")
    exp_cond = 1 if cur >= p else 0
    check(cond == exp_cond, "IdentityMismatch", "final.conditional_subtractions")
    rem = parse_uint_str(final["remainder"], "final.remainder")
    check(0 <= rem < p, "IdentityMismatch", "final.remainder_range")
    check(rem == cur - cond * p, "IdentityMismatch", "final.remainder")
    q_total = sum(int(f["hi"]) for f in folds_claimed) + cond
    check(parse_uint_str(final["quotient"], "final.quotient") == q_total,
          "IdentityMismatch", "final.quotient")
    check(x == q_total * p + rem, "IdentityMismatch", "final.telescoped_identity")
    bound = expect_keys(cert["bound"], {"method", "input_width", "fold_bound",
                                       "bound_after_folds", "max_conditional_subtractions"},
                        set(), "bound")
    check(bound["method"] == "fold_contraction", "CertificateMalformed", "bound.method")
    check(parse_claim_int(bound["input_width"], "bound.input_width") == eff_width, "IdentityMismatch", "bound.input_width")
    fold_bound, bound_after = _fold_bound(eff_width, k, p, d)
    check(parse_claim_int(bound["fold_bound"], "bound.fold_bound") == fold_bound, "BoundMismatch", "bound.fold_bound")
    check(parse_uint_str(bound["bound_after_folds"], "bound.bound_after_folds") == bound_after,
          "BoundMismatch", "bound.bound_after_folds")
    check(parse_claim_int(bound["max_conditional_subtractions"], "bound.max_cond") == 1, "BoundMismatch", "bound.max_cond")
    check(len(folds_claimed) <= fold_bound, "BoundMismatch", "bound.actual_folds")
    computed = {
        "identity_p_eq_2k_minus_d": p == limit - d,
        "offset_nonnegative_below_p": 0 < d < p,
        "each_fold_identity": True,
        "final_below_2k": cur < limit,
        "cond_subtractions_le_one": cond <= 1,
        "telescoped_identity": x == q_total * p + rem,
        "remainder_in_range": 0 <= rem < p,
        "fold_count_within_derived_bound": len(folds_claimed) <= fold_bound,
    }
    _verify_checks(cert, computed)


def verify_solinas_cert(dec: dict, cert: dict) -> None:
    cert = _cert_keys(cert, "solinas_reduction",
                      {"identity", "input", "bound", "folds", "fold_count", "final", "checks"})
    p = dec["p"]
    x = dec["x"]
    width_in = dec.get("width")
    max_terms = dec.get("max_terms", SOLINAS_MAX_TERMS)
    ident = expect_keys(cert["identity"],
                        {"p", "k", "C", "terms", "sparsity", "max_terms",
                         "sum_verified", "non_adjacent"}, set(), "identity")
    k = parse_small_int(ident["k"], "identity.k", 1, MAX_BITS)
    c = parse_uint_str(ident["C"], "identity.C")
    check(parse_uint_str(ident["p"], "identity.p") == p, "IdentityMismatch", "identity.p")
    check(p == (1 << k) - c and 0 < c < p, "IdentityMismatch", "identity.p_eq_2k_minus_C")
    check(k == p.bit_length(), "IdentityMismatch", "identity.k")
    terms_claimed = ident["terms"]
    if not isinstance(terms_claimed, list):
        refuse("CertificateMalformed", {"field": "identity.terms"})
    terms: list[tuple[int, int]] = []
    for idx, term in enumerate(terms_claimed):
        term = expect_keys(term, {"coefficient", "shift"}, set(), f"identity.terms[{idx}]")
        coeff = term["coefficient"]
        shift = term["shift"]
        if isinstance(coeff, bool) or coeff not in (-1, 1):
            refuse("IdentityMismatch", {"field": f"identity.terms[{idx}].coefficient"})
        if isinstance(shift, bool) or not isinstance(shift, int) or shift < 0 or shift >= MAX_BITS:
            refuse("CertificateMalformed", {"field": f"identity.terms[{idx}].shift"})
        terms.append((coeff, shift))
    exp_terms = non_adjacent_form(c)
    check(terms == exp_terms, "IdentityMismatch", "identity.terms_match_naf")
    check(all(terms[i + 1][1] - terms[i][1] >= 2 for i in range(len(terms) - 1)),
          "IdentityMismatch", "identity.terms_non_adjacent")
    check(sum(coeff * (1 << shift) for coeff, shift in terms) == c,
          "IdentityMismatch", "identity.terms_sum")
    check(parse_claim_int(ident["sparsity"], "identity.sparsity") == len(terms), "IdentityMismatch", "identity.sparsity")
    check(parse_claim_int(ident["max_terms"], "identity.max_terms") == max_terms, "IdentityMismatch", "identity.max_terms")
    check(ident["sum_verified"] is True and ident["non_adjacent"] is True,
          "IdentityMismatch", "identity.flags")
    check(len(terms) <= max_terms, "SolinasTooDense", "identity.sparsity_bound")
    inp = expect_keys(cert["input"], {"x", "width", "width_source"}, set(), "input")
    check(parse_uint_str(inp["x"], "input.x") == x, "IdentityMismatch", "input.x")
    eff_width, width_source = _effective_width(x, width_in)
    check(inp["width"] == eff_width, "IdentityMismatch", "input.width")
    check(inp["width_source"] == width_source, "IdentityMismatch", "input.width_source")
    limit = 1 << k
    folds_claimed = cert["folds"]
    if not isinstance(folds_claimed, list):
        refuse("CertificateMalformed", {"field": "folds"})
    cur = x
    for idx, fold in enumerate(folds_claimed):
        fold = expect_keys(fold, {"i", "hi", "lo", "term_contributions", "folded"},
                            set(), f"folds[{idx}]")
        hi = parse_uint_str(fold["hi"], f"folds[{idx}].hi")
        lo = parse_uint_str(fold["lo"], f"folds[{idx}].lo")
        folded = parse_uint_str(fold["folded"], f"folds[{idx}].folded")
        check(parse_claim_int(fold["i"], f"folds[{idx}].i") == idx + 1, "CertificateMalformed", f"folds[{idx}].i")
        check(cur >= limit, "IdentityMismatch", f"folds[{idx}].when_high_nonzero")
        exp_hi, exp_lo = divmod(cur, limit)
        check(hi == exp_hi and lo == exp_lo, "IdentityMismatch", f"folds[{idx}].split")
        contribs_claimed = fold["term_contributions"]
        if not isinstance(contribs_claimed, list) or len(contribs_claimed) != len(terms):
            refuse("CertificateMalformed", {"field": f"folds[{idx}].term_contributions"})
        contribs = [parse_int_str(v, f"folds[{idx}].term_contributions") for v in contribs_claimed]
        exp_contribs = [coeff * (hi << shift) for coeff, shift in terms]
        check(contribs == exp_contribs, "IdentityMismatch", f"folds[{idx}].term_contributions")
        check(sum(contribs) == hi * c, "IdentityMismatch", f"folds[{idx}].term_sum")
        exp_folded = lo + hi * c
        check(folded == exp_folded == lo + sum(contribs),
              "IdentityMismatch", f"folds[{idx}].folded")
        check(cur == hi * p + folded, "IdentityMismatch", f"folds[{idx}].identity")
        check(folded < cur, "IdentityMismatch", f"folds[{idx}].decreasing")
        cur = folded
    check(cur < limit, "IdentityMismatch", "folds.terminal_below_2k")
    check(parse_claim_int(cert["fold_count"], "fold_count") == len(folds_claimed), "CertificateMalformed", "fold_count")
    final = expect_keys(cert["final"], {"pre_conditional", "conditional_subtractions",
                                       "remainder", "quotient"}, set(), "final")
    cond = final["conditional_subtractions"]
    if isinstance(cond, bool) or not isinstance(cond, int):
        refuse("CertificateMalformed", {"field": "final.conditional_subtractions"})
    check(parse_uint_str(final["pre_conditional"], "final.pre_conditional") == cur,
          "IdentityMismatch", "final.pre_conditional")
    exp_cond = 1 if cur >= p else 0
    check(cond == exp_cond, "IdentityMismatch", "final.conditional_subtractions")
    rem = parse_uint_str(final["remainder"], "final.remainder")
    check(0 <= rem < p, "IdentityMismatch", "final.remainder_range")
    check(rem == cur - cond * p, "IdentityMismatch", "final.remainder")
    q_total = sum(int(f["hi"]) for f in folds_claimed) + cond
    check(parse_uint_str(final["quotient"], "final.quotient") == q_total,
          "IdentityMismatch", "final.quotient")
    check(x == q_total * p + rem, "IdentityMismatch", "final.telescoped_identity")
    bound = expect_keys(cert["bound"], {"method", "input_width", "fold_bound",
                                       "bound_after_folds", "max_conditional_subtractions"},
                        set(), "bound")
    check(bound["method"] == "sparse_fold_contraction", "CertificateMalformed", "bound.method")
    check(parse_claim_int(bound["input_width"], "bound.input_width") == eff_width, "IdentityMismatch", "bound.input_width")
    fold_bound, bound_after = _fold_bound(eff_width, k, p, c)
    check(parse_claim_int(bound["fold_bound"], "bound.fold_bound") == fold_bound, "BoundMismatch", "bound.fold_bound")
    check(parse_uint_str(bound["bound_after_folds"], "bound.bound_after_folds") == bound_after,
          "BoundMismatch", "bound.bound_after_folds")
    check(parse_claim_int(bound["max_conditional_subtractions"], "bound.max_cond") == 1, "BoundMismatch", "bound.max_cond")
    check(len(folds_claimed) <= fold_bound, "BoundMismatch", "bound.actual_folds")
    computed = {
        "sparse_terms_sum_to_C": sum(coeff * (1 << shift) for coeff, shift in terms) == c,
        "terms_non_adjacent": True,
        "sparsity_within_bound": len(terms) <= max_terms,
        "identity_p_eq_2k_minus_C": p == limit - c,
        "each_fold_identity": True,
        "term_contributions_sum": True,
        "final_below_2k": cur < limit,
        "cond_subtractions_le_one": cond <= 1,
        "telescoped_identity": x == q_total * p + rem,
        "remainder_in_range": 0 <= rem < p,
        "fold_count_within_derived_bound": len(folds_claimed) <= fold_bound,
    }
    _verify_checks(cert, computed)


def verify_barrett_fields(dec: dict, cert: dict, expected_p: int, expected_base: int,
                          expected_n: int, expected_x: int) -> None:
    """Verify a Barrett certificate against explicit expected inputs."""
    cert = _cert_keys(cert, "barrett_reduction",
                      {"identity", "bound_derivation", "input", "approx", "reduction", "checks"})
    ident = expect_keys(cert["identity"], {"p", "base", "n", "mu", "rem_mu"}, set(), "identity")
    check(parse_uint_str(ident["p"], "identity.p") == expected_p, "IdentityMismatch", "identity.p")
    check(parse_claim_int(ident["base"], "identity.base") == expected_base, "IdentityMismatch", "identity.base")
    check(parse_claim_int(ident["n"], "identity.n") == expected_n, "IdentityMismatch", "identity.n")
    params = derive_barrett(expected_p, expected_base, expected_n)
    mu = parse_uint_str(ident["mu"], "identity.mu")
    rem_mu = parse_uint_str(ident["rem_mu"], "identity.rem_mu")
    check(mu == params["mu"], "IdentityMismatch", "identity.mu")
    check(rem_mu == params["rem_mu"], "IdentityMismatch", "identity.rem_mu")
    derivation = cert.get("bound_derivation")
    if not isinstance(derivation, dict):
        refuse("CertificateMalformed", {"field": "bound_derivation"})
    exp_der = params["derivation"]
    if set(derivation) != set(exp_der):
        refuse("CertificateMalformed", {"field": "bound_derivation"})
    for key in sorted(exp_der):
        if key in ("error_lower_endpoint_0", "error_lower_endpoint_xmax"):
            got = parse_frac_str(derivation[key], f"bound_derivation.{key}")
            exp = parse_frac_str(exp_der[key], f"expected.{key}")
            check(got == exp, "IdentityMismatch", f"bound_derivation.{key}")
            check(got >= 0, "BoundMismatch", f"bound_derivation.{key}")
        else:
            exp_val = exp_der[key]
            if isinstance(exp_val, bool):
                check(derivation[key] is exp_val, "BoundMismatch", f"bound_derivation.{key}")
            elif isinstance(exp_val, int):
                check(parse_claim_int(derivation[key], f"bound_derivation.{key}") == exp_val,
                      "BoundMismatch", f"bound_derivation.{key}")
            else:
                check(derivation[key] == exp_val, "BoundMismatch", f"bound_derivation.{key}")
    inp = expect_keys(cert["input"], {"x"}, set(), "input")
    check(parse_uint_str(inp["x"], "input.x") == expected_x, "IdentityMismatch", "input.x")
    check(0 <= expected_x < params["b2n"], "BarrettInputOutOfRange", "input.x")
    approx = expect_keys(cert["approx"], {"x1", "x0", "q_hat", "true_quotient", "quotient_error"},
                         set(), "approx")
    red = expect_keys(cert["reduction"], {"r0", "conditional_subtractions",
                                         "final_remainder", "quotient"}, set(), "reduction")
    x1 = parse_uint_str(approx["x1"], "approx.x1")
    x0 = parse_uint_str(approx["x0"], "approx.x0")
    q_hat = parse_uint_str(approx["q_hat"], "approx.q_hat")
    q = parse_uint_str(approx["true_quotient"], "approx.true_quotient")
    error = approx["quotient_error"]
    if isinstance(error, bool) or not isinstance(error, int):
        refuse("CertificateMalformed", {"field": "approx.quotient_error"})
    r0 = parse_uint_str(red["r0"], "reduction.r0")
    cond = red["conditional_subtractions"]
    if isinstance(cond, bool) or not isinstance(cond, int):
        refuse("CertificateMalformed", {"field": "reduction.conditional_subtractions"})
    rem = parse_uint_str(red["final_remainder"], "reduction.final_remainder")
    q_red = parse_uint_str(red["quotient"], "reduction.quotient")
    exp_x1, exp_x0 = divmod(expected_x, params["bnm1"])
    check(x1 == exp_x1 and x0 == exp_x0, "IdentityMismatch", "approx.split")
    check(expected_x == x1 * params["bnm1"] + x0, "IdentityMismatch", "approx.recombine")
    check(x1 < params["bnp1"], "IdentityMismatch", "approx.x1_below_b_n_plus_1")
    check(q_hat == (x1 * mu) // params["bnp1"], "IdentityMismatch", "approx.q_hat")
    exp_q = expected_x // expected_p
    check(q == exp_q, "IdentityMismatch", "approx.true_quotient")
    check(error == q - q_hat, "IdentityMismatch", "approx.quotient_error")
    check(0 <= error <= 2, "BoundMismatch", "approx.quotient_error_range")
    check(r0 == expected_x - q_hat * expected_p, "IdentityMismatch", "reduction.r0")
    check(0 <= r0 < 3 * expected_p, "BoundMismatch", "reduction.r0_bounds")
    check(cond == r0 // expected_p, "IdentityMismatch", "reduction.cond")
    check(cond == error and cond <= 2, "IdentityMismatch", "reduction.cond_eq_error")
    check(rem == r0 - cond * expected_p, "IdentityMismatch", "reduction.remainder")
    check(0 <= rem < expected_p, "IdentityMismatch", "reduction.remainder_range")
    check(q_red == q and q_red == q_hat + cond, "IdentityMismatch", "reduction.quotient")
    check(expected_x == q_red * expected_p + rem, "IdentityMismatch", "reduction.identity")
    computed = {
        "q_hat_le_q": q_hat <= q,
        "error_within_derived_range": 0 <= error <= 2,
        "error_upper_derivation": mu * expected_p <= params["b2n"],
        "p_in_digit_range": params["bnm1"] <= expected_p < params["bn"],
        "x1_below_b_n_plus_1": x1 < params["bnp1"],
        "r0_exact": r0 == expected_x - q_hat * expected_p,
        "r0_upper_exclusive_3p": 0 <= r0 < 3 * expected_p,
        "conditional_subtractions_eq_error": cond == error,
        "conditional_subtractions_le_two": cond <= 2,
        "telescoped_identity": expected_x == q_red * expected_p + rem,
        "remainder_in_range": 0 <= rem < expected_p,
    }
    _verify_checks(cert, computed)


def verify_barrett_cert(dec: dict, cert: dict) -> None:
    cert = _cert_keys(cert, "barrett_reduction",
                      {"identity", "bound_derivation", "input", "approx", "reduction", "checks"})
    p = dec["p"]
    base = dec["base"]
    n = dec.get("n")
    if n is None:
        n = barrett_digit_count(p, base)
    verify_barrett_fields(dec, cert, p, base, n, dec["x"])


def verify_wide_barrett_cert(dec: dict, cert: dict) -> None:
    cert = _cert_keys(cert, "wide_barrett_reduction",
                      {"identity", "input", "stages", "composition", "checks"})
    p = dec["p"]
    base = dec["base"]
    n = dec.get("n")
    if n is None:
        n = barrett_digit_count(p, base)
    params = derive_barrett(p, base, n)
    ident = expect_keys(cert["identity"], {"p", "base", "n", "chunk_base"}, set(), "identity")
    check(parse_uint_str(ident["p"], "identity.p") == p, "IdentityMismatch", "identity.p")
    check(parse_claim_int(ident["base"], "identity.base") == base
          and parse_claim_int(ident["n"], "identity.n") == n, "IdentityMismatch", "identity.params")
    chunk_base = base**n
    check(parse_uint_str(ident["chunk_base"], "identity.chunk_base") == chunk_base,
          "IdentityMismatch", "identity.chunk_base")
    inp = expect_keys(cert["input"], {"x"}, set(), "input")
    x = parse_uint_str(inp["x"], "input.x")
    check(x == dec["x"], "IdentityMismatch", "input.x")
    if x == 0:
        expected_chunks = [0]
    else:
        expected_chunks = []
        temp = x
        while temp:
            temp, chunk = divmod(temp, chunk_base)
            expected_chunks.append(chunk)
        expected_chunks.reverse()
    stages = cert["stages"]
    if not isinstance(stages, list):
        refuse("CertificateMalformed", {"field": "stages"})
    check(len(stages) == len(expected_chunks), "IdentityMismatch", "stages.count")
    acc = 0
    q_total = 0
    for idx, stage in enumerate(stages):
        stage = expect_keys(stage, {"index", "chunk", "acc_before", "t", "barrett"},
                            set(), f"stages[{idx}]")
        check(parse_claim_int(stage["index"], f"stages[{idx}].index") == idx, "CertificateMalformed", f"stages[{idx}].index")
        chunk = parse_uint_str(stage["chunk"], f"stages[{idx}].chunk")
        exp_chunk = expected_chunks[idx]
        check(chunk == exp_chunk, "IdentityMismatch", f"stages[{idx}].chunk")
        check(parse_uint_str(stage["acc_before"], f"stages[{idx}].acc_before") == acc,
              "IdentityMismatch", f"stages[{idx}].acc_before")
        t = parse_uint_str(stage["t"], f"stages[{idx}].t")
        exp_t = acc * chunk_base + chunk
        check(t == exp_t, "IdentityMismatch", f"stages[{idx}].t")
        check(t < params["b2n"], "WideStageOutOfRange", f"stages[{idx}].t_range")
        verify_barrett_fields(dec, stage["barrett"], p, base, n, t)
        stage_q = int(stage["barrett"]["reduction"]["quotient"])
        stage_r = int(stage["barrett"]["reduction"]["final_remainder"])
        q_total = q_total * chunk_base + stage_q
        acc = stage_r
    comp = expect_keys(cert["composition"], {"chunk_count", "quotient", "final_remainder",
                                            "max_conditional_subtractions_per_stage"},
                        set(), "composition")
    check(parse_claim_int(comp["chunk_count"], "composition.chunk_count") == len(stages), "CertificateMalformed", "composition.chunk_count")
    check(parse_uint_str(comp["quotient"], "composition.quotient") == q_total,
          "IdentityMismatch", "composition.quotient")
    check(parse_uint_str(comp["final_remainder"], "composition.final_remainder") == acc,
          "IdentityMismatch", "composition.final_remainder")
    check(parse_claim_int(comp["max_conditional_subtractions_per_stage"], "composition.max_cond") == 2,
          "BoundMismatch", "composition.max_cond")
    check(0 <= acc < p, "IdentityMismatch", "composition.remainder_range")
    check(x == q_total * p + acc, "IdentityMismatch", "composition.identity")
    computed = {
        "chunk_count_matches": len(stages) == len(expected_chunks),
        "single_stage_remainder_in_range": all(
            0 <= int(s["barrett"]["reduction"]["final_remainder"]) < p for s in stages),
        "composed_identity": x == q_total * p + acc,
        "final_remainder_in_range": 0 <= acc < p,
    }
    _verify_checks(cert, computed)


def verify_montgomery_cert(dec: dict, cert: dict) -> None:
    cert = _cert_keys(cert, "montgomery_reduction",
                      {"identity", "input", "bound", "reduction", "checks"})
    p = dec["p"]
    w = dec["radix_bits"]
    ident = derive_montgomery(p, w)
    r = ident["R"]
    ident_c = expect_keys(cert["identity"], {"p", "radix_bits", "R", "p_inv", "p_prime", "k"},
                          set(), "identity")
    check(parse_uint_str(ident_c["p"], "identity.p") == p, "IdentityMismatch", "identity.p")
    check(parse_claim_int(ident_c["radix_bits"], "identity.radix_bits") == w, "IdentityMismatch", "identity.radix_bits")
    r_c = parse_uint_str(ident_c["R"], "identity.R")
    check(r_c == r, "IdentityMismatch", "identity.R")
    p_inv = parse_uint_str(ident_c["p_inv"], "identity.p_inv")
    p_prime = parse_uint_str(ident_c["p_prime"], "identity.p_prime")
    k_val = parse_uint_str(ident_c["k"], "identity.k")
    check(p_inv == ident["p_inv"], "IdentityMismatch", "identity.p_inv")
    check((p * p_inv) % r == 1, "IdentityMismatch", "identity.p_inv_congruence")
    check(p_prime == (-p_inv) % r, "IdentityMismatch", "identity.p_prime_congruence")
    check(p_prime == ident["p_prime"], "IdentityMismatch", "identity.p_prime")
    check((p * p_prime) % r == r - 1, "IdentityMismatch", "identity.p_prime_minus_one")
    check(p * p_prime + 1 == k_val * r, "IdentityMismatch", "identity.kR")
    check(k_val == ident["k"], "IdentityMismatch", "identity.k")
    inp = expect_keys(cert["input"], {"T"}, set(), "input")
    t_value = parse_uint_str(inp["T"], "input.T")
    check(t_value == dec["x"], "IdentityMismatch", "input.T")
    check(0 <= t_value < p * r, "MontgomeryInputOutOfRange", "input.T_range")
    bound = expect_keys(cert["bound"], {"T_upper_exclusive", "U_upper_exclusive",
                                       "max_conditional_subtractions"}, set(), "bound")
    check(parse_uint_str(bound["T_upper_exclusive"], "bound.T_upper") == p * r,
          "BoundMismatch", "bound.T_upper")
    check(parse_uint_str(bound["U_upper_exclusive"], "bound.U_upper") == 2 * p,
          "BoundMismatch", "bound.U_upper")
    check(parse_claim_int(bound["max_conditional_subtractions"], "bound.max_cond") == 1, "BoundMismatch", "bound.max_cond")
    red = expect_keys(cert["reduction"], {"T_mod_R", "m", "T_plus_m_p", "U",
                                         "conditional_subtractions", "final_remainder"},
                      set(), "reduction")
    t_mod = parse_uint_str(red["T_mod_R"], "reduction.T_mod_R")
    m = parse_uint_str(red["m"], "reduction.m")
    total = parse_uint_str(red["T_plus_m_p"], "reduction.T_plus_m_p")
    u = parse_uint_str(red["U"], "reduction.U")
    cond = red["conditional_subtractions"]
    if isinstance(cond, bool) or not isinstance(cond, int):
        refuse("CertificateMalformed", {"field": "reduction.conditional_subtractions"})
    result = parse_uint_str(red["final_remainder"], "reduction.final_remainder")
    check(t_mod == t_value % r, "IdentityMismatch", "reduction.T_mod_R")
    check(m == (t_mod * p_prime) % r, "IdentityMismatch", "reduction.m")
    check(total == t_value + m * p, "IdentityMismatch", "reduction.T_plus_m_p")
    check(0 <= m < r, "IdentityMismatch", "reduction.m_range")
    check(total % r == 0, "IdentityMismatch", "reduction.divisible_by_R")
    check(u == total // r, "IdentityMismatch", "reduction.U")
    check(0 <= u < 2 * p, "BoundMismatch", "reduction.U_bounds")
    exp_cond = 1 if u >= p else 0
    check(cond == exp_cond and cond <= 1, "IdentityMismatch", "reduction.cond")
    check(result == u - cond * p, "IdentityMismatch", "reduction.result")
    check(0 <= result < p, "IdentityMismatch", "reduction.result_range")
    check((result * r - t_value) % p == 0, "IdentityMismatch", "reduction.congruence")
    computed = {
        "p_inv_identity": (p * p_inv) % r == 1,
        "p_prime_congruent_minus_one": (p * p_prime) % r == r - 1,
        "p_prime_plus_one_eq_kR": p * p_prime + 1 == k_val * r,
        "input_in_range": 0 <= t_value < p * r,
        "m_in_range": 0 <= m < r,
        "divisible_by_R": total % r == 0,
        "T_plus_mp_eq_U_R": total == u * r,
        "U_below_2p": 0 <= u < 2 * p,
        "cond_subtractions_le_one": cond <= 1,
        "result_congruent_mod_p": (result * r - t_value) % p == 0,
        "result_in_range": 0 <= result < p,
    }
    _verify_checks(cert, computed)


def verify_generic_cert(dec: dict, cert: dict) -> None:
    cert = _cert_keys(cert, "generic_division_reduction", {"identity", "input", "reduction", "checks"})
    p = dec["p"]
    x = dec["x"]
    ident = expect_keys(cert["identity"], {"p"}, set(), "identity")
    check(parse_uint_str(ident["p"], "identity.p") == p, "IdentityMismatch", "identity.p")
    inp = expect_keys(cert["input"], {"x"}, set(), "input")
    check(parse_uint_str(inp["x"], "input.x") == x, "IdentityMismatch", "input.x")
    red = expect_keys(cert["reduction"], {"quotient", "remainder"}, set(), "reduction")
    q = parse_uint_str(red["quotient"], "reduction.quotient")
    r = parse_uint_str(red["remainder"], "reduction.remainder")
    check(x == q * p + r, "IdentityMismatch", "reduction.identity")
    check(0 <= r < p, "IdentityMismatch", "reduction.remainder_range")
    computed = {
        "x_eq_qp_plus_r": x == q * p + r,
        "remainder_in_range": 0 <= r < p,
    }
    _verify_checks(cert, computed)


def verify_generic_binary_cert(dec: dict, cert: dict) -> None:
    cert = _cert_keys(cert, "generic_binary_reduction",
                      {"identity", "input", "bound", "reduction", "checks"})
    p = dec["p"]
    x = dec["x"]
    ident = expect_keys(cert["identity"], {"p"}, set(), "identity")
    check(parse_uint_str(ident["p"], "identity.p") == p, "IdentityMismatch", "identity.p")
    inp = expect_keys(cert["input"], {"x"}, set(), "input")
    check(parse_uint_str(inp["x"], "input.x") == x, "IdentityMismatch", "input.x")
    bound = expect_keys(cert["bound"], {"method", "fixed_iteration_bound", "iterations",
                                       "subtractions", "invariant"}, set(), "bound")
    check(bound["method"] == "binary_long_division", "CertificateMalformed", "bound.method")
    check(bound["invariant"] == "prefix = q_so_far*p + rem, 0 <= rem < p",
          "CertificateMalformed", "bound.invariant")
    claimed_iters = parse_small_int(bound["iterations"], "bound.iterations", 0, MAX_BITS)
    claimed_subs = parse_small_int(bound["subtractions"], "bound.subtractions", 0, MAX_BITS)
    claimed_bound = parse_small_int(bound["fixed_iteration_bound"], "bound.fixed_iteration_bound",
                                    0, MAX_BITS)
    # Independent replay of binary long division.
    if p == 1:
        q, r, iters, subs = x, 0, 0, 0
    else:
        q = r = subs = iters = 0
        for bit_index in range(x.bit_length() - 1, -1, -1):
            bit = (x >> bit_index) & 1
            r = (r << 1) | bit
            q <<= 1
            if r >= p:
                r -= p
                q |= 1
                subs += 1
            check(0 <= r < p, "InvariantMismatch", "replay.remainder")
            iters += 1
    check(x == q * p + r, "IdentityMismatch", "replay.identity")
    check(claimed_iters == iters, "BoundMismatch", "bound.iterations")
    check(claimed_subs == subs, "IdentityMismatch", "bound.subtractions")
    check(claimed_bound == x.bit_length(), "BoundMismatch", "bound.fixed_iteration_bound")
    check(iters <= claimed_bound, "BoundMismatch", "bound.iterations_le_bound")
    red = expect_keys(cert["reduction"], {"quotient", "remainder"}, set(), "reduction")
    check(parse_uint_str(red["quotient"], "reduction.quotient") == q,
          "IdentityMismatch", "reduction.quotient")
    check(parse_uint_str(red["remainder"], "reduction.remainder") == r,
          "IdentityMismatch", "reduction.remainder")
    computed = {
        "x_eq_qp_plus_r": x == q * p + r,
        "remainder_in_range": 0 <= r < p,
        "iterations_le_bit_length": iters <= x.bit_length(),
        "positional_invariant_each_bit": True,
    }
    _verify_checks(cert, computed)


def verify_euclid_cert(dec: dict, cert: dict) -> None:
    mode = "inverse" if dec["op"] == "invert_extended_euclid" else "bezout"
    cert = _cert_keys(cert, "extended_euclid",
                      {"mode", "identity", "steps", "step_count", "ranking", "bound",
                       "result", "matrix_summary", "checks"})
    check(cert["mode"] == mode, "CertificateMalformed", "mode")
    p = dec["p"]
    a = dec["x"]
    if mode == "inverse":
        check(p >= 2 and 0 < a < p, "InputOutOfRange", "request.inverse_contract")
    ident = expect_keys(cert["identity"], {"p", "a", "invariant"}, set(), "identity")
    check(parse_uint_str(ident["p"], "identity.p") == p, "IdentityMismatch", "identity.p")
    check(parse_uint_str(ident["a"], "identity.a") == a, "IdentityMismatch", "identity.a")
    check(ident["invariant"] == "r_i = cp_i*p + ca_i*a", "CertificateMalformed", "identity.invariant")
    steps_claimed = cert["steps"]
    if not isinstance(steps_claimed, list):
        refuse("CertificateMalformed", {"field": "steps"})
    r0, r1 = p, a
    cp0, ca0 = 1, 0
    cp1, ca1 = 0, 1
    total_matrix = [[1, 0], [0, 1]]
    for idx, step in enumerate(steps_claimed):
        step = expect_keys(step, {"i", "q", "r0", "r1", "r2", "cp0", "ca0", "cp1", "ca1"},
                           set(), f"steps[{idx}]")
        check(parse_claim_int(step["i"], f"steps[{idx}].i") == idx + 1, "CertificateMalformed", f"steps[{idx}].i")
        q = parse_uint_str(step["q"], f"steps[{idx}].q")
        sr0 = parse_uint_str(step["r0"], f"steps[{idx}].r0")
        sr1 = parse_uint_str(step["r1"], f"steps[{idx}].r1")
        sr2 = parse_uint_str(step["r2"], f"steps[{idx}].r2")
        scp0 = parse_int_str(step["cp0"], f"steps[{idx}].cp0")
        sca0 = parse_int_str(step["ca0"], f"steps[{idx}].ca0")
        scp1 = parse_int_str(step["cp1"], f"steps[{idx}].cp1")
        sca1 = parse_int_str(step["ca1"], f"steps[{idx}].ca1")
        check(sr0 == r0 and sr1 == r1 and r1 > 0, "InvariantMismatch", f"steps[{idx}].state")
        check(scp0 == cp0 and sca0 == ca0 and scp1 == cp1 and sca1 == ca1,
              "InvariantMismatch", f"steps[{idx}].coeffs")
        check(q == r0 // r1, "InvariantMismatch", f"steps[{idx}].quotient")
        check(sr2 == r0 - q * r1, "IdentityMismatch", f"steps[{idx}].remainder")
        check(0 <= sr2 < r1, "RankingMismatch", f"steps[{idx}].ranking")
        check(cp0 * p + ca0 * a == r0 and cp1 * p + ca1 * a == r1,
              "InvariantMismatch", f"steps[{idx}].bezout_before")
        cp2 = cp0 - q * cp1
        ca2 = ca0 - q * ca1
        check(cp2 * p + ca2 * a == sr2, "InvariantMismatch", f"steps[{idx}].bezout_after")
        total_matrix = _mat_mul_2x2([[0, 1], [1, -q]], total_matrix)
        r0, r1 = r1, sr2
        cp0, ca0, cp1, ca1 = cp1, ca1, cp2, ca2
    check(parse_claim_int(cert["step_count"], "step_count") == len(steps_claimed), "CertificateMalformed", "step_count")
    ranking = expect_keys(cert["ranking"], {"function", "strictly_decreases", "final_r1"},
                          set(), "ranking")
    check(ranking["function"] == "r1", "CertificateMalformed", "ranking.function")
    check(ranking["strictly_decreases"] is True, "RankingMismatch", "ranking.strict")
    check(parse_uint_str(ranking["final_r1"], "ranking.final_r1") == r1,
          "IdentityMismatch", "ranking.final_r1")
    check(r1 == 0, "IdentityMismatch", "final.r1_zero")
    g = r0
    check(g > 0 and a % g == 0 and p % g == 0, "IdentityMismatch", "final.gcd")
    check(cp0 * p + ca0 * a == g, "IdentityMismatch", "final.bezout")
    check(total_matrix == [[cp0, ca0], [cp1, ca1]], "InvariantMismatch", "matrix.rows")
    det = total_matrix[0][0] * total_matrix[1][1] - total_matrix[0][1] * total_matrix[1][0]
    check(det in (1, -1) and det == (-1) ** len(steps_claimed),
          "InvariantMismatch", "matrix.determinant")
    ms = expect_keys(cert["matrix_summary"], {"M", "M_times_p_a", "determinant"},
                     set(), "matrix_summary")
    m_claimed = ms["M"]
    if not isinstance(m_claimed, list) or len(m_claimed) != 2 or any(
            not isinstance(row, list) or len(row) != 2 for row in m_claimed):
        refuse("CertificateMalformed", {"field": "matrix_summary.M"})
    m_parsed = [[parse_int_str(m_claimed[i][j], f"matrix_summary.M[{i}][{j}]")
                 for j in range(2)] for i in range(2)]
    check(m_parsed == total_matrix, "InvariantMismatch", "matrix_summary.M")
    mpa = ms["M_times_p_a"]
    if not isinstance(mpa, list) or len(mpa) != 2:
        refuse("CertificateMalformed", {"field": "matrix_summary.M_times_p_a"})
    check(parse_int_str(mpa[0], "matrix_summary.M_times_p_a[0]") == g,
          "IdentityMismatch", "matrix_summary.M_times_p_a[0]")
    check(parse_int_str(mpa[1], "matrix_summary.M_times_p_a[1]") == 0,
          "IdentityMismatch", "matrix_summary.M_times_p_a[1]")
    check(parse_int_str(ms["determinant"], "matrix_summary.determinant") == det,
          "IdentityMismatch", "matrix_summary.determinant")
    fib = fibonacci_bound(p)
    bound_claimed = expect_keys(cert["bound"],
                                {"method", "p", "lower_F_N_plus_2", "upper_F_N_plus_3",
                                 "witness_lower_ok", "witness_upper_ok", "max_steps"},
                                set(), "bound")
    check(bound_claimed["method"] == "fibonacci_lame", "CertificateMalformed", "bound.method")
    check(parse_uint_str(bound_claimed["p"], "bound.p") == p, "IdentityMismatch", "bound.p")
    check(parse_uint_str(bound_claimed["lower_F_N_plus_2"], "bound.lower") ==
          int(fib["lower_F_N_plus_2"]), "BoundMismatch", "bound.lower")
    check(parse_uint_str(bound_claimed["upper_F_N_plus_3"], "bound.upper") ==
          int(fib["upper_F_N_plus_3"]), "BoundMismatch", "bound.upper")
    check(bound_claimed["witness_lower_ok"] is True and bound_claimed["witness_upper_ok"] is True,
          "BoundMismatch", "bound.witness")
    check(parse_claim_int(bound_claimed["max_steps"], "bound.max_steps") == fib["max_steps"], "BoundMismatch", "bound.max_steps")
    check(len(steps_claimed) <= fib["max_steps"], "BoundMismatch", "bound.actual_steps")
    result = expect_keys(cert["result"],
                         {"gcd", "bezout_cp", "bezout_ca", "r1_zero", "g_divides_a",
                          "g_divides_p", "inverse"} if mode == "inverse" else
                         {"gcd", "bezout_cp", "bezout_ca", "r1_zero", "g_divides_a",
                          "g_divides_p"}, set(), "result")
    check(parse_uint_str(result["gcd"], "result.gcd") == g, "IdentityMismatch", "result.gcd")
    check(parse_int_str(result["bezout_cp"], "result.bezout_cp") == cp0,
          "IdentityMismatch", "result.bezout_cp")
    check(parse_int_str(result["bezout_ca"], "result.bezout_ca") == ca0,
          "IdentityMismatch", "result.bezout_ca")
    check(result["r1_zero"] is True, "IdentityMismatch", "result.r1_zero")
    check(result["g_divides_a"] is True and result["g_divides_p"] is True,
          "IdentityMismatch", "result.g_divides")
    if mode == "inverse":
        check(g == 1, "IdentityMismatch", "result.inverse_gcd_one")
        inv = expect_keys(result["inverse"], {"u", "v", "u_in_range", "a_u_plus_v_p_eq_one"},
                          set(), "result.inverse")
        u = parse_uint_str(inv["u"], "result.inverse.u")
        v = parse_int_str(inv["v"], "result.inverse.v")
        check(0 <= u < p and inv["u_in_range"] is True, "IdentityMismatch", "result.inverse.u_range")
        check(u * a + v * p == 1 and inv["a_u_plus_v_p_eq_one"] is True,
              "IdentityMismatch", "result.inverse.identity")
        check(u == ca0 % p and v == (1 - u * a) // p,
              "IdentityMismatch", "result.inverse.normalised")
    computed = {
        "g_divides_a_and_p": a % g == 0 and p % g == 0,
        "bezout_identity": cp0 * p + ca0 * a == g,
        "matrix_maps_p_a_to_g_zero": (
            total_matrix[0][0] * p + total_matrix[0][1] * a == g
            and total_matrix[1][0] * p + total_matrix[1][1] * a == 0),
        "matrix_unimodular": det in (1, -1),
        "matrix_det_matches_step_parity": det == (-1) ** len(steps_claimed),
        "r1_strictly_decreases_each_step": all(
            int(s["r2"]) < int(s["r1"]) and 0 <= int(s["r2"]) for s in steps_claimed),
        "steps_within_fibonacci_bound": len(steps_claimed) <= fib["max_steps"],
        "final_r1_zero": r1 == 0,
    }
    if mode == "inverse":
        inv = result["inverse"]
        u = parse_uint_str(inv["u"], "result.inverse.u")
        v = parse_int_str(inv["v"], "result.inverse.v")
        computed["inverse_identity"] = u * a + v * p == 1
        computed["inverse_modular_check"] = (a * u - 1) % p == 0
        computed["inverse_in_range"] = 0 <= u < p
    _verify_checks(cert, computed)


def verify_binary_cert(dec: dict, cert: dict) -> None:
    cert = _cert_keys(cert, "binary_gcd",
                      {"mode", "identity", "steps", "step_count", "ranking",
                       "final_state", "result", "checks"})
    check(cert["mode"] == "inverse", "CertificateMalformed", "mode")
    p = dec["p"]
    a = dec["x"]
    check(p >= 3 and p % 2 == 1 and 0 < a < p, "InputOutOfRange", "request.binary_contract")
    ident = expect_keys(cert["identity"], {"p", "a", "invariant"}, set(), "identity")
    check(parse_uint_str(ident["p"], "identity.p") == p, "IdentityMismatch", "identity.p")
    check(parse_uint_str(ident["a"], "identity.a") == a, "IdentityMismatch", "identity.a")
    check(ident["invariant"] == "u = xu*a + yu*p; v = xv*a + yv*p",
          "CertificateMalformed", "identity.invariant")
    steps_claimed = cert["steps"]
    if not isinstance(steps_claimed, list):
        refuse("CertificateMalformed", {"field": "steps"})
    u, xu, yu = a, 1, 0
    v, xv, yv = p, 0, 1
    check(xu * a + yu * p == u and xv * a + yv * p == v,
          "InvariantMismatch", "initial_state")
    initial_potential = u + v
    for idx, step in enumerate(steps_claimed):
        step = expect_keys(step, {"i", "branch", "parity_k",
                                  "u_before", "v_before", "xu_before", "yu_before",
                                  "xv_before", "yv_before", "u_after", "v_after",
                                  "xu_after", "yu_after", "xv_after", "yv_after",
                                  "potential_before", "potential_after"},
                           set(), f"steps[{idx}]")
        check(parse_claim_int(step["i"], f"steps[{idx}].i") == idx + 1, "CertificateMalformed", f"steps[{idx}].i")
        ub = parse_uint_str(step["u_before"], f"steps[{idx}].u_before")
        vb = parse_uint_str(step["v_before"], f"steps[{idx}].v_before")
        xub = parse_int_str(step["xu_before"], f"steps[{idx}].xu_before")
        yub = parse_int_str(step["yu_before"], f"steps[{idx}].yu_before")
        xvb = parse_int_str(step["xv_before"], f"steps[{idx}].xv_before")
        yvb = parse_int_str(step["yv_before"], f"steps[{idx}].yv_before")
        ua = parse_uint_str(step["u_after"], f"steps[{idx}].u_after")
        va = parse_uint_str(step["v_after"], f"steps[{idx}].v_after")
        xua = parse_int_str(step["xu_after"], f"steps[{idx}].xu_after")
        yua = parse_int_str(step["yu_after"], f"steps[{idx}].yu_after")
        xva = parse_int_str(step["xv_after"], f"steps[{idx}].xv_after")
        yva = parse_int_str(step["yv_after"], f"steps[{idx}].yv_after")
        check(ub == u and vb == v and xub == xu and yub == yu and xvb == xv and yvb == yv,
              "InvariantMismatch", f"steps[{idx}].before")
        check(xu * a + yu * p == u and xv * a + yv * p == v,
              "InvariantMismatch", f"steps[{idx}].invariant_before")
        check(parse_claim_int(step["potential_before"], f"steps[{idx}].potential_before") == u + v, "RankingMismatch", f"steps[{idx}].potential_before")
        branch = step["branch"]
        pk = step["parity_k"]
        if branch not in ("halve_u", "halve_v", "subtract_u", "subtract_v"):
            refuse("CertificateMalformed", {"field": f"steps[{idx}].branch"})
        if u == 1 or v == 1:
            refuse("CertificateMalformed", {"field": f"steps[{idx}].loop_already_done"})
        if u == v:
            refuse("InvariantMismatch", {"field": f"steps[{idx}].equal_state"})
        if u % 2 == 0:
            check(branch == "halve_u", "InvariantMismatch", f"steps[{idx}].branch_priority")
            check(isinstance(pk, int) and not isinstance(pk, bool) and pk == (xu & 1),
                  "InvariantMismatch", f"steps[{idx}].parity_k")
            check((xu + pk * p) % 2 == 0 and (yu - pk * a) % 2 == 0,
                  "InvariantMismatch", f"steps[{idx}].halve_parity")
            exp = (u // 2, xu * 0 + (xu + pk * p) // 2, (yu - pk * a) // 2, v, xv, yv)
        elif v % 2 == 0:
            check(branch == "halve_v", "InvariantMismatch", f"steps[{idx}].branch_priority")
            check(isinstance(pk, int) and not isinstance(pk, bool) and pk == (xv & 1),
                  "InvariantMismatch", f"steps[{idx}].parity_k")
            check((xv + pk * p) % 2 == 0 and (yv - pk * a) % 2 == 0,
                  "InvariantMismatch", f"steps[{idx}].halve_parity")
            exp = (u, xu, yu, v // 2, (xv + pk * p) // 2, (yv - pk * a) // 2)
        elif u > v:
            check(branch == "subtract_u", "InvariantMismatch", f"steps[{idx}].branch_priority")
            check(pk is None, "CertificateMalformed", f"steps[{idx}].parity_k")
            exp = (u - v, xu - xv, yu - yv, v, xv, yv)
        else:
            check(branch == "subtract_v", "InvariantMismatch", f"steps[{idx}].branch_priority")
            check(pk is None, "CertificateMalformed", f"steps[{idx}].parity_k")
            exp = (u, xu, yu, v - u, xv - xu, yv - yu)
        check((ua, xua, yua, va, xva, yva) == exp,
              "InvariantMismatch", f"steps[{idx}].after")
        check(0 < ua and 0 < va, "InvariantMismatch", f"steps[{idx}].positivity")
        check(xua * a + yua * p == ua and xva * a + yva * p == va,
              "InvariantMismatch", f"steps[{idx}].invariant_after")
        check(ua + va < u + v, "RankingMismatch", f"steps[{idx}].potential_decreases")
        check(parse_claim_int(step["potential_after"], f"steps[{idx}].potential_after") == ua + va, "RankingMismatch", f"steps[{idx}].potential_after")
        u, xu, yu, v, xv, yv = ua, xua, yua, va, xva, yva
    check(parse_claim_int(cert["step_count"], "step_count") == len(steps_claimed), "CertificateMalformed", "step_count")
    if (u == 1) == (v == 1):
        refuse("InvariantMismatch", {"field": "replay.terminal_row"})
    fs = expect_keys(cert["final_state"],
                     {"u", "xu", "yu", "v", "xv", "yv", "terminal_row",
                      "bezout_x", "bezout_y"}, set(), "final_state")
    check(parse_uint_str(fs["u"], "final_state.u") == u, "IdentityMismatch", "final_state.u")
    check(parse_int_str(fs["xu"], "final_state.xu") == xu, "IdentityMismatch", "final_state.xu")
    check(parse_int_str(fs["yu"], "final_state.yu") == yu, "IdentityMismatch", "final_state.yu")
    check(parse_uint_str(fs["v"], "final_state.v") == v, "IdentityMismatch", "final_state.v")
    check(parse_int_str(fs["xv"], "final_state.xv") == xv, "IdentityMismatch", "final_state.xv")
    check(parse_int_str(fs["yv"], "final_state.yv") == yv, "IdentityMismatch", "final_state.yv")
    if u == 1:
        row, bx, by = "u", xu, yu
    else:
        row, bx, by = "v", xv, yv
    check(fs["terminal_row"] == row, "IdentityMismatch", "final_state.terminal_row")
    check(parse_int_str(fs["bezout_x"], "final_state.bezout_x") == bx,
          "IdentityMismatch", "final_state.bezout_x")
    check(parse_int_str(fs["bezout_y"], "final_state.bezout_y") == by,
          "IdentityMismatch", "final_state.bezout_y")
    check(bx * a + by * p == 1, "IdentityMismatch", "final_state.bezout_identity")
    inv = bx % p
    v_norm = (1 - inv * a) // p
    check(inv * a + v_norm * p == 1 and 0 <= inv < p,
          "IdentityMismatch", "final_state.inverse_identity")
    result = expect_keys(cert["result"],
                         {"gcd", "inverse_u", "inverse_v", "u_in_range",
                          "a_u_plus_v_p_eq_one"}, set(), "result")
    check(result["gcd"] == "1", "IdentityMismatch", "result.gcd")
    check(parse_uint_str(result["inverse_u"], "result.inverse_u") == inv,
          "IdentityMismatch", "result.inverse_u")
    check(parse_int_str(result["inverse_v"], "result.inverse_v") == v_norm,
          "IdentityMismatch", "result.inverse_v")
    check(result["u_in_range"] is True and 0 <= inv < p, "IdentityMismatch", "result.u_range")
    check(result["a_u_plus_v_p_eq_one"] is True and inv * a + v_norm * p == 1,
          "IdentityMismatch", "result.identity")
    ranking = expect_keys(cert["ranking"],
                          {"function", "strictly_decreases", "initial_potential",
                           "final_potential", "fixed_iteration_bound",
                           "uniform_bound_independent_of_a", "decrease_at_least_one_per_step"},
                          set(), "ranking")
    final_potential = u + v
    bound_input = a + p - 2
    bound_uniform = 2 * p - 3
    check(ranking["function"] == "u + v", "CertificateMalformed", "ranking.function")
    check(ranking["strictly_decreases"] is True, "RankingMismatch", "ranking.strict")
    check(parse_claim_int(ranking["initial_potential"], "ranking.initial_potential") == initial_potential,
          "RankingMismatch", "ranking.initial_potential")
    check(parse_claim_int(ranking["final_potential"], "ranking.final_potential") == final_potential,
          "RankingMismatch", "ranking.final_potential")
    check(parse_claim_int(ranking["fixed_iteration_bound"], "ranking.fixed_iteration_bound") == bound_input,
          "BoundMismatch", "ranking.fixed_iteration_bound")
    check(parse_claim_int(ranking["uniform_bound_independent_of_a"], "ranking.uniform_bound") == bound_uniform,
          "BoundMismatch", "ranking.uniform_bound")
    check(ranking["decrease_at_least_one_per_step"] is True,
          "RankingMismatch", "ranking.decrease")
    check(len(steps_claimed) <= bound_input and len(steps_claimed) <= bound_uniform,
          "BoundMismatch", "ranking.actual_steps")
    computed = {
        "bezout_identity": bx * a + by * p == 1,
        "inverse_identity": inv * a + v_norm * p == 1,
        "inverse_modular_check": (a * inv - 1) % p == 0,
        "inverse_in_range": 0 <= inv < p,
        "potential_strictly_decreases": all(
            int(s["potential_after"]) < int(s["potential_before"]) for s in steps_claimed),
        "ranking_implies_fixed_bound": len(steps_claimed) <= initial_potential - final_potential,
        "steps_within_fixed_bound": len(steps_claimed) <= bound_input,
        "steps_within_uniform_bound": len(steps_claimed) <= bound_uniform,
        "transition_invariants": True,
    }
    _verify_checks(cert, computed)


def verify_identify_cert(dec: dict, cert: dict) -> None:
    cert = _cert_keys(cert, "modulus_identification", {"identity", "classes", "checks"})
    p = dec["p"]
    base = dec["base"]
    radix_bits = dec["radix_bits"]
    ident = expect_keys(cert["identity"], {"p", "base", "radix_bits"}, set(), "identity")
    check(parse_uint_str(ident["p"], "identity.p") == p, "IdentityMismatch", "identity.p")
    check(parse_claim_int(ident["base"], "identity.base") == base
          and parse_claim_int(ident["radix_bits"], "identity.radix_bits") == radix_bits,
          "IdentityMismatch", "identity.params")
    classes = cert["classes"]
    if not isinstance(classes, dict):
        refuse("CertificateMalformed", {"field": "classes"})
    check(set(classes) == {"pseudo_mersenne", "solinas", "barrett", "montgomery", "generic"},
          "CertificateMalformed", "classes.keys")
    exp = identify_modulus(p, base, radix_bits)
    # Full exact comparison covers every derived identity/refusal.
    check(classes == exp["classes"], "IdentityMismatch", "classes")
    computed = {
        "classification_from_value_only": True,
        "generic_always_applicable": True,
    }
    _verify_checks(cert, computed)


VERIFIERS = {
    "identify_modulus": verify_identify_cert,
    "reduce_pseudo_mersenne": verify_pseudo_cert,
    "reduce_solinas": verify_solinas_cert,
    "reduce_barrett": verify_barrett_cert,
    "reduce_wide_barrett": verify_wide_barrett_cert,
    "reduce_montgomery": verify_montgomery_cert,
    "reduce_generic": verify_generic_cert,
    "reduce_generic_binary": verify_generic_binary_cert,
    "invert_extended_euclid": verify_euclid_cert,
    "invert_binary_gcd": verify_binary_cert,
    "bezout_extended": verify_euclid_cert,
}


def verify_certificate(dec: dict, cert: dict) -> None:
    op = dec["op"]
    verifier = VERIFIERS.get(op)
    if verifier is None:
        refuse("UnsupportedOperation", {"op": op})
    verifier(dec, cert)


# ---------------------------------------------------------------------------
# Fixture/report build and verification.
# ---------------------------------------------------------------------------


def parse_fixture(doc: Any) -> dict:
    doc = expect_keys(doc, {"schema", "description", "moduli", "cases"}, set(), "fixture")
    if doc["schema"] != SCHEMA_FIXTURE:
        refuse("UnsupportedSchema", {"schema": doc["schema"]})
    if not isinstance(doc["description"], str) or not doc["description"]:
        refuse("MalformedFixture", {"field": "description"})
    moduli = doc["moduli"]
    if not isinstance(moduli, dict):
        refuse("MalformedFixture", {"field": "moduli"})
    resolved_moduli: dict[str, str] = {}
    for ident, value in moduli.items():
        if not isinstance(ident, str) or not IDENT_RE.fullmatch(ident):
            refuse("MalformedFixture", {"field": "moduli.identifier"})
        parsed = parse_uint(value, f"moduli.{ident}")
        resolved_moduli[ident] = str(parsed)
    cases = doc["cases"]
    if not isinstance(cases, list) or not cases:
        refuse("MalformedFixture", {"field": "cases"})
    seen_ids: set[str] = set()
    parsed_cases = []
    for index, case in enumerate(cases):
        if not isinstance(case, dict):
            refuse("MalformedFixture", {"field": f"cases[{index}]"})
        case = dict(case)
        case_id = case.get("id")
        if not isinstance(case_id, str) or not IDENT_RE.fullmatch(case_id):
            refuse("MalformedFixture", {"field": f"cases[{index}].id"})
        if case_id in seen_ids:
            refuse("DuplicateCaseId", {"id": case_id})
        seen_ids.add(case_id)
        if "expect" not in case or "modulus" not in case or "op" not in case:
            refuse("MalformedFixture", {"field": f"cases[{index}]", "reason": "required"})
        expect = case.pop("expect")
        case.pop("id")
        if expect == "ok":
            expect_norm: dict | str = "ok"
        elif isinstance(expect, dict) and set(expect) == {"refused"} and isinstance(expect["refused"], str):
            expect_norm = {"refused": expect["refused"]}
        else:
            refuse("MalformedFixture", {"field": f"cases[{index}].expect"})
        mod_ref = case.get("modulus")
        if not isinstance(mod_ref, str) or mod_ref not in resolved_moduli:
            refuse("UnknownModulusReference", {"field": f"cases[{index}].modulus"})
        case["modulus"] = resolved_moduli[mod_ref]
        # Normalise all request values through the strict request decoder.
        dec = decode_request(case)
        rec = request_record(dec)
        parsed_cases.append({
            "id": case_id,
            "request": rec,
            "expect": expect_norm,
        })
    return {"description": doc["description"], "cases": parsed_cases}


def build_case_entry(case_id: str, req_dec: dict, expect: dict | str) -> dict:
    req = request_record(req_dec)
    try:
        cert = execute_decoded(req_dec)
    except Refusal as exc:
        refusal = exc.as_dict()
        if expect != "ok":
            if expect["refused"] != exc.code:
                refuse("FixtureExpectationMismatch", {
                    "id": case_id,
                    "expected": expect["refused"],
                    "actual": exc.code,
                })
        elif expect == "ok":
            refuse("FixtureExpectationMismatch", {
                "id": case_id,
                "expected": "ok",
                "actual": exc.code,
            })
        entry = {
            "id": case_id,
            "request": req,
            "status": "refused",
            "refusal": refusal,
        }
    else:
        if expect != "ok":
            refuse("FixtureExpectationMismatch", {
                "id": case_id,
                "expected": expect,
                "actual": "ok",
            })
        entry = {
            "id": case_id,
            "request": req,
            "status": "ok",
            "certificate": cert,
        }
    digest = sha256_canonical(entry)
    entry["digest"] = "sha256:" + digest
    return entry


def summarize_entries(entries: list[dict]) -> dict:
    ops: dict[str, int] = {}
    refusal_codes: dict[str, int] = {}
    kinds: dict[str, int] = {}
    ok_count = 0
    refused_count = 0
    for entry in entries:
        op = entry["request"]["op"]
        ops[op] = ops.get(op, 0) + 1
        if entry["status"] == "ok":
            ok_count += 1
            kind = entry["certificate"]["kind"]
            kinds[kind] = kinds.get(kind, 0) + 1
        else:
            refused_count += 1
            code = entry["refusal"]["code"]
            refusal_codes[code] = refusal_codes.get(code, 0) + 1
    return {
        "cases": len(entries),
        "ok": ok_count,
        "refused": refused_count,
        "ops": dict(sorted(ops.items())),
        "certificate_kinds": dict(sorted(kinds.items())),
        "refusal_codes": dict(sorted(refusal_codes.items())),
    }


def build_report(root: Path, fixture_rel: Path = DEFAULT_FIXTURE) -> dict:
    fixture_path = root / fixture_rel
    fixture_doc = load_json_strict(fixture_path)
    parsed = parse_fixture(fixture_doc)
    fixture_bytes = fixture_path.read_bytes()
    entries = []
    for case in parsed["cases"]:
        # Rebuild a decoded request from the stored normalised record.
        dec = decode_request(case["request"])
        entries.append(build_case_entry(case["id"], dec, case["expect"]))
    report = {
        "schema": SCHEMA_REPORT,
        "task": TASK,
        "receipt": RECEIPT_ID,
        "fixture": {
            "path": fixture_rel.as_posix(),
            "sha256": sha256_bytes(fixture_bytes),
            "description": parsed["description"],
        },
        "summary": summarize_entries(entries),
        "cases": entries,
    }
    return report


def verify_entry(entry: Any) -> None:
    entry = expect_keys(entry, {"id", "request", "status", "digest"},
                        {"certificate", "refusal"}, "entry")
    if not isinstance(entry["id"], str):
        refuse("CertificateMalformed", {"field": "entry.id"})
    digest = entry["digest"]
    if not isinstance(digest, str) or not re.fullmatch(r"sha256:[0-9a-f]{64}", digest):
        refuse("DigestMismatch", {"field": "entry.digest", "reason": "malformed"})
    payload = {k: v for k, v in entry.items() if k != "digest"}
    expected_digest = "sha256:" + sha256_canonical(payload)
    if digest != expected_digest:
        refuse("DigestMismatch", {"field": "entry.digest", "entry": entry["id"]})
    dec = decode_request(entry["request"])
    status = entry["status"]
    if status == "ok":
        if "certificate" not in entry or "refusal" in entry:
            refuse("CertificateMalformed", {"field": "entry.status"})
        verify_certificate(dec, entry["certificate"])
    elif status == "refused":
        if "refusal" not in entry or "certificate" in entry:
            refuse("CertificateMalformed", {"field": "entry.status"})
        refusal = entry["refusal"]
        if not isinstance(refusal, dict) or "code" not in refusal:
            refuse("CertificateMalformed", {"field": "entry.refusal"})
        try:
            execute_decoded(dec)
        except Refusal as exc:
            if exc.code != refusal["code"]:
                refuse("IdentityMismatch", {"field": "entry.refusal.code"})
            if exc.as_dict() != refusal:
                refuse("IdentityMismatch", {"field": "entry.refusal.detail"})
        else:
            refuse("IdentityMismatch", {"field": "entry.refusal.expected_refusal"})
    else:
        refuse("CertificateMalformed", {"field": "entry.status"})


def verify_report(report: Any, root: Path | None = None) -> None:
    report = expect_keys(report, {"schema", "task", "receipt", "fixture", "summary", "cases"},
                         set(), "report")
    if report["schema"] != SCHEMA_REPORT:
        refuse("UnsupportedSchema", {"schema": report["schema"]})
    if report["task"] != TASK or report["receipt"] != RECEIPT_ID:
        refuse("CertificateMalformed", {"field": "report.task"})
    fixture = expect_keys(report["fixture"], {"path", "sha256", "description"}, set(), "fixture")
    if not isinstance(fixture["path"], str) or not fixture["path"]:
        refuse("CertificateMalformed", {"field": "fixture.path"})
    if not isinstance(fixture["sha256"], str) or not re.fullmatch(r"[0-9a-f]{64}", fixture["sha256"]):
        refuse("CertificateMalformed", {"field": "fixture.sha256"})
    if root is not None and fixture["path"] == DEFAULT_FIXTURE.as_posix():
        fixture_path = root / DEFAULT_FIXTURE
        if fixture_path.is_file():
            actual_sha = sha256_bytes(fixture_path.read_bytes())
            if fixture["sha256"] != actual_sha:
                refuse("DigestMismatch", {"field": "fixture.sha256"})
    cases = report["cases"]
    if not isinstance(cases, list) or not cases:
        refuse("CertificateMalformed", {"field": "cases"})
    ids: set[str] = set()
    for entry in cases:
        verify_entry(entry)
        if entry["id"] in ids:
            refuse("DuplicateCaseId", {"id": entry["id"]})
        ids.add(entry["id"])
    summary = expect_keys(report["summary"],
                          {"cases", "ok", "refused", "ops", "certificate_kinds", "refusal_codes"},
                          set(), "summary")
    expected_summary = summarize_entries(cases)
    if summary != expected_summary:
        refuse("IdentityMismatch", {"field": "summary"})


# ---------------------------------------------------------------------------
# CLI.
# ---------------------------------------------------------------------------


def _print_result(obj: dict) -> None:
    sys.stdout.write(canonical_pretty(obj))


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Standalone modular reduction and inversion prototype.")
    parser.add_argument("--root", default=str(ROOT_DEFAULT), help="repository root")
    parser.add_argument("--check", action="store_true", help="verify committed results are fresh")
    parser.add_argument("--write-results", nargs="?", const=str(DEFAULT_RESULTS), default=None,
                        help="write fixture result report")
    sub = parser.add_subparsers(dest="command")

    p_run = sub.add_parser("run", help="run a fixture and print its report")
    p_run.add_argument("fixture")
    p_run.add_argument("--out", default=None)

    p_verify = sub.add_parser("verify", help="verify a report JSON file")
    p_verify.add_argument("report")

    p_id = sub.add_parser("identify", help="identify reduction classes of a modulus")
    p_id.add_argument("modulus")
    p_id.add_argument("--base", required=True)
    p_id.add_argument("--radix-bits", required=True)

    p_identify_req = sub.add_parser("execute", help="execute one JSON request object")
    p_identify_req.add_argument("request")

    args = parser.parse_args(argv)
    root = Path(args.root).resolve()

    try:
        if args.check:
            report_rel = DEFAULT_RESULTS
            fixture_rel = DEFAULT_FIXTURE
            built = build_report(root, fixture_rel)
            verify_report(built, root)
            expected_text = canonical_pretty(built)
            results_path = root / report_rel
            guard_path(results_path)
            if not results_path.is_file():
                refuse("MissingFile", {"path": report_rel.as_posix()})
            committed = results_path.read_text(encoding="utf-8")
            if committed != expected_text:
                refuse("StaleResults", {"path": report_rel.as_posix()})
            s = built["summary"]
            print(
                f"modular_arith: OK (cases={s['cases']} ok={s['ok']} refused={s['refused']} "
                f"ops={len(s['ops'])} kinds={len(s['certificate_kinds'])})"
            )
            return 0
        if args.write_results is not None:
            out_rel = Path(args.write_results)
            out_path = out_rel if out_rel.is_absolute() else root / out_rel
            guard_path(out_path)
            built = build_report(root)
            verify_report(built, root)
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_text(canonical_pretty(built), encoding="utf-8")
            print(f"modular_arith: wrote {out_rel.as_posix()}")
            return 0
        if args.command == "run":
            fixture_path = Path(args.fixture)
            if not fixture_path.is_absolute():
                fixture_path = root / fixture_path
            guard_path(fixture_path)
            doc = load_json_strict(fixture_path)
            parsed = parse_fixture(doc)
            entries = []
            for case in parsed["cases"]:
                dec = decode_request(case["request"])
                entries.append(build_case_entry(case["id"], dec, case["expect"]))
            report = {
                "schema": SCHEMA_REPORT,
                "task": TASK,
                "receipt": RECEIPT_ID,
                "fixture": {
                    "path": args.fixture,
                    "sha256": sha256_bytes(fixture_path.read_bytes()),
                    "description": parsed["description"],
                },
                "summary": summarize_entries(entries),
                "cases": entries,
            }
            text = canonical_pretty(report)
            if args.out:
                out_path = Path(args.out)
                if not out_path.is_absolute():
                    out_path = root / out_path
                guard_path(out_path)
                out_path.write_text(text, encoding="utf-8")
            else:
                sys.stdout.write(text)
            return 0
        if args.command == "verify":
            report_path = Path(args.report)
            if not report_path.is_absolute():
                report_path = root / report_path
            doc = load_json_strict(report_path)
            verify_report(doc, root)
            s = doc["summary"]
            print(
                f"modular_arith: verified cases={s['cases']} ok={s['ok']} refused={s['refused']} "
                f"sha256={sha256_canonical(doc)}"
            )
            return 0
        if args.command == "identify":
            p = parse_uint(args.modulus, "modulus")
            base = parse_base(args.base, "base")
            w = parse_small_int(args.radix_bits, "radix_bits", minimum=1, maximum=MAX_BITS)
            cert = identify_modulus(p, base, w)
            _print_result(cert)
            return 0
        if args.command == "execute":
            req_path = Path(args.request)
            if not req_path.is_absolute():
                req_path = root / req_path
            req = load_json_strict(req_path)
            try:
                cert = execute_request(req)
                _print_result({"status": "ok", "certificate": cert})
                return 0
            except Refusal as exc:
                _print_result({"status": "refused", "refusal": exc.as_dict()})
                return 3
        parser.print_help()
        return 2
    except Refusal as exc:
        print(f"modular_arith: REFUSED {exc.code} {canonical_json(exc.detail)}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
