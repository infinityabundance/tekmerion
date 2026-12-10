# XCII.416 — assurance controls: a strict gate, the ledger's two sides, and a hand-choice count

**Status.** **Positive result (assurance hardening).** Four controls are closed:
the spec-gate test can no longer skip silently in an assurance run, the ledger
hole is documented as one hole tested from two sides, the hand-choice count is
a reported metric with a tool that refuses a missing count, and the construction
record now says `CHECKED` rather than the stronger `ADMITTED`, with the schema
refusing `ADMITTED` unless an admission record exists.

**Date.** 10 December 2026. **Queue items.** T11.70.5, T11.70.6, T11.70.7,
T11.70.8.

**Scope.** `tests/spec_gate_controls.rs`, `tests/evidence_lifecycle.rs`,
`research/axis-a/construction-records/**`, `tools/hand_choices.py`,
`research/CLAIMS.md` (append-only row), `TODO.md` (T11.70.5–.8) and this
receipt. The authoritative `research/axis-a/evidence-dimensions.csv`,
`coverage.csv`, `coverage-summary.json`, `src/**`, `research/specs/**`,
`research/sealed/**` and the target proof files are **not** edited.

## 1. A control that can skip is not a control (T11.70.5)

`tests/spec_gate_controls.rs` now chooses its behaviour from
`TEKMERION_SPEC_GATE_STRICT`:

| value | mode | missing stamped image |
|---|---|---|
| unset, `""`, `0`, `false`, `lenient` | lenient (default) | prints `SKIP (lenient)` with the reason and skips the executable half |
| `1`, `true`, `strict` | strict | panics: `FAIL (strict): no stamped HOL Light image found` |
| anything else | refused | an unrecognised value panics rather than silently downgrading to a skip |

`$HOL_LIGHT_DIR`, when set, is authoritative. A wrong explicit path is a missing
image; it is not silently replaced by `.bench/hol-light-stamp3` behind the
caller's back.

The sealed/release/assurance path must use the strict command (the GitHub
`tests` job is deliberately offline and has no HOL image, so it keeps the
lenient default):

```text
TEKMERION_SPEC_GATE_STRICT=1 tools/cap.sh 12G -- \
    cargo test --offline --test spec_gate_controls -- --test-threads=1
```

The mode switch is itself tested:

* `the_strict_mode_switch_parses_only_documented_values` — every documented
  spelling, and `yes`/`on` are refused;
* `strict_mode_fails_when_the_image_is_absent` (`#[should_panic]`) — strict with
  no image is a hard failure;
* `lenient_mode_skips_when_the_image_is_absent` — the same absence returns
  `None`, an explicit skip;
* `the_mode_switch_is_wired_to_the_environment` — re-runs the test binary with
  `HOL_LIGHT_DIR` set to a path that does not exist: strict exits non-zero with
  `FAIL (strict)`, lenient exits zero with `SKIP (lenient)`.

The source-string test is relabelled **TEMPORARY SOURCE GUARD — not a proof**.
It detects the removal of a line; it does not establish that the gate behaves
as the line suggests. The behavioural tests remain the evidence when the image
is present, and all of their assertions are kept.

## 2. The ledger hole, tested from both sides (T11.70.6)

The hole was already covered on both sides. The tests are named:

* **side 1 (fabrication)** — `a_fabricated_policy_promotion_is_refused`: an
  unknown policy id (`invented-policy-v1`) plus an arbitrary reason is refused
  by name (`unknown-policy:invented-policy-v1`).
* **side 2 (bare flip)** — `a_synthetic_no_to_yes_promotion_is_refused`: a bare
  column edit flips `independently_constructed` from `no` to `yes` with no cited
  evidence and `--check-dimensions` refuses it, naming
  `demo.SYNTHETIC_CORRECT:independently_constructed:no->yes:no-policy-difference`.

They are one hole, not two: side 2 proves the column cannot be edited, side 1
proves a fabricated policy cannot authorise the same edit. Removing either test
leaves the other side open, so each is required by the suite. The pairing is
documented in the module header and immediately above the two tests in
`tests/evidence_lifecycle.rs`.

## 3. `hand_choices` as a reported metric (T11.70.7)

`tools/hand_choices.py` reads every record in
`research/axis-a/construction-records/`, prints one row per record and the
total, and exits 1 on a record without a usable count. The count is read from
`hand_choices.count` and cross-checked against
`len(premises) + len(terminal_stitch_facts)`; it is never inferred.

Committed output:

```text
hand_choices: research/axis-a/construction-records
x86 madd: 18  (12 premises + 6 terminal-stitch facts; task x86.bignum_madd.BIGNUM_MADD_CORRECT)
TOTAL: 18 hand choices across 1 record(s) (12 premises + 6 terminal-stitch facts)
note: this counts chosen premises and terminal stitch facts, not proof size; a zero-hand-choice row is the level-3 claim.
```

