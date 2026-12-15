# XCII.653 — honest construction record for `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT` (`templated`, development-exposed)

- **Date:** 2026-12-15
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `b9aa0cc` (working tree clean at dispatch; no commit, push, tag or branch switch was made)
- **Deliverable (P0):** author the construction record for `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT`, record its construction level and hand choices, resolve/record its construction exposure, and record agent involvement explicitly.
- **Result in one line:** the record is
  `research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json`
  (sha256 `220e287171d9f0b44f6d4a0227e306736e58735cd23ebef056777287d235984e`), `method=templated`,
  `independently_constructed=false`, `emitter_reproduces=true`,
  `hand_choices.count=4`, exposure `development-exposed`, with an explicit
  `agent_involvement` block.

Resource record: `free -g` showed 95 GB available; disk 27 GB free (>3 GB).
All cargo/test runs used `tools/cap.sh` with the 12 G cap, one process at a
time; no cap fired.

---

## 1. Construction level and hand choices

The ledger's `construction=generated:research/receipts/xcii635-cmadd-emitter.md`
is right in the ledger's sense (not transplanted), but the construction level
is **`templated`**: the production emitter expands the committed
routine-specific route template `tools/cmadd_tactic_template.ml` with the seven
decoded statement roles (`p z c n x d a`), the execution-rule name and five
decoded offsets, and inlines the committed hand-authored library scripts and
role-bound register lists. This is not independent synthesis.

Changes to the schema/validator (minimal, backwards compatible):

- `research/axis-a/construction-records/schema.json`: added `templated` to the
  `method` enum and described it; updated `independently_constructed` wording;
  added optional documented `exposure` and `agent_involvement` properties.
- `tools/evidence_dimensions.py`: added `templated` to `CONSTRUCTION_METHODS`
  and updated the method docs/comments. Existing `hand-guided` madd record is
  unchanged and still validates.
- `tools/hand_choices.py`: documented that the same counting rule applies to a
  `templated` record (a routine-specific route template is a hand-authored text
  and is counted).

Recorded hand choices (sanctioned rule:
`hand_authored_texts (routine_specific, used_by_emitter, not independently_derived) + items (still_hand_supplied)`):

- **4 routine-specific hand-authored texts** (`routine_specific=true`,
  `independently_derived=false`, `used_by_emitter=true`):
  1. `CMADD_TACTIC_TEMPLATE` — `tools/cmadd_tactic_template.ml`, 3567 lines
     (the full route tactic with `@@CMADD_*@@` placeholders);
  2. `CMADD_LIBRARY_CHECK` — `tools/cmadd_library_check.ml`, lines 15-553
     (539 lines);
  3. `CMADD_M1_LIBRARY_CHECK` — `tools/cmadd_m1_library_check.ml`, lines 8-133
     (126 lines);
  4. `CMADD_ANSWER_ASSEMBLY` — `src/tools/arith_derive/cmadd.rs`, lines 205-243
     (39 lines; role-bound register lists and answer wrapper).
- **4 decisions documented as `kind=decision` entries inside those texts**
  (carrying `part_of`, never double-counted in the text count), and as the
  historical `premises`/`terminal_stitch_facts` input (3 premises + 1 terminal
  fact, all classified `derived` with markers present in `answer.fed`):
  1. **Exit split** — `p - MIN p n = 0 / = 1 / >= 2`
     (`CMADD_EXIT_SPLIT`; `tools/cmadd_tactic_template.ml:2,549,1209-1210`;
     XCII.633);
  2. **Invariant strengthening `a < 2 EXP (64 * n)`**
     (`CMADD_INVARIANT_A_BOUND`; `tools/cmadd_tactic_template.ml:219,475,2985`;
     XCII.625);
  3. **Invariant strengthening `val (read R11 s) + bitval (read CF s) < 2 EXP 64`**
     (`CMADD_INVARIANT_CARRY_BOUND`; `tools/cmadd_tactic_template.ml:371,476,2986`;
     `CMADD_SNEXT_BOUND_HARD`/`CMADD_SNEXT_BOUND` at
     `tools/cmadd_library_check.ml:349-415`; XCII.625);
  4. **`n=1` capture** — `CMADD_M1_CAPTURE_TAC` stores the branch equality in
     `CMADD_M1_ONE` and removes it from `asl` before the first `q1` step
     (`CMADD_N1_CAPTURE`; `tools/cmadd_m1_library_check.ml:128-133`; used at
     `tools/cmadd_tactic_template.ml:16,578,1241`; XCII.634).

