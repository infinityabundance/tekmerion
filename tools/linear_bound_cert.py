#!/usr/bin/env python3
"""Certified linear inequality bounds with exact Farkas multipliers (T11.118.14 / XCII.756).

This is a standalone, offline, typed prototype extending the relational
equality certificate architecture to linear inequality bounds.  For a rational
linear system

    A x = b ,   C x <= d

and a target bound

    q^T x <= u

it constructs exact rational multipliers ``lambda`` (for the equalities) and
``mu`` (for the inequalities) satisfying

    A^T lambda + C^T mu = q ,
    mu >= 0 ,
    b^T lambda + d^T mu <= u ,

together with an exact feasible point witness ``x0`` satisfying ``A x0 = b``
and ``C x0 <= d``.  A bound certificate is accepted only when an independent
exact replay verifies the feasible witness, the nonnegative multiplier signs,
the exact coefficient identity for every variable, the derived bound
inequality, the canonical grammar, and the SHA-256 payload digest.  There is
no floating point and no solver output is trusted without that replay.

The synthesis path uses exact rational Phase-I simplex (Bland's rule) over
``fractions.Fraction`` for:
* primal feasibility (produces the feasible witness or triggers a Farkas
  infeasibility search);
* dual multiplier feasibility (produces ``lambda``, ``mu`` and the slack
  ``u - (b^T lambda + d^T mu) >= 0``);
* a Farkas infeasibility certificate ``A^T lambda + C^T mu = 0``,
  ``mu >= 0``, ``b^T lambda + d^T mu < 0`` when the system is infeasible;
* an unbounded-direction witness ``A r = 0``, ``C r <= 0``, ``q^T r >= 1``
  when the feasible system has no upper bound on the target.

Correlated variables are retained as a joint linear polyhedron; no interval
abstraction is used anywhere.  A correlated equality such as ``x - y = 0``
combined with ``x <= 3`` derives ``y <= 3`` by exact substitution.

Formal fragment and limits
--------------------------
* Exact fragment: rational linear equalities and non-strict linear
  inequalities over finitely many free rational variables (the linear
  rational LP/Farkas fragment).  All constraints and targets must be linear
  with rational coefficients; every construction result is checked exactly.
* Not covered: nonlinear arithmetic (products, carries as bilinear terms,
  quotients defined by floor/mod), modular or integer congruences, strict
  inequalities, mixed-integer/disjunctive reasoning, quantified formulas, and
  any completeness claim for nonlinear/modular/integer obligations.  Bounds
  whose derivation needs nonlinear or integrality reasoning are outside this
  engine and are refused as outside the fragment when they cannot be written
  as linear rational constraints.
* Standalone prototype, not a proved checker and not wired into
  ``src/tools/arith_derive/**``, the emitter or the kernel verdict path.  The
  exact remaining integration blocker is described in the receipt.

The tool reads only explicit fixture/system files, never human proof files or
``.bench`` proof trees, and makes no coverage, reserve, admission, soundness,
or HOL/kernel timing claim.

Usage
-----
    python3 tools/linear_bound_cert.py solve SYSTEM [--out CERT] [--json]
    python3 tools/linear_bound_cert.py verify CERT [--json]
    python3 tools/linear_bound_cert.py native CERT
    python3 tools/linear_bound_cert.py run FIXTURE [--out REPORT]
    python3 tools/linear_bound_cert.py verify-report REPORT [--root DIR]
    python3 tools/linear_bound_cert.py --check
    python3 tools/linear_bound_cert.py bench SYSTEM --iterations N
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
import time
from fractions import Fraction
from pathlib import Path
from typing import Any, Sequence

ROOT_DEFAULT = Path(__file__).resolve().parent.parent
TASK = "T11.118.14"
RECEIPT_ID = "XCII.756"

SCHEMA_CERT = "tekmerion-linear-bound-cert/v1"
CLAIM_CERT = "claim=linear-inequality-bound"
SCHEMA_SYSTEM = "tekmerion-linear-bound-system/v1"
CLAIM_SYSTEM = "claim=linear-inequality-system"
SCHEMA_FIXTURE = "tekmerion.linear-bound-fixture/v1"
SCHEMA_REPORT = "tekmerion.linear-bound-report/v1"
NATIVE_HEADER = "tekmerion-native-arith-cert/v1"
NATIVE_CLAIM = "claim=scaled-linear-identity"

DEFAULT_FIXTURE = Path("research/fixtures/linear-bounds/cases.json")
DEFAULT_RESULTS = Path("research/receipts/xcii756-linear-bound-cert-results.json")

MAX_ATOM_LEN = 128
MAX_VARS = 64
MAX_CONSTRAINTS = 256
MAX_ITERATIONS = 50000

ATOM_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
IDENT_RE = re.compile(r"[a-z0-9_]+")
UINT_RE = re.compile(r"0|[1-9][0-9]*")
RAT_RE = re.compile(r"(-?(?:0|[1-9][0-9]*))/([1-9][0-9]*)")
DIGEST_RE = re.compile(r"[0-9a-f]{64}")


class Refusal(Exception):
    """A typed refusal with a stable code and JSON-serialisable detail."""

    def __init__(self, code: str, detail: Any = None):
        super().__init__(code)
        self.code = code
        self.detail = detail

    def as_dict(self) -> dict[str, Any]:
        out: dict[str, Any] = {"code": self.code}
        if self.detail is not None:
            out["detail"] = self.detail
        return out


def refuse(code: str, detail: Any = None) -> None:
    raise Refusal(code, detail)


# ---------------------------------------------------------------------------
# Input path guard and strict JSON.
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
    return json.dumps(obj, indent=2, sort_keys=True, ensure_ascii=True) + "\n"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_canonical(obj: Any) -> str:
    return sha256_bytes(canonical_json(obj).encode("utf-8"))


def expect_keys(obj: Any, required: set[str], optional: set[str], label: str) -> dict:
    if not isinstance(obj, dict):
        refuse("MalformedInput", {"field": label, "reason": "not an object"})
    keys = set(obj.keys())
    missing = sorted(required - keys)
    if missing:
        refuse("MalformedInput", {"field": label, "missing": missing})
    extra = sorted(keys - required - optional)
    if extra:
        refuse("MalformedInput", {"field": label, "extra": extra})
    return obj


# ---------------------------------------------------------------------------
# Exact rationals and canonical forms.
# ---------------------------------------------------------------------------


def frac_token(value: Fraction) -> str:
    return f"{value.numerator}/{value.denominator}"


def parse_rat_token(token: str, label: str = "rational") -> Fraction:
    if not isinstance(token, str):
        refuse("Malformed", {"field": label, "reason": "not a string"})
    match = RAT_RE.fullmatch(token)
    if not match:
        refuse("Malformed", {"field": label, "token": token})
    num = int(match.group(1))
    den = int(match.group(2))
    if den <= 0:
        refuse("Malformed", {"field": label, "token": token})
    value = Fraction(num, den)
    if frac_token(value) != token:
        refuse("NonCanonical", {"field": label, "token": token, "canonical": frac_token(value)})
    return value


def parse_uint_token(token: str, label: str) -> int:
    if not isinstance(token, str) or not UINT_RE.fullmatch(token):
        refuse("Malformed", {"field": label, "token": token})
    return int(token)


def parse_atom(token: str, label: str) -> str:
    if (
        not isinstance(token, str)
        or not ATOM_RE.fullmatch(token)
        or len(token) > MAX_ATOM_LEN
    ):
        refuse("Malformed", {"field": label, "atom": token})
    return token


def lhs_token(form: dict[str, Fraction]) -> str:
    if not form:
        return "0/1"
    return " ".join(f"{atom}={frac_token(form[atom])}" for atom in sorted(form))


def parse_lhs_tokens(tokens: list[str], vars_set: set[str], label: str) -> dict[str, Fraction]:
    if not tokens:
        refuse("Malformed", {"field": label, "reason": "empty lhs"})
    if tokens == ["0/1"]:
        return {}
    form: dict[str, Fraction] = {}
    previous: str | None = None
    for token in tokens:
        if token == "0/1" or "=" not in token:
            refuse("Malformed", {"field": label, "token": token})
        pieces = token.split("=")
        if len(pieces) != 2:
            refuse("Malformed", {"field": label, "token": token})
        atom = parse_atom(pieces[0], label)
        if atom not in vars_set:
            refuse("Malformed", {"field": label, "reason": "undeclared variable", "atom": atom})
        if previous is not None and atom <= previous:
            refuse("NonCanonical", {"field": label, "reason": "atoms not ascending/unique", "atom": atom})
        previous = atom
        coeff = parse_rat_token(pieces[1], f"{label}.{atom}")
        if coeff == 0:
            refuse("NonCanonical", {"field": label, "reason": "zero coefficient must be omitted", "atom": atom})
        form[atom] = coeff
    return form


def form_dot(form: dict[str, Fraction], assignment: dict[str, Fraction]) -> Fraction:
    total = Fraction(0)
    for atom, coeff in form.items():
        total += coeff * assignment.get(atom, Fraction(0))
    return total


def check_lf_document(text: str, min_lines: int = 1) -> list[str]:
    if not isinstance(text, str) or not text:
        refuse("Malformed", {"line": 1, "detail": "empty input"})
    if "\r" in text:
        refuse("Malformed", {"line": 1, "detail": "carriage return is not permitted (LF only)"})
    if not text.endswith("\n"):
        refuse("Malformed", {"line": 1, "detail": "missing trailing newline"})
    body = text[:-1]
    if "\n\n" in body:
        refuse("Malformed", {"line": 1, "detail": "blank line is not permitted"})
    lines = body.split("\n")
    if len(lines) < min_lines:
        refuse("Malformed", {"line": len(lines), "detail": "too few lines"})
    for index, line in enumerate(lines, 1):
        if line == "":
            refuse("Malformed", {"line": index, "detail": "empty line"})
        if "\t" in line or "  " in line or line.startswith(" ") or line.endswith(" "):
            refuse("Malformed", {"line": index, "detail": "non-canonical whitespace"})
    return lines


def build_vars_line(vars_list: Sequence[str]) -> str:
    return "vars=" + " ".join(vars_list)


def parse_vars_line(line: str, number: int) -> list[str]:
    if not line.startswith("vars="):
        refuse("Malformed", {"line": number, "detail": "expected vars=<atom> ..."})
    raw = line[len("vars="):]
    if raw == "":
        refuse("Malformed", {"line": number, "detail": "empty variable list"})
    tokens = raw.split(" ")
    atoms = [parse_atom(tok, f"line {number}") for tok in tokens]
    if len(atoms) > MAX_VARS:
        refuse("InputTooLarge", {"field": "vars", "count": len(atoms), "max": MAX_VARS})
    if atoms != sorted(atoms) or len(set(atoms)) != len(atoms):
        refuse("NonCanonical", {"line": number, "detail": "variables must be sorted and unique"})
    return atoms


def parse_constraint_line(
    line: str,
    number: int,
    kind: str,
    index: int,
    vars_set: set[str],
) -> dict[str, Any]:
    prefix = f"{kind}=e{index} " if kind == "equality" else f"{kind}=i{index} "
    if not line.startswith(prefix):
        refuse("Malformed", {"line": number, "detail": f"expected {prefix!r}"})
    rest = line[len(prefix):]
    separator = " = " if kind == "equality" else " <= "
    if rest.count(separator) != 1:
        refuse("Malformed", {"line": number, "detail": f"expected single {separator!r}"})
    left, right = rest.split(separator, 1)
    form = parse_lhs_tokens(left.split(" "), vars_set, f"line {number}")
    rhs = parse_rat_token(right, f"line {number}.rhs")
    return {"id": f"e{index}" if kind == "equality" else f"i{index}", "form": form, "rhs": rhs}


class BoundSystem:
    def __init__(
        self,
        vars_list: list[str],
        equalities: list[dict[str, Any]],
        inequalities: list[dict[str, Any]],
        target_form: dict[str, Fraction],
        target_rhs: Fraction,
    ) -> None:
        self.vars = vars_list
        self.equalities = equalities
        self.inequalities = inequalities
        self.target_form = target_form
        self.target_rhs = target_rhs

    def vars_set(self) -> set[str]:
        return set(self.vars)


def _system_lines(
    vars_list: list[str],
    equalities: list[dict[str, Any]],
    inequalities: list[dict[str, Any]],
    target_form: dict[str, Fraction],
    target_rhs: Fraction,
) -> list[str]:
    lines = [
        SCHEMA_SYSTEM,
        CLAIM_SYSTEM,
        build_vars_line(vars_list),
        f"equalities={len(equalities)}",
    ]
    for item in equalities:
        lines.append(
            f"equality={item['id']} {lhs_token(item['form'])} = {frac_token(item['rhs'])}"
        )
    lines.append(f"inequalities={len(inequalities)}")
    for item in inequalities:
        lines.append(
            f"inequality={item['id']} {lhs_token(item['form'])} <= {frac_token(item['rhs'])}"
        )
    lines.append(f"target {lhs_token(target_form)} <= {frac_token(target_rhs)}")
    return lines


def parse_system_text(text: str) -> BoundSystem:
    lines = check_lf_document(text, 5)
    if lines[0] != SCHEMA_SYSTEM:
        refuse("UnsupportedHeader", {"found": lines[0]})
    if lines[1] != CLAIM_SYSTEM:
        refuse("UnsupportedClaim", {"found": lines[1]})
    vars_list = parse_vars_line(lines[2], 3)
    vars_set = set(vars_list)
    if not lines[3].startswith("equalities="):
        refuse("Malformed", {"line": 4, "detail": "expected equalities=<n>"})
    m = parse_uint_token(lines[3][len("equalities="):], "line 4")
    if m > MAX_CONSTRAINTS:
        refuse("InputTooLarge", {"field": "equalities", "count": m, "max": MAX_CONSTRAINTS})
    cursor = 4
    if len(lines) < cursor + m + 2:
        refuse("Malformed", {"line": len(lines), "detail": "truncated system"})
    equalities = []
    for i in range(m):
        equalities.append(parse_constraint_line(lines[cursor], cursor + 1, "equality", i, vars_set))
        cursor += 1
    if not lines[cursor].startswith("inequalities="):
        refuse("Malformed", {"line": cursor + 1, "detail": "expected inequalities=<n>"})
    k = parse_uint_token(lines[cursor][len("inequalities="):], f"line {cursor + 1}")
    if k > MAX_CONSTRAINTS:
        refuse("InputTooLarge", {"field": "inequalities", "count": k, "max": MAX_CONSTRAINTS})
    cursor += 1
    if len(lines) < cursor + k + 1:
        refuse("Malformed", {"line": len(lines), "detail": "truncated inequalities"})
    inequalities = []
    for j in range(k):
        inequalities.append(
            parse_constraint_line(lines[cursor], cursor + 1, "inequality", j, vars_set)
        )
        cursor += 1
    target_line = lines[cursor]
    cursor += 1
    if not target_line.startswith("target "):
        refuse("Malformed", {"line": cursor, "detail": "expected target <lhs> <= <rhs>"})
    rest = target_line[len("target "):]
    if rest.count(" <= ") != 1:
        refuse("Malformed", {"line": cursor, "detail": "target must contain single ' <= '"})
    left, right = rest.split(" <= ", 1)
    target_form = parse_lhs_tokens(left.split(" "), vars_set, f"line {cursor}")
    target_rhs = parse_rat_token(right, f"line {cursor}.rhs")
    if cursor != len(lines):
        refuse("Malformed", {"line": cursor + 1, "detail": "unexpected trailing lines"})
    rendered = "\n".join(_system_lines(vars_list, equalities, inequalities, target_form, target_rhs)) + "\n"
    if rendered != text:
        refuse("NonCanonical", {"detail": "system text is not canonical"})
    return BoundSystem(vars_list, equalities, inequalities, target_form, target_rhs)


# ---------------------------------------------------------------------------
# Exact rational LP feasibility (Phase-I simplex, Bland's rule).
# ---------------------------------------------------------------------------


def lp_feasible(
    matrix: list[list[Fraction]],
    rhs: list[Fraction],
    ncols: int,
    *,
    max_iters: int = MAX_ITERATIONS,
) -> tuple[list[Fraction] | None, dict[str, int]]:
    """Solve ``M z = rhs, z >= 0`` exactly; return ``(z, stats)`` or ``(None, stats)``.

    Uses a two-phase-free Phase-I simplex on ``sum(a_i)`` with artificial
    variables and Bland's smallest-index rule.  Every entry is an exact
    ``Fraction``.  The Phase-I objective is zero exactly when the system is
    feasible.
    """
    m = len(matrix)
    stats = {"rows": m, "cols": ncols, "pivots": 0}
    if len(rhs) != m:
        refuse("SolverFailure", {"detail": "matrix/rhs row mismatch"})
    if m == 0:
        return [Fraction(0)] * ncols, stats
    total = ncols + m
    T: list[list[Fraction]] = []
    for i in range(m):
        if len(matrix[i]) != ncols:
            refuse("SolverFailure", {"detail": "matrix column mismatch"})
        row = [Fraction(x) for x in matrix[i]]
        value = Fraction(rhs[i])
        if value < 0:
            row = [-x for x in row]
            value = -value
        basis_row = row + [Fraction(1 if j == i else 0) for j in range(m)] + [value]
        T.append(basis_row)
    # Reduced costs for c = (0,...,0,1,...,1); initially B = I.
    obj = [Fraction(0)] * total
    for j in range(ncols):
        obj[j] = -sum(T[i][j] for i in range(m))
    for j in range(ncols, total):
        obj[j] = Fraction(1) - sum(T[i][j] for i in range(m))
    basis = [ncols + i for i in range(m)]
    iterations = 0
    while True:
        enter = None
        for j in range(total):
            if obj[j] < 0:
                enter = j
                break
        if enter is None:
            break
        iterations += 1
        if iterations > max_iters:
            refuse("Exhausted", {"stage": "simplex", "max_iterations": max_iters})
        leave = None
        best: Fraction | None = None
        for i in range(m):
            coeff = T[i][enter]
            if coeff > 0:
                theta = T[i][-1] / coeff
                if (
                    leave is None
                    or best is None
                    or theta < best
                    or (theta == best and basis[i] < basis[leave])
                ):
                    best = theta
                    leave = i
        if leave is None:
            refuse("SolverFailure", {"stage": "ratio-test", "entering": enter})
        stats["pivots"] = stats.get("pivots", 0) + 1
        pivot = T[leave][enter]
        T[leave] = [x / pivot for x in T[leave]]
        for i in range(m):
            if i == leave:
                continue
            factor = T[i][enter]
            if factor != 0:
                T[i] = [T[i][j] - factor * T[leave][j] for j in range(total + 1)]
        factor = obj[enter]
        if factor != 0:
            obj = [obj[j] - factor * T[leave][j] for j in range(total)]
        basis[leave] = enter
    value = Fraction(0)
    for i in range(m):
        if basis[i] >= ncols:
            value += T[i][-1]
    if value != 0:
        return None, stats
    z = [Fraction(0)] * ncols
    for i in range(m):
        if basis[i] < ncols:
            z[basis[i]] = T[i][-1]
    for entry in z:
        if entry < 0:
            refuse("SolverFailure", {"detail": "negative variable in solution"})
    # Exact precondition check against the original equations.
    for i in range(m):
        lhs = sum(Fraction(matrix[i][j]) * z[j] for j in range(ncols))
        if lhs != Fraction(rhs[i]):
            refuse("SolverFailure", {"detail": "replayed primal equation mismatch", "row": i})
    return z, stats


# ---------------------------------------------------------------------------
# Bound synthesis: primal witness, Farkas infeasibility, dual multipliers, rays.
# ---------------------------------------------------------------------------


def _cardinality(system: BoundSystem) -> tuple[int, int, int]:
    n = len(system.vars)
    m = len(system.equalities)
    k = len(system.inequalities)
    return n, m, k


def _eq_matrix(system: BoundSystem) -> list[list[Fraction]]:
    n, m, _ = _cardinality(system)
    rows = []
    for item in system.equalities:
        rows.append([item["form"].get(var, Fraction(0)) for var in system.vars])
    assert len(rows) == m and all(len(r) == n for r in rows)
    return rows


def _ineq_matrix(system: BoundSystem) -> list[list[Fraction]]:
    n, _, k = _cardinality(system)
    rows = []
    for item in system.inequalities:
        rows.append([item["form"].get(var, Fraction(0)) for var in system.vars])
    assert len(rows) == k and all(len(r) == n for r in rows)
    return rows


def _rhs(system: BoundSystem) -> tuple[list[Fraction], list[Fraction]]:
    return (
        [item["rhs"] for item in system.equalities],
        [item["rhs"] for item in system.inequalities],
    )


def find_primal_witness(system: BoundSystem) -> tuple[dict[str, Fraction] | None, dict[str, Any]]:
    n, m, k = _cardinality(system)
    A = _eq_matrix(system)
    C = _ineq_matrix(system)
    b, d = _rhs(system)
    # Variables: x+ (n), x- (n), inequality slacks (k); total 2n + k.
    ncols = 2 * n + k
    matrix: list[list[Fraction]] = []
    rhs: list[Fraction] = []
    for i in range(m):
        matrix.append(A[i] + [-x for x in A[i]] + [Fraction(0)] * k)
        rhs.append(b[i])
    for j in range(k):
        row = C[j] + [-x for x in C[j]] + [Fraction(0)] * k
        row[2 * n + j] = Fraction(1)
        matrix.append(row)
        rhs.append(d[j])
    z, stats = lp_feasible(matrix, rhs, ncols)
    stats = {"primal": stats}
    if z is None:
        return None, stats
    witness = {system.vars[i]: z[i] - z[n + i] for i in range(n)}
    return witness, stats


def find_farkas_infeasibility(system: BoundSystem) -> tuple[dict[str, Fraction] | None, dict[str, Any]]:
    n, m, k = _cardinality(system)
    A = _eq_matrix(system)
    C = _ineq_matrix(system)
    b, d = _rhs(system)
    # Variables: lambda+ (m), lambda- (m), mu (k), slack t (1).
    ncols = 2 * m + k + 1
    matrix: list[list[Fraction]] = []
    rhs: list[Fraction] = []
    for v in range(n):
        row = [Fraction(0)] * ncols
        for i in range(m):
            row[i] = A[i][v]
            row[m + i] = -A[i][v]
        for j in range(k):
            row[2 * m + j] = C[j][v]
        matrix.append(row)
        rhs.append(Fraction(0))
    row = [Fraction(0)] * ncols
    for i in range(m):
        row[i] = b[i]
        row[m + i] = -b[i]
    for j in range(k):
        row[2 * m + j] = d[j]
    row[2 * m + k] = Fraction(1)
    matrix.append(row)
    rhs.append(Fraction(-1))
    z, stats = lp_feasible(matrix, rhs, ncols)
    stats = {"farkas": stats}
    if z is None:
        return None, stats
    lambdas = {f"e{i}": z[i] - z[m + i] for i in range(m)}
    mus = {f"i{j}": z[2 * m + j] for j in range(k)}
    return {"lambda": lambdas, "mu": mus}, stats


def find_dual_bound(
    system: BoundSystem,
) -> tuple[tuple[list[Fraction], list[Fraction], Fraction] | None, dict[str, Any]]:
    n, m, k = _cardinality(system)
    A = _eq_matrix(system)
    C = _ineq_matrix(system)
    b, d = _rhs(system)
    q = [system.target_form.get(var, Fraction(0)) for var in system.vars]
    u = system.target_rhs
    # Variables: lambda+ (m), lambda- (m), mu (k), bound slack s (1).
    ncols = 2 * m + k + 1
    matrix: list[list[Fraction]] = []
    rhs: list[Fraction] = []
    for v in range(n):
        row = [Fraction(0)] * ncols
        for i in range(m):
            row[i] = A[i][v]
            row[m + i] = -A[i][v]
        for j in range(k):
            row[2 * m + j] = C[j][v]
        matrix.append(row)
        rhs.append(q[v])
    row = [Fraction(0)] * ncols
    for i in range(m):
        row[i] = b[i]
        row[m + i] = -b[i]
    for j in range(k):
        row[2 * m + j] = d[j]
    row[2 * m + k] = Fraction(1)
    matrix.append(row)
    rhs.append(u)
    z, stats = lp_feasible(matrix, rhs, ncols)
    stats = {"dual": stats}
    if z is None:
        return None, stats
    lambdas = [z[i] - z[m + i] for i in range(m)]
    mus = [z[2 * m + j] for j in range(k)]
    slack = z[2 * m + k]
    return (lambdas, mus, slack), stats


def find_unbounded_ray(system: BoundSystem) -> tuple[dict[str, Fraction] | None, dict[str, Any]]:
    n, m, k = _cardinality(system)
    A = _eq_matrix(system)
    C = _ineq_matrix(system)
    q = [system.target_form.get(var, Fraction(0)) for var in system.vars]
    # Variables: r+ (n), r- (n), inequality slacks (k), excess e (1).
    ncols = 2 * n + k + 1
    matrix: list[list[Fraction]] = []
    rhs: list[Fraction] = []
    for i in range(m):
        matrix.append(A[i] + [-x for x in A[i]] + [Fraction(0)] * k + [Fraction(0)])
        rhs.append(Fraction(0))
    for j in range(k):
        row = C[j] + [-x for x in C[j]] + [Fraction(0)] * k + [Fraction(0)]
        row[2 * n + j] = Fraction(1)
        matrix.append(row)
        rhs.append(Fraction(0))
    row = q + [-x for x in q] + [Fraction(0)] * k + [Fraction(-1)]
    matrix.append(row)
    rhs.append(Fraction(1))
    z, stats = lp_feasible(matrix, rhs, ncols)
    stats = {"ray": stats}
    if z is None:
        return None, stats
    ray = {system.vars[i]: z[i] - z[n + i] for i in range(n)}
    return ray, stats


def _assignment_dot(form: dict[str, Fraction], values: dict[str, Fraction]) -> Fraction:
    total = Fraction(0)
    for atom, coeff in form.items():
        total += coeff * values.get(atom, Fraction(0))
    return total


def verify_witness(system: BoundSystem, witness: dict[str, Fraction]) -> None:
    for index, item in enumerate(system.equalities):
        got = _assignment_dot(item["form"], witness)
        if got != item["rhs"]:
            refuse(
                "WitnessViolation",
                {
                    "relation": item["id"],
                    "kind": "equality",
                    "lhs": frac_token(got),
                    "rhs": frac_token(item["rhs"]),
                },
            )
    for index, item in enumerate(system.inequalities):
        got = _assignment_dot(item["form"], witness)
        if got > item["rhs"]:
            refuse(
                "WitnessViolation",
                {
                    "relation": item["id"],
                    "kind": "inequality",
                    "lhs": frac_token(got),
                    "rhs": frac_token(item["rhs"]),
                },
            )


def verify_multipliers(
    system: BoundSystem,
    lambdas: list[Fraction],
    mus: list[Fraction],
) -> Fraction:
    m = len(system.equalities)
    k = len(system.inequalities)
    if len(lambdas) != m or len(mus) != k:
        refuse("Malformed", {"detail": "multiplier count mismatch"})
    for j, mu in enumerate(mus):
        if mu < 0:
            refuse(
                "NegativeMultiplier",
                {"id": f"i{j}", "value": frac_token(mu)},
            )
    for var in system.vars:
        computed = Fraction(0)
        for i, item in enumerate(system.equalities):
            computed += lambdas[i] * item["form"].get(var, Fraction(0))
        for j, item in enumerate(system.inequalities):
            computed += mus[j] * item["form"].get(var, Fraction(0))
        expected = system.target_form.get(var, Fraction(0))
        if computed != expected:
            refuse(
                "CoefficientMismatch",
                {
                    "variable": var,
                    "computed": frac_token(computed),
                    "expected": frac_token(expected),
                },
            )
    derived = Fraction(0)
    for i, item in enumerate(system.equalities):
        derived += lambdas[i] * item["rhs"]
    for j, item in enumerate(system.inequalities):
        derived += mus[j] * item["rhs"]
    if derived > system.target_rhs:
        refuse(
            "BoundViolation",
            {
                "derived": frac_token(derived),
                "target": frac_token(system.target_rhs),
            },
        )
    return derived


# ---------------------------------------------------------------------------
# Certificates: canonical text, digest, independent verifier.
# ---------------------------------------------------------------------------


def certificate_payload(
    system: BoundSystem,
    witness: dict[str, Fraction],
    lambdas: list[Fraction],
    mus: list[Fraction],
) -> str:
    body_lines = _system_lines(
        system.vars,
        system.equalities,
        system.inequalities,
        system.target_form,
        system.target_rhs,
    )
    lines = [SCHEMA_CERT, CLAIM_CERT, build_vars_line(system.vars)]
    lines.append(
        "witness " + " ".join(f"{var}={frac_token(witness[var])}" for var in system.vars)
    )
    # Skip the input-system header, claim and vars lines.
    lines.extend(body_lines[3:])
    for i, value in enumerate(lambdas):
        lines.append(f"lambda=e{i} {frac_token(value)}")
    for j, value in enumerate(mus):
        lines.append(f"mu=i{j} {frac_token(value)}")
    return "\n".join(lines) + "\n"


def certificate_text(
    system: BoundSystem,
    witness: dict[str, Fraction],
    lambdas: list[Fraction],
    mus: list[Fraction],
) -> str:
    payload = certificate_payload(system, witness, lambdas, mus)
    digest = sha256_bytes(payload.encode("utf-8"))
    return f"{payload}digest=sha256:{digest}\n"


def _parse_witness_line(line: str, number: int, vars_list: list[str]) -> dict[str, Fraction]:
    if not line.startswith("witness "):
        refuse("Malformed", {"line": number, "detail": "expected witness <atom=rat> ..."})
    tokens = line[len("witness "):].split(" ")
    if len(tokens) != len(vars_list):
        refuse("Malformed", {"line": number, "detail": "witness must assign every variable"})
    witness: dict[str, Fraction] = {}
    for token, expected_atom in zip(tokens, vars_list):
        if "=" not in token:
            refuse("Malformed", {"line": number, "token": token})
        atom_token, rat_token = token.split("=", 1)
        atom = parse_atom(atom_token, f"line {number}")
        if atom != expected_atom:
            refuse(
                "NonCanonical",
                {"line": number, "detail": "witness atoms must follow vars order", "atom": atom},
            )
        witness[atom] = parse_rat_token(rat_token, f"line {number}.{atom}")
    return witness


def parse_certificate_text(text: str) -> dict[str, Any]:
    lines = check_lf_document(text, 8)
    if lines[0] != SCHEMA_CERT:
        refuse("UnsupportedHeader", {"found": lines[0]})
    if lines[1] != CLAIM_CERT:
        refuse("UnsupportedClaim", {"found": lines[1]})
    digest_line = lines[-1]
    if not digest_line.startswith("digest=sha256:"):
        refuse("Malformed", {"line": len(lines), "detail": "expected digest=sha256:<hex>"})
    declared = digest_line[len("digest=sha256:"):]
    if not DIGEST_RE.fullmatch(declared):
        refuse("Malformed", {"line": len(lines), "detail": "digest must be 64 lowercase hex"})
    payload = "\n".join(lines[:-1]) + "\n"
    computed = sha256_bytes(payload.encode("utf-8"))
    if computed != declared:
        refuse("DigestMismatch", {"declared": declared, "computed": computed})

    cursor = 2
    vars_list = parse_vars_line(lines[cursor], cursor + 1)
    cursor += 1
    vars_set = set(vars_list)
    witness = _parse_witness_line(lines[cursor], cursor + 1, vars_list)
    cursor += 1
    if cursor >= len(lines) or not lines[cursor].startswith("equalities="):
        refuse("Malformed", {"line": cursor + 1, "detail": "expected equalities=<n>"})
    m = parse_uint_token(lines[cursor][len("equalities="):], f"line {cursor + 1}")
    if m > MAX_CONSTRAINTS:
        refuse("InputTooLarge", {"field": "equalities", "count": m, "max": MAX_CONSTRAINTS})
    cursor += 1
    if len(lines) < cursor + m + 1:
        refuse("Malformed", {"line": len(lines), "detail": "truncated equalities"})
    equalities = []
    for i in range(m):
        equalities.append(parse_constraint_line(lines[cursor], cursor + 1, "equality", i, vars_set))
        cursor += 1
    if cursor >= len(lines) or not lines[cursor].startswith("inequalities="):
        refuse("Malformed", {"line": cursor + 1, "detail": "expected inequalities=<n>"})
    k = parse_uint_token(lines[cursor][len("inequalities="):], f"line {cursor + 1}")
    if k > MAX_CONSTRAINTS:
        refuse("InputTooLarge", {"field": "inequalities", "count": k, "max": MAX_CONSTRAINTS})
    cursor += 1
    if len(lines) < cursor + k + 2:
        refuse("Malformed", {"line": len(lines), "detail": "truncated inequalities/target"})
    inequalities = []
    for j in range(k):
        inequalities.append(
            parse_constraint_line(lines[cursor], cursor + 1, "inequality", j, vars_set)
        )
        cursor += 1
    target_line = lines[cursor]
    cursor += 1
    if not target_line.startswith("target "):
        refuse("Malformed", {"line": cursor, "detail": "expected target <lhs> <= <rhs>"})
    rest = target_line[len("target "):]
    if rest.count(" <= ") != 1:
        refuse("Malformed", {"line": cursor, "detail": "target must contain single ' <= '"})
    left, right = rest.split(" <= ", 1)
    target_form = parse_lhs_tokens(left.split(" "), vars_set, f"line {cursor}")
    target_rhs = parse_rat_token(right, f"line {cursor}.rhs")
    lambdas: list[Fraction] = []
    for i in range(m):
        prefix = f"lambda=e{i} "
        if cursor >= len(lines) or not lines[cursor].startswith(prefix):
            refuse("Malformed", {"line": cursor + 1, "detail": f"expected {prefix!r}"})
        token = lines[cursor][len(prefix):]
        if token == "" or " " in token:
            refuse("Malformed", {"line": cursor + 1, "detail": "bad lambda token"})
        lambdas.append(parse_rat_token(token, f"line {cursor + 1}.lambda"))
        cursor += 1
    mus: list[Fraction] = []
    for j in range(k):
        prefix = f"mu=i{j} "
        if cursor >= len(lines) or not lines[cursor].startswith(prefix):
            refuse("Malformed", {"line": cursor + 1, "detail": f"expected {prefix!r}"})
        token = lines[cursor][len(prefix):]
        if token == "" or " " in token:
            refuse("Malformed", {"line": cursor + 1, "detail": "bad mu token"})
        mus.append(parse_rat_token(token, f"line {cursor + 1}.mu"))
        cursor += 1
    if cursor != len(lines) - 1:
        refuse("Malformed", {"line": cursor + 1, "detail": "unexpected trailing lines"})
    system = BoundSystem(vars_list, equalities, inequalities, target_form, target_rhs)
    rendered = certificate_payload(system, witness, lambdas, mus)
    if rendered != payload:
        refuse("NonCanonical", {"detail": "certificate text is not canonical"})
    return {
        "system": system,
        "witness": witness,
        "lambda": lambdas,
        "mu": mus,
        "digest": declared,
        "payload_bytes": len(payload.encode("utf-8")),
    }


def verify_certificate_text(text: str) -> dict[str, Any]:
    parsed = parse_certificate_text(text)
    system: BoundSystem = parsed["system"]
    witness = parsed["witness"]
    lambdas = parsed["lambda"]
    mus = parsed["mu"]
    verify_witness(system, witness)
    derived = verify_multipliers(system, lambdas, mus)
    return {
        "kind": "linear-inequality-bound",
        "vars": len(system.vars),
        "equalities": len(system.equalities),
        "inequalities": len(system.inequalities),
        "derived_bound": frac_token(derived),
        "target_bound": frac_token(system.target_rhs),
        "witness": {var: frac_token(witness[var]) for var in system.vars},
        "lambda": [frac_token(v) for v in lambdas],
        "mu": [frac_token(v) for v in mus],
        "digest": parsed["digest"],
        "payload_bytes": parsed["payload_bytes"],
    }


# ---------------------------------------------------------------------------
# Synthesis outcome.
# ---------------------------------------------------------------------------


def solve_system(system: BoundSystem) -> dict[str, Any]:
    n, m, k = _cardinality(system)
    witness, stats = find_primal_witness(system)
    if witness is None:
        farkas, fstats = find_farkas_infeasibility(system)
        stats.update(fstats)
        if farkas is None:
            refuse("Infeasible", {"detail": "system infeasible; no Farkas witness found", "ops": stats})
        # Independently verify the Farkas witness before reporting it.
        lambdas_map = farkas["lambda"]
        mus_map = farkas["mu"]
        A = _eq_matrix(system)
        C = _ineq_matrix(system)
        b, d = _rhs(system)
        for var_index, var in enumerate(system.vars):
            coeff = Fraction(0)
            for i in range(m):
                coeff += lambdas_map[f"e{i}"] * A[i][var_index]
            for j in range(k):
                coeff += mus_map[f"i{j}"] * C[j][var_index]
            if coeff != 0:
                refuse("SolverFailure", {"detail": "Farkas coefficient mismatch", "variable": var})
        for j in range(k):
            if mus_map[f"i{j}"] < 0:
                refuse("SolverFailure", {"detail": "Farkas negative multiplier", "id": f"i{j}"})
        constant = Fraction(0)
        for i in range(m):
            constant += lambdas_map[f"e{i}"] * b[i]
        for j in range(k):
            constant += mus_map[f"i{j}"] * d[j]
        if constant >= 0:
            refuse("SolverFailure", {"detail": "Farkas constant is not negative"})
        refuse(
            "Infeasible",
            {
                "lambda": {key: frac_token(value) for key, value in lambdas_map.items()},
                "mu": {key: frac_token(value) for key, value in mus_map.items()},
                "constant": frac_token(constant),
                "verified": True,
                "ops": stats,
            },
        )
    dual, dstats = find_dual_bound(system)
    stats.update(dstats)
    if dual is not None:
        lambdas, mus, slack = dual
        if slack < 0:
            refuse("SolverFailure", {"detail": "negative dual slack"})
        text = certificate_text(system, witness, lambdas, mus)
        verified = verify_certificate_text(text)
        return {
            "status": "certified",
            "certificate": text,
            "verified": verified,
            "ops": stats,
        }
    ray, rstats = find_unbounded_ray(system)
    stats.update(rstats)
    if ray is not None:
        # Independently verify the ray witness.
        A = _eq_matrix(system)
        C = _ineq_matrix(system)
        for i in range(m):
            lhs = sum(A[i][v] * ray[system.vars[v]] for v in range(n))
            if lhs != 0:
                refuse("SolverFailure", {"detail": "ray equality mismatch", "row": i})
        for j in range(k):
            lhs = sum(C[j][v] * ray[system.vars[v]] for v in range(n))
            if lhs > 0:
                refuse("SolverFailure", {"detail": "ray inequality mismatch", "row": j})
        gain = sum(system.target_form.get(var, Fraction(0)) * ray[var] for var in system.vars)
        if gain < 1:
            refuse("SolverFailure", {"detail": "ray target gain below 1"})
        refuse(
            "Unbounded",
            {
                "ray": {var: frac_token(ray[var]) for var in system.vars},
                "gain": frac_token(gain),
                "verified": True,
                "ops": stats,
            },
        )
    refuse(
        "NotCertified",
        {
            "detail": "feasible system; target is not implied by this linear system at the requested bound and no unbounded direction was found",
            "ops": stats,
        },
    )


# ---------------------------------------------------------------------------
# Native equality-certificate export (interoperates with native_arith_check.rs).
# ---------------------------------------------------------------------------


def _lcm(a: int, b: int) -> int:
    import math

    return abs(a * b) // math.gcd(a, b) if a and b else 0


def native_equality_certificate(text: str) -> str:
    parsed = parse_certificate_text(text)
    system: BoundSystem = parsed["system"]
    witness = parsed["witness"]
    lambdas = parsed["lambda"]
    mus = parsed["mu"]
    # The bound certificate must itself verify before exporting its equality part.
    verify_witness(system, witness)
    verify_multipliers(system, lambdas, mus)
    denom = 1
    for value in lambdas + mus:
        denom = _lcm(denom, value.denominator)
    if denom <= 0:
        refuse("SolverFailure", {"detail": "invalid denominator clearing scale"})
    # target form constant 0 plus coefficients q.
    target_tokens = ["0/1"] + [
        f"{var}={frac_token(system.target_form[var])}"
        for var in sorted(system.target_form)
    ]
    facts: list[str] = []
    coeffs: list[int] = []
    for item in system.equalities:
        tokens = ["0/1"] + [
            f"{atom}={frac_token(item['form'][atom])}" for atom in sorted(item["form"])
        ]
        facts.append(" ".join(tokens))
    for item in system.inequalities:
        tokens = ["0/1"] + [
            f"{atom}={frac_token(item['form'][atom])}" for atom in sorted(item["form"])
        ]
        facts.append(" ".join(tokens))
    for value in lambdas + mus:
        scaled = value * denom
        if scaled.denominator != 1:
            refuse("SolverFailure", {"detail": "denominator clearing failed"})
        coeffs.append(scaled.numerator)
    lines = [
        NATIVE_HEADER,
        NATIVE_CLAIM,
        f"scale={denom}",
        "target " + " ".join(target_tokens),
    ]
    for index, fact in enumerate(facts):
        lines.append(f"fact=f{index} {fact}")
    for index, coeff in enumerate(coeffs):
        lines.append(f"coeff=f{index} {coeff}")
    payload = "\n".join(lines) + "\n"
    digest = sha256_bytes(payload.encode("utf-8"))
    return f"{payload}digest=sha256:{digest}\n"


# ---------------------------------------------------------------------------
# Fixture report.
# ---------------------------------------------------------------------------


def parse_fixture(doc: Any) -> dict[str, Any]:
    doc = expect_keys(doc, {"schema", "description", "cases"}, set(), "fixture")
    if doc["schema"] != SCHEMA_FIXTURE:
        refuse("UnsupportedSchema", {"schema": doc["schema"]})
    if not isinstance(doc["description"], str) or not doc["description"]:
        refuse("MalformedFixture", {"field": "description"})
    cases = doc["cases"]
    if not isinstance(cases, list) or not cases:
        refuse("MalformedFixture", {"field": "cases"})
    seen: set[str] = set()
    parsed_cases = []
    for index, case in enumerate(cases):
        case = expect_keys(
            case,
            {"id", "source", "system", "expect"},
            set(),
            f"cases[{index}]",
        )
        case_id = case["id"]
        if not isinstance(case_id, str) or not IDENT_RE.fullmatch(case_id):
            refuse("MalformedFixture", {"field": f"cases[{index}].id"})
        if case_id in seen:
            refuse("DuplicateCaseId", {"id": case_id})
        seen.add(case_id)
        source = case["source"]
        if not isinstance(source, str) or not source:
            refuse("MalformedFixture", {"field": f"cases[{index}].source"})
        system_text = case["system"]
        if not isinstance(system_text, str):
            refuse("MalformedFixture", {"field": f"cases[{index}].system"})
        system = parse_system_text(system_text)
        expect = case["expect"]
        parsed_expect: dict[str, Any]
        if expect == "certified":
            parsed_expect = {"status": "certified"}
        elif isinstance(expect, dict):
            expect = expect_keys(expect, {"status", "refusal"}, set(), f"cases[{index}].expect")
            if expect["status"] != "refused" or not isinstance(expect["refusal"], str):
                refuse("MalformedFixture", {"field": f"cases[{index}].expect"})
            parsed_expect = {"status": "refused", "refusal": expect["refusal"]}
        else:
            refuse("MalformedFixture", {"field": f"cases[{index}].expect"})
        parsed_cases.append(
            {
                "id": case_id,
                "source": source,
                "system_text": system_text,
                "system": system,
                "expect": parsed_expect,
            }
        )
    return {"description": doc["description"], "cases": parsed_cases}


def build_case_entry(case: dict[str, Any]) -> dict[str, Any]:
    system: BoundSystem = case["system"]
    expect = case["expect"]
    try:
        outcome = solve_system(system)
    except Refusal as exc:
        if expect["status"] != "refused":
            refuse(
                "FixtureExpectationMismatch",
                {"id": case["id"], "expected": "certified", "actual": exc.code},
            )
        if expect["refusal"] != exc.code:
            refuse(
                "FixtureExpectationMismatch",
                {
                    "id": case["id"],
                    "expected": expect["refusal"],
                    "actual": exc.code,
                },
            )
        entry = {
            "id": case["id"],
            "source": case["source"],
            "status": "refused",
            "refusal": exc.as_dict(),
        }
    else:
        if expect["status"] != "certified":
            refuse(
                "FixtureExpectationMismatch",
                {"id": case["id"], "expected": expect, "actual": "certified"},
            )
        entry = {
            "id": case["id"],
            "source": case["source"],
            "status": "certified",
            "certificate": outcome["certificate"],
            "verified": outcome["verified"],
            "ops": outcome["ops"],
        }
    entry["digest"] = "sha256:" + sha256_canonical(entry)
    return entry


def summarize_entries(entries: list[dict[str, Any]]) -> dict[str, Any]:
    certified = 0
    refused = 0
    refusal_kinds: dict[str, int] = {}
    for entry in entries:
        if entry["status"] == "certified":
            certified += 1
        else:
            refused += 1
            code = entry["refusal"]["code"]
            refusal_kinds[code] = refusal_kinds.get(code, 0) + 1
    return {
        "cases": len(entries),
        "certified": certified,
        "refused": refused,
        "refusal_kinds": dict(sorted(refusal_kinds.items())),
    }


def build_report(root: Path, fixture_rel: Path = DEFAULT_FIXTURE) -> dict[str, Any]:
    fixture_path = root / fixture_rel
    doc = load_json_strict(fixture_path)
    parsed = parse_fixture(doc)
    fixture_bytes = fixture_path.read_bytes()
    entries = [build_case_entry(case) for case in parsed["cases"]]
    return {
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


def verify_entry(entry: Any) -> None:
    entry = expect_keys(entry, {"id", "source", "status", "digest"}, {"certificate", "verified", "ops", "refusal"}, "entry")
    if not isinstance(entry["id"], str):
        refuse("MalformedReport", {"field": "entry.id"})
    digest = entry["digest"]
    if not isinstance(digest, str) or not re.fullmatch(r"sha256:[0-9a-f]{64}", digest):
        refuse("DigestMismatch", {"field": "entry.digest", "reason": "malformed"})
    payload = {k: v for k, v in entry.items() if k != "digest"}
    expected = "sha256:" + sha256_canonical(payload)
    if digest != expected:
        refuse("DigestMismatch", {"field": "entry.digest", "entry": entry["id"]})
    status = entry["status"]
    if status == "certified":
        if "certificate" not in entry or "refusal" in entry:
            refuse("MalformedReport", {"field": "entry.status", "id": entry["id"]})
        parsed = parse_certificate_text(entry["certificate"])
        keyed = (
            entry["certificate"]
            == certificate_text(
                parsed["system"],
                parsed["witness"],
                parsed["lambda"],
                parsed["mu"],
            )
        )
        if not keyed:
            refuse("NonCanonical", {"field": "entry.certificate", "id": entry["id"]})
        verified = verify_certificate_text(entry["certificate"])
        if verified != entry.get("verified"):
            refuse("IdentityMismatch", {"field": "entry.verified", "id": entry["id"]})
    elif status == "refused":
        if "refusal" not in entry or "certificate" in entry:
            refuse("MalformedReport", {"field": "entry.status", "id": entry["id"]})
        refusal = entry["refusal"]
        if not isinstance(refusal, dict) or "code" not in refusal:
            refuse("MalformedReport", {"field": "entry.refusal", "id": entry["id"]})
    else:
        refuse("MalformedReport", {"field": "entry.status", "id": entry["id"]})


def verify_report(report: Any, root: Path | None = None) -> None:
    report = expect_keys(
        report,
        {"schema", "task", "receipt", "fixture", "summary", "cases"},
        set(),
        "report",
    )
    if report["schema"] != SCHEMA_REPORT:
        refuse("UnsupportedSchema", {"schema": report["schema"]})
    if report["task"] != TASK or report["receipt"] != RECEIPT_ID:
        refuse("MalformedReport", {"field": "report.task"})
    fixture = expect_keys(
        report["fixture"], {"path", "sha256", "description"}, set(), "fixture"
    )
    if not isinstance(fixture["path"], str) or not fixture["path"]:
        refuse("MalformedReport", {"field": "fixture.path"})
    if not isinstance(fixture["sha256"], str) or not re.fullmatch(r"[0-9a-f]{64}", fixture["sha256"]):
        refuse("MalformedReport", {"field": "fixture.sha256"})
    if root is not None:
        fixture_path = root / fixture["path"]
        if fixture_path.is_file():
            actual = sha256_bytes(fixture_path.read_bytes())
            if actual != fixture["sha256"]:
                refuse("DigestMismatch", {"field": "fixture.sha256"})
    cases = report["cases"]
    if not isinstance(cases, list) or not cases:
        refuse("MalformedReport", {"field": "cases"})
    seen: set[str] = set()
    for entry in cases:
        verify_entry(entry)
        if entry["id"] in seen:
            refuse("DuplicateCaseId", {"id": entry["id"]})
        seen.add(entry["id"])
    summary = expect_keys(
        report["summary"],
        {"cases", "certified", "refused", "refusal_kinds"},
        set(),
        "summary",
    )
    if summary != summarize_entries(cases):
        refuse("IdentityMismatch", {"field": "summary"})
    if root is not None:
        fixture_path = root / fixture["path"]
        if fixture_path.is_file():
            fresh = build_report(root, Path(fixture["path"]))
            if fresh != report:
                refuse("IdentityMismatch", {"field": "report.rebuild"})


# ---------------------------------------------------------------------------
# CLI.
# ---------------------------------------------------------------------------


def _read_text(path: Path) -> str:
    guard_path(path)
    if not path.is_file():
        refuse("MissingCertificate", {"path": path.as_posix()})
    try:
        return path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as exc:
        refuse("UnreadableFile", {"path": path.as_posix(), "error": str(exc)})


def _emit(obj: dict[str, Any], as_json: bool) -> None:
    if as_json:
        sys.stdout.write(canonical_pretty(obj))
    else:
        if obj.get("status") == "certified":
            v = obj["verified"]
            sys.stdout.write(
                f"CERTIFIED kind={v['kind']} derived_bound={v['derived_bound']} "
                f"target_bound={v['target_bound']} lambda={len(v['lambda'])} "
                f"mu={len(v['mu'])} payload_bytes={v['payload_bytes']} digest={v['digest']}\n"
            )
        elif obj.get("status") == "verified":
            sys.stdout.write(
                f"VERIFIED kind={obj['kind']} vars={obj['vars']} "
                f"equalities={obj['equalities']} inequalities={obj['inequalities']} "
                f"derived_bound={obj['derived_bound']} target_bound={obj['target_bound']} "
                f"payload_bytes={obj['payload_bytes']} digest={obj['digest']}\n"
            )
        else:
            refusal = obj.get("refusal", {})
            sys.stdout.write(
                f"REFUSED {refusal.get('code')}: {canonical_json(refusal.get('detail'))}\n"
            )


def _bench(path: Path, iterations: int) -> dict[str, Any]:
    text = _read_text(path)
    system = parse_system_text(text)
    solve_times: list[float] = []
    verify_times: list[float] = []
    cert_digest = None
    ops: dict[str, Any] | None = None
    for _ in range(iterations):
        start = time.perf_counter()
        outcome = solve_system(system)
        solve_times.append((time.perf_counter() - start) * 1000.0)
        cert = outcome["certificate"]
        ops = outcome["ops"]
        start = time.perf_counter()
        verify_certificate_text(cert)
        verify_times.append((time.perf_counter() - start) * 1000.0)
        cert_digest = outcome["verified"]["digest"]

    def summarize(values: list[float]) -> dict[str, Any]:
        ordered = sorted(values)
        return {
            "min_ms": round(ordered[0], 6),
            "median_ms": round(ordered[len(ordered) // 2], 6),
            "max_ms": round(ordered[-1], 6),
            "mean_ms": round(sum(values) / len(values), 6),
        }

    return {
        "schema": "tekmerion.linear-bound-bench/v1",
        "file": path.as_posix(),
        "iterations": iterations,
        "solve": summarize(solve_times),
        "verify": summarize(verify_times),
        "ops": ops,
        "digest": cert_digest,
    }


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Certified exact linear inequality bounds prototype."
    )
    parser.add_argument("--root", default=str(ROOT_DEFAULT), help="repository root")
    parser.add_argument("--check", action="store_true", help="verify committed results are fresh")
    parser.add_argument(
        "--write-results",
        nargs="?",
        const=str(DEFAULT_RESULTS),
        default=None,
        help="write fixture result report",
    )
    sub = parser.add_subparsers(dest="command")

    p_solve = sub.add_parser("solve", help="solve a system and emit a bound certificate")
    p_solve.add_argument("system")
    p_solve.add_argument("--out")
    p_solve.add_argument("--json", action="store_true")

    p_verify = sub.add_parser("verify", help="independently verify a bound certificate")
    p_verify.add_argument("certificate")
    p_verify.add_argument("--json", action="store_true")

    p_native = sub.add_parser("native", help="emit native_arith_check equality certificate")
    p_native.add_argument("certificate")
    p_native.add_argument("--out")

    p_run = sub.add_parser("run", help="run committed fixture and emit report")
    p_run.add_argument("fixture")
    p_run.add_argument("--out")

    p_vr = sub.add_parser("verify-report", help="verify a fixture report independently")
    p_vr.add_argument("report")

    p_bench = sub.add_parser("bench", help="measure solve/verify operations and timing")
    p_bench.add_argument("system")
    p_bench.add_argument("--iterations", type=int, default=200)

    args = parser.parse_args(argv)
    root = Path(args.root).resolve()

    try:
        if args.check:
            report_path = root / DEFAULT_RESULTS
            doc = load_json_strict(report_path)
            verify_report(doc, root)
            fresh = build_report(root, DEFAULT_FIXTURE)
            if doc != fresh:
                refuse("ReportStale", {"path": DEFAULT_RESULTS.as_posix()})
            s = fresh["summary"]
            sys.stdout.write(
                f"linear_bound_cert: OK (cases={s['cases']} certified={s['certified']} "
                f"refused={s['refused']} refusal_kinds={len(s['refusal_kinds'])})\n"
            )
            return 0
        if args.write_results is not None:
            report = build_report(root, DEFAULT_FIXTURE)
            out = Path(args.write_results)
            if not out.is_absolute():
                out = root / out
            out.write_text(canonical_pretty(report), encoding="utf-8")
            s = report["summary"]
            sys.stdout.write(
                f"linear_bound_cert: wrote {out.as_posix()} cases={s['cases']} "
                f"certified={s['certified']} refused={s['refused']}\n"
            )
            return 0
        command = args.command
        if command == "solve":
            path = Path(args.system)
            if not path.is_absolute():
                path = Path.cwd() / path
            text = _read_text(path)
            system = parse_system_text(text)
            try:
                outcome = solve_system(system)
            except Refusal as exc:
                obj = {"status": "refused", "refusal": exc.as_dict()}
                _emit(obj, args.json)
                return 1
            obj = {"status": "certified", **outcome}
            if args.out:
                out = Path(args.out)
                if not out.is_absolute():
                    out = Path.cwd() / out
                out.write_text(outcome["certificate"], encoding="utf-8")
            _emit(obj, args.json)
            return 0
        if command == "verify":
            path = Path(args.certificate)
            if not path.is_absolute():
                path = Path.cwd() / path
            text = _read_text(path)
            verified = verify_certificate_text(text)
            if args.json:
                sys.stdout.write(canonical_pretty({"status": "verified", **verified}))
            else:
                _emit({"status": "verified", **verified}, False)
            return 0
        if command == "native":
            path = Path(args.certificate)
            if not path.is_absolute():
                path = Path.cwd() / path
            text = _read_text(path)
            native = native_equality_certificate(text)
            if args.out:
                out = Path(args.out)
                if not out.is_absolute():
                    out = Path.cwd() / out
                out.write_text(native, encoding="utf-8")
            else:
                sys.stdout.write(native)
            return 0
        if command == "run":
            fixture = Path(args.fixture)
            if not fixture.is_absolute():
                fixture = Path.cwd() / fixture
            try:
                rel = fixture.resolve().relative_to(root)
            except ValueError:
                rel = fixture
            report = build_report(root, rel)
            if args.out:
                out = Path(args.out)
                if not out.is_absolute():
                    out = Path.cwd() / out
                out.write_text(canonical_pretty(report), encoding="utf-8")
            else:
                sys.stdout.write(canonical_pretty(report))
            s = report["summary"]
            if args.out:
                sys.stderr.write(
                    f"linear_bound_cert: report cases={s['cases']} certified={s['certified']} "
                    f"refused={s['refused']}\n"
                )
            return 0
        if command == "verify-report":
            path = Path(args.report)
            if not path.is_absolute():
                path = Path.cwd() / path
            doc = load_json_strict(path)
            verify_report(doc, root)
            s = doc["summary"]
            sys.stdout.write(
                f"linear_bound_cert: verified cases={s['cases']} certified={s['certified']} "
                f"refused={s['refused']} sha256={sha256_canonical(doc)}\n"
            )
            return 0
        if command == "bench":
            path = Path(args.system)
            if not path.is_absolute():
                path = Path.cwd() / path
            if args.iterations < 1 or args.iterations > 1000000:
                refuse("Malformed", {"field": "iterations"})
            result = _bench(path, args.iterations)
            sys.stdout.write(canonical_pretty(result))
            return 0
        parser.print_help(sys.stderr)
        return 2
    except Refusal as exc:
        if getattr(args, "json", False) and args.command in ("solve", "verify"):
            sys.stdout.write(canonical_pretty({"status": "refused", "refusal": exc.as_dict()}))
        else:
            sys.stdout.write(
                f"REFUSED {exc.code}: {canonical_json(exc.detail)}\n"
            )
        return 2 if exc.code in ("MissingCertificate", "MissingFile") else 1


if __name__ == "__main__":
    raise SystemExit(main())
