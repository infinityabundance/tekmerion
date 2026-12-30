# T11.143.4 — `re_adjudicate` semantics-model allowlist integration

- **Task:** T11.143.4 (P0) — wire the existing validated T11.137.7 hash-only
  semantics-model allowlist into `re_adjudicate` without unlocking proof
  directories, inventing digests, duplicating policy or weakening validation.
- **Repository / branch:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
  HEAD `faa50979a2460fc5e76ddf5dbf7629edbd9861d8`. No git history write was performed.
- **Compliance:** native Rust only; no Python or Python tool was invoked; no
  `.py` file was edited; no locked proof directory was unlocked or read; no
  coverage, census, ledger or committed observation file was edited; the
  official evaluator was not run; the two pre-existing untracked files were not
  touched. All heavy commands ran sequentially through `tools/cap.sh` /
  `tools/cap_cargo.sh` with an explicit 16G cap and timeout, after recording
  `free -g` (available 68–69 GiB; 16G ≤ available/3).

## 1. Shared allowlist API reused (no duplicated policy)

`src/tools/semantics_model_allowlist.rs` is the existing T11.137.7 validator
(unchanged; sha256 `c54f4abf64b745ea13c721e299ce235c03337770d58b3a7f696d38fa88ab3742`).
`re_adjudicate` now reuses it through the same committed path and schema:

- `crate::tools::admission_lifecycle::derive_semantics_model(root, arch)` — the
  existing locked-tree derivation used by admission. It validates the
  committed allowlist at `research/axis-a/isa-semantics-model-allowlist.json`
  (`semantics_model_allowlist::REL`, schema
  `tekmerion.isa-semantics-model-allowlist/v1`, task `T11.137.7`), requires the
  exact arch/path entry, and cross-checks the entry digest and byte length
  against the recorded accepted observations consensus under the pinned
  s2n-bignum commit. It proves the proof tree is locked using filesystem
  metadata only.
- `crate::tools::semantics_model_allowlist::allowance_for_locked_path(root,
  arch, locked_rel)` — the shared allowlist lookup used for the case where the
  proof-tree directory itself is absent; it accepts only the exact
  `.bench/s2n-bignum/<arch>/proofs/base.ml` architecture/path entry and fails
  closed on a missing/malformed allowlist or no matching entry.
- `crate::tools::evidence_metrics::SEMANTICS_FILE` — the shared arch →
  `<arch>/proofs/base.ml` mapping (replaces the local arm/x86 branch).

No digest is hard-coded in source. The committed allowlist is unchanged:
`research/axis-a/isa-semantics-model-allowlist.json` sha256
`f5c26e4476d6e57be979a0d0b1b9cd25f91312a17e5069ba33b2cf38153ffcd9`.

## 2. Change summary

Only `src/tools/re_adjudicate.rs` was edited in `src/` (no shared-module
visibility change was needed) and the new test
`tests/t11_143_4_re_adjudicate_semantics_allowlist.rs` was added.

`git diff --stat -- src/tools/re_adjudicate.rs`:

```text
 src/tools/re_adjudicate.rs | 137 ++++++++++++++++++++++++++++++++++++++-------
 1 file changed, 118 insertions(+), 19 deletions(-)
```

Behaviour of `resolve_semantics_model(root, arch)` / `capture_task`:

1. If the direct `<root>/.bench/s2n-bignum/<arch>/proofs/base.ml` is readable
   (`is_file`), its bytes are hashed directly exactly as before; the allowlist
   is not consulted (original behaviour preserved).
2. Otherwise, when the proof-tree directory exists (the production locked
   state, mode 000), the shared
   `admission_lifecycle::derive_semantics_model` derivation is used and its
   exact digest/bytes and derivation provenance are bound into the observation
   (`semantics` entry plus top-level `semantics_derivation`).
3. When the proof-tree directory is absent, only the exact shared allowlist
   entry is accepted via `allowance_for_locked_path`.
