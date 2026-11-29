# LVII — KF.01b: an independent checker accepted a Tekmerion derivation

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `e663607`; tree clean. Work under `.bench/kf01b/`.
- **Result:** a **complete HOLTrace `.50` trace** of the `BIGNUM_NEG_P25519_CORRECT` derivation was
  recorded and **accepted by all three readers** — the stock C verifier, the stock Python verifier, and
  `holtrace_restore` in a same-library HOL Light session. This is the first independent acceptance of a
  Tekmerion derivation. It comes with four caveats, stated below, which scope the claim.

## 1. The artefact

```
.bench/kf01b/trace/neg-full.50
355,122,650 B   48,047,899 lines   11,906,347 inferences/theorems
sha256 e7ed125f4f0a380d7f9f10cfbed760a04bd299aaf6a94c783e934e2ff157d5c7
first line: HOLTrace 1
```

Recording: 795 s, peak group RSS 6.20 GB, under `tools/cap.sh 20G`; no cap trip.

## 2. The readers

| reader | verdict | wall | peak RSS | evidence |
|---|---|---:|---:|---|
| `holtrace-verify` (C, stock) | **accept** | 4 s | 2.35 GB | `verified 355122650 bytes … 11906347 infs, 11906347 thms, 28 typedefs` |
| `holtrace-verify-simple` (Python, stock) | **accept** | 1,536 s | 5.29 GB | identical counts |
| `holtrace_restore` (HOL Light kernel) | **accept** | 860 s | 5.10 GB | `axioms: 3 = matching 3`; `typedefs: 28 = matching 28`; `constants: 1044 = matching 1044`; `inferences: 11906347` |

`holtrace_restore_name2thm "BIGNUM_NEG_P25519_CORRECT"` returns the statement
`|- forall z x n pc. nonoverlapping (word pc,80) (z,8*4) ==> ensures arm (...) (...)`, and the session's
own `STATEMENT_OK … aconv=1 hyps=0 axioms=3` is at
`.bench/p0a/work/arm_neg_p25519.correct`. The theorem names and statements agree.

## 3. Comparison — same theorem, artefacts of different scope

| metric | HOLTrace | Tekmerion native (KF.00) |
|---|---:|---:|
| artefact | 355,122,650 B | **5,401,044 B** (65.7× smaller) |
| check | C 4 s (2.35 GB) | **0.218 s** (20.1 MB), 1,645 live nodes |
| check (kernel path) | 860 s | 0.218 s |
| check (Python path) | 1,536 s | 0.218 s |
| derivations checked | 11,906,347 inferences (session-wide) | 273,250 reachable nodes (task) |

The C verifier is the fair peer for check time: **4 s vs 0.218 s ≈ 18×**, with ~117× less memory on the
Tekmerion side. But the artefacts encode different amounts: the trace carries the whole session
(11.9 M inferences), the `.hlpo` the task derivation (273 k reachable nodes). **This is not a
same-derivation comparison**, and the ratio is not a general checker benchmark.

## 4. Caveats (these scope the acceptance; they do not void it)

1. **Source-level pause over an unused lemma.** The stock writer stalls deterministically at 91.2 M
   dedup calls; recording was paused over `ADPR_ADD_FOLD` only. Verified by the orchestrator:
   `grep -c ADPR_ADD_FOLD` in the `neg` proof is **0**, so the lemma is not part of this derivation. Had
   the task referenced it, the readers would reject the trace. The writer patch
   (`holtrace_pause`/`holtrace_resume`) is in the scratch clone only.
2. **`hashtt`-transformed script.** The clone needs the 3-argument `Const/Comb/Tyapp/Abs/Var` form; the
   script is the transformed copy (same 4,035 lines; only those constructors differ). The split input
   files are byte-identical to their sources.
3. **Two measurement-only functions are stubbed** (`inference_count`, `axiom_registry`). The proof is
   unchanged; those names exist only in Tekmerion's uncommitted `fusion.ml` diff.
4. **Record counts are not inference counts.** 11.9 M is the writer's record count after structural
   dedup and the pause; it must not be compared with the session's 67.7 M `inference_count`.

## 5. What this establishes, and what it does not

**Establishes:** an independent implementation — HOLTrace's C reader and a second Python reader — and
HOL Light's kernel accepted a derivation of our theorem, with axioms, typedefs and constants matching
the session. The acceptance is real and reproducible.

**Does not establish:** a same-derivation head-to-head (the two artefacts differ), a general checker
ranking, or anything about soundness of Tekmerion's native checker. It also does not yet cover `add` or
`sub`, and the trace is pruned at the source over one unused lemma.

**Previously established, still true:** lrat-trim independently verified a Tekmerion LRAT certificate
(`s VERIFIED`, 1,149 clauses) — a SAT-certificate check, not a HOL check.

## 6. Verification performed by the orchestrator

```
ls -l trace/neg-full.50            -> 355,122,650 B
sha256sum                          -> e7ed125f…7d5c7
head -c 12 | od -c                 -> "HOLTrace 1\n"
holtrace-verify < neg-full.50      -> verified … 11906347 infs, 11906347 thms, 28 typedefs
grep -c ADPR_ADD_FOLD <neg proof>  -> 0
restore-full.out                   -> axioms 3 = matching 3; typedefs 28 = matching 28; constants 1044 = matching 1044
git status --short                 -> empty
```

## 7. Next

1. Record the same trace for `add` and `sub` (same method; each ~800 s plus verification).
2. Report the writer stall upstream (91.2 M dedup calls, 73 B/s) — the pause is a workaround, not a fix.
3. A true same-derivation comparison still needs a validated `.hlpo → .50` converter, or a `.50` reader
   in the Tekmerion checker; that is a separate task (`KF.01c`).
