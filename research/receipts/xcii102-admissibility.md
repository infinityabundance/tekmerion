# XCII.102 — Evidence admissibility fails closed (T11.1), scalability arithmetic corrected (T11.8.2), five-workstream map (T11.0.1)

Date: 5 December 2026. Tree: `staging` at `b0d500467cc6b70ac20b7c33df85d263eb4f8a8e`
(the parent of this commit). No `src/**` change.

This receipt covers three items and reports each separately. Every number below
is copied from a command run recorded here or from a committed file; nothing is
hand-typed. The machine-readable outputs are under `.bench/xcii102/` (git-ignored)
and the committed inputs are named in each section.

## 0. Environment and resource cap

Verbatim `free -g` immediately before the harness run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          34           3           1          87          91
Swap:            125           0         125
```

Cap for this task = `min(12G, available/3) = min(12G, 91/3 GB = 30G) = 12G`. Every
build/proof/re-emission ran through `tools/cap.sh 12G`. One build at a time. No
network. The harness (`nonregress.py`) peaked at
`sampled_group_peak_rss_kb=207200` (`max_process_vmhwm_kb=185304`) and took **62 s**.

---

# A. T11.1 — evidence admissibility fails closed

## A.1 The conjunction (what `currently_admissible` now means)

```
admissible(e) ⇔ valid_proof(e) ∧ artifact_bound(e) ∧ statement_bound(e)
                ∧ dependencies_valid(e) ∧ ¬revoked(e)
```

Value rule (three-valued AND, implemented as `and3()` in
`tools/evidence_dimensions.py`):

- `yes` **only** if every conjunct is `yes`;
- `no` if any conjunct is `no`;
- otherwise `unknown`, with a reason listing each non-`yes` conjunct.

`unknown` is a legitimate, honest result. It is never promoted to `yes`. The
generator previously set `currently_admissible = yes` for every row and treated
`construction = generated` as independent construction. Both are fixed. There is
no `--control-assume-yes` escape hatch in the committed generator.

Each derivation and its committed evidence:

| Conjunct | `yes` requires | Evidence file | Result (253 rows) |
|---|---|---|---|
| `valid_proof` | row is `official_accepted` **and** a dependency-closed replay row has `status: PASS` | `coverage.csv`, `xcii25-dependency-closed-replay.json` | `yes=253` |
| `artifact_bound` | `artifact-bindings.csv` row whose recorded `object_sha256` equals the live `sha256sum` of the object | `research/axis-a/artifact-bindings.csv` + the object on disk | `yes=253` |
| `statement_bound` | adjudicated conclusion digest == expected statement digest | **absent** (see A.3) | `unknown=253` |
| `dependencies_valid` | replay row `PASS`, `axiom_mask_ids = [1,2,3]`, `nhyps = 0`, `nfrees = 0` | `xcii25-dependency-closed-replay.json` | `yes=253` |
| `revoked` (¬) | **not** named in a supersession/revocation event; `revoked = yes` means named | `research/receipts/supersession-events.json` | `revoked no=253` |
| `independently_constructed` | independent-construction **protocol** evidence (A.4) | **absent** (see A.4) | `unknown=253` |
| `currently_reproducible` | a `current-emission.csv` row with `matches = yes` (A.2) | `research/axis-a/current-emission.csv` | `yes=253` |

The `dependency_closed` CSV column is the `dependencies_valid` conjunct; the
column name is kept for continuity with earlier receipts, and the generator's
reason text names it `dependencies_valid`. Two conjuncts that were previously
implicit are now explicit columns with reasons: `valid_proof` (`yes` only for
`official_accepted` rows with a `PASS` replay) and `revoked`.

Consequence: because `statement_bound` is `unknown` for every row and no other
conjunct is `no`, **`currently_admissible` is `unknown` for all 253 rows and `yes`
for none**. That is the correct fail-closed answer, not a failure.

The generator also *refuses to run* (`return 1`) if any accepted task is named in
the supersession/revocation events, so no revoked row can silently be reported
admissible.

## A.2 `currently_reproducible` — current emission, not audit/replay agreement

Harness command, run with the actual output captured verbatim:

```
$ CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 3600 12G -- python3 .bench/xcii39/nonregress.py
accepted_rows=253
audit_entries_matching_rows=253
missing_from_audit=0 []
emitted_and_compared=253
MATCH=249
MISMATCH=4
  arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT
    want=6a111aeca4bd365d87da6e24ae904732f0ae1cb87f762ad0e64b77a3372f93f6
    got =990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1
  arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT
    want=3523564a9b84717cbf943dbe17e6ef58e46c8bfccf4dd10015f6d62a96339ff0
    got =e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b
  arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT
    want=c726f93a51aa49f073557b56a81dedf351c2918eaccf94d61a84a40feb4b9eb8
    got =b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae
  arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT
    want=04025ca8e3600a7a7deb42efa388b391af687cf2b42171a5ca8bf8980ed92926
    got =0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430
