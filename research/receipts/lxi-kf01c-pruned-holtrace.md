# LXI — KF.01c-A: the fair comparison. HOLTrace pruned by its own tool to the target's closure

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `c2bc128` + this change. All work under `.bench/kf01c/` (git-ignored);
  `.bench/kf01b/` unmodified (verified by mtime sweep). Orchestrator re-ran the C reader itself (§5).
- **Question:** the 18.35× / 65.75× / ≈117× comparison in LVII was against an **unpruned** session trace.
  How much of it survives when HOLTrace is given the fairest possible version of its own artefact?

## 1. The answer

**It collapses to 1.34× wall, 4.75× bytes and 2.30× RSS — and the 1.34× is not a checker-speed win.**
Per checked record, HOLTrace's C reader is **2.38× faster** than Tekmerion's replay
(2.99 M vs 1.25 M records/s). Tekmerion's remaining advantage is a **smaller workload**, and part of
that smaller workload is a different evidence boundary, not a better kernel (see §4).

Honest one-line version: *against an optimally pruned competitor Tekmerion is 1.34× faster in wall clock,
and no faster per inference.*

## 2. The pruned artefact is legitimate

Pruned with HOLTrace's own `holtrace-prune`, named target `BIGNUM_NEG_P25519_CORRECT`:

| artefact | bytes | lines | sha256 |
|---|---:|---:|---|
| `neg-pruned-c.50` (C pruner) | **25,654,077** | 3,601,784 | `b0237af36bcbb…` |
| `neg-pruned-py.50` (Python reference pruner) | 25,654,077 | 3,601,784 | `b0237af36bcbb…` |
| `neg-pruned-c-idem.50` (re-prune of the pruned) | 25,654,077 | 3,601,784 | `b0237af36bcbb…` |

- **C and the independent Python reference produce byte-identical output** (`cmp` rc 0). The closure is
  not an artefact of one implementation.
- **Idempotent**, as the vendor documents: re-pruning is a no-op, byte-identical.
- Reduction: bytes **7.224 %** (13.84×), inferences **7.331 %** (13.64×), i.e. the full trace carried
  ~13.6× more derivations than the theorem needs.
- **Exact target identification:** the pruned trace has exactly one name line (`grep -c '^/'` = 1):
  `3601784:/!BIGNUM_NEG_P25519_CORRECT`.

### Acceptance by three independent readers

| reader | rc | wall | peak RSS | counts |
|---|---:|---:|---:|---|
| `holtrace-verify` (C) | 0 | **291 ms** | 46,412 KiB | `verified 25654077 bytes, 3601784 lines, 21554 types, 1834920 terms, 872821 infs, 872487 thms, 24 typedefs` |
| `holtrace-verify-simple` (CPython 3.14.10) | 0 | 75,977 ms | 414,796 KiB | identical counts |
| `holtrace_restore` (HOL Light kernel) | 0 | 232,141 ms | 918,540 KiB | `inferences: 872821`, `axioms: 3 = matching 3 + creating 0`, `typedefs: 24 = matching 24`, `constants: 670 = matching 670`, `named thms: 1 = matching 0 + creating 1` |

Restored statement is the expected neg theorem
(`forall z x n pc. nonoverlapping (word pc,80) (z,8 * 4) ==> ensures arm …`, with the `n <= p_25519`
disjunct). Axiom policy is unchanged from the full trace (3 = 3). Typedefs (24) and constants (670) are
**lower** than the full trace's 28 and 1,044 because the pruner removed definitions the target does not
depend on; every surviving inference was re-checked by the kernel. That is removal of unused evidence,
not a weaker check.

### Pruning cost, measured separately

| run | rc | wall | peak RSS (`cap.sh`) |
|---|---:|---:|---:|
| C `holtrace-prune` | 0 | **1,833 ms** | 905,944 KiB |
| Python `holtrace-prune-simple` | 0 | 76,961 ms | 9,694,612 KiB |
| C idempotent re-prune | 0 | 481 ms | 43,296 KiB |

Pruning is cheap in C (1.8 s for 355 MB), so "the competitor could have pruned" is not a hypothetical.

## 3. The comparison

### Basis 1 — as exported (what each producer emits by default)

