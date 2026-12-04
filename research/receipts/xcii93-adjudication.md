# XCII.93 — Adjudication requires the expected theorem and binds the identities

**Tasks:** T10.5.1, T10.5.2, T10.5.3.
**Base:** `staging` at `83e2a4e` (clean, pushed). This receipt is committed by the
XCII.93 commit on `staging`.
**Scope:** `src/tools/verdict.rs`, `src/bin/residual_loop.rs` (the only
non-test caller), `tools/w1_hol_capture.ml`. No `emit.rs`, `derive.rs`,
`residual*.rs`, ledger/aggregates, evaluator/setup/objects, README or tags were
touched.

## 1. Resource record

Before the runs:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          19           2           0         103         106
Swap:            125           0         125
```

Cap = min(12 G, available/3 = 35 G) = **12 G**. Every build and test command ran
through `tools/cap.sh 12G -- ...`, one at a time. No HOL build was performed.

## 2. The defect

Before this change the acceptance authority was a syntactic line:

```text
===VERDICT=== status=checked theorem=<name>
```

The capture script produced that line whenever the goal list was empty and
filled `<name>` from the **task id** (`tools/residual_capture.sh`: `theorem="${task##*.}"`).
So a generated tactic could authorise its own acceptance by printing a marker,
and nothing bound the accepted name to a statement. The old gate is recorded in
`src/tools/verdict.rs` at `83e2a4e`:

```rust
pub fn adjudicate(
    exit_code: Option<i32>,
    exit_success: bool,
    transcript: &str,
) -> Result<CheckedVerdict, Rejection>
```

The pre-change test `zero_exit_with_an_explicit_verdict_is_accepted` passed with
the transcript `===CLOSED===\n===VERDICT=== status=checked theorem=BIGNUM_ADD_CORRECT\n`.
That is the forgery: a name alone was an acceptance.

## 3. Old and new signatures

Old (at `83e2a4e`):

```rust
pub fn adjudicate(
    exit_code: Option<i32>,
    exit_success: bool,
    transcript: &str,
) -> Result<CheckedVerdict, Rejection>
```

New:

```rust
pub fn adjudicate(
    exit_code: Option<i32>,
    exit_success: bool,
    transcript: &str,
    expected: &ExpectedTheorem,
    answer_bytes: &[u8],
    object_sha256: &str,
) -> Result<CheckedVerdict, Rejection>
```

`ExpectedTheorem` (mandatory name and conclusion hash; optional source id):

```rust
pub struct ExpectedTheorem {
    pub name: String,
    pub conclusion_sha256: String,
    pub source: Option<String>,
}
impl ExpectedTheorem {
    pub fn new(name: impl Into<String>, conclusion_sha256: impl Into<String>) -> ExpectedTheorem;
    pub fn with_source(self, source: impl Into<String>) -> ExpectedTheorem;
}
```

`CheckedVerdict` now binds:

| field | source |
|---|---|
| `theorem` / `theorem_name` | the structured line, required to equal `expected.name` |
| `conclusion_sha256` | the structured line, required to equal `expected.conclusion_sha256` |
| `answer_sha256` | SHA-256 of the **actual** emitted answer bytes passed to `adjudicate` |
| `object_sha256` | the caller's compiled-object digest from `artifact-bindings.csv` |
| `hypothesis_count`, `free_variable_count` | the structured line (reported, not gated) |
| `axiom_mask` | the structured line, required to equal `[1,2,3]` |
| `source` | `expected.source` |

The answer and object digests are not read from the transcript: `adjudicate`
computes/accepts them from the caller, so a self-printed string cannot supply
them. A missing/empty answer or a non-64-hex object digest is
`Rejection::MissingIdentity { field }`, never `Checked`.

## 4. Structured verdict line

The producer (`tools/w1_hol_capture.ml`) emits exactly one line:

```text
===VERDICT=== status=checked theorem=<name> conclusion_sha256=<64-hex> hyp=<n> frees=<n> axiom_mask=<id,id,...>
```

* `conclusion_sha256` is the SHA-256 of the canonical pretty-printed conclusion
  (`canon (string_of_term (concl th))`, the same canonicalisation the driver
  already used for `CONCLMD5`).
* `hyp` is `List.length (hyp th)`; `frees` is `List.length (frees (concl th))`.
* `axiom_mask` is read from `axioms th`. The three foundational axioms
  (`ETA_AX`, `SELECT_AX`, `INFINITY_AX`) are numbered 1, 2, 3 in that order;
  any other axiom used gets an id from 4 upward, so a non-foundational
  derivation cannot masquerade as `[1,2,3]`.
* Bracket form (`axiom_mask=[1,2,3]`) is accepted by the parser; the producer
  emits the comma form.

## 5. Refusal rules

`adjudicate` now refuses, in order:

1. a failed process (`ProcessFailed`, kept);
2. a tactic exception (`TacticException`, kept, checked before any parsing);
3. no structured verdict line (`MissingVerdict`, kept) — this covers a
   transcript that only prints `===CLOSED===`/`No subgoals!`;
4. a malformed or non-`checked` line (`MalformedVerdict`, kept);
5. a line with no `conclusion_sha256` (`MissingIdentity`);
6. a name different from `expected.name` (`TheoremMismatch`);
7. a conclusion hash different from `expected.conclusion_sha256`
   (`ConclusionMismatch`);
8. no axiom mask, or an empty one (`MissingAxiomMask`);
9. a mask other than `[1,2,3]` (`NonFoundationalAxiomMask`);
10. empty answer bytes (`MissingIdentity { field: "answer_sha256" }`);
11. a missing/non-hex object digest (`MissingIdentity { field: "object_sha256" }`).

## 6. Worked example: a refused marker-only transcript

Probe run against the new API (temporary probe test, removed after capture):

```text
marker-only: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
name-only:   MissingIdentity { field: "conclusion_sha256" }
wrong-name:  TheoremMismatch { expected: "BIGNUM_ADD_CORRECT", found: "WRONG_THEOREM" }
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

