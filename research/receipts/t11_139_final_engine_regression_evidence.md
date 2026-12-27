# T11.139.31 — Final-engine regression evidence (no engine edits)

- **Status:** working tree; not committed or pushed (orchestrator handles version control).
- **Date:** 2026-12-27
- **Branch / starting HEAD:** `staging`, `67e20f924012d1b5dfab8634c327ec3a1f4d70fd`.
- **Scope:** establish on the final frozen engine (freeze-v2 document `4d3458d8…`,
  release `emit`/`emit_x86`) that the 89 emission-difference rows are exactly the
  historical `identity_match=no` set; map kernel/observation evidence for all 283
  accepted rows; re-emit the seven construction answers/tactics and verify
  byte-identity to the freeze-`ce512129` outputs; re-run the 283-row emission gate.
  No engine, bridge, freeze, ledger, coverage, sealed or historical-receipt edit;
  no refreeze; version control remains with the orchestrator.
- **Receipt:** this file. Measurements are under
  `research/receipts/t11_139_final_engine_regression_evidence_measurements/`
  (each file below 8 MiB; largest is `gate_279_final.tsv` 140,941 bytes and the
  three re-emitted x86 tactics 821,641–822,139 bytes).

## 1. Disclosures and compliance

**Python rule (`AGENTS.md` §11).** No Python was used to write, edit, build, test,
measure or verify any result; no `.py` file was edited; no interpreter version or
path probe occurred. Every command was shell (`awk`, `grep`, `sed`, `cmp`,
`sha256sum`, `jq`, `zcat`) plus the committed native Rust binaries (`emit`,
`emit_x86`, `freeze_sealed_engine`), the committed scripts (`tools/cap.sh`,
`tools/sealed_capture.sh`), and the prior gate script.

**Protected, sealed and held-out state.** No engine, bridge, freeze, admission,
coverage, ledger, sealed answer/query, kernel script or historical receipt was
modified; no refreeze; the decision-0043 official evaluator was not run; no
sealed/protected target or held-out evaluation was accessed; no reserve spend
occurred. The two pre-existing repository files
`Tekmerion 898 proof compiler roadmap.md` and
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out` were not
touched. No git write operation was performed; commit and push remain with the
orchestrator. `research/sealed/frozen.json` was verified read-only before and
after; release binaries and all bridge sources were unchanged (see §2).

**Resources and caps (`AGENTS.md` §7a).** Host memory was constrained throughout:
`free -g` reported available memory 10–12 GiB and swap 125/125 used (one editor
process alone at ~44 GB resident). Consequently the standard 16G cap (48 GiB
3× preflight) and 4G (12 GiB) could not pass preflight; every run used the
largest cap whose 3× preflight passed (`verdict=allow override=0`). Recorded
deviations from the prior T11.139.27 caps are explicit:

- seven re-emissions: **3G** cap (prior: 4G for five, 8G for
  `arm.bignum_tomont_p384`), preflight `available_gb=11`, peak RSS at most
  74,920 KiB; no cap fired (`seven_reemit.out`).
- 283-row gate: **3G** cap (prior: 16G), preflight `available_gb=11`, sampled
  group peak 195,024 KiB; no cap fired (`gate_279_final.out`).
- freeze-v2 verification: **2G** cap, peak 7,408 KiB / 17,660 KiB; no cap fired.
- 16 fresh compile attempts: **2G** cap, preflight `available_gb=10`, peak at
  most 29,736 KiB group; all ended at compile refusal (no kernel run).

`free -g` before the re-emission batch and before the gate is recorded in
`seven_reemit.out` and `gate_279_final.out` (`available 11 GiB`). All heavy
commands ran through `tools/cap.sh`, one heavy run at a time; no cap fired and
`CAP_GUARD_OVERRIDE` was not used. Disk free was 138 GiB on the project volume
(above the 3 GiB floor). Scratch under `.bench/t11_139_final_evidence/`,
`.bench/t11_139_seven_gate/` and the 16 compile workdirs was deleted after
evidence extraction.

**Minor command correction disclosed.** The first freeze-v2 verification
invocation passed the manifest positionally (`--verify research/sealed/frozen.json`)
and returned `error: unrecognized arguments` (rc=2); the corrected invocation
`--verify --manifest research/sealed/frozen.json` returned `verify=ok` (rc=0).
The corrected run is the recorded pre/post identity evidence; no result depends
on the failed invocation.

## 2. Exact engine identity before and after (unchanged)

All values were measured before the heavy runs (`engine_identity_pre.txt`) and
after them (`engine_identity_post.txt`) and are identical (only the timestamp,
the working-tree status listing the new receipts, and the cap preflight/group
numbers differ). Verbatim identity lines:

```text
HEAD 67e20f924012d1b5dfab8634c327ec3a1f4d70fd (staging)
research/sealed/frozen.json
  4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea
  schema sealed-engine-freeze/v2
  manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
  construction_source_count 19
  construction_source_closure_sha256 ff05e56c97cde5b89028b963a3fcb1373edcd14c64decfb8679a0e4f9d8c6bc8
