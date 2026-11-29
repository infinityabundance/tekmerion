# LXII — KF.01c-B: the self-contained export does not fit. Measured, not asserted.

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `477892b` + this change. Run under `.bench/kf01c/selfcontained/`
  (git-ignored); no tracked file changed. The 171 GiB truncated raw was deleted after measurement;
  disk returned to 225 G free.
- **Objective:** produce a **zero-import** Tekmerion object for `BIGNUM_NEG_P25519_CORRECT`, so the
  comparison with HOLTrace's pruned 872,821-inference trace would charge both systems the same evidence.
- **Result: the design is unaffordable at the current raw representation.** Stopped at
  **183,770,415,111 B** of raw stream, **42,508,743 nodes**, **62.17 %** of the session. No object exists.
  This is a result about representation, not about the checker.

## 1. What was measured

Driver: the full matched session body (`.bench/p0a/work/arm_neg_p25519.matched.ml`, 4,035 lines) with
`proof_record_begin ()` on line 1 — before `needs "arm/proofs/base.ml"` — and `proof_export` at the end.
Byte-faithful apart from four added lines (verified with `cmp`).

| quantity | measured |
|---|---:|
| raw bytes at stop | **183,770,415,111** |
| raw nodes at stop | **42,508,743** |
| wall | **5,120 s** |
| session progress at stop | **62.17 %** of 68,375,525 inferences |
| recorder throughput | **8,302 nodes/s** |
| raw bytes per node, library region | **4,323.1 B** |
| raw bytes per node, task-only region (KF.00b) | **1,064.4 B** |
| object bytes per reachable node (KF.00b answer) | **19.2 B** |
| `proof_object scan` | `{"nodes":42508743,"bytes":183770415111,"payload_bytes":183005210551,"max_payload":15407008,"finished":false}` |
| rc | 143 (manual group TERM; the 180 GB guard fired late — see §4) |
| `cap.sh` | `group=1567732 rc=143 sampled_group_peak_rss_kb=1247512 max_process_vmhwm_kb=1247512` |

Projection at the measured density: **4,323.1 B/node × 68,375,525 ≈ 295.6 GB** for the full stream
(the subagent's range was 264–296 GB depending on how the remainder records). Free disk at start was
**241.6 GB** and 225 GiB now. It does not fit, and it would not have fit at any point in this session.
Recording alone needs ≈ 2.3 h at 8,302 nodes/s before finalize runs.

## 2. The second, independent reason the experiment cannot deliver zero imports

The very first record in the stream is rule **14 (IMPORT)**:

```
0000000 48 4c 52 41 57 31 0a 01 00 00 00 f0 0e ff ff ff
         H  L  R  A  W  1 \n  …        f0 0e
```

and the first 2,000 nodes contain **118 distinct IMPORT leaves**. These are HOL Light's own bootstrap
theorems, created while `hol.ml` was loaded by `-init`, i.e. before any user code can run. So even a
completed recording would trust a nonzero store. **"Zero imports" is not reachable by this design**, only
"fewer imports".

This matters for the claim: the evidence boundary of a Tekmerion object can never be made identical to a
`.50` trace's by moving the recording start, because the kernel baseline is always outside it.

## 3. What this means

The 147× gap in bytes per record (4,323 B/node raw vs 29.39 B/inference in the pruned `.50`) is **not**
inherent to the object format — the finalised object is **19.2 B per reachable node**, comparable to
HOLTrace's 29.39 B. The verbosity is entirely in the **raw stream**, which stores each node's full types
and terms inline. `finalize` interns them afterwards.

So the achievable fix is known and narrow:

1. **Intern terms and types in the recorder**, not only at finalize: emit a shared table once and index
   it per node. At the object's own density this would take the full-session stream from ~296 GB to the
   order of **2–4 GB**, and recording to a few minutes of I/O. That is the enabling change for the
   equal-evidence comparison.
2. Until then, the equal-evidence claim is **blocked**, and must be stated as blocked.

## 4. Process failure, recorded

The guard was specified as 180 GB decimal; the subagent implemented 180 **GiB** (193,273,528,320 B) and
stopped manually 3.77 GB past the decimal threshold. Disk never went below ~54 GiB free. The unit error
is recorded here rather than quietly fixed, because the next heavy brief must specify byte counts, not
"GB".

## 5. The state of the comparison after KF.01c-A/B

| comparison | status |
|---|---|
| Tekmerion incremental vs HOLTrace unpruned | **18.35×** wall — superseded, unfair to HOLTrace |
| Tekmerion incremental vs HOLTrace **pruned** | **1.34×** wall, 4.75× bytes, 2.30× RSS — but **unequal evidence** (534 imports uncharged) |
| Tekmerion **self-contained** vs HOLTrace pruned | **blocked**: ~296 GB raw, exports ≠ 0 by construction |
| Tekmerion checker vs HOLTrace checker on the **identical** derivation | **not attempted** — requires a `.50` front-end |

The last line is the only remaining route to a defensible checker-speed claim, and it is cheaper than
§1 by two orders of magnitude, because it reuses the competitor's artefact instead of re-recording ours.
The `.50` format is fully specified for implementors (`doc/format.md`, 550 lines; `doc/prooftrace.md`,
114 lines) and records exactly HOL Light's primitive rules — the same 10 rules plus axiom/definition
nodes that the native checker already implements.

## 6. Limits

- One theorem, one family, in-sample; nothing here generalises to the other operations.
- The projection to 295.6 GB is arithmetic on a measured density, not a measurement of a completed run.
  It is labelled as a projection.
- Recorder throughput (8,302 nodes/s) is a **producer** metric and is not comparable to a verifier rate.
- No object, store, theory or replay was produced, so no statement digest was re-checked in this run.
