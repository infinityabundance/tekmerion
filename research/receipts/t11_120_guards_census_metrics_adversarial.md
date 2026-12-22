# T11.120.3 / .7 / .12 / .15 — path guard, dev-row drift census, mathematical dependency-compression metrics, adversarial path matrix

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `890b4364b82da054f5320c28661472aec2dfdbb8`.
- **Deliverables:** T11.120.3 rehearsed-path equals run-path guard; T11.120.7 automatic dev-row freeze-drift census; T11.120.12 mathematical dependency-compression metrics; T11.120.15 adversarial corpus path matrix and release/issuance gate.
- **Status:** native Rust implementations, binaries, permanent tests, derived reports and native release gate added. Worktree edits are prepared for orchestrator verification and publication.
- **Resource discipline:** all builds and tests ran under `tools/cap.sh` with `-j1`, one capped command at a time, `free -g` available 105 GB before the build. No `.py` file was created, edited, renamed or deleted; no protected path, answer text, OCaml WIP or proof path was touched; no dependency files changed; no new schema file was added.

## 1. Files added / changed

Native modules under `src/tools/`:
- `rehearsal_path_guard.rs` — canonical path resolution (relative, absolute, symlink, `..`), typed guard refusals (`empty-path`, `nul-byte`, `outside-repository`, `reserved-path`, `rehearsed-run-mismatch`, `root-mismatch`, `driver-mismatch`, `not-a-file`, `not-a-directory`), preflight request/receipt API and CLI.
- `dev_row_freeze_census.rs` — reads the six committed `research/dev-corpus/*/manifest.json` files, the five committed `sealed-manifest.json` files, row query/object bytes and `research/sealed/frozen.json`; verifies frozen emitter digests; runs the frozen emitter in `--plan-only` mode per row; emits deterministic JSON and `--check`.
- `math_dependency_metrics.rs` — deterministic derived metric tool over committed coverage, template provenance, three primitive inventories, construction records, self-containment, marginal cost and clean-provenance files; JSON + Markdown reports and `--check`.
- `adversarial_path_matrix.rs` — 12-case × 6-path refusal matrix over existing native refusal/evidence/snapshot/cache/ledger/API modules, plus `--release-gate` enforcing the required report, hook manifest and test file.

Native binaries under `src/bin/`: `rehearsal_path_guard`, `dev_row_freeze_census`, `math_dependency_metrics`, `adversarial_path_matrix`.

Wiring and docs:
- `src/tools/mod.rs` — module declarations.
- `src/tools/sealed_spend_gate.rs` — calls `rehearsal_path_guard::preflight_plan_only` before launch and fails closed with `path-guard: ...`.
- `research/axis-a/math-dependency-compression-metrics.json` and `.md` — generated deterministic metric report.
- `research/axis-a/adversarial-path-matrix.json` and `.md` — generated deterministic path matrix.
- `research/protocols/adversarial-corpus-release-gate.json` — release/issuance hook manifest pinning required paths, cases, checks, report SHA-256 and test-file SHA-256.
- `research/release-checklist.md` — §7 adds the required adversarial path-matrix gate command.
- `TODO.md` — honest progress notes under T11.120.3/.7/.12/.15; no box was marked done.
- New tests: `tests/t11_120_rehearsal_path_guard.rs` (4), `tests/t11_120_dev_row_freeze_census.rs` (3), `tests/t11_120_math_dependency_metrics.rs` (2), `tests/t11_120_adversarial_path_matrix.rs` (3).
- Measurements: `research/receipts/t11_120-measurements/`.

## 2. Design summary

### T11.120.3 — rehearsed-path equals run-path guard
`rehearsal_path_guard::preflight` resolves the repository root, rehearsed/executed driver paths, rehearsed/executed roots and optional object/query paths to canonical absolute paths and asserts identity before launch. It refuses a copied driver or root resolving under `.bench/` (`reserved-path`), a driver not equal to canonical `tools/sealed_jail.sh` (`driver-mismatch`), a root not equal to the canonical repository root (`root-mismatch`), and any canonical mismatch (`rehearsed-run-mismatch`). `sealed_spend_gate::evaluate_plan_only_target` invokes `preflight_plan_only` for the real plan-only production route. Tests cover relative vs absolute, symlink, `..`, copied `.bench` driver/root, wrong root, outside-repository and CLI exit codes.

### T11.120.7 — automatic dev-row freeze-drift census
The census reads only admissible committed dev metadata/objects/queries and the frozen manifest; it never reads `.bench` proof paths or answer text and `--plan-only` writes no answer. It discovers every row in the six committed manifests (55 rows), requires the five sealed manifests' tasks to be a subset of discovered rows, verifies object/query SHA-256 against manifest metadata, verifies both frozen emitter SHA-256s against `research/sealed/frozen.json`, and runs each row's emitter `--plan-only`. Each row is classified `reemitted`, `drifted`, `input-drift` or `error` with exact reason. `--check` fails on report mismatch or any non-reemitted row.

