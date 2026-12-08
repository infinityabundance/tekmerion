#!/usr/bin/env python3
"""Reference oracle for the Go addMulVVW carry-chain family.

XCII.353 drafted the specification (research/specs/go-addmulvvw.md); XCII.357
corrected it.  This file is the *committed* form of the reference model that
was previously a scratch copy under the git-ignored ``.bench/t115561/``.  It is
the authoritative model the specification's equations and bounds are checked
against.

What this is
------------
A pure-Python integer model of the four per-limb recurrences in
``research/specs/go-addmulvvw.md`` §1.1-1.2 and §1.6, plus the identities and
bounds the specification asserts:

  * ``addmulvvw``   Z' = (Z + X*y) mod B^n,  c = (Z + X*y) div B^n   (eq. R, C)
  * ``addvv``       Z' = (X + Y) mod B^n,    c = (X + Y) div B^n
  * ``muladdvww``   Z' = (X*y + r) mod B^n,  c = (X*y + r) div B^n
  * ``addmulvvww``  Z' = (X + m*Y + a) mod B^n, c = (X + m*Y + a) div B^n

What this is NOT
----------------
* It is not a proof, and it confers no soundness on any HOL result.
* It validates the *model*, not a Go binary.  It never executes Go code.  A
  bounded differential test against the *generic algorithm as written in Go's
  source at a pinned SHA* (text-copied, not an imported package) lives in
  ``research/specs/godiff/`` and is driven by ``go_addmulvvw_difftest.md``; it
  says nothing about any compiled or assembly routine either.
* Passing here means "the specification's arithmetic is self-consistent and
  matches Python big integers".  It says nothing about any compiled routine.

Reproduce (from the repository root)
------------------------------------
    python3 research/specs/go_addmulvvw_oracle.py

Default sweep: seed 20261208, radices 2^8, 2^16, 2^32, 2^64, widths
n in {1,2,3,4,5,8,16}, 2000 random cases per (radix, width) pair for
``addmulvvw`` = 4 * 7 * 2000 = 56000 trials, then the published vectors, then
2000 cases per (radix, width) pair for each of the other three shapes.

On top of the random sweep, two deterministic corpora are run (XCII.360 /
T11.57.4.3): an **exhaustive** small-radix enumeration over B in {2,4,8,16}
with n <= 3 (no RNG), and a **constructed carry-boundary** corpus of maximal
and alternating words at radix 2^64 (no RNG).  Neither touches the RNG stream,
so the seeded random totals and the published vectors are unchanged.

    python3 research/specs/go_addmulvvw_oracle.py --seed 20261208

Any change of seed changes the random vectors; the default seed and sweep are
part of the receipt, so quote them with any output.
"""

import argparse
import itertools
import random

SEED = 20261208
DEFAULT_TRIALS = 2000
RADICES = (8, 16, 32, 64)
WIDTHS = (1, 2, 3, 4, 5, 8, 16)

MASK64 = (1 << 64) - 1


def addmulvvw(radix_bits, n, x_limbs, y, z_limbs):
    """Generic per-limb semantics of §1.2 (eq. R) with c_0 = 0.

    z += x * y (mod B**n); returns (new z limbs, carry)
    where carry = (Z + X*y) // B**n.  ``z_limbs`` is not mutated.
    """
    B = 1 << radix_bits
    z = list(z_limbs)
    carry = 0
    for i in range(n):
        t = z[i] + x_limbs[i] * y + carry
        assert 0 <= t < B * B, "carried state left [0, B*B)  (bound T)"
        z[i] = t % B              # s_i = t mod B
        carry = t // B            # c_{i+1} = t div B
    return z, carry


def addvv(radix_bits, n, x_limbs, y_limbs):
    """z = x + y (mod B**n); returns (new z limbs, carry).

    Corrected fold instance: MONT_FOLD_N with d := 1 and the second operand
    array in the destination slot (x_i + y_i + c_i).  Setting h_i := x_i + y_i
    and using MULADD_FOLD_ONE would violate that lemma's h_i < B premise.
    """
    B = 1 << radix_bits
    z = [0] * n
    carry = 0
    for i in range(n):
        t = x_limbs[i] + y_limbs[i] + carry
        assert 0 <= t < B * B
        z[i] = t % B
        carry = t // B
        assert carry <= 1, "addVV carry left {0, 1}"
    return z, carry