EMIT_FAILED=0
cap.sh: group=591270 rc=1 sampled_group_peak_rss_kb=207200 max_process_vmhwm_kb=185304
```

Coverage and why the 4 rows are not regressions: the harness re-emits with
`--mode answer`, which for the four ARM `p25519` tasks is a **different
serialisation** from the audited `inlined_answer` artefact (documented in XCII.87).
The harness reports their `--mode answer` bytes, which do not equal the audit.
Those four are covered instead by the XCII.30 live identity path, which re-emits
each task's `inlined_answer` from the current tree and asserts the audit hash:

```
$ TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii102/p25519-4.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii102/live-p25519 \
  cargo test --offline --test xcii30_identity \
  live_answers_match_the_audit_identities -- --nocapture
running 1 test
ROUTE class=D1 correction=add-constant-top-bit selector=per-limb-csel operands=equal limbs=4
test live_answers_match_the_audit_identities ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 1.01s
```

The live dump bytes hash to the audit values exactly:

```
MATCH arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT 6a111aeca4bd365d 6a111aeca4bd365d
MATCH arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT 3523564a9b84717c 3523564a9b84717c
MATCH arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT c726f93a51aa49f0 c726f93a51aa49f0
MATCH arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT 04025ca8e3600a7a 04025ca8e3600a7a
```

**Emitted-vs-audited counts.** 253 accepted answers, all covered:

| Path | Rows | Match audit | Mismatch | Emit-failed |
|---|---:|---:|---:|---:|
| `nonregress.py` (`--mode answer`) | 249 | 249 | 0 | 0 |
| XCII.30 live (`inlined_answer`) | 4 | 4 | 0 | 0 |
| **Total** | **253** | **253** | **0** | **0** |

Committed evidence: `research/axis-a/current-emission.csv` with schema
`task,emitted_sha256,audit_sha256,matches,command`, 253 data rows, `matches=yes`
for all 253 (`matches=no` for 0). The `command` column records, per row, the
exact command that produced the bytes. The generator reads this table and returns
`yes` only when the row exists and `matches = yes` **and** the emitted hash is a
well-formed SHA-256 equal to the audit's `answer_sha256`.

## A.3 `statement_bound` — `unknown` for all 253, and what makes it `yes`

No per-task conclusion digest is recorded at adjudication. There is no committed
`task -> expected-statement digest` table and no `task -> adjudicated conclusion
digest` capture, so the cell is `unknown` with the reason
`no-per-task-expected-statement-digest-recorded: …`. It is never defaulted to
`yes`.

**To make `statement_bound = yes`, record** `research/axis-a/expected-statements.csv`
(header `task,expected_statement_sha256,adjudicated_conclusion_sha256`):

- `expected_statement_sha256` — the SHA-256 of the specification's canonical
  expected statement/conclusion for the task (the target statement the answer must
  establish), committed with its derivation;
- `adjudicated_conclusion_sha256` — the SHA-256 of the conclusion **actually
  recorded in the kernel-checked adjudication** at the moment the answer was
  accepted (not reconstructed afterwards).

The generator returns `yes` iff both are well-formed 64-hex digests and equal, `no`
if they differ, and `unknown` if the table/row is absent or malformed.

## A.4 `independently_constructed` — `unknown`, and what makes it `yes`

`construction = generated` records who ran the emitter; it is **not** evidence
that a second constructor worked independently. It is not used. With no
independent-construction protocol record, the cell is `unknown` with the reason
`no-independent-construction-protocol-evidence: …`.

**To make `independently_constructed = yes`, record** a preregistered protocol at
`research/protocols/independent-construction.json` with, for the task,
`independent_construction = true` and a `receipt` naming committed evidence in
which a second constructor/process that **did not see the first** derives the same
answer — the input proof ideally withheld — compared by identity (same answer
SHA-256). The generator returns `yes` only when that entry has
`independent_construction = true` and a receipt; `no` if an entry exists but is
not independent; `unknown` if no entry exists.

## A.5 Controls (all three run, output verbatim)

### Control 1 — corrupt one recorded artifact hash

A copy of the committed bindings had one recorded hash flipped
(`arm.bignum_add.BIGNUM_ADD_CORRECT`: `69c1…` → `09c1…`), and the generator was
run against that copy with `--artifact-bindings` (the committed bindings were not
touched):

```
$ python3 tools/evidence_dimensions.py \
    --artifact-bindings .bench/xcii102/artifact-bindings-corrupt.csv \
    --out .bench/xcii102/ctrl1-admissible.csv
