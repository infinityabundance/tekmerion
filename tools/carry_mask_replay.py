#!/usr/bin/env python3
"""tools/carry_mask_replay.py -- fast arithmetic replay for CARRY_MASK_VALUE.

NOT A SUBSTITUTE FOR THE KERNEL PROOF.  The authoritative check is the HOL
Light script tools/carry_mask_check.ml (theorem CARRY_MASK_VALUE), run through
the stamped kernel image.  This script only re-evaluates the same arithmetic on
a finite/random sample in Python.

It checks the *value* identity the kernel script proves:

    (d + B - (B - 1) * c) % B == (d + c) % B        for c in {0,1}, d < B

which is the machine word value of subtracting the `SBB r,r` mask
m = (B-1)*c from d, taken modulo B.

Why the wrapped form: HOL's `:num` subtraction truncates at zero, so the literal
`(d - (B-1)*c) MOD B` is false (B=2, d=0, c=1 gives 0 vs 1).  The machine
subtraction wraps, and `d + B - (B-1)*c` is that wrapped value with no
truncation (since `(B-1)*c <= B-1 < B <= d + B`).  See the receipt
research/receipts/xcii477-carry-mask.md for the recorded discrepancy.

Run: python3 tools/carry_mask_replay.py
"""
import random
import sys


def check_case(B, d, c):
    """True iff the wrapped subtraction value equals the addition value mod B."""
    lhs = (d + B - (B - 1) * c) % B
    rhs = (d + c) % B
    return lhs == rhs


def main():
    checked = 0
    mismatches = 0

    # Exhaustive over several small moduli.
    for B in range(2, 17):
        for c in (0, 1):
            for d in range(B):
                checked += 1
                if not check_case(B, d, c):
                    mismatches += 1
                    print(f"MISMATCH B={B} d={d} c={c}", file=sys.stderr)
    small = checked

    # Random 64-bit operands with a fixed seed.
    rng = random.Random(0x5EED477)
    B = 1 << 64
    n64 = 200000
    for _ in range(n64):
        c = rng.getrandbits(1)
        d = rng.getrandbits(64)
        checked += 1
        if not check_case(B, d, c):
            mismatches += 1
            print(f"MISMATCH B=2^64 d={d} c={c}", file=sys.stderr)
    big = n64

    # Documentation only: locate a counterexample to the literal truncated form,
    # emulating HOL `:num` subtraction (truncated at zero).
    counterexample = None
    for B in range(2, 17):
        for c in (0, 1):
            for d in range(B):
                trunc = (max(0, d - (B - 1) * c)) % B
                exact = (d + c) % B
                if trunc != exact:
                    counterexample = (B, d, c, trunc, exact)
                    break
            if counterexample:
                break
        if counterexample:
            break

    print("carry_mask_replay: CARRY_MASK_VALUE (wrapped machine value)")
    print(f"  small-B exhaustive B=2..16, c in {{0,1}}, d in [0,B): checked={small}")
    print(f"  64-bit random seed=0x5EED477 cases={big} (B=2^64, c in {{0,1}})")
    print(f"  total checked={checked} mismatches={mismatches}")
    if counterexample:
        B, d, c, lhs, rhs = counterexample
        print("  note: literal truncated form (d - (B-1)*c) is false; first "
              f"counterexample B={B} d={d} c={c}: {lhs} != {rhs}")
    print("  NOTE: fast arithmetic replay, NOT the kernel proof; the kernel "
          "check is tools/carry_mask_check.ml.")
    return 0 if mismatches == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