`hand_choices.count = 4`, `still_hand_supplied = 0`,
`routine_specific_hand_authored_texts = 4`, `count_basis` and `summary` state
this explicitly. The construction `hand-choices.csv` ledger was regenerated
from both records with the tool's `_regenerate_hand_choices_ledger` function:

```csv
task,emitter_reproduces,count,historical_premises,historical_terminal_stitch_facts,derived,no_longer_needed,still_hand_supplied,routine_specific_hand_authored_texts,item_count,record_sha256
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT,true,4,3,1,4,0,0,4,4,220e287171d9f0b44f6d4a0227e306736e58735cd23ebef056777287d235984e
x86.bignum_madd.BIGNUM_MADD_CORRECT,true,1,12,6,13,5,0,1,18,f26a9db4ee98659b8ffa1653c30d17124007c17274fa7005bab8fea63ef824af
```

Binding values (verified by `--check-construction-record`):

| field | value |
|---|---|
| object | `.bench/s2n-bignum/x86/generic/bignum_cmadd.o` sha256 `88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1` |
| statement frozen sha256 | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` |
| expected conclusion | `ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e` |
| answer (`answer.fed`) | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`, 249701 B |
| sealed verdict | `CHECKED`, hyp=0, frees=0, mask=[1,2,3], kernel rc=0, adjudicator rc=0 |
| answer binding | harness=sealed=emitter `316f7887…`, `differ=false`, `binds=sealed_verdict_answer_sha256` |
| emitter reproduces | `true` (`yes`) |

---

## 2. Exposure investigation and determination

### 2.1 Measured token-LCS provenance

`python3 .bench/verify-xcii65/measure.py research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed .bench/s2n-bignum/x86/proofs/bignum_cmadd.ml`:

```text
body=120 token_run=11 token_lcs=82 token_coverage=0.091667 lcs_coverage=0.683333
```

This matches XCII.636 §5. The cutoff is 0.88 (`structural_max_lcs_coverage` in
`research/receipts/xcii22-provenance-audit.json`), so the classification is
**`structural`**, not ported. For comparison, that audit records
`arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT` at `lcs_coverage =
0.137048`; cmadd is far above that, but below the port cutoff, and some overlap
comes from the shared tactic vocabulary. The measurement does not establish
human-proof consultation or independent synthesis.

### 2.2 Human-proof consultation finding

Checked the XCII.621–636 receipts and every manifest/log under
`.bench/xcii621`, `xcii622`, `xcii623`, `xcii624`, `xcii625`, `xcii627`,
`xcii631`, `xcii632`, `xcii633`, `xcii634`, `xcii635`, `xcii636`.

```console
$ grep -rn "upstream_proof=.*bignum_cmadd\.ml reachable=no read=no" \
    .bench/xcii621 .bench/xcii622 .bench/xcii623 .bench/xcii624 .bench/xcii625 \
    .bench/xcii627 .bench/xcii631 .bench/xcii632 .bench/xcii633 .bench/xcii634 \
    .bench/xcii635 .bench/xcii636 2>/dev/null | wc -l
444
$ grep -rl "upstream_proof=.*bignum_cmadd\.ml reachable=no read=no" ... | wc -l
444
# breakdown: manifest_files=297 log_files=147 (150 distinct manifest directories)
$ grep -n "upstream_proof=.*bignum_cmadd.ml" \
    .bench/xcii635/sealed_emitted3/manifest.txt \
    .bench/xcii635/sealed_emitted3.log
.bench/xcii635/sealed_emitted3/manifest.txt:18:upstream_proof=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_cmadd.ml reachable=no read=no
.bench/xcii635/sealed_emitted3.log:23152:upstream_proof=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_cmadd.ml reachable=no read=no
$ ls -l .bench/s2n-bignum/x86/proofs/bignum_cmadd.ml
-rw-r--r-- 1 one one 29398 Nov 22 15:15 .bench/s2n-bignum/x86/proofs/bignum_cmadd.ml
```

