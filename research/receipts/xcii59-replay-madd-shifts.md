# XCII.59 — genuine dependency-closed replay of the six XCII.58 port closes

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `84ceedb`.
- **Scope:** the six XCII.58 accepts — `madd`, `shl_small`, `shr_small` on ARM and
  x86. They are **disclosed ports of the upstream tactic bodies** (five `ported`,
  one `mixed` under the ledger rule; see `xcii58-madd-shifts.md`); this receipt
  records only that the accepted answers are dependency-closed in the genuine
  pinned session. It does **not** reclassify them as structural.
- **Resources:** `free -g` before the work: total 125, **available 80 GB**
  (>= 3× the 12 G cap); `/mnt/1tb_kingston` 191 G free. Every compile, link and
  run went through `tools/cap.sh`; the two chunks ran one after the other.

## Harness

XCII.34 harness under `.bench/xcii34/`, `tools/cap.sh 12G --` throughout, one
chunk at a time. Each fresh `.bench/verify-xcii58` port answer is inserted in
place of the `_CORRECT` proof in its defining upstream file; its SHA-256 is
re-checked against `xcii22-provenance-audit.json` before the module is built
(`gen_x58.py`), and the benchmark's cheated `ml_files` corpus is never loaded.
The genuine inlined base library is the same `x25_prelude_{arm,x86}` used in
XCII.25/30/34/44/46/52/54/56.

```
python3 .bench/xcii34/gen_x58.py
bash .bench/xcii34/run_chunk.sh x58arm arm 3600 X58_t_000 X58_t_001 X58_t_002
bash .bench/xcii34/run_chunk.sh x58x86 x86 3600 X58_t_003 X58_t_004 X58_t_005
python3 .bench/xcii34/collect_x58.py
python3 .bench/xcii34/extend_replay_x58.py
```

## Per-task result (verbatim)

| task | chunk | mask | nhyps | nfrees | wall s |
|---|---|---|---|---|---:|
| `arm.bignum_madd.BIGNUM_MADD_CORRECT` | x58arm | `1,2,3` | 0 | 0 | 1.11 |
| `arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | x58arm | `1,2,3` | 0 | 0 | 0.79 |
| `arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT` | x58arm | `1,2,3` | 0 | 0 | 0.66 |
| `x86.bignum_madd.BIGNUM_MADD_CORRECT` | x58x86 | `1,2,3` | 0 | 0 | 1.50 |
| `x86.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | x58x86 | `1,2,3` | 0 | 0 | 0.95 |
| `x86.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT` | x58x86 | `1,2,3` | 0 | 0 | 0.79 |

- **6/6 PASS**, all under the strict three-axiom mask `{ETA_AX(1), SELECT_AX(2),
  INFINITY_AX(3)}`; no extra axiom, **0 hypotheses**, 0 free variables.
- Session registry / axiom count at every task: **3 / 3**.
- Distinct masks observed: `[[1,2,3]]`; total task-local wall 5.80 s
  (mean 0.97 s, max 1.50 s).

## Closure and identity

`research/receipts/xcii25-dependency-closed-replay.json` extended from 243 to
**249** rows (this receipt = `xcii58_extension`; task-local wall clock added
under `wall_clock.xcii58_extension`; session control under
`session_validation.xcii58_control`). `foundational_closure` is **249/249**
(101 rows reused byte-identically + 148 re-run across XCII.30/34/44/46/48/51/
52/54/56/59), `reused` 101, `re_run` 148.

`tests/xcii30_identity.rs` passes on the extended document: the hermetic
`replay_evidence_names_the_current_audit_identities` test asserts the replay set
equals the audit set (249 = 249, no duplicates) and that every row's
`answer_sha256` equals the audit entry's. The opt-in live variant
(`TEKMERION_XCII30_LIVE=1`) is **not** applicable to the six ports: the emitter
refuses these shapes (the structural attempt fails), so their identity is carried
by the replay/audit SHA-256 equality, not by re-emission. Under
`cargo test --offline` (live variant unset) both test names report `ok`:

```
running 2 tests
test live_answers_match_the_audit_identities ... ok   (early return: LIVE unset)
test replay_evidence_names_the_current_audit_identities ... ok
test result: ok. 2 passed; 0 failed
```
