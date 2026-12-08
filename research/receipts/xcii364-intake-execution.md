# XCII.364 — intake execution: typed postcondition AST, evidence fold, and mutation acceptance

- **Date:** 2026-12-08.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- **Base HEADs:** AST work at `8ec21e8` (T11.58.1); evidence work at `0aae894`
  (T11.58.2); the mutation tests are the **uncommitted working-tree** change over
  `0aae894` (`src/tools/arith_derive/eliminate.rs`, +280 lines, tests only).
- **Purpose:** consolidate the actual outputs of the XCII.364 intake into one
  receipt. Every number below is a command output or a value derived from a
  committed file. The orchestrator re-ran the decisive commands on 2026-12-08
  (memory before the runs: `free -g` → total 125, **available 102 GB**, so every
  run had ≥ 3× the 8 G cap).
- **Scope, stated up front:** the mutation figures are **unit tests over decoded
  step streams**, not compiled-assembly acceptance. The historical evidence rows
  were adjudicated before engine/kernel identities were recorded, which is why
  the current composite key is unavailable for all 255 rows (§3.6). The
  construction split in §1 is recorded at its actual scope (179 obligation
  records), not over the full 255-row corpus.

---

## 1. What this intake changed in the published tables

`research/CLAIMS.md`, "The generalisation metrics (tracked separately, never
collapsed)", gains two rows:

- **Construction split (certificate-ledger obligations only)** — `discovered 1 /
  certified-template 177 / templated 0`, plus `1
  template-with-discovered-ghost`, over the **179** committed certificate-ledger
  records (176 emitted generated tasks) in `research/axis-a/route-census.json` /
  `research/receipts/xcii285-route-census.md` §"Ledger provenance". `templated 0`
  is a statement about these 179 non-strict records only, not about tasks or
  ledgers outside the census (§1.1). The single `discovered` record is madd's P3
  (`research/receipts/xcii332-endpoint-by-construction.md` §3;
  `research/receipts/xcii280-certificate-record.md`). A per-obligation census over
  the full **255**-row accepted corpus is **not recorded**. This is Pilot B's
  primary endpoint (`research/receipts/xcii337-pilot-b-design.md` §6).
- **Mutation acceptance (semantics-preserving)** — `5 / 7 (71.4 %)` accepted,
  `2` honest contract-boundary refusals (cmp-swap+invert, partial unroll), scope
  = step-stream decoder tests. Source:
  `research/receipts/xcii364-mutation-acceptance.md`.

The existing composite-evidence-key row stays at **0 available / 255
unavailable** (10 components; engine/kernel not recorded at adjudication,
T11.58/XCII.362). `README.md` was corrected where it still read
`independently_constructed` unknown = 210 / 254 accepted answers; the table says
unknown 211 / 255 accepted, and the coverage table says 255 accepted + 1
superseded (`research/axis-a/coverage-summary.json`).

### 1.1 Construction-split reconciliation (XCII.333)

The `templated 0` in the construction-split row is scoped to **certificate-ledger
obligations only** and is easily misread as "no answer was templated". Two
different populations exist in the tree; this section keeps them apart.

**Population A — the ledger census (XCII.285, non-strict).**
`research/axis-a/route-census.json` (`provenance`) records **179** obligation
records over **176** emitted generated tasks, emitted at commit `457be7c`:

```
certified-template             177
discovered                       1   (madd P3)
template-with-discovered-ghost   1
templated                        0
unknown                          0
total                          179   over 176 tasks
```

This is reproducible from the committed file without guessing: summing
`len(rec["ledger"])` over `records` gives 179; 176 records carry at least one
obligation; only `arm.bignum_madd.BIGNUM_MADD_CORRECT` carries four (the other
three are `arithmetic-close`, `accumulator`, `zero-trip-conservation`).
`templated 0` means **none of these 179 emitter-written records carries the token
`templated`**. It does not mean any task was built without a template, and it does
not cover any ledger outside this census.