4. Every failure (missing/malformed allowlist, unlisted arch, digest/byte
   mismatch, recorded-observation disagreement, tree-readable-or-unlocked,
   pinned-commit disagreement) returns the historical refusal
   `semantics-model-missing:<arch>/proofs/base.ml`; no new authority or
   weakened check was added.

The observation `semantics` entry for a derived (non-live) model uses the same
schema as `admission_lifecycle`'s locked-aware builder (`path`, `bytes`,
`sha256`, `present: true`, `role: isa-semantics-model`) and records the shared
derivation object. The live-file path keeps `entry(&semantics_path, ...)`
unchanged.

The full diff is stored at
`research/receipts/t11_143_4_measurements/re_adjudicate.diff`.

## 3. File hashes

```text
bc6e9e66de8a0271b9adf9c70b51da1acea9448d9a650e0c63d560ef64a114d4  src/tools/re_adjudicate.rs
ec90f3dc4de7619894dc37ae6bdfa2be8656adf2a8eb419aeab79137c1c69d10  tests/t11_143_4_re_adjudicate_semantics_allowlist.rs
f5c26e4476d6e57be979a0d0b1b9cd25f91312a17e5069ba33b2cf38153ffcd9  research/axis-a/isa-semantics-model-allowlist.json
c54f4abf64b745ea13c721e299ce235c03337770d58b3a7f696d38fa88ab3742  src/tools/semantics_model_allowlist.rs
1b7b541b9e404938aa7a1d4245b1349869cf1ad11c721364833668eb93910d5c  src/tools/admission_lifecycle.rs
```

All new/modified receipt and measurement files are below 8,388,608 bytes
(largest measurement log 70,483 bytes).

## 4. Tests (verbatim result lines)

New test — `tests/t11_143_4_re_adjudicate_semantics_allowlist.rs` (5 tests:
allowlisted locked model passes without reading the proof tree; unlisted arch
and mismatched digest refused; missing/malformed allowlist fails closed;
readable live model keeps direct-hash behaviour; absent proof tree accepts only
an exact allowlist entry):

```text
$ CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
  tools/cap_cargo.sh --timeout 600 16G -- cargo test --offline \
  --test t11_143_4_re_adjudicate_semantics_allowlist
running 5 tests
test absent_proof_tree_accepts_only_exact_allowlist_entry ... ok
test allowlisted_locked_semantics_model_passes_without_reading_proof_tree ... ok
test missing_or_malformed_allowlist_fails_closed ... ok
test readable_live_semantics_model_keeps_direct_hash_behaviour ... ok
test unlisted_arch_and_mismatched_digest_are_refused ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
capture cap.sh: group=1195547 rc=0 sampled_group_peak_rss_kb=35892 max_process_vmhwm_kb=36088 elapsed_s=0.044
```

Existing shared-allowlist unit tests (unchanged):

```text
$ CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
  tools/cap_cargo.sh --timeout 600 16G -- cargo test --offline --lib semantics_model_allowlist
running 4 tests
test tools::semantics_model_allowlist::tests::locked_allowance_requires_unreadable_live_path_and_matching_entry ... ok
test tools::semantics_model_allowlist::tests::missing_allowlist_is_optional_but_malformed_is_refused ... ok
test tools::semantics_model_allowlist::tests::parses_and_validates_sample ... ok
test tools::semantics_model_allowlist::tests::refuses_malformed_duplicate_tamper_and_unknown_classification ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 1400 filtered out; finished in 0.00s
```

Existing T11.137.7 allowlist and T11.139 admission-lifecycle tests (unchanged):

```text
$ CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
  tools/cap_cargo.sh --timeout 600 16G -- cargo test --offline \
  --test t11_137_7_semantics_model_allowlist --test t11_139_admission_lifecycle
t11_137_7_semantics_model_allowlist:
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
t11_139_admission_lifecycle:
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
```

Existing `re_adjudicate` unit tests (unchanged):

