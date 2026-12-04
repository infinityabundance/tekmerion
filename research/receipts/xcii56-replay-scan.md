# XCII.56 — genuine dependency-closed replay of the twelve scan closes

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `42c4680`.
- **Scope:** the twelve XCII.55 bit/limb scan accepts (`bitsize`, `clz`, `ctz`,
  `ctd`, `digitsize`, `cld` on ARM and x86). The provenance is measured per row
  in the ledger (eight `ported`, four `mixed`; see `xcii55-scan-witnesses.md`
  and the appended XCII.56 note); this receipt records only that the accepted
  answers are dependency-closed in the genuine pinned session.
- **Resources:** `free -g` before the work: total 125, **available 80 GB**
  (>= 3× the 12 G cap); `/mnt/1tb_kingston` 192 G free. Every compile, link and
  run went through `tools/cap.sh`; the two chunks ran one after the other.

## Harness

XCII.34 harness under `.bench/xcii34/`, `tools/cap.sh 12G --` throughout, one
chunk at a time. Each fresh `.bench/verify-xcii55` `--mode answer` artefact is
inserted in place of the `_CORRECT` proof in its defining upstream file; its
SHA-256 is re-checked against `xcii22-provenance-audit.json` before the module
is built (`gen_x55.py`), and the benchmark's cheated `ml_files` corpus is never
loaded. The genuine inlined base library is the same `x25_prelude_{arm,x86}`
used in XCII.25/30/34/44/46/52/54.

```
python3 .bench/xcii34/gen_x55.py
bash .bench/xcii34/run_chunk.sh x55arm arm 3600 X55_t_000 X55_t_001 X55_t_002 X55_t_003 X55_t_004 X55_t_005
bash .bench/xcii34/run_chunk.sh x55x86 x86 3600 X55_t_006 X55_t_007 X55_t_008 X55_t_009 X55_t_010 X55_t_011
python3 .bench/xcii34/collect_x55.py
python3 .bench/xcii34/extend_replay_x55.py
```

## Per-task result (verbatim)

| task | chunk | mask | nhyps | nfrees | wall s |
|---|---|---|---|---|---:|
| `arm.bignum_bitsize.BIGNUM_BITSIZE_CORRECT` | x55arm | `1,2,3` | 0 | 0 | 0.78 |
| `arm.bignum_clz.BIGNUM_CLZ_CORRECT` | x55arm | `1,2,3` | 0 | 0 | 0.74 |
| `arm.bignum_ctz.BIGNUM_CTZ_CORRECT` | x55arm | `1,2,3` | 0 | 0 | 0.67 |
| `arm.bignum_ctd.BIGNUM_CTD_CORRECT` | x55arm | `1,2,3` | 0 | 0 | 0.61 |
| `arm.bignum_digitsize.BIGNUM_DIGITSIZE_CORRECT` | x55arm | `1,2,3` | 0 | 0 | 0.65 |
| `arm.bignum_cld.BIGNUM_CLD_CORRECT` | x55arm | `1,2,3` | 0 | 0 | 0.67 |
| `x86.bignum_bitsize.BIGNUM_BITSIZE_CORRECT` | x55x86 | `1,2,3` | 0 | 0 | 1.47 |
| `x86.bignum_clz.BIGNUM_CLZ_CORRECT` | x55x86 | `1,2,3` | 0 | 0 | 1.41 |
| `x86.bignum_ctz.BIGNUM_CTZ_CORRECT` | x55x86 | `1,2,3` | 0 | 0 | 1.71 |
| `x86.bignum_ctd.BIGNUM_CTD_CORRECT` | x55x86 | `1,2,3` | 0 | 0 | 0.80 |
| `x86.bignum_digitsize.BIGNUM_DIGITSIZE_CORRECT` | x55x86 | `1,2,3` | 0 | 0 | 0.78 |
| `x86.bignum_cld.BIGNUM_CLD_CORRECT` | x55x86 | `1,2,3` | 0 | 0 | 0.82 |

- **12/12 PASS**, all under the strict three-axiom mask `{ETA_AX(1), SELECT_AX(2),
  INFINITY_AX(3)}`; no extra axiom, **0 hypotheses**, 0 free variables.
- Session registry / axiom count at every task: **3 / 3**.
- Distinct masks observed: `[[1,2,3]]`; total task-local wall 11.11 s
  (mean 0.93 s, max 1.71 s).

## Closure and identity

`research/receipts/xcii25-dependency-closed-replay.json` extended from 231 to
**243** rows (this receipt = `xcii55_extension`; task-local wall clock added
under `wall_clock.xcii55_extension`; session control under
`session_validation.xcii55_control`). `foundational_closure` is
**243/243** (101 rows reused byte-identically + 142 re-run across XCII.30/34/
44/46/48/51/52/54/56), `reused` 101, `re_run` 142.

`tests/xcii30_identity.rs` passes on the extended document (the replay set
equals the audit set and every `answer_sha256` agrees):

```
running 2 tests
test live_answers_match_the_audit_identities ... ok
test replay_evidence_names_the_current_audit_identities ... ok
test result: ok. 2 passed; 0 failed
```
