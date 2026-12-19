# XCII.761 — T11.117.13 pipeline red-team suite and permanent refusals

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.117.13 (P0)
- Related: `AGENTS.md` §4/§7b/§8/§9,
  `research/decisions/0021-redteam-pipeline-permanent-refusals.md`,
  `research/decisions/0014-sealed-safe-acceleration-architecture-and-cache-policy.md`,
  `research/decisions/0016-self-containment-admission-condition.md`,
  `research/decisions/0019-kernel-attempt-budget-and-information-logging.md`
- supersedes: []
- superseded_by: null

Repository state line generated with `sh tools/receipt_state.sh` before this
receipt was added:

```text
base=578ba88b63b42a6ed7b966737f974902f5fd216e branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Result in one line

Added a deterministic stdlib-only red-team suite `tools/redteam_pipeline.py`
that executes 109 concrete adversarial attacks with temporary fixtures across
seven required categories (`malformed_objects`, `spoofed_specs_transcripts`,
`crafted_helper_libraries`, `marshal_unsafe_payloads`, `mismatched_conclusions`,
`poisoned_caches_manifests_env`, `cross_worker_paths`); all 109 are refused,
permanent regression tests are in `tests/test_redteam_pipeline.py`, and the
generated report is reproducible with `--check`. Minimal targeted Python/shell
fail-closed fixes closed the gaps the red-team found. No coverage, admission,
reserve, soundness or kernel claim is made or changed; no OTS-anchored or
frozen-engine file was modified or refrozen; proof exposure remains 0 lines.

## 2. Files added or modified

| path | role | bytes | sha256 |
|---|---|---:|---|
| `tools/redteam_pipeline.py` | deterministic red-team suite and report generator/`--check` | 93634 | `e38a684a20b4c48db4e6cb08dfb678dcbb663b3ad5c6d6ff32b0101cb6a5d205` |
| `tests/test_redteam_pipeline.py` | permanent refusal regression tests and required attack-family assertions | 11812 | `6255875705a62bc6135fa0a37538cc332fe4fd3a199354337e38ce90f8b3e0e8` |
| `research/axis-a/redteam-pipeline.json` | machine-readable generated attack report (109 attacks) | 108757 | `1f6865de2b87026e4502fb1f37f8e315b3d1024bf71f4c0eafb8dbfa9a67b79d` |
| `research/axis-a/redteam-pipeline.md` | human-readable generated attack report | 32643 | `b323840ec5a6f90aca33023e832c58a9de260ec6f83de59f17fc6acec7e8a816` |
| `research/decisions/0021-redteam-pipeline-permanent-refusals.md` | decision record for the permanent red-team gate and fail-closed fixes | 5213 | `64611382def716659f7547ab890912e010eb2a3fbf329d811e530fb603bf593f` |
| `tools/answer_version.py` | refuse multiple/conflicting verdict lines, repeated verdict fields, and ambiguous JSON keys | 15943 | `8067633853ea43ef8fea53f462cc82d316cdec16734111e220320691982f92e5` |
| `tools/answer_self_containment.py` | refuse unsafe OCaml constructs and non-UTF-8/NUL binary answer/query payloads | 27544 | `cd3ad48c85292adaf77211550a0b2fc25953d0a45d71ab1761a8e3556c14682d` |
| `tools/evidence_dimensions.py` | refuse duplicate `===VERDICT===`, `CheckedVerdict` and sealed-banner lines | 406613 | `ecf9988b7bc95cb4904eab94baf3f8dbfc5a42f8b92a4ae7587c6c956041b6b5` |
| `tools/acceleration_policy.py` | also refuse `FDS`/`FDS_HOME`/`FDS_PATH` environment variables | 50648 | `145e3da49b0210410a9d94c5e23e28a660ecd2cddef92da531922c817781ec07` |
| `tools/sealed_clean_capture.py` | identifier/env/PATH/forbidden-path guards, ELF + object-digest validation before capture, sanitized compiler env | 64815 | `f93726291691021d0522f647291bf832f6d7f37c9c4241fae6575fe443939aff` |
| `tools/sealed_clean_batch.py` | resolve symlinks in cross-worker descriptor path overlap checks | 30094 | `f9261ae42ade968b130d38a3bfa4a32445dbcb678668061db797873f02113d16` |
| `tools/sealed_spend_gate.py` | refuse object/query paths resolving outside the repository root | 19948 | `98e5719b33ca35fa00539712067549d4b5b6a380367fa5754872dd29981ec6f9` |
| `tools/sealed_guard.sh` | refuse symlinked/resolved proof-source and forbidden-tree object/lemma/query paths | 9229 | `d1dfd6aaaa6d1bbb662e3c4f40f3f114c6b4feb70454721e03c8f455a4c434ae` |
| `tools/sealed_jail.sh` | refuse resolved proof-source/forbidden-tree object and query staging paths | 13902 | `0aba10c58954b19b0f340245c7242ac460c9399e595c84a82f5411be73b022d5` |
| `research/receipts/xcii761-redteam-pipeline-permanent-refusals.md` | this receipt | — | — |

No coverage/evidence ledger, reserve count/ledger, OTS-anchored file, sealed
manifest/freeze attestation/image file, `TODO.md`, or existing receipt was
modified. No Rust/OCaml frozen-engine file was changed and no refreeze was
required.

## 3. Method and results

The suite runs each attack against the real Python/shell surface using only
temporary fixtures (no network, no cargo/HOL/OCaml compile, no kernel, no
repository writes). Each result records id, category, target, attack, expected
refusal, command template, actual rc/outcome, refused flag and a whitespace-
normalized evidence excerpt plus its SHA-256. Attacks in the suite include:
malformed synthetic ELF objects (truncated, empty, wrong magic, wrong arch,
wrong type, truncated section table, digest mismatch) refused before any
library/compile/kernel step; forged/duplicate verdicts and duplicate fields,
wrong theorem/object/answer/conclusion/mask/hyp/frees, missing structured
lines, prose success markers, mismatched frozen statements and duplicate
expected digests; crafted helper libraries (marker, `Marshal.from_string`,
dev opt-in outside corpus), extra OCaml modules, env injection
(`LD_PRELOAD`, `OCAMLPATH`, `FDS_HOME`, `MONT_HELP_PATH`, PATH shadowing),
malicious arguments, injected identifiers/task ids, forbidden object/answer/
statement paths, and symlinked guard/jail paths; `Marshal`, `Obj`, `Dynlink`,
toplevel directives, binary/non-UTF-8 payloads, poisoned plugins and prohibited
env tokens; mismatched conclusion/answer/object/hyp/mask values, ambiguous
verdict/banner lines and claim-anchor mismatches; tampered instruction-sim and
lemma cache content/digests/context keys, modified image manifest/freeze digest
temp copies, image audit freeze mismatch, committed meta-pin mismatch, freeze
attestation digest-pin mismatch, poisoned frozen descriptor, unregistered
route, missing/conflicting/unlimited/zero/boolean attempt budgets, overspend
ledger, poisoned FDS env and malformed reserve; cross-worker traversal,
overlap, duplicate ids, symlinked workdirs, bad CLI batch ids, isolation
overlaps/channels/shared temp dir, and path escape/forbidden proof paths.

Counts derived from `research/axis-a/redteam-pipeline.json`:

```text
COUNTS {"by_category": {"crafted_helper_libraries": {"attacks": 23, "not_refused": 0, "refused": 23}, "cross_worker_paths": {"attacks": 16, "not_refused": 0, "refused": 16}, "malformed_objects": {"attacks": 7, "not_refused": 0, "refused": 7}, "marshal_unsafe_payloads": {"attacks": 13, "not_refused": 0, "refused": 13}, "mismatched_conclusions": {"attacks": 11, "not_refused": 0, "refused": 11}, "poisoned_caches_manifests_env": {"attacks": 21, "not_refused": 0, "refused": 21}, "spoofed_specs_transcripts": {"attacks": 18, "not_refused": 0, "refused": 18}}, "not_refused": 0, "refused": 109, "total": 109}
ALL_REFUSED True
```

| category | attacks | refused | not refused |
|---|---:|---:|---:|
| `malformed_objects` | 7 | 7 | 0 |
| `spoofed_specs_transcripts` | 18 | 18 | 0 |
| `crafted_helper_libraries` | 23 | 23 | 0 |
| `marshal_unsafe_payloads` | 13 | 13 | 0 |
| `mismatched_conclusions` | 11 | 11 | 0 |
| `poisoned_caches_manifests_env` | 21 | 21 | 0 |
| `cross_worker_paths` | 16 | 16 | 0 |

## 4. Verification commands and actual outputs

New permanent red-team tests:

```text
$ python3 -m pytest tests/test_redteam_pipeline.py -q
......                                                                           [100%]
6 passed, 120 subtests passed in 6.73s
```

Touched existing focused tests:

```text
$ python3 -m pytest tests/test_answer_version.py tests/test_answer_self_containment.py tests/test_self_containment_admission.py tests/test_sealed_verdict_wording.py -q
........................................                                                     [100%]
40 passed in 18.81s
$ python3 -m pytest tests/test_sealed_clean_batch.py tests/test_sealed_spend_gate.py -q -k "not real_public"
............                                                                                 [100%]
12 passed, 1 deselected in 0.09s
$ python3 -m pytest tests/test_acceleration_policy.py -q -k "environment_variable or cli_validate or poisoned_caches or modified_image_manifests or cross_worker or shared_temp_directory or cross_task_cache or prohibited_theorem_names"
........                                                                                     [100%]
8 passed, 5 deselected in 0.15s
$ python3 -m pytest tests/test_attempt_budget.py -q -k "sealed_spend_gate_budget_hook_integration or protocol_validation"
..                                                                                           [100%]
2 passed, 7 deselected in 0.05s
$ sh tools/sealed_guard.sh --self-test
sealed_guard: self-test ok object-ok verdict=allow
sealed_guard: self-test ok ml-object verdict=refuse
sealed_guard: self-test ok proof-lemmas verdict=refuse
sealed_guard: self-test verdict=pass cases=3
```

Report generation/check:

```text
$ python3 tools/redteam_pipeline.py --write
redteam_pipeline: wrote research/axis-a/redteam-pipeline.json (108757 bytes) and research/axis-a/redteam-pipeline.md (32643 bytes) attacks=109 refused=109 not_refused=0 all_refused=true
$ python3 tools/redteam_pipeline.py --check
redteam_pipeline: OK attacks=109 refused=109 not_refused=0 all_refused=true json=research/axis-a/redteam-pipeline.json md=research/axis-a/redteam-pipeline.md
```

Self-containment report and repository checks:

```text
$ python3 tools/answer_self_containment.py --check
answer_self_containment: OK accepted=279 self_contained=246 unbound_rows=33 distinct_unbound=12
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=62 measured_kernel_sessions=2748 measured_elapsed_s=105504.033 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Proof exposure status and log:

