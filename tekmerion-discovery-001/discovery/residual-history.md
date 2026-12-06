# Residual history — XCII.175 onward

Each row is a state the tree actually reached. The **artifact** is the emitted
`madd` tactic (SHA-256 prefix, bytes); the **snapshot** is the kernel residual
(`snapshot_sha256` prefix, bytes); the **subgoals** count is the residual size
reported by the sealed capture. "no capture" means the change was Rust-level and
did not run the kernel, so the previous capture stands.

| stage | change | artifact | snapshot | subgoals | source |
|---|---|---|---|---|---|
| XCII.175 | remainder discovered from the decoded chain; obstruction for the split; emitter reads the module | `2044bbc1…`, 396509 B | `e79ec552…` | **4** | `research/receipts/xcii175-discovered-remainder.md:3-16` |
| XCII.176 | symbolic weights: all five relations derived | `2044bbc1…` (unchanged) | `e79ec552…` | **4** | `research/receipts/xcii178-apply-decomposition.md:10-13` |
| XCII.177 | basis justification (same artifact) | `2044bbc1…` (unchanged) | `e79ec552…` | **4** | `research/receipts/xcii178-apply-decomposition.md:10-13` |
| XCII.178 | the emitted exit consumes the derived decomposition | `03c98200…`, 397090 B | `c2865cfa…`, 25975 B | **5** | `research/receipts/xcii178-apply-decomposition.md:3-8`, `:84-90` |
| XCII.179 | monomial keys, exponential ghost, difference frame; discovery returns `Candidate` (probe only, emitter unchanged) | `03c98200…` (unchanged) | `c2865cfa…` (unchanged) | **5** | `research/receipts/xcii179-monomials-W.md:14-18`, `:178-190` |
| XCII.180 | exit consumes `I = Z + W*C − S`; four obligations emitted, **two accepted** (init, back edge), two open | `497a24ca…`, 398626 B | `ce619266…`, 30435 B | **7** | `research/receipts/xcii180-wired-invariant.md:11-19`, `:134-165` |
| XCII.181 | exactness and exit conservation discharged; **all four** exit obligations accepted | `7777d136…`, 398833 B | `c2865cfa…`, 25975 B | **5** | `research/receipts/xcii181-exit-transport.md:8-13` |
| XCII.185 | premise labels + guarded zero-trip attempt; snapshot byte-identical, count did not move | `45a33956…`, 400537 B | `c2865cfa…`, 25975 B | **5** | `research/receipts/xcii185-inner-premises.md:3-7`, `:76-97` |

## Reading the sequence

- The residual count is **not monotone**: it goes `4 → 5 → 7 → 5 → 5`. The rise to
  7 at XCII.180 is the two *newly stated* exit obligations (exactness and exit
  conservation) appearing as real subgoals; XCII.181 then closes both, and the
  exit branch contributes **zero** residual. The count returning to 5 is the
  pre-existing inner-loop residual, not a regression.
- The snapshot `c2865cfa…` is the same at XCII.178/179, XCII.181 and XCII.185.
  XCII.185 changed the artifact (labels, premise list, zero-trip `TRY`) but the
  kernel state was byte-identical, so the zero-trip attempt did not attach.
- The five remaining goals are listed in `discovery/final-proof.md`.

## Stages with no capture

XCII.182, XCII.183, XCII.184, XCII.186, XCII.187 and XCII.188
did not run the sealed capture (their receipts say so). The capture quoted in
`results/capture.json` is XCII.185's, which is byte-identical to XCII.181's
residual. The ablation (XCII.187) is Rust-level and produces no kernel state.