def muladdvww(radix_bits, n, x_limbs, y, r):
    """z = x * y + r (mod B**n); returns (new z limbs, carry).

    MULADD_FOLD_N / MONT_FOLD_N instance with the addend entering as cin = r
    and no prior destination content.
    """
    B = 1 << radix_bits
    assert 0 <= r < B
    z = [0] * n
    carry = r
    for i in range(n):
        t = x_limbs[i] * y + carry
        assert 0 <= t < B * B
        z[i] = t % B
        carry = t // B
    return z, carry


def addmulvvww(radix_bits, n, x_limbs, m, y_limbs, a):
    """Corrected §1.6 recurrence for addMulVVWW.

        Z' = (X + m*Y + a) mod B**n ,   c = (X + m*Y + a) div B**n

    with c_0 = a and t_i = x_i + m*y_i + c_i, s_i = t_i mod B,
    c_{i+1} = t_i div B.  The destination array is written from scratch: the
    equation has no Z' pre-state term.  (Argument order and whether the
    destination is read are to-derive-from-object; see §2.6.)
    """
    B = 1 << radix_bits
    assert 0 <= a < B
    z = [0] * n
    carry = a
    for i in range(n):
        t = x_limbs[i] + m * y_limbs[i] + carry
        assert 0 <= t < B * B
        z[i] = t % B
        carry = t // B
    return z, carry


def from_limbs(radix_bits, limbs):
    v = 0
    for limb in reversed(limbs):
        v = (v << radix_bits) | limb
    return v