Finding and limits:

- **No contrary read/open event was found** in the receipts or the 444
  manifest/log files; all record `reachable=no read=no` for the cmadd capture
  path.
- The XCII.636 dependency-closed replay generator does read the upstream proof
  module **only** to copy the pre-`_CORRECT` prefix and extract the statement
  verbatim; the answer is inserted verbatim and never augmented
  (`research/receipts/xcii636-cmadd-replay.md` §2 lines 43-53). This is
  post-construction replay harness work, not construction consultation.
- **Limits:** the manifests assert the sealed capture environment, not
  interactive development file access; no agent/session file-access logs were
  found in the repository or `.bench`; the upstream file exists on disk now, so
  `reachable=no` is a sealed-capture property, not workspace absence. The four
  non-manifest basename references in `.bench/xcii635`–`xcii636` are generated
  evaluator/harness paths and replay metadata, not human-proof read events by
  the constructor. The absence of a recorded read is therefore not claimed as
  proof that the human proof was never consulted.

### 2.3 Exposure class and canonical-ledger blocker

The record sets **`exposure_class = development-exposed`**: the construction was
developed iteratively against the benchmark object
(`.bench/s2n-bignum/x86/generic/bignum_cmadd.o`, sha256 `88cf174a…`) and
benchmark query/statement (`.bench/xcii522/cmadd.statement.txt`, sha256
`662e3f96…`, the `.bench/problems.json` query) across scratch/development
rounds XCII.621–636, was not built under a withholding protocol, and no sealed
or independent-synthesis claim is made. It is not candidate-clean and not a
sealed/clean-object observation.

`research/axis-a/construction-exposure.json` was **not** modified: it is the
T11.101.1 Montgomery census ledger (`generated_for=T11.101.1`,
`source_receipt=research/receipts/xcii552-montgomery-constructor.md`, 91
targets), and `research/axis-a/construction-exposure.md` describes the
information-flow ledger for the eight sealed Montgomery census targets.
Inserting cmadd would distort that ledger's scope.

`observation.json` / `bound-observation.json` still record `exposure=unknown`
and `identity=sealed-capture-adjudication/unknown` (both sha256
`44c943fd97701c4b882b172ae73fde5caf57959dc1c4d8320b683336648f969a`). They were
not hand-edited. Updating exposure through the sanctioned builder would change
`observation.identity`, `observation.sha256`, `K_observation` and the
bound-observation sha embedded in the strict assessments of
`research/axis-a/evidence-dimensions.csv`; the sanctioned `--bound-observations`
fold would rewrite `research/axis-a/evidence-dimensions.csv` and
`research/axis-a/evidence-keys.csv`, which are canonical ledger files outside
this task's write scope and whose cells must not be hand-edited. The updated
determination is therefore recorded in the construction record and this receipt;
the observation cell remains `unknown` and no candidate-clean/sealed claim is
made.

---

## 3. Agent involvement (explicit)

The record carries an `agent_involvement` field:

- **Human direction:** Riaan de Beer (`rdebeer.infinityabundance@gmail.com`,
  git author on the cmadd commits `c9d2c1d..3282346` and HEAD `b9aa0cc`,
  2026-12-15); the XCII.621–636 receipts record the round-by-round decisions
  and the T11.105.9/T11.105.10/XCII.635–636 sealing, coverage and replay steps.
