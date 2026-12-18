# XCII.724 — Instruction-effect and unchanged-prefix simulation cache

T11.116.5.  This receipt records the isolated instruction-effect and
unchanged-prefix simulation cache added in `tools/instruction_sim_cache.py`,
its key/provenance/sealed-policy design and integrity verification, the
deterministic tests, the measured hit/miss and prefix-reuse rates on committed
ELF objects, the exact canonical equivalence check against the uncached path,
and the honest scope limits.  No file under `src/`, no frozen emitter, no
kernel/prelude/definition byte, no sealed-clean image manifest/meta, no
coverage row and no reserve population was changed or used.  No human proof
file was read or listed (`research/axis-a/proof-consultations.jsonl` is 0
lines).  No coverage, admission, synthesis, soundness or reserve claim is made;
no acceptance speedup or source-identity/refreeze claim is made.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `bb24bef4`
  (`bb24bef4e87a1fdd8007a286d753e02f35637b0d`)
- supersedes: []
- superseded_by: null
- Task: T11.116.5 (P0), under decision 0010 (`16G` heavy cap)
- Related: `AGENTS.md` §4/§7a/§7b, `TODO.md` T11.116.5, XCII.721 profiling
  receipt (`research/receipts/xcii721-sealed-check-profiling.md`), sealed-clean
  tools (`tools/sealed_clean_*`) and `tools/profile_sealed_check.py`

Repository state line generated with `tools/receipt_state.sh` after the
implementation commit and before this receipt was added:

