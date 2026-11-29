# LX — KF.00c: the plain-assembly object, and the assembly-dependent strict total measured

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `d379302` + this change. Nothing tracked was modified by the run; all
  artefacts are under `.bench/kf00b/plain-export/` (git-ignored). Orchestrator re-ran the decisive
  replay itself (§4).
- **Why:** LX.1.1 asked for a `.hlpo` for the **shipped** folded-addition derivation and for the strict
  total **2,314,256** to be confirmed. The object exported at KF.00b came from the **answer** assembly
  and its delta is **2,044,950**, not 2,314,256. The published plain total therefore had no replayable
  artefact, and the answer assembly's matched split was unmeasured. Both gaps are now closed.

## 1. The finding that matters: the strict total is assembly-dependent

| assembly route | support (measured) | task (measured) | strict total |
|---|---:|---:|---:|
| `plain` / `phase` (shipped `run_gen.sh`) | **1,573,355** | **740,901** | **2,314,256** |
| `answer` (`--mode answer`, canonical solver-free) | **1,304,049** | **740,901** | **2,044,950** |

- The **task is identical on both routes** — 740,901 in each, measured, not assumed. The whole
  269,306-inference difference is in support construction, and 1,573,355 − 1,304,049 = 269,306 exactly.
- Consequence for the claim ledger: "strict add = 2,314,256" is the **plain** figure. The canonical
  answer route is **2,044,950** — **197,456 above** Harrison's original 1,848,494, not 465,762 above.
  The pre-registered strict objective (LX.0.2) is therefore nearer on the answer route, but still not met.
  Neither number is a victory; both stand until the support library falls.

The split is measured by placing a counter **at the start of the final tactic body**, which OCaml
evaluates after every `let` binding in the emitted answer, so the marker lands exactly on the
support/task boundary. This is the same discipline as `matched_session.sh`, applied inside the answer
assembly, which has no `let ix89_task_before` marker of its own.

## 2. The plain-assembly object (KF.00c)

Driver: byte-faithful lines 1–8,108 of `.bench/dropin/arm/proofs/bignum_add_p25519.ml`, recording
enabled immediately before `let BIGNUM_ADD_P25519_CORRECT = time prove`, source tail dropped so that
the harness-only `STAMP_*` / `ix89_stmt_check` code cannot run.

| field | value |
|---|---:|
| object `arm_add_p25519_plain.hlpo` | **7,662,549 B** |
| raw stream | 2,404,405,081 B |
| raw nodes | **2,258,848** |
| reachable nodes | **399,673** |
| imports | **513** |
| `inference_begin` | 67,646,907 |
| `inference_delta` | **2,314,256** (exactly the published plain total) |
| finalize wall / peak RSS | 5,799 ms / 79,524 KiB |
| recording peak RSS (`cap.sh`) | 1,601,344 KiB (cap 12 G, not reached) |
| axioms | `8b87f0cf`, `397b0b82`, `3af16d5f` (3) |
| `statement_digest` | `7382ce02…a62da2` (identical to the answer object) |

Replay, `--replay frontier --budget 8000000`:

| run | wall | peak RSS | peak live nodes |
|---|---:|---:|---:|
| subagent #1 | 308 ms | 24,052 KiB | 2,587 |
| subagent #2 | 312 ms | 23,844 KiB | 2,587 |
| **orchestrator re-run** | **305 ms** | **24,128 KiB** | **2,587** |

`VALIDATED … node_count 399673 reachable 399673 imports 513`, rc 0.

## 3. KF.00b target scorecard (LX.1.2), now with both objects

| metric | KF.00 (answer) | target | KF.00b answer | KF.00b plain |
|---|---:|---:|---:|---:|
| object size | 33.76 MB | ≤ 15 MB | **7.78 MB** ✅ | **7.66 MB** ✅ |
| reachable nodes | 1,803,833 | ≤ 750,000 | **406,422** ✅ | **399,673** ✅ |
| replay | 1,064 ms | ≤ 500 ms | **313 / 309 ms** ✅ | **308 / 312 / 305 ms** ✅ |
| peak RSS | 62.7 MiB | ≤ 40 MiB | **23.4 MiB** ✅ | **23.5 MiB** ✅ |

Counter-intuitive but honest: the **plain** object is marginally *smaller and faster* than the answer
object (7,662,549 B vs 7,784,939 B; 399,673 vs 406,422 reachable) despite carrying **269,306 more**
construction inferences. Reachable nodes after frontier-bounded dedup are not monotone in raw
inferences; the plain route's extra support work is largely re-derived rather than retained. Gate bytes
are dominated by the shared framework, not by the support delta. Do not infer one from the other.

## 4. Three generations coexist (LX.1.3)

| generation | object(s) | reachable | replay |
|---|---|---:|---:|
| IX.87 | old `.hlpo`, 64.9 MB | 3,205,212 | 2,753 ms |
| KF.00 | `.bench/kf00/objects/` | 1,803,833 | 1,064 ms |
| KF.00b | `.bench/kf00b/objects/` (answer) and `.bench/kf00b/plain-export/` (plain) | 406,422 / 399,673 | 313 / 305 ms |

All preserved in place; none rewritten.

## 5. Commands (orchestrator's re-verification, verbatim)

```
./tools/cap.sh --timeout 900 8G -- ./target/release/proof_object validate \
  --object .bench/kf00b/plain-export/arm_add_p25519_plain.hlpo \
  --theory .bench/kf00b/plain-export/arm_add_p25519_plain.theory \
  --store  .bench/kf00b/plain-export/arm_add_p25519_plain.hlst \
  --expected .bench/kf00b/plain-export/arm_add_p25519_plain.expected \
  --replay frontier --budget 8000000 --json /tmp/orch_verify_run.json
```

```
cap.sh: group=1550700 rc=0 sampled_group_peak_rss_kb=24320 max_process_vmhwm_kb=24320
```

## 6. Limits of this receipt

- One theorem, one family (Curve25519 addition), in-sample. Nothing here generalises.
- The plain and answer objects share a theory/store generation step; their `theory_digest` differs
  (`999765d…` plain vs `933e477…` answer) because the support sets differ. Both import from the same
  checked-theorem store; dependency preparation is **not** in the replay time (see LVII §5 caveat).
- The 2,044,950 answer total is *not* a strict victory over Harrison (1,848,494). It narrows the gap to
  197,456. The pre-registered objective remains open.
- `wall_ms` in `final.json` is the finalize process, not the recording run; recording wall is not
  instrumented. Only its peak RSS is measured.
