# XCII.1 / 4.6 — first structure-routed acceptance: `bignum_double_p25519`

- **Date:** 2026-12-01
- **Branch:** `staging`
- **HEAD at commit:** `5e51fa5` (`XCII.1c: record phase B blocker …`); this receipt and the
  `stmt_check.sh` whitelist fix are the commit on top.
- **Seal:** tag `freeze-xcii1-structure` = `1df8fd6`; manifest
  `research/protocols/structure-dispatch-sealed-manifest.json` (`freeze_commit = 1df8fd6`).
- **Protocol:** `research/protocols/structure-dispatch-preregistration.md` §4.6.
- **Corpus:** s2n-bignum-bench v1.1 functional-correctness, 898 tasks (ARM 463 + x86 435).

## Result

**`arm.bignum_double_p25519` accepted. Coverage 36 → 37 of 898.**

The routine was routed by **shape class `D1`** into the **unchanged** folded additive residue close.
No task name and no curve constant selects the route.

## Identity pins

| file | sha256 |
|---|---|
| `src/tools/shape.rs` | `1eba57d6c1036d0daa5c182785e60290fa9f705b57eccdcbe926347acf2218ba` |
| `src/tools/emit.rs` | `92d186db12bdc2d046a40ac9be6c04af6f2280725d552975b8d76624fc836c4e` |
| `tools/bridge.ml` | `7b514cf8eae586cc877fe858f235dbc00cc64db6a96d5a29c84cf63e894abe28` (unchanged) |
| `tests/ix89/stmt_check.sh` | `fcc312a8…` (pre-append; now carries the `double` whitelist) |
| `target/release/emit` | `6e0deb09…` at review time (source pins above are the seal) |

## Artifacts (paths and digests; `.bench/` is git-ignored)

| artifact | size | sha256 |
|---|---|---|
| phase A emitted answer `.bench/ix89/gen/arm_double_p25519.phase.raw.answer` | 382,255 B | `c1585fa8b43e03b638cf9cd57aca19bee971d403dfa0025fdf6febf90dd859cc` |
| assembled fixture `.bench/dropin/arm/proofs/bignum_double_p25519.ml` | 391,134 B | `f0dafd4ecbec2de863ac9bab5da39db502c93c0bd889262ef0f6b96ab2175453` |
| proof-run output `.bench/dropin/arm/curve25519/bignum_double_p25519.correct` | 799,335 B | `b148f4d64df08b184140d5770f4df6385bc53ceafd60e9d501d979a7b866ca82` |
| statement cache `.bench/ix89/stmt/arm_double_p25519.stmt` | 13 lines | `SOURCE_DIGEST a3ddb9aa…` |

Upstream human proof (for the independence comparison, not used as a proof):
`.bench/human-baseline/arm/proofs/bignum_double_p25519.ml`, 5,892 B, `a3ddb9aa…`.

## Evidence, verbatim

Phase-A emission (sealed, `--sealed-eval`, `TEKMERION_ALG_CLOSE` unset per the freeze closure):

```
ROUTE class=D1 correction=add-constant-top-bit selector=per-limb-csel operands=equal limbs=4
wrote … mode=phase task=arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT accumulate=[2, 3, 5, 6, 8, 9, 10, 11] bytes=382255
```

Proof-run output (`.correct`):

```
TEKMERION_RESIDUE_CLOSE fired=1 kind=add limbs=4 radix_bits=256        (correct:22016)
STAMP_INF_BEFORE 67641951
STAMP_INF_AFTER 69878864
STAMP_INFERENCES 2236913                                               (correct:22026)
STATEMENT_OK task=arm.bignum_double_p25519 aconv=1 hyps=0 axioms=3     (correct:22131)
STATEMENT_CHECK_COMPLETE task=arm.bignum_double_p25519                  (correct:22135)
```

Proved theorem (verbatim tail):

```
val BIGNUM_DOUBLE_P25519_SUBROUTINE_CORRECT : thm = |- forall z x n pc returnaddress.
       …
           (\s. read PC s = returnaddress /\
                (n < p_25519 ==> bignum_from_memory (z,4) s = (2 * n) MOD p_25519))
```

Axioms (`axioms=3`, standard HOL Light — infinity, choice, eta):

```
exists f. ONE_ONE f /\ ~ONTO f
forall P x. P x ==> P ((@) P)
forall t. (\x. t x) = t
```

`Running time: 24.000000 sec`.

## Reproduction

Re-ran the sealed phase-A emission from the committed tree at `5e51fa5`:

```
tools/cap.sh --timeout 300 12G -- ./target/release/emit \
  --task arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT --mode phase \
  --out /tmp/xcii1-h1.repro.answer --sealed-eval \
  --sealed-manifest research/protocols/structure-dispatch-sealed-manifest.json \
  --freeze-tag freeze-xcii1-structure \
  --held-out p256 --held-out p384 --held-out p521
```

Output `bytes=382255`, digest `c1585fa8…` — **byte-identical** to the recorded answer. The phase-B
proof run was not re-executed here (it needs the full `HOLDIR` build); the recorded `.correct`
carries `STATEMENT_OK … aconv=1 hyps=0 axioms=3`.

## Independence disclosure

The emitted answer (`f0dafd4e…`, 391,134 B, `BRIDGE_ADD_REF_ALG_TAC` × 6) is **not** byte-identical to
the upstream human proof (5,892 B); it is ~66× larger and closes through the residue certificate. The
*shape insight* (doubling = the additive carry chain with equal operands) was informed by inspecting
the assembly and the human proof skeleton, as disclosed in the protocol §3. The accepted theorem is a
Tekmerion emission, not the human proof body.

## Scope and residual risks

- 1 of 6 held-out routines; 37 of 898. Evidence for **D1** only. D2 (p256, p384, sm2), D3 (p256k1),
  D4 (p521) remain refused by structure and need their own bridge plan.
- `STAMP_INFERENCES 2236913` is this run's stamped count; no controlled same-engine human doubling
  baseline exists, so it is not a comparison.
- The `.correct` is a recorded run, not independently re-executed in this receipt.
- Trusted base for the acceptance remains: HOL Light kernel, OCaml runtime, the assembler, the
  statement-extraction oracle (which reads the human proof's *conclusion* only), and the
  correspondence between the emitted tactic and the decoded object.
