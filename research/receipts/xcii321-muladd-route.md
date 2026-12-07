# XCII.321 — promote the `muladd_const` route and record the exposed-analogue acceptance

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no branch created; HEAD `2b26cae` at start).
- **Target:** the development-exposed analogue `x86.bignum_muladd10` only. **No sealed
  target was run** (binding no-probe rule, `research/protocols/tekmerion-sealed.md` §13). In
  particular the sealed ARM `muladd10` was **not** probed.
- **Status:** the decoded `muladd_const` route, validated as an opt-in partial/answer in
  XCII.318–320, is now reachable on the default `--mode answer` path behind a fail-closed
  shape gate. The default answer is judge-`OK` and passes a genuine dependency-closed replay;
  coverage is admitted at **255/898**. This is an **in-sample** exposed-analogue result, not
  independent synthesis.

## 1. Promotion in the emitter

`src/tools/emit.rs`:

- `VarArith::MulAddConst` previously fell through to the default refusal. XCII.321 adds
  `muladd_const_answer_tactic`, which emits the **same tactic text** XCII.318–320 validated.
  The default path reaches it only when `TEKMERION_MULADD_ANSWER=1`, which
  `emit_x86` sets for `--mode answer` (and not for `partial` or `dev`).
- The gate is **fail-closed**. `arith_derive::decode_muladd_const_answer` re-decodes the
  plan and additionally requires the routine to contain **exactly one memory write**, the
  decoded destination store. A missing role, an unexpected write, or a second destination
  store returns `None` and the branch refuses. `decode_muladd_const` (used by the partial
  route) is unchanged.
- Added unit tests: the answer gate accepts the single-store footprint and the real object,
  and refuses an injected `add qword ptr [rdi], rax` and a second indexed destination store.
- `src/tools/config.rs` registers `TEKMERION_MULADD_ANSWER` in `ENV_VARS`/`ALL_ENV_VARS`
  (the source-grep test requires every binary env var to be declared) and in the test
  `sample()`.

The partial route is untouched: `--mode partial` still takes its existing branch and prints
`PARTIAL_CLOSED`; `--mode answer` now additionally prints `ANSWER_CLOSED … writes=1`. No
other route reads the new flag. The existing emitted goldens are byte-identical (full suite).

## 2. Default answer

```
$ target/debug/emit_x86 --object .bench/s2n-bignum/x86/generic/bignum_muladd10.o \
    --query /tmp/muladd10.query --theorem BIGNUM_MULADD10_CORRECT --op muladd10 \
    --mode answer --out /tmp/xm10.answer
...
ROUTE_REASON reason=muladd_const-partial counter=R8 base=RSI stride=8 multiplier=10 \
  mult_reg=R9 carry=RCX addend=RDX result_reg=RAX exit=0x31 head=0x11 test=0x29 ...
PARTIAL_CLOSED form=muladd_const ...
ANSWER_CLOSED form=muladd_const counter=R8 base=RSI stride=8 multiplier=10 mult_reg=R9 \
  carry=RCX addend=RDX result_reg=RAX writes=1
wrote /tmp/xm10.answer mode=answer task=BIGNUM_MULADD10_CORRECT entry=0 last=15 \
  neg=false accumulate=[] bytes=5760
# rc=0
```

| artefact | bytes | sha256 |
| --- | ---: | --- |
| `/tmp/xm10.answer` | **5760** | `9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8` |

This is **byte-identical** to the opt-in answer XCII.320 judged `OK`; the promotion adds
reachability, not new proof text. `grep -c "unknown operation"` is `0`; the answer is a real
emitted proof.

## 3. Official judge (single task)

The answer was placed at
`/tmp/xm10-judge/x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT/answer.txt` (same sha256).

```
$ (cd .bench && ../tools/cap.sh 12G -- python3 combine-answer-and-setup.py /tmp/xm10-judge 1)
x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT: syntactic check PASSED
eval-20261207_184016
cap.sh: group=723488 rc=0 sampled_group_peak_rss_kb=285356 max_process_vmhwm_kb=182444

$ (cd .bench && ../tools/cap.sh --timeout 1800 12G -- bash run-answers.sh eval-20261207_184016 1)
…/eval-20261207_184016/ml_files_x86_bignum_muladd10.ml: Compiling
…/eval-20261207_184016/ml_files_x86_bignum_muladd10.ml: Running
cap.sh: group=723674 rc=0 sampled_group_peak_rss_kb=774200 max_process_vmhwm_kb=749796
# PROFILE x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT 0.404 OK

$ (cd .bench && python3 collect-verdicts.py eval-20261207_184016 /tmp/xm10-verdicts.csv)
Problem,Verdict
x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT,OK
--,SUMMARY,
OK,1
```

`judge.txt` is exactly `OK` (two bytes, no newline):

```
$ od -c .bench/eval-20261207_184016/x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT.judge.txt
0000000   O   K
0000002
```