- **Subagent/agent assistance:** no session identifier or model name is
  preserved for the cmadd rounds in receipts or git history. Mirror sync
  stripped `Co-authored-by:` trailers (`research/receipts/xcii631-hf-sync.md:106-107`),
  and the information-flow ledger covers only the eight-target XCII.591
  Montgomery census, not cmadd. XCII.630–632 unrelated receipts state no
  subagent was spawned in those rounds; the cmadd receipts contain no session or
  agent identifier. No session id or model name is invented. The construction
  record was authored with agent assistance on 2026-12-15; that authoring
  session's identifier/model are likewise not recorded in the repository.
- `chosen_by`: author Riaan de Beer, date 2026-12-15, session
  `not preserved: no session identifier is recorded in the XCII.621-636 receipts
  or commit metadata; mirror trailers were stripped (research/receipts/xcii631-hf-sync.md:106-107)`.

---

## 4. Commands and verbatim results

```console
$ python3 tools/evidence_dimensions.py --check-construction-record research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
construction_record x86.bignum_cmadd.BIGNUM_CMADD_CORRECT
  path research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
  sha256 220e287171d9f0b44f6d4a0227e306736e58735cd23ebef056777287d235984e
  method templated
  object_sha256 88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1
  statement_frozen_sha256 662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8
  expected_conclusion_sha256 ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e
  answer_sha256 316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4
  conclusion_sha256 ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e
  answer_binding differs=false binds=sealed_verdict_answer_sha256
  emitter_reproduces yes
  independently_constructed no construction-record:research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json:method=templated:not-independently-constructed
  currently_reproducible unknown construction-record:research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json:emitter_reproduces=true;no-current-emission-row
  hand_choices_count 4
  hand_choices_items 4 derived=4 no_longer_needed=0 still_hand_supplied=0
  hand_authored_texts 8 routine_specific=4
    hand_authored_text CMADD_TACTIC_TEMPLATE kind=text source=tools/cmadd_tactic_template.ml lines=3567 keyed_on=x86 sequential two-phase cmadd route (cmadd-principal-answer) routine_specific=true
    hand_authored_text CMADD_LIBRARY_CHECK kind=text source=tools/cmadd_library_check.ml lines=539 keyed_on=x86 sequential two-phase cmadd route (shared x86state lemmas, bytes/bytes64 bridge, frame/store rules, carry bounds) routine_specific=true
    hand_authored_text CMADD_M1_LIBRARY_CHECK kind=text source=tools/cmadd_m1_library_check.ml lines=126 keyed_on=x86 sequential two-phase cmadd route (MIN p n = 1 helpers and capture tactic) routine_specific=true
    hand_authored_text CMADD_ANSWER_ASSEMBLY kind=text source=src/tools/arith_derive/cmadd.rs lines=39 keyed_on=x86 sequential two-phase cmadd route (role-bound register lists and answer wrapper) routine_specific=true
    hand_authored_text CMADD_EXIT_SPLIT kind=decision source=tools/cmadd_tactic_template.ml lines=1 keyed_on=x86 sequential two-phase cmadd route routine_specific=true
    hand_authored_text CMADD_INVARIANT_A_BOUND kind=decision source=tools/cmadd_tactic_template.ml lines=1 keyed_on=x86 sequential two-phase cmadd route routine_specific=true
    hand_authored_text CMADD_INVARIANT_CARRY_BOUND kind=decision source=tools/cmadd_tactic_template.ml lines=1 keyed_on=x86 sequential two-phase cmadd route routine_specific=true
    hand_authored_text CMADD_N1_CAPTURE kind=decision source=tools/cmadd_m1_library_check.ml lines=6 keyed_on=x86 sequential two-phase cmadd route (MIN p n = 1 branch) routine_specific=true
  hand_premises 3
  hand_terminal_stitch_facts 1
admitted 1
```