### T11.120.12 — mathematical dependency-compression metrics
Deterministic derived report over committed files only, with every denominator explicit in `definitions` and every input SHA-256 in `inputs`. Primary values from the committed data:
- `L_math = N_supported_obligations / N_specialised_construction_rules = 279 / 81 = 3.444444`; sensitivity with used templates denominator 69: `4.043478`.
- Specialised mathematical rules: 81 named templates (77 const + 4 dynamic; 44 consulted-proof-derived; 69 matched by accepted rows).
- General certified primitives: 26 (14 `pass_close_primitives` `pub const ... &str` + 8 `kernel-lemmas` `lemmas[].id` + 4 `conservation-lemmas` `lemmas[].name`); 30 additional `mul_library` lemmas reported separately and not in the denominator.
- Obligations per primitive: `279 / 26 = 10.730769`.
- Routine-specific proof text: 3 across 7 official accepted construction records (dev-corpus sum 5 across 5 records).
- Unfamiliar-implementation success: `5/5` committed dev-corpus construction records (`emitter_reproduces=true`); denominator explicitly bounded to those 5 records.
- Construction effort per obligation: aggregate `106201.075 s / 279 = 380.649014 s` and `2795 / 279 = 10.017921` kernel sessions per accepted obligation; construction-linked sample over windows `v0.5.4..v0.5.5` and `v0.5.5..v0.5.6` (5 rows): `997.395 s` total, `199.479000 s/obligation`, `58/5 = 11.600000` sessions/obligation.
- Strictly admissible coverage: `246/898 = 0.273942 = 27.394209%` of all tasks (`0.881720` of accepted rows); clean-provenance post-lock `1/898`.

Desired trajectories are recorded with mechanical projections labeled arithmetic only. Tests check exact committed report reproduction, missing/renamed inputs and inconsistent summary refusal.

### T11.120.15 — adversarial corpus mandatory across every execution path
A fixed 12-category adversarial set is exercised across six execution paths: `cold`, `warm_reused` (each case run twice with shared state; both must refuse), `snapshot_restored` (clean snapshot create+restore, tampered restore must refuse, cases run after restore), `canonicalised` (case descriptors round-tripped through canonical JSON strict parse), `parallel` (all 12 cases in concurrent threads/directories), and `api_mediated_structured` (structured request JSON boundary plus `claim.assess` on a forged verdict). Each cell checks the expected typed refusal token; 72/72 refused. The release gate validates the committed report, required hook manifest, required test command and test-file digest, and fails closed on missing, disabled, tampered or accepting paths/cells.

## 3. Actual commands and outputs

Raw outputs are in `research/receipts/t11_120-measurements/`. Key excerpts:

`free_g_before.txt`:
```text
               total        used        free      shared  buff/cache   available
Mem:             125          20         104           0           1         105
Swap:            125          52          72
```

`build_new_bins.txt` (full warnings omitted; see file; tail):
```text
warning: `tekmerion` (lib) generated 238 warnings (run `cargo fix --lib -p tekmerion` to apply 122 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 0.05s
cap.sh: group=4120094 rc=0 sampled_group_peak_rss_kb=9092 max_process_vmhwm_kb=9600 elapsed_s=0.111
```

New test suites (`tests_new_t11_120.txt`):
```text
tests/t11_120_adversarial_path_matrix.rs: 3 passed; 0 failed
tests/t11_120_dev_row_freeze_census.rs: 3 passed; 0 failed
tests/t11_120_math_dependency_metrics.rs: 2 passed; 0 failed
tests/t11_120_rehearsal_path_guard.rs: 4 passed; 0 failed
```

Relevant existing tests:
- `tests_existing_relevant.txt`: `t11_118_18_entrypoint_reachability` `4 passed; 0 failed`; `t11_131_8g_python_test_batch` `130 passed; 2 failed` with the two pre-existing `template_provenance` failures reporting stale `src/tools/emit.rs` SHA-256 in committed construction records (`recorded=9e16007d...`, `current=d2ff7629...`). `src/tools/emit.rs` was not edited by this task.
- `tests_existing_sealed_spend_gate.txt` targeted `sealed_spend_gate::` filter: `7 passed; 0 failed; 125 filtered out`.

`rehearsal_path_guard_ok.json` (CLI success):
```json
{
  "driver_canonical": "/mnt/1tb_kingston/Tekmerion/tools/sealed_jail.sh",
  "driver_repo_relative": "tools/sealed_jail.sh",
  "driver_sha256": "7f2a16d291a978b1c0113d4059dbf5f70891ff53b30db199ff252ab3f8fedf8c",
  "executed_root_canonical": "/mnt/1tb_kingston/Tekmerion",
  "ok": true,
  "rehearsed_root_canonical": "/mnt/1tb_kingston/Tekmerion",
  "repo_root_canonical": "/mnt/1tb_kingston/Tekmerion",
  "schema": "tekmerion.rehearsal-path-guard/1",
  "task": "T11.120.3"
}
```

