# XCII.725 — Content-addressed lemma cache and incremental re-checking

T11.116.6.  This receipt records the isolated content-addressed lemma cache and
incremental re-checking layer added in `tools/lemma_cache.py`, its full-identity
key design and invalidation behaviour, the task-local immutable namespace and
sealed-mode fencing, the deterministic tests, the measured isolated reuse and
incremental-impact demo on committed evidence-key/lemma records, and the honest
scope limits.  No file under `src/`, no frozen emitter, no kernel/prelude/
definition byte, no sealed-clean image manifest/meta, no coverage row and no
reserve population was changed or used.  No human proof file was read or listed
(`research/axis-a/proof-consultations.jsonl` is 0 lines).  No coverage,
admission, synthesis, soundness or reserve claim is made; no acceptance speedup
or source-identity/refreeze claim is made.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `6708adcd`
  (`6708adcd74ddf44c9462d81e163fd8ac6edfcae5`)
- supersedes: []
- superseded_by: null
- Task: T11.116.6 (P0), under decision 0010 (`16G` heavy cap)
- Related: `AGENTS.md` §4/§7a/§7b, `TODO.md` T11.116.6, XCII.724 instruction
  cache receipt (`research/receipts/xcii724-instruction-sim-cache.md`),
  sealed-clean tools (`tools/sealed_clean_*`) and
  `research/axis-a/{evidence-keys.csv,kernel-lemmas.json,conservation-lemmas.json}`

Repository state line generated with `tools/receipt_state.sh` after the
implementation commit and before this receipt was added:

```text
base=6708adcd74ddf44c9462d81e163fd8ac6edfcae5 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

Added an isolated content-addressed lemma cache and incremental re-checking
tool (`tools/lemma_cache.py`) keyed by the canonical statement digest, formal
semantics/type/definition context, dependency closure, axiom policy, checker
identity and schema/algorithm version; task-local immutable namespaces and
load-time verification refuse corruption/tampering, and sealed mode refuses
cross-task/development cache reuse and wrong sealed provenance; incremental
`recheck` reports affected vs unaffected obligations/lemmas and `--admit-only`
refuses affected nodes or current-key misses; 6 new deterministic tests pass
(28 combined with the existing instruction-cache/sealed-clean tests), and the
measured isolated demo on 279 committed obligations + 12 committed lemmas (+259
artifact nodes) reused 291/291 entries on a warm run (0 rechecker calls vs 291
cold), rechecked only 3 affected obligations after one changed artifact (288
reused) and 2 affected lemmas after one changed lemma (289 reused), in both
development and sealed task-local modes.  No `src/**` change, so no engine
refreeze/census/source-identity change was required.

## 2. Files added/changed (implementation commit `6708adcd`)

Digests are `sha256sum` outputs on the committed implementation tree:

| path | role | sha256 |
|---|---|---|
| `tools/lemma_cache.py` | isolated content-addressed lemma cache, incremental re-check engine, local re-checker, demo/CLI, sealed/provenance enforcement | `118ee6cd51b86b75f766eb53ce69f64750da82ec19046296e1ac89677f945941` |
| `tests/test_lemma_cache.py` | 6 deterministic tests (no HOL run) | `08f046eada2b39363cd5a4b4a5deb117504e8af2a40c5b6bda5b862cdee5e507` |
| `research/sealed/sealed-clean/README.md` | lemma-cache documentation and scope fencing | `2c6ca65370d45aad0d5df7f3b597b3cf3c94ad40d062d89d80718698106db2bf` |

No `src/**` file changed (no refreeze/identity protocol triggered):

```text
$ git --no-pager diff --name-only 42fb8867 6708adcd -- src | wc -l
0
```

The frozen sealed-clean manifests/metas, `research/sealed/frozen.json`,
emitters and trusted base were verified unchanged without rebuilding:

```text
$ python3 - <<'PY'
... recompute freeze_digest and compare meta pins ...
arm: manifest_sha256=6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e freeze_digest=3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01 meta_pins_ok=yes
x86: manifest_sha256=e2536457b75a45cee58e10986ae57fe5cfa7c03c56dd2f756d08c0959f0f131e freeze_digest=df2c5b8a42039e0a98bb7ee074ff074329daf5ed8916293989973ebb40e740bc meta_pins_ok=yes
```

## 3. Cache identity, invalidation, provenance and sealed policy

1. **Full lemma identity.**  A lemma key is the SHA-256 of canonical JSON
   containing `protocol=tekmerion-lemma-cache/v1`, `schema_version=1`,
   `algorithm_version=lemma-cache-incremental-v1`, `kind=lemma`,
   `statement_digest` (SHA-256 of the exact UTF-8 canonical statement, no
   normalisation), `dependency_closure` (sorted unique dependency lemma keys or
   artifact identities), `semantics_digest`, `type_context_digest`,
   `definition_context_digest`, `axiom_policy` (sorted unique axiom names),
   `checker_id`, `checker_digest` and `algorithm_digest` (this tool's source).
   Any change to any component changes the key and misses; there is no fallback
   to an older identity.  Dependency closure uses dependency identities, so a
   transitive change propagates through the closure by construction.
2. **Task-local immutable namespace.**  Layout is
   `<root>/<mode>/task-<task_id>/entries/lemma-<key>.json`; a `.namespace.json`
   identity file binds protocol, schema version, mode, namespace and task id
   and is verified on open.  Entries are written exclusively with
   `O_CREAT|O_EXCL|O_NOFOLLOW`, mode 0444, and never replaced; identical
   re-store is idempotent, conflicting content is refused as
   `immutable-entry-conflict`.
3. **Verified load.**  On every load the entry is strictly parsed (duplicate
   keys refused), schema-checked, `entry_sha256` and `payload_sha256` are
   recomputed, the key is recomputed from stored key material and matched with
   the requested key material, and the payload statement digest/result are
   matched with the requested identity and axiom policy.  Corrupt, tampered,
   schema-poisoned, key-mismatched or symlinked entries are refused fail-closed
   and never silently recomputed.
4. **Explicit capability/provenance and sealed fencing.**  Entries carry
   capability `content-addressed-lemma` and basis `full-lemma-identity`; the
   provenance source is `local-recheck` in development/production and
   `sealed-task-local-recheck` in sealed mode.  Prohibited provenance terms
   (target certificate/obstruction/dev/search hint, Mont_help/Dev_moduli/
   preloaded image, answer) are refused in all modes.  In `sealed` mode a
   shared/non-task-local namespace is refused; a non-sealed or another task's
   scope, or a copied development entry, is refused as
   `sealed-cross-task-reuse`; a rewritten sealed scope with development
   provenance is refused as `sealed-provenance-refused`; task-local reuse
   within one sealed task remains permitted.
5. **Incremental re-checking.**  `recheck_graph` validates the
   lemma/obligation/artifact graph, computes deterministic topological node
   identities, expands the changed ids through reverse dependency edges to the
   affected set, reuses only verified current-identity entries for unaffected
   nodes and re-runs the re-checker for affected nodes and cache misses.  The
   report deterministically lists affected/unaffected obligations and lemmas,
   reused/revalidated ids, per-node actions/identities and a canonical
   `report_digest`.  With `--admit-only`, an affected node is refused as
   `admission-refused-affected-node` and a current-key miss as
   `admission-refused-cache-miss`, so an invalidated cache entry (for example
   under an old environment key) cannot satisfy admission.  The local
   re-checker is deterministic and isolated; it derives a proof-record digest
   from identity material and does not invoke HOL Light or claim a kernel proof.

## 4. Resource record

Before the measured runs (one heavy process at a time, all through
`tools/cap.sh`; available 68G ≥ 3 × 16G = 48G):

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          57          17           0          48          68
Swap:            125           4         121
$ sh tools/mem_guard.sh --cap 16G
mem_guard: available_gb=68 full_avg10=0.00 class=custom class_cap_gb=16 recommended_gb=22 chosen_gb=16 verdict=allow reason=ok
$ df -h /mnt/1tb_kingston/Tekmerion | tail -1
/dev/nvme1n1p1  1.3T  1.2T  102G  92% /mnt/1tb_kingston
```

Actual capped runs (ledger `.bench/t1111166/sessions.jsonl`):

```text
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 300 16G -- python3 -m unittest tests.test_lemma_cache -v
cap.sh: preflight memory available_gb=68 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
...
Ran 6 tests in 0.375s
OK
cap.sh: group=977166 rc=0 sampled_group_peak_rss_kb=24232 max_process_vmhwm_kb=29836 elapsed_s=0.429

$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 120 16G -- python3 tools/lemma_cache.py demo --workdir .bench/t1111166/demo_dev --mode development --task-id t1111166-demo --out .bench/t1111166/report_dev.json
cap.sh: preflight memory available_gb=68 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=977230 rc=0 sampled_group_peak_rss_kb=26604 max_process_vmhwm_kb=28396 elapsed_s=0.119

$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 120 16G -- python3 tools/lemma_cache.py demo --workdir .bench/t1111166/demo_sealed --mode sealed --task-id t1111166-sealed-demo --out .bench/t1111166/report_sealed.json
cap.sh: preflight memory available_gb=68 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=977284 rc=0 sampled_group_peak_rss_kb=26148 max_process_vmhwm_kb=28176 elapsed_s=0.118

$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 300 16G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 250 tests in 25.522s
FAILED (failures=1, skipped=1)
FAIL: test_report_reproduces_deterministically (test_xcii708_report.Xcii708ReportTests.test_report_reproduces_deterministically)
xcii708 report: MISMATCH research/experiments/xcii708/report.json
xcii708 report: MISMATCH research/experiments/xcii708/report.md
cap.sh: group=977470 rc=1 sampled_group_peak_rss_kb=246440 max_process_vmhwm_kb=239812 elapsed_s=25.587

$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 300 16G -- python3 -m unittest tests.test_lemma_cache tests.test_instruction_sim_cache tests.test_sealed_clean_image tests.test_sealed_clean_batch -v
Ran 28 tests in 1.187s
OK
cap.sh: group=985197 rc=0 sampled_group_peak_rss_kb=50140 max_process_vmhwm_kb=28228 elapsed_s=1.238

$ python3 tools/session_budget.py --ledger .bench/t1111166/sessions.jsonl
kernel_sessions=5 elapsed_s=27.491 max_session_s=25.587 nonzero_rc=1
```

`nonzero_rc=1` is the pre-existing unrelated XCII.708 report drift already
recorded in XCII.724 (no new failure; 250 tests = prior 244 + 6 new).  The cache
demo and targeted suites are `rc=0`, no cap fired, and peak RSS stayed ~21–50
MiB, far below the 16G cap.

## 5. Measured reuse and incremental impact (isolated demo)

The demo graph is built deterministically from committed records only:
`research/axis-a/evidence-keys.csv` (279 obligations and their 259 unique
artifact digests), `research/axis-a/kernel-lemmas.json` (8 lemma statements,
including the committed `derived_from` edges) and
`research/axis-a/conservation-lemmas.json` (4 lemma statements): 550 nodes total
(259 artifact + 279 obligation + 12 lemma), 291 cached obligations/lemmas.  The
default context pins are the committed digests printed in the report
(`semantics_digest` from `src/tools/derive.rs`, `type_context_digest` from
`src/obligations.rs`, `definition_context_digest` from
`research/sealed/sealed-clean/allowlist.json`, `checker_digest` from
`src/tools/verdict.rs`, `algorithm_digest` from `tools/lemma_cache.py`, axiom
policy `[ETA_AX, INFINITY_AX, SELECT_AX]` from
`research/axis-a/kernel-lemmas.json`).

Exact commands are in §4.  Committed report copies:

```text
research/receipts/xcii725-lemma-cache-demo-report.json          5459 B  sha256 dffccbd6bef9f70438eb5fb90597a6623195ad38186cfb7330e3806e6dcf82a6
research/receipts/xcii725-lemma-cache-demo-sealed-report.json   5461 B  sha256 539c7f8ff93f37be2b88e34795798c202100d36b559d23fa27aa91e34ae7a5d9
```

Actual development report values (all scenarios `admission_ok=true`):

| scenario | changed | rechecker calls | reused | revalidated | affected obligations | affected lemmas | elapsed_s |
|---|---|---:|---:|---:|---:|---:|---:|
| cold | none | 291 | 0 | 291 | 0 | 0 | 0.02117997099776403 |
| warm | none | 0 | 291 | 0 | 0 | 0 | 0.016228086002229247 |
| incremental artifact | `artifact-013ca3f8…` | 3 | 288 | 3 | 3 | 0 | 0.01601381699947524 |
| incremental lemma | `kernel-INT_TELESCOPE_STEP` | 2 | 289 | 2 | 0 | 2 | 0.016066735002823407 |

- The changed artifact (`013ca3f82f4a44a8c32ee6a7ff9ce2196561c6074c549426d1045f6e6fb97cec`
  → `27e0f00cfc653db9e48b51cbb76bc0cb7872b90cac9eef7d5c56a3098fbb50ae`) affected
  exactly its 3 dependent obligations
  (`x86.bignum_littleendian_6.BIGNUM_{FROMLEBYTES,LITTLEENDIAN,TOLEBYTES}_6_CORRECT`)
  and left 276 obligations + 12 lemmas unaffected and reused; 288/291 rechecker
  calls avoided relative to a full recheck (report digest
  `d1252335e498d48f3eabd755c713711021dc6e18757caaa41bfaf15adc1d469b`).
- The changed lemma `kernel-INT_TELESCOPE_STEP` (statement suffix
  `(* T11.116.6 demo lemma change *)`) affected exactly the 2 committed
  `derived_from` lemmas `kernel-INT_TELESCOPE_STEP` and
  `kernel-INT_TELESCOPE_WEIGHTED`, leaving 279 obligations + 10 lemmas
  unaffected and reused; 289/291 calls avoided (report digest
  `448c9fc614304b4747b67be6ead69567826e596f86ceaec0a19f71b3fb8ae69b`).
- The deterministic report digests and `deterministic_digest`
  (`42d8eefe7484b743f050e8de5ebebe09a6fbb3eaec82b3f07cff696e561d6e82` development,
  `e0879c9228c934f80a2eb0ee729322121b42349dee7a29517e67c7677748e915` sealed)
  are stable across independent fresh runs (checked by the unit test); the
  sealed report has identical reuse/impact counts with task-local sealed
  namespace `sealed/task-t1111166-sealed-demo` and elapsed 0.02100806099770125
  (cold), 0.01646597899889457 (warm), 0.016300530998705653 (artifact) and
  0.016746262001106516 (lemma) seconds.
- The elapsed times are a whole isolated demo (hashing and file I/O for 291
  entries); the cold/warm/incremental elapsed difference is small and is not a
  kernel speedup claim.  The measured reuse saving is the deterministic
  rechecker-call count (291 → 0 / 3 / 2).

## 6. Tests, proof access, lint, dashboard and marginal-cost checks

Targeted tests:

```text
$ python3 -m unittest tests.test_lemma_cache -v
Ran 6 tests in 0.375s
OK

$ python3 -m unittest tests.test_lemma_cache tests.test_instruction_sim_cache tests.test_sealed_clean_image tests.test_sealed_clean_batch -v
Ran 28 tests in 1.187s
OK
```

The 6 new tests cover: cache hit/miss and immutable conflict; exact key binding
for statement, dependencies, semantics/type/definition contexts, axiom policy,
checker id/digest, algorithm digest/version and schema version; corrupt JSON,
entry/payload hash tamper, wrong schema, prohibited provenance, wrong
capability/source, payload statement mismatch, key-material tamper, axiom
outside policy, symlink and namespace-identity tamper refusals; sealed
cross-task/dev-copy/rewritten-scope/wrong-provenance refusals and task-local
reuse; deterministic incremental impact reports for changed artifact and lemma
with exact affected/unaffected sets; and invalidated/old-context entries plus
tampered current entries refusing admission and revalidation under the current
identity; plus CLI recheck/admit-only/context/demo paths.

Full Python discovery suite (same pre-existing unrelated XCII.708 report drift
reported in XCII.720/XCII.724; no new failure):

```text
$ python3 -m unittest discover -s tests -p 'test_*.py'
Ran 250 tests in 25.522s
FAILED (failures=1, skipped=1)
FAIL: test_report_reproduces_deterministically (test_xcii708_report.Xcii708ReportTests.test_report_reproduces_deterministically)
```

Proof access/exposure (§4/§7):

```text
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
$ python3 tools/proof_access.py status
{"content_read": false, "counts": {"dirs": 7, "files": 1393}, "exposure_log": "research/axis-a/proof-consultations.jsonl", "locked": true, ...}
```

Pre-commit checks (actual; receipt_lint and dashboard check on the staged
receipt/TODO/dashboard tree):

```text
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

This receipt carries the session footer appended by `tools/session_budget.py`
(`kernel_sessions=5 elapsed_s=27.491 max_session_s=25.587 nonzero_rc=1`).  As in
XCII.721/XCII.724, the marginal-cost refresh is a separate follow-up commit
after the receipt commit: `tools/marginal_cost.py` rewrites
`research/axis-a/marginal-cost.{json,md}` from committed `HEAD` and
`tools/marginal_cost.py --check` is then re-run.

Blob-size check over the implementation and receipt paths (all below the
8,388,608-byte limit; exact list recorded in the follow-up verification):

```text
$ git diff --cached --name-only 42fb8867 | ... git ls-files -s / git cat-file -s ...
1950255 TODO.md
66696 research/dashboard.json
60691 tools/lemma_cache.py
41161 research/DASHBOARD.md
30308 tests/test_lemma_cache.py
19472 research/receipts/xcii725-lemma-cache.md
12179 research/sealed/sealed-clean/README.md
5461 research/receipts/xcii725-lemma-cache-demo-sealed-report.json
5459 research/receipts/xcii725-lemma-cache-demo-report.json
max_blob_bytes 1950255
```

Max blob size 1,950,255 bytes < 8,388,608 bytes limit (checked over the
implementation and staged receipt paths; the receipt text grew slightly after
this check and remains far below the limit).

## 7. Honest limits and blockers

- **Isolated cache/re-checker, not kernel replay.**  `tools/lemma_cache.py`
  caches verified identity-bound lemma records and runs a deterministic local
  re-checker that derives a proof-record digest from identity material.  It is
  not wired into `sealed_clean_capture.py`, the fork server, the Rust emitter
  or HOL Light; the measured demo reports isolated tool-level reuse counts and
  wall time on committed evidence-key/lemma records, not a kernel-proof speedup.
  No HOL run or kernel capture was performed for T11.116.6.
- **Context pins are identities, not execution claims.**  The default context
  digests pin committed repository files (`src/tools/derive.rs`,
  `src/obligations.rs`, `research/sealed/sealed-clean/allowlist.json`,
  `src/tools/verdict.rs`, `tools/lemma_cache.py`) and the committed axiom
  policy; the isolated local re-checker does not execute those artifacts.
- **Sealed policy is trust-boundary policy, not a MAC.**  Entry hashes detect
  corruption/tampering and namespace identity plus scope/provenance checks
  enforce cross-task/prohibited-reuse fencing; there is no secret key or
  cryptographic signature in this isolated layer.  Immutable namespaces and
  load-time verification are enforced by the tool, not by kernel/cgroup
  isolation; a deliberate writer able to rewrite every field and recompute all
  hashes is the same trust boundary as the cache root itself.
- **Demo change scope.**  The incremental demo modifies one artifact digest and
  one committed lemma statement in memory to measure the impact report; it does
  not modify any committed evidence record or claim a new proof.  The
  deterministic digest covers the deterministic report fields and excludes the
  measured elapsed-time fields.
- **No coverage/reserve/soundness claim.**  No benchmark/reserve target, human
  proof file, preloaded `Mont_help` image or kernel proof was read or used; no
  coverage, admission, reserve, synthesis or soundness claim is made, and no
  `src/**` change means no engine refreeze/census/source-identity claim.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=5 elapsed_s=27.491 max_session_s=25.587 nonzero_rc=1
<!-- END TEKMERION_HARNESS_SESSIONS -->
