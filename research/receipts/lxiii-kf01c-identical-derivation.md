# LXIII — KF.01c-C: the same derivation, both checkers. Tekmerion is 4.60× slower.

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `3d3f954` + this change. Work under `.bench/kf01c/import/` (git-ignored).
- **Why:** every earlier checker comparison compared **different evidence**. Tekmerion replayed 273,250
  nodes plus 534 trusted imports; HOLTrace replayed an 872,821-inference trace that re-derives its
  library. A self-contained Tekmerion export was measured and is unaffordable (LXII). So the two systems
  were made to consume the **identical** inference graph.
- **Result:** on identical evidence, HOLTrace's C reader is **4.60× faster in wall clock, 3.05× leaner in
  RSS and 4.62× faster per record**. This is the first defensible head-to-head, and Tekmerion loses it.

## 1. The front-end

New tracked binary `src/bin/holtrace_import.rs` (auto-discovered, no manifest change):

```
holtrace_import scan    <trace.50>
holtrace_import convert <trace.50> --theorem <NAME> --raw <out.raw> [--json <out.json>]
```

It maps HOLTrace's record tags (`R V E F B U P Z T S X C A D`) onto the native checker's rules
(`Refl Trans MkComb Abs Beta Assume EqMp DeductAntisym InstType Inst Axiom Definition
TypeDefAbs TypeDefRep`) and writes the checker's own `HLRAW1` stream, so `finalize`/`validate` run
unchanged.

### Parser acceptance gate

`holtrace_import scan` on `.bench/kf01c/neg-pruned-c.50` reproduces the vendor C verifier **exactly**:

| reader | types | terms | infs | thms | typedefs |
|---|---:|---:|---:|---:|---:|
| `holtrace-verify` (vendor, C) | 21,554 | 1,834,920 | 872,821 | 872,487 | 24 |
| `holtrace_import scan` (ours) | **21,554** | **1,834,920** | **872,821** | **872,487** | **24** |

Rule histogram: `A 24, B 25,529, C 670, D 22, E 169,657, F 44,979, P 225,329, R 31,909, S 210,876,
T 6,814, U 4,703, V 52,331, X 3, Z 99,975` — sums to 872,821.

### The conversion is semantically correct

`finalize` derived `statement_digest = e4d125f1…8fd0d1b`, **exactly** the digest Tekmerion's own
recording produced for this theorem (`.bench/kf00/objects/arm_neg_p25519.final.json`). The converter
reconstructs the same theorem from the competitor's records. `statement_id` and `theory_digest` differ,
as they must: the theory environment is the one the derivation itself establishes.

## 2. Three defects found in the shipped checker — and fixed

The conversion succeeded but the shipped `validate` **refused** it, at node 6601, with
`malformed: mk_comb: types do not agree`. Investigation found three independent defects in the
type-definition replay path. That path was **dead code in practice**: every previously exported object
has `"type_definitions":[]`, because typedef nodes live in the library and were supplied by imports. The
only unit test (`g1_4_type_definition_requires_registry`) exercised `TypeDefAbs` alone.

| # | defect | effect |
|---|---|---|
| 1 | `Rule::TypeDefRep` built `abs (rep r) = r` | HOL Light's second type-definition theorem is `P r = (rep (abs r) = r)`. `rep : aty → rty`, so `rep r` is ill-typed for **every** extension: the checker could not replay any object containing a type definition. |
| 2 | Freshness/authorisation applied to both halves | `new_basic_type_definition` is one kernel act recorded as two nodes under one `(type, abs, rep)` triple. The second half was always refused as a rebinding. |
| 3 | `finish_validation` required **both** halves among reachable nodes | `G1.4` completeness rule. A legitimately pruned dependency closure drops an unused half; three extensions here are rep-only (`condition`, `offset`, `regshift`). Each half is justified at its own node by the same closed existence witness, so requiring both was completeness, not soundness. **The witness identity itself is a soundness condition and is now enforced — see `lxv-type-extension-witness.md`.** |

Fixes in `src/tools/proof_object.rs`: correct application order in the rep branch; freshness and
authorisation on the first half only; completeness relaxed to "every half that appears is justified at
its own node" (an empty entry is impossible by construction). Two regression tests added —
`g1_4_type_definition_rep_half_replays` (asserts the exact conclusion shapes of both halves) and
`g1_4_type_definition_single_half_is_accepted` (each half alone is accepted; a different triple reusing
the type name is still refused as `TypeNotFresh`).

**Decision record for `G1.4`:** the "both halves present" requirement is withdrawn as a *refusal*
condition. The trusted base does not grow: each half is still checked against its own closed existence
witness, and the triple is still authorised and fresh exactly once.

Suite: **483 tests pass, 0 fail**; `cargo clippy --offline --all-targets -- -D warnings` clean.

## 3. The head-to-head on the identical derivation

Input: `.bench/kf01c/neg-pruned-c.50`, 872,821 inferences, pruned by HOLTrace's own tool and accepted by
three independent readers (LXI).

| stage | measured |
|---|---:|
| convert `.50` → `HLRAW1` | 4,745 ms, 195,704 KiB, raw 7,964,733,496 B |
| finalize → `.hlpo` | 104,751 ms, 121,084 KiB, object **20,484,604 B**, **imports 0** |
| reachable nodes | **869,725** (3,096 raw nodes unreachable) |
| axioms | 3 (`8b87f0cf`, `397b0b82`, `3af16d5f`) |
| type extensions | 22 reachable triples |

