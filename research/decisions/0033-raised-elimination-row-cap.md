# 0033 — Raised bounded elimination-row cap (`fwd_elim_max_added` 32 → 64)

- **Status:** Accepted (bounded internal cap adjustment; no new trusted path,
  no new axiom, no verdict-path change)
- **Date:** 2026-12-22
- **Author:** T11.135.1 continuation subagent under the orchestrator brief
- **Decision record:** `research/decisions/0033-raised-elimination-row-cap.md`
- **Related:**
  - `research/receipts/t11_135_1-branch33-analysis.md` (§3 and §5)
  - `research/receipts/t11_135_1-branch33-fix.md` (implementation,
    selftest and development rerun)
  - `tools/bridge_fwd_mont.ml` (`fwd_elim_max_added`,
    `fwd_eliminate_binary_rows`)

## Context

The development `tomont_p384` capture on branch 33 refused at
`FWD_SPLIT_LIMIT: refusing to split 5 residual binary atoms (limit 4)`.
The committed offline joint analysis of the branch-33 dump
(`research/receipts/t11_135_1-measurements/branch33_dump.txt`, sha256
`e757bc418ea2c5ba46608daa242161748eb39d001cb6a24dc0cffb8c768ab8f0`)
showed that at the refusal state the deterministic left-nullspace basis of
`fwd_eliminate_binary_rows` has dimension 30, of which only 5 combinations are
genuinely new rows (the remaining 25 are duplicate/proportional or zero).
Earlier in the same branch `solve_residual` had already added 28 elimination
rows, leaving a remaining bounded budget of `32 - 28 = 4`.

Two bounded issues combined:

1. `fwd_eliminate_binary_rows` rejected the whole call with `("cap_added",
   [])` as soon as the raw basis length exceeded `max_added`, before the
   existing proportional/duplicate filtering could select the 5 genuinely new
   primitive rows.
2. Even with filtered admission, the total branch cap 32 could not accommodate
   the 28 already-added rows plus the 5 new rows (`28 + 5 = 33 > 32`).

This was a cap/basis-filter interaction, not a rank, nullity or select-order
failure: the offline analysis met the diagnostic criterion (0 bad binary atoms
and constant divisible in every active select-flag split case), and full
modular closure remains open as recorded in the branch-33 analysis.

## Decision

1. **Filtered bounded admission.** `fwd_eliminate_binary_rows` now iterates the
   deterministic nullspace basis in order, applies the existing exact
   combination/replay/normalization/proportional-duplicate filtering, and
   admits genuinely new primitive rows only while the remaining bounded budget
   (`max_added`) permits. A raw basis larger than the remaining budget no
   longer discards the whole call. Every admitted row still replays through the
   same kernel proof path; a replay/normalization/column failure still fails
   closed as `refused_*` with no rows. If the budget admits none, the status is
   `cap_added` with no rows; otherwise the admitted rows are returned with
   `added` and never exceed `max_added`.
2. **Raise `fwd_elim_max_added` from 32 to 64.** The live branch needs
   `28 + 5 = 33` rows and 64 leaves bounded headroom for a single branch's
   iterative elimination rounds without removing any dimension ceiling.
   All other caps are unchanged and fail closed:
   `fwd_split_limit = 4`, `fwd_elim_max_columns = 24`,
   `fwd_elim_max_rows = 128`, `fwd_elim_max_total_rows = 4096`,
   `fwd_elim_max_rounds = 6`.
3. **No special cases.** The change inspects no target, modulus, literal or
   atom name, adds no axiom or new trusted verdict path, and is deterministic
   (basis order, filtering order and admitted prefix are unchanged from the
   existing deterministic construction). Repeated rounds may add rows up to
   the bounded caps; a branch that still cannot progress retains the
   fail-closed `FWD_SPLIT_LIMIT` refusal.

## Consequences

- Bounded by `fwd_elim_max_added = 64` per branch (and `fwd_elim_max_rounds =
  6` rounds), in addition to the unchanged column/row/total-row caps.
- Receipt `research/receipts/t11_135_1-branch33-fix.md` records the actual
  selftest checks and the development `tomont_p384` rerun outcome. No kernel
  verdict or mathematical criterion is claimed by this decision record itself.
- No `.py` file, protected path, answer text, or
  `research/axis-a/proof-consultations.jsonl` is touched.
