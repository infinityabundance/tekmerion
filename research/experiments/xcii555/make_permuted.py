#!/usr/bin/env python3
"""XCII.555: generate the register-permuted ARM `demont_p256` source.

This is a purely mechanical, textual transformation of the shipped
`.bench/s2n-bignum/arm/p256/bignum_demont_p256.S`.  It rewrites only the seven
`#define` lines that name the working registers, applying a +3 cyclic shift on
the set {x2..x8}:

    d0: x2 -> x5      u: x6 -> x2
    d1: x3 -> x6      v: x7 -> x3
    d2: x4 -> x7      w: x8 -> x4
    d3: x5 -> x8

x0 (z) and x1 (x) keep their ABI argument roles, and the `ret` (at exit 0x90)
is untouched.  The set {x2..x8} is invariant under the permutation, so the
frozen `demont_p256` statement's `MAYCHANGE [PC; X2..X8]` remains exact.

No proof file is read or produced.  The output is a fresh object with no human
proof; it is a clean-object *constructor test*, not a benchmark or sealed-census
result.

Usage:
    python3 make_permuted.py            # write .bench/xcii555/demont_p256_perm.S
    python3 make_permuted.py --stdout   # print it
"""

import argparse
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
SRC = REPO / ".bench/s2n-bignum/arm/p256/bignum_demont_p256.S"
OUT = REPO / ".bench/xcii555/demont_p256_perm.S"

OLD = """// Rotating registers for the intermediate windows (with repetitions)

#define d0 x2
#define d1 x3
#define d2 x4
#define d3 x5

// Other temporaries

#define u x6
#define v x7
#define w x8
"""

NEW = """// Rotating registers for the intermediate windows (with repetitions)
//
// XCII.555 clean-object permutation: the seven working registers are cyclically
// shifted by +3 within the set {x2..x8}.  x0/x1 (the ABI argument roles) and the
// `ret`/`pc` semantics are untouched.  The set {x2..x8} is invariant, so the
// frozen demont_p256 statement's MAYCHANGE [PC; X2..X8] remains exact.

#define d0 x5
#define d1 x6
#define d2 x7
#define d3 x8

// Other temporaries

#define u x2
#define v x3
#define w x4
"""


def render() -> str:
    text = SRC.read_text()
    if text.count(OLD) != 1:
        raise SystemExit(
            f"make_permuted: expected exactly one define block in {SRC}, "
            f"found {text.count(OLD)}"
        )
    return text.replace(OLD, NEW)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--stdout", action="store_true", help="print instead of writing")
    args = parser.parse_args(argv)
    rendered = render()
    if args.stdout:
        sys.stdout.write(rendered)
        return 0
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(rendered)
    print(f"wrote {OUT} ({len(rendered)} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
