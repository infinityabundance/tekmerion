# XCII.754 — T11.118.17 receipt quality checks: count arithmetic and acronym expansion

T11.118.17 (P1). Corrected the count error in the DSFB (residual-directed
discovery) receipt `research/receipts/xcii744-dsfb-discovery.md`, expanded the
DSFB acronym on first use in XCII.744 and the related DSFB receipts, and added
two fail-closed receipt-quality rules to `tools/receipt_lint.py` with
positive/negative tests in `tests/receipt_lint.rs` and the lint's built-in
self-test.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit
  `64677ca6bede39040860f7869106ffd9e110653d` (`64677ca6`)
- supersedes: []
- superseded_by: null
- Task: T11.118.17 (P1)
- Related: `AGENTS.md` §4/§7b/§8, `research/receipts/README.md`,
  `research/receipts/xcii744-dsfb-discovery.md`,
  `research/receipts/xcii744-dsfb-discovery-evidence.json`,
  `research/fixtures/dsfb-discovery/folded_correction.relationships`,
  `tools/receipt_lint.py`, `tests/receipt_lint.rs`

Repository state line generated with `tools/receipt_state.sh` before this
receipt was added:

```text
base=64677ca6bede39040860f7869106ffd9e110653d branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Result in one line

The XCII.744 sentence claiming "twelve other typed decoys" was inconsistent
with its own 15-candidate breakdown (5 adopted + 10 non-accepted): the corrected
text states the five adopted relationships plus the other nine non-accepted
candidates, i.e. 10 non-accepted candidates: 1 false-but-relevant, 1
not-entailed, 2 certified-irrelevant, 6 typed class/invalid refusals; DSFB is
expanded on first use in XCII.744 and related receipts; `tools/receipt_lint.py`
now fails on non-summing explicit count breakdowns and on unexpanded key
acronyms while pinning 13 historical receipts by SHA-256 allowlist, and all
tests/checks are green.

## 2. Count correction in XCII.744

The evidence file `research/receipts/xcii744-dsfb-discovery-evidence.json` has
`candidates` length 15 with status counts `adopted=5`, `refused=8`,
`irrelevant=2`; the fixture `folded_correction.relationships` declares
`count=15` and 15 `relationship=` lines. The breakdown in the XCII.744 files
table is:

```text
15 typed candidates: 5 required valid relations, 1 false-but-relevant, 1 not-entailed, 2 certified-irrelevant, 6 typed class/invalid refusals
```

The non-accepted candidates are `c0` (`false_under_facts`), `c14`
(`not_entailed`), `c1`/`c2` (certified irrelevant), and `c3`,`c4`,`c5`,`c6`,
`c12`,`c13` (typed-class/invalid refusals), totalling 10. The earlier phrase
"refuses relevant-but-false `c0` ... and twelve other typed decoys" counted
wrongly against the 15-candidate fixture (it would imply 13 non-accepted); the
receipt now says:

```text
refuses relevant-but-false c0 (c = 0, dot 1/1) and the other nine non-accepted
candidates (10 of the 15 typed candidates are non-accepted: 1 false-but-relevant,
1 not-entailed, 2 certified-irrelevant, 6 typed class/invalid refusals)
```

No evidence file, fixture, certificate digest or pinned hash was changed.

## 3. Acronym expansion and historical allowlist

`DSFB` is now expanded on first use as `residual-directed discovery (DSFB)`
(the gloss used by `src/tools/residual.rs`) in:

- `research/receipts/xcii744-dsfb-discovery.md` (title)
- `research/receipts/xcii64-closed-loop.md` (§E heading)
- `research/receipts/xcii289-madd-dsfb-ablation.md` (title)
- `research/receipts/xcii462-failure-ir.md` (§1 boundary)
- `research/receipts/xcii498-dsfb-discovery.md` (title)
- `research/receipts/xcii734-incremental-dsfb.md` (title)
- `research/receipts/xcii735-sealed-performance-gate.md` (first use)
- `research/receipts/xcii737-tiered-exact-arith.md` (first use)
- `research/receipts/xcii738-bounded-parallel.md` (first use)
- `research/receipts/xcii739-lifecycle-perf.md` (first use)

`research/receipts/xcii62-residual-discovery.md` already had
`residual-directed discovery (DSFB)`. Thirteen older receipts that mention
DSFB only in passing are exempt in `ACRONYM_ALLOWLIST` by exact SHA-256
(including the hash-pinned `xcii721-sealed-check-profiling.md`); editing any of
them invalidates the allowlist and re-triggers the check. Receipts carrying an
explicit `<!-- receipt-quality-lint: corrected -->` or `receipt-quality-lint:
corrected` erratum are also exempt from the new rules.

## 4. Lint rules and tests

`tools/receipt_lint.py` (T11.64.10 state claims retained) adds:

- **count arithmetic:** a prose line or markdown table cell of the form
  `N <noun>: k1 <label>, k2 <label>, ...` (digits or number words, with `,`,
  `;`, `and`, or `+` separators) is parsed; if every item is parseable and the
  sum differs from `N` the receipt is refused with `count-sum:<stated>!=<got>`.
  Fenced blocks and inline code are ignored; a total smaller than a single
  item count is treated as non-summary prose and skipped.
- **acronym expansion:** the first prose occurrence of a key acronym (`DSFB`)
  must be accompanied on the same or immediately preceding line by its accepted
  expansion; inline/fenced code and identifiers such as
  `TEKMERION_DSFB_BASELINE` are ignored; unexpanded use is refused with
  `acronym-undefined:DSFB`.
- **exemptions:** `QUALITY_CORRECTION` errata markers and the SHA-256-pinned
  `ACRONYM_ALLOWLIST` described in §3.

`tests/receipt_lint.rs` adds five Rust tests (`count_match_is_accepted`,
`count_mismatch_is_refused`, `defined_acronym_is_accepted`,
`undefined_acronym_is_refused`, `acronym_erratum_marker_is_accepted`) plus the
self-test; `--self-test` grew from 11 to 19 cases including count-word
matching, mismatch refusal, acronym definition/refusal, erratum marker, inline
code and allowlist cases.

## 5. Checks (actual outputs)

```text
$ python3 tools/receipt_lint.py --self-test
...
receipt_lint self-test ok: 19 cases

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
(rc=0)
```

The Rust test harness was compiled directly (the test file imports only std)
under `tools/cap.sh 2G` because a full `cargo test --test receipt_lint` attempted
to rebuild the large crate library and hit the 4G address-space cap with
`rustc-LLVM ERROR: out of memory` while available host memory was 13 GB:

```text
$ CARGO_MANIFEST_DIR=/mnt/1tb_kingston/Tekmerion tools/cap.sh --timeout 120 2G -- \
    rustc --edition 2021 --test tests/receipt_lint.rs -o /tmp/receipt_lint_test
