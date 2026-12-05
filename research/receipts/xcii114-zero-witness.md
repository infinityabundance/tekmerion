# XCII.114 — opaque zero-carry witness, mandatory exit code, stated trust boundary (T11.20.1, T11.20.2, T11.20.5)

**Task.** Three type/interface defects from the review of 5 December:

1. **T11.20.1** — `InitialCarry::ProvedZero { obligation: String }` is a public
   variant carrying an arbitrary string; `sum_with_initial` drops the initial
   boundary term `c_0` whenever it is present. Naming an obligation is not
   proving it.
2. **T11.20.2** — `adjudicate` defaults `--exit-code` to 0 when omitted, so an
   omitted argument can look like success; the answer digest is a re-hash of the
   file after the kernel ran, not the bytes that were fed to it.
3. **T11.20.5** — the verdict producer and the candidate share one OCaml
   process; the adjudicator validates a reported verdict, not an independently
   replayed proof object.

**Outcome.** `InitialCarry` is now
`Established(ZeroCarryWitness) | Unestablished`, where `ZeroCarryWitness` has
private fields and is minted only by a validator. `adjudicate` has a mandatory
`--exit-code` and an optional `--answer-digest` that binds the answer at the
point it is fed to the kernel. The residual trust boundary is stated in
`verdict.rs`, `src/bin/adjudicate.rs` and here.

**Non-regression.** All six anchors are byte-identical, the full suite is
**1118 passed / 0 failed**, clippy is clean, the sealed `arm.bignum_iszero`
capture is **ADMITTED**, and the ledger is untouched at **253**.

---

## 1. Environment and memory

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          45           4           1          74          79
Swap:            125           0         125
```

`free -g` after:

```
               total        used        free      shared  buff/cache   available
Mem:             125          45           4           1          74          79
Swap:            125           0         125
```

Cap = `min(12G, available/3) = min(12G, 79/3 G) = 12G`. Every build, test and
kernel run went through `tools/cap.sh` (the sealed driver caps internally), one
at a time, no network. No HOL rebuild: the emitted answers only re-render the
decoded transition. The prelude is the existing `.bench/xcii34/gen`; the one
sealed capture ran on the existing `.bench/xcii105/iszero.answer`.

---

## 2. T11.20.1 — the zero carry must carry a checked witness

### 2.1 Defect (baseline `44471ed`)

`InitialCarry::ProvedZero { obligation: String }` was public and free to
construct, and `sum_with_initial` omitted `Atom::InitialCarry` (`c_0`) for any
such value:

```rust
pub enum InitialCarry {
    ProvedZero { obligation: String },
    Unestablished,
}
...
if !matches!(initial, InitialCarry::ProvedZero { .. }) {
    rhs.push(Atom::InitialCarry { carry });
}
```

A caller could therefore drop `c_0` by naming `"initialization/preamble"`,
whether or not the preamble had been established.

### 2.2 API

`src/tools/arith_derive.rs` now defines opaque ids and the witness:

```rust
pub struct ObligationId(String);      // + preamble_initialization()
pub struct ProgramPointId(String);    // + preamble()
pub struct StateVersionId(String);    // + initial()

pub struct CheckedTheoremId {
    theorem: String,
    conclusion_sha256: String,
    kernel_checked: bool,             // private
}

pub struct ZeroCarryWitness {
    obligation: ObligationId,
    theorem: CheckedTheoremId,
    boundary: ProgramPointId,
    state: StateVersionId,
}