`dev_row_freeze_census_write.txt` and `_check.txt`:
```text
dev_row_freeze_census: wrote research/receipts/t11_120-measurements/dev_row_freeze_census.json bytes=105375 rows=55 reemitted=44 drifted=11 input_drift=0 errors=0 all_rows_reemitted=false
dev_row_freeze_census: check=FAILED drift rows=55 reemitted=44 drifted=11 input_drift=0 errors=0 all_rows_reemitted=false
```

`dev_row_freeze_census_summary.txt` lists the 11 drifted rows exactly:
`arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` and `arm.bignum_cmul_dev_n9.P_CMUL_DEV_N9_CORRECT` and their x86 siblings (`legacy` guard refusal), `arm.bignum_madd_dev_n4.BIGNUM_MADD_DEV_N4_CORRECT` (`unrecognised postcondition equality shape`), and `arm.bignum_montmul_dev_n4..n9` (`montgomery-word-no-nprime-multiply` / `montgomery-word-limb-count`). Report: `research/receipts/t11_120-measurements/dev_row_freeze_census.json`.

`math_metrics_summary.txt` and `math_metrics_check.txt`:
```text
L_math=3.444444 obligations_per_primitive=10.730769 routines=3 primitives=26 strict=246/898 elapsed_per_obligation=380.649014 sessions_per_obligation=10.017921
math_dependency_metrics: OK json=research/axis-a/math-dependency-compression-metrics.json md=research/axis-a/math-dependency-compression-metrics.md L_math=3.444444
```

`adversarial_summary.txt`, `_write.txt`, `_check.txt`, `_gate.txt`:
```text
paths=6/6 cells=72/72 disabled=0 all_paths_refused=True
adversarial_path_matrix: wrote research/axis-a/adversarial-path-matrix.json and research/axis-a/adversarial-path-matrix.md paths=6 cells=72 refused=72 all_paths_refused=true
adversarial_path_matrix: OK json=research/axis-a/adversarial-path-matrix.json md=research/axis-a/adversarial-path-matrix.md paths=6 cells=72 refused=72 all_paths_refused=true
adversarial_path_matrix: gate=OK paths=6 cases=12 report_sha256=1ea0411a216e47d6be6b8ade69408ba9bd8d04eeeb9f305f7e188a11f1d96ae3
```

Permanent corpus native run (`redteam_corpus_now.json`, `redteam_corpus --json`, rc 0):
```text
counts 30 30 12 True True
```

Required checks:
- `schema_conformance_summary.txt`: `schema=tekmerion.schema-conformance/1 ok=True schema_count=70 breaking_changes=0 additive_changes=0 errors=[]`
- `oracle_parity_verify_freeze.txt`: `ORACLE_PARITY_FREEZE_OK manifest=research/rust-oracle-manifest.json manifest_sha256=791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe manifest_bytes=25306 oracles=29 bytes=1687612`
- `port_parity_check.txt`: `PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1025844 markdown_bytes=70569`
- `git_status_py.txt`: empty (no `.py` path changes).
- `proof_consultations_wc.txt`: `0 research/axis-a/proof-consultations.jsonl`.
- `receipt_lint research/receipts` (`receipt_lint.txt`, rc 0):
  `receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`

## 4. Honest limitations and blockers

- **T11.120.3:** shell/OCaml driver scripts (including `tools/sealed_jail.sh`) were not modified. The copied-driver `ROOT` drift is refused in the native production `sealed_spend_gate` preflight and by the native `rehearsal_path_guard` API/CLI; a shell-only launch outside the native gate is not patched.
- **T11.120.7:** the census is a truthful detector, not a repair: 44/55 committed rows re-emit under the current freeze and 11 are drifted, so `--check` exits 1. No row/query/object was regenerated here; the `cmul` drift overlaps T11.120.6 and `madd`/`montmul` drift needs the relevant generator/emitter work. Scope is the 55 rows in the six committed `research/dev-corpus/*/manifest.json` files; `ct-loop` and `product-lattice` carry no manifest rows in this schema.
- **T11.120.12:** denominators are narrow and named: 81 templates (69 used sensitivity), 26 three-inventory primitives, 7 official + 5 dev construction records, 5 dev-record unfamiliar success sample, aggregate effort not per-row attributable (construction-linked sample 5 rows), strict coverage 246/898. Mechanical projections are arithmetic only, not forecasts.
- **T11.120.15:** `redteam_corpus --check` still reports the pre-existing prototype-command provenance mismatch expected by existing `t11_131_8c` tests; the gate hook requires the native `redteam_corpus --json` run (30/30 attacks, 12/12 categories, all refused) instead. The full 12-category deep corpus remains in `redteam_corpus`; the matrix exercises one canonical refusal per category on every path. Dedicated reference-API routing is exercised on the forged-verdict case through `claim.assess`; the other cases cross the structured request boundary. Resource exhaustion is exercised through attempt-ledger budget refusal in the matrix, with the RLIMIT_AS cap check retained in `redteam_corpus`.
- **Pre-existing unrelated failures:** full `t11_131_8g_python_test_batch` has two `template_provenance` failures due committed construction records pinning an older `src/tools/emit.rs` SHA-256; untouched here and reported verbatim.
