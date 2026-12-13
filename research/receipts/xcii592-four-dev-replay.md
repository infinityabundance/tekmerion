# XCII.592 — dependency-closed replay of the four XCII.591 development-exposed closes

- Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `d4e7e34`
  (not switched; no commit, no push).
- Exposure: all four targets are **development-exposed**
  (`research/axis-a/disclosed-development-allowlist.json`). This is not a sealed
  evaluation and makes no sealed claim.
- Ledger: `research/receipts/xcii25-dependency-closed-replay.json`,
  `rows 261 -> 265`, new top-level key `xcii592_extension`. Before
  `fd28ace4…` → after `353b0c59…`; every pre-existing row is byte-identical.

## Question

Do the four XCII.591 checked, development-exposed answers — `x86.bignum_demont_sm2`,
`x86.bignum_mod_sm2_4`, `arm.bignum_optneg_sm2`, `x86.bignum_optneg_p25519` — each
returned `OK` by the unmodified official evaluator (XCII.592), also close in the
genuine stamped s2n-bignum session?

## Method

`.bench/xcii592/gen_x592.py` (a copy-adaptation of XCII.584's `gen_x584.py`,
following `gen_x569.py`/`gen_x565.py`/`gen_x245.py`) inserts each adjudicated
answer **verbatim** as the binding `x592_tac`; the located `_CORRECT` statement is
kept from the defining upstream file and cross-checked to the benchmark
`problems.json` query (equal modulo whitespace/backticks); the shared XCII.34
harness links the genuine inlined `X25` prelude/defs; the cheated `ml_files`
corpus is never loaded. The generator refuses unless `sha256(answer)` and the
length match.

Each task ran as its own chunk, one HOL process at a time, under
`run_chunk.sh <chunk> <arch> 3600 <module>` (compile/link/run wrapped in
`tools/cap.sh 12G`). Per-target receipts:
`xcii592-{demont-sm2,mod-sm2-4,optneg-sm2,optneg-p25519}-replay.md`.

## Result — all four dependency-closed

| task | chunk | PASS | nhyps | nfrees | registry | axioms | wall (s) | cap peak (KB) |
|---|---|---|---:|---:|---:|---:|---:|---:|
| `x86.bignum_demont_sm2` | `x592demontsm2` | `1,2,3` | 0 | 0 | 3 | 3 | 1.781029 | 312996 |
| `x86.bignum_mod_sm2_4` | `x592modsm24` | `1,2,3` | 0 | 0 | 3 | 3 | 0.496015 | 306644 |
| `arm.bignum_optneg_sm2` | `x592optnegsm2` | `1,2,3` | 0 | 0 | 3 | 3 | 0.384029 | 174912 |
| `x86.bignum_optneg_p25519` | `x592optnegp25519` | `1,2,3` | 0 | 0 | 3 | 3 | 0.582837 | 305776 |

Task-local wall and the cap line are derived from the run files by
`.bench/xcii592/append_replay.py` (no hand-typed numbers). The identity audit
`tools/current_evidence.py` folds the four base rows and reports
`BASE_ROWS 265 / EVENTS_APPLIED 151 / REJECTIONS 0 / ACCEPTED_TASKS 265 /
RESOLVED_IDENTITIES 265 / MISSING 0`.
