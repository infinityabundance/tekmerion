# T11.139.18 — Shared certified arithmetic normal forms and compositional semantic lifting

- **Date:** 2026-12-28 (UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting and final HEAD `2e9788dc5289d6b9b34b8ccae7a402dcfba7b5bd`. No git write operation was performed; the orchestrator owns commits and pushes.
- **Scope:** TODO item T11.139.18 only: a shared certified arithmetic normal-form layer in `src/tools/arith_derive/normal_forms.rs`, first-class mask meaning in the existing relationship layer, family front ends for Montgomery arithmetic, CMUL and modular reduction, tests, native derived-output refresh and this receipt. No coverage or admission count changed by this task (286/898 unchanged by this task; ledgers and TODO/docs/decisions untouched).
- **Measurement directory:** `research/receipts/t11_139_shared_normal_forms_measurements/` (all files below 8,388,608 bytes; see `blob_sizes.txt` and `sha256sums.txt` there).
- **Disclosures:** No Python of any kind was used for any work, edit, build, test, measurement or verification. All heavy commands ran one at a time through the sanctioned reserve pattern `tools/cap_rss.sh --timeout <s> --policy reserve 16G -- env -u TEKMERION_CAP_CGROUP_ONLY -u TEKMERION_CAP_CGROUP_REPO -u TEKMERION_CAP_CGROUP_OWNER_PID CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 <cmd>` after `free -g` (available 39–42 GiB; the legacy 3× preflight requires 48 GiB). No cap was raised and `CAP_GUARD_OVERRIDE` was never used. No bound construction source (`tools/bridge*.ml`, Cadical modules, task scripts) or release emitter binary changed; no refreeze, artifact-store update or digest ripple was required. The two pre-existing untracked files (`Tekmerion 898 proof compiler roadmap.md`, `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`) were not read or modified. No protected/sealed target was probed, decoded or spent.

## 1. Anchors before and after

`anchors_before.txt` and `anchors_after.txt` are byte-identical; verbatim `anchors_after.txt`:

```text
$ git --no-pager rev-parse HEAD
2e9788dc5289d6b9b34b8ccae7a402dcfba7b5bd
$ git --no-pager branch --show-current
staging
$ sha256sum research/sealed/frozen.json tools/bridge.ml tools/bridge_cmul.ml tools/bridge_fwd_mont.ml target/release/emit target/release/emit_x86
535daf1bf1ef065d1386225064e8be4362a97637a425f7fc5b00140abc165d68  research/sealed/frozen.json
d361e6a415dc766f9bac08ab6e6963f03c6969946b63fbc9205ce1c5e484997e  tools/bridge.ml
c5eb5b67d93da45c68736227d673ed1d52d2a043477495930d6db6485be93b27  tools/bridge_cmul.ml
57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2  tools/bridge_fwd_mont.ml
8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75  target/release/emit
bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f  target/release/emit_x86
$ target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
$ target/debug/frozen_artifact verify --manifest research/sealed/frozen.json
verify: emit ok digest=8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75 bytes=9474824 stored=3053420 path=research/sealed/artifacts/sha256/8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75.xz
verify: emit_x86 ok digest=bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f bytes=9615824 stored=3078540 path=research/sealed/artifacts/sha256/bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

## 2. Design, exact API and production wiring

New production module `src/tools/arith_derive/normal_forms.rs` (2903 lines, 107663 bytes), registered as `mod normal_forms;` in `src/tools/arith_derive/mod.rs` and re-exported through `pub use normal_forms::*;`. It extends the existing arithmetic-derivation architecture rather than creating a parallel subsystem: every symbolic certificate calls the existing `find_certificate_with_budgets` rational span solver, congruence certification calls the existing `MachineSemantics::verify_candidate` on `RelationshipCandidate::Congruence`, bounds reuse supplied `SuppliedNonnegativityWitness` records, `RecoveredNormalForms` is produced by the existing `MontConstruction` and `BarrettCertificate` types, and no new solver or soundness shortcut is introduced.

### 2.1 First-class certified mask meaning

```rust
pub enum MaskPolarity { Direct, Complement }
pub struct MaskAndRow { pub constant: ExactInt, pub atom: String }
pub struct MaskMeaning {
    pub width_bits: u32,
    pub word_atom: String,
    pub carry_atom: String,
    pub polarity: MaskPolarity,
    pub and_rows: Vec<MaskAndRow>,
}
pub struct CertifiedMaskMeaning { pub meaning: MaskMeaning, pub value_relation: LinearForm,
    pub value_evidence: VerificationEvidence, pub and_rows: Vec<CertifiedMaskAndRow> }
pub fn certify_mask_meaning(meaning: &MaskMeaning, semantics: &MachineSemantics,
    budget: &NormalFormBudget) -> Result<CertifiedMaskMeaning, NormalFormRefusal>;
```

Direct polarity encodes `w = (2^width - 1)*c` and each `a_K = K*c`; complement polarity encodes `w = (2^width - 1)*(1 - c)` and `a_K = K*(1 - c)` (the neg/`word_not` mask family). Every row is certified as an exact linear consequence of the supplied `MachineSemantics` facts; a missing/false/invalid row refuses with a typed `NormalFormRefusal`.

The meaning is also a first-class relationship in the existing discovery layer (edits in `src/tools/arith_derive/relationship_discovery.rs`):

- `RelationshipClass::MaskMeaning` (`"mask_meaning"`) and `RelationshipCandidate::MaskMeaning { width_bits, word_atom, carry_atom, polarity, and_rows }`;
- `RelationshipRefusal::CompositeCandidate { class, relations, detail }` for the single-`LinearForm` translation, which is refused rather than silently linearised;
- `VerificationEvidence::CertifiedMaskMeaning(Box<CertifiedMaskMeaning>)`;
- `MachineSemantics::verify_candidate` special-cases the variant before `linear_relation`, calls `verify_mask_meaning_candidate` (which calls the same `certify_mask_meaning`), and returns `VerificationOutcome::Certified { relation: value_relation, verification: CertifiedMaskMeaning(...) }`. Budget stops propagate as `ObstructionRefusal::Budget`.

The two pre-existing exhaustive `VerificationEvidence` render matches in `tests/obstruction_relationships.rs` and `tests/xcii713_carry_bound_canonical.rs` were extended with the new evidence variant.

### 2.2 Shared normal forms

```rust
pub enum ArithmeticNormalForm {
    QuotientApproximation(QuotientApproximation),
    ResidualBound(ResidualBound),
    ModularCongruence(ModularCongruenceForm),
    ConditionalCorrection(ConditionalCorrectionForm),
}
pub enum CertifiedNormalForm { /* matching certified records */ }
pub fn certify_normal_form(form: &ArithmeticNormalForm, semantics: &MachineSemantics,
    budget: &NormalFormBudget) -> Result<CertifiedNormalForm, NormalFormRefusal>;
```

There is one core verifier (`certify_normal_form`) and one exact relation certifier (`certify_relation`), which invokes `find_certificate_with_budgets(&semantics.facts, relation, budgets)`, builds `VerificationEvidence::ExactLinearSpan`, distinguishes an exact refutation (`FalseUnderFacts`, facts plus relation derive `1 = 0`) from non-entailment (`NotEntailed`), and maps solver budget stops to a typed budget reason. No concrete assignment or simulation is ever a premise.

- **`QuotientApproximation`** — `width_bits`, `dividend`, `quotient`, `modulus: ExactInt`, `residual`, `decomposition: QuotientDecomposition`. `None` states `dividend - modulus*quotient - residual = 0`. `RadixPseudoMersenne { radix_bits, radix, delta, high, low, adjustment }` additionally states `dividend - radix*high - low = 0`, `quotient - high - adjustment = 0`, and `residual - low - delta*high + modulus*adjustment = 0`, with exact validation `radix = 2^radix_bits`, `modulus + delta = radix`, `0 < delta < modulus`.
- **`ResidualBound`** — `lower <= residual <= upper` with `CorrectionClass` (`None`, `AddModulus{max_steps}`, `SubtractModulus{max_steps}`, `EitherModulus{max_steps}`, `ConditionalSelect{max_steps}`, `Fold`). Equal bounds certify one exact equality relation `residual - lower = 0`. Strict bounds require explicit nonnegative complement witnesses `s` (`residual - s = lower`) and `t` (`residual + t = upper`), either supplied on the form or recovered deterministically by scanning the supplied facts and their supplied `SuppliedNonnegativityWitness` records; missing or negative witnesses fail closed.
- **`ModularCongruenceForm`** — `lhs = rhs (mod modulus)` with `CongruenceModulus::Word{width_bits}` (`2^width`) or `CongruenceModulus::Exact{modulus}` and an explicit quotient atom. Certification delegates to the existing `RelationshipCandidate::Congruence` verifier and returns its exact evidence.
- **`ConditionalCorrectionForm`** — `raw`, `corrected`, `modulus: ExactInt`, `correction` guard atom, a nested `ResidualBound` for the guard domain, `CorrectionDirection::{Subtract, Add, Either}`, `CorrectionClass`, and an optional `MaskMeaning`. The correction relation is `raw - corrected - modulus*correction = 0` (subtract/either) or `corrected - raw - modulus*correction = 0` (add); the guard bound is certified by the same shared residual-bound certifier; when a mask is present, the mask meaning is certified by the same mask certifier and the exact binding `correction - mask.carry = 0` is certified by the same relation certifier. Class/direction/bound mismatches refuse with `CorrectionClassMismatch`; an uncertified mask binding refuses with `MaskCarryMismatch`.

`NormalFormBudget` bounds width (`max_width_bits`, default 1024, hard ceiling 4096), relations per form (default 32, hard ceiling 64), and the exact linear-solver atom/row/coefficient-bit/elimination/fill-in budgets. `NormalFormRefusal` is typed and fail-closed for invalid budget, width, modulus, relation budget, atoms, mask row ceiling/constants, nonnegativity/bound witnesses, bound order, pseudo-Mersenne consistency, correction class, mask binding, missing family roles and refused source certificates.

### 2.3 Family front ends (same shared representation)

All three return `RecoveredNormalForms { family, quotient, residual_bound, congruence, conditional_correction }` whose forms are the shared types above and are certified by the same core verifier; no front end duplicates a solver.

- **Montgomery** (`ArithmeticFamily::Montgomery`): `recover_montgomery_normal_forms(&MontConstruction, &MachineSemantics, &ExactInt, Option<&MaskMeaning>, &NormalFormBudget)` (also `MontConstruction::recover_shared_normal_forms`). It reads the decoded `Quantity` roles from the existing shared `MontConstruction` (reduction `value`/`quotient`/`remainder`, correction `raw`/`corrected`/`modulus`/`borrow`), maps `MontOutputContract` bounds and `MontCorrection` to the shared bound/class, and adds a mask binding when supplied.
- **CMUL** (`ArithmeticFamily::Cmul`): `recover_cmul_normal_forms(&CmulFrontEndInput, &ExactInt, &MachineSemantics, &NormalFormBudget)`. It derives the bounded pseudo-Mersenne decomposition `p = 2^radix_bits - delta` from the supplied modulus (`derive_pseudo_mersenne`), recovers the radix quotient decomposition, a class-dependent residual bound, the modular congruence `dividend = residual (mod p)`, and (when the correction roles are present) the mask/guard conditional correction. Missing correction roles refuse with `MissingNormalForm`.
- **Modular reduction** (`ArithmeticFamily::ModularReduction`): `recover_modular_reduction_forms_from_barrett(&BarrettCertificate, &NormalFormBudget)` (also `BarrettCertificate::recover_shared_normal_forms`). `lift_barrett_semantics` re-runs the existing exact `BarrettCertificate::check` first, then lifts its exact identities and exact range/count facts into `MachineSemantics` (with explicit nonnegativity witnesses whose source is the checked certificate); the shared forms are certified by the one core verifier. A tampered certificate refuses with `SourceCertificateRefused`.

### 2.4 Production adapters

```rust
impl MachineSemantics {
    pub fn certify_normal_form(&self, form: &ArithmeticNormalForm,
        budget: &NormalFormBudget) -> Result<CertifiedNormalForm, NormalFormRefusal>;
    pub fn certify_mask_meaning(&self, meaning: &MaskMeaning,
        budget: &NormalFormBudget) -> Result<CertifiedMaskMeaning, NormalFormRefusal>;
}
impl MontConstruction { pub fn recover_shared_normal_forms(...); }
impl BarrettCertificate { pub fn recover_shared_normal_forms(...); }
```

No target, modulus or register literal appears in `normal_forms.rs`; the modulus enters as an argument recovered by the caller from the goal/semantics, and the test `generic_normal_form_module_has_no_target_modulus_or_register_literals` scans the module source for benchmark/curve names and concrete moduli. Concrete simulation is outside trust: the test `concrete_pointwise_models_never_certify_without_semantics` supplies pointwise-satisfying instances with empty semantics and requires refusal for all four forms and the mask meaning.

## 3. Tests and transfer

New integration test file `tests/t11_139_shared_normal_forms.rs` (1794 lines, 64963 bytes) with 13 tests:

- `certified_mask_meaning_covers_direct_and_complement_forms` — both polarities certified exactly, first-class `RelationshipCandidate::MaskMeaning` verified and adopted by `discover_relationships` with `CertifiedMaskMeaning` evidence;
- `mask_meaning_refusals_fail_closed` — missing fact, wrong constant, contradictory facts (`FalseUnderFacts`), zero width, out-of-range constant, duplicate atom, relation budget, invalid first-class candidate;
- `quotient_approximation_certifies_simple_and_pseudo_mersenne_forms` — simple `N = q*p + r` with concrete instance `81 = 7*11 + 4` evaluated through the relation, pseudo-Mersenne 4-relation decomposition with a concrete assignment, missing fact, wrong delta, power-of-two modulus refusal and relation budget;
- `residual_bounds_certify_and_fail_closed` — recovered lower/upper complement witnesses, equality bound, invalid order, missing upper witness, negative nonnegativity witness, false equality;
- `modular_congruence_forms_certify_and_fail_closed` — exact and `2^64` word moduli, zero modulus, missing quotient relation, contradictory facts;
- `conditional_correction_certifies_guard_bound_and_mask_binding` — subtract/add orientations, mask meaning plus exact carry binding, class/direction and class/bound mismatch, unlinked mask carry, contradictory correction relation;
- `montgomery_front_end_recovers_all_shared_forms` — all four shared forms from the shared `MontConstruction` at width 64 and a no-correction contract variant;
- `cmul_front_end_recovers_pseudo_mersenne_and_mask_guarded_forms` — chunked pseudo-Mersenne decomposition at 64 bits with delta 59, mask/guard correction, power-of-two refusal, missing role, missing fact;
- `modular_reduction_front_end_recovers_forms_from_barrett` — all four forms from the existing exact Barrett reduction certificate and tampered-certificate refusal;
- `shared_forms_are_identical_across_two_families_and_cross_certified` — transfer/deduplication: Montgomery (width 5, modulus 17) and Barrett (base 64, scale 1, modulus 17, input 2703) recover literally equal shared form records, and the one core verifier certifies the Montgomery forms against the lifted Barrett semantics and the Barrett forms against the Montgomery semantics;
- `reconstruction_determinism_and_budgets_are_bounded` — repeated certification/registration equality, deterministic relation reconstruction from normal-form fields, width/relation/atom budget refusals;
- `concrete_pointwise_models_never_certify_without_semantics` — concrete satisfaction without semantics refuses for all four forms and the mask meaning;
- `generic_normal_form_module_has_no_target_modulus_or_register_literals` — source scan negative control.

Module-internal unit tests in `normal_forms.rs` cover mask render/parse, pseudo-Mersenne derivation, correction-class tokens and exact relation-certifier acceptance/refusal.

Targeted output (`targeted_tests.out`), verbatim result and cap lines:

```text
     Running tests/obstruction_relationships.rs (target/debug/deps/obstruction_relationships-2232bf9e4abf8891)
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/t11_118_19_production_convergence.rs (target/debug/deps/t11_118_19_production_convergence-49e15cb9b35a6336)
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
     Running tests/t11_139_counterexample_refinement.rs (target/debug/deps/t11_139_counterexample_refinement-03354f9ef76ffe3c)
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running tests/t11_139_shared_normal_forms.rs (target/debug/deps/t11_139_shared_normal_forms-a4363d2db1732948)
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
     Running tests/xcii713_carry_bound_canonical.rs (target/debug/deps/xcii713_carry_bound_canonical-bb0c9708050097a9)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p2843176-i11256295.scope rss_cap_bytes=17179869184 rss_cap=16G rc=0 memory.max=17179869184 memory.swap.max=0 memory.peak_bytes=26955776 memory.peak_kb=26324 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
cap.sh: group=2843151 rc=0 sampled_group_peak_rss_kb=20064 max_process_vmhwm_kb=24440 elapsed_s=0.241 rlimit_as=disabled
```

Unit-test output (`unit_tests.out`), verbatim result and cap lines:

```text
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 1386 filtered out; finished in 0.00s
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p2843796-i11256376.scope rss_cap_bytes=17179869184 rss_cap=16G rc=0 memory.max=17179869184 memory.swap.max=0 memory.peak_bytes=12083200 memory.peak_kb=11800 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
cap.sh: group=2843771 rc=0 sampled_group_peak_rss_kb=26896 max_process_vmhwm_kb=26928 elapsed_s=0.065 rlimit_as=disabled
```

## 4. Full suite

The first full-suite run (`full_suite_first.out`, `RC=101`) found only two stale derived-output targets, both from the source digests embedded in the existing XCII.713 report after `relationship_discovery.rs` and `tests/xcii713_carry_bound_canonical.rs` changed: `t11_131_7h_experiments_batch3` and `t11_131_8a_python_test_batch`. The XCII.708 report/fixture also moved because the new module changed the `arith_derive` source inventory. All derived outputs were refreshed natively (§5), not hand-edited.

The final full no-fail-fast suite (`full_suite.out`) used the sanctioned reserve pattern with `tools/cap_rss.sh --timeout 3600 --policy reserve 16G -- ... cargo test --offline --no-fail-fast`; `FULL_RC=0`. Summary computed natively (`full_suite_summary.txt`):

```text
lines=577 passed=4769 failed=0 ignored=9
```

Verbatim cap lines from `full_suite.out`:

```text
mem_policy: policy=reserve exclusive_host=0 cap_bytes=17179869184 cap_kb=16777216 available_bytes=42119032832 available_kib=41131868 available_gib=39.226 reserve_bytes=8589934592 reserve_kb=8388608 margin_bytes=8589934592 margin_kb=8388608 required_available_bytes=25769803776 required_available_kb=25165824 max_safe_cap_bytes=33529098240 max_safe_cap_gb=31 psi_some_avg10=0.00 psi_full_avg10=0.00 psi_full_max=10.00 psi_some_max=50.00 psi_state=ok cgroup_v2=yes cgroup_memory_controller=yes cgroup_path=/user.slice/user-1000.slice/user@1000.service/app.slice/app-dev.zed.Zed@dd339c5724c348f89a774bf35b3e02bf.service cgroup_current_bytes=52199493632 cgroup_effective_max=max containment=cgroup_only swap_active=yes swap_devices=/dev/zram0 lock_state=not_checked lock_detail=none heavy_threshold_bytes=1073741824 heavy_competitors=0 heavy_pids=none baseline_pids=none exclusive_intent=none verdict=allow reason=ok blockers=none
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p2681963-i11030040.scope rss_cap_bytes=17179869184 rss_cap=16G rc=0 memory.max=17179869184 memory.swap.max=0 memory.peak_bytes=1655545856 memory.peak_kb=1616744 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
cap.sh: group=2681938 rc=0 sampled_group_peak_rss_kb=1477112 max_process_vmhwm_kb=1385268 elapsed_s=1129.564 rlimit_as=disabled
```

The full-suite run includes the new `t11_139_shared_normal_forms` target (13 passed, 0 failed) and the module unit tests (4 passed, 0 failed), with zero `test result: FAILED` lines and zero `failures:` blocks.

## 5. Native derived-output refresh

Adding `src/tools/arith_derive/normal_forms.rs` changed the XCII.708 source census; changing `relationship_discovery.rs` and `tests/xcii713_carry_bound_canonical.rs` changed the source digests bound in the XCII.713 report. Both were refreshed natively:

- `target/debug/experiment_xcii708_report` regenerated `research/experiments/xcii713`-independent `research/experiments/xcii708/report.json` and `.md`; `arith_derive_all` moved from `64 files / 88336 lines / 3482973 bytes` to `65 files / 91338 lines / 3594659 bytes`; `--check` reports OK (`xcii708_regenerate.out`, `derived_checks.out`).
- The XCII.708 fixture snapshot was rebuilt deterministically with `jq` from the native report JSON/Markdown and applied through `target/debug/fixture_refresh --root . --manifest research/fixture-refresh-manifest.json --apply` (`applied entries=12 updated=1 unchanged=11`); the manifest reason for `tests/fixtures/t11_131_7h/xcii708_report.json` was updated to record the T11.139.18 inventory change and new fixture sha256 `3b30237a69f6d96a333135677706df18a3b098249a06542a27db73f16b41078f`. `--check` reports `fixture_refresh: OK entries=12`.
- `target/debug/experiment_xcii713_report` regenerated `research/experiments/xcii713/report.json` and `.md` and `--check` reports `check=ok demo_sha256=736d355a351c7548bef4771a132b37b098e95fb218c4b6d3b13d96265f4eca44` (`xcii713_regenerate.out`). The XCII.713 fixture `tests/fixtures/t11_131_7h/xcii713.json` was refreshed with `jq` from the native report JSON/Markdown (`document` and `md` fields; parse/fixture-binding fields unchanged).

Verbatim derived checks (`derived_checks.out`):

```text
$ target/debug/experiment_xcii708_report --check
report: OK /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.json /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.md
$ target/debug/experiment_xcii713_report --check
experiment_xcii713_report: check=ok demo_sha256=736d355a351c7548bef4771a132b37b098e95fb218c4b6d3b13d96265f4eca44
$ target/debug/fixture_refresh --root . --manifest research/fixture-refresh-manifest.json --check
fixture_refresh: OK target=tests/fixtures/t11_131_2a/failure_store_verify.txt
fixture_refresh: OK target=tests/fixtures/t11_131_2b/generation_ed.csv
fixture_refresh: OK target=tests/fixtures/t11_131_4/benchmark/expected_script_sha256.txt
fixture_refresh: OK target=tests/fixtures/t11_131_6a/sealed/attempt2_prereg/expected.json
fixture_refresh: OK target=tests/fixtures/t11_131_7h/xcii708_report.json
fixture_refresh: OK target=tests/fixtures/t11_131_3/memory_ledger/ledger.expected.json
fixture_refresh: OK target=tests/fixtures/t11_131_3/memory_ledger/ledger.expected.md
fixture_refresh: OK target=tests/fixtures/t11_131_3/memory_ledger/build.stdout
fixture_refresh: OK target=tests/fixtures/t11_131_3/memory_ledger/check.stdout
fixture_refresh: OK target=tests/fixtures/t11_131_3/memory_ledger/adjudicate.stdout
fixture_refresh: OK target=tests/fixtures/t11_131_3/performance_ambitions_report/out.json
fixture_refresh: OK target=tests/fixtures/t11_131_3/performance_ambitions_report/out.md
fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json
```

## 6. Lints and final checks

Verbatim outputs are stored in the measurement directory (`receipt_lint.out`, `todo_lint.out`, `freeze_verify.out`, `frozen_artifact.out`):

```text
$ target/debug/receipt_lint research/receipts
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=95721 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
$ target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
$ target/debug/frozen_artifact verify --manifest research/sealed/frozen.json
verify: emit ok digest=8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75 bytes=9474824 stored=3053420 path=research/sealed/artifacts/sha256/8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75.xz
verify: emit_x86 ok digest=bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f bytes=9615824 stored=3078540 path=research/sealed/artifacts/sha256/bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

After the receipt was added, the receipt/governance targets were re-run with it present (`post_receipt_targeted.out`, `RC=0`), verbatim result lines:

```text
     Running tests/t11_131_5_governance_tools.rs (target/debug/deps/t11_131_5_governance_tools-b0dbd0f19c2030b2)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.83s
     Running tests/t11_131_7i_specs_receipts_discovery_tools.rs (target/debug/deps/t11_131_7i_specs_receipts_discovery_tools-a1358cb8a821841d)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.56s
     Running tests/t11_134_receipt_lint.rs (target/debug/deps/t11_134_receipt_lint-54fb91ceef16a352)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.32s
     Running tests/tools_receipt.rs (target/debug/deps/tools_receipt-e5e08d44a80d3c62)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

## 7. Files changed or added in the working tree (no git write)

| path | bytes | sha256 |
|---|---:|---|
| `src/tools/arith_derive/normal_forms.rs` | 107663 | `40070a9a8f967a42086b69984b0e16c483f8d2b84e5fbfcc8fde95eb52a847b7` |
| `src/tools/arith_derive/relationship_discovery.rs` | 71424 | `20593ad8a51d08cab89e206f17e05746097d1ae10b4c4679c73d68c51e088156` |
| `src/tools/arith_derive/mod.rs` | 23452 | `903551a67a869ec201d5274ae11b5daad952f25d261feeebdbc6665608adfd03` |
| `tests/t11_139_shared_normal_forms.rs` | 64963 | `24472d6d945a8a586d1146326ec6e855051026401fe8e6d54727ec74ccc5edea` |
| `tests/obstruction_relationships.rs` | 35096 | `9011e555dc52dea17313e020b70b9fae1763851c531010379f25e09627f27117` |
| `tests/xcii713_carry_bound_canonical.rs` | 32180 | `3ade30fc26999a89d68575cc7fbba6950db7b7751b26c9e61fe407f3f02d6e66` |
| `research/experiments/xcii708/report.json` | 19635 | `dda7b9bb9492c2ebc1a8160b92ca0e55e71d3cb771574123f1af13c2abb33e14` |
| `research/experiments/xcii708/report.md` | 6263 | `667230114a7d33993054970e4eec8a32d0d46b8c727c608f016955c9f287080e` |
| `tests/fixtures/t11_131_7h/xcii708_report.json` | 48591 | `3b30237a69f6d96a333135677706df18a3b098249a06542a27db73f16b41078f` |
| `tests/fixtures/t11_136_7_refresh_sources/xcii708_report.json` | 48591 | `3b30237a69f6d96a333135677706df18a3b098249a06542a27db73f16b41078f` |
| `research/experiments/xcii713/report.json` | 2953 | `ffb9e126e496c977a6e658c6f1357cbc3e6443fc4bfd4570870bd9c009cbeea5` |
| `research/experiments/xcii713/report.md` | 5379 | `c514aa12a84f1997f76a909c1e6dfbac68829d55d0d2834b1587fdff8d4989a6` |
| `tests/fixtures/t11_131_7h/xcii713.json` | 13688 | `cfe13e46e27c66f1f489878b2cee897d4c1caed82a63d588daed61ba9aab6e6c` |
| `research/fixture-refresh-manifest.json` | 13241 | `9de36b20ba3800d890417a63c5e0cef53a487d5bbab02e0e7b6d332ee9716064` |

All listed files are below 8,388,608 bytes. The receipt and every measurement file are listed with sizes and hashes in `research/receipts/t11_139_shared_normal_forms_measurements/blob_sizes.txt` and `sha256sums.txt`.

## 8. Honest limits and negative results

- The shared normal-form layer certifies symbolic relations from caller-supplied `MachineSemantics` and from existing checked `MontConstruction`/`BarrettCertificate` records; it does not parse raw assembly, decode a new routine, run the HOL Light kernel or close any proof obligation. No coverage or admission row changes; coverage remains 286/898.
- Front-end extraction needs family roles supplied by the existing decoded family semantics (quantities from `MontConstruction`, decoded CMUL role names, or a checked `BarrettCertificate`); the modulus is an argument recovered from the goal/semantics and is never hard-coded.
- `MaskMeaning` certifies the exact linear mask identities `w = (2^width - 1)c` (or complement) and each `word_and` identity. The `{0,1}` boolean domain of `c` is not itself a linear consequence; where a bounded guard is needed, it is certified separately as a `ResidualBound` with explicit nonnegative complement witnesses and fails closed when they are absent.
- When a first-class `RelationshipCandidate::MaskMeaning` is adopted by `DiscoveredRelationships`, the added linear relation is the primary word-value row; the full composite certificate (all `word_and` rows) is attached as `VerificationEvidence::CertifiedMaskMeaning`. A caller that needs every row in a fact matrix uses the certified `and_rows` relations directly.
- The Barrett front end lifts a checked concrete certificate's exact identities and range facts into symbolic `MachineSemantics`; it is a certificate-to-shared-form lift, not a new procedure for an arbitrary modular-reduction routine that lacks a checked source certificate. A tampered certificate refuses with `SourceCertificateRefused`.
- The CMUL pseudo-Mersenne decomposition exists only when the derived `delta = 2^radix_bits - modulus` satisfies `0 < delta < modulus`; powers of two refuse with `PseudoMersenneNotRepresentable`.
- The first full-suite run's two failures were stale derived outputs only and were resolved by native regeneration; the final run has `failed=0`.

## Orchestrator finalisation

- Orchestrator recorded decision
  `research/decisions/0054-shared-certified-arithmetic-normal-forms.md`, moved
  T11.139.18 from `TODO.md` to `research/todo-archive/T11.139.md`, and updated
  `README.md` and `CHANGELOG.md`.
- Native derived-output regeneration and fixture refresh ran for the
  documentation/queue movement; all targeted checks, `receipt_lint`
  (0 offenders), `todo_lint` (OK), `freeze_sealed_engine --verify`
  (`verify=ok`) and `frozen_artifact verify` (`verify=ok artifacts=2`) passed.
  No coverage, admission, ledger, construction-source or frozen-boundary
  change was made.
