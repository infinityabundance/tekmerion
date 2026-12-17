# XCII.699 — proof-access review fixes (T11.112.4)

- **Date:** 2026-12-17
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`
- **Base commit:** `74d4a7e48327cf7eed5310b0fb2bae1c2f6d1918` (short `74d4a7e`)
- **Scope:** Address the v0.5.6 review's three proof-access criticisms without
  editing `TODO.md`, `research/decisions/**`, historical receipts, historical
  experiment directories, `research/axis-a/coverage.csv`, canonical
  coverage/evidence ledger cells, `README.md`, or `CHANGELOG.md`:
  1. tests are fixture-only and never unlock/open the real human-proof tree;
  2. `tools/proof_access.py status` derives `locked` from actual filesystem
     metadata, not the git-ignored state manifest;
  3. an isolated development wrapper (`tools/dev_jail.sh`) hides the proof
     roots in an unprivileged user+mount namespace.
- **Proof-tree outcome:** the proof roots remained mode `0000`; the canonical
  exposure log remained 0 lines; no test unlocked the real tree. No commit,
  push, tag, merge, branch switch, or publish was performed.

## 1. Fixture-only tests (no real-tree unlock)

### 1.1 Committed proof-spec digest snapshot

New file `research/sealed/proof-spec-digests.json`: a 12-entry, sorted
`path -> sha256` mapping copied programmatically from the committed
`research/sealed/targets.json` (`spec` / `spec_sha256` fields). It contains
digests only — no proof content and no proof read.

`tools/select_sealed_targets.py` now:

- loads the snapshot in `load_proof_spec_digests()`;
- resolves a spec from the live tree when readable, and falls back to the
  committed snapshot path only when the live file is absent/unreadable
  (`OSError`, e.g. mode-000 locked directory);
- hashes a live spec when readable (`sha256_spec`), and uses the committed
  digest only on `OSError` fallback.

Production default behavior is preserved when proofs are readable; the frozen
manifest is reproduced byte-for-byte without unlocking:

```text
$ tmp=$(mktemp -d /tmp/tek-final-sel.XXXXXX); python3 tools/select_sealed_targets.py --out "$tmp/targets.json"
selected 12 targets (6 arm + 6 x86, 11 distinct ops)
candidates 230 (arm 122, x86 108); touched ops 66
$ sha256sum "$tmp/targets.json" research/sealed/targets.json
4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605  /tmp/tek-final-sel.OozmPW/targets.json
4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605  research/sealed/targets.json
SEL_IDENTICAL
selector_rc=0
```

### 1.2 Tool fixture-root overrides (production defaults unchanged)

- `tools/dependency_closure.py`: added `--observations DIR` (default
  `research/axis-a/observations`) and threaded it through
  `substitution_control(...)`.
- `tools/evidence_dimensions.py`: applied the existing `--frozen` option to the
  module global used by recompute, and added `--expected-statements FILE`
  (default `research/axis-a/expected-statements.csv`) and
  `--semantics-root DIR` (default `.bench/s2n-bignum`). Defaults are
  unchanged; the flags exist so tests can point at temp fixtures.

New test helper `tests/bound_observation_fixture.py` builds a small synthetic
`bound-observation/v1` record under a temp root, including a temp semantics
file at `<root>/<arch>/proofs/base.ml` and a temp copy of the committed
`research/sealed/targets.json`; it uses the canonical recompute code from
`tools/evidence_dimensions.py` and never touches the real proof tree.

- `tests/test_dependency_closure.py` `test_substitution_control_is_a_required_negative_control`
  now builds that synthetic fixture in a temp directory, runs
  `--substitution-control ADMITTED_TASK --observations <temp>`, asserts the
  same refusal (`adjudication:answer_sha256-mismatch`, `accepted=false`, result
  JSON, tampered copy under `/tmp/tekmerion-substitution-control/`), asserts
  the fixture observation is byte-identical afterward, asserts the canonical
  exposure log is unchanged, and asserts `status` reports locked.
- `tests/evidence_lifecycle.rs` `a_genuine_promotion_with_a_bound_observation_passes`
  now builds the synthetic fixture under its temp dir and calls
  `--check-dimensions` directly (no `unlock-run`), preserving the same
  `policy-difference` / `policy_regressions 0` assertions and asserting the
  exposure log is unchanged.

### 1.3 Human step reference list for `tools_derive`

New committed test reference `tests/fixtures/derive_human_accsteps.txt`
contains the four `ARM_ACCSTEPS_TAC` calls for p256 add/sub/neg copied from the
committed receipt `research/receipts/w1-accsteps-gate.json`
(`human_calls` / `human_list`) and `w1-accsteps-gate.md` ("Human simulation
calls"). The test cross-checks the fixture against the recorded lists:

```text
add: [3, 4, 7, 8, 10, 12, 13, 15, 16]
sub: [1..8, 10..17]
neg: [8, 10, 11, 13]
```

`human_union_text` still parses bracket lists and `(lo--hi)` ranges; the
real-object test compares derived sets against this committed reference. No
proof file is read and no unlock/relock code remains in `tests/tools_derive.rs`.
The derived/expected assertions are unchanged (`sub` exact
`[3,4,7,8,10,12,13,15]`, `add`/`neg` equal to the reference list).

### 1.4 Other adapted tests

- `tests/tools_fcdist.rs`: removed `ProofAccessGuard`, `run_fcdist_unlocked`,
  `normalise`, and the live-checkout test. Added a fixture-only binary test
  `binary_report_on_a_synthetic_checkout_is_parseable_and_self_consistent` on
  a temp checkout + temp corpus, asserting the same counts/cross-check lines
  and JSON fields. Honest scope note: the old byte-for-byte differential
  against the recorded Python report (`tests/fixtures/fcdist_report.{txt,json}`)
  required reading the real proof tree; those two fixture files are retained
  as historical data but no test reads the real tree or those reports.
- `tests/xcii218_sealed_targets.rs`: removed unlock/unlock-run and temporary
  exposure-log assertions. Selector runs directly; `--out` reproduces the
  frozen manifest byte-for-byte and the exposure log is unchanged. Spec
  digests are checked against `research/sealed/proof-spec-digests.json` and
  the manifest (`every_hashed_object_rehashes_and_specs_match_the_committed_snapshot`);
  live objects still rehash. `assert_locked` uses only `proof_access.py status`
  (metadata, no proof open).
- `tests/xcii230_selector_invariance.rs`: removed `ProofAccessGuard` and
  `generate_unlocked`; generation runs directly, reproduces the frozen
  manifest, asserts no exposure record is added, and checks the frozen hash.
- `tests/test_select_sealed_targets.py`: removed `run_selector_unlocked`;
  default run is direct, asserts the exposure log is unchanged and `status`
  reports locked (metadata only).
- `tests/tools_guard.rs`: proof-path test inputs now use temp/lexical fixture
  paths instead of `s2n().join("x86/proofs/...")`; no proof content read.
- `tests/xcii228_sealed_freeze.rs`: proof-as-object path is now a fixture
  lexical path (`tests/fixtures/sealed/arm/proofs/bignum_amontredc.ml`).
- `tests/provenance_span.rs`: the opt-in live-corpus audit now requires
  `TEKMERION_BENCH_ROOT` instead of defaulting to `.bench/s2n-bignum`; default
  suite never resolves the real proof tree.

Fixture-only grep evidence (all tests except `test_proof_access.py`, whose
unlock tests run against a `tempfile.TemporaryDirectory()` `--repo` fixture):

```text
$ grep -rn -E 'unlock-run|"unlock"|arg\("unlock"\)|arg\("relock"\)|acquire_for_unlock|run_unlocked|generate_unlocked|selector_unlocked|sha256_specs_unlocked' tests --include='*.rs' --include='*.py' | grep -v 'tests/test_proof_access.py'
none
```

`tests/test_proof_access.py` itself passes `--repo str(self.repo)` where
`self.repo = Path(self.tmp.name)`; it never targets the canonical tree.

## 2. `status` reads actual file modes, not the state manifest

`tools/proof_access.py` changes:

- `status` derives each root's `locked` from `os.lstat(root)` (`mode == 0000`)
  and, where reachable, walks entries with `os.lstat` (`_walk_metadata`; no
  file content opened). The state manifest is **never** used for `locked`.
- New field `state_manifest_used_for_locked: false`.
- For mode-000 locked roots that cannot be traversed, counts are `None` (JSON
  null) with `counts_source: "unknown-locked"` when there is no manifest; when
  a manifest exists its entries are shown only as `counts_source:
  "state-manifest-hint"`. Unlocked reachable roots use `counts_source:
  "metadata-walk"` and report `entries_all_locked` bool; unreachable unlocked
  roots report `unknown-unreadable`.
- An empty root set (fresh checkout with no `.bench`) reports `locked: true`
  (no reachable proof tree).
- Docstring updated to state the rule.

`tests/test_proof_access.py` additions (8 tests total pass):

- `test_status_without_state_manifest_uses_actual_metadata`: lock then delete
  the git-ignored state manifest; status returns 0 with `locked=true`, root
  `mode=0000`, `files/dirs=null`, `counts_source=unknown-locked`; an empty repo
  with no `.bench` reports `locked=true`, `roots=[]`.
- `test_status_does_not_trust_manifest_when_actual_mode_changes`: with the
  manifest present, `chmod 0755` one root; status exits non-zero,
  `locked=false`, root `mode=0755`, `counts_source=metadata-walk`,
  `entries_all_locked=false`; restoring `chmod 000` reports locked again.
- Existing lock/unlock tests now also assert
  `state_manifest_used_for_locked=false` and `counts_source=state-manifest-hint`.

```text
$ python3 -m unittest tests.test_proof_access -v
...
test_status_does_not_trust_manifest_when_actual_mode_changes ... ok
test_status_without_state_manifest_uses_actual_metadata ... ok
...
Ran 8 tests in 0.781s
OK
```

On the canonical repository (real modes 0000; manifest present as a hint):

```text
$ python3 tools/proof_access.py status
status_rc=0
locked= True content_read= False state_manifest_used_for_locked= False
.bench/s2n-bignum/arm/proofs True 0000 state-manifest-hint 362 2
.bench/s2n-bignum/x86/proofs True 0000 state-manifest-hint 357 2
.bench/ml_files True 0000 state-manifest-hint 674 3
```

## 3. Isolated development environment (`tools/dev_jail.sh`)

`tools/dev_jail.sh` runs a command with each default-denied root
(`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`) replaced by an empty
mode-000 bind mount inside an unprivileged user+mount namespace. After mounting
it drops namespace capabilities via `setpriv --bounding-set=-all --inh-caps=-all
--ambient-caps=-all` so mode-000 denial behaves as on the host. Host probe:

```text
$ unshare -m true
unshare: unshare failed: Operation not permitted
$ unshare -rm true
rc=0
$ command -v bwrap
/usr/bin/bwrap
$ tools/dev_jail.sh --check
dev_jail: backend=unshare-user-mount roots=3
dev_jail: root=.bench/s2n-bignum/arm/proofs
dev_jail: root=.bench/s2n-bignum/x86/proofs
dev_jail: root=.bench/ml_files
check_rc=0
```

Backend order is `unshare -r -m`, then `bwrap` if present, else fail closed
(exit 2 with the exact probe errors) unless `--allow-no-isolation` is passed,
which only warns and runs with a fixture `TMPDIR` and
`TEKMERION_DEV_JAIL=no-isolation-fallback`. On this host the unshare backend
works, so no blocker applies.

Witness run:

```text
$ tools/dev_jail.sh --without-proofs -- python3 - <<'EOF' ... EOF
.bench/s2n-bignum/arm/proofs PermissionError
.bench/s2n-bignum/x86/proofs PermissionError
.bench/ml_files PermissionError
.bench/s2n-bignum/arm/proofs/base.ml PermissionError
.bench/s2n-bignum/x86/proofs/base.ml PermissionError
.bench/ml_files/arm/fixture.ml PermissionError
host_after:
0 .bench/s2n-bignum/arm/proofs
0 .bench/s2n-bignum/x86/proofs
0 .bench/ml_files
0 research/axis-a/proof-consultations.jsonl
```

Selector inside the jail still reproduces the frozen manifest from the
committed digest snapshot (`tests/test_dev_jail.py` asserts the
`4437f90f…` hash). `tests/test_dev_jail.py` (3 tests) checks `--check`, the
witness, host modes/log unchanged, and selector-in-jail.

## 4. Verification

Resource preflight (`tools/mem_guard.sh`; capped runs one at a time through
`tools/cap_cargo.sh` with `TEKMERION_CAP_LEDGER=.bench/xcii699/sessions.jsonl`):

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          35          76           0          13          89
Swap:            125           8         117
$ tools/mem_guard.sh --cap 6G
mem_guard: available_gb=89 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=29 chosen_gb=6 verdict=allow reason=ok
```

Focused Rust tests (adapted targets) passed, and the **full default Rust suite
inside `tools/dev_jail.sh --without-proofs`** passed after all edits:

```text
$ tools/dev_jail.sh --without-proofs -- env TEKMERION_CAP_LEDGER=... \
    tools/cap_cargo.sh --timeout 900 6G -- cargo test --offline
...
205 occurrences of "test result: ok"; 0 "test result: FAILED"
cap.sh: group=189119 rc=0 sampled_group_peak_rss_kb=356972 max_process_vmhwm_kb=466512 elapsed_s=54.381
RC=0
```

(An earlier identical full-suite run outside the jail also returned `RC=0`,
cap line `group=174756 ... elapsed_s=55.032`.)

Python suite normal and inside the jail:

```text
$ python3 -m unittest discover -s tests -p 'test_*.py'
Ran 122 tests in 19.881s
OK

$ tools/dev_jail.sh --without-proofs -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 122 tests in 19.239s
OK (skipped=3)
```

The 3 jail-internal skips are `tests/test_dev_jail.py` (nested namespaces are
not available after the outer jail drops capabilities; standalone all 3 pass).
The focused Python tests under the jail (`test_dependency_closure`,
`test_select_sealed_targets`, `test_proof_access`) ran 22 tests `OK`.

Final proof-tree/log/lint state:

```text
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
$ stat -c '%a %n' .bench/s2n-bignum/arm/proofs .bench/s2n-bignum/x86/proofs .bench/ml_files
0 .bench/s2n-bignum/arm/proofs
0 .bench/s2n-bignum/x86/proofs
0 .bench/ml_files
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 5. Decision recommendation (decisions file NOT edited)

Recommend an addendum to
`research/decisions/0002-constructor-development-without-human-proofs.md`
recording that (a) tests are fixture-only and the default Rust/Python suites
pass with the proof roots replaced by empty mode-000 mounts via
`tools/dev_jail.sh --without-proofs`; (b) `proof_access.py status` derives
`locked` from actual `lstat` metadata (manifest only a labelled count hint);
and (c) `tools/dev_jail.sh` is the preferred way to run development commands
without proof visibility, while `unlock-run` remains reserved for real-tree
work that must be logged. Not edited here per the task boundary.

## 6. Changed/new files

Modified:
- `tools/select_sealed_targets.py` (committed digest snapshot fallback)
- `tools/dependency_closure.py` (`--observations` override)
- `tools/evidence_dimensions.py` (`--expected-statements`, `--semantics-root`,
  `--frozen` applied to globals)
- `tools/proof_access.py` (actual-metadata `status`, labelled hint only)
- `tests/evidence_lifecycle.rs` (synthetic bound observation, no unlock)
- `tests/tools_derive.rs` (committed human reference fixture, no proof read)
- `tests/tools_fcdist.rs` (fixture-only binary test)
- `tests/test_select_sealed_targets.py` (no unlock)
- `tests/test_dependency_closure.py` (synthetic fixture + `--observations`)
- `tests/test_proof_access.py` (fresh/no-manifest + actual-mode flip tests)
- `tests/xcii218_sealed_targets.rs` (no unlock; snapshot spec digests)
- `tests/xcii230_selector_invariance.rs` (no unlock)
- `tests/tools_guard.rs` (fixture proof paths)
- `tests/xcii228_sealed_freeze.rs` (fixture proof path)
- `tests/provenance_span.rs` (opt-in bench root requires env)

New:
- `research/sealed/proof-spec-digests.json`
- `tests/bound_observation_fixture.py`
- `tests/fixtures/derive_human_accsteps.txt`
- `tests/test_dev_jail.py`
- `tools/dev_jail.sh`
- `research/receipts/xcii699-proof-access-review-fixes.md` (this receipt)

Not modified: `TODO.md`, `research/decisions/**`, historical receipts,
historical experiment directories, `research/axis-a/coverage.csv`, canonical
coverage/evidence ledger cells, `README.md`, `CHANGELOG.md`, proof trees,
exposure log, `Cargo.toml`, Rust sources.

## 7. Repository state

```text
$ tools/receipt_state.sh
base=74d4a7e48327cf7eed5310b0fb2bae1c2f6d1918 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=16 elapsed_s=175.450 max_session_s=55.032 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