cap.sh: group=2899982 rc=0 sampled_group_peak_rss_kb=14544 max_process_vmhwm_kb=16744 elapsed_s=0.313

$ /tmp/receipt_lint_test --nocapture
running 11 tests
test self_referential_head_line_is_refused ... ok
test acronym_erratum_marker_is_accepted ... ok
test defined_acronym_is_accepted ... ok
test count_match_is_accepted ... ok
test canonical_state_line_is_accepted ... ok
test self_test_passes ... ok
test hand_typed_no_commit_claim_is_refused ... ok
test count_mismatch_is_refused ... ok
test undefined_acronym_is_refused ... ok
test fenced_quoted_output_is_accepted ... ok
test committed_ledger_is_clean ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.61s
```

Derived-report refresh and checks plus Python tests:

```text
$ python3 tools/marginal_cost.py
marginal_cost: accepted=279/898 windows=9 measured_receipts=60 measured_kernel_sessions=2737 measured_elapsed_s=105424.339 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: wrote research/axis-a/marginal-cost.json bytes=490373
marginal_cost: wrote research/axis-a/marginal-cost.md bytes=48449

$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (39539 bytes), research/dashboard.json (66856 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619

$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)

$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=60 measured_kernel_sessions=2737 measured_elapsed_s=105424.339 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md

$ tools/cap.sh --timeout 300 4G -- python3 -m unittest tests.test_marginal_cost -q
Ran 7 tests in 12.134s
OK
cap.sh: group=2912980 rc=0 sampled_group_peak_rss_kb=120928 max_process_vmhwm_kb=75396 elapsed_s=12.176

$ tools/cap.sh --timeout 300 4G -- python3 tools/test_research_dashboard.py -q
Ran 11 tests in 3.847s
OK
cap.sh: group=2918657 rc=0 sampled_group_peak_rss_kb=91920 max_process_vmhwm_kb=49196 elapsed_s=3.891
```

## 6. Blob sizes

Committed implementation/derived paths checked against the 8 MiB limit:

```text
$ git ls-files -s -- tools/receipt_lint.py tests/receipt_lint.rs \
    research/receipts/xcii64-closed-loop.md research/receipts/xcii289-madd-dsfb-ablation.md \
    research/receipts/xcii462-failure-ir.md research/receipts/xcii498-dsfb-discovery.md \
    research/receipts/xcii734-incremental-dsfb.md research/receipts/xcii735-sealed-performance-gate.md \
    research/receipts/xcii737-tiered-exact-arith.md research/receipts/xcii738-bounded-parallel.md \
    research/receipts/xcii739-lifecycle-perf.md research/receipts/xcii744-dsfb-discovery.md \
    research/axis-a/marginal-cost.json research/axis-a/marginal-cost.md \
  | awk '{print $2" "$4}' | git cat-file --batch-check='%(objectsize) %(rest)' | sort -rn
490373 research/axis-a/marginal-cost.json
48449 research/axis-a/marginal-cost.md
24905 research/receipts/xcii738-bounded-parallel.md
23723 research/receipts/xcii737-tiered-exact-arith.md
23490 tools/receipt_lint.py
22381 research/receipts/xcii734-incremental-dsfb.md
19807 research/receipts/xcii744-dsfb-discovery.md
19772 research/receipts/xcii735-sealed-performance-gate.md
18626 research/receipts/xcii289-madd-dsfb-ablation.md
17126 research/receipts/xcii64-closed-loop.md
14866 research/receipts/xcii739-lifecycle-perf.md
12037 research/receipts/xcii462-failure-ir.md
10419 research/receipts/xcii498-dsfb-discovery.md
7940 tests/receipt_lint.rs
```

All are below 8,388,608 bytes; no proof, object, `.bench` or frozen artifact
path is included.

## 7. Proof access, scope and claims

```text
$ python3 tools/proof_access.py status | grep -E '"locked"|"content_read"'
  "content_read": false,
  "locked": true
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

No proof file or `.bench` proof tree was read or listed; exposure log remains
0 lines. No `src/**`, frozen manifest, coverage cell, reserve population or
kernel artifact changed. No coverage, reserve, admission, soundness, HOL/kernel
timing or external-evidence claim is made. The corrected XCII.744 statements
and lint rules are documentation/tooling changes only.
