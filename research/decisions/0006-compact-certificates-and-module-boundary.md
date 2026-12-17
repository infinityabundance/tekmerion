# 0006 — Compact per-limb certificates and the arithmetic module boundary

- **Status:** Accepted (structural prototype + source-boundary policy; no
  production proof route or kernel change)
- **Date:** 2026-12-17
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (record
  drafted with agent assistance on 2026-12-17; no session identifier or model
  name is recorded in the repository for that drafting session)
- **Decision record:** `research/decisions/0006-compact-certificates-and-module-boundary.md`
- **Related receipts:** `research/receipts/xcii695-montmul-scaling.md`
  (measured width scaling), `research/receipts/xcii706-montmul-preloaded-image.md`
  (wall-time-only preloaded helper image), `research/receipts/xcii700-mont-unguarded-primitives.md`
  (typed primitive extraction), `research/receipts/xcii707-adx-carry-graph.md`
  (typed carry graph), `research/receipts/xcii708-rsa-compact-certificate-plan.md`
  (this decision's implementation and evidence)
- **Related artifacts:** `src/tools/arith_derive/compact_certificate.rs`,
  `examples/xcii708_compact_certificate.rs`,
  `research/experiments/xcii708/` (`report.md`, `report.json`,
  `prototype-report.txt`), `tools/arith_boundary.py`,
  `tools/arith_boundary_baseline.json`, `tests/test_arith_boundary.py`,
  `tests/test_xcii708_report.py`

## Context

The width-general Montgomery constructor's measured peak RSS rises with a
local exponent of 3.904718 at widths 8→9 (XCII.695, one closed run per width
4..9; empirical log-log slope 2.828396).  Holding every derived theorem of a
large width in one proof state does not scale to RSA-sized limb counts.  The
reviewer asked for (i) a recorded honest scaling curve and a compact
sparse per-limb certificate/checking path beyond 9 limbs rather than holding
every derived theorem, and (ii) arithmetic operations extracted into
dedicated, typed, reusable modules so `src/tools/emit.rs` does not become the
principal architectural constraint as coverage approaches 898/898.

## Decision

1. **Sparse per-limb local obligations, composed by explicit adjacent links.**
   `src/tools/arith_derive/compact_certificate.rs` defines a compact
   certificate as a deterministic list of independently checkable local limb
   obligations (`LocalLimbStep`) plus explicit chain/link obligations
   (`LocalLinkObligation`).  Each local obligation carries boundary state —
   limb index, weight index, limb word, carry/borrow value and bound, modulus
   relation (`modulus`, `inverse`, base bits) and typed side conditions — and
   the exact local arithmetic relation
   `word_before + left*right + carry_before = word_after + 2^64 * carry_after`.
   Adjacent links check exact boundary continuity (word, carry, carry bound,
   weight, modulus relation, limb adjacency).  Refusals are typed for missing
   links, overbroad links/local steps/side-condition bounds, and carry, weight,
   modulus, boundary-word and side-condition mismatches.

2. **The checker streams one boundary and never collects intermediate derived
   theorems.**  `LimbChainChecker` retains at most one `LimbBoundary`, one
   local step and one link; `check_certificate` reports a structural
   `SparseCheckFootprint` with `max_live_boundaries = 1` and
   `retained_derived_theorems = 0`.  Serialization is canonical deterministic
   ASCII with byte/count size accounting (`CertificateSizeAccounting`: bytes,
   lines, local-step/link/header bytes, boundary records) — not an estimated
   RAM value.  Widths 4..9 are exercised with the concrete synthetic modulus
   family `2^32 + 2n + 1`; widths 10..16 exercise certificate data only.
   This is a structural/prototype checker, **not** a HOL Light kernel proof and
   **not** a measured RSA memory prediction.  Any future production
   integration must still discharge the local obligations in the kernel; until
   then no RSA memory claim is made, and the preloaded image (decision 0005)
   removes helper-load wall time only.

3. **Arithmetic proof recipes/primitives live in dedicated typed
   `arith_derive` modules; `emit.rs` remains an assembler/adapter.**  New
   arithmetic proof recipes, lemma blocks and tactic operations belong in named
   typed modules under `src/tools/arith_derive/` (for example
   `*_primitives.rs`, `carry_graph.rs`, `compact_certificate.rs`,
   `state_transition.rs`), authored as typed primitives with metadata or
   deterministic constructors.  They must not be added as new opaque proof
   strings or macros embedded in `src/tools/emit.rs`.  Every `.rs` file under
   `src/tools/arith_derive/` must be declared in `src/tools/arith_derive/mod.rs`.

4. **Recorded baseline and enforceable boundary.**  An opaque proof-string
   block is a raw Rust string literal of at least 1,024 bytes containing any of
   the proof markers `prove`, `REWRITE_TAC`, `MESON_TAC`, `CONV_TAC`, `TAUT`,
   `SUBGOAL_THEN`, `MATCH_MP_TAC`, `ARITH_TAC`.  The baseline
   (`tools/arith_boundary_baseline.json`, schema `tekmerion.arith-boundary/1`,
   measured at base commit `f195d7dd704cc2392b387524f6a7336e8c652c32`) records:

   | metric | baseline value |
   |---|---:|
   | `src/tools/emit.rs` lines | 43,797 |
   | `src/tools/emit.rs` bytes | 1,991,057 |
   | `src/tools/emit.rs` raw string blocks | 205 |
   | `src/tools/emit.rs` raw string bytes | 427,071 |
   | `src/tools/emit.rs` opaque proof-string blocks | 78 |
   | `src/tools/emit.rs` opaque proof-string bytes | 367,828 |
   | `src/tools/emit.rs` `macro_rules!` | 0 |
   | `src/tools/emit.rs` foreign proof includes (`.ml`/`.tactic`/`.proof`) | 0 |
   | dedicated typed modules (8 files, including `compact_certificate.rs`) | 13,778 lines / 543,099 bytes / 6 proof-string blocks (10,047 B) |
   | all `src/tools/arith_derive/*.rs` (58 files) | 80,039 lines / 3,170,224 bytes / 8 proof-string blocks (29,005 B) |

   `tools/arith_boundary.py --check` refuses: any increase in `emit.rs` opaque
   proof-block count or bytes; any new/edited opaque proof block outside the
   baseline digest+byte allowlist; any new `emit.rs` `macro_rules!`; any
   `.ml`/`.tactic`/`.proof` `include_str!`/`include_bytes!` in `emit.rs`; any
   missing dedicated typed module; or any unregistered `arith_derive` module.
   Line/byte deltas for `emit.rs` are reported without a brittle absolute
   line/byte ceiling.  Updating the baseline requires an amendment to this
   decision record with freshly measured values; the fixture tests in
   `tests/test_arith_boundary.py` exercise each refusal path.

## Consequences and limits

- The compact-certificate implementation is a structural prototype with unit
  tests and a deterministic report; it adds no axiom, kernel change or proof
  claim, and the measured scaling data remains widths 4..9 only.
- Illustrative extrapolation ratios in `research/experiments/xcii708/report.md`
  are explicitly labelled hypothetical/unmeasured; they are not absolute
  memory values and no RSA memory claim is made.
- The boundary audit is a deterministic source-text audit (scanned raw string
  literals and module registration); it does not measure runtime memory or
  prove that a typed module's proof text is mathematically correct.

## Amendment — XCII.712 almost-Montgomery square closes

- **Date:** 2026-12-17
- **Receipt:** `research/receipts/xcii712-amontsqr-production-generalisation.md`
- **Base commit:** `b1d21bc6c0452f080d7584066c2eafa5b0a02a87`
- **Reason:** T11.113.4 adds the generic typed `NatAMontSqr` route and four
  ported almost-Montgomery square close proof strings in `src/tools/emit.rs`
  (ARM p256/p384, x86 p256/p384, 4/6-limb word-carry `_alt` objects), selected
  structurally by `(idiom, limbs, op=sqr, almost=true)`.  No `macro_rules!`,
  foreign proof include or new `arith_derive` module was added; the dedicated
  typed modules are unchanged.  The measured baseline is therefore refreshed
  with the freshly measured values below (the baseline's allowlist admits the
  four new opaque proof blocks by digest+bytes).

| metric | amended baseline value |
|---|---:|
| `src/tools/emit.rs` lines | 44,357 |
| `src/tools/emit.rs` bytes | 2,017,370 |
| `src/tools/emit.rs` raw string blocks | 210 |
| `src/tools/emit.rs` raw string bytes | 445,557 |
| `src/tools/emit.rs` opaque proof-string blocks | 82 |
| `src/tools/emit.rs` opaque proof-string bytes | 385,893 |
| `src/tools/emit.rs` `macro_rules!` | 0 |
| `src/tools/emit.rs` foreign proof includes (`.ml`/`.tactic`/`.proof`) | 0 |
| dedicated typed modules (8 files) | 13,778 lines / 543,099 bytes / 6 proof-string blocks (10,047 B) |
| all `src/tools/arith_derive/*.rs` (58 files) | 80,690 lines / 3,197,197 bytes / 8 proof-string blocks (29,005 B) |

Four new opaque proof-string blocks (bytes / sha256):
`3737 d931854f1c28d7e057abae8174c0d76266014f295a9ceef3594a04cca6c4f894`,
`4866 2617d7bd917fbfc2b26d04a535dfde40b88359d4588c5d540920a68ab5883817`,
`3777 dcd48e1bbb493659becb6860f00ba7b06fcf3b6151cae87162f98cc5041b4baf`,
`5685 730ba48b7a8a63daa8987d9b9040860ccfd18aad011b08cfa852a7a048b2e54d`.
