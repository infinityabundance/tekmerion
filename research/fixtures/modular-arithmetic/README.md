# Modular reduction, inversion and iterative arithmetic fixture (T11.116.24 / XCII.745)

This is a deterministic synthetic/private fixture for `tools/modular_arith.py`.
It is not derived from a human proof file or from any `.bench` proof tree, and it
makes no claim about a public prime or a hardware routine.  The moduli are
explicit synthetic numeric values; the tool derives every reduction class and
identity from the numeric modulus value and never branches on a modulus name,
prime name, fixture name or task id.

## Synthetic moduli

* `pm127 = 2^127 - 13` (`d = 13`, 4 offset bits; classified pseudo-Mersenne
  with `k = 127`, also a 3-term sparse Solinas decomposition of `C = 13`:
  `1 - 4 + 16`).
* `sol127 = 2^127 - 2^64 + 1`, so `C = 2^64 - 1` has the 2-term non-adjacent
  decomposition `2^64 - 1` (terms `(-1, 0)` and `(+1, 64)`).
* `bar192 = 2^191 + 0x3c6ef372fe94f82b*2^64 + 0x9e3779b97f4a7c15`, an explicit
  synthetic 192-bit odd modulus whose offset `2^192 - bar192` is dense (not
  pseudo-Mersenne or sparse Solinas at the default 8-term bound), so it
  exercises Barrett digit count `n = 3` in base `2^64`, Montgomery radix
  `2^192`, and the generic/variable-modulus path.
* `comp32 = 2^32 - 1`, an odd composite synthetic modulus (`3 * 5 * 17 * 257 *
  65537`), used for non-invertible refusal (`a = 3`) and Bezout witnesses.
* `even_mod = 2^127 - 12`, an even synthetic modulus: pseudo-Mersenne/generic
  reduction works, while Montgomery and binary-GCD inversion refuse it as
  unsupported (`ModulusNotOdd` / `EvenModulusUnsupported`).
* `small17 = 17` with base `8`, `n = 2`: the Barrett error-bound boundary
  `x = 2703 = 159*17` has `q_hat = 157`, error `2`, `r0 = 34 = 2*p`, and two
  conditional subtractions (the derived upper bound is tight).
* `unit1 = 1`: boundary modulus for identification, generic reduction and
  too-small refusal on inversion/Montgomery.

## Cases and expected dispositions

`cases.json` contains 90 cases across 11 operations.  The committed evidence
report `research/receipts/xcii745-modular-arithmetic-results.json` records 74
reduced/inverted/identified certificates and 16 typed refusals.  Highlights:

* pseudo-Mersenne and Solinas folds at `0`, `1`, `p-1`, `p`, `p+1`, `2^k-1`,
  `2^k`, `2^k + c`, wide 381/511-bit inputs and an exact multiple-plus-`p-1`
  boundary; declared-width overflow is refused;
* Barrett at zero, `p-1`, `p`, `3p-1`, `b^(2n)-1`, a carry-boundary input, the
  small tight error-2 case, automatic digit count, input `>= b^(2n)` refusal
  and digit-count mismatch refusal;
* wide Barrett with one, three and four chunks in base `b^n`, including an
  all-maximum 768-bit input and a mixed shifted input;
* Montgomery at `T = 0, 1, R, p-1, p` (`m = R-1`), `p*R - 1` (boundary) and
  a mid-range composite-modulus input, plus out-of-range input, even-modulus
  and too-small-modulus refusals;
* generic fixed/variable modulus and iterative binary long division on odd,
  even, composite and `p = 1` moduli including wide inputs;
* extended-Euclid and binary-GCD inversion at `a = 1, 2, 3, 7`, `p-1`,
  `p-2`, a 135-step high-step input for `pm127`, composite-modulus invertible
  and non-invertible inputs, an even modulus for extended Euclid, and
  `zero`/`a >= p`/too-small refusals; Bezout mode for a non-coprime pair and
  `a = 0`.

Every successful case carries an exact certificate with a canonical SHA-256
digest; the verifier replays every identity, bound, invariant, ranking step and
matrix product independently of the generator.  Every refusal is recorded with
a stable typed code.