rows 253
...
artifact_bound: yes=252 no=1 unknown=0
currently_admissible: yes=0 no=1 unknown=252

the corrupted row:
  task: arm.bignum_add.BIGNUM_ADD_CORRECT
  artifact_bound: no
  artifact_bound_reason: sha256-mismatch:recorded=09c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1:current=69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1
  currently_admissible: no
  currently_admissible_reason: artifact_bound=no;statement_bound=unknown
```

Result: the row's `artifact_bound = no` **and** `currently_admissible = no`; the
other 252 stay `unknown`.

### Control 2 — an `unknown` `statement_bound` prevents `yes`

```
rows where every conjunct except statement_bound is yes:
  count = 253
  of those, currently_admissible==yes: 0
  of those, currently_admissible==unknown: 253
```

For all 253 rows `valid_proof`, `artifact_bound`, `dependency_closed` are `yes`
and `revoked` is `no`, but `statement_bound` is `unknown`; not one becomes `yes`.

### Control 3 — restore, re-run, final per-column counts

The committed `artifact-bindings.csv` was never modified (control 1 used a copy):

```
$ git --no-pager diff -- research/axis-a/artifact-bindings.csv | wc -l
0
```

Re-run against the committed inputs:

```
$ python3 tools/evidence_dimensions.py
rows 253
current_emission_rows 253
historically_accepted: yes=253 no=0 unknown=0
valid_proof: yes=253 no=0 unknown=0
currently_reproducible: yes=253 no=0 unknown=0
dependency_closed: yes=253 no=0 unknown=0
artifact_bound: yes=253 no=0 unknown=0
independently_constructed: yes=0 no=0 unknown=253
statement_bound: yes=0 no=0 unknown=253
revoked: yes=0 no=253 unknown=0
currently_admissible: yes=0 no=0 unknown=253
```

## A.6 Per-column counts before → after

`before` is `git show b0d5004:research/axis-a/evidence-dimensions.csv`;
`after` is the committed table from A.5 control 3.

| Column | Before | After |
|---|---|---|
| `historically_accepted` | yes=253 | yes=253 |
| `valid_proof` | *(absent)* | yes=253 |
| `currently_reproducible` | yes=253 | yes=253 |
| `dependency_closed` | yes=253 | yes=253 |
| `artifact_bound` | yes=253 | yes=253 |
| `independently_constructed` | yes=209, no=44 | unknown=253 |
| `statement_bound` | *(absent)* | unknown=253 |
| `revoked` | *(absent)* | no=253 |
| **`currently_admissible`** | **yes=253** | **unknown=253, yes=0** |

The `yes=253` before is the defect: 253 rows were labelled admissible regardless
of statement binding. After, `yes=0`; every row is `unknown` because the honest
`statement_bound` evidence does not exist yet.

## A.7 Guard test

`tests/admissibility_guard.rs` reads the committed table and coverage and fails if
any row reports `currently_admissible = yes` while `valid_proof`,
`artifact_bound`, `statement_bound` or `dependency_closed` is not `yes`, or while
`revoked` is not `no`; it also checks there is exactly one row per
`official_accepted` coverage task. It is not vacuous — a deliberately violating
table (artifact `no`, admissibility `yes`) fails it:

```
thread 'admissibility_yes_requires_every_conjunct_yes' panicked at tests/admissibility_guard.rs:108:17:
assertion `left == right` failed: arm.bignum_add.BIGNUM_ADD_CORRECT: currently_admissible=yes but artifact_bound=no
test result: FAILED. 0 passed; 1 failed; ...
```

and on the canonical table:

```
test result: ok. 1 passed; 0 failed; 0 ignored;
```

---

# B. T11.8.2 — scalability arithmetic corrected

`research/receipts/xcii101-scalability-metric.md` §2 said 904 lines is `2.2×` the
742-line ARM addition. It is `904 / 742 = 1.2183… ≈ **1.22×**`. A dated correction
note was added under §1 (the §1 table is not rewritten) and §2 now points to it.
Ratios of each family's `emit.rs` added-lines figure to the ARM-addition baseline
(742), from the same `--numstat` values in §5 of that receipt:

| Family | `emit.rs` added | ÷ 742 |
|---|---:|---:|
| ARM addition | 742 | 1.00× |
| ARM subtraction | 212 | 0.29× (`212/742 = 0.2857`) |
| x86 addition | 692 | 0.93× (`692/742 = 0.9326`) |
| x86 subtraction | 904 | **1.22×** (`904/742 = 1.2183`) |
| Windows add+sub (emit only) | 85 | 0.11× (`85/742 = 0.1146`) |
| Windows add+sub (emit + shared `shape.rs`) | 465 = 85 + 380 | 0.63× (`465/742 = 0.6267`) |

Other corrected ratios: x86-sub ÷ ARM-sub low = `904/212 = 4.26×` (the `4.3×` in §2
rounds correctly); x86-sub net `+752` ÷ ARM-add net `+742` = `1.01×`. The direction
of §2 is unaffected; only the factor was wrong.

---

# C. T11.0.1 — five workstreams mapped in `TODO.md`

A mapping table was added near the top of `TODO.md` (before section A). It assigns
the stated effort split, maps each workstream to existing ids, and carries one
honest status line per workstream, plus the rule that **no new objective may be
added without naming its workstream**.

| Workstream | Share | Existing ids | Status |
|---|---:|---|---|
| Mathematical synthesis / DSFB | 30% | T6.5; T7.4, T7.8, T7.13, T7.16, T7.17; T9.4; T11.5, T11.6 | `[~]` in progress — decisive vertical slice T11.6.5 not yet run |
| General arithmetic closure | 30% | T9.2, T9.3; T11.4; T11.7 | `[~]` in progress — 253/898 accepted; T11.4 and T11.7 open |
| Executable formal soundness | 20% | T11.2, T11.3; T11.6.6 typed boundary | `[!]` blocked — live stamped-kernel adjudication (T11.2) not demonstrated |
| Experimental validation | 15% | T11.10 (S1–S4), T11.11; E, F | `[ ]` not started — no frontier arm run (no credentials) |
| Evidence and release engineering | 5% | T11.0, T11.1, T11.8, T11.9 | `[~]` in progress — T11.1 fail-closed lands (this receipt), T11.8 corrected; T11.9 open |

---

# D. Files, validation, and what was not done

Files changed by this work (see `git diff --stat` in the commit):

- `tools/evidence_dimensions.py` — fail-closed derivations, three-valued
  conjunction, `valid_proof`/`revoked` columns, current-emission schema,
  `--artifact-bindings` control hook; the `--control-assume-yes` escape hatch is
  removed.
- `research/axis-a/evidence-dimensions.csv` — regenerated.
- `research/axis-a/current-emission.csv` — 253 rows, 249 harness + 4 live, all
  `matches=yes`.
- `research/receipts/xcii101-scalability-metric.md` — dated correction note.
- `research/receipts/xcii102-admissibility.md` — this receipt.
- `tests/admissibility_guard.rs` — guard that admissibility is never `yes` without
  artifact binding (and the other conjuncts).
- `TODO.md`, `CHANGELOG.md` — status and entry.

Validation run (verbatim tails):

- `cargo test --offline --test admissibility_guard` → `test result: ok. 1 passed; 0
  failed` (canonical table), and the guard fails on the deliberately violating
  table (A.7).
- `cargo clippy --offline --all-targets -- -D warnings` → `Finished dev profile …

Not done / honest limits:

- `statement_bound` remains `unknown` for all 253: no adjudication-time conclusion
  digest exists. The required record is specified in A.3.
- `independently_constructed` remains `unknown` for all 253: no independent
  construction protocol run exists. The required evidence is specified in A.4.
- The four ARM `p25519` rows are covered by the XCII.30 live path, not by
  `nonregress.py`'s `--mode answer`. Both were actually run; the coverage split
  (249 + 4) is reported rather than merged into one number.
- No `src/**`, `coverage.csv`, aggregates, `REPORT.md` counts, evaluator/setup/
  objects, README or tags were touched.