def check_addmulvvw(radix_bits, n, x, y, z):
    B = 1 << radix_bits
    z2, c = addmulvvw(radix_bits, n, x, y, z)
    X, Z = from_limbs(radix_bits, x), from_limbs(radix_bits, z)
    S = Z + X * y
    assert from_limbs(radix_bits, z2) == S % (B ** n), "low part mismatch"
    assert c == S // (B ** n), "carry mismatch"
    assert c <= y, "carry bound c <= y violated (C)"
    carry = 0
    for i in range(n):
        t = z[i] + x[i] * y + carry
        # (R): s_i + B*c_{i+1} = z_i + x_i*y + c_i
        assert B * (t // B) + (t % B) == t
        assert z2[i] == t % B
        carry = t // B
    return z2, c


def check_addvv(radix_bits, n, x, y):
    B = 1 << radix_bits
    z2, c = addvv(radix_bits, n, x, y)
    S = from_limbs(radix_bits, x) + from_limbs(radix_bits, y)
    assert from_limbs(radix_bits, z2) == S % (B ** n), "addVV low part mismatch"
    assert c == S // (B ** n), "addVV carry mismatch"
    assert c <= 1, "addVV carry bound c <= 1 violated"
    return z2, c


def check_muladdvww(radix_bits, n, x, y, r):
    B = 1 << radix_bits
    z2, c = muladdvww(radix_bits, n, x, y, r)
    S = from_limbs(radix_bits, x) * y + r
    assert from_limbs(radix_bits, z2) == S % (B ** n), "mulAddVWW low mismatch"
    assert c == S // (B ** n), "mulAddVWW carry mismatch"
    # tight bound: S <= (B^n - 1)*y + (B - 1) < B^n*(y + 1)  ==>  c <= y
    assert c <= y, "mulAddVWW carry bound c <= y violated"
    return z2, c


def check_addmulvvww(radix_bits, n, x, m, y, a):
    B = 1 << radix_bits
    z2, c = addmulvvww(radix_bits, n, x, m, y, a)
    S = from_limbs(radix_bits, x) + m * from_limbs(radix_bits, y) + a
    assert from_limbs(radix_bits, z2) == S % (B ** n), "addMulVVWW low mismatch"
    assert c == S // (B ** n), "addMulVVWW carry mismatch"
    # Corrected final bound (XCII.360 / T11.57.4.1).  With R = B**n and
    # 0 <= X, Y < R, 0 <= m, a <= B - 1, for fixed m:
    #
    #   S = X + m*Y + a <= (R-1) + m*(R-1) + (B-1)
    #     = (m+1)(R-1) + (B-1)
    #     = R*(m+1) + (B - 2 - m).
    #
    # The residual is B - 2 - m, not B - 1 - m: expanding (m+1)(R-1)
    # subtracts m+1.  For m <= B-2 the residual is in [0, B) <= [0, R), so
    # c = S div R <= m+1.  For m = B-1 the residual is -1, so c <= m.  The
    # per-limb recurrence keeps c a radix digit (c <= B-1).  Hence
    #
    #   c <= min(m+1, B-1) =: c_max,
    #
    # with c = m+1 attained iff m <= B-2 (X = Y = R-1, a = B-1) and
    # unattainable at m = B-1 where c_max = B-1 = m.
    c_max = min(m + 1, B - 1)
    assert c <= c_max, "addMulVVWW carry bound c <= min(m+1, B-1) violated"
    assert c < B, "addMulVVWW carry left the radix"
    return z2, c


def rand_case(radix_bits, n, rng):
    B = 1 << radix_bits
    x = [rng.randrange(B) for _ in range(n)]
    z = [rng.randrange(B) for _ in range(n)]
    y = rng.randrange(B)
    return x, y, z


def sweep(check, radix_bits, n, rng, trials):
    """Run ``trials`` random cases of a 3-stream shape (x, y, z)."""
    for _ in range(trials):
        x, y, z = rand_case(radix_bits, n, rng)
        check(radix_bits, n, x, y, z)


# --- XCII.360 / T11.57.4.3: deterministic corpora -------------------------
#
# Uniform random sampling rarely lands on the maximal-word corners that decide
# the carry bounds, so two extra corpora are run: an exhaustive enumeration
# over tiny radices, and a constructed boundary corpus of maximal and
# alternating words at the 64-bit radix.  Neither draws from ``rng``.

EXHAUSTIVE_GRID = (
    # (radix_bits, n); B = 2**radix_bits, fully enumerated in every slot
    (1, 1), (1, 2), (1, 3),
    (2, 1), (2, 2),
    (3, 1), (3, 2),
    (4, 1),
)

BOUNDARY_WIDTHS = (1, 2, 4, 16)
LIMB_PATTERNS = ("zero", "max", "alt_lo_hi", "alt_hi_lo", "one_low", "one_high")


def limb_pattern(name, n, B):
    """A named deliberate limb pattern of width n in radix B."""
    if name == "zero":
        return [0] * n
    if name == "max":
        return [B - 1] * n
    if name == "alt_lo_hi":
        return [0 if i % 2 == 0 else B - 1 for i in range(n)]
    if name == "alt_hi_lo":
        return [B - 1 if i % 2 == 0 else 0 for i in range(n)]
    if name == "one_low":
        return [1] + [0] * (n - 1)
    if name == "one_high":
        return [0] * (n - 1) + [1]
    raise ValueError(name)


def exhaustive_addmulvvw(bits, n):
    B = 1 << bits
    count = 0
    for xa in itertools.product(range(B), repeat=n):
        x = list(xa)
        for y in range(B):
            for za in itertools.product(range(B), repeat=n):
                check_addmulvvw(bits, n, x, y, list(za))
                count += 1
    return count


def exhaustive_addvv(bits, n):
    B = 1 << bits
    count = 0
    for xa in itertools.product(range(B), repeat=n):
        for ya in itertools.product(range(B), repeat=n):
            check_addvv(bits, n, list(xa), list(ya))
            count += 1
    return count


def exhaustive_muladdvww(bits, n):
    B = 1 << bits
    count = 0
    for xa in itertools.product(range(B), repeat=n):
        x = list(xa)
        for y in range(B):
            for r in range(B):
                check_muladdvww(bits, n, x, y, r)
                count += 1
    return count


def exhaustive_addmulvvww(bits, n):
    B = 1 << bits
    count = 0
    xsys = [list(p) for p in itertools.product(range(B), repeat=n)]
    for x in xsys:
        for m in range(B):
            for y in xsys:
                for a in range(B):
                    check_addmulvvww(bits, n, x, m, y, a)
                    count += 1
    return count


def boundary_corpus():
    """Constructed maximal/alternating cases at radix 2^64."""
    B = 1 << 64
    counts = {"addmulvvw": 0, "addvv": 0, "muladdvww": 0, "addmulvvww": 0}
    for n in BOUNDARY_WIDTHS:
        pats = {p: limb_pattern(p, n, B) for p in LIMB_PATTERNS}
        for px in LIMB_PATTERNS:
            x = pats[px]
            for y in (0, 1, B - 2, B - 1):
                for pz in LIMB_PATTERNS:
                    check_addmulvvw(64, n, x, y, pats[pz])
                    counts["addmulvvw"] += 1
            for py in LIMB_PATTERNS:
                check_addvv(64, n, x, pats[py])
                counts["addvv"] += 1
            for y in (0, 1, B - 2, B - 1):
                for r in (0, 1, B - 1):
                    check_muladdvww(64, n, x, y, r)
                    counts["muladdvww"] += 1
            for m in (0, 1, B - 2, B - 1):
                for py in LIMB_PATTERNS:
                    for a in (0, 1, B - 1):
                        check_addmulvvww(64, n, x, m, pats[py], a)
                        counts["addmulvvww"] += 1
    return counts


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", type=int, default=SEED)
    ap.add_argument(
        "--trials",
        type=int,
        default=DEFAULT_TRIALS,
        help=f"random cases per (radix, width) pair (default {DEFAULT_TRIALS})",
    )
    args = ap.parse_args(argv)

    rng = random.Random(args.seed)
    random_total = 0

    # 1. Randomized cross-check of addMulVVW against Python big integers.
    trials = 0
    for bits in RADICES:
        for n in WIDTHS:
            for _ in range(args.trials):
                x, y, z = rand_case(bits, n, rng)
                check_addmulvvw(bits, n, x, y, z)
                trials += 1
    print("random_trials_ok", trials)
    random_total += trials

    # 2. Small hand-auditable vector (N=2, B=2^64).
    x = [0xFFFFFFFFFFFFFFFF, 0x0000000000000002]
    y = 0x3
    z = [0x0000000000000001, 0xFFFFFFFFFFFFFFFE]
    z2, c = check_addmulvvw(64, 2, x, y, z)
    print("V_small_B=2^64 N=2")
    print("  X =", [hex(v) for v in x])
    print("  y =", hex(y))
    print("  Z =", [hex(v) for v in z])
    print("  Z' =", [hex(v) for v in z2])
    print("  c =", hex(c))

    # 3. 1024-bit case (N=16), a structured all-ones-ish vector.
    n = 16
    x = [0xFFFFFFFFFFFFFFFF] * n
    y = 0xFFFFFFFFFFFFFFFF
    z = [(0x0123456789ABCDEF * (i + 1)) & MASK64 for i in range(n)]
    z2, c = check_addmulvvw(64, n, x, y, z)
    print("V_1024_structured N=16")
    print("  X =", [hex(v) for v in x])
    print("  y =", hex(y))
    print("  Z =", [hex(v) for v in z])
    print("  Z' =", [hex(v) for v in z2])
    print("  c =", hex(c))
    print("  Z+X*y =", hex(from_limbs(64, z) + from_limbs(64, x) * y))

    # 4. 1024-bit case (N=16), deterministic pseudo-random vector.
    x = [rng.randrange(1 << 64) for _ in range(n)]
    y = rng.randrange(1 << 64)
    z = [rng.randrange(1 << 64) for _ in range(n)]
    z2, c = check_addmulvvw(64, n, x, y, z)
    print(f"V_1024_random N=16 seed={args.seed}")
    print("  X =", [hex(v) for v in x])
    print("  y =", hex(y))
    print("  Z =", [hex(v) for v in z])
    print("  Z' =", [hex(v) for v in z2])
    print("  c =", hex(c))

    # 5. Edge vectors for the addMulVVW carry bound (C).
    n = 4
    edge = [
        ("all_zero", [0] * n, 0, [0] * n),
        ("x_max_y_max_z_max", [2**64 - 1] * n, 2**64 - 1, [2**64 - 1] * n),
        ("x_max_y_max_z_zero", [2**64 - 1] * n, 2**64 - 1, [0] * n),
        ("y_zero", [2**64 - 1] * n, 0, [2**64 - 1] * n),
        ("y_one_z_max", [2**64 - 1] * n, 1, [2**64 - 1] * n),
    ]
    for name, x, y, z in edge:
        z2, c = check_addmulvvw(64, n, x, y, z)
        print("EDGE", name, "c =", hex(c), "bound c<=y:", c <= y)

    # 6. addVV: the corrected instantiation (MONT_FOLD_N with d = 1).
    trials = 0
    for bits in RADICES:
        for n in WIDTHS:
            for _ in range(args.trials):
                x, _, y = rand_case(bits, n, rng)
                check_addvv(bits, n, x, y)
                trials += 1
    print("addVV_random_trials_ok", trials)
    random_total += trials
    x = [MASK64] * 4
    y = [MASK64] * 4
    z2, c = check_addvv(64, 4, x, y)
    print("V_addVV_max N=4")
    print("  Z' =", [hex(v) for v in z2])
    print("  c =", hex(c))

    # 7. mulAddVWW: addend as the incoming carry, no prior destination content.
    trials = 0
    for bits in RADICES:
        for n in WIDTHS:
            for _ in range(args.trials):
                x, y, _ = rand_case(bits, n, rng)
                r = rng.randrange(1 << bits)
                check_muladdvww(bits, n, x, y, r)
                trials += 1
    print("mulAddVWW_random_trials_ok", trials)
    random_total += trials
    z2, c = check_muladdvww(64, 4, [MASK64] * 4, MASK64, MASK64)
    print("V_mulAddVWW_max N=4")
    print("  Z' =", [hex(v) for v in z2])
    print("  c =", hex(c))

    # 8. addMulVVWW: two input arrays, a word multiplier, a word addend.
    trials = 0
    for bits in RADICES:
        for n in WIDTHS:
            for _ in range(args.trials):
                x, m, y = rand_case(bits, n, rng)
                a = rng.randrange(1 << bits)
                check_addmulvvww(bits, n, x, m, y, a)
                trials += 1
    print("addMulVVWW_random_trials_ok", trials)
    random_total += trials
    z2, c = check_addmulvvww(64, 4, [MASK64] * 4, MASK64, [MASK64] * 4, MASK64)
    print("V_addMulVVWW_max N=4")
    print("  Z' =", [hex(v) for v in z2])
    print("  c =", hex(c))

    # 9. Exhaustive small-radix sweep (XCII.360 / T11.57.4.3).
    ex = {"addmulvvw": 0, "addvv": 0, "muladdvww": 0, "addmulvvww": 0}
    for bits, n in EXHAUSTIVE_GRID:
        ex["addmulvvw"] += exhaustive_addmulvvw(bits, n)
        ex["addvv"] += exhaustive_addvv(bits, n)
        ex["muladdvww"] += exhaustive_muladdvww(bits, n)
        ex["addmulvvww"] += exhaustive_addmulvvww(bits, n)
    for k in ("addmulvvw", "addvv", "muladdvww", "addmulvvww"):
        print("exhaustive_trials_ok", k, ex[k])
    print("exhaustive_trials_ok_total", sum(ex.values()))

    # 10. Constructed carry-boundary corpus at radix 2^64.
    bc = boundary_corpus()
    for k in ("addmulvvw", "addvv", "muladdvww", "addmulvvww"):
        print("boundary_trials_ok", k, bc[k])
    print("boundary_trials_ok_total", sum(bc.values()))

    # 11. (C_AWW) capacity witnesses: c = m+1 attained iff m <= B-2.
    print("AWW_bound_witnesses B=2^64 N=4")
    BB = 1 << 64
    for m in (0, 1, BB - 2, BB - 1):
        _, c = check_addmulvvww(64, 4, [BB - 1] * 4, m, [BB - 1] * 4, BB - 1)
        print(
            "  m =", hex(m), "c =", hex(c),
            "c_max = min(m+1,B-1) =", hex(min(m + 1, BB - 1)),
            "attains m+1:", c == m + 1,
        )

    print("aggregate_trials_ok", random_total + sum(ex.values()) + sum(bc.values()))
    print("OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
