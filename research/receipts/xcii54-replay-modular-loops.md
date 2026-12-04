# XCII.54 — genuine dependency-closed replay of the eight modular-loop closes

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `d50857f`.
- **Scope:** the eight XCII.53 modular-correction accepts (modadd / modsub /
  moddouble / modoptneg on ARM and x86). These are **template ports** of the
  pinned upstream tactic bodies (see `xcii53-modular-loops.md` §2.3 and the
  independent transplant check appended to the same receipt); this
  receipt records only that the ported answers are dependency-closed in the
  genuine pinned session.
- **Resources:** `free -g` before the work: total 125, **available 69 GB**
  (>= 3× the 12 G cap); `/mnt/1tb_kingston` 194 G free. Every compile, link and
  run went through `tools/cap.sh`; the two chunks ran one after the other.

## Harness

XCII.34 harness under `.bench/xcii34/`, `tools/cap.sh 12G --` throughout, one
chunk at a time. The current audited `--mode answer` artefact is inserted in
place of the `_CORRECT` proof in its defining upstream file; its SHA-256 is
re-checked against `xcii22-provenance-audit.json` before the module is built
(`gen_x54.py`), and the benchmark's cheated `ml_files` corpus is never loaded.
The genuine inlined base library is the same `x25_prelude_{arm,x86}` used in
XCII.25/30/34/44/46/52.

```
python3 .bench/xcii34/gen_x54.py
bash .bench/xcii34/run_chunk.sh x54a arm 3600 X54_t_000 X54_t_002 X54_t_004 X54_t_006
bash .bench/xcii34/run_chunk.sh x54b x86 3600 X54_t_001 X54_t_003 X54_t_005 X54_t_007
python3 .bench/xcii34/collect_x54.py
python3 .bench/xcii34/extend_replay_x54.py
```

## Per-task result (verbatim)

| task | chunk | mask | nhyps | nfrees | wall s |
|---|---|---|---|---:|---:|
| `arm.bignum_modadd.BIGNUM_MODADD_CORRECT` | x54a | `1,2,3` | 0 | 0 | 1.25 |
| `arm.bignum_modsub.BIGNUM_MODSUB_CORRECT` | x54a | `1,2,3` | 0 | 0 | 0.98 |
| `arm.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT` | x54a | `1,2,3` | 0 | 0 | 1.09 |
| `arm.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT` | x54a | `1,2,3` | 0 | 0 | 0.88 |
| `x86.bignum_modadd.BIGNUM_MODADD_CORRECT` | x54b | `1,2,3` | 0 | 0 | 1.44 |
| `x86.bignum_modsub.BIGNUM_MODSUB_CORRECT` | x54b | `1,2,3` | 0 | 0 | 1.17 |
| `x86.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT` | x54b | `1,2,3` | 0 | 0 | 1.30 |
| `x86.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT` | x54b | `1,2,3` | 0 | 0 | 1.14 |

- **8/8 PASS**, all under the strict three-axiom mask `{ETA_AX(1), SELECT_AX(2),
  INFINITY_AX(3)}`; no extra axiom, **0 hypotheses**, 0 free variables.
- Session registry / axiom count at every task: **3 / 3**.
- Distinct masks observed: `[[1,2,3]]`; total task-local wall 9.25 s
  (mean 1.16 s, max 1.44 s).

## Closure and identity

`research/receipts/xcii25-dependency-closed-replay.json` extended from 223 to
**231** rows (this receipt = `xcii54_extension`; task-local wall clock added
under `wall_clock.xcii54_extension`; session control under
`session_validation.xcii54_control`). `foundational_closure` is
**231/231** (101 rows reused byte-identically + 130 re-run across XCII.30/34/
44/46/48/51/52/54), `reused` 101, `re_run` 130.

`tests/xcii30_identity.rs` passes on the extended document (the replay set
equals the audit set and every `answer_sha256` agrees):

```
running 2 tests
test live_answers_match_the_audit_identities ... ok
test replay_evidence_names_the_current_audit_identities ... ok
test result: ok. 2 passed; 0 failed
```
