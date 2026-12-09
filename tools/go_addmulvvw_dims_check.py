#!/usr/bin/env python3
"""Dimensional check for the Go addMulVVW1024 HOL statement (T11.62.2).

The s2n-bignum HOL library defines (common/bignum.ml)

    bignum_from_memory (a, k) s =
      nsum {i | i < k} (2 EXP (64 * i) *
                        read (memory :> bytes (word_add a (word (8 * i)), 8)) s)

so the second argument is a LIMB COUNT: k limbs of 8 bytes each.  The same
holds for `bignum (a, k)` in a MAYCHANGE list.  By contrast (common/overlap.ml)

    nonoverlapping (a, n) (b, m)

takes BYTE lengths n and m.

This script checks that a statement puts a limb count in limb positions and a
byte count in byte positions, that the routine's 16 limbs are 128 bytes =
1024 bits, and that a bytes/limbs swap is refused.  It checks the corrected
revision (must pass) and the historical revision (must be refused as written).

No network, no external packages.  Exit status 0 iff every expectation holds.

Usage:
    python3 tools/go_addmulvvw_dims_check.py
"""

import ast
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# T11.66.1: r3 is the current statement (r2 was a bare universal conjunction and
# is logically false; it is preserved unchanged and is no longer the GOOD input).
GOOD = ROOT / "research/specs/go-addmulvvw-statement-r3.txt"
OLD = ROOT / "research/specs/go-addmulvvw-statement.txt"

LIMB_WIDTH_BYTES = 8          # bytes(word, 8) in bignum_from_memory
BITS_PER_LIMB = 64            # 2 EXP (64 * i) digit weight
BITS_PER_BYTE = 8
ROUTINE_LIMBS = 16            # N = 16 for addMulVVW1024
ROUTINE_BYTES = ROUTINE_LIMBS * LIMB_WIDTH_BYTES      # 128
ROUTINE_BITS = ROUTINE_LIMBS * BITS_PER_LIMB          # 1024
CODE_BYTES = 902              # frozen whole-body length
FRAME_BYTES = 40              # ABI0 $0-32 frame plus return address


class DimensionError(AssertionError):
    """A value is used in a slot of the wrong dimension."""


class LimbCount:
    __slots__ = ("value",)

    def __init__(self, value):
        value = _as_nonneg_int(value)
        self.value = value

    def __repr__(self):
        return "LimbCount(%d)" % self.value


class ByteCount:
    __slots__ = ("value",)

    def __init__(self, value):
        value = _as_nonneg_int(value)
        self.value = value

    def __repr__(self):
        return "ByteCount(%d)" % self.value


class BitCount:
    __slots__ = ("value",)

    def __init__(self, value):
        value = _as_nonneg_int(value)
        self.value = value

    def __repr__(self):
        return "BitCount(%d)" % self.value


def _as_nonneg_int(value):
    if isinstance(value, bool) or not isinstance(value, int):
        raise DimensionError("not an integer count: %r" % (value,))
    if value < 0:
        raise DimensionError("negative count: %d" % value)
    return value


def bytes_of_limbs(limbs):
    if not isinstance(limbs, LimbCount):
        raise DimensionError("bytes_of_limbs wants LimbCount, got %r" % (limbs,))
    return ByteCount(limbs.value * LIMB_WIDTH_BYTES)


def bits_of_bytes(bytes_):
    if not isinstance(bytes_, ByteCount):
        raise DimensionError("bits_of_bytes wants ByteCount, got %r" % (bytes_,))
    return BitCount(bytes_.value * BITS_PER_BYTE)


def bits_of_limbs(limbs):
    return bits_of_bytes(bytes_of_limbs(limbs))


