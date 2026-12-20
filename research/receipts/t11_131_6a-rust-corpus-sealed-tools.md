# T11.131.6a — Rust port of the first-half corpus, sealed-evaluation, template and variant tooling

- **Task:** T11.131.6a. Native Rust ports of the first-half T11.131.6 file set
  (37 scoped files; 26 fully ported, 11 left pending with exact blockers).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting
  commit `c431bf5c`. Changes remain in the working tree for orchestrator
  publication.
- **Language:** Rust only. No new Python file is added to the repository, no
  Python source is modified or deleted, and the native binaries/modules do not
  invoke a Python runtime. Fixtures recorded from Python before the port are
  plain data files; two Python tool sources needed only as digest inputs in the
  attempt-2 preregistration fixture are stored as `.py.dat` payloads and are
  never executed.
- **Measurement directory:** `research/receipts/t11_131_6a-measurements/`.
  All measurement and fixture blobs are below 8,388,608 B; the largest fixture
  blob is 164,710 B and the fixture tree is 3.0 MiB
  (`fixture_sizes_and_sha256.txt`).
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` is 0 lines;
  no protected ledger, pinned benchmark baseline/threshold, decision, frozen
  sealed evidence, `.ots` anchor, historical receipt, generated
  `research/axis-a/*`, TODO file, proof/bridge source or answer text was read
  or modified (`baseline_and_protected_paths.txt`).

## 1. Files added / changed

Native Rust modules under `src/tools/`:
- `sealed_common.rs`, `sealed_manifests.rs`, `sealed_prereg.rs`,
  `sealed_select.rs`, `sealed_spend.rs`, `sealed_spend_gate.rs`,
  `sealed_run_result.rs`
- `dev_corpus_generators.rs`, `dev_corpus_mont.rs`, `dev_corpus_tactics.rs`,
  `gen_tactics_snippets.rs`, `corpus_util.rs`
- `answer_version.rs`, `arm_registry_coverage.rs`, `emission_census.rs`,
  `validate_barrier_manifest.rs`
- modified `answer_self_containment.rs` (full native scanner/CLI), `mod.rs`
  (wiring), and `port_inventory.rs` (caller-scan excludes for this increment's
  receipt, measurements, tests and fixtures so the inventory is a fixed point).

Native Rust binaries under `src/bin/` (24):
`answer_self_containment`, `answer_version`, `arm_registry_coverage`,
`dev_corpus_ct_loop_gen_loop_select`,
`dev_corpus_mont_gen_mont_help_image`,
`dev_corpus_mont_gen_mont_help_widths`, `dev_corpus_mont_gen_tactics`,
`emission_census`, `sealed_population2_build_artifacts`,
`sealed_population3_make_exposure_taxonomy`,
`sealed_reserve1_select_reserve1`, `sealed_reserve2_apply_spend`,
`sealed_reserve2_build_preregistration`, `sealed_reserve2_select_reserve2`,
`sealed_reserve3_apply_spend`,
`sealed_reserve3_attempt2_apply_spend_attempt2`,
`sealed_reserve3_attempt2_build_manifests`,
`sealed_reserve3_attempt2_build_preregistration`,
`sealed_reserve3_attempt2_build_run_result`,
`sealed_reserve3_attempt2_void_attempt1`,
`sealed_reserve3_build_manifests`, `sealed_reserve3_build_preregistration`,
`sealed_reserve3_build_targets`, `validate_barrier_manifest`.

Tests and recorded fixtures:
- `tests/t11_131_6a_corpus_sealed_tools.rs` — 20 integration tests covering the
  ported corpus/sealed/tool binaries, recorded Python fixture parity, write-mode
  operation on temporary fixture copies, and refusal/error paths. No Python is
  invoked; no real sealed spend/void/mutation or network is performed.
- `tests/dev_corpus_mont_test_constructor.rs` — 8 tests reproducing
  `research/dev-corpus/mont/test_constructor.py` natively (kernel-checked
  width 4..9 digests and lengths, base template, determinism, CLI output,
  variant checks, out-of-range refusals) plus `gen_layout.py` parity against a
  Python-recorded JSON fixture.
- `tests/fixtures/t11_131_6a/` — compact fixtures recorded from the Python
  prototypes: dev-corpus generator outputs, layout JSON, answer/transfer
  fixtures, barrier manifests and outcomes, emission-census root, sealed
  preregistration/manifest/taxonomy/population2/select fixtures, temporary-copy
  spend/void/run-result roots and their expected outputs. A full size/SHA-256
  listing is in `fixture_sizes_and_sha256.txt`.

Inventory:
- `research/rust-port-inventory.overrides.json` — 37 T11.131.6a entries added
  (26 `ported` with this receipt and parity notes; 11 explicitly `pending` with
  exact blockers).
- `research/rust-port-inventory.json` and `research/rust-port-inventory.md`
  regenerated with `port_inventory --write`; `port_inventory --check` is clean.

## 2. Ported modules and parity

| Python source | Native Rust owner | Parity / boundary |
|---|---|---|
| `research/dev-corpus/ct-loop/gen_loop_select.py` | `src/tools/dev_corpus_generators.rs` + bin | Assembly and query for width 7 match Python-recorded bytes/SHA-256; `--check`, drift, width-0 and bad-arg paths tested. |
| `research/dev-corpus/mont/gen_layout.py` | `layout()` in `src/tools/dev_corpus_generators.rs` + `dev_corpus_mont.rs` | Python module has no CLI. Full instruction/cell/row/round layout for widths 4 and 5 matches the Python-recorded JSON fixture, including instruction notes; caught and fixed a literal-note mismatch in the Rust instruction builder. |
| `research/dev-corpus/mont/gen_mont_help_image.py` | `src/tools/dev_corpus_generators.rs` + bin | `gen`/`check`/`loader` outputs match Python fixtures byte-for-byte (`11,321` / `11,192` / `17,812` bytes); `--check`/`--expected` and invalid sha/image/mode refusals tested. |
| `research/dev-corpus/mont/gen_mont_help_widths.py` | `src/tools/dev_corpus_generators.rs` + bin | Generated `mont_help_widths.ml` matches Python (`473` lines, SHA-256 `71d5f8d6…`); OK/DRIFT/MISSING paths tested. |
| `research/dev-corpus/mont/gen_tactics.py` | `src/tools/dev_corpus_tactics.rs` + `gen_tactics_snippets.rs` + bin | Base widths 4..9 match kernel-checked digests and recorded fixtures byte-for-byte; `profile`/`opt`/`opt_profile` hashes for widths 5 and 9 match Python; CLI/out-of-range/variant refusals tested. Dynamic width blocks are generated; captured replacement tables cover remaining literal transforms. |
| `research/dev-corpus/mont/test_constructor.py` | `tests/dev_corpus_mont_test_constructor.rs` | Reimplemented natively as Rust tests; all constructor assertions pass without Python. |
| `research/sealed/population2/build_artifacts.py` | `src/tools/sealed_manifests.rs` + bin | Native `extract`/`manifest` logic; fixture `both` output matches Python-recorded `queries.json` and `harness-manifest.json` byte-for-byte; tampered target digest refuses with exit 2 and writes no manifest. |
| `research/sealed/population3/make_exposure_taxonomy.py` | `src/tools/sealed_manifests.rs` + bin | Synthetic compact fixture output matches Python-recorded JSON byte-for-byte; usage refusal tested. |
| `research/sealed/reserve1/select_reserve1.py` | `src/tools/sealed_select.rs` + bin | `--dry-run` output matches recorded Python stdout; bad-arg refusal tested. The write-preregistration path is native but not exercised because it targets protected state. |
| `research/sealed/reserve2/apply_spend.py` | `src/tools/sealed_spend.rs` + bin | Temp-fixture spend output matches Python stdout and active/spent bytes; re-run refusal tested. |
| `research/sealed/reserve2/build_preregistration.py` | `src/tools/sealed_prereg.rs` + bin | No-write `preregistration_sha256` matches recorded Python output (`0b5322…`); missing-root refusal tested. |
| `research/sealed/reserve2/select_reserve2.py` | `src/tools/sealed_select.rs` + bin | Synthetic empty-selection fixture matches Python-recorded JSON byte-for-byte; committed active reserve produces the same selected-not-active refusal (exit 1). |
| `research/sealed/reserve3/apply_spend.py` | `src/tools/sealed_spend.rs` + `sealed_spend_gate.rs` + bin | Temp-fixture `--check-only` (no writes) and write spend outputs match Python stdout and active/spent/snapshot bytes. |
| `research/sealed/reserve3/attempt2/apply_spend_attempt2.py` | `src/tools/sealed_spend.rs` + `sealed_spend_gate.rs` + bin | Temp-fixture `--check-only` and write spend outputs match Python stdout and active/spent/snapshot bytes. |
| `research/sealed/reserve3/attempt2/build_manifests.py` | `src/tools/sealed_manifests.rs` + bin | No-write target/harness/jail/guard SHA-256 lines match recorded Python output; malformed freeze-commit refusal tested. |
| `research/sealed/reserve3/attempt2/build_preregistration.py` | `src/tools/sealed_prereg.rs` + bin | Synthetic fixture with rebased paths matches Python document byte-for-byte after re-rooting the absolute `harness_repo_root` field; committed live-state refusal message matches Python. |
| `research/sealed/reserve3/attempt2/build_run_result.py` | `src/tools/sealed_run_result.rs` + bin | Compact fixture run-result matches Python-recorded JSON byte-for-byte; missing-transcript refusal tested. |
| `research/sealed/reserve3/attempt2/void_attempt1.py` | `src/tools/sealed_spend.rs` + bin | Temp-fixture `--write-record` and `--apply` outputs match recorded Python bytes (void record, v4 archive, spent snapshot, active/spent); missing-record and missing-OTS refusals tested. |
| `research/sealed/reserve3/build_manifests.py` | `src/tools/sealed_manifests.rs` + bin | No-write manifest SHA-256 lines match recorded Python output; missing-commit refusal tested. |
| `research/sealed/reserve3/build_preregistration.py` | `src/tools/sealed_prereg.rs` + bin | No-write `preregistration_sha256` matches recorded Python output (`740e1a…`); missing-root and bad-arg refusals tested. |
| `research/sealed/reserve3/build_targets.py` | `src/tools/sealed_manifests.rs` + bin | No-write `targets_sha256` matches recorded Python output (`55234a…`). |
| `tools/answer_self_containment.py` | `src/tools/answer_self_containment.rs` + bin | Fixture `--check`/`--write` output matches recorded Python JSON/Markdown/stdout; default unbound report (exit 1) and missing-root refusal tested. |
| `tools/answer_version.py` | `src/tools/answer_version.rs` + bin | Dry-run transcript and adjudication-record outputs match recorded Python stdout/out.json; duplicate-version and invalid-digest refusals tested. |
| `tools/arm_registry_coverage.py` | `src/tools/arm_registry_coverage.rs` + bin | Generated JSON/Markdown and normalized stdout match recorded Python output byte-for-byte; bad-arg refusal tested. |
| `tools/emission_census.py` | `src/tools/emission_census.rs` + bin | Fixture CSV matches recorded Python output byte-for-byte; no-task and unknown-task refusals tested. |
| `tools/validate_barrier_manifest.py` | `src/tools/validate_barrier_manifest.rs` + bin | All six recorded valid/overlap/unknown/relative/empty/type cases match Python stdout, stderr and exit code in normal and `--nul` modes. |

Shared note: the sealed spend tools call the native plan-only routing gate
(`src/tools/sealed_spend_gate.rs`); its unported attempt-budget extension is
refused explicitly (`attempt-budget-refused:attempt-budget-check-unported`) and
is never silently accepted.

## 3. Pending files and exact blockers

The following scoped files remain `pending` in the inventory; no parity is
claimed for them:

- `research/sealed/population3/select_population3.py` — depends on the unported
  `tools/select_sealed_targets.py` (865 lines: frozen-row/evidence/receipt
  loaders, object/spec resolution, canonicality and manifest builder) and the
  43.8 MB `.bench/problems.json` dataset; the population-3 relaxation is not
  ported and has no native parity fixture.
- `research/sealed/reserve3/select_reserve3.py` — depends on the unported
  `tools/reserve_scope.py` (981 lines: witness loading, class/candidate
  evaluation, scope filter and witness-gated selection) and
  `research/experiments/xcii678/classify_reserve.py` (371 lines: proof-open
  guard and classification).
- `tools/dev_corpus_cmul.py` — 797-line x86/ARM constant-multiply-mod corpus
  generator with clang assembly, llvm-objdump layout extraction, an x86
  interpreter layout and `--selfcheck`; no port started.
- `tools/dev_corpus_cmul_real.py` — 681-line real-modulus x86/ARM variant with
  clang/objdump layout and selfcheck execution; no port started.
- `tools/dev_corpus_mod.py` — 4346-line modular arithmetic corpus generator
  (multiple emitters, assembler/objdump paths, selfcheck interpreter); only
  shared BigUint/mod-inverse helpers exist in `src/tools/corpus_util.rs`.
- `tools/dev_corpus_mont.py` — partial port only: constants and
  `build_montmul_instructions` are native and match the Python layout fixture,
  but the 1894-line CLI (render/emit/assemble/selfcheck/query modes) is not
  ported; do not treat it as complete.
- `tools/dev_corpus_tomont.py` — 826-line tomont corpus generator with
  assembly/query/manifest and selfcheck execution; no port started.
- `tools/dev_corpus_tomont_real.py` — 1197-line real-modulus tomont generator
  with assembly/query/manifest and selfcheck execution; no port started.
- `tools/template_provenance.py` — 3340-line template provenance auditor
  (multi-source OCaml/HOL proof extraction, provenance graph checks and
  template classification); no native port or compact parity fixture yet.
- `tools/variant_manifest.py` — 612-line XCII.464 variant identity manifest
  builder scanning `.bench` objects/queries/verdict transcripts (including
  answer fallbacks and kernel-verdict binding); no port started.
- `tools/variant_target_manifest.py` — 1440-line XCII.464/XCII.533
  bound-target manifest generator/validator with committed-manifest fallbacks
  and verdict binding; no port started.

Next step for these: port `tools/select_sealed_targets.py` and
`tools/reserve_scope.py` + `research/experiments/xcii678/classify_reserve.py`
first (unblocks the two sealed selectors), then port the remaining dev-corpus
generators in ascending size with compact fixtures and clang/objdump-free
refusal tests, and finally the two variant manifest tools and
`template_provenance.py`.

## 4. Actual commands and outputs

### Memory and build

`free -g` before builds/runs (`free_g.txt`):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          57          57           0          11          67
Swap:            125         101          24
```

Build (`cargo_build_bins.txt`):

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_DEV_OPT_LEVEL=0 cargo build --offline --bins
[earlier compiler warnings omitted; full output in cargo_build_bins.txt]
warning: `tekmerion` (lib) generated 52 warnings (run `cargo fix --lib -p tekmerion` to apply 26 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 0.01s
cap.sh: group=1052226 rc=0 sampled_group_peak_rss_kb=30132 max_process_vmhwm_kb=30132 elapsed_s=0.051
rc=0
```

### Tests

New focused tests (`cargo_test_new.txt`), run under the memory cap with
`CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16
CARGO_PROFILE_TEST_OPT_LEVEL=0`:

```
running 8 tests
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.17s
running 20 tests
test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.14s
cap.sh: group=1070631 rc=0 sampled_group_peak_rss_kb=254612 max_process_vmhwm_kb=157476 elapsed_s=1.507
rc=0
```

Existing relevant Rust suites (`cargo_test_existing_relevant.txt`):

```
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.57s
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.44s
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 28.03s
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.15s
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.80s
cap.sh: group=1071186 rc=0 sampled_group_peak_rss_kb=107584 max_process_vmhwm_kb=45188 elapsed_s=39.026
rc=0
```

### Parity / demo commands

Full command transcripts and outputs are in
`dev_corpus_and_tools_demos.txt` and `sealed_tools_demos.txt`. Representative
recorded lines:

```
wrote /tmp/tmp.X5Tmf117ew/ls/bignum_loop_select_dev_n7.S sha256=196a23b600049329eab4a5d3978713e909761d3c890eaad211ccabcecfa318e9
wrote /tmp/tmp.X5Tmf117ew/ls/query_loop_select_n7.txt sha256=6128514443602935c2c93b46277a914be9f4d5cfde431ebd7726ed3d28455234
cmp S: identical
cmp query: identical

gen_mont_help_widths: wrote /tmp/tmp.X5Tmf117ew/mont_help_widths.ml lines=473 sha256=71d5f8d66ba0bf9723260186c1b6dc7a1d11f4926f605c485b7e22bff335f7ff
cmp: identical

width 4 47158978e8d43c4b64b499605a3fc8b2ae6193f9885d3b41279d655b1c2c81ef  -
width 5 29f9cefe0ef3f7494a3b62765334c8e6eeeaa2250eb3b4af81cbcabdd2704211  -
width 6 a3952b4b15f83e20dd285a156b984e62a452cb5da48c0c215f7f30f249bac9d4  -
width 7 82e00d007e6472ba0daf106ff83573e041cd59f7e7917a28a177a36d0739cb09  -
width 8 4fb57ed21f673312517a5cdb4d332baa50202e7d2e6d412bd8152a3000e79517  -
width 9 801fb26c31feb5942ddd5baa562379cb5e83e60a619c21feaa4c46bf19cf9200  -

answer_self_containment: OK accepted=2 self_contained=1 unbound_rows=1 distinct_unbound=3
cmp json: identical
cmp md: identical

preregistration_sha256 0b532202b95ca41bfd5e504bfc339ef2ad640a5de8ed2851fb7367a9e733d040
preregistration_sha256 740e1a2ee85c9d26fe7884d346ccc2fee1a284e2108a38838edd7e2ede7e4513
targets_sha256 55234a8fdd7a2077de82b3d8ffb25cd20d66a2660f984209bdaa4cd3d7e7cd67
harness-manifest.json_sha256 1a4805213fc3593bf56ffb5d74b3231cc849ea78d2f2c4c93b693e88848dcec4
harness-manifest-jail.json_sha256 8dd671d8fa339d05b61ef33e0ab2320bd58eb1e868ec8c8e5b004307f0613881
guard-manifest.json_sha256 dca41c2c2b29b8f529a4ec70f43c46392d6825684ed0c685ab413500361847c0
manifest_sha256 108f47765dce6b8e527b97a21cef88f10a2163e54728e34b6c32d45aaf55feb4
run_result_sha256 c2b585164b633a2f43a1a056121041958120b0293eea62f49565da72c738f270
```

Sealed temporary-copy fixtures (never the protected repository state) matched
the recorded Python bytes for reserve2 spend, reserve3 spend, attempt-2 spend,
void attempt 1 (record/archive/snapshot/apply), and the attempt-2 run result;
`sealed_tools_demos.txt` records each command, exit code and `cmp` result.
Refusal demonstrations include:
`selected task not in active reserve: x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT`
(exit 1) and
`reserve3 attempt2: arm emitter disagrees with frozen.json` (exit 1).

### Inventory and receipt lint

`port_inventory_write_check.txt` records the actual commands and outputs:

```
$ target/debug/port_inventory --write
cap.sh: preflight memory available_gb=67 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=390605 markdown_bytes=51044
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
cap.sh: group=1069925 rc=0 sampled_group_peak_rss_kb=8184 max_process_vmhwm_kb=8072 elapsed_s=1.092
rc=0
$ target/debug/port_inventory --check
cap.sh: preflight memory available_gb=67 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=390605 markdown_bytes=51044
cap.sh: group=1070109 rc=0 sampled_group_peak_rss_kb=6856 max_process_vmhwm_kb=8220 elapsed_s=1.121
rc=0
```

`inventory_status_counts.txt` records the scoped override count derived from
`research/rust-port-inventory.overrides.json`: `scoped 37 {'pending': 11,
'ported': 26}`.

`python_receipt_lint.txt` records:

```
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
rc=0
```

`git_diff_stat.txt` records `git diff --stat` (tracked modifications) and
`git status --short` (including the new Rust/fixture/receipt files for
publication). The actual `git diff --stat` output:

```
 research/rust-port-inventory.json           | 423 +++++++++++++++------------
 research/rust-port-inventory.md             | 100 +++----
 research/rust-port-inventory.overrides.json | 185 ++++++++++++
 src/tools/answer_self_containment.rs        | 428 ++++++++++++++++++++++++++++
 src/tools/mod.rs                            |  16 ++
 src/tools/port_inventory.rs                 |   5 +
 6 files changed, 922 insertions(+), 235 deletions(-)
```

## 5. Boundaries and follow-up

- No external downloads, no new crate dependencies, no network, no HOL/proof
  build, no real sealed spend/void/mutation, and no Python runtime dependency
  were introduced.
- Write-mode sealed tests run only on temporary copies of committed compact
  fixtures; protected repository reserve/preregistration/void files were not
  touched.
- `gen_layout.py` has no Python CLI, so its native parity is the library
  function plus Rust tests rather than a new synthetic CLI.
- The attempt-2 preregistration document embeds the absolute
  `harness_repo_root`; the native fixture test re-roots that field before
  byte comparison, and the live-repository refusal path is tested against the
  current frozen/attestation mismatch.
- Pending work is limited to the 11 files listed in §3, with the two sealed
  selectors blocked by the unported shared selectors/classifiers named there.
