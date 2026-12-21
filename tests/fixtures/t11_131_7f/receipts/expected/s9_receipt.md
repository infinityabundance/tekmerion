INITIAL RECEIPT

---

## 9. Pre-run freeze and completion (T11.92.1 + T11.92.3, 2026-12-12)

The remainder of the held-out sweep ran only after a **pre-run freeze**.
`research/experiments/xcii533/freeze_run.py --write` recorded
`research/experiments/xcii533/sweep-freeze.json`; `run_sweep.py` verifies
it before the first variant and re-verifies it after the last, and
**refuses to start** when the file is missing or any recorded digest or
git revision differs from the live tree. The refusal is covered by
`research/experiments/xcii533/test_freeze_refusal.py` (six cases: missing
file, emitter digest, `pass_close.rs` digest, git revision, a matching
freeze, and an end-to-end `run_sweep.py` refusal that exits 2). No source
was changed before or during the run and the emitter was not rebuilt.

Freeze file: `research/experiments/xcii533/sweep-freeze.json`

| field | frozen value |
| --- | --- |
| `target/debug/emit_x86` sha256 | `8fb6994172e6d7a423482d655eccc0458b401911ad3fc9a099762a831440fe38` |
| `src/tools/arith_derive/pass_close.rs` sha256 | `ebee0d3b0f1f9716cbe4365ede2f0ee4bb8b6b52f968d2d135a4697ed2548e0f` |
| git revision | `dfde32340f37b6454a8054007dd978d1cb30d5fd` |
| seeds | register 5331, schedule 5332, substitution 5333 |
| manifest path | `research/experiments/xcii533/variant-manifest.json` |

Freeze digests re-checked against the live tree after the run:

| key | frozen | live | match |
| --- | --- | --- | --- |
| `emitter_sha256` | `8fb6994172e6d7a423482d655eccc0458b401911ad3fc9a099762a831440fe38` | `8fb6994172e6d7a423482d655eccc0458b401911ad3fc9a099762a831440fe38` | yes |
| `pass_close_sha256` | `ebee0d3b0f1f9716cbe4365ede2f0ee4bb8b6b52f968d2d135a4697ed2548e0f` | `ebee0d3b0f1f9716cbe4365ede2f0ee4bb8b6b52f968d2d135a4697ed2548e0f` | yes |
| `git_revision` | `dfde32340f37b6454a8054007dd978d1cb30d5fd` | `dfde32340f37b6454a8054007dd978d1cb30d5fd` | yes |

The freeze is unchanged before and after: the remaining rows were run
against exactly one emitter and one source revision.

Completed counts by operator (from `variant-manifest.json`):

| operator | total | attempted | checked | refused | crashed | not run |
| --- | --- | --- | --- | --- | --- | --- |
| register_permutation | 50 | 50 | 48 | 1 | 1 | 0 |
| schedule_reordering | 50 | 50 | 42 | 5 | 3 | 0 |
| instruction_substitution | 50 | 50 | 44 | 4 | 2 | 0 |
| **all** | **150** | **150** | **134** | **10** | **6** | **0** |

**Remaining not-run: 0** (asserted; 0 as required).

Remaining not-run indices:

| operator | remaining not-run indices | count |
| --- | --- | --- |
| register_permutation | none | 0 |
| schedule_reordering | none | 0 |
| instruction_substitution | none | 0 |

Exact rates (checked / attempted; attempted = checked + refused + crashed):

| operator | attempted | checked | rate |
| --- | --- | --- | --- |
| register_permutation | 50 | 48 | **48/50 (96.0%)** |
| schedule_reordering | 50 | 42 | **42/50 (84.0%)** |
| instruction_substitution | 50 | 44 | **44/50 (88.0%)** |
| **all attempted** | **150** | **134** | **134/150 (89.3%)** |

Kernel tactic failures (recorded as rows, not retried): reg_048, sched_040, sched_041, sched_042, sched_043, sched_044, subst_037, subst_038, subst_039, subst_040.

Stopping point: **completed all 150 variants**.

Resource record before this continuation:

```
r
```

`git --no-optional-locks status --short` after the run:

```
?? .bench/
?? research/experiments/__pycache__/
?? research/experiments/experiment_identity.py
?? research/experiments/xcii533/
?? research/experiments/xcii534/
?? research/experiments/xcii548/
?? research/experiments/xcii555/
?? research/receipts/
?? target/
```

Nothing was committed or pushed. The schedule tactic failures remain a
held-out robustness gap recorded as `refused`; the substitution rows are
no longer provisional and the schedule rows are no longer partially run.