The inputs:

* `marker-only` — `===CLOSED===\nNo subgoals!`, exit `0`.
  **Refused** with `MissingVerdict`; the prose marker is a diagnostic, not a
  verdict.
* `name-only` — `===VERDICT=== status=checked theorem=BIGNUM_ADD_CORRECT`.
  **Refused** with `MissingIdentity { field: "conclusion_sha256" }`; the
  historic name-only forgery no longer authorises anything.
* `wrong-name` — a complete line naming `WRONG_THEOREM` with the correct
  conclusion hash and mask. **Refused** with `TheoremMismatch`.

## 7. Capture emitter (`tools/w1_hol_capture.ml`)

* Added a self-contained SHA-256 (FIPS 180-4) because the HOL Light stdlib only
  has `Digest` (MD5). It was checked against the NIST vectors (`""`, `"abc"`,
  the two-block vector, the quick-brown-fox vector, and the 55/56/64-byte
  padding boundaries) with the switch's `ocaml`; all matched.
* Added `axiom_mask`, which reads `axioms th` and maps the foundational three
  to `1,2,3` and any extra axiom to `4,5,...`.
* `report_closed name goal` still emits the historical `CLOSED … CONCLMD5 …`
  line and then emits the structured line via `report_structured name goal th`.
  It emits `status=checked` **only** if `concl th` is the goal registered at
  that proof site; otherwise it emits `status=unbound` (which the Rust parser
  refuses). The hypothesis count, free-variable count, axiom mask and
  conclusion hash are all read from the proved `thm` object.

HOL Light theorem values are anonymous (`Sequent(hyps, concl)` carries no
name). The name in the line is therefore the proof-site binding; the binding to
the object is enforced by the goal equality check and by the conclusion hash,
both computed from the object. The emitted string is not trusted as a name on
its own.

The script was parsed under HOL syntax with the same `camlp5r … pa_j.cmo`
preprocessor the capture driver uses (`compile_rc=0`). The full proof was not
re-run: `tools/w1_gate.py` has no current driver (recorded as legacy/broken in
`research/receipts/slice-c-rust-tools.md`), and the adjudicator tests do not
need a kernel run. This is a stated limitation, not an unreported gap.

## 8. Call sites changed

Code diff before the docs were added:

```text
 src/bin/residual_loop.rs |  85 ++++++++-
 src/tools/verdict.rs     | 634 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-----
 tools/w1_hol_capture.ml  | 146 +++++++++++++++-
 3 files changed, 803 insertions(+), 62 deletions(-)
```

Only one non-test caller of `adjudicate` exists under `src/`:

* `src/bin/residual_loop.rs` (`HolProver::attempt`, now line ~306).

It now:

* builds `ExpectedTheorem` from the task id (name = last component) and a new
  `--expected-conclusion-sha256` argument;
* reads `object_sha256` from `--object-sha256` or from
  `research/axis-a/artifact-bindings.csv` for the task;
* reads the emitted answer file and passes its bytes to `adjudicate`.

