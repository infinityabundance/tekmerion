# XCII.51 — Independent re-verification, ledger landing and replay of the optsub/optneg closes

## 1. Revision, rules and resources

- Repo `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `090a5b2`
  (`git --no-pager rev-parse HEAD` at start:
  `090a5b20a97a2f44f8fe7d41048ee61ee2db9a05`). Tree clean.
- `free -g` before the work: total 125, **available 72 GB** (≥ 3× the 12 G cap);
  `/mnt/1tb_kingston` 194 G free.
- Every build and evaluator run went through `tools/cap.sh 12G --`; `-j1`; one
  evaluation at a time. Fresh directories under `.bench/verify-xcii50/`; nothing
  under `.bench/` was committed; no `.o`.
- No statement, benchmark, setup, evaluator or object file was changed.

## 2. Phase 1 — independent re-verification of the four claimed acceptances

A clean rebuild (`cargo clean`; `cargo build --offline --bin emit --bin emit_x86`
under the cap) regenerated the answers in fresh directories
`.bench/verify-xcii50/wd_<TASK>/`, then ran the official evaluator once per task.
Each answer's SHA-256 equals the XCII.50 receipt's.

| task | `PROFILE` | judge | answer SHA-256 | `lcs_coverage` |
|---|---|---|---|---|
| `arm.bignum_optsub.BIGNUM_OPTSUB_CORRECT` | `PROFILE arm.bignum_optsub.BIGNUM_OPTSUB_CORRECT 0.876 OK` | `OK` | `544237c58fabbcb84331495f65102c6aef63f666a2002027d90ccc089b263bb4` | **0.783920** (`structural`) |
| `x86.bignum_optsub.BIGNUM_OPTSUB_CORRECT` | `PROFILE x86.bignum_optsub.BIGNUM_OPTSUB_CORRECT 1.240 OK` | `OK` | `73e802490925af7a6bbc0d20102a68e683ae4858b34ccaff181ee97546725006` | **0.768049** (`structural`) |
| `arm.bignum_optneg.BIGNUM_OPTNEG_CORRECT` | `PROFILE arm.bignum_optneg.BIGNUM_OPTNEG_CORRECT 0.704 OK` | `OK` | `7b6e99d9dc348afd11180644ede0146fb34d752d674507824a68c58068ff7cdb` | **0.878641** (`structural`, <0.88) |
| `x86.bignum_optneg.BIGNUM_OPTNEG_CORRECT` | `PROFILE x86.bignum_optneg.BIGNUM_OPTNEG_CORRECT 0.981 OK` | `OK` | `ff42729adf68d21e57a900ca333803fc4b851e52d0e1bd7fe73faa9d82ac788a` | **0.896552** (`mixed`, ≥0.88) |

Verbatim `cap.sh` summary lines (combine then run):

```
arm optsub combine: cap.sh: group=2814942 rc=0 sampled_group_peak_rss_kb=265448 max_process_vmhwm_kb=196660
arm optsub run:     cap.sh: group=2815107 rc=0 sampled_group_peak_rss_kb=883488 max_process_vmhwm_kb=812816
x86 optsub combine: cap.sh: group=2816763 rc=0 sampled_group_peak_rss_kb=328184 max_process_vmhwm_kb=183096
x86 optsub run:     cap.sh: group=2816932 rc=0 sampled_group_peak_rss_kb=942492 max_process_vmhwm_kb=867380
arm optneg combine: cap.sh: group=2819461 rc=0 sampled_group_peak_rss_kb=269776 max_process_vmhwm_kb=196504
arm optneg run:     cap.sh: group=2819625 rc=0 sampled_group_peak_rss_kb=835752 max_process_vmhwm_kb=807596
x86 optneg combine: cap.sh: group=2821172 rc=0 sampled_group_peak_rss_kb=312484 max_process_vmhwm_kb=183196
x86 optneg run:     cap.sh: group=2821327 rc=0 sampled_group_peak_rss_kb=939692 max_process_vmhwm_kb=877040
```

Token provenance recomputed with the `src/tools/provenance.rs` semantics
(`.bench/verify-xcii50/measure.py`):

| task | body | token_run | token_lcs | `lcs_coverage` | provenance |
|---|---:|---:|---:|---:|---|
| `arm.bignum_optsub` | 597 | 111 | 468 | **0.783920** | `structural` |
| `x86.bignum_optsub` | 651 | 111 | 500 | **0.768049** | `structural` |
| `arm.bignum_optneg` | 618 | 84 | 543 | **0.878641** | `structural` |
| `x86.bignum_optneg` | 638 | 88 | 572 | **0.896552** | `mixed` |

Both numbers the implementing agent reported were reproduced: ARM optneg
**0.878641** and x86 optneg **0.896552**. The x86 optneg answer is therefore
`mixed`, not `structural`.

Anti-cheat, all four answers: whole file `_CORE_CORRECT` **0**, `new_axiom`
**0**, `CHEAT_TAC` **1** (the inert preamble comment); applied body (from the
final `(fun g ->`) `CSAT_` **0**, `CHEAT_TAC` **0**.

**Phase-1 verdict: all four are `OK`.** No negative result.

## 3. Phase 2 — ledger and provenance labels

Verdict CSV `research/receipts/xcii50-official-eval-optsub.csv` records the four
`OK`s. `research/axis-a/coverage.csv` marks the four rows `official_accepted`,
`solver-free`, with provenance **as measured**: three `structural` (all answers
below 0.88) and one `mixed` (`x86.bignum_optneg`, 0.896552, in the 0.88–0.99
band). Nothing was rounded or exempted.

Aggregates regenerated from `coverage.csv` (`.bench/ledger-gen50/gen.py`):

```
rows 898 accepted 221 unsupported 677 failure 0
arm {'accepted': 104, 'official_failure': 0, 'unsupported': 359}
x86 {'accepted': 117, 'official_failure': 0, 'unsupported': 318}
optsub {'total': 2, 'accepted': 2, 'unsupported': 0}
optneg {'total': 14, 'accepted': 8, 'unsupported': 6}
prov Counter({'structural': 114, 'ported': 55, 'mixed': 52})
solver Counter({'solver-free': 152, 'solver-assisted': 69})
coverage 24.6102%
```

**Discrepancy with the brief, recorded honestly.** The brief expected
`arm 106, x86 115` and `optneg 16,4,12`. The ledger does not produce those: the
four new rows are two ARM and two x86, so the measured split is **ARM 104, x86
117**, and `optneg` is **14 total / 8 accepted / 6 unsupported** (the brief's
`16,4,12` is inconsistent with the 14 optneg rows in the corpus). Measured
values are used throughout; the expected values are not forced.

`research/receipts/xcii22-provenance-audit.json` gains the four entries with the
measured token fields above and the counts `structural 114, ported 55, mixed 52,
unknown 0`. The derived `inference_profiles.coverage` block is updated to
`accepted 221 / measured 29 / not_measured 192` and the four tasks are appended
to `inference_profiles.unmeasured`; `tools/provenance_profiles.sh --check`
reports fresh. `tests/axis_a_ledger.rs` is updated to 221 and passes.

`research/axis-a/REPORT.md` reports **221/898 = 24.61%**, unsupported 677.

## 4. Phase 3 — dependency-closed replay

The XCII.34 harness (`stamp3` per-theorem axiom tracking). Controls first:

```
x51control_arm  X34_BASE_REGISTRY 3  X34_BASE_AXIOMS 3  X34_C1_REFL <empty>  (wall 72s)
x51control_x86  X34_BASE_REGISTRY 3  X34_BASE_AXIOMS 3  X34_C1_REFL <empty>  (wall 100s)
```

The injected-axiom control allocates id 4 in isolation only; each replay session
reports registry 3 and axioms 3. The generator (`gen_x51.py`) refuses to build a
module unless the answer bytes hash to the audit's `answer_sha256`.

One task per chunk, strictly serialised (`run_chunk.sh` → `tools/cap.sh 12G`):

```
arm.bignum_optsub.BIGNUM_OPTSUB_CORRECT PASS mask=[1,2,3] wall=0.81 reg=3 ax=3 nhyps=0 nfrees=0
x86.bignum_optsub.BIGNUM_OPTSUB_CORRECT PASS mask=[1,2,3] wall=1.04 reg=3 ax=3 nhyps=0 nfrees=0
arm.bignum_optneg.BIGNUM_OPTNEG_CORRECT PASS mask=[1,2,3] wall=0.82 reg=3 ax=3 nhyps=0 nfrees=0
x86.bignum_optneg.BIGNUM_OPTNEG_CORRECT PASS mask=[1,2,3] wall=1.01 reg=3 ax=3 nhyps=0 nfrees=0
```

`research/receipts/xcii25-dependency-closed-replay.json` is extended to 221
rows; the replay set now EQUALS the audit set, and `tests/xcii30_identity.rs`
passes.

## 5. Gates

```
tools/cap.sh --timeout 3000 12G -- cargo test --offline
  rc=0 (all suites ok; axis_a_ledger 6 passed; xcii30_identity 2 passed)

tools/cap.sh --timeout 2400 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile …; rc=0

tools/cap.sh --timeout 600 12G -- bash tests/ix89/structure_routing_contract.sh \
  --tasks .bench/ix89/gen/xcii1c.tasks --logs .bench/ix89/gen \
  --shape-src src/tools/shape.rs --binary target/debug/emit
  ROUTE_CONTRACT_OK (rc=0)
```

## 6. Reproduction

```
free -g
tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86
bash .bench/verify-xcii50/eval_one.sh <TASK> <arm|x86>      # four times, one at a time
python3 .bench/verify-xcii50/measure.py
python3 .bench/ledger-gen50/gen.py
python3 .bench/ledger-gen50/audit_update.py
bash .bench/xcii34/session_run.sh x51control_<arch> .bench/xcii34/base_control_<arch>.ml 1800 <arch>
python3 .bench/xcii34/gen_x51.py
bash .bench/xcii34/run_chunk.sh x51a0 arm 1800 X51_t_000   # and x51b1/x51c2/x51d3, one at a time
python3 .bench/xcii34/collect_x51.py
python3 .bench/xcii34/extend_replay_x51.py
tools/provenance_profiles.sh --check
tools/cap.sh --timeout 3000 12G -- cargo test --offline
```