```text
$ CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
  tools/cap_cargo.sh --timeout 600 16G -- cargo test --offline --lib re_adjudicate::tests
running 3 tests
test tools::re_adjudicate::tests::cap_units_and_verdict_line_parsing ... ok
test tools::re_adjudicate::tests::gzip_roundtrips_and_matches_python_when_available ... ok
test tools::re_adjudicate::tests::ledger_validation_accepts_a_minimal_checked_ledger ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 1401 filtered out; finished in 0.00s
```

Full logs: `research/receipts/t11_143_4_measurements/{new_test,lib_semantics_model_allowlist,existing_allowlist_tests,lib_re_adjudicate_tests}.log`.

Binary build for the bounded attempt:

```text
$ CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
  tools/cap_cargo.sh --timeout 1200 16G -- cargo build --offline --bin re_adjudicate
Finished `dev` profile [unoptimized] target(s) in 52.26s
cap.sh: group=1184181 rc=0 sampled_group_peak_rss_kb=5872748 max_process_vmhwm_kb=5996368 elapsed_s=52.277
```

## 5. Bounded `re_adjudicate --current-artifact` attempt (one row, scratch only)

Row: `arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT`. Scratch output only
(`target/t11_143_4_re_adjudicate`; no committed observation or coverage/ledger
was written). `free -g` before: available 68 GiB. Verbatim log
(`research/receipts/t11_143_4_measurements/re_adjudicate_one_row.log`):

```text
cap.sh: preflight memory available_gb=67 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
=== free -g ===
total        used        free      shared  buff/cache   available
Mem:             125          57          36           1          29          68
Swap:            125          23         101
=== arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT
  $ /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT --arch arm --statement target/t11_143_4_re_adjudicate/arm__bignum_bigendian_4__BIGNUM_BIGENDIAN_4_CORRECT/statement.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen --answer target/t11_143_4_re_adjudicate/arm__bignum_bigendian_4__BIGNUM_BIGENDIAN_4_CORRECT/answer.fed --cap 16G --timeout 600 --workdir /mnt/1tb_kingston/Tekmerion/.bench/x364/capture/arm__bignum_bigendian_4__BIGNUM_BIGENDIAN_4_CORRECT
  bound_observation arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT
  refused 1
    refuse arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT: self_containment:strict-status-refused:arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT:strict-self-containment-refused:task=arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT:classification='pending_repair_unbound':status='unbound':unbound=BIGNUM_FROMBEBYTES_4_CORRECT:purpose=existing-row strict admission of arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT
    refuse arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT: semantics:bytes-unavailable:'.bench/s2n-bignum/arm/proofs/base.ml'
    refuse arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT: K_proof:unavailable:unavailable-components:semantics=unavailable
    refuse arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT: K_observation:unavailable:unavailable-inputs:proof_key=unavailable
  refuse arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT: admission-refused:rc=1
=== summary
refused  arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT admission-refused:rc=1
this_run 1
index processed 1 admitted 0 refused 1
wrote target/t11_143_4_re_adjudicate/index.json
cap.sh: group=1188517 rc=1 sampled_group_peak_rss_kb=371772 max_process_vmhwm_kb=206120 elapsed_s=35.276
rc=1
```

The **`semantics-model-missing` blocker is gone**. The scratch sealed capture
produced a fresh checked verdict (`CheckedVerdict theorem=BIGNUM_BIGENDIAN_4_CORRECT
conclusion_sha256=4f8e4e3623ae2354614fc90e8b0517c7355acef5897f5638feb4bc1301c176f1
answer_sha256=8409b5d95818738c323010dd81453ae305ff566612f62637e2ba021270a2e23e
object_sha256=8af6abdcffa56647cc490fbbc7f71251497800255ba9de2665a828995dfaba4c
hyp=0 frees=0 mask=[1, 2, 3]
source=arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` / `sealed: CHECKED:
kernel rc=0, adjudicator rc=0`; attempt ledger `outcome=checked`,
`kernel_rc=0`, `adjudicator_rc=0`) and wrote a scratch `observation.json` whose
semantics identity was derived through the shared allowlist (excerpt in
`research/receipts/t11_143_4_measurements/one_row_observation_semantics.txt`):

