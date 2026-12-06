# XCII.182–191 — the T11.40 intake, executed

Session date: 2026-12-06. Branch `staging`. Every item in `TODO.md` T11.40 was filed before
work began, and each cycle is a separate, verified delegation.

## What changed, by cycle

| Receipt | Scope | Key result |
|---|---|---|
| `xcii182-observation-identity.md` | T11.40.1–.3, T11.35.1–.4 | Five identities; obligation identity by construction; alpha-renaming invariant; `ExactResidual` over `ExactInt`/`BasePoly`; `--role` removed from the CLI. |
| `xcii183-solver-completeness.md` | T11.40.4 | Greedy + Bareiss fraction-free solver; `SolveStatus`/`SolvePath`; `ObstructionCertificate`; the `M=[[2,1],[1,0]]`, `q=(1,1)` counterexample now solves to `λ=(1,−1)`. |
| `xcii184-representation.md` | T11.40.5–.6 | `DerivationRecord` checks the relabelling from decoded originals (all three checks `Ok` on the real `madd` slice); four typed constructors; domain-partition discovery. |
| `xcii185-inner-premises.md` | T11.40.7, T11.40.8 (attempt) | Premises labelled and exposed; `FAIL_TAC` removed; `--list-goals`; **negative**: capture unchanged at 5 subgoals. |
| `xcii186-resource-cost.md` | T11.40.11, T11.40.14 | `tools/mem_guard.sh` (allow/refuse/warn, 4/4 tests); `CostModel` with explicit integer weights. |
| `xcii187-ablation.md` | T11.40.9.3, T11.40.10.1 | Equal-budget 2×2: A0 `Obstruction`, A1 `Unsupported`, A2 `Obstruction`, A3 `Candidate{ResidualMonomial}`; one-ghost-per-index plan. |
| `xcii188-literature-positioning.md` | T11.40.12, T11.40.13, T11.40.1.1 | 8-entry register with explicit provenance; capability matrix; five separate scoreboards; manifest-completeness sentence in `CLAIMS.md`. |
| `xcii189-discovery-artefact.md` | T11.40.9.1/.2/.6, T11.40.10.3 | `tekmerion-discovery-001/` (19 manifested artefacts) + `reproduce.sh`; sealing protocol; contamination note. |
| `xcii190-nonoverlap.md` | T11.40.6.2 limit, T11.40.9.4 | Non-overlap derived from the decoded store (refuses a non-counter index, foreign base, zero stride); three-class protocol with add-class honesty. |

## Verified by the orchestrator (not taken from a subagent report)

- `cargo test --offline` (cap 12 G): every test binary `0 failed`; `cap.sh` rc=0.
- `xcii182` 5, `xcii183` 6, `xcii184` 8, `xcii187` 6, `xcii190` 6 — all re-run here.
- Sealed `madd` capture re-run here: artifact `45a33956…` (400537 B), `Residual` at **5
  subgoals**, snapshot `c2865cfa…` (25975 B), rc=20 — identical to XCII.185.
- Six regression anchors re-emitted here (`--mode answer`, no HOL) and byte-identical:
  `fec6d538…` arm add (376129), `74f29f03…` arm sub (376644), `04a6a56e…` x86 add (372319),
  `674d3ed9…` x86 sub (376452), `9e5fe2d5…` x86 win add (373177), `035e1634…` x86 win sub (377206).
- `tekmerion-discovery-001/reproduce.sh --skip-hol` → `reproduce: OK`; manifest re-verifies
  (19 artefacts) and fails on a tampered copy.

## What did not change

- Coverage stays **253 / 898**; `bignum_madd` (ARM and x86) stays `superseded`; no evaluator was
  run (the capture is not `Closed`).
- The five inner `madd` goals are open. The zero-trip `TRY` reverted; goals 1–3 were stopped rather
  than given guessed witnesses, because `A`, `C`, `Zi` and the pre-state `s` must come from the
  simulation and the renderer does not expose the decoded body goal in Rust.
- No new library lemma was added (T11.40.15.2).

## Honest limits recorded

- `ProvenInconsistent` in the ablation's A0/A2 is a genuine span certificate (a target monomial
  occurs in no column). It means *not representable in that basis*, not that the invariant is
  absent.
- Only unit separating functionals are constructed; an inconsistent system for a non-unit reason
  is `SearchExhausted`, never falsely `ProvenInconsistent`.
- The non-overlap derivation still requires the decoded `OuterIndexRelation` and a
  `StoreAddress`; it is not yet consumed by `emit`.
- The literature register marks six of eight citations `verified: no` (as cited in the 6 December
  review); only Flatt et al. 2022 and Humenberger–Jaroschek–Kovács 2017 were checked here.
- The three-class experiment has a protocol and an honest add-class statement; classes (ii) and
  (iii) are `not run`.

## Next, in order

1. Close the five inner `madd` goals (T11.40.8): expose the decoded body goal to the renderer so the
   simulation can supply the witnesses; then the evaluator, then an independent admission.
2. x86 `madd` (T11.40.8.7).
3. Sealed pilot before the first non-`madd` family (T11.40.9.2).