target/release/emit      d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f  9435568 bytes
target/release/emit_x86  2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163  9576552 bytes
tools/bridge_cmul.ml     28d63a883328d07b2da97b4a7e931a116d0564ab0d664481cbb8f5612044ef17
tools/bridge_fwd_mont.ml 57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2
tools/bridge.ml          a24ac4c6c2095e290da5855a404eae5f7a637ba012cc1e8242ae19129a1bef3a
tools/csat_lib.ml        6b0a728fd42c76fa150f61c8b70de0105de1b88e407a402915b3e3398f2312d1
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
```

The release engine binaries are byte-identical to the freeze-`ce512129` engine
(`d703b3b4…`, `2a6a5706…`). The only live change from `ce512129` to the final
`4d3458d8` within the freeze closure is `tools/bridge_cmul.ml`
(`083e0bab…`, 100,736 B → `28d63a88…`, 147,322 B) and the derived closure digest
(`b2e7da41…` → `ff05e56c…`), as recorded in
`research/receipts/t11_139_cmul_quotient_invariant.md` §5.

## 3. The 89 changed rows are the historical `identity_match=no` set

**Gate re-run on the final tree.** The committed T11.139.27 gate script
(`research/receipts/t11_139_seven_construction_verification_measurements/gate.sh`)
was re-run unchanged (it writes only to `.bench/t11_139_seven_gate/`), under one
`tools/cap.sh --timeout 1800 3G` wrapper. Verbatim output
(`gate_279_final.out`):

```text
cap.sh: preflight memory available_gb=11 requested_cap_kb=3145728 required_available_kb=9437184 safety_factor=3 verdict=allow override=0
TOTAL=283 RC0=283 EMITTED=283 MATCHES_CURRENT=194 MATCHES_FROZEN=279 DIFFS=89 FAILED=0
FROZEN_ACCEPTED_ROWS=279
cap.sh: group=3260387 rc=0 sampled_group_peak_rss_kb=195024 max_process_vmhwm_kb=187920 elapsed_s=73.309
```

**Gate table identity.** The new `gate_279_final.tsv` is byte-identical to the
T11.139.27 gate table produced on freeze `ce512129`:

```text
0f5ae14f84159e53bb053c7d1e9404182759fa69b0dda79a44f17a3a85a28670  gate_279_final.tsv
0f5ae14f84159e53bb053c7d1e9404182759fa69b0dda79a44f17a3a85a28670  t11_139_seven.../gate_279.tsv
GATE_TSV_BYTE_IDENTICAL_TO_PRIOR
```

**Set identity proof.** In `results_frozen_898.tsv` (frozen baseline) the 279
accepted rows split `identity_match`: 167 `yes`, 89 `no`, 23 `-`. In the final
gate, the 89 rows with `matches_current=no` equal the 89 frozen
`identity_match=no` rows exactly:

```text
frozen_identity_no=89  gate_matches_current_no=89  symmetric_difference=0
frozen_identity_dash=23  gate_frozen_mismatches=0 (matches_frozen=yes for all 279)
new_rows_no_frozen=4  new_rows_matches_current=yes=4
```

The 4 rows absent from the frozen 898 table are the T11.139.14 admissions and
match their committed accepted digests 4/4 (see §4.4).

**Not newly changed by the CMUL/freeze-v2 work.** (1) release `emit` and
`emit_x86` are unchanged (`d703b3b4…`, `2a6a5706…`); (2) the final gate table is
byte-identical to the pre-CMUL-refreeze table; (3) the CMUL refreeze changed only
`tools/bridge_cmul.ml` and its closure digest; (4) in `src/tools/emit.rs`,
`route_support_sources` loads `tools/bridge_cmul.ml` only when the emitted
tactic contains `BRIDGE_CMUL_TAC`; `grep -c BRIDGE_CMUL_TAC` is 0 on
`research/axis-a/current-emission.csv` and on all `observations/*/answer.fed`,
and every `cmul` coverage row is `unsupported`; (5) the seven construction
outputs re-emitted on the final freeze contain no `BRIDGE_CMUL_TAC` and are
byte-identical to their `ce512129` outputs (§5). Therefore the 89 DIFF rows are
not newly changed by the CMUL/freeze-v2 work.

## 4. Kernel/observation evidence mapping for all 283 accepted rows

Machine-readable mapping: `evidence_mapping_283.tsv` (283 rows; columns group,
task, identity_match, frozen_sha256, accepted_sha256, gate_emitted_sha256,
gate_matches_current, gate_matches_frozen, kernel112_status,
kernel112_answer_sha256, observation_evidence, note). Group summary:

```text
group             rows  evidence
167_identity_yes   167  150 observation CheckedVerdict verified; 17 no observation.json (refusal compile-unbound, identity-confirmed)
89_identity_no      89  73 observation CheckedVerdict verified; 16 no observation.json (refusal/fresh compile-unbound)
23_identity_dash    23  23 observation CheckedVerdict/capture verified; 112 fresh replay checked_clean (accepted bytes)
4_new_admitted       4  official evaluator 4/4 OK + observation CheckedVerdict verified
total              283
```

The 194 `matches_current=yes` rows are 167 identity-confirmed + 23 `-` +
4 new admitted = 194. The remaining 89 rows are the `matches_current=no` set
above.

### 4.1 Committed accepted digests unchanged since the T11.138 audit

Re-derived live digests against
`t11_138_279_regression_kernel_and_13_unsupported_measurements/accepted_identity_audit.tsv`
(all 279 audit rows):

```text
current-emission.csv emitted_sha256 vs audit cem_emitted_sha256: 279/279 equal, mismatches=0
observations/<slug>/answer.fed sha256 vs audit answer_fed_sha256: 279/279 equal, mismatches=0
observations/<slug>/emitted.answer sha256 vs audit obs_emitted_answer_sha: present rows equal, mismatches=0
(23 identity_match='-' rows record 'missing' emitted.answer; their answer.fed equals the accepted digest)
(for the 89 rows: answer.fed 89/89 equal and emitted.answer 89/89 equal; accepted digests unchanged)
```

### 4.2 What the earlier 112 fresh kernel check actually covers

From `kernel_check_112_measured.tsv` and the final gate:

```text
status=checked_clean: 112/112
verdict with hyp=0 frees=0 mask=[1, 2, 3]: 112/112
kernel-check answer_sha256 equals frozen results_frozen_898 sha256: 112/112
gate emitted sha256 equals kernel-check answer_sha256: 112/112
```

For the 23 `identity_match=-` rows, frozen emission = committed accepted = gate
emission, so the 112 fresh replay covers those accepted bytes. For the 89
`identity_match=no` rows, the replay's `answer_sha256` equals the frozen/gate
emission and **differs from the committed accepted digest for all 89**
(`kernel112_answer_vs_current_emission_diff=89`). Thus the 112 fresh replay is
fresh kernel evidence for the 89 changed frozen/gate emissions (also verified
through the gate where `matches_frozen=yes` for all 89), not for the 89
committed accepted bytes.

### 4.3 Evidence for the 89 committed accepted bytes

The 89 committed accepted bytes were checked for retained kernel evidence with
`check_observations.sh` (`observation_check_89.tsv`; accepted SHA-256 = live
`answer.fed` = `current-emission.csv` for all 89):

- **73 rows: valid recorded kernel evidence verified.** Each has a modern
  `observations/<slug>/observation.json` whose
  `adjudication.checked_verdict` names the committed accepted `answer_sha256`
  with `hyp=0 frees=0 mask=[1, 2, 3]`, `kernel_exit=0`, `adjudicator_exit=0`,
  `verdict.status=checked`; `certificate.sha256` and
  `certificate.emitted.sha256` equal the accepted digest; the capture transcript
  digest equals the recorded `adjudication.sha256`; and the transcript integrity
  check passes. Digests are unchanged since the T11.138 audit. These bytes
  retain their kernel `CheckedVerdict` evidence; no fresh replay of these 73 was
  required or run.
- **16 rows: no recorded kernel evidence; fresh attempt rejected at compile.**
  These are the 8 ARM and 8 x86 byte-order rows (`bigendian_4`, `bigendian_6`,
  `littleendian_4`, `littleendian_6`, both `BIGNUM_BIGENDIAN_*`/`BIGNUM_TOBEBYTES_*`
  and `BIGNUM_LITTLEENDIAN_*`/`BIGNUM_TOLEBYTES_*`). Their observation
  directories hold `refusal.json` (no `observation.json`). Fresh
  `tools/sealed_capture.sh` attempts on the committed accepted `answer.fed`
  bytes on the final tree (`fresh_unbound16.out`, `fresh_unbound16.tsv`) all
  failed before any kernel run:

```text
fresh attempts=16  rc=1  class=compile_refused_unbound  kernel_runs=0
unbound values: BIGNUM_FROMBEBYTES_4_CORRECT (4 rows), BIGNUM_FROMBEBYTES_6_CORRECT (4),
                BIGNUM_FROMLEBYTES_4_CORRECT (4), BIGNUM_FROMLEBYTES_6_CORRECT (4)
```

  The committed accepted answers for these 16 rows reference an unbound lemma
  and are not self-contained under the standard sealed prelude; they are the
  documented pending self-containment byte-order set (T11.120.8). No kernel
  verdict is claimed for those committed accepted bytes. The frozen/gate
  replacement emission for each of the 16 (a different digest: for example
  `8409b5d9…` for `arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT`) is
  `checked_clean` in the 112 fresh replay, and the T11.120.8 receipt recorded
  all 16 replacement answers `sealed: CHECKED` (and official-evaluator rehearsal
  `PROFILE … OK`).

### 4.4 The 4 newer admitted rows and the 194 matching rows

The four newer admitted rows (absent from the frozen 898 table) match their
committed accepted digests and have T11.139.14 admission evidence:

| task | bytes | accepted/emitted sha256 | verification |
|---|---:|---|---|
| `arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT` | 3896 | `297b8d16062be1d9971a0bce10f7b892e930f4ed8e76cb5bd62fe80e6412c4fe` | kernel CheckedVerdict in observation; official evaluator OK 4/4 with the other three |
| `x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT` | 3936 | `aac1507c1fb019df49b76a710af8695ee15620608ab8d0f3590b2ebfe938f8e1` | same |
| `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` | 821641 | `194389dd8607d8e07c1a18e8a45754b55ec31c51ee6befa699804bd3671c00cb` | same |
| `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT` | 822139 | `86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131` | same (and T11.139.27 `===CLOSED===`) |

Their `observation.json` records verify `certificate`, `adjudication`,
`checked_verdict` (hyp=0 frees=0 mask=[1,2,3]) and capture-log digest; their
decision-0043 official-evaluator receipts are in `research/receipts/t11_139_official_eval/`
(4/4 judge `OK`).

The 167 `identity_match=yes` rows have frozen emission = committed accepted =
gate emission (T11.138 identity confirmation): 150 carry a verified modern
observation `CheckedVerdict`; 17 have no `observation.json` and their
`refusal.json` records a compile refusal on an unbound lemma (`mmlemma`,
`swlemma`, `BIGNUM_FROM_MEMORY_LT_P521`, `ADK_36_TAC`, `p256k1redlemma`,
`lemma1`, `WORD_NEGMODINV_SEED_LEMMA_16`). Together with the 16 byte-order rows
above, these 33 accepted rows are the known pending self-containment set, with
unchanged accepted digests; the 17 are identity-confirmed (same frozen/gate
bytes as accepted) but lack a recorded observation `CheckedVerdict`. The 23 `-`
rows have verified observation records and the fresh 112 replay on their exact
accepted bytes.

Honest coverage statement: every one of the 283 rows has an explicit evidence
class in `evidence_mapping_283.tsv`. Remaining evidence gaps are limited to the
committed accepted answers of the 33 pending self-containment rows (16 in the
89 DIFF set and 17 in the 167 identity-confirmed set), all documented in prior
receipts; none is newly introduced here and none is hidden.

## 5. Seven construction re-emissions on the final freeze (`4d3458d8`)

All seven were re-emitted sequentially with the final frozen release binaries
through `tools/cap.sh` (3G cap), writing only to scratch; exact commands and
verbatim outputs are in `seven_reemit.sh` and `seven_reemit.out`, and the output
bytes were copied to `reemit/`. The emitter commands are the same route/command
forms recorded in `t11_139_seven_construction_verification.md` §3 (the x86
emitted-tactic rows use the same `emit_x86 --task … --mode answer` invocation
that `capture_emitted_core.sh` uses in its emitter stage):

```text
target/release/emit --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --mode answer --out <out> --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o --query .bench/t11_138_exp/query_arm.bignum_tomont_p384.txt
target/release/emit_x86 --task x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT --mode answer --out <out>
target/release/emit_x86 --task x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT --mode answer --out <out>
target/release/emit_x86 --task x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --mode answer --out <out>
target/release/emit --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --op tomont --mode answer --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o --theorem P_TOMONT_REAL_P384_CORRECT --dev-object-root research/dev-corpus/tomont-real --out <out>
target/release/emit_x86 --task x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT --op tomont --mode answer --query research/dev-corpus/tomont-real/query_bignum_tomont_real_x86_p384.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_x86_p384.o --theorem P_TOMONT_REAL_X86_P384_CORRECT --dev-object-root research/dev-corpus/tomont-real --out <out>
target/release/emit --task arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT --op tomont --mode answer --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p521.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_p521.o --theorem P_TOMONT_REAL_P521_CORRECT --dev-object-root research/dev-corpus/tomont-real --out <out>
```

| Routine (output) | Kind | Bytes | SHA-256 (final freeze) | Freeze `ce512129` bytes / sha256 prefix | Verdict |
|---|---|---:|---|---|---|
| `arm.bignum_tomont_p384` (`tomont_p384.answer`) | answer | 853883 | `b6e8e8e0e10f898df8f7cc39b380a057be16dc569491162c78c08b967d5093a9` | 853883 / `b6e8e8e0…` | byte-identical |
| `x86.bignum_tomont_p384_alt` (`p384_alt.tactic`) | tactic | 822139 | `86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131` | 822139 / `86bafd9c…` | byte-identical (`cmp` to `p384_alt_emitted.tactic` and observation `emitted.answer`) |
| `x86.bignum_tomont_p256_alt` (`p256_alt.tactic`) | tactic | 821745 | `e5407bc871595e128d5156ff9ecf9ab24e83ab82dc8716f571b2d2a8a5b0b019` | 821745 / `e5407bc8…` | byte-identical (`cmp` to `p256_alt_emitted.tactic`) |
| `x86.bignum_tomont_p256` (`p256.tactic`) | tactic | 821641 | `194389dd8607d8e07c1a18e8a45754b55ec31c51ee6befa699804bd3671c00cb` | 821641 / `194389dd…` | byte-identical (`cmp` to `p256_emitted.tactic` and observation `emitted.answer`) |
| `arm.bignum_tomont_real_p384` (`dev_real_p384.answer`) | answer | 853939 | `04b1a911c2804da783f7f87db3ff2604c92c9998edac17cfb77b168f2c4ee5de` | 853939 / `04b1a911…` | byte-identical |
| `x86.bignum_tomont_real_x86_p384` (`x86_p384.answer`) | answer | 821965 | `8260fc0bc7ed134d4484e5bcfac211745f65ee37c52c8775b6281c428e140910` | 821965 / `8260fc0b…` | byte-identical |
| `arm.bignum_tomont_real_p521` (`p521.answer`) | answer | 853708 | `be7fee89fe0e4801b4be245d953dffaf460238541dd47f63e4dbfbd492e4e626` | 853708 / `be7fee89…` | byte-identical |

Verbatim comparison output (`seven_compare.out`): all seven final-freeze
digests equal the T11.139.27 receipt constants; the three x86 tactic files are
`cmp`-identical to the saved `ce512129` measurement files, and the two admitted
ones are `cmp`-identical to their committed observation `emitted.answer` files.

**Dependency-isolation argument.** The seven outputs all use the
forward-Montgomery route (`ROUTE_SELECTION … class=forward-mont` /
`forward-mont-x86`, and the re-emitted bytes contain `BRIDGE_FWD_MONT_REF_TAC`,
`BRIDGE_FINISH_KEEP_TAC`, `BRIDGE_BORROW_FLAG_TAC`, zero `BRIDGE_CMUL_TAC`).
The only closure change from `ce512129` to `4d3458d8` is `tools/bridge_cmul.ml`,
which `route_support_sources` loads only when a tactic contains
`BRIDGE_CMUL_TAC`. Therefore the seven final-freeze outputs are produced by the
same emitter binaries and same loaded bridge sources as on `ce512129`; byte
identity confirms this, and the `ce512129` kernel evidence
(`arm.bignum_tomont_p384`/`dev_real_p384`/`x86_p384`/`p521` `CheckedVerdict`
hyp=0 frees=0 mask=[1,2,3]; three x86 rows `===CLOSED===` with
`EMITTED_SUBGOALS=0`) remains valid. Per the brief no fresh kernel replay of the
seven was required or run.

## 6. Fresh checks performed

- 16 fresh `tools/sealed_capture.sh` compile attempts on the uncovered
  committed accepted byte-order answers (§4.3): 16/16 `compile_refused_unbound`,
  0 kernel runs, 0 caps fired.
- No new HOL Light (Higher-Order Logic) kernel replay was run in this session:
  the 73 accepted bytes and 23 `-` rows retain verified recorded
  `CheckedVerdict` evidence; the 112 earlier fresh replay covers the changed
  frozen/gate emissions; the 16 byte-order accepted answers cannot compile; and
  the seven construction bytes are identical to their kernel-verified
  `ce512129` outputs.
- No cap fired. Any future fresh replay of the 73 retained-evidence accepted
  bytes or the 16 unbound accepted bytes (the latter requires a sanctioned
  prelude/self-containment decision) is a separate item; nothing is assumed
  here.

## 7. Checks (post-work, verbatim)

```text
$ wc -c TODO.md
99442 TODO.md
$ target/debug/todo_index --root .
todo_index: wrote research/todo-index.json (2173435 B) and research/todo-index.md (1304474 B); total=3685 open=2076 done=1609 active=121 open_backlog=1955 archive=1609
$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=99442 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
$ target/debug/todo_index --root . --check
todo_index: OK
$ target/debug/receipt_lint research/receipts
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Evidence blob sizes (largest eight of the new files; every file is below
8,388,608 bytes, `over_8MiB=0`):

```text
853939 research/receipts/t11_139_final_engine_regression_evidence_measurements/reemit/dev_real_p384.answer
853883 research/receipts/t11_139_final_engine_regression_evidence_measurements/reemit/tomont_p384.answer
853708 research/receipts/t11_139_final_engine_regression_evidence_measurements/reemit/p521.answer
822139 research/receipts/t11_139_final_engine_regression_evidence_measurements/reemit/p384_alt.tactic
821965 research/receipts/t11_139_final_engine_regression_evidence_measurements/reemit/x86_p384.answer
821745 research/receipts/t11_139_final_engine_regression_evidence_measurements/reemit/p256_alt.tactic
821641 research/receipts/t11_139_final_engine_regression_evidence_measurements/reemit/p256.tactic
140945 research/receipts/t11_139_final_engine_regression_evidence_measurements/gate_279_final.tsv
```

Final disk/identity/status checks:

```text
/dev/nvme0n1p1  1.3T  1.1T  138G  90% /mnt/1tb_kingston
4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea  research/sealed/frozen.json
d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f  target/release/emit
2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163  target/release/emit_x86
28d63a883328d07b2da97b4a7e931a116d0564ab0d664481cbb8f5612044ef17  tools/bridge_cmul.ml
57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2  tools/bridge_fwd_mont.ml
a24ac4c6c2095e290da5855a404eae5f7a637ba012cc1e8242ae19129a1bef3a  tools/bridge.ml
6b0a728fd42c76fa150f61c8b70de0105de1b88e407a402915b3e3398f2312d1  tools/csat_lib.ml
```

```text
$ git status --short
 M TODO.md
 M research/todo-index.json
 M research/todo-index.md
?? "Tekmerion 898 proof compiler roadmap.md"
?? research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out
?? research/receipts/t11_139_final_engine_regression_evidence.md
?? research/receipts/t11_139_final_engine_regression_evidence_measurements/
?? research/receipts/t11_139_sealed_readiness_classification.md
?? research/receipts/t11_139_sealed_readiness_classification_measurements/
$ git diff --stat
 TODO.md                  | 2 ++
 research/todo-index.json | 8 ++++++--
 research/todo-index.md   | 4 ++--
 3 files changed, 10 insertions(+), 4 deletions(-)
```

Scratch `.bench/t11_139_final_evidence/` and `.bench/t11_139_seven_gate/`
were deleted after evidence extraction; neither exists.

## 8. Files added/changed (working tree; orchestrator commits)

- Modified `TODO.md` — progress lines for T11.139.26 and T11.139.31 (box open);
  99,442 bytes, below the 100,000-byte limit.
- Modified `research/todo-index.json`, `research/todo-index.md` — regenerated with
  `target/debug/todo_index --root .`; `--check` passes.
- Added `research/receipts/t11_139_sealed_readiness_classification.md` and
  `research/receipts/t11_139_sealed_readiness_classification_measurements/`
  (`classification_96_to_5.tsv`, `build_classification.sh`).
- Added `research/receipts/t11_139_final_engine_regression_evidence.md` and
  `research/receipts/t11_139_final_engine_regression_evidence_measurements/`
  (identity pre/post, gate output/TSV, 283-row evidence mapping, observation and
  fresh-check TSVs, seven re-emission script/log/comparison and `reemit/`
  outputs, generator scripts).
- `README.md` and `CHANGELOG.md` were not edited: this work is verification and
  classification evidence with no engine, capability, coverage or product
  change. `research/sealed/frozen.json`, the release binaries, all bridge
  sources, the coverage/admission ledgers and all historical receipts were not
  edited. The two pre-existing files listed in `git status` were not touched.
  Version control remains with the orchestrator.
