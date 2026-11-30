# Receipt — G2 prior-art search (the four named topics)

- **Date run:** 2026-11-30
- **Interface:** arXiv site search, `https://arxiv.org/search/?query=…&searchtype=all`
- **Type:** primary — the result pages were fetched in this session and the hit list below is
  copied from them.

## What this closes

TODO Part I **G2** asks for a prior-art search on four topics:

1. step-level proof construction for machine-code verification;
2. ARM↔x86 proof porting and transfer;
3. per-step residual scheduling in provers;
4. forecast-error-based trust.

## Queries and observed results

| # | Topic | Query (verbatim) | Results |
|---|---|---|---|
| 1 | step-level construction | `step-level proof construction machine code` | **3 hits**: `2610.40503` *Algebraic World Model* (Lean model synthesis, ARC games); `2610.09681` *CoCo-Prover* (per-goal selection and priced action purchase in Lean program verification); `2510.15981` *ProofFlow* (step-level autoformalisation of human proofs). None is step-level construction for **machine-code** verification in HOL Light. CoCo-Prover is the closest neighbour and confirms per-step scheduling is published. |
| 2 | ARM↔x86 transfer | `ARM x86 proof porting transfer verification` | **0 results** |
| 2b | ARM↔x86 transfer (retry) | `cross-architecture proof reuse` | **2 hits**: `2605.03042` *ARIS* (agent research harness — irrelevant); `2507.08581` *Heterogeneous Dynamic Logic* (proof reuse across *program logics/languages*, not across instruction sets). No hit on machine-code proof-term transport. |
| 3 | per-step residual scheduling | `per-step residual scheduling theorem prover` | **0 results** |
| 4 | forecast-error trust | `"forecast error" theorem proving trust` | **0 results** |
| 4b | forecast-error trust (retry) | `tactic prediction calibration error proof search` | **0 results** |

## What this establishes, and what it does not

- The closest published neighbour to the D4 / M-E residual signal is **CoCo-Prover**
  (`2610.09681`), which already selects open goals and prices actions on a per-step basis in
  Lean. `02-EXPERIMENTS.md` E4 and `04-NOVELTY-REGISTER.md` M-E must therefore not claim
  per-step scheduling or goal selection as new; the unclaimed part remains the **typed
  per-step residual vector (term size, carry-chain depth, open side conditions) used as an
  early cutoff with a reason**, on machine-code proofs.
- No prior art was found for **proof-term transport across instruction sets** (topic 2). That
  agrees with the register's M-D row, which was already `UNVERIFIED_COMBINATION` with a `[†]`
  marker; the search here was narrow (two queries) and the row keeps `[†]`.
- A zero-hit query is bounded by the query and the index: `searchtype=all` matches title,
  abstract, comments, journal reference and metadata, **not full text**. "Not found" is not
  "does not exist". Coverage is arXiv only; ITP/CPP/POPL/PLDI proceedings and technical reports
  off arXiv are not searched.

## Existing searches reused

Topics 3 and 4 are also covered by earlier receipts: `n-mechanism-search-log.md`
(conformal, GPU, proof repair, contamination, process-reward, dense-reward, typed-holes,
cross-ISA, LRAT) and `forecast-prior-art.md` (3D-Prover `2410.11133` predicts a tactic's
effect, success likelihood and execution time). Those establish that post-tactic-state
prediction is published, which is why G3 narrows the hypothesis rather than claiming it.

## Quoted hit (topic 1, closest neighbour)

> CoCo-Prover … at each step, it answers two questions: which open goals to select, and which
> actions to purchase on these goals.

— `arXiv:2610.09681` abstract, fetched 2026-11-30.
