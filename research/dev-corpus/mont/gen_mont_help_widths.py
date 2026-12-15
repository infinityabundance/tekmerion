#!/usr/bin/env python3
"""Deterministic generator for the committed Montgomery width helpers (n = 5..9).

Promoted from the XCII.637 scratch generator `.bench/xcii637/gen_helpers.py`,
with its input changed from git-ignored scratch (`final_test.ml`) to the
committed n = 4 source blocks in ``research/dev-corpus/mont/mont_help_extra.ml``.
The n = 4 proof bodies (`MONT_SELECT_MOD`, `MONT_CORRECTION_N4`) are read from
that committed file; the per-width statements and proofs for widths 5..9 are
rendered exactly as before.

Usage:

    python3 research/dev-corpus/mont/gen_mont_help_widths.py
    python3 research/dev-corpus/mont/gen_mont_help_widths.py --check

The default writes ``research/dev-corpus/mont/mont_help_widths.ml``.  The script
uses only the Python standard library and is deterministic: repeated runs are
byte-identical, and ``--check`` compares against the committed file without
touching it.
"""

from __future__ import annotations

import argparse
import hashlib
import sys
from pathlib import Path

B = 2**64
R4 = "115792089237316195423570985008687907853269984665640564039457584007913129639936"
P4 = "115792089237316195423570985008687907853269984665640564039457584007908834672631"
C4 = "4294967305"
HERE = Path(__file__).resolve().parent
DEFAULT_EXTRA = HERE / "mont_help_extra.ml"
DEFAULT_OUT = HERE / "mont_help_widths.ml"
WIDTHS = range(5, 10)


def bpow(k: int) -> str:
    return str(B**k)


def _block(source: str, start_marker: str, end_marker: str, name: str) -> str:
    try:
        a = source.index(start_marker)
        b = source.index(end_marker, a)
    except ValueError as exc:
        raise SystemExit(
            f"gen_mont_help_widths: cannot find {name} block markers in source: {exc}"
        ) from exc
    return source[a:b]


def extract_n4_proofs(source: str) -> tuple[str, str]:
    selmod_block = _block(
        source,
        "let MONT_SELECT_MOD = prove(",
        "let MONT_CONG_CANCEL",
        "MONT_SELECT_MOD",
    )
    # Normalise the inter-lemma separation: the committed extra source has a
    # blank line between lemmas, whereas the original proof bodies end with a
    # single newline before the generator's `\n\n` join.
    selmod_proof = selmod_block.split("`,\n", 1)[1].rstrip("\n") + "\n"
    corr_block = _block(
        source,
        "let MONT_CORRECTION_N4 = prove(",
        "let SUM4_WORDLIST",
        "MONT_CORRECTION_N4",
    )
    corr_proof = corr_block.split("`,\n", 1)[1].rstrip("\n") + "\n"
    return selmod_proof, corr_proof