```console
$ python3 tools/hand_choices.py
hand_choices: research/axis-a/construction-records
x86 cmadd: 4 routine-specific hand-authored texts + 0 still-hand-supplied historical items (4 derived, 0 no longer needed of 4)
  hand-authored: CMADD_TACTIC_TEMPLATE (tools/cmadd_tactic_template.ml, 3567 lines, keyed on x86 sequential two-phase cmadd route (cmadd-principal-answer), routine-specific; evidence tools/cmadd_tactic_template.ml, src/tools/arith_derive/cmadd.rs:144-184, src/tools/emit.rs:27493-27507, src/tools/emit.rs:38823-38832, research/receipts/xcii635-cmadd-emitter.md)
  hand-authored: CMADD_LIBRARY_CHECK (tools/cmadd_library_check.ml, 539 lines, keyed on x86 sequential two-phase cmadd route (shared x86state lemmas, bytes/bytes64 bridge, frame/store rules, carry bounds), routine-specific; evidence tools/cmadd_library_check.ml, src/tools/arith_derive/cmadd.rs:32-37, src/tools/arith_derive/cmadd.rs:205-243, research/receipts/xcii635-cmadd-emitter.md)
  hand-authored: CMADD_M1_LIBRARY_CHECK (tools/cmadd_m1_library_check.ml, 126 lines, keyed on x86 sequential two-phase cmadd route (MIN p n = 1 helpers and capture tactic), routine-specific; evidence tools/cmadd_m1_library_check.ml, src/tools/arith_derive/cmadd.rs:32-37, src/tools/arith_derive/cmadd.rs:205-243, research/receipts/xcii635-cmadd-emitter.md)
  hand-authored: CMADD_ANSWER_ASSEMBLY (src/tools/arith_derive/cmadd.rs, 39 lines, keyed on x86 sequential two-phase cmadd route (role-bound register lists and answer wrapper), routine-specific; evidence src/tools/arith_derive/cmadd.rs:205-243, src/tools/emit.rs:38823-38832, research/receipts/xcii635-cmadd-emitter.md)
  historical: 3 premises + 1 terminal-stitch facts retained as input (4 items; 4 derived + 0 no longer needed + 0 still hand-supplied)
x86 madd: 1 routine-specific hand-authored text + 0 still-hand-supplied historical items (13 derived, 5 no longer needed of 18)
  hand-authored: PASS_CLOSE_TACTIC (src/tools/arith_derive/pass_close.rs, 394 lines, keyed on VarArith::Madd, routine-specific; evidence src/tools/arith_derive/pass_close.rs, src/tools/emit.rs:34360-34367 (Conclusion::VariableArith { form: VarArith::Madd, .. }))
  historical: 12 premises + 6 terminal-stitch facts retained as input (18 items; 13 derived + 5 no longer needed + 0 still hand-supplied)
TOTAL: 5 hand choice(s) across 2 record(s) (5 routine-specific hand-authored texts + 0 still hand-supplied historical items; 17 derived, 5 no longer needed; historical 15 premises + 7 terminal-stitch facts)
note: the count is routine-specific hand-authored emitter texts plus still-hand-supplied historical items, not proof size; a zero row is the level-3 claim only when no routine-specific hand-authored text is present.
```

```console
$ tools/cap.sh --timeout 2400 12G -- cargo test --offline --test evidence_lifecycle
test result: FAILED. 25 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.13s
cap.sh: group=89116 rc=101 sampled_group_peak_rss_kb=343076 max_process_vmhwm_kb=273264
```

Passing tests include `the_templated_cmadd_construction_record_is_valid`,
`the_hand_guided_construction_record_is_valid`,
`the_schema_refuses_admitted_without_an_admission_record`,
`the_hand_choices_tool_counts_the_routine_specific_closing`, and the forged-zero /
general-template / missing-source controls.

