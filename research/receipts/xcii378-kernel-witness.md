# XCII.378 — the kernel is the witness for `CertifiedDerivation` (T11.65.3)

Branch `staging`, parent `642b384`. One commit: **T11.65.3: make the kernel the witness for CertifiedDerivation**.

## 1. What changed

**New certification rung.** `CertificationLevel::ReplayedDerivation` (rank 1) sits
between `DerivedCandidate` (0) and `CertifiedDerivation` (2). The rest of the
ladder moves up by one: `MachineSemanticCertified` 3, `AdmittedTheorem` 4. The
token is `replayed-derivation`. `VerificationEvidence::level()` is still derived
from the recorded stages, never stored: the algebraic stage is
`CertifiedDerivation` only when its `CheckedDerivation` carries a kernel witness,
otherwise it is `ReplayedDerivation`.

**Witness type.** `certification::KernelWitness` carries:

- `theorem` — the kernel theorem name (e.g. `MONT_PROLOGUE_FOLD`);
- `statement_digest` — lowercase SHA-256 of the theorem's canonical statement;
- `instantiation_relation` — the digest of the relation of which the theorem is
  an instance (the per-pass `B·Z′ = Z + q·N` relation for the Montgomery fold).

`CheckedDerivation` stores `Option<KernelWitness>`, exposed as
`CheckedDerivation::kernel()`. `CertificationWitness::with_kernel` attaches the
verdict; `DiscoveryLabel::certified_derivation` refuses a witness without one
(`PromotionRefusal::MissingKernelWitness`), refuses a tampered digest
(`KernelDigestMismatch`), an unknown theorem (`KernelTheoremUnknown`) and a
witness bound to another relation (`KernelRelationMismatch`).
`DiscoveryLabel::replayed_derivation` records the explicit lower rung.

**Montgomery wiring.** `PrologueFold::build` now promotes through
`certified_derivation(witness.with_kernel(KernelWitness::new(
MONT_PROLOGUE_FOLD.id, MONT_PROLOGUE_FOLD_STATEMENT_DIGEST,
relation_digest(&origins.absorbed))))` when the committed file names the
theorem; if it does not, the same fold is recorded through
`replayed_derivation` at the lower `ReplayedDerivation` rung. Both bindings are
recorded on the certified path: which theorem (`MONT_PROLOGUE_FOLD`) and which
relation (`B·Z′ = Z + q·N`).

**Committed statements.** `research/axis-a/conservation-lemmas.json` records the
four kernel statements, generated from `.bench/conservation.log` by
`tools/conservation_digests.py`. `certification.rs` embeds the JSON with
`include_str!` and pins the same four digests as constants; promotion re-reads
the embedded file and the test
`the_committed_conservation_digests_match_the_embedded_constants` fails if either
side drifts.

## 2. Committed digests

Convention: SHA-256 (FIPS 180-4) of the statement text after the `|-` turnstile
in the kernel's `conservation_theorems` list, ANSI colour escapes removed, every
run of spaces/tabs/newlines collapsed to one space and trimmed (the
`tools/w1_hol_capture.ml` `canon` convention).

| theorem | hyps | stamp | statement SHA-256 |
|---|---|---|---|
| `MONT_PROLOGUE_FOLD` | 0 | [1; 2; 3] | `366c470f1a97ec8f211ab6a47244b8f87f00b92dc247bf88d88f740a75f95361` |
| `M5_EQUIVALENCE` | 0 | [1; 2; 3] | `3a16165fd3d31c66804d4ec004012557f9b92142351d6f1e92a1067a531640dc` |
| `OUTER_SHIFT_FOLD` | 0 | [1; 2; 3] | `5358bb990c3e541e26642cea3d8c6d6957e9fa9d47e1ccc42ac3fa424fbd9c5f` |
| `RADIX_FOLD` | 0 | [1; 2; 3] | `0646c766b4b5bf4f1698cc2c3ac3abeb84ef139bb1b026b1127f440985ef3bbd` |

Reproduce (and fail on drift):

```
python3 tools/conservation_digests.py --check
conservation_digests: OK (/mnt/1tb_kingston/Tekmerion/research/axis-a/conservation-lemmas.json matches /mnt/1tb_kingston/Tekmerion/.bench/conservation.log)
  MONT_PROLOGUE_FOLD hyps=0 stamp=[1, 2, 3] sha256=366c470f1a97ec8f211ab6a47244b8f87f00b92dc247bf88d88f740a75f95361
  M5_EQUIVALENCE hyps=0 stamp=[1, 2, 3] sha256=3a16165fd3d31c66804d4ec004012557f9b92142351d6f1e92a1067a531640dc
  OUTER_SHIFT_FOLD hyps=0 stamp=[1, 2, 3] sha256=5358bb990c3e541e26642cea3d8c6d6957e9fa9d47e1ccc42ac3fa424fbd9c5f
  RADIX_FOLD hyps=0 stamp=[1, 2, 3] sha256=0646c766b4b5bf4f1698cc2c3ac3abeb84ef139bb1b026b1127f440985ef3bbd
rc=0
```