**Population B — the XCII.333 task-level census (strict, one task).** The XCII.323
strict dry-run ledger for `x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT`
(`research/sealed/dryrun/x86.bignum_muladd10.strict.observed.json`) has **6**
records. As written, the emitter labels them `certified-template 2 / templated 4`
(what `tools/strict_endpoint.py` prints, `xcii332-endpoint-by-construction.md`
§3). XCII.333 records that the `forward-fold` record is mislabelled and gives the
honest breakdown, verbatim from `research/receipts/xcii323-strict-dryrun.md` §10
(lines 257–261):

> The XCII.323 strict ledger's honest construction breakdown is
> `certified-template=1` (the `arithmetic-close` record) and `templated=5` (entry-base,
> **forward-fold**, backward-step, exit-split, zero-trip), not the `2 / 4` the emitted ledger
> carries.

So `certified-template=1 / templated=5` over **6** records, all `strict-closed`.

**Do not add these.** They are different populations:

| | Population A | Population B |
|---|---|---|
| scope | 176 of the 254 tasks accepted at `457be7c` | one target, `x86.bignum_muladd10` |
| mode | non-strict (`adjudication: not-run`) | strict (`strict-closed`) |
| records | 179 | 6 |
| `templated` | 0 (as written) | 5 (XCII.333 corrected; 4 as written) |

`x86.bignum_muladd10` was accepted **after** the census: it is absent from
`route-census.json`'s 254 records and appears in `coverage.csv` as
`official_accepted` only later. Its strict records are therefore not part of the
179, and 179 + 6 would be a meaningless sum. Neither census implies the other,
and neither bounds the other.

**What is not recorded.** A complete per-obligation construction census over the
full **255**-row accepted corpus — both modes, corrected labels, in one file — is
**not recorded** (XCII.280 §2 notes that full per-obligation provenance for all
tasks is T11.50.5.1). What is derivable without guessing is exactly the two
populations above; XCII.333's 5 `templated` is not a count over the 179 and does
not change the ledger census's `0`.

---

## 2. Typed postcondition-expression AST (`src/tools/postcond.rs`)

At `8ec21e8` (T11.58.1) the module carries:

- a **true AC+alpha** `shape_key` — commutative/associative ordering plus
  renaming invariance, not a surface-spelling match;
- an explicit `Val(Box<ArithmeticExpr>)` node, so `val x` and `x` differ;
- `pub enum Ty { Nat, Int, Word }` and
  `ArithmeticExpr::infer_type(&self, vars: &HashMap<String, Ty>) -> Result<Ty, TypeError>`.

The `emit.rs` classifier is still **not rewired** (P1 follow-up T11.57.2.3); the
module is additive and no golden was touched.

### 2.1 Filtered postcondition tests

```
$ tools/cap.sh --timeout 900 8G -- cargo test --offline --lib postcond
…
running 41 tests
…
test result: ok. 41 passed; 0 failed; 0 ignored; 0 measured; 561 filtered out; finished in 0.00s

cap.sh: group=2617925 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

The 41 matched tests are **32** `tools::postcond::tests::*` cases plus **9**
pre-existing `tools::emit::*` tests whose names contain "postcond":

```
$ grep -c 'tools::postcond::tests::' /tmp/xcii364-postcond.log
32
$ grep -c 'tools::emit::' /tmp/xcii364-postcond.log
9
```

The `#[test]` count in the module file at `8ec21e8` is 32:

```
$ git show 8ec21e8:src/tools/postcond.rs | grep -c '#\[test\]'
32
```

### 2.2 Full library suite

```
$ tools/cap.sh --timeout 900 8G -- cargo test --offline --lib
…
test result: ok. 602 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s

cap.sh: group=2618038 rc=0 sampled_group_peak_rss_kb=105612 max_process_vmhwm_kb=88736
```

At the AST commit `8ec21e8` the lib suite is **595**. The working tree adds the
**7** uncommitted `eliminate` tests of §4, so the run today is `595 + 7 = 602`.
The 41-test filtered run of §2.1 is unaffected by those additions.

---

## 3. Evidence fold (`tools/current_evidence.py`, `tools/evidence_dimensions.py`)