The single failure is **pre-existing and unrelated**: the test
`regenerated_dimensions_reproduce_the_hand_guided_row` asserts
`currently_reproducible: yes=228 no=46 unknown=0`, but HEAD `b9aa0cc`
(T11.106.2) modified `src/tools/emit.rs` and `src/tools/postcond.rs` after the
last `current-emission.csv` refresh at `63b139e`. Measured now: recorded
`emitter_source_sha256 = 92f938e11bfde3590d0948f22732ecffc3a630b1be0c9497c18e172c599e3469`
vs current source identity
`115296a52f24b4d1ac11c1b00994564206a1c7f54893b0f8f023336b7e137190`, so all
source-bound rows report `stale-emitter-source` (`yes=0 no=46 unknown=228`).
This is not caused by this task (no `src/**`, `Cargo.toml` or `Cargo.lock` file
was changed) and was not fixed here; the two assertions our new record does
change were updated (`construction_records 2 invalid 0`,
`independently_constructed: yes=0 no=46 unknown=228`,
`currently_admissible: yes=272 no=2 unknown=0` in historical mode without
`--bound-observations`).

```console
$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --lib hand_choices
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1036 filtered out; finished in 0.00s
cap.sh: group=89340 rc=0 sampled_group_peak_rss_kb=1214132 max_process_vmhwm_kb=1276432
```

```console
$ tools/cap.sh --timeout 1200 12G -- cargo clippy --offline --all-targets -- -D warnings
Checking tekmerion v0.5.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.74s
cap.sh: group=89455 rc=0 sampled_group_peak_rss_kb=2963748 max_process_vmhwm_kb=1022200
```

```console
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=274/898, unsupported=624; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ tools/cap.sh --timeout 300 4G -- python3 tools/test_research_dashboard.py
........
----------------------------------------------------------------------
Ran 8 tests in 3.107s

OK
cap.sh: group=90600 rc=0 sampled_group_peak_rss_kb=87372 max_process_vmhwm_kb=47652
```

`research/DASHBOARD.md` and `research/dashboard.json` were regenerated with
`python3 tools/research_dashboard.py` because adding the second construction
record changes the derived construction-record section (and the committed
dashboard was already drifting on `accepted=274/898` at HEAD). The regenerated
check passes.

---

## 5. Files changed

```text
?? research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
?? research/receipts/xcii653-cmadd-construction-record.md
 M research/DASHBOARD.md
 M research/axis-a/construction-records/hand-choices.csv
 M research/axis-a/construction-records/schema.json
 M research/dashboard.json
 M tests/evidence_lifecycle.rs
 M tools/evidence_dimensions.py
 M tools/hand_choices.py
 M tools/test_research_dashboard.py
```

Not touched: `src/**`, `Cargo.toml`, `Cargo.lock`, `research/axis-a/coverage.csv`,
`research/axis-a/coverage-summary.json`, `research/axis-a/evidence-dimensions.csv`,
`research/axis-a/evidence-keys.csv`, `research/axis-a/construction-exposure.json`,
`research/axis-a/observations/**`, historical receipts, `TODO.md`, `README.md`,
`CHANGELOG.md`, `.bench/**`.

---

## 6. Limits

- The construction is **`templated`**, not independent synthesis; the route
  template and libraries are hand-authored, routine-specific texts and the
  emitter merely expands/inlines them.
- Exposure is **`development-exposed`** (developed against the benchmark
  object/query across scratch rounds; no withholding protocol); it is not
  candidate-clean and makes no sealed or synthesis claim.
- Measured token-LCS coverage is **0.683333 < 0.88**, classified `structural`;
  the overlap is above p521's `0.137048` but does not show consultation or
  synthesis.
- No human-proof read event was found in the 444 sealed manifest/log files, but
  those logs do not audit interactive development access and no agent/session
  file-access log exists; the finding is bounded accordingly.
- The canonical observation cell still records `exposure=unknown`; updating it
  would change `K_observation` and canonical evidence ledger hashes outside this
  task's write scope (see §2.3).
- `cargo test --test evidence_lifecycle` has one pre-existing unrelated failure
  from the stale emitter-source census at HEAD `b9aa0cc` (§4).