The log and JSON could be compared because `.bench/conservation.log` prints both
the `conservation_theorems` association list (the statements) and the
`NAME hyps=… stamp=[…]` summary lines. No kernel theorem was re-run and
`tools/conservation_check.ml` was not touched.

## 3. Resource check

```
free -g
              total        used        free      shared  buff/cache   available
Mem:             125          26          76           0          23          99
Swap:            125          42          82
```

Every command below ran through `tools/cap.sh 8G --`; one at a time.

## 4. Test output (verbatim)

### Accept, refuse, tamper, wrong relation (the four required tests)

```
tools/cap.sh 8G -- cargo test --offline --lib certification::tests
test tools::arith_derive::certification::tests::a_recorded_kernel_witness_promotes_to_a_certified_derivation ... ok
test tools::arith_derive::certification::tests::a_kernel_witness_for_another_relation_is_refused ... ok
test tools::arith_derive::certification::tests::a_rust_only_replay_is_below_certified ... ok
test tools::arith_derive::certification::tests::a_tampered_kernel_digest_is_refused ... ok
test tools::arith_derive::certification::tests::an_unknown_kernel_theorem_is_refused ... ok
test tools::arith_derive::certification::tests::the_committed_conservation_digests_match_the_embedded_constants ... ok
```

(The filter `certification::tests` also ran every pre-existing certification
test; they all passed. The six lines above are the new ones.)

### Library suite

```
tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 786 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.28s
cap.sh: group=2404279 rc=0 sampled_group_peak_rss_kb=3270044 max_process_vmhwm_kb=3334860
```

### Montgomery discovery suite

```
tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
test the_montgomery_prologue_is_absorbed_and_promoted_to_a_certified_derivation ... ok
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap.sh: group=2405818 rc=0 sampled_group_peak_rss_kb=3607296 max_process_vmhwm_kb=3695184
```

### Three integrity tests

```
tools/cap.sh 8G -- cargo test --offline --test checker_independence
running 4 tests
test the_checker_only_imports_expr_and_exact_int ... ok
test the_facade_declares_the_checker_and_its_basis ... ok
test the_checker_source_never_names_an_inference_module ... ok
test the_module_graph_has_no_path_from_the_checker_to_the_inference_engine ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=2408360 rc=0 sampled_group_peak_rss_kb=136324 max_process_vmhwm_kb=129028
```

### Existing Rust-replay binding suite (kept green)

`tests/tools_arith_derive.rs` encoded the old one-argument promotion ladder. Its
three promotions now attach the committed kernel witness; no assertion was
removed or loosened.

```
tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 152 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.24s
cap.sh: group=2410447 rc=0 sampled_group_peak_rss_kb=91112 max_process_vmhwm_kb=59056
```

### Clippy

```
tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.78s
cap.sh: group=2408504 rc=0 sampled_group_peak_rss_kb=3297044 max_process_vmhwm_kb=1378072
```

### Formatting

`rustfmt --check --edition 2021` on every file edited here is clean:
`src/tools/arith_derive/certification.rs`,
`src/tools/arith_derive/montgomery.rs`,
`src/tools/arith_derive/remainder.rs`,
`tests/tools_arith_derive.rs`,
`tests/xcii364_mont_discovery.rs`.

`cargo fmt --check` still reports pre-existing diffs in `src/bin/proof_dag.rs`
(not edited by this task), so only the edited files were formatted.

## 5. Files

Edited: `src/tools/arith_derive/certification.rs`,
`src/tools/arith_derive/montgomery.rs`,
`src/tools/arith_derive/remainder.rs`,
`tests/xcii364_mont_discovery.rs`, `tests/tools_arith_derive.rs`,
`research/CLAIMS.md` (live-certification row only), `TODO.md` (T11.65.3 only).
New: `tools/conservation_digests.py`,
`research/axis-a/conservation-lemmas.json`, this receipt.

Not touched: `tools/conservation_check.ml`, `tools/montredc_check.ml`,
`research/sealed/**`, `research/specs/go-addmulvvw-*`, `tools/cap.sh`,
`src/tools/emit.rs`, any `proofs/<base>.ml`.