At `0aae894` (T11.58.2) the resolver separates the **target manifest**, **engine**,
**kernel**, **ledger** and per-observation **transcript** identities, and fails
closed on retrospective binding. No file under `research/axis-a/` was modified by
this intake: the production fold was written to `/tmp`, and the committed tables
already carry these values at `0aae894`.

### 3.1 Self-tests

```
$ python3 tools/current_evidence.py --self-test
… (56 lines, each "self-test ok …")
self-test ok: 56 cases
rc=0

$ python3 tools/evidence_dimensions.py --self-test
… (27 lines, each "self-test ok …")
self-test ok: 27 cases
rc=0
```

All 56 and 27 cases pass (`rc=0`), including the separated-identity checks
(`target manifest is not the kernel identity`, `engine is not the kernel
identity`, `engine is not the target manifest`), the per-task transcript checks
(`transcript differs across tasks`, `transcript differs from the ledger digest`),
and the fail-closed checks (`engine is unavailable without an
adjudication-time record`, `key is unavailable when engine/kernel are unbound`).

### 3.2 Resolver fold and identities

```
$ python3 tools/current_evidence.py --out /tmp/xcii364-audit.json
BASE_ROWS 256
EVENTS_APPLIED 142
REJECTIONS 0
ACCEPTED_TASKS 255
RESOLVED_IDENTITIES 255
MISSING 0
ledger_sha256 149980ff92b0321126350ee4f6d35a9e7ecd8c3e67263542e7f7924c9d3a51e3
target_manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine_sha256 72dd940b069133a657270f35c9032e3395e9845c756581e38a46efba5bb31cb3
kernel_environment_sha256 1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4
rc=0
```

### 3.3 Per-task transcript identities

Each accepted task carries its **own** adjudication transcript digest (not the
whole-ledger digest):

```
$ python3 -c "import csv; rows=list(csv.DictReader(open('/tmp/xcii364-evidence-keys.csv'))); \
  print('rows', len(rows)); print('distinct transcript', len({r['transcript'] for r in rows})); \
  print('distinct evidence_key', len({r['evidence_key'] for r in rows})); \
  print('available', sum(1 for r in rows if len(r['evidence_key'])==64))"
rows 255
distinct transcript 255
distinct evidence_key 1
available 0
```

255 distinct transcripts over 255 rows; all 255 `evidence_key` values are the
single `unknown` sentinel (0 available).

### 3.4 Production fold

```
$ python3 tools/evidence_dimensions.py \
    --out /tmp/xcii364-evidence-dimensions.csv \
    --evidence-keys-out /tmp/xcii364-evidence-keys.csv
wrote /tmp/xcii364-evidence-dimensions.csv
wrote /tmp/xcii364-evidence-keys.csv
rows 255
current_emission_rows 248
historically_accepted: yes=255 no=0 unknown=0
valid_proof: yes=255 no=0 unknown=0
currently_reproducible: yes=211 no=37 unknown=7
dependency_closed: yes=255 no=0 unknown=0
artifact_bound: yes=255 no=0 unknown=0
independently_constructed: yes=0 no=44 unknown=211
statement_bound: yes=254 no=0 unknown=1
revoked: yes=0 no=255 unknown=0
currently_admissible: yes=254 no=0 unknown=1
evidence_key: available=0 unavailable=255
evidence_key_admitted 0 refused 255
bindings: statement=254/255 executable=255/255 certificate=211/255 semantics=255/255 dependencies=255/255 target_manifest=255/255 engine=0/255 kernel=0/255 ledger=255/255 transcript=255/255
rc=0
```

### 3.5 Admission

```
$ python3 tools/evidence_dimensions.py --check-admission /tmp/xcii364-evidence-keys.csv
observations 255
admitted 0
refused 255
  refuse arm.bignum_add.BIGNUM_ADD_CORRECT: name-only-match:evidence-key-unavailable
  refuse arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT: name-only-match:evidence-key-unavailable
  …
  refuse x86.word_popcount.WORD_POPCOUNT_CORRECT: name-only-match:evidence-key-unavailable
```

0 admitted / 255 refused. `currently_admissible` is a different, per-row
dimension (`yes=254 / unknown=1`); the evidence-key admission gate is the stricter
all-or-nothing check and refuses every row.

