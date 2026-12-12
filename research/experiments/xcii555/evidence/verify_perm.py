#!/usr/bin/env python3
"""XCII.555: verify two ARM objects are the same instruction sequence modulo a
consistent register permutation.

Both objects are disassembled with llvm-objdump.  The permutation is applied to
the *baseline* instruction text (single pass, whole-register tokens only) and
the result is compared line-for-line with the permuted object.  Addresses and
object file names are ignored; the raw encodings are not compared because
renaming a register changes the encoding by construction.
"""

import re
import subprocess
import sys

BASELINE = ".bench/xcii555/reasm_baseline.o"
PERMUTED = ".bench/xcii555/demont_p256_perm.o"

# +3 cyclic shift on the set {x2..x8}.
PERM = {"x2": "x5", "x3": "x6", "x4": "x7",
        "x5": "x8", "x6": "x2", "x7": "x3", "x8": "x4"}

INSTR = re.compile(r"^\s*([0-9a-f]+):\s*(.*?)\s*$")
REGS = re.compile(r"\bx([2-8])\b")


def instructions(path):
    out = subprocess.check_output(
        ["llvm-objdump", "-d", "--no-show-raw-insn", path], text=True
    )
    seq = []
    for line in out.splitlines():
        m = INSTR.match(line)
        if m:
            seq.append(m.group(2))
    return seq


def rename(text):
    return REGS.sub(lambda m: PERM[m.group(0)], text)


def main():
    base = instructions(BASELINE)
    perm = instructions(PERMUTED)
    renamed = [rename(x) for x in base]

    if len(base) != len(perm):
        print(f"FAIL length baseline={len(base)} permuted={len(perm)}")
        return 1
    mismatches = 0
    for i, (a, b) in enumerate(zip(renamed, perm), start=1):
        if a != b:
            mismatches += 1
            print(f"FAIL instr {i}: renamed-baseline={a!r} permuted={b!r}")
    if mismatches:
        print(f"FAIL mismatches={mismatches}")
        return 1

    # Argument roles and return semantics must be untouched.
    joined = "\n".join(perm)
    assert "[x1]" in joined and "[x0]" in joined, "x0/x1 argument roles changed"
    assert perm[-1] == "ret", f"last instruction is not ret: {perm[-1]!r}"
    first = perm[0]
    assert first.startswith("ldp\tx5, x6, [x1]"), f"unexpected first instr: {first!r}"

    print(f"OK instructions={len(perm)} mismatches=0")
    print("OK first=: " + perm[0])
    print("OK last=: " + perm[-1])
    print("OK argument_roles=x0,x1 intact; ret intact")
    return 0


if __name__ == "__main__":
    sys.exit(main())