The verdict is recorded as `research/receipts/xcii321-official-eval-muladd.csv`.

## 4. Genuine dependency-closed replay

The XCII.314 harness was reused for the single task (`gen_x321.py` follows `gen_x314.py`; the
module opens the genuine inlined `X25_prelude_x86`/`X25_defs`, replays the upstream prefix
unmodified, and runs `prove (query, answer)`). The inserted answer's SHA-256 is asserted
against the emitted artifact before the module is written; the module is refused if it
mentions `ml_files` or calls `CHEAT_TAC`.

```
$ python3 .bench/xcii34/gen_x321.py
generated 1 task module; moduli=[]; sha256=9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8
$ bash .bench/xcii34/run_chunk.sh x321a0 x86 1800 X321_t_000
=== RUN x321a0 18:41:57 timeout=1800s ===
=== DONE x321a0 rc=0 18:42:53 ===
cap.sh: group=727955 rc=0 sampled_group_peak_rss_kb=306824 max_process_vmhwm_kb=306824
```

Task markers (`work/x321a0.out`):

```
X58_TASK x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT PASS 1,2,3
X58_NHYPS x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT 0
X58_NFREES x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT 0
X58_REGISTRY x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT 3
X58_AXIOMS x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT 3
```

**PASS**, mask `[1,2,3]`, `nhyps=0`, `nfrees=0`, registry 3 / axioms 3; task-local wall
`0.402341 s` (`X58_TASK_END - X58_TASK_START`). The row is appended to
`research/receipts/xcii25-dependency-closed-replay.json` under `xcii321_extension` and to
the top-level `rows` (append-only; the 255 historical rows are unchanged), and
`foundational_closure` moves `closed`/`total` and `current_artefact_closure` to **255/255**
(`reused=82`, `re_run=173`).

## 5. Coverage and provenance admission

`research/axis-a/coverage.csv` — exactly one row spliced (the in-tree file uses **LF**, not
CRLF; the splice preserved the actual bytes and changed no other line):

```
- "x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT","x86","muladd10","","unsupported","","",""
+ "x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT","x86","muladd10","","official_accepted","solver-free","structural","generated:research/receipts/xcii321-muladd-route.md"
```

`solver = solver-free`: the answer invokes no SAT solver (no `CSAT_TAC` reachable; the
replay loads only the genuine prelude and closes from kernel tactics).

**Provenance measurement.** Using the crate's token detector
(`src/tools/provenance.rs`, `token_span`/`token_overlap` against
`.bench/s2n-bignum/x86/proofs/bignum_muladd10.ml`):

| body tokens | token run (contiguous) | token coverage | token LCS | LCS coverage | class |
| ---: | ---: | ---: | ---: | ---: | --- |
| 609 | 201 | 0.330049 | 438 | **0.719212** | **structural** (< 0.88) |

The measurement supports `structural`, so that is the label (not `mixed`). The row is
appended to `research/receipts/xcii22-provenance-audit.json` with these measurements and
the audit's `counts.structural` moves 115 → 116. The `inference_profiles` block was
regenerated with `tools/provenance_profiles.sh --write` (29 measured / 226 unmeasured / 255
accepted).

**Honesty caveat.** The route is plan-derived, but the tactic invokes prelude lemmas
(`GHOST_INTRO_TAC`, `BIGNUM_FROM_MEMORY_*`, `X86_ACCSIM_TAC`, `CONG_IMP_EQ`, …), and this is
the **development analogue** for a sealed shape. `construction = generated` records origin,
not independence; the task is **in-sample**, and no independent-synthesis claim is made.

Changed ledger/aggregate fields:

- `research/axis-a/coverage-summary.json`: `official_accepted 255`, `unsupported 642`,
  `x86.accepted 135`, `x86.unsupported 299`, `provenance.structural 116`,
  `construction.generated 211`; source gains `xcii321-official-eval-muladd.csv (1)`.
- `research/axis-a/coverage-by-op.csv`: `muladd10,2,1,0,1`.
- `research/axis-a/coverage-by-family.csv`: empty-family row `,122,64,1,57`.
- `research/axis-a/evidence-dimensions.csv` / `evidence-keys.csv`: one appended row
  (`valid_proof=yes`, `dependency_closed=yes`, `artifact_bound=yes`,
  `independently_constructed=unknown`, `statement_bound=unknown`,
  `currently_admissible=unknown`). `artifact-bindings.csv` gains the object binding
  (sha256 `df609449…`).
- `README.md`: `255/898` (28.40%), `642` unsupported, x86 135, 211 generated, 115/255
  generated text-structural, 255/255 dependency-closed.
- `research/CLAIMS.md`: the same counts in claims (i) and (ii), and `unknown = 211` in (iii).
- Tests updated: `tests/axis_a_ledger.rs`, `tests/xcii218_sealed_targets.rs`,
  `tools/evidence_dimensions.py` verdict-receipt list.

