# XCII.47 — genuine dependency-closed replay of the 14 comparison closes

## 1. Revision and rules

- Repo `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD **`3c91d59`**
  (`XCII.46: receipt — comparison hypothesis fix, all 14 closes`).
- `free -g` before the sweep: total 125, **available 79 GB** (≥ 3× the 12 G cap).
- One chunk at a time (`run_chunk.sh`/`session_run.sh`, `-j1` in the evaluator sense: a
  single OCaml executable per chunk). Every compile, link and run went through
  `tools/cap.sh 12G --`; nothing ran un-capped.
- Harness: `.bench/xcii34/` (`gen_x46.py`, `run_chunk.sh`, `collect_x46.py`), the same
  genuine prelude and `stamp3` kernel used by XCII.34/44. Nothing under `.bench/` is
  committed; no `.o`.

## 2. Session controls (before the sweep, both architectures)

`session_run.sh` over `.bench/xcii34/base_control_{arm,x86}.ml`:

```
X34_BASE_REGISTRY 3
X34_BASE_AXIOMS 3
X34_C1_REFL                      (empty mask: REFL consumes no axiom)
X34_NAME ETA_AX 1
X34_NAME SELECT_AX 2
X34_NAME INFINITY_AX 3
X34_LIB_BITVAL_CLAUSES 1,2       (a genuine library lemma, not a cheat)
X34_C2_INJECTED 4                (new_axiom is detected)
X34_C3_CONJ 4
X34_C4_REGISTRY 4
```

Both arches produced byte-identical control output. Registry 3 / axioms 3 after the
genuine prelude, `stamp_of (REFL x)` empty, and the three basic axioms at ids 1,2,3:
the session is sound before any task is replayed.

```
arm control:     wall=72s   run cap.sh: group=2631114 rc=0 sampled_group_peak_rss_kb=151728 max_process_vmhwm_kb=151856
x86 control:     wall=98s   run cap.sh: group=2632615 rc=0 sampled_group_peak_rss_kb=293896 max_process_vmhwm_kb=293896
```

## 3. Method

For each of the 14 comparison acceptances the current audited `--mode answer`
artefact (`.bench/ledger-gen46/emit/<task>.txt`, the Phase-1 binary output) is
inserted in place of the `_CORRECT` proof in the task's **defining upstream file**
(`{arch}/proofs/bignum_{eq,lt,le,gt,ge}.ml`). Everything up to the target line —
the ELF definition — runs unmodified; the benchmark's cheated `ml_files` corpus is
never loaded. `gen_x46.py` refuses to build a module unless the answer's SHA-256
equals `xcii22-provenance-audit.json`. The `WINDOWS` variants share the file of
their non-Windows sibling and are replayed against `bignum_{op}_windows_mc`.

Two chunks, serialised: `x46arm` (5 tasks) then `x46x86` (9 tasks).

## 4. Per-task result (stamp3 axiom mask)

| task | chunk | wall s | mask | registry | axioms | nhyps | nfrees |
|---|---|---:|---|---:|---:|---:|---:|
| `arm.bignum_eq.BIGNUM_EQ_CORRECT` | `x46arm` | 0.97 | `1,2,3` | 3 | 3 | 0 | 0 |
| `arm.bignum_ge.BIGNUM_GE_CORRECT` | `x46arm` | 1.18 | `1,2,3` | 3 | 3 | 0 | 0 |
| `arm.bignum_gt.BIGNUM_GT_CORRECT` | `x46arm` | 1.17 | `1,2,3` | 3 | 3 | 0 | 0 |
| `arm.bignum_le.BIGNUM_LE_CORRECT` | `x46arm` | 1.20 | `1,2,3` | 3 | 3 | 0 | 0 |
| `arm.bignum_lt.BIGNUM_LT_CORRECT` | `x46arm` | 1.16 | `1,2,3` | 3 | 3 | 0 | 0 |
| `x86.bignum_eq.BIGNUM_EQ_CORRECT` | `x46x86` | 1.22 | `1,2,3` | 3 | 3 | 0 | 0 |
| `x86.bignum_ge.BIGNUM_GE_CORRECT` | `x46x86` | 1.54 | `1,2,3` | 3 | 3 | 0 | 0 |
| `x86.bignum_ge.BIGNUM_GE_WINDOWS_CORRECT` | `x46x86` | 3.03 | `1,2,3` | 3 | 3 | 0 | 0 |
| `x86.bignum_gt.BIGNUM_GT_CORRECT` | `x46x86` | 1.54 | `1,2,3` | 3 | 3 | 0 | 0 |
| `x86.bignum_gt.BIGNUM_GT_WINDOWS_CORRECT` | `x46x86` | 3.02 | `1,2,3` | 3 | 3 | 0 | 0 |
| `x86.bignum_le.BIGNUM_LE_CORRECT` | `x46x86` | 1.55 | `1,2,3` | 3 | 3 | 0 | 0 |
| `x86.bignum_le.BIGNUM_LE_WINDOWS_CORRECT` | `x46x86` | 3.05 | `1,2,3` | 3 | 3 | 0 | 0 |
| `x86.bignum_lt.BIGNUM_LT_CORRECT` | `x46x86` | 1.56 | `1,2,3` | 3 | 3 | 0 | 0 |
| `x86.bignum_lt.BIGNUM_LT_WINDOWS_CORRECT` | `x46x86` | 3.12 | `1,2,3` | 3 | 3 | 0 | 0 |

**14/14 PASS**, every mask exactly `{ETA_AX(1), SELECT_AX(2), INFINITY_AX(3)}`,
zero hypotheses, zero free variables, registry 3 / axioms 3 throughout. No target
produced any other mask; there is no soundness finding.

Aggregate task-local time: sum **25.31 s**, mean 1.81 s, max **3.12 s**
(`x86.bignum_lt.BIGNUM_LT_WINDOWS_CORRECT`). Chunk RUN→DONE wall: `x46arm` 37 s,
`x46x86` 75 s.

```
x46arm run cap.sh: group=2634575 rc=0 sampled_group_peak_rss_kb=220320 max_process_vmhwm_kb=220320
x46x86 run cap.sh: group=2636862 rc=0 sampled_group_peak_rss_kb=374060 max_process_vmhwm_kb=374060
```

## 5. Receipt extension

`research/receipts/xcii25-dependency-closed-replay.json` now carries **215 rows**
(201 + 14), all `PASS`, all mask `[1,2,3]`, every `session_registry_size` 3 and
`session_axioms_count` 3, every `nhyps` 0. `foundational_closure` is 215/215. The
new block is `xcii47_extension`; `wall_clock.xcii47_extension` records the timings
above. This is the set `tests/xcii30_identity.rs` holds equal to the audit.

## 6. Reproduction

```
python3 .bench/xcii34/gen_x46.py
bash .bench/xcii34/run_chunk.sh x46arm arm 1800 X46_t_000 X46_t_001 X46_t_002 X46_t_003 X46_t_004
bash .bench/xcii34/run_chunk.sh x46x86 x86 1800 X46_t_005 X46_t_006 X46_t_007 X46_t_008 X46_t_009 X46_t_010 X46_t_011 X46_t_012 X46_t_013
python3 .bench/xcii34/collect_x46.py
python3 .bench/xcii34/extend_replay.py
```