```text
base=bb24bef4e87a1fdd8007a286d753e02f35637b0d branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

Added an isolated task-local cache layer that decodes an instruction's effect
once keyed by exact instruction bytes + architecture and the semantics/decoder/
environment/algorithm digests, and reuses verified unchanged simulation
prefixes; 9 deterministic unit tests pass (plus 13 existing sealed-clean tests),
all 6 measured real committed objects produced byte-identical canonical states
between cached and uncached paths (`equivalence_ok=true`), development and
sealed demo pass-1 effect hit rate was **0.48694** (261 hits / 536 lookups, 275
decoder calls) and pass-2 unchanged-prefix reuse was **1.0** (6/6 routines,
538/538 steps), with corrupt/poisoned/immutable/symlink entries and sealed
cross-task/prohibited-provenance reuse refused.  No `src/**` change, so no
engine refreeze/census/source-identity change was required.

## 2. Files added/changed (implementation commit `bb24bef4`)

Digests are `sha256sum` outputs on the committed implementation tree:

| path | role | sha256 |
|---|---|---|
| `tools/instruction_sim_cache.py` | isolated cache layer, effect model, deterministic effect-level simulation, measurement CLI, sealed/provenance enforcement | `da39ee3afbbd84d2f0814c2a2f428a351875cb7f796c7b75bf02fe78f136902f` |
| `tests/test_instruction_sim_cache.py` | 9 deterministic tests (no HOL run) | `76280cc7bf294e0cc2b59c272a003974f0160bf53e8abc5e2ad7ff424182dbb6` |
| `research/sealed/sealed-clean/README.md` | cache-layer documentation and scope fencing | `eb58e8c70213f7367856241eeb4ddeb9360386ad72d5b069e23216871dcf349e` |

No `src/**` file changed (no refreeze/identity protocol triggered):

```text
$ git --no-pager diff --name-only bb24bef4^ bb24bef4 -- src | wc -l
0
```

The frozen sealed-clean manifests/metas, `research/sealed/frozen.json`,
emitters and trusted base are untouched.

## 3. Cache design and key

1. **Instruction effect.**  The cache key material is canonical JSON containing
   `protocol=tekmerion-instruction-sim-cache/v1`, `schema_version=1`,
   `kind=instruction-effect`, normalized architecture (`arm`/`x86`), the exact
   instruction bytes SHA-256 and byte length, and the four context digests:
   `semantics_digest` (`src/tools/derive.rs`), `decoder_digest`
   (`src/tools/disasm.rs`), `environment_digest`
   (`research/sealed/sealed-clean/allowlist.json`) and `algorithm_digest`
   (this tool's own source); the key is SHA-256 of that canonical material.  A
   change to bytes, architecture or any digest changes the key and is a miss.
   The effect payload is `InstructionEffects`-shaped (`registers`,
   `writes_flags`, `writes_memory`, `control_flow`) and fails closed on an
   unmodelled mnemonic.
2. **Unchanged prefix simulation.**  The prefix key binds `kind=prefix-simulation`,
   the exact prefix bytes SHA-256/length, instruction count, initial-state
   digest and the same architecture + four context digests.  The stored state
   is the deterministic effect-level symbolic state; a later routine sharing an
   unchanged prefix with the same initial state/context verifies and reuses the
   cached state, then simulates only the remaining instructions.  The measurement
   command compares every cached routine state byte-for-byte with the uncached
   reference (`simulate_uncached`) using canonical JSON.
3. **Task-local immutable namespace.**  Cache root layout is
   `<root>/<mode>/task-<task_id>/entries/<kind>-<key>.json`; a `.namespace.json`
   identity file binds mode, namespace and task id and is verified on open.
   Entries are written exclusively with `O_CREAT|O_EXCL|O_NOFOLLOW`, mode 0444,
   and never replaced; re-storing identical canonical content is idempotent,
   while different content for an existing key is refused as
   `immutable-entry-conflict`.  Task-local is the default for development,
   production and sealed modes.
4. **Verified load.**  On every load the entry is strictly parsed (duplicate
   keys refused), schema-checked, `entry_sha256` and `payload_sha256` are
   recomputed, the key is recomputed from stored key material and matched with
   the requested key material, and payload fields are matched with the requested
   architecture/bytes/context.  Tampered, malformed, schema-mismatched,
   key-mismatched, symlinked or over-sized entries are refused fail-closed and
   never silently recomputed.
5. **Provenance/capabilities and sealed fencing.**  Instruction-effect entries
   carry capability `generic-instruction-effect` / provenance
   `approved-decoder`; prefix entries carry capability
   `task-local-prefix-simulation` / provenance `task-local-simulation`.
   Prohibited provenance terms (target certificate/obstruction/dev/search hint,
   Mont_help/Dev_moduli/preloaded image, answer) are refused in all modes.  In
   `sealed` mode: a shared/non-task-local namespace is refused; a non-sealed
   scope, another task's scope or a copied namespace entry is refused as
   `sealed-cross-task-reuse`; a wrong sealed provenance source is refused as
   `sealed-provenance-refused`; task-local reuse within one sealed task remains
   permitted.

## 4. Resource record

Before the measured runs (one heavy process at a time, all through
`tools/cap.sh`; available 70G ≥ 3 × 16G = 48G):

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          54          20           0          48          70
Swap:            125           4         121
$ sh tools/mem_guard.sh --cap 16G
mem_guard: available_gb=70 full_avg10=0.00 class=custom class_cap_gb=16 recommended_gb=23 chosen_gb=16 verdict=allow reason=ok
$ df -h /mnt/1tb_kingston/Tekmerion | tail -1
/dev/nvme1n1p1  1.3T  1.2T  102G  92% /mnt/1tb_kingston
```

Actual capped runs (ledger `.bench/t1111165/sessions.jsonl`):

```text
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 120 16G -- python3 tools/instruction_sim_cache.py measure ... --mode development ...
cap.sh: preflight memory available_gb=70 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=952866 rc=0 sampled_group_peak_rss_kb=26856 max_process_vmhwm_kb=28732 elapsed_s=0.139

$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 120 16G -- python3 tools/instruction_sim_cache.py measure ... --mode sealed ...
cap.sh: preflight memory available_gb=70 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=952929 rc=0 sampled_group_peak_rss_kb=26892 max_process_vmhwm_kb=28728 elapsed_s=0.136

$ python3 tools/session_budget.py --ledger .bench/t1111165/sessions.jsonl
kernel_sessions=3 elapsed_s=24.678 max_session_s=24.403 nonzero_rc=1
```

`nonzero_rc=1` is the full Python discovery suite's pre-existing unrelated
XCII.708 report drift (see §6); the two measured cache runs were `rc=0` and no
cap fired.  The cache demo is tiny (peak RSS ~27 MiB) and never approached the
16G cap.

## 5. Measured hit/miss, prefix reuse and equivalence

Committed object set (6 real objects, arm/x86 fixture + dev-corpus objects):

```text
tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o             arm  56 instr
tests/fixtures/bench/s2n-bignum/x86/generic/bignum_add.o             x86  60 instr
research/dev-corpus/mont/bignum_montmul_dev_n4.o                     arm 257 instr
research/dev-corpus/mont/bignum_demont_x86_sf_n4.o                   x86  76 instr
research/dev-corpus/cmul/bignum_cmul_dev_n6.o                        arm  44 instr
research/dev-corpus/cmul/bignum_cmul_x86_n6.o                        x86  45 instr
```

Exact command (development; the sealed run is identical except `--mode sealed`,
`--task-id t1111165-sealed-measure` and `--workdir`):

```text
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 120 16G -- \
    python3 tools/instruction_sim_cache.py measure \
      --objects tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o \
                tests/fixtures/bench/s2n-bignum/x86/generic/bignum_add.o \
                research/dev-corpus/mont/bignum_montmul_dev_n4.o \
                research/dev-corpus/mont/bignum_demont_x86_sf_n4.o \
                research/dev-corpus/cmul/bignum_cmul_dev_n6.o \
                research/dev-corpus/cmul/bignum_cmul_x86_n6.o \
      --workdir .bench/t1111165/measure_dev \
      --mode development --task-id t1111165-measure --passes 2 \
      --out .bench/t1111165/report_dev.json
rc=0
```

Committed report copies:
`research/receipts/xcii724-instruction-sim-cache-report.json`
(sha256 `3c71361bf4a01cfe4dd110620f5ea2f351aa598402e1254e20a8c7b0ab71f972`,
5,498 B) and
`research/receipts/xcii724-instruction-sim-cache-sealed-report.json`
(sha256 `5380685ee6770f9a3bb5171a8299be599d792a0b20be349c355f205b7849aa3d`,
5,500 B).

Actual development report values (`equivalence_ok=true`; every object
`equal_to_uncached=true` with `cached_state_sha256 == uncached_state_sha256`):

| pass | effect lookups | effect hits | misses | decoder calls | effect hit rate | prefix routine hits/lookups | prefix steps reused | simulated steps | prefix step reuse rate |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 536 | 261 | 275 | 275 | **0.48694** | 2/6 (0.333333) | 2 | 536 | 0.003717 |
| 2 | 0 | 0 | 0 | 0 | null (0 lookups; full prefix hit) | 6/6 (1.0) | 538 | 0 | **1.0** |

Totals over both passes: effect hit rate 0.48694 (261/536), prefix routine hit
rate 0.666667 (8/12), prefix step reuse rate 0.501859 (540/1076), 536 immutable
prefix entries written.  Pass-1 hits include repeated instruction bytes across
routines and architectures; pass-1 prefix reuse is the shared `endbr64` prefix
between x86 routines; pass-2 reuses all 538 routine steps.  The sealed-mode
report has the identical measured counts and `equivalence_ok=true`, with
task-local namespace `sealed/task-t1111165-sealed-measure`.

Object state hashes (all cached == uncached; actual report values):

| object | instruction bytes sha256 | cached == uncached state sha256 |
|---|---|---|
| `tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o` | `2a36d3f703ca0f4ab2dc55e552efbbac4bd6bcd9edfc7624d49370ea87d5c31b` | `fdb75c1e1a7291905996f5377d8ef1d90130a28b7c46548bae26c0784f46418d` |
| `tests/fixtures/bench/s2n-bignum/x86/generic/bignum_add.o` | `2ec605ad88338f62739324fed88147729e3a723be4197eb5480d07eee6153216` | `fd7610fe31b6b71aec22c5d14a5e896aa4b41edbde409074360ecfb4172f70d5` |
| `research/dev-corpus/mont/bignum_montmul_dev_n4.o` | `2572860b58ed2c62e69d61b87223fdeb9b3a41c5fbb4525de085ecfb40058e35` | `858411692a92d03b4828ee5821c2f3e7863aa8349629825b2a99d1bf1199a88c` |
| `research/dev-corpus/mont/bignum_demont_x86_sf_n4.o` | `42e9bdd6a0d3ead61669055c4f3c61c971cbacc9154de52a53e1ec39eaa675e8` | `a12ea117942017d57e7a9c55a77ace5936bc61e8094c43bdc3cd2d35f037a3b8` |
| `research/dev-corpus/cmul/bignum_cmul_dev_n6.o` | `fdc536a8f150ff9d436d904b76a53effa5d18a69ca52aa5c2c1049a5a6ce68db` | `fd1b2998ae9193242d8d9feedaff6a55aeeedd879531d62e2de875cb60c4280b` |
| `research/dev-corpus/cmul/bignum_cmul_x86_n6.o` | `9f89b2e19c8c3e3e36b40149ca7b21da7e0b610da8315268299fee69746cab2f` | `0618953c382bb4fee482a2ace8a8e56add6e5868b5dadaf41aba532d40565e8b` |

## 6. Tests, proof access, lint, dashboard and marginal-cost checks

Targeted deterministic unit tests (new cache tests + existing sealed-clean
tests; no HOL run):

```text
$ python3 -m unittest tests.test_instruction_sim_cache tests.test_sealed_clean_batch tests.test_sealed_clean_image -v
...
Ran 22 tests in 0.802s

OK
```

The new tests cover: cache hit/miss determinism and decode-once; reuse across
routines; byte-identical canonical result to the uncached path; changed
bytes/architecture and invalidation of each of the four context digests as a
miss; corrupt JSON, tampered entry/payload hash, schema-version poison,
prohibited provenance, immutable-entry conflict, namespace identity mismatch
and symlinked entry refused; sealed shared-namespace, non-sealed scope,
cross-task scope and wrong sealed provenance source refused while task-local
sealed reuse works; and the CLI measure path in development and sealed modes.

Full Python discovery suite (same pre-existing unrelated XCII.708 report drift
reported in XCII.720; no new failure):

```text
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 300 16G -- \
    python3 -m unittest discover -s tests -p 'test_*.py'
Ran 244 tests in 24.339s

FAILED (failures=1, skipped=1)
FAIL: test_report_reproduces_deterministically (test_xcii708_report.Xcii708ReportTests.test_report_reproduces_deterministically)
xcii708 report: MISMATCH research/experiments/xcii708/report.json
xcii708 report: MISMATCH research/experiments/xcii708/report.md
cap.sh: group=953585 rc=1 sampled_group_peak_rss_kb=245688 max_process_vmhwm_kb=239776 elapsed_s=24.403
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
rc=0
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
rc=0
```

This receipt carries the session footer appended by `tools/session_budget.py`
(`kernel_sessions=3 elapsed_s=24.678 max_session_s=24.403 nonzero_rc=1`).  As in
XCII.721/XCII.723, the marginal-cost refresh is a separate follow-up commit
after the receipt commit: `tools/marginal_cost.py` rewrites
`research/axis-a/marginal-cost.{json,md}` from committed `HEAD` and
`tools/marginal_cost.py --check` is then re-run.

Blob-size check over the implementation and receipt paths (all below the
8,388,608-byte limit; exact list recorded in the follow-up verification):

```text
$ { git diff --name-only bb24bef4^ bb24bef4; git diff --cached --name-only; } \
    | sort -u > /tmp/t1111165_all_paths.txt
$ git ls-files -s -- $(cat /tmp/t1111165_all_paths.txt) \
    | while read mode sha stage path; do printf '%s %s\n' "$(git cat-file -s "$sha")" "$path"; done \
    | sort -rn | head -20
1948949 TODO.md
67946 tools/instruction_sim_cache.py
66696 research/dashboard.json
41161 research/DASHBOARD.md
22621 tests/test_instruction_sim_cache.py
17506 research/receipts/xcii724-instruction-sim-cache.md
9953 research/sealed/sealed-clean/README.md
5500 research/receipts/xcii724-instruction-sim-cache-sealed-report.json
5498 research/receipts/xcii724-instruction-sim-cache-report.json
```

Max blob size 1,948,949 bytes < 8,388,608 bytes limit.

## 7. Honest limits and blockers

- **Isolated cache layer, not kernel replay.**  `tools/instruction_sim_cache.py`
  caches instruction-effect records and an effect-level symbolic simulation
  state.  It is not wired into `sealed_clean_capture.py`, the fork server, the
  Rust emitter or HOL `ARM_ACCSTEPS_TAC`/`*_STEPS_TAC`; the measured hit rates
  and equivalence are over the isolated decoder/effect model on committed ELF
  objects, not a kernel-proof wall-time speedup.  No HOL run or kernel capture
  was performed for T11.116.5.
- **Effect model scope.**  The Python effect model mirrors the conservative
  `src/tools/derive.rs` instruction-effect classification for the modelled
  ARM/x86 mnemonics and fails closed on unknown mnemonics.  It is keyed by raw
  instruction bytes + architecture + context digests, and the algorithm digest
  pins this tool's own source, so any edit to the model invalidates keys.
- **Sealed policy is trust-boundary policy, not a MAC.**  Entry hashes detect
  corruption/tampering and namespace identity plus scope/provenance checks
  enforce cross-task/prohibited-reuse fencing; there is no secret key or
  cryptographic signature in this isolated layer.  Immutable namespaces and
  load-time verification are enforced by the tool, not by kernel/cgroup
  isolation.
- **No coverage/reserve/soundness claim.**  No benchmark/reserve target, human
  proof file, preloaded `Mont_help` image or kernel proof was read or used; the
  demo only touches committed fixture/dev-corpus object bytes and records that
  cached state equals uncached state for the effect-level model.  No coverage,
  admission, reserve, synthesis or soundness claim is made, and no `src/**`
  change means no engine refreeze/census/source-identity claim.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=3 elapsed_s=24.678 max_session_s=24.403 nonzero_rc=1
<!-- END TEKMERION_HARNESS_SESSIONS -->