pub enum InitialCarry {
    Established(ZeroCarryWitness),
    Unestablished,
}
```

All fields are private. There is **no** public raw constructor. The two
minting paths are:

* `ZeroCarryWitness::from_checked_verdict(&CheckedVerdict, obligation, boundary,
  state)` — the kernel-checked path. It requires the existing
  `verdict::CheckedVerdict` (not a parallel type), requires the declared
  obligation to be the preamble initialisation, requires a non-empty theorem
  identity with a 64-hex conclusion digest, and requires the verdict's `source`
  to bind `"<obligation>/<boundary>@<state>"`.
* `ZeroCarryWitness::from_preamble_obligation(&ProofObligation, boundary,
  state)` — the renderer path. The emitted proof has not run at render time, so
  no `CheckedVerdict` exists yet. This validator requires an
  `Initialization { phase: Preamble }` obligation whose established relation is
  **exactly** `±1 · c_0` at weight `1` and index `0`, with no body or boundary
  terms, and a `preamble` establishment point. Its `CheckedTheoremId` records
  `kernel_checked = false`.

`sum_with_initial` now retains `c_0` unless the variant is
`InitialCarry::Established(..)`:

```rust
if matches!(initial, InitialCarry::Unestablished) {
    rhs.push(Atom::InitialCarry { carry });
}
```

The old variant is gone; a raw-string construction is a compile error:

```rust
// ```compile_fail   (doctest on InitialCarry, passed: see §6)
// let _ = InitialCarry::ProvedZero { obligation: "initialization/preamble".into() };
// ```
```

The witness struct is likewise not hand-constructible (compile-fail doctest on
`ZeroCarryWitness`, passed).

### 2.3 Renderer call sites (`emit.rs`, call sites only)

`proof_ir::ProofObligation::preamble_zero_carry(carry_register, coefficient,
region)` builds the typed obligation, and a small local helper
`preamble_zero_carry(label, region, carry_register, coefficient)` validates it
and returns `InitialCarry::Established(witness)`. The three renderers pass the
decoded carry register (`equation.carry_in.register`) and the sign
(`+1` add, `-1` sub). No rendered text changed.

**Honest scope of the renderer path.** The renderer cannot present a kernel
verdict because the proof it emits has not been run. Its witness is a
*structural* validation of the typed preamble obligation, not a
`CheckedVerdict`; `is_kernel_checked()` is `false`, and the emission fails
closed (an invalid obligation is refused with `EmitError::Other`, not silently
accepted). The kernel still checks the emitted preamble simulation as part of
the whole theorem. The kernel-verdict path (`from_checked_verdict`) is present
and tested, but is not reachable from the emit pipeline. This is stated so the
receipt does not claim more than the code does.

### 2.4 Tests

In `tests/tools_arith_derive.rs`:

```
test a_hand_constructed_zero_carry_witness_is_rejected ... ok
test an_unvalidated_obligation_retains_the_initial_boundary ... ok
test a_validated_witness_omits_the_initial_boundary ... ok
```

* `a_hand_constructed_zero_carry_witness_is_rejected` — a non-preamble phase is
  `WrongPhase`, an empty relation is `RelationNotZero`, and a relation with a
  spurious body term is `RelationNotZero`. (The hand-construction itself is
  also a compile-fail doctest.)
* `an_unvalidated_obligation_retains_the_initial_boundary` — `Unestablished`
  renders `c_0` on the right side.
* `a_validated_witness_omits_the_initial_boundary` — a witness over the typed
  preamble obligation (`c_0 = 0`) omits `c_0` and reproduces the anchor
  rendering; its provenance is `!is_kernel_checked()`.

---

## 3. T11.20.2 — mandatory exit code and fed-answer binding

### 3.1 `--exit-code` is mandatory

`src/bin/adjudicate.rs` parses `--exit-code` into `Option<i32>` and refuses to
run when it is absent:

```
adjudicate: --exit-code is required
```

with exit status **2** (usage error), never 0.

### 3.2 The answer digest is bound at feed time

`tools/sealed_capture.sh` now copies the candidate once, hashes the copy, and
feeds that same copy into the generated kernel unit:

```bash
answer_fed="$workdir/answer.fed"
cp -- "$answer" "$answer_fed"
answer_fed_sha256="$(sha256sum "$answer_fed" | cut -d' ' -f1)"
...
cat "$answer_fed"     # the exact bytes compiled and executed
```

The manifest records `answer_fed=… sha256=<digest>`, and the driver passes
`--answer-digest "$answer_fed_sha256"` to the adjudicator.

`verdict::adjudicate_with_answer_digest` takes the recorded digest. When it is
present it is the acceptance identity: the answer file must hash to it, or the
attempt is `Rejection::AnswerDigestMismatch { recorded, found }`. The original
`adjudicate` is a thin wrapper with `None` (historic behaviour) so other callers
are unchanged.

`tools/residual_capture.sh` was **not** changed: it is the retrospective driver
and does not invoke the adjudicator, so there is no reported verdict to bind.

### 3.3 CLI tests

In `tests/adjudicate_bin.rs` (driving the real `CARGO_BIN_EXE_adjudicate`):

```
test omitting_the_exit_code_is_refused ... ok
test a_recorded_answer_digest_that_differs_from_the_file_is_refused ... ok
```

plus the positive half `a_matching_recorded_answer_digest_is_admitted` and the
library unit test
`tools::verdict::tests::a_recorded_answer_digest_that_differs_from_the_file_is_refused`.

### 3.4 Sealed admission (one ARM kernel run)

```
$ tools/sealed_capture.sh --task arm.bignum_iszero.BIGNUM_ISZERO_CORRECT --arch arm \
    --statement-from-problems .bench/problems.json --library-dir .bench/xcii34/gen \
    --answer .bench/xcii105/iszero.answer --cap 12G --timeout 1800