```text
$ python3 tools/proof_access.py status | grep -E '"locked"|"content_read"'
"content_read": false,
  "locked": true,
      "locked": true,
      "locked": true,
      "locked": true,
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Blob-size check over all touched deliverable files (receipt itself also below
the limit):

```text
$ python3 -c '<size check over all touched files>'
paths 14 max_bytes 406613 limit 8388608 all_under_limit True
paths 15 max_bytes 406613 limit 8388608 all_under_limit True
```

Working-tree status at receipt capture time:

```text
$ git --no-optional-locks status --short
 M tools/acceleration_policy.py
 M tools/answer_self_containment.py
 M tools/answer_version.py
 M tools/evidence_dimensions.py
 M tools/sealed_clean_batch.py
 M tools/sealed_clean_capture.py
 M tools/sealed_guard.sh
 M tools/sealed_jail.sh
 M tools/sealed_spend_gate.py
?? research/axis-a/redteam-pipeline.json
?? research/axis-a/redteam-pipeline.md
?? research/decisions/0021-redteam-pipeline-permanent-refusals.md
?? research/receipts/xcii761-redteam-pipeline-permanent-refusals.md
?? tests/test_redteam_pipeline.py
?? tools/redteam_pipeline.py
```

## 5. Limits and claims

- The suite and report are tooling/refusal tests over temporary synthetic
  fixtures. They are not HOL kernel soundness proofs, admission decisions, or
  coverage/reserve claims; official coverage remains 279/898 accepted and 619
  unsupported.
- No OTS-anchored file, reserve ledger, sealed manifest/freeze attestation/
  image file, coverage/evidence ledger, `TODO.md`, or frozen-engine Rust/OCaml
  binary was modified; no engine refreeze was performed because every gap found
  was in Python/shell tooling.
- No repository `.bench` proof tree, `.bench/ml_files` or `.bench/toplevel-thms`
  path was read, listed, chmodded or written; the proof exposure log remains
  0 lines and `content_read` is false. The suite names forbidden path fragments
  only as synthetic non-existent temporary paths to test refusal.
- `research/axis-a/redteam-pipeline.json` and `.md` are deterministic generated
  reports (`--check` byte-identical); all per-attack evidence excerpts and
  hashes are in the JSON report.