### 3.6 The honest drop from 210 to 0

At T11.57.1.3 (`research/receipts/xcii362-verdict-binding.md` §4) the composite
key read **available=210 / unavailable=45**. That key used the frozen
descriptor's `manifest_sha256` — the **target** manifest — as its "kernel"
binding and did not require an adjudication-time **engine** identity; the 45
unavailable keys were caused by a genuinely absent per-row certificate (44) or
statement (1).

T11.58.2 separates the identities: `target_manifest = 4437f90f…`, `engine =
72dd940b…`, `kernel = 1e9f1b39…`, `ledger = 149980ff…`. The replay rows were
adjudicated **before** an engine/kernel identity was recorded, so the per-row
`engine` and `kernel` components are `not-recorded-at-adjudication` for all 255
rows (`engine=0/255`, `kernel=0/255` in the bindings line). The key now refuses to
bind them retrospectively, so all 255 keys are unavailable (`available=0`). This
is an **honest fail-closed drop, not a change in the proofs**:
`currently_reproducible` (211), `dependency_closed` (255), `artifact_bound` (255)
and `currently_admissible` (254) are unchanged. The alternative — silently
relabelling the target manifest as an engine/kernel binding — is exactly the
retrospective binding this ticket removes.

---

## 4. Mutation acceptance (`src/tools/arith_derive/eliminate.rs`, working tree)

Scope: unit tests over **decoded step streams** (`Step { index, mnemonic,
operands, address }`) through the same `decode_muladd_const` /
`decode_muladd_const_answer` / `decode_montredc` entry points the refusal suite
uses. They are **not** compiled-assembly acceptance tests; the `.bench` object
integration tests are unchanged and outside this metric.

### 4.1 Decisive commands

```
$ tools/cap.sh --timeout 900 8G -- cargo test --offline eliminate
     Running unittests src/lib.rs (target/debug/deps/tekmerion-13d280ac31288049)

running 65 tests
…
test result: ok. 65 passed; 0 failed; 0 ignored; 0 measured; 537 filtered out; finished in 0.01s
…
cap.sh: group=2619060 rc=0 sampled_group_peak_rss_kb=32592 max_process_vmhwm_kb=32592
```

The `eliminate` filter matched **70** tests across three targets — **65** in
`src/lib.rs`, **1** in `tests/defeater_ledger.rs`, **4** in
`tests/tools_arith_derive.rs` — all passed, `0 failed`.

```
$ grep -c "fn a_.*refuses" src/tools/arith_derive/eliminate.rs
24
```

The 24 `a_.*refuses` tests are the broken-mutant refusal suite (22
muladd/montredc + 2 `decode_x86_rmw_footprint`); they are untouched.

### 4.2 Semantics-preserving variants (5 accepted / 2 rejected)

Each accepted variant calls the same decoder entry as the refusal suite and
asserts `Some(plan)` plus a structural check. The two rejected variants stay in
the denominator; no refusal was weakened.