## 6. Frozen sealed selection and engine re-freeze

The sealed pilot must not move. The live selector derives its "touched" op set from the
**live** ledger and receipts; admitting the new op `muladd10` (and appending its row to the
historical audit/replay ledgers) would otherwise have reshaped the frozen 12-target
selection. XCII.321 therefore completes the XCII.229/230 freeze-epoch invariance for the
ledger and receipt content:

- `research/sealed/coverage-at-freeze.csv` — the XCII.218 ledger snapshot
  (sha256 `85db59de6aaab47ae1fb5e0ca140fa876c86c1b89914f5401e5c15d1233108d9`).
- `research/sealed/freeze-epoch-evidence.json` — the freeze-epoch `touched_ops` (66) and
  per-op mention counts, derived from the freeze-epoch receipts (`XCII < 218`).
- `tools/select_sealed_targets.py` reads those committed inputs for generation and
  `--recheck`, with a fall-back to the live inputs when they are absent.

Verification:

```
$ python3 tools/select_sealed_targets.py --out /tmp/t-frozen.json
selected 12 targets (6 arm + 6 x86, 11 distinct ops)
candidates 230 (arm 122, x86 108); touched ops 66
$ cmp /tmp/t-frozen.json research/sealed/targets.json && echo MANIFEST_IDENTICAL
MANIFEST_IDENTICAL
$ python3 tools/select_sealed_targets.py --recheck
recheck: live receipts ... would add 11 touched op(s), ignored: …, muladd10
recheck: selection unchanged: 12 targets (6 arm + 6 x86, 11 distinct ops)
# rc=0
```

`research/sealed/targets.json` is unchanged at sha256
`4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605` (`manifest_sha256`
in `frozen.json` is the same). The `XCII.230` invariance tests (`xcii230_selector_invariance`,
`xcii218_sealed_targets`) are green.

**Engine re-freeze.** The superseded freeze is preserved as
`research/sealed/frozen-superseded-2b26cae.json` (it carried the XCII.312 binaries
`47870301…` / `96652357…`). The final tree was built and frozen twice, `cmp`-identical:

| binary | sha256 | bytes |
| --- | --- | ---: |
| `emit` | `c727eff893e3face6166dbae19c414ad4f9ad8769d9364f1090b48c99138a6e5` | 5,417,048 |
| `emit_x86` | `bcacec60894dcce02c3414ddd9f37344e5b31584c268ffb28cd203ea8a444655` | 5,273,864 |

`frozen.json` sha256 is `7d6ba8bb5ae0252e42edf13e830f60edfd148920ad233046f69b6ab4207ef83b`;
`manifest_sha256` is `4437f90f…`; `egress: unverified`. The re-freeze section is appended to
`research/receipts/xcii293-refreeze.md`. `tests/xcii228_sealed_freeze` is green (4/4).

## 7. Acceptance commands

```
tools/cap.sh 12G -- cargo build --offline                                   # rc=0
tools/cap.sh 12G -- cargo test --offline                                    # rc=0; 183 "test result: ok" blocks; 0 FAILED
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings     # rc=0
```

Cap lines:

```
build (final tree): cap.sh: group=825989 rc=0 sampled_group_peak_rss_kb=5121212 max_process_vmhwm_kb=1530040
test:   cap.sh: group=831195 rc=0 sampled_group_peak_rss_kb=9860532 max_process_vmhwm_kb=2929924
clippy: cap.sh: group=880697 rc=0 sampled_group_peak_rss_kb=1745348 max_process_vmhwm_kb=865912
release: cap.sh: group=829000 rc=0 sampled_group_peak_rss_kb=2975352 max_process_vmhwm_kb=1908816
```

`free -g` immediately before the final debug and release builds: `available 44`; before the
full suite: `available 60`. The final incremental debug build was re-run after the source
restoration and the answer re-emitted — still 5760 bytes, `9c605873…`, `unknown operation`
count 0, `ANSWER_CLOSED … writes=1`. No cap fired; no OOM.

## 8. Scope

- **Exposed analogue only.** `x86.bignum_muladd10`; no sealed target was run. The sealed ARM
  `muladd10` was not probed, and the sealed target selection/manifest did not change.
- **In-sample.** The task was the development analogue for the sealed `muladd_const` shape.
  Coverage is retrospective and supported-surface; `construction = generated` is not an
  independence claim.
- **No other route changed.** The new flag is read only in the `MulAddConst` branch of the
  default answer path; partial/dev paths and all other goldens are unchanged.
- **Coverage is admitted only because both checks passed:** the official judge returned
  exactly `OK` and the genuine stamp3 replay returned PASS with mask `[1,2,3]`, zero
  hypotheses and zero free variables. Had either failed, this receipt would have recorded the
  failing step and the ledger would have stayed at 254/898.