Replay, shipped checker, `--replay frontier --budget 50000000`, three runs:

| run | wall | peak RSS | peak live nodes | result |
|---|---:|---:|---:|---|
| 1 | 1,343 ms | 141,364 KiB | 3,343 | VALIDATED |
| 2 | 1,369 ms | 141,388 KiB | 3,343 | VALIDATED |
| 3 | 1,343 ms | 141,496 KiB | 3,343 | VALIDATED |

### The comparison

| metric | HOLTrace C reader | Tekmerion native | ratio (HOLTrace : Tekmerion) |
|---|---:|---:|---:|
| records checked | 872,821 inferences | 869,725 reachable nodes | 1.004 |
| replay wall (median of 3) | **292 ms** | **1,343 ms** | **4.60× faster** |
| peak RSS | 46,404 KiB | 141,364 KiB | **3.05× leaner** |
| records / second | 2,989,113 | 647,600 | **4.62× faster** |
| input bytes | 25,654,077 (`.50`) | 20,484,604 (`.hlpo`) | 0.80× (Tekmerion smaller) |
| bytes / record | 29.39 | 23.55 | 0.80× |
| imports charged | 0 | 0 | equal |
| preparation | prune 1,833 ms (from a 355 MB trace) | convert 4.7 s + finalize 105 s | not comparable |

## 4. What this settles, and what it does not

**Settled:**

- The **18.35×** as-exported claim is dead: it compared 355 MB of session evidence against a 5.4 MB
  object carrying 534 uncharged imports.
- The **1.34×** pruned-closure claim is dead: it rested on the same uncharged imports. With both systems
  charged the same evidence, the direction reverses.
- **On identical evidence Tekmerion's native checker is ~4.6× slower per record and ~3× heavier than
  HOLTrace's C reader.** That is a representation-and-machinery deficit of the checker, not of the
  arithmetic compiler. It is exactly the deficit KF.02/KF.03 (`canonical arenas`, `compact bytecode`)
  are meant to attack, and it is now measured rather than assumed.

**Not settled:**

- Generality: one theorem, one family, in-sample.
- The `.50` was produced by a recorder we do not control, then pruned. The 292 ms excludes the 1,833 ms
  prune and the 795 s recording; Tekmerion's 1,343 ms excludes 4.7 s + 105 s of preparation. Neither
  total is a like-for-like production cost.
- Rule granularity: the native checker *type-checks* every `MkComb`/`Abs` and re-derives every
  substitution, where the C reader may do less per record. Equal record counts are not equal work per
  record; this is a property of the checkers, not of the counting.
- Tekmerion checks **3 axioms and 341 reachable definitions** per object and requires that both halves of
  an extension it does see share one existence witness; it does **not** require both halves to be
  present (see §2). The trace is checked against the session, so the axiom/definition accounting remains
  unequal in a way this experiment does not quantify.
- `statement_digest` identity establishes that the *theorem* is the same. It does not establish that both
  checkers performed identical derivations — only that the recorded graphs are the same size and shape
  and both re-derive the same conclusion.

## 5. Commands (orchestrator's own verification, verbatim)

```
cargo build --offline --release
for i in 1 2 3; do
  ./tools/cap.sh --timeout 600 8G -- ./target/release/proof_object validate \
    --object .bench/kf01c/import/neg-from-trace.hlpo \
    --theory .bench/kf01c/import/neg-from-trace.theory \
    --store  .bench/kf01c/import/neg-from-trace.hlst \
    --expected .bench/kf01c/import/neg-from-trace.expected \
    --replay frontier --budget 50000000 --json /tmp/shipped_run$i.json
done
```

```
VALIDATED … "node_count":869725,"reachable":869725,"raw_nodes":872821,"imports":0,
"inference_total":872821,"peak_live_nodes":3343,"wall_ms":1343,"peak_rss_kb":141364,
"axioms":["8b87f0cf","397b0b82","3af16d5f"]
cap.sh: group=2044313 rc=0 sampled_group_peak_rss_kb=133412 max_process_vmhwm_kb=141364
(run 2: 1369 ms / 141388 KiB; run 3: 1343 ms / 141496 KiB; all rc 0)
```

```
./target/release/holtrace_import scan .bench/kf01c/neg-pruned-c.50
SCANNED {"bytes":25654077,"lines":3601784,"types":21554,"terms":1834920,"infs":872821,
"thms":872487,"typedefs":24,"named":1,"named_theorems":["BIGNUM_NEG_P25519_CORRECT"],…}
./.bench/kf01b/holtrace-20261122/holtrace-verify < .bench/kf01c/neg-pruned-c.50
verified 25654077 bytes, 3601784 lines, 21554 types, 1834920 terms, 872821 infs, 872487 thms, 24 typedefs
```

The 7.96 GB intermediate raw was deleted after measurement (regenerable in 4.7 s); the `.hlpo`, theory,
store and expected statement are kept.

## 6. Limits

- Distances: `wall_ms` is the checker process's own timer; `peak_rss_kb` is `/proc/self/status` `VmHWM`,
  cross-checked by `cap.sh`'s group sampler.
- The C reader's 292 ms is the median of 294/282/292 measured in LXI on the same file.
- Nothing here measures a second theorem, a second family, or a held-out instance.