def gen_width(n: int, selmod_proof: str, corr_proof: str) -> str:
    R = str(B**n)
    C = str(4294967296 + (2 * n + 1))
    P = str(int(R) - int(C))
    Bp = [bpow(k) for k in range(n)]  # B^0..B^{n-1}
    s = []
    # WEIGHTED_WORDLIST
    args = " ".join(f"a{i}:int64" for i in range(n))
    wsum = " + ".join(
        (f"val a{i}" if i == 0 else f"{Bp[i]} * val a{i}") for i in range(n)
    )
    wlist = ";".join(f"a{i}" for i in range(n))
    s.append(
        f"""let WEIGHTED_WORDLIST_N{n} = prove(
 `!{args}.
   {wsum} = bignum_of_wordlist [{wlist}]`,
  REPEAT GEN_TAC THEN REWRITE_TAC[bignum_of_wordlist] THEN ASM_ARITH_TAC);;"""
    )
    # SUM_WORD_LT_R
    conj = " /\\\n                ".join(
        f"val(a{i}:int64) < {bpow(1)}" for i in range(n)
    )
    s.append(
        f"""let SUM_WORD_LT_R_N{n} = prove(
 `!{args}.
   {wsum} < {R}`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `{conj}` STRIP_ASSUME_TAC THENL
   [REWRITE_TAC[VAL_LT_B_NUM]; ASM_ARITH_TAC]);;"""
    )
    # MONT_SELECT_SUM
    xyvars = " ".join(
        [f"x{i}:int64" for i in range(n)] + [f"y{i}:int64" for i in range(n)]
    )

    def sel_expr(v):
        return " + ".join(
            (f"val({v}0:int64)" if i == 0 else f"{Bp[i]} * val({v}{i}:int64)")
            for i in range(n)
        )

    lhs = " + ".join(
        (
            f"val(word_or (word_and (x{i}:int64) mask) (word_and (y{i}:int64) (word_not mask)))"
            if i == 0
            else f"{Bp[i]} * val(word_or (word_and (x{i}:int64) mask) (word_and (y{i}:int64) (word_not mask)))"
        )
        for i in range(n)
    )

    # prove
    def branch(kind):
        lines = []
        if kind == "0":
            lines.append(
                " (let hd = DISJ1 (ASSUME `cond:int64 = word 0`) `cond:int64 = word 1` in"
            )
            lines.append(
                "      let hm = ASSUME `mask:int64 = word_sub (word 0) cond` in"
            )
        else:
            lines.append(
                " (let hd = DISJ2 `cond:int64 = word 0` (ASSUME `cond:int64 = word 1`) in"
            )
            lines.append(
                "      let hm = ASSUME `mask:int64 = word_sub (word 0) cond` in"
            )
        decls = []
        for i in range(n):
            decls.append(
                f"e{i} = MP (SPECL [`x{i}:int64`;`y{i}:int64`;`cond:int64`;`mask:int64`] MONT_SELECT_VAL) (CONJ hd hm)"
            )
        lines.append("      let " + " and ".join(decls) + " in")
        if kind == "0":
            lines.append(
                "      ASM_REWRITE_TAC[WORD_NE_01; COND_CLAUSES; "
                + ";".join(f"e{i}" for i in range(n))
                + "])"
            )
        else:
            lines.append(
                "      ASM_REWRITE_TAC["
                + ";".join(f"e{i}" for i in range(n))
                + "])"
            )
        return "\n".join(lines)

    sel_proof = (
        """  REPEAT GEN_TAC THEN
  REWRITE_TAC[TAUT `((A:bool) /\\ (B:bool) ==> (C:bool)) <=> (A ==> B ==> C)`] THEN
  DISCH_TAC THEN DISCH_TAC THEN
  DISJ_CASES_TAC (ASSUME `(cond:int64 = word 0) \\/ (cond = word 1)`) THENL
   ["""
        + branch("0")
        + """;
    """
        + branch("1")
        + """]);;"""
    )
    s.append(
        f"""let MONT_SELECT_SUM_N{n} = prove(
 `!{xyvars} cond:int64 mask:int64.
    ((cond = word 0) \\/ (cond = word 1)) /\\
    mask = word_sub (word 0) cond
    ==> {lhs} =
        if cond = word 1 then
          {sel_expr('x')}
        else
          {sel_expr('y')}`,
{sel_proof}"""
    )
    # MONT_TEL_ADD
    rvars = " ".join(f"r{i}:num" for i in range(n))
    svars = " ".join(f"s{i}:num" for i in range(n))
    cvars = " ".join(f"c{i}:num" for i in range(n))
    eqs = []
    for i in range(n):
        rhs = f"r{i} + {C}" if i == 0 else f"r{i} + c{i-1}"
        eqs.append(f"{bpow(1)} * c{i} + s{i} = {rhs}")
    rs = " + ".join((f"s{i}" if i == 0 else f"{Bp[i]} * s{i}") for i in range(n))
    rr = " + ".join((f"r{i}" if i == 0 else f"{Bp[i]} * r{i}") for i in range(n))
    prem = " /\\\n   ".join(eqs)
    s.append(
        f"""let MONT_TEL_ADD_N{n} = prove(
 `!{rvars} {svars} {cvars}.
   {prem}
   ==> ({rs}) + {R} * c{n-1} = ({rr}) + {C}`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  ASM_ARITH_TAC);;"""
    )
    # MONT_TEL_PROD
    qvars = " ".join(f"q{i}:num" for i in range(n))
    hvars = " ".join(f"h{i}:num" for i in range(n))
    lvars = " ".join(f"l{i}:num" for i in range(n))
    eqs2 = [f"{bpow(1)} * h{i} + l{i} = q{i} * {C}" for i in range(n)]
    hsum = " + ".join((f"h{i}" if i == 0 else f"{Bp[i]} * h{i}") for i in range(n))
    lsum = " + ".join((f"l{i}" if i == 0 else f"{Bp[i]} * l{i}") for i in range(n))
    qsum = " + ".join((f"q{i}" if i == 0 else f"{Bp[i]} * q{i}") for i in range(n))
    prem2 = " /\\\n   ".join(eqs2)
    s.append(
        f"""let MONT_TEL_PROD_N{n} = prove(
 `!{qvars} {hvars} {lvars}.
   {prem2}
   ==> {bpow(1)} * ({hsum}) + ({lsum}) = {C} * ({qsum})`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  ASM_ARITH_TAC);;"""
    )
    # MONT_EQ_TO_MONT
    s.append(
        f"""let MONT_EQ_TO_MONT_N{n} = prove(
 `!AB Q Tv H L:num.
   AB + {R} * Q = {R} * Tv + {bpow(1)} * H + L /\\
   {bpow(1)} * H + L = {C} * Q
   ==> AB + {P} * Q = {R} * Tv`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  ASM_ARITH_TAC);;"""
    )
    # MONT_T_LT_2P
    s.append(
        f"""let MONT_T_LT_2P_N{n} = prove(
 `!AB Q Tv:num.
   Q < {R} /\\ AB <= {R} * {P} /\\ AB + {P} * Q = {R} * Tv
   ==> Tv < 2 * {P}`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_ARITH_TAC);;"""
    )
    # MONT_SELECT_MOD templated
    sm = (
        selmod_proof.replace(P4, P)
        .replace(R4, R)
        .replace(C4, C)
        .replace("MONT_SELECT_MOD", f"MONT_SELECT_MOD_N{n}")
    )
    # statement also in selmod_proof? no proof only; create full with new statement
    stmt = (
        f"""let MONT_SELECT_MOD_N{n} = prove(
 `!Rlow s Sval c cond sel Tv:num.
   Rlow < {R} /\\
   s <= 1 /\\
   Tv = Rlow + {R} * s /\\
   Sval < {R} /\\
   c <= 1 /\\
   Sval + {R} * c = Rlow + {C} /\\
   Tv < 2 * {P} /\\
   cond <= 1 /\\
   (cond = 1 <=> (s = 1 \\/ c = 1)) /\\
   (cond = 1 ==> sel = Sval) /\\
   (cond = 0 ==> sel = Rlow)
   ==> sel = Tv MOD {P}`,
"""
        + sm
    )
    s.append(stmt)
    # correction theorem
    cp = (
        corr_proof.replace(P4, P)
        .replace(R4, R)
        .replace(C4, C)
        .replace("MONT_SELECT_MOD", f"MONT_SELECT_MOD_N{n}")
    )
    stmt2 = (
        f"""let MONT_CORRECTION_N{n} = prove(
 `!AB Q Tv Rlow s Sval c cond sel:num.
   Q < {R} /\\
   AB <= {R} * {P} /\\
   AB + {P} * Q = {R} * Tv /\\
   Rlow < {R} /\\
   s <= 1 /\\
   Tv = Rlow + {R} * s /\\
   Sval < {R} /\\
   c <= 1 /\\
   Sval + {R} * c = Rlow + {C} /\\
   cond <= 1 /\\
   (cond = 1 <=> (s = 1 \\/ c = 1)) /\\
   (cond = 1 ==> sel = Sval) /\\
   (cond = 0 ==> sel = Rlow)
   ==> sel = (inverse_mod {P} {R} * AB) MOD {P}`,
"""
        + cp
    )
    s.append(stmt2)
    # MONT_TV_REASSOC
    rsum = " + ".join((f"a{i}" if i == 0 else f"{Bp[i]} * a{i}") for i in range(n))
    # build nested parentheses right-assoc for lhs:
    # a0 + (B*a1 + (B2*a2 + ... + (B^{n-1}*a + R*b)))
    if n == 1:
        tvlhs = f"a0 + ({R} * b)"
    else:
        parts = [f"{Bp[i]} * a{i}" for i in range(1, n)] + [f"{R} * b"]
        expr = parts[-1]
        for p in reversed(parts[:-1]):
            expr = f"{p} + ({expr})"
        tvlhs = f"a0 + ({expr})"
    args_n = " ".join(f"a{i}:num" for i in range(n)) + " b:num"
    s.append(
        f"""let MONT_TV_REASSOC_N{n} = prove(
 `!{args_n}.
   {tvlhs} = ({rsum}) + {R} * b`,
  REPEAT GEN_TAC THEN ASM_ARITH_TAC);;"""
    )
    return "\n\n".join(s) + "\n"