A record with the `count` removed is refused (exit 1):

```text
hand_choices: FAIL: x.json: hand_choices has no count (the count is never inferred)
hand_choices: FAIL: 1 record(s) without a usable count
```

A genuine zero count is reported as `0`, not as missing data:

```text
demo zero: 0  (0 premises + 0 terminal-stitch facts; task demo.zero.DEMO_CORRECT)
TOTAL: 0 hand choices across 1 record(s) (0 premises + 0 terminal-stitch facts)
note: this counts chosen premises and terminal stitch facts, not proof size; a zero-hand-choice row is the level-3 claim.
```

`research/CLAIMS.md` has the append-only row: `x86 madd: 18`, total 18, and the
statement that a zero-hand-choice row is the level-3 claim. The count measures
**chosen premises, not proof size**.

The record now carries `hand_choices.count = 18`; the schema requires the field
and describes a zero count as the level-3 claim.

## 4. Record wording: `CHECKED`, not `ADMITTED` (T11.70.8)

The construction record's `sealed_verdict.status` was `ADMITTED` while the
ledger row is `currently_admissible: no` and strict admission refused the row.
The value is now **`CHECKED`**, the promotion-ladder name for a sealed
`CheckedVerdict`.

The schema (`research/axis-a/construction-records/schema.json`) now declares,
inside `sealed_verdict`:

```json
"allOf": [
  {
    "if": {
      "properties": {"status": {"const": "ADMITTED"}},
      "required": ["status"]
    },
    "then": {"required": ["admission_record"]}
  }
]
```

so `ADMITTED` without an `admission_record` is refused. The new test
`the_schema_refuses_admitted_without_an_admission_record` checks the committed
record, a copy whose status is `ADMITTED` with no admission record (refused),
and a copy with the record (accepted). It uses the `jsonschema` package when it
is installed and otherwise applies the one conditional read from the schema
file; no status or count is hand-typed into the test.

The `session` field is left as genuinely unknown and says so: the receipts
record the commit `a251ad7531a097599fc778e542cf19f3f9b4b928`, its author and
date (XCII.411 §1), but no distinct session identifier. The commit is the
evidence; no attribution is invented. The record's wording now states exactly
that instead of the bare `not recorded in the receipts`.

## 5. Verification

Memory before the runs (`free -g`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          21          78           0          25         103
Swap:            125           0         125
```

All commands ran through `tools/cap.sh` with **12G** (not raised). The spec-gate
run and the ledger run are sequential; no two builds overlap.

```text
$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --test evidence_lifecycle -- --test-threads=1
...
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.39s

cap.sh: group=89226 rc=0 sampled_group_peak_rss_kb=82024 max_process_vmhwm_kb=78908
```

```text
$ tools/cap.sh --timeout 2400 12G -- cargo test --offline --test spec_gate_controls -- --test-threads=1
...
running 8 tests
test lenient_mode_skips_when_the_image_is_absent ... ok
test mode_switch_probe ... ok
test spec_gate_closes_word_atom_and_path_escapes ... ok
test spec_gate_refutes_r2_witnesses_r3_and_refuses_m16 ... ok
test spec_gate_source_keeps_the_full_domain_and_the_assurance_cap ... ok
test strict_mode_fails_when_the_image_is_absent - should panic ... ok
test the_mode_switch_is_wired_to_the_environment ... ok
test the_strict_mode_switch_parses_only_documented_values ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 19.75s

cap.sh: group=86965 rc=0 sampled_group_peak_rss_kb=140760 max_process_vmhwm_kb=128752
```

```text
$ tools/cap.sh --timeout 1200 12G -- cargo clippy --offline --test evidence_lifecycle --test spec_gate_controls -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.05s
cap.sh: group=89696 rc=0 sampled_group_peak_rss_kb=49816 max_process_vmhwm_kb=27636
```

`rustfmt --edition 2021 --check` is clean on both changed test files. The
spec-gate suite includes the real gate run against the stamped image (the
behavioural tests); the peak observed was about 141 MB, far below the 12G cap,
so no cap had to be raised.

## 6. Files changed

* `tests/spec_gate_controls.rs` — strict/lenient mode, the mode-switch tests,
  and the source guard labelled temporary.
* `tests/evidence_lifecycle.rs` — the two-sided pairing documented by name, and
  the schema test for `CHECKED`/`ADMITTED`.
* `research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json`
  — `status: CHECKED`, `hand_choices.count: 18`, the session wording.
* `research/axis-a/construction-records/schema.json` — required count, the
  `ADMITTED` conditional, and the `admission_record` field.
* `tools/hand_choices.py` — the metric tool.
* `research/CLAIMS.md` — the append-only hand-choice row.
* `TODO.md` — T11.70.5–.8 marked complete.