| # | Stream | Transformation | Result |
|---|--------|----------------|--------|
| 1 | muladd (x86) | Free-role register permutation (`r8→r10`, `rsi→r11`, `r9→r12`, `rcx→rbx`, `rdi→r13`; keep `rax`/`rdx`) | **Accepted** |
| 2 | montredc (ARM) | Register permutation (`x1→x19` … `x14→x27`; keep `x0`, `x10`, `x11`, temps) | **Accepted** |
| 3 | muladd (x86) | Independent `mov r9d, 0xa` rescheduled across the counter clear | **Accepted** |
| 4 | muladd (x86) | Equivalent branch form `jb → jc` | **Accepted** |
| 5 | montredc (ARM) | Equivalent branch form `b.lo → b.cc` | **Accepted** |
| 6 | muladd (x86) | `cmp r8, rdi; jb` → `cmp rdi, r8; ja` (counter recovered from the compare's left operand) | **Rejected** (contract boundary) |
| 7 | muladd (x86) | Limb body unrolled by two (decoder contract is exactly one indexed load/store and one `mul` per body) | **Rejected** (contract boundary) |

Acceptance: **5 / 7 = 71.4 %** (muladd 3/5, montredc 2/2); **2 / 7** are honest
contract-boundary refusals. Variants 6 and 7 are negative results: both
`decode_muladd_const` and `decode_muladd_const_answer` return `None` while the
base stream still decodes, so the refusal is not a collapsed fixture. The full
per-variant structural checks and the verbatim test log are in
`research/receipts/xcii364-mutation-acceptance.md`.

---

## 5. Scope and limitations

- **Mutation is step-stream, not compiled assembly.** `5 / 7` describes the
  decoders' acceptance of semantics-preserving step-stream transformations. It
  says nothing about accepting compiled object files, and must not be presented
  as compiled-assembly evidence.
- **The construction split is certificate-ledger obligations only, and narrower
  than 255.** `discovered 1 / certified-template 177 / templated 0` is measured
  over the 179 non-strict certificate-ledger obligation records (176 emitted
  generated tasks) in XCII.285. `templated 0` means none of *those* records
  carries the token; it is not a task-level statement. The separate XCII.333
  strict census of `x86.bignum_muladd10` reads `certified-template 1 / templated
  5` over its own 6 records and is a different population (§1.1). No combined
  per-obligation census over the full 255-row accepted corpus is recorded.
- **Historical rows lack adjudication-time engine/kernel digests.** The 255 rows
  cannot be bound to an engine/kernel identity recorded at adjudication, so the
  composite key is unavailable for all 255. This is a data limitation, not a
  proof result, and it is why the key reads 0/255 rather than 210/255.
- **AST is additive.** `postcond.rs` is not yet wired into `emit.rs`; the route
  classifier still uses the old decision chain until T11.57.2.3.

---

## 6. Claim gate and working-tree diff

```
$ ./tools/check_claims.sh
usage: tools/check_claims.sh <test-file> <cited-count>
rc=2

$ ./tools/check_claims.sh src/tools/arith_derive/eliminate.rs 65
check_claims: OK src/tools/arith_derive/eliminate.rs: cited 65, actual 65
rc=0
```

The bare invocation exits 2 because the gate requires a file and a cited count
(it is a two-argument tool, not an error in the tree). The meaningful invocation
confirms the mutation receipt's cited 65 against the tree.

```
$ git --no-pager diff --stat
 README.md                           |   4 +-
 research/CLAIMS.md                  |   4 +-
 src/tools/arith_derive/eliminate.rs | 280 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 3 files changed, 285 insertions(+), 3 deletions(-)
```

The `src/tools/arith_derive/eliminate.rs` change is the pre-existing uncommitted
mutation work (tests only, +280 lines); `README.md` and `research/CLAIMS.md` are
this intake's table/consistency edits. This receipt is the only new file. Nothing
was committed, branched, or pushed.

---

## 7. Revision — construction-split reconciliation (2026-12-08)

This revision relabels the construction-split row **certificate-ledger
obligations only** and adds the reconciliation in §1.1. It also scopes the
`templated 0` at its source in `research/receipts/xcii285-route-census.md`.

No test count was added or changed by this revision. Re-running the §6 gate at
the current HEAD (`3a3372e`) does, however, flag the §6 citation as historical:

```
$ ./tools/check_claims.sh src/tools/arith_derive/eliminate.rs 65
check_claims: MISMATCH src/tools/arith_derive/eliminate.rs: cited 65, actual 66
rc=1
```

The 65 was the intake working tree (`0aae894` + 7 uncommitted mutation tests =
58 + 7); the net `#[test]` count after the intake is one higher, so the current
file counts 66. §6 is kept as the verbatim intake-time transcript and is not
rewritten. The current count is **66**; any new citation must use 66.

Final working-tree diff for this revision (nothing committed, branched, or
pushed):

```
 research/CLAIMS.md                            |   2 +-
 research/receipts/xcii285-route-census.md     |  10 ++++
 research/receipts/xcii364-intake-execution.md | 127 +++++++++++++++++++++++++++++++++++++++++-----
 3 files changed, 126 insertions(+), 13 deletions(-)
```