def limbs_of_bytes(bytes_):
    if not isinstance(bytes_, ByteCount):
        raise DimensionError("limbs_of_bytes wants ByteCount, got %r" % (bytes_,))
    if bytes_.value % LIMB_WIDTH_BYTES:
        raise DimensionError(
            "%d bytes is not a whole number of %d-byte limbs"
            % (bytes_.value, LIMB_WIDTH_BYTES)
        )
    return LimbCount(bytes_.value // LIMB_WIDTH_BYTES)


def evaluate(expr):
    """Evaluate a small integer expression (constants, +, *, parentheses)."""
    try:
        node = ast.parse(expr.strip(), mode="eval").body
    except SyntaxError as exc:
        raise DimensionError("cannot parse %r: %s" % (expr, exc))

    def visit(n):
        if isinstance(n, ast.Constant) and isinstance(n.value, int) \
                and not isinstance(n.value, bool):
            return n.value
        if isinstance(n, ast.BinOp) and isinstance(n.op, ast.Add):
            return visit(n.left) + visit(n.right)
        if isinstance(n, ast.BinOp) and isinstance(n.op, ast.Mult):
            return visit(n.left) * visit(n.right)
        if isinstance(n, ast.UnaryOp) and isinstance(n.op, ast.USub):
            return -visit(n.operand)
        raise DimensionError("unsupported expression: %r" % expr)

    return visit(node)


BIGNUM_FROM_MEMORY = re.compile(
    r"bignum_from_memory\s*\(\s*([A-Za-z_][A-Za-z0-9_]*)\s*,\s*([^()]*)\)"
)
BIGNUM_COMPONENT = re.compile(
    r"(?<!_from_memory)\bbignum\s*\(\s*([A-Za-z_][A-Za-z0-9_]*)\s*,\s*([^()]*)\)"
)
NONOVERLAPPING = re.compile(
    r"nonoverlapping\s*\(\s*([^,()]+?)\s*,\s*([^()]*)\)\s*"
    r"\(\s*([^,()]+?)\s*,\s*([^()]*)\)"
)
LIMB_BOUND = re.compile(r"\bi\s*<\s*(\d+)\s*==>")
DIGIT_WEIGHT = re.compile(r"2\s*EXP\s*\(\s*64\s*\*\s*(\d+)\s*\)")


def expect_limbs(where, expr, expected):
    got = LimbCount(evaluate(expr))
    as_bytes = bytes_of_limbs(got)
    if got.value != expected:
        raise DimensionError(
            "%s: %r is %d limbs = %d bytes, expected %d limbs = %d bytes "
            "(a byte count in a limb slot is a dimensional error)"
            % (where, expr.strip(), got.value, as_bytes.value,
               expected, expected * LIMB_WIDTH_BYTES)
        )
    return got


def expect_bytes(where, expr, expected):
    got = ByteCount(evaluate(expr))
    if got.value != expected:
        extra = ""
        if got.value % LIMB_WIDTH_BYTES == 0:
            extra = " = %d limbs" % (got.value // LIMB_WIDTH_BYTES)
        raise DimensionError(
            "%s: %r is %d bytes%s, expected %d bytes = %d limbs "
            "(a limb count in a byte slot is a dimensional error)"
            % (where, expr.strip(), got.value, extra,
               expected, expected // LIMB_WIDTH_BYTES)
        )
    return got


def check_statement(text, label):
    """Check the bignum/nonoverlapping dimensional roles in `text`."""
    print("== %s ==" % label)

    limbs, bytes_, bits = check_unit_arithmetic()
    print("  %d limbs x %d bytes/limb = %d bytes; "
          "%d bytes x %d bits/byte = %d bits"
          % (limbs.value, LIMB_WIDTH_BYTES, bytes_.value,
             bytes_.value, BITS_PER_BYTE, bits.value))

    # (a) bignum_from_memory / bignum arguments are limb counts.
    from_memory = [(name, expr) for name, expr in BIGNUM_FROM_MEMORY.findall(text)]
    if len(from_memory) != 3:
        raise DimensionError(
            "expected 3 bignum_from_memory reads (z twice, x once), found %d"
            % len(from_memory)
        )
    seen = {}
    for name, expr in from_memory:
        expect_limbs("bignum_from_memory(%s, ...)" % name, expr, ROUTINE_LIMBS)
        seen[name] = seen.get(name, 0) + 1
    if seen != {"z": 2, "x": 1}:
        raise DimensionError("unexpected bignum_from_memory targets: %r" % seen)
    print("  bignum_from_memory: %d reads, z=%d x=%d, each 16 limbs (limb slot)"
          % (len(from_memory), seen["z"], seen["x"]))

    component = [(name, expr) for name, expr in BIGNUM_COMPONENT.findall(text)]
    if len(component) != 2:
        raise DimensionError(
            "expected 2 MAYCHANGE bignum(z, ...) entries, found %d"
            % len(component)
        )
    for name, expr in component:
        if name != "z":
            raise DimensionError("MAYCHANGE bignum target is %r, expected z" % name)
        expect_limbs("MAYCHANGE bignum(%s, ...)" % name, expr, ROUTINE_LIMBS)
    print("  MAYCHANGE bignum(z, ...): %d entries, each 16 limbs (limb slot)"
          % len(component))

    # (b) nonoverlapping lengths are byte counts.
    pairs = []
    for a_name, a_len, b_name, b_len in NONOVERLAPPING.findall(text):
        a_name, b_name = a_name.strip(), b_name.strip()
        for name, expr in ((a_name, a_len), (b_name, b_len)):
            if name in ("z", "x"):
                expect_bytes("nonoverlapping(%s, ...)" % name, expr, ROUTINE_BYTES)
            elif name == "word pc":
                expect_bytes("nonoverlapping(word pc, ...)", expr, CODE_BYTES)
            elif name == "stk":
                expect_bytes("nonoverlapping(stk, ...)", expr, FRAME_BYTES)
            else:
                raise DimensionError("unexpected nonoverlapping operand %r" % name)
        pairs.append(frozenset((a_name, b_name)))

    required = {
        frozenset(("z", "x")),
        frozenset(("word pc", "z")),
        frozenset(("word pc", "x")),
        frozenset(("word pc", "stk")),
        frozenset(("stk", "z")),
        frozenset(("stk", "x")),
    }
    if set(pairs) != required or len(pairs) != len(required):
        raise DimensionError(
            "nonoverlapping pair set is %r, expected exactly %r"
            % (sorted(sorted(p) for p in set(pairs)),
               sorted(sorted(p) for p in required))
        )
    print("  nonoverlapping: %d pair(s), z/x=128 bytes, pc=902 bytes, stk=40 bytes"
          % len(pairs))

    # (c) The per-limb indices and the digit weight agree with 16 limbs.
    bounds = {int(n) for n in LIMB_BOUND.findall(text)}
    if bounds != {ROUTINE_LIMBS}:
        raise DimensionError(
            "per-limb index bounds are %r, expected only i < %d ==>"
            % (sorted(bounds), ROUTINE_LIMBS)
        )
    weights = {int(n) for n in DIGIT_WEIGHT.findall(text)}
    if weights != {ROUTINE_LIMBS}:
        raise DimensionError(
            "digit weights use 2 EXP (64 * %r), expected 64 * %d"
            % (sorted(weights), ROUTINE_LIMBS)
        )
    print("  per-limb indices i < 16; carry weight 2 EXP (64 * 16) = 2^1024")


def check_unit_arithmetic():
    limbs = LimbCount(ROUTINE_LIMBS)
    bytes_ = bytes_of_limbs(limbs)
    bits = bits_of_limbs(limbs)
    if bytes_.value != 128:
        raise DimensionError("16 limbs is %d bytes, expected 128" % bytes_.value)
    if bits.value != 1024:
        raise DimensionError("16 limbs is %d bits, expected 1024" % bits.value)
    if limbs_of_bytes(bytes_).value != 16:
        raise DimensionError("128 bytes converts back to the wrong limb count")
    if bits_of_bytes(ByteCount(128)).value != 1024:
        raise DimensionError("128 bytes is not 1024 bits")
    # A byte count fed to a limb slot must not convert to 128 bytes.
    confused = bytes_of_limbs(LimbCount(128))
    if confused.value == 128:
        raise DimensionError("the 128-vs-16 confusion was not detected")
    return limbs, bytes_, bits


def expect_refused(text, label, predicate):
    try:
        check_statement_quiet(text)
    except DimensionError as exc:
        if not predicate(str(exc)):
            raise DimensionError(
                "%s was refused for the wrong reason: %s" % (label, exc)
            )
        print("  REFUSED %s: %s" % (label, exc))
        return
    raise DimensionError("%s was accepted but must be refused" % label)


def check_statement_quiet(text):
    """The role checks only (no printing), reused by the refusal tests."""
    from_memory = BIGNUM_FROM_MEMORY.findall(text)
    if len(from_memory) != 3:
        raise DimensionError("expected 3 bignum_from_memory reads")
    for _, expr in from_memory:
        expect_limbs("bignum_from_memory", expr, ROUTINE_LIMBS)
    component = BIGNUM_COMPONENT.findall(text)
    if len(component) != 2:
        raise DimensionError("expected 2 MAYCHANGE bignum entries")
    for _, expr in component:
        expect_limbs("MAYCHANGE bignum", expr, ROUTINE_LIMBS)
    pairs = []
    for a_name, a_len, b_name, b_len in NONOVERLAPPING.findall(text):
        for name, expr in ((a_name.strip(), a_len), (b_name.strip(), b_len)):
            if name in ("z", "x"):
                expect_bytes("nonoverlapping(%s, ...)" % name, expr, ROUTINE_BYTES)
            elif name == "word pc":
                expect_bytes("nonoverlapping(word pc, ...)", expr, CODE_BYTES)
            elif name == "stk":
                expect_bytes("nonoverlapping(stk, ...)", expr, FRAME_BYTES)
            else:
                raise DimensionError("unexpected nonoverlapping operand %r" % name)
        pairs.append(frozenset((a_name.strip(), b_name.strip())))
    required = {
        frozenset(("z", "x")), frozenset(("word pc", "z")),
        frozenset(("word pc", "x")), frozenset(("word pc", "stk")),
        frozenset(("stk", "z")), frozenset(("stk", "x")),
    }
    if set(pairs) != required:
        raise DimensionError("wrong nonoverlapping pair set")
    bounds = {int(n) for n in LIMB_BOUND.findall(text)}
    if bounds != {ROUTINE_LIMBS}:
        raise DimensionError("per-limb index bounds are not all 16")
    weights = {int(n) for n in DIGIT_WEIGHT.findall(text)}
    if weights != {ROUTINE_LIMBS}:
        raise DimensionError("digit weight is not 2 EXP (64 * 16)")


def main():
    good = GOOD.read_text()
    old = OLD.read_text()

    check_statement(good, "corrected revision: %s" % GOOD.relative_to(ROOT))
    print()

    expect_refused(
        old,
        "historical revision %s" % OLD.relative_to(ROOT),
        lambda msg: "bignum_from_memory" in msg and "1024 bytes" in msg,
    )

    mutations = [
        (
            "bytes in a bignum_from_memory slot (8 * 16)",
            good.replace("bignum_from_memory (z,16)",
                         "bignum_from_memory (z,8 * 16)", 1),
            lambda msg: "1024 bytes" in msg and "bignum_from_memory" in msg,
        ),
        (
            "bytes in a MAYCHANGE bignum slot (128)",
            good.replace("bignum(z,16)", "bignum(z,128)", 1),
            lambda msg: "1024 bytes" in msg and "MAYCHANGE" in msg,
        ),
        (
            "limb count in a nonoverlapping slot (16)",
            good.replace("nonoverlapping (z,8 * 16) (x,8 * 16)",
                         "nonoverlapping (z,16) (x,8 * 16)", 1),
            lambda msg: "nonoverlapping(z" in msg and "expected 128 bytes" in msg,
        ),
        (
            "bytes in a nonoverlapping slot (1024)",
            good.replace("nonoverlapping (z,8 * 16) (x,8 * 16)",
                         "nonoverlapping (z,1024) (x,8 * 16)", 1),
            lambda msg: "nonoverlapping(z" in msg and "expected 128 bytes" in msg,
        ),
    ]
    print()
    for label, text, predicate in mutations:
        if text == good:
            raise DimensionError("mutation %r did not change the statement" % label)
        expect_refused(text, label, predicate)

    print()
    print("PASS: 16 limbs = 128 bytes = 1024 bits; limb/byte roles are checked; "
          "the historical revision and every bytes/limbs swap are refused")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except DimensionError as exc:
        print("FAIL: %s" % exc, file=sys.stderr)
        sys.exit(1)