def render(extra_source: str) -> str:
    selmod_proof, corr_proof = extract_n4_proofs(extra_source)
    return "\n\n".join(gen_width(n, selmod_proof, corr_proof) for n in WIDTHS)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument(
        "--extra",
        default=str(DEFAULT_EXTRA),
        help="committed n=4 helper source (default: research/dev-corpus/mont/mont_help_extra.ml)",
    )
    ap.add_argument(
        "--out",
        default=str(DEFAULT_OUT),
        help="output file (default: research/dev-corpus/mont/mont_help_widths.ml)",
    )
    ap.add_argument(
        "--check",
        action="store_true",
        help="compare generated text with --out without writing it",
    )
    args = ap.parse_args(argv)
    text = render(Path(args.extra).read_text(encoding="utf-8"))
    digest = hashlib.sha256(text.encode("utf-8")).hexdigest()
    lines = len(text.splitlines())
    out = Path(args.out)
    if args.check:
        if not out.exists():
            print(f"gen_mont_help_widths: MISSING {out}", file=sys.stderr)
            return 1
        existing = out.read_text(encoding="utf-8")
        if existing != text:
            print(
                f"gen_mont_help_widths: DRIFT {out} does not match generated output",
                file=sys.stderr,
            )
            return 1
        print(
            f"gen_mont_help_widths: OK {out} lines={lines} sha256={digest}"
        )
        return 0
    out.write_text(text, encoding="utf-8")
    print(f"gen_mont_help_widths: wrote {out} lines={lines} sha256={digest}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