Because the current `tools/residual_capture.sh` still emits the old line (it is
outside this task's write set), the residual loop will now **fail closed** for
that producer unless the capture driver is extended to emit the structured
line. That is the intended consequence of making process-level output
insufficient. The loop also now refuses to start an attempt when
`--expected-conclusion-sha256` is absent: a name alone is not an identity.

The unit tests inside `src/tools/verdict.rs` were updated to the new signature;
they are not separate call sites.

`src/tools/residual.rs::structured_checked_verdict` remains a *syntactic mirror*
used only to parse residual blocks. It is not the acceptance authority and does
not bind identities; `adjudicate` is.

## 9. Non-regression: emitted answer identities

`src/tools/emit.rs` was not touched. The two anchor answers were re-emitted in
the current tree and hashed:

```text
$ ./target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out .bench/xcii93/add/answer.txt
$ ./target/debug/emit --task arm.bignum_sub.BIGNUM_SUB_CORRECT --mode answer --out .bench/xcii93/sub/answer.txt
$ sha256sum .bench/xcii93/add/answer.txt .bench/xcii93/sub/answer.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  .bench/xcii93/add/answer.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  .bench/xcii93/sub/answer.txt
```

Sizes: `376129` bytes (add), `376644` bytes (sub). Both match the expected
identities (`fec6d538…` add, `74f29f03…` sub). No accepted emission changed.

## 10. Tests

The five required tests are in `src/tools/verdict.rs` (unit tests, run by
`cargo test --offline`):

```text
test tools::verdict::tests::a_marker_without_a_structured_verdict_is_refused ... ok
test tools::verdict::tests::a_verdict_for_a_different_theorem_is_refused ... ok
test tools::verdict::tests::a_verdict_with_a_different_conclusion_hash_is_refused ... ok
test tools::verdict::tests::a_verdict_without_an_axiom_mask_is_refused ... ok
test tools::verdict::tests::a_verdict_binding_the_three_identities_is_accepted ... ok
```

Additional checks in the same module: `a_non_foundational_axiom_mask_is_refused`,
`a_name_only_marker_is_not_a_structured_verdict`,
`a_verdict_without_the_object_identity_is_not_checked`, plus the preserved
rejections (`prose_only_*`, `a_tactic_exception_is_rejected_even_with_a_verdict`,
`a_malformed_verdict_is_rejected`, `diagnostic_and_verdict_are_different_types`).

Before the change the only relevant assertion was
`zero_exit_with_an_explicit_verdict_is_accepted`, which **passed** on a
name-only transcript — the defect. After the change the name-only transcript is
`MissingIdentity`. The pre-change code cannot express `ExpectedTheorem`, so the
new negative tests did not compile against it; the pre-change evidence is the
passing name-only acceptance, quoted in §2.

### Test tail

```text
running 417 tests
...
test result: ok. 417 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
...
Doc-tests tekmerion
...
test result: ok. 4 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.02s
```

`cargo test --offline` exit code `0`; the full run reports `passed=1066
failed=0` across all binaries (the full log is `.bench/xcii93/cargo-test-final.log`,
not committed).

### Clippy tail

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.02s
cap.sh: group=185460 rc=0 sampled_group_peak_rss_kb=52720 max_process_vmhwm_kb=27692
```

`cargo clippy --offline --all-targets -- -D warnings` exit code `0`.

## 11. What this does and does not establish (T10.5.3)

`adjudicate` still begins from **process-level** evidence: the capture exited
`0`, recorded no tactic exception, and reported an empty goal list. That is not
dependency-closed theorem checking. The new gate adds a statement binding and an
axiom-mask requirement, but the capture process still reports its own kernel
state.

**Established by this change:**

* a success marker alone is not an acceptance;
* the accepted name is the caller's expected name;
* the accepted conclusion hash is the caller's expected hash, so the accepted
  object is bound to the statement the caller named;
* the reported axiom mask is exactly the foundational mask `[1,2,3]`;
* the emitted answer bytes and the compiled object have the expected SHA-256
  identities, and the answer hash is computed by the adjudicator, not self-reported.

**Not established:**

* that the pretty-printed conclusion is *semantically* equivalent to the
  specification prose — the hash binds the printed term, not its meaning;
* that the derivation is dependency-closed across the whole benchmark session —
  only that the reported mask is the foundational one;
* that the capture process is honest — a process that writes its own output can
  also lie about its goal stack; the honest producer is the extended
  `w1_hol_capture.ml`, which reads the counts and mask from the proved object;
* that the hypothesis count is zero — `hyp`/`frees` are carried and reported,
  but this change does not refuse a theorem with hypotheses. Whether to gate on
  `hyp = 0` is a separate decision (the anchors are `0`);
* that `residual_capture.sh` emits the new line — it does not yet, so the
  residual loop fails closed against it (§8).

## 12. Commands run

```text
tools/cap.sh 12G -- cargo test --offline --lib verdict
tools/cap.sh 12G -- cargo build --offline --bin residual_loop
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
tools/cap.sh 12G -- cargo test --offline
.bench/hol-light/_opam/bin/ocaml .bench/sha_test.ml          # SHA-256 NIST vectors
ocamlc -pp 'camlp5r … pa_j.cmo' … -stop-after parsing -c w1_hol_capture.ml  # parse check
./target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out .bench/xcii93/add/answer.txt
./target/debug/emit --task arm.bignum_sub.BIGNUM_SUB_CORRECT --mode answer --out .bench/xcii93/sub/answer.txt
sha256sum .bench/xcii93/add/answer.txt .bench/xcii93/sub/answer.txt
```