```text
"semantics": {
 "bytes": 3174,
 "path": ".bench/s2n-bignum/arm/proofs/base.ml",
 "present": true,
 "role": "isa-semantics-model",
 "sha256": "4e08e32c6aa3afe27c89a500a9ef5b0d4e357d5d44ad525c9a82abaebaa0a5d0"
},
"semantics_derivation": {
 "agreeing_accepted_observations": 110,
 "allowlist_classification": "shared_machine_semantics_loader_no_proofs",
 "allowlist_entry_path": "arm/proofs/base.ml",
 "allowlist_entry_sha256": "4e08e32c6aa3afe27c89a500a9ef5b0d4e357d5d44ad525c9a82abaebaa0a5d0",
 "allowlist_file_sha256": "f5c26e4476d6e57be979a0d0b1b9cd25f91312a17e5069ba33b2cf38153ffcd9",
 "allowlist_path": "research/axis-a/isa-semantics-model-allowlist.json",
 "commits_match": true,
 "no_proof_read": true,
 "pinned_commit": "5e0fc782ae6d587c2ae40faf2c2c4d0b637e6240",
 ...
```

Proof-tree modes were verified unchanged after the run:

```text
0 .bench/s2n-bignum/arm/proofs
0 .bench/s2n-bignum/x86/proofs
```

## 6. Honest remaining blockers (stop condition)

The bounded run did not, and was not permitted to, complete an admission
transaction. The semantics-model step now passes, and the exact next blockers
reported by the sanctioned tool are:

1. `self_containment:strict-status-refused:... classification='pending_repair_unbound':status='unbound':unbound=BIGNUM_FROMBEBYTES_4_CORRECT`
   — the committed row still carries the old unbound answer and strict
   self-containment classification; promoting the new self-contained answer
   requires the complete sanctioned repair evidence, including a decision-0043
   isolated official-evaluator `OK` receipt for the new digest (all 16 absent;
   the official evaluator is orchestrator-only and was not run). T11.142.6
   recorded the same missing `evaluator_verdict,evaluator_receipt,
   admission_channel,admission_receipt` for the sanctioned repair transition.
2. `semantics:bytes-unavailable:'.bench/s2n-bignum/arm/proofs/base.ml'` —
   downstream bound-observation recomputation (`evidence_bound::
   digest_of_recorded_bytes`, reached via `check_bound_observation_lines`) still
   re-hashes the file from disk and is not allowlist-aware. It therefore
   refuses the locked path even though `re_adjudicate`'s own semantics step now
   resolves the exact allowlisted identity. This is a separate downstream
   integration point outside this task's write scope (`src/tools/re_adjudicate.rs`
   only); it causes the consequent `K_proof:unavailable` and
   `K_observation:unavailable` lines.
3. Therefore admission refused with `admission-refused:rc=1`; no repository
   observation/coverage/ledger/census state changed, and no proof tree was
   unlocked or read.

## 7. Measurements and status

Measurement artefacts (`research/receipts/t11_143_4_measurements/`):
`free_before.txt`, `free_after.txt`, `new_test.log`,
`lib_semantics_model_allowlist.log`, `existing_allowlist_tests.log`,
`lib_re_adjudicate_tests.log`, `re_adjudicate_one_row.log`,
`one_row_refusal.json`, `one_row_observation_semantics.txt`,
`re_adjudicate.diff`, `diff_stat.txt`, `sha256_files.txt`.

Working tree after this task: `M src/tools/re_adjudicate.rs`, new
`tests/t11_143_4_re_adjudicate_semantics_allowlist.rs`, new receipt plus
measurements directory, and the two pre-existing untracked files
(`Tekmerion 898 proof compiler roadmap.md`,
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`)
untouched. No git history write was performed.