| metric | HOLTrace full | Tekmerion | H/T | T/H |
|---|---:|---:|---:|---:|
| input bytes | 355,122,650 | 5,401,044 | **65.75×** | 0.0152× |
| records / nodes | 11,906,347 infs | 273,250 reachable (648,987 raw) | **43.57×** | 0.0229× |
| wall | ~4,000 ms | 218 ms | **18.35×** | 0.0545× |
| peak RSS | 2,354,120 KiB | 20,148 KiB | **116.84×** | 0.0086× |

### Basis 2 — both reduced to the target's reachable closure

| metric | HOLTrace pruned | Tekmerion | H/T | T/H |
|---|---:|---:|---:|---:|
| input bytes | 25,654,077 | 5,401,044 | **4.750×** | 0.2105× |
| records / nodes | 872,821 infs | 273,250 reachable | **3.194×** | 0.3131× |
| wall (median of 3) | **292 ms** | **218 ms** | **1.339×** | 0.7466× |
| peak RSS | 46,404 KiB | 20,148 KiB | **2.303×** | 0.4342× |

Tekmerion C reader on the pruned trace, three runs: 294 / 282 / 292 ms (median **292 ms**, range 10 ms),
peak 46,200–46,712 KiB, all printing `872821 infs, 872487 thms, 24 typedefs`.

Density: HOLTrace 29.39 B/inference pruned (29.83 B unpruned); Tekmerion 8.32 B per stored raw node,
19.77 B per replayed reachable node.

## 4. What this does and does not establish — the evidence-boundary problem

This is the finding that must go next to the table, not below it.

- HOLTrace's pruned trace **re-derives the library**. Its 872,821 inferences include the dependency
  closure of the target from 3 axioms and 24 typedefs; nothing is imported.
- Tekmerion's object **imports 534 theorems** (`imports: 534` in the KF.00 neg run) from a
  checked-theorem store and replays 273,250 reachable nodes. Those imported derivations are **not
  replayed** inside the 218 ms.
- Therefore the 3.194× record ratio is **not** a like-for-like evidence ratio, and the 1.34× wall
  advantage is **not** a kernel-speed advantage. The per-record number says the opposite: HOLTrace
  checks 2.38× more inferences per second.
- What survives a fair comparison is a real but modest **end-to-end verification-time win of 1.34×**
  plus 4.75× smaller input and 2.30× lower RSS, on one theorem, in-sample, with unequal evidence
  boundaries, and **excluding production cost** (HOLTrace needed 355 MB recorded then pruned; Tekmerion
  exports its reduced object directly).
- What does **not** survive: any claim that Tekmerion's checker is intrinsically faster, and any
  head-to-head claim that does not charge Tekmerion for its 534 imports.

**The decisive next measurement is KF.01c-C:** charge both systems for the *same* evidence — either
export Tekmerion's object with its import closure expanded (no store), or replay the store closure and
add its cost, and compare that against the pruned trace. Until then, "18.35× faster" is superseded and
"1.34× faster on unequal evidence" is the claim of record.

## 5. Orchestrator re-verification

```
tools/cap.sh --timeout 600 8G -- sh -c 'exec .bench/kf01b/holtrace-20261122/holtrace-verify < .bench/kf01c/neg-pruned-c.50'
→ verified 25654077 bytes, 3601784 lines, 21554 types, 1834920 terms, 872821 infs, 872487 thms, 24 typedefs
→ cap.sh: group=1564581 rc=0 sampled_group_peak_rss_kb=41712 max_process_vmhwm_kb=46416   RC=0
sha256sum neg-pruned-c.50 neg-pruned-py.50 → both b0237af36bcbb13c7917023e94e65e2312b109d16e9bdab97e112c7e08005ce5
grep -n '^/' neg-pruned-c.50 → 3601784:/!BIGNUM_NEG_P25519_CORRECT   (exactly one)
```

## 6. Limits

- One theorem (`BIGNUM_NEG_P25519_CORRECT`), one family, in-sample.
- The full-trace wall figure is integer-second precision from KF.01b; the 18.35× as-exported ratio is
  therefore ~12–15× in truth, not exactly 13.7×. The pruned-trace numbers are ms-precision.
- The Python reader/pruner ran on CPython 3.14.10, not the vendor's PyPy 3.11, so those timings are not
  comparable to the vendor's published figures. Bytes and hashes are interpreter-independent.
- Tekmerion's "273,250 reachable nodes are the minimal closure" is **reported by its checker**, not
  independently re-derived here.
- Imported-theorem preparation and store construction are **not** in the 218 ms and are not charged.