...
expected_statement_sha256=dc7e912a431836cc10bd07f688fb5535837cfc9d15f973435899f797832f3c40
expected_object_sha256=ce3b7bcfdf294f2bcf5e918ae7c178185fe638db9660cdaf24c11a79a3a025c6
answer=.../iszero.answer sha256=63f588ae113b658742a0ea8f5a266513fbdab5e5eacb7586094e2545ba5b7a15
answer_fed=.../answer.fed sha256=63f588ae113b658742a0ea8f5a266513fbdab5e5eacb7586094e2545ba5b7a15
===VERDICT=== status=checked theorem=BIGNUM_ISZERO_CORRECT conclusion_sha256=dc7e912a... hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=ce3b7bcf...
CheckedVerdict theorem=BIGNUM_ISZERO_CORRECT ... answer_sha256=63f588ae... hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_iszero.BIGNUM_ISZERO_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

Verdict: **ADMITTED**. The fed digest and the verdict's `answer_sha256` are the
same (`63f588ae…`).

---

## 4. T11.20.5 — the residual trust boundary, stated plainly

Producer and candidate share **one OCaml process**. The adjudicator validates a
**reported verdict**, not an independently replayed proof object. It is **not
independent logical authority**.

| Piece | Independently validated? | How |
|---|---|---|
| Proof evidence | **yes**, by the kernel | `top_thm()` returns a theorem built from primitive rules; a tactic cannot fabricate one without a soundness bug |
| Dependencies (axiom mask) | **yes**, by the kernel | the theorem's own per-axiom stamp `stamp_of th`, not a session registry or a candidate claim |
| Statement | **no** | `concl th = goal` and the conclusion hash are computed in the producer's process; the expected digest is not yet an independently committed record (T11.1.4) |
| Binary identity | **no** | the producer hashes the ELF from disk in the candidate's process family; the digest binds bytes, not a semantic equivalence, and the kernel does not validate the ELF container |

This is stated in the `verdict.rs` module docs (the "Residual trust boundary"
section), in `src/bin/adjudicate.rs` (`# Residual trust boundary`), and here. A
candidate that prints its own `===VERDICT===` line, or subverts the ML toplevel,
is not stopped by this module; closing that gap is T11.2.3.

---

## 5. Non-regression

### 5.1 Six anchors byte-identical

Re-emitted from `.bench` with the rebuilt `emit`/`emit_x86`:

```
$ sha256sum .bench/xcii114/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   (377206 B)
```

Each is `cmp`-identical to the XCII.112 snapshot in `.bench/xcii112/anchors/`.
The witness API did not move the renderer bytes.

### 5.2 Full suite

```
$ tools/cap.sh --timeout 3000 12G -- cargo test --offline
...
test result: ok. 430 passed; 0 failed; ...            (lib unit tests)
...
test result: ok. 6 passed; 0 failed; 1 ignored; ...   (doctests, incl. the two compile-fail doctests)
```

Aggregate over all binaries: **1118 passed; 0 failed**; rc = 0. No `FAILED`
line and no `panicked at`. `accepted_count_matches_the_verdict_csvs` passes, so
the ledger is untouched at **253**.

### 5.3 Clippy

```
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.53s
rc=0
```

---

## 6. Diff

```
 CHANGELOG.md                |  25 +++++
 TODO.md                     |  27 ++++-
 src/bin/adjudicate.rs       |  60 +++++++++---
 src/tools/arith_derive.rs   | 342 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++---
 src/tools/emit.rs           |  70 +++++++++----
 src/tools/proof_ir.rs       |  38 +++++++-
 src/tools/verdict.rs        | 136 +++++++++++++++++++++++++-
 tests/adjudicate_bin.rs     |  95 +++++++++++++++++-
 tests/tools_arith_derive.rs | 165 ++++++++++++++++++++++++++++----
 tools/sealed_capture.sh     |  18 +++-
 10 files changed, 898 insertions(+), 78 deletions(-)
```

plus this new receipt, `research/receipts/xcii114-zero-witness.md`.

`emit.rs` is a call-site-only diff (one helper plus the three renderer sites).
`ledger/`, `REPORT.md`, `.bench/s2n-bignum-bench/**`, evaluator/setup/objects,
README and tags were not touched; no `.o` file is committed.

---

## 7. What remains (stated, not hidden)

- **The renderer's witness is structural, not a kernel verdict.** At emit time
  there is no `CheckedVerdict` for the pre-loop preamble. The type now refuses a
  raw-string assertion and validates the typed `Initialization` obligation, and
  the kernel still checks the emitted proof, but the renderer path cannot claim
  `is_kernel_checked() == true`. Moving the oracle out of the candidate process
  is T11.2.3.
- **T11.20.3 / T11.20.4** (composition into a versioned boundary structure, and
  an exact elimination certificate) are not touched here.
- **T11.20.6** (`madd` through certified composition) is not touched here.
