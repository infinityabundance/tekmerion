# XCII.61 — pre-registration: proof-DAG provenance classifier

- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base `6eb55c8`.
- **Status:** binding rule, written **before** any measurement in this task.
- **Instrument:** the content-addressed proof-DAG exporter of XCII.29
  (`src/tools/proof_dag.rs`, `tools/export_proof_dag.sh`), reused unchanged.
- **Feeds:** TODO T6.2.1 (pre-registration), T6.2.2 (implementation), and the
  tooling half of T6.2.3 (calibration). It does **not** run the full sweep and
  does **not** reclassify the ledger.

Every number in this document is derived from a file, a command output, or a
cited receipt. Nothing here is hand-typed. The class of any task is decided by
`classify(multiset_overlap, internal_nodes)`; it is never assigned by hand.

## 1. Primary metric

The primary metric is the **multiset overlap of root-reachable node content
hashes**, computed on the generated-vs-human main-tactic DAGs of the same
theorem, with library imports as leaves and the preamble excluded.

- Scope and canonicalisation are exactly XCII.29's: `proof_record_begin ()`
  immediately before `let <theorem> =`, `proof_export` immediately after; the
  generated answer is hoisted into a top-level `emitted_tactic` binding before
  the begin mark, so its eager preamble is an `IMPORT` leaf; free term
  variables are renamed to first-occurrence index (`CanonMode::FreeRenamed`,
  the XCII.29 primary mode, `PROOF_DAG_CANON=free`).
- Node identity is XCII.29's `local(n)`/`id(n)` scheme (`HLNODE1`/`HLDAGN1`),
  with `IMPORT` (rule 14) leaves identified by canonical sequent.
- The overlaps are computed by `merge_files`/`SetStats`:
  - `set_overlap`  = `SetStats::overlap()`  = `|gen ∩ human| / |gen|` over distinct internal identities;
  - `multiset_overlap` = `SetStats::multiset_overlap()` = `Σ min(count_gen, count_human) / Σ count_gen` over inference instances;
  - `jaccard` = `SetStats::jaccard()` = `|gen ∩ human| / |gen ∪ human|`.

`set_overlap`, `multiset_overlap` and `jaccard` are all reported, but a task is
classified **on `multiset_overlap` only**.

## 2. Bands (binding, provisional edges)

Let `m = multiset_overlap` and `n = generated root-reachable internal nodes`
(the exporter's generated `internal_total`, imports excluded), and
`SMALL_N` as fixed in §4.

| condition | class |
|---|---|
| `m >= 0.98` and `n >  SMALL_N` | **ported** |
| `m >= 0.98` and `n <= SMALL_N` | **convergent** |
| `0.5 <= m < 0.98` | **paraphrase** |
| `m < 0.5` | **structural** |

Edges are inclusive: `0.98` and `0.5` fall in the higher band. These band
edges are **provisional**: they are stated now so the calibration cannot move
them after the fact, and they may be revised only by a later receipt that
states the numeric argument. The class is decided by measurement, never by hand.

## 3. `convergent`

`convergent` requires `m >= 0.98` **and** `n <= SMALL_N`. The intended second
condition — that every non-leaf node is a node of the cited theorem's own
derivation, or an instantiation recorded as such — **cannot be checked
mechanically with the current exporter**. The exporter emits, per side, only a
sorted `(content identity, multiplicity)` index plus a DAG digest; it does not
record which nodes are instantiations of a cited theorem, and it does not expose
a per-node map to an outside derivation. The comparison available is
generated-vs-human for the *same* task, not generated-vs-the-cited-theorem.

**Fallback (written justification):** because the second condition is not
mechanically available, `convergent` is provisionally decided by the size
condition alone (`m >= 0.98` and `n <= SMALL_N`). A later exporter that records
instantiation provenance can add the second condition without changing the
bands.

**Accounting rule:** `convergent` counts as **structural with a note**. The
record carries the node count `n` and the overlap `m`. A `convergent` row is
never reported as `ported`, and never as an independent `structural` result
without the note.

## 4. `SMALL_N`

**`SMALL_N = 1_000_000` generated root-reachable internal nodes** (`internal_total`,
imports excluded).

Numeric justification, from what is already measured and already recorded:

1. **Every DAG measured at XCII.29 exceeds 5.9 M internal nodes.** The smallest
   side measured is `arm.bignum_sqr_4_8` human at 5,942,682 internal nodes; the
   smallest measured *port* is `arm.bignum_sqr_p256k1_alt` generated at
   7,723,607. `SMALL_N = 1 M` sits ≥ 5.9× below the smallest DAG ever measured,
   so it cannot reclassify any port already measured in XCII.29 (they must come
   out `ported`).
2. **The forced small proofs are small in text.** The token classifier's
   smallest forced / formulaic closes are, by body token count from
   `research/receipts/xcii22-provenance-audit.json`: `arm.word_popcount` 19,
   `x86.word_bytereverse` 45, `arm.bignum_tolebytes_4` 52, `x86.bignum_pow2`
   (see audit), `arm.bignum_pow2` 364; the largest task called "small" in the
   brief, `arm.bignum_madd`, is 2,348 body tokens. For comparison the 15 DAG
   measurements span 356–1,496 body tokens.
3. **Inference density bounds the DAG size of a small proof.** Over the 15
   XCII.29 tasks, `generated internal_total / body_tokens` ranges from 5,619.7
   (`arm.bignum_mul_4_8`) to 92,715.3 (`arm.bignum_montmul_p384_alt`). At the
   low-density end a 52-token proof is ~0.29 M nodes and a 364-token proof is
   ~2.0 M nodes; at the high end these are 4.8 M and 33.7 M. A 1 M boundary is
   therefore inside the plausible range for the *smallest* forced proofs and
   below the measured ports; whether it actually separates them is the
   calibration's empirical question.

`SMALL_N` is **provisional** and may be revised only with a written calibration
argument (a later receipt). If the calibration data contradict it, the
contradiction is reported and a revised value is proposed with its own numeric
argument — the value is **not** silently changed.

## 5. What is not claimed here

- The full sweep is not run; only the calibration tasks in the accompanying
  receipt are measured.
- The ledger (`research/axis-a/`, `coverage.csv`) is not reclassified.
- No task is called `convergent` on a hand judgement; the second condition of
  §3 is explicitly deferred, and the size fallback is stated.

## 8. Status (4 December, after the review correction)

T6.2 was **demoted to diagnostic** after this pre-registration was written: DAG overlap
cannot establish origin, convergence is a counterexample, and no acceptance depends on it.
This document is retained as the pre-registered rule for the diagnostic label. `SMALL_N =
1_000_000` is deliberately conservative: with the DAGs measured so far (millions of
root-reachable nodes) **no task can be classified `convergent`** until a calibration is
written. The classifier in §4 was not implemented in this task; T6.2.3 is open and
diagnostic. The authoritative provenance evidence is the `construction` column (XCII.66,
201 `generated` / 48 `transplanted` / 0 `unrecorded`) and the frozen-transfer evaluation
(T6.7.3).
