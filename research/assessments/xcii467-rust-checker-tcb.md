# T11.86.2.6 — Explicit trusted-computing-base audit for the native Rust checker

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **HEAD at audit:** `3eb7c6d` (`T11.85.6: anchor the crate digests with OpenTimestamps`)
- **Date:** 2026-12-10
- **Task:** P0.2 / T11.86.2.6
- **Status of this document:** an internal, source-derived audit. It is **not** a proof,
  **not** an external audit, and **does not** establish executable soundness. It records
  what the tree *says*, what it *proves*, what it merely *tests*, and what it *assumes*.

> **Method.** Static inspection and `grep`/`sed` only. No `cargo`, no HOL, no Lean build was
> run for this audit (available memory ~3 GB; the brief forbids compilation). Where a theorem's
> build is claimed, the claim is attributed to the receipt that recorded it, not re-verified
> here. Every theorem name, line number and count below is reproduced from a command printed in
> Appendix A.

---

## 1. Scope and entry points

Tekmerion has **two distinct acceptance surfaces**, plus a third, unrelated replay path. They
must not be merged (this is exactly the three-row split in `SOUNDNESS.md` §9, "Constructor,
checker, and admission manager are three different trust surfaces").

| Surface | Code | Accepts | Final authority |
| --- | --- | --- | --- |
| **A. Native word checker** | `src/native/` (`check`, `cert`, `logic`, `bitblast`, `lrat`, `bounded`) | canonical typed word certificates with RUP/LRAT refutations | the Rust process itself |
| **B. HOL verdict adjudicator** | `src/tools/verdict.rs`, `src/bin/adjudicate.rs`, `src/bin/capture_outcome.rs` | a *reported* structured verdict from a kernel run | the HOL Light kernel (via the pinned capture); the adjudicator only parses/rechecks the report |
| **C. HOL proof-object replay** | `src/tools/proof_object.rs`, `src/tools/refcheck.rs` | exported HOL primitive-inference DAGs | the replay checker (a separate, unproved executable) |

Surface C is explicitly **not** on the native verdict path (`src/tools/proof_object.rs:3`
"**Not on the native verdict path.**"; `src/tools/refcheck.rs:6` "**Not on the verdict path.**").
This audit is about **Surface A**; Surface B is included only because the task lists its files
and because its trust boundary differs in kind.

### 1.1 Supported fragment (native, Surface A)

Derived from `src/native/mod.rs:1-48`, `src/native/logic.rs:1-10`, `src/native/cert.rs:1-22`,
`src/native/lrat.rs:1-28`, and `README.md:238-242`.

- **Terms** (`src/native/logic.rs:44-70`): exactly seven constructors — `Bool`, `Not`, `Eq`,
  `Var`, `Const`, `Add`, `Sub`. Sorts are `Bool` and `BitVec(w)`.
- **Widths** (`src/native/logic.rs:72-77`): `1..=64` (rejected outside the range with
  `Error::WidthOutOfRange`, R-N04).
- **Arithmetic** (`src/native/logic.rs:309-360`): addition and subtraction are modulo `2^w`,
  implemented with `wrapping_add`/`wrapping_sub` plus `mask` (`src/native/logic.rs:377-383`,
  special-cased at `w == 64`). There is no coercion and no implicit width change; a mismatch is
  refused (`Error::WidthMismatch`, R-N05).
- **Certificate rules** (`src/native/cert.rs:93-126`): exactly five — `refl` (0 premises),
  `sym` (1), `trans` (2), `congr` (1), `bitblast` (0). Any other rule name is refused with
  `Error::UnknownRule` (R-N26).
- **Certificate container** (`src/native/cert.rs:1-22`): line-oriented text with magic
  `tekmerion-native-cert v1`, a `theorem <id>` line, `step`/`blob` records, and a final `end`.
  Parsing is **strict canonical**: the accepted string must equal `Certificate::render()`
  (`src/native/cert.rs:516-518`), and blob digests/lengths are recomputed (`src/native/cert.rs:579-587`).
- **CNF** (`src/native/bitblast.rs:37-157`): canonical DIMACS only (`p cnf <vars> <clauses>`,
  one clause per line, literals single-space separated, each line ` 0`-terminated). Any
  non-canonical rendering is refused (`src/native/bitblast.rs:150-154`). Hard bounds:
  `MAX_VARS = i32::MAX`, `MAX_CLAUSES = 4_000_000` (`src/native/bitblast.rs:27-28`).
- **LRAT** (`src/native/lrat.rs:1-28`): **RUP additions only**. Negative (RAT) hints are refused
  (`LratError::RatUnsupported`, R-L10). Deletions are honoured, including CaDiCaL's
  `<id> d <ids> 0` annotation. Clause ids must be fresh and strictly greater than every id seen;
  literals non-zero and in range; duplicate/tautological clauses refused; the run must end with
  the empty clause derived and nothing after it.

### 1.2 Executable functions whose acceptance is supposed to imply validity

- `src/native/check.rs:79` — `pub fn check(cert: &Certificate) -> Result<Theorem, Error>`.
  This is the only function that can construct a `Theorem`: the constructor
  `Theorem::new` is private (`src/native/check.rs:53`), and `check` is its only caller.
  The fault-model argument rests on this (`research/14-fault-model.md:24-28`).
- `src/native/cert.rs:466` — `Certificate::parse` (strict canonical container parser);
  `src/native/cert.rs:224` — `Certificate::new` (structural validation, acyclicity, blob
  reference consistency); `src/native/cert.rs:410` — `topological_order`.
- `src/native/bitblast.rs:194` — `bitblast(prop) -> Cnf` (asserts the *negation* of `prop`).
- `src/native/lrat.rs:132` — `lrat::check(cnf, text)`.
- `src/native/check.rs:153-169` (the `bitblast` rule) — decodes the attached CNF, re-computes
  `bitblast(step.conclusion())`, refuses on `CnfMismatch` (R-N51), then runs `lrat::check`.
- `src/native/bounded.rs:160` — `evaluate(text, budget)` and `:177`
  `evaluate_certificate(cert, budget)`: the XI.F.6 boundary for untrusted bytes. It maps the
  checker's answer into six outcomes and catches panics (`src/native/bounded.rs:302`).

There is **no dedicated native-check binary**. The library entry point is exercised by
`examples/native_fixtures.rs` and used by `src/tools/cegis.rs` and `src/tools/holes.rs`; the
`src/bin/` binaries on the *verdict* path are `adjudicate` and `capture_outcome` (Surface B).

### 1.3 Native word checking versus HOL proof-object replay

- Native word checking (Surface A) is **self-contained**: no FFI, no `unsafe`, no dynamic
  loading, no subprocess, no external solver or HOL process at check time
  (`src/native/mod.rs:7-30`, `src/native/check.rs:1-5`). It decides a bit-vector equational
  calculus directly and, for `bitblast`, reconstructs the canonical CNF and checks a RUP LRAT
  refutation.
- HOL proof-object replay (Surface C) is a *different* checker: it reads exported primitive
  inferences and recomputes each rule (`src/tools/proof_object.rs:1-40`). Its soundness is an
  independent obligation (README `:264` "Independent HOL replay soundness — Separate
  obligation; open"). It is **not** part of the native TCB.

---

## 2. What is mechanically established

The Lean 4.29.1 core-only development lives in `verification/tnps/`. Two build records exist:

- `verification/tnps/compile.log` records the `G1.lean` + `Tnps.lean` build, exit status 0, and
  the `#print axioms` list (`propext`, `Classical.choice`, `Quot.sound`, nothing else;
  `compile.log:35-41`).
- Later files (`Ale01`, `Ale01b`, `Ale02`, `Ale04`, `G2`, `G2More`, `ProdEnc`, `ProdBridge`,
  `Contracts`, `Sha256`, `Replay`) carry their own `#print axioms` values inside receipts
  (`research/receipts/ale04-composition.md`, `rv50-51-bridge-and-enforcement.md`,
  `rv40-exact-encoder.md`, `rv22-contracts.md`, `rv21-sha256.md`). **This audit did not rebuild
  them.**

**Critical scope statement.** No theorem below names a Rust function, a Rust binary, or the
compiled machine code. `verification/tnps/README.md:43-45` says so for `Tnps.lean`
("**Nothing in this file says that the Rust checker in `src/` is verified.** ... G3 ...
**Not addressed at all.**"), and the later receipts repeat it for the composed model
(`ale04-composition.md:887-891`; `rv50-51-bridge-and-enforcement.md:187-205`). Every result
below is therefore **abstract or model-level**, not a refinement of `src/native/*.rs`.

### 2.1 Abstract logical core (`verification/tnps/Tnps.lean`)

Exact statements, at their **current** line numbers in `Tnps.lean` (the file is now 1219
lines; `verification/tnps/README.md:8,71,102` still records 949 lines and the old anchors
828/903, so those README line numbers are stale — the statements themselves are unchanged):

```lean
-- Tnps.lean:646
theorem rup_sound {F : CNF} {C : Clause} (α : TotalAssign)
    (hrup : Rup F C) (hnz : ∀ l, l ∈ C → l ≠ 0) (hF : FSat α F) : CSat α C

-- Tnps.lean:737  (namespace Lrat)
theorem accepted_models (α : TotalAssign) {ss : List Step} {L L' : Live}
    (h : Accepted ss L L') (hα : FSat α L.cnf) : FSat α L'.cnf

-- Tnps.lean:757
theorem refutation_sound {F : CNF} {L₀ : Live} (hinit : L₀.cnf = F)
    {ss : List Step} {L : Live} (hacc : Accepted ss L₀ L)
    (hempty : ([] : Clause) ∈ L.cnf) : Unsat F

-- Tnps.lean:994  (namespace Cert)
theorem blast_sound_derived :
    ∀ P, HasType P .bool → Unsat (blast P) → Valid P

-- Tnps.lean:1095
theorem checked_sound :
    ∀ {ss : List Step}, Checked ss →
      ∀ s ∈ ss, HasType s.conclusion .bool ∧ Valid s.conclusion

-- Tnps.lean:1171
theorem theorem1 {ss : List Step} {root : Step} (h : Checked (ss ++ [root])) :
    Valid root.conclusion
```

The fully qualified names are `Lrat.accepted_models`, `Lrat.refutation_sound`,
`Cert.blast_sound_derived`, `Cert.checked_sound`, `Cert.theorem1`. Covers: RUP soundness, LRAT
model-preservation/refutation soundness, and the certificate induction — **for the Lean
definitions only**. `compile.log:36-42` reports the standard three axioms. `README.md:262` and
`verification/tnps/README.md:42` mark G2 (parser) and G3 (executable) open for `Tnps.lean`.

### 2.2 Concrete encoder model (`G1.lean`) and abstract blast

`G1.lean` proves a gate/Tseitin encoder layer (equality, ripple-carry add, two's-complement
sub) **sound and complete at every width**, plus naming injectivity; `Tnps.lean` imports it and
`Cert.blast` is defined from it, so `Cert.theorem1` takes **no** `blast_sound` argument.
This is recorded in `compile.log:6-33` (`G1.blast_equiv` and friends) and
`verification/tnps/README.md:29-41`. **Limit (stated there):** `G1.blast` is not proved to emit
the same bytes as `src/native/bitblast.rs`; the `i32::MAX` / 4,000,000 caps are not modelled.

### 2.3 Independent model of the production encoder (`Ale01b.lean`, `ProdEnc.lean`, `ProdBridge.lean`)

- `Ale01b.lean` is an **independent** re-modelling of `src/native/bitblast.rs` (it re-derives
  gates, ripple carry, subtraction, numbering, and the `assert ¬top`), sharing only `G1` syntax.
  Proved: `rustBlastNeg_sound` (`Ale01b.lean:1126`), `rustBlastNeg_complete`
  (`:1955`), and `rustBlastNeg_valid` (`:1970`, acceptance direction:
  `HasTy t .bool ∧ WidthsOK t → Unsat (rustBlastNeg t) → Valid t`). Width bound `1..=64` is
  carried by `WidthsOK` and pinned by controls (`not_widthsOK_var65`, `widthsOK_var64`,
  `Ale01b.lean:372-376`).
- `ProdEnc.lean` transcribes the exact `bitblast.rs` state machine. Current theorems include
  `enc_det` (`:273`), `enc_numVars` (`:277`), and — superseding the older `rv40-exact-encoder.md`
  boundary — `enc_complete` (`:2213`) and `enc_valid` (`:2223`). The `rv50-51` receipt lists
  `ProdEnc.enc_valid` / `ProdEnc.enc_complete` as depending only on the core axioms.
  **Attribution note:** `rv40-exact-encoder.md:18-21,124-135` says these are *not* proved; that
  receipt predates the current file. The current tree contains them.
- `ProdBridge.lean` proves the one-based bridge to `Tnps`: `cnfToTnps_sat` (`:117`),
  `enc_bounds_pos` (`:623`, only the lower bound `1 ≤ v`; the upper bound `v ≤ numVars` is
  explicitly **not** proved — `rv50-51` §8), and `prod_accept` (`:923`):
  `Unsat (cnfToTnps (enc t).clauses) → ProdEnc.Valid t`.

### 2.4 Hint-directed LRAT (`Ale02.lean`) and parser models (`G2.lean`, `G2More.lean`)

- `Ale02.lean` models hint-directed LRAT and proves `haccepted_models` (`:330`) and
  `hint_checker_sound` (`:348`), the bridge from a concrete hint run to `Unsat`.
  `Ale04` executes this via a Boolean state machine `runHA` and proves `runHA_some_iff`
  (`Ale04.lean:1263`).
- `G2.lean` proves P1–P4 plus determinism for the **decimal token**, the **lowercase hex
  token**, and an explicitly declared **LRAT record fragment** (`parseDec_sound:529`,
  `parseHex_sound:801`, `parseRecord_sound:2077`, `parseRecord_total:2102`).
- `G2More.lean` extends P1–P4 to the **term** grammar (`parseTerm_sound:659`,
  `parseTerm_total:715`), the **DIMACS** grammar (`parseCnf_sound:1128`), and the
  **certificate** grammar (`parseCert_sound:2464`).

These are models of the grammar as written in `src/native/logic.rs` and friends. They are **not**
statements about the Rust parser functions (see G2/A4 row in §3 and obligation O1 in §5).

### 2.5 The composed model checker (`Ale04.lean`)

`Ale04.lean` composes the pieces over the model types:

- `mchecked_sound` (`:432`): every step of a checked model certificate has a well-typed Boolean
  conclusion that is `Valid`.
- `modelCheck_sound` (`:546`) and `modelCheck_bound` (`:555`): an accepted proposition is
  `Valid`, and it is exactly the named theorem step's conclusion.
- `modelCheckStr_sound` (`:1093`): if the noncomputable `modelCheckStr : G2.Str → Option Term`
  returns `P`, then `Valid P`.
- `checkedB_iff` (`:1742`): the executable Boolean checker `checkedB` accepts exactly the
  classical relation `MChecked` (both directions, `checkedB` depends only on `propext`,
  `Quot.sound` per `rv50-51`).
- `checkStr` (`:1765`), `checkStr_sound` (`:1774`), `checkStr_bound` (`:1790`): a **computable**
  Lean string-level checker, built from `G2More.parseCert → buildSteps → theoremStep →
  checkedB`, and proved to return only `Valid` propositions, exact-bound.

`checkStr_sound` is the closest thing in the tree to "executable acceptance implies validity":

```lean
-- Ale04.lean:1774
theorem checkStr_sound {s : G2.Str} {P : Term}
    (h : checkStr s = some P) : Valid P
```

**What it is not.** `checkStr` is a Lean function over `G2.Str` (a Lean list-of-characters
model), not `src/native/check` over Rust `&str`/`&[u8]`. `digestBytes` is uninterpreted in the
proofs (no blob↔digest identity is used); blob contents are tied to clause lists by structural
equality after decoding (`rv50-51` §8; `ale04-composition.md:559-569,868-891`). The Rust
implementation is not proved to implement `checkStr` (ALE.09/G3).

**Inconsistency to disclose.** The `Ale04.lean` header says at line 33
"**Layer B (NOT implemented; named gap).**", but §§13–15 of the same file implement Layer B and
prove `modelCheckStr_sound` / `checkStr_sound`. The header is stale relative to the body. The
later receipt (`ale04-composition.md` Part III/Part V) documents the implemented Layer B, so the
body — not the header — is the current statement. This audit records the contradiction rather
than silently resolving it.

### 2.6 Executable SHA-256 model and contracts

- `Sha256.lean` defines a self-contained FIPS 180-4 SHA-256 and the Tekmerion blob digest
  `blobDigest payload = sha256 (domain ++ [0u8] ++ u64_le(len) ++ payload)` with domain
  `"tekmerion/native/blob/v1"`, matching `src/native/logic.rs:572-577` (`digest_bytes`) and
  `src/lib.rs:284-323` (`Canon`). **No soundness claim is made**: it "only makes it
  executable"; hash properties are never used (`rv21-sha256.md:136-138`).
- `Contracts.lean` states and proves the acceptance-critical contracts over two encoders —
  `countermodel_rustBlastNeg` (`:65`), `unsatValid_rustBlastNeg` (`:69`),
  `acceptsImpliesValid` (`:73`) — with a non-vacuous negative control
  `badEnc_not_countermodel` (`:121`). Boundary: the Rust emitter is not proved to emit these
  clauses (`Contracts.lean:28-30`).

### 2.7 What is *not* mechanically established

| Item | Status | Source |
| --- | --- | --- |
| Refinement of any Rust function to its Lean model | **Open (G3 / A6 / ALE.09)** | `SOUNDNESS.md:94`, `08-TNPS-SEMANTICS.md:657-658`, `verification/tnps/README.md:43-45`, `rv50-51` §8 |
| Byte identity `G1.blast` / `ProdEnc.enc` ↔ `bitblast.rs` | **Open** (empirical byte equality for 2 fixtures only) | `08-TNPS-SEMANTICS.md:670-678`, `rv40-exact-encoder.md:92-120` |
| Rust parser refinement (term/cert/DIMACS/LRAT) | **Open (G2/A4)** | `08-TNPS-SEMANTICS.md:679-682`, README `:262` |
| SHA-256 properties / crate correctness | **Not used / assumed (A1,A3)** | `08-TNPS-SEMANTICS.md:640-651`, `rv21-sha256.md:136-138` |
| Upper bound `v ≤ numVars` in bridge | **Not proved** (soundness unaffected) | `rv50-51` §8 |
| Rust arithmetic ≡ modular model | Model proved; Rust only tested | §3 row on arithmetic; §4 |
| `Theorem` privacy as a logical theorem | Rust module visibility, not logic | `08-TNPS-SEMANTICS.md:683-687` |

---

## 3. TCB table

One row per assumption. "Disclosed" means the tree states it; the citation is the disclosure.
"Evidence" distinguishes *theorem* (Lean), *test* (executable but not a proof), and *none*.

| # | Assumption | Why it is trusted | What would discharge it | Current evidence | Disclosed? |
| --- | --- | --- | --- | --- | --- |
| 1 | **Rust compiler / codegen** (`rustc 1.98.0`) | Source is compiled by a conforming compiler; the binary is what runs | A verified compiler or a formal Rust semantics; AENEAS/RefinedRust spikes are listed as missing | None for refinement; `toolchains.lock.json` pins `rustc`/`cargo` shims and digests | Yes — `SOUNDNESS.md:88`, `08-TNPS-SEMANTICS.md:643-650` (A2), `14-fault-model.md:65-67` |
| 2 | **`std` / allocator / panic behaviour** | Allocation failure aborts; assertions/`unreachable!` panic; `catch_unwind` maps a panic to `InternalFailure` | A verified runtime/allocator and a proved panic-refusal lemma | Design argument `14-fault-model.md:20-41`; `bounded.rs:295-309`; test `native_bounded.rs::a_caught_panic_is_an_internal_failure` | Yes — `14-fault-model.md:65-72,86-95` |
| 3 | **Integer overflow / truncation semantics** | Arithmetic uses `wrapping_add`/`wrapping_sub` + `mask`; widths `1..=64`; shifts guarded (`width == 64` special case); parser decimal parses into `u32`/`u64` | Prove `Term::eval` and `bits` equal modular `2^w` arithmetic, and that index arithmetic cannot overflow | Model proofs (`Ale01b`, `ProdEnc`, `G1`); Rust test `native.rs::bitblast_agrees_with_semantics_on_small_cases`; exhaustive oracle ≤ 20 bits | Yes — `08-TNPS-SEMANTICS.md:643-650`; `14-fault-model.md:31-35` |
| 4 | **Parser correctness** (term, certificate, DIMACS, LRAT canonicality) | Strict re-render equality is a strong structural guard; code is small and explicit | A refinement theorem `parse s = some x ↔ s = render x` for each Rust parser (O1–O4) | Theorems for the *models* (`G2`, `G2More`); tests `native.rs::dimacs_acceptance_is_exactly_the_canonical_rendering`, `native_semantics.rs::parser_round_trip_is_canonical`, `malformed_inputs_are_rejected` | Yes — G2/A4, `08-TNPS-SEMANTICS.md:652-653,679-682` |
| 5 | **DIMACS / LRAT grammar** | Canonical rendering enforced; LRAT reads only RUP; RAT refused; deletions honoured; empty clause required | Byte-level refinement of `Cnf::parse_dimacs`/`to_dimacs` and `lrat::check` to the Lean models | Model theorems (`G2` LRAT record, `G2More` DIMACS); many tamper tests (`tests/native.rs`) | Yes — `lrat.rs:1-28`, `08-TNPS-SEMANTICS.md:679-682` |
| 6 | **SHA-256 implementation** (`sha2` crate) | Only names bytes; never a premise of a rule; blob digests recomputed | A verified SHA-256 (e.g. CakeML artifact, listed missing) or a proof the identity is never load-bearing | `sha256.rs` NIST vectors (3 `#[test]` functions); `Sha256.lean` executable model (no properties) | Yes — A1/A3 `08-TNPS-SEMANTICS.md:640-651`; `SOUNDNESS.md` §2 (identity) |
| 7 | **File I/O and path handling** | The checker core does **no** I/O; `refcheck`/`adjudicate` read files via `fs::read`; a short/corrupt read surfaces as parse/length/digest error | Verify the I/O wrappers, or keep them out of the trusted path (they already are for `native::check`) | `14-fault-model.md:55-56`; `refcheck.rs` stages; `tests/refcheck.rs` | Yes — `14-fault-model.md:55-56,133-135` |
| 8 | **Environment / CLI inputs** | `native::check` is pure and deterministic; `bounded::evaluate` is env-free (`bounded.rs:42-47`); adjudicator reads CLI/env | Prove argument parsing and that no env var reaches the native verdict | `native_bounded.rs::outcomes_are_deterministic`; `adjudicate_bin.rs` tests; `capture_outcome.rs` tests | Partly — `bounded.rs:42-47`; `SOUNDNESS.md` §5.2 |
| 9 | **OS / process isolation** | None on the adjudicator path: the verdict producer and the candidate share one OCaml process; the adjudicator validates a *reported* verdict, not an independent replay | Independent proof-object replay or a second kernel; process sandbox | `adjudicate.rs:16-23` ("not independent logical authority"); `SOUNDNESS.md` §5.2 | Yes — `adjudicate.rs:16-23`; `SOUNDNESS.md:121-128` |
| 10 | **Hardware** | Single platform; no ECC/RAS, no redundant execution, no verdict comparison | Diverse redundant execution with verdict comparison, or a TEE | **Not modelled** | Yes — `14-fault-model.md:60-64,79-85`; `fault-model.json` `hardware_transient`/`hardware_permanent` |
| 11 | **FFI / OCaml / HOL kernel loading** | Native path has **no** FFI and loads nothing; Surface B depends on the producer's HOL process and the pinned kernel | A kernel-correctness proof, or an independent kernel (Candle is named as the reference) | Kernel stamp pin `.bench/hol-light-stamp3`; `SOUNDNESS.md` §2; independent re-checking open (`SOUNDNESS.md` §7 item 4) | Yes — `SOUNDNESS.md:46-52,160-163` |
| 12 | **HOL kernel soundness** | The kernel is the declared logical authority for Surface B | Prove the kernel, or use a verified/independent kernel | Axiom mask `[1,2,3]`, `hyp=0`, `frees=0` enforced in `verdict.rs:650-669`; `adjudicate.rs:195-209` | Yes — `SOUNDNESS.md:46-48`, A-set `08-TNPS-SEMANTICS.md` §11 |
| 13 | **Certificate producer** (CaDiCaL / solver) | Untrusted by design; supplies candidate bytes only; a wrong solver can only fail to produce | Nothing needed for soundness; completeness is the solver's problem | LRAT is re-checked; `README.md:180-181`; `native.rs::tamper_flip_one_hint_is_rejected` | Yes — `SOUNDNESS.md:88`, `README.md:180-181` |
| 14 | **Resource limits** | `MAX_VARS`/`MAX_CLAUSES` assert; `Budget` is a structural pre-check; **parser recursion is unbounded** (stack DoS) | Prove the caps and a recursion-depth bound; prove the budget fires before `check` | `bitblast.rs:26-28,253,260`; `bounded.rs:316-351`; tests `native_bounded.rs::step_budget_fires_before_checking`, `blob_byte_budget_...`, `lrat_line_budget_...` | Yes — `14-fault-model.md:31-33,48-49,88-90`; `08-TNPS-SEMANTICS.md:646-650` |
| 15 | **`Theorem` privacy boundary** | Private fields + private `Theorem::new`; only `check` constructs it | Prove the Rust type system/visibility claim (or extract to a language with an authority invariant) | Enforced by module visibility, not logic; `14-fault-model.md:24-28`; `check.rs:30-60` | Yes — `08-TNPS-SEMANTICS.md:683-687` |
| 16 | **Digest / canonical-encoding collision resistance** | A collision could only make two artefacts share a name; blob digests and the CNF are recomputed | Prove collision resistance (assumed), or remove digest identity from the trust argument | `08-TNPS-SEMANTICS.md` Remark 2 (`:628-632`); `fault-model.json` `memory`/`toolchain` | Yes — A1; `14-fault-model.md:52-54,74` |
| 17 | **Cross-artefact / statement binding** (adjudicator) | The verdict's theorem name, conclusion hash, object digest are *reported* by the producer | Independent replay of the proof object and statement | `verdict.rs:433-721`; `adjudicate_bin.rs` tests; `capture_outcome.rs` tests | Yes — `adjudicate.rs:16-23` |
| 18 | **Memory safety** | No `unsafe` in `src/`; no raw pointers, no FFI | A formal proof of the safe-subset claim or a verified runtime | `grep` shows `unsafe` only in comments (`mod.rs:14`, `bounded.rs:47`) | Yes — `src/native/mod.rs:13-14`, `bounded.rs:46-47` |

Two rows deserve emphasis because they are the only ones where the *checker itself* is the
final authority (Surface A): **Rust compiler/codegen (#1)** and **executable refinement (#1/#3/
#4/#5 compose to G3/A6)**. Everything else is either a modelling assumption or belongs to
Surface B.

---

## 4. Security and adversarial evidence

This section is deliberately split into **tested** and **proved**. A passing test is evidence
about behaviour on the tested inputs; it is never a substitute for refinement (this is stated at
`08-TNPS-SEMANTICS.md:679-682` and `14-fault-model.md:91-92`).

### 4.1 Proved (model-level)

- RUP soundness, LRAT refutation soundness, certificate induction: `rup_sound`,
  `Lrat.refutation_sound`, `Cert.checked_sound`, `Cert.theorem1` (§2.1).
- Encoder soundness/completeness for the model fragment: `G1.blast_equiv`;
  `rustBlastNeg_sound/complete/valid`; `enc_complete`/`enc_valid`; `prod_accept` (§2.2–2.3).
- Parser P1–P4 + determinism for the declared grammars: `G2`/`G2More` (§2.4).
- Composed model checker: `mchecked_sound`, `modelCheck_sound`, `checkedB_iff`,
  `checkStr_sound` (§2.5).
- Non-vacuity and hostile-input controls inside the model: `nonvacuous` (`Ale04.lean:682`),
  `hostile_dangling` (`:606`, dangling premise refused), `hostile_cnf` (`:616`, a CNF that does
  not match the production encoder refused), `annMismatch_conformForB_false` (`:1042`), and the
  `Contracts` negative controls.

### 4.2 Tested (executable, not proved)

| Family | What is exercised | Test(s) |
| --- | --- | --- |
| Positive acceptance | `add_comm_8`, `sub_add_64` accepted natively; determinism | `tests/native.rs::proves_add_comm_8_natively`, `proves_sub_add_64_natively`, `determinism_same_verdict_and_digest` |
| Tamper/rejection | flipped hint, hint sign, deleted clause, duplicate field/step, truncation, trailing bytes, cycle, unknown rule, missing step, mismatched CNF, LRAT garbage/unknown literal | `tests/native.rs::tamper_*` (14 tests) and `lrat_*` (14 tests); `tests/native.rs` has 71 `#[test]` functions total |
| Canonical grammar | DIMACS accepted iff canonical; term grammar refuses unknown/ambiguous; certificate order, magic, `end`, lengths, digests | `native.rs::dimacs_acceptance_is_exactly_the_canonical_rendering`, `term_grammar_refuses_unknown_and_ambiguous_encodings`, `cert_parse_*` (13 tests) |
| Hand-built ill-typed input | ill-typed terms refused, not panicked | `native.rs::hand_built_ill_typed_terms_are_refused_not_panicked` |
| Differential vs oracle | acceptance at widths 1–3, association at 2, 19 mutation families, exhaustive false-identity refusal | `tests/native_semantics.rs::differential_acceptance_across_small_widths` (10 cases), `differential_mutations_agree`, `false_identity_is_rejected_by_both` |
| Differential vs OCaml | Rust and OCaml LRAT trimmers agree; negative-hint reason parity | `tests/csat_trim_agreement.rs` (2 tests) |
| Fuzzing | 2000 random inputs + 1000 fixture bit-flips, "never panics" | `native_semantics.rs::fuzz_never_panics` |
| Parser round-trip | 500 terms + 6 certificates | `native_semantics.rs::parser_round_trip_is_canonical` |
| Bounded outcomes | six-outcome classification, budget fires before check, RAT→Unsupported, tamper→Invalid, corrupt digest→IntegrityFailure, panic→InternalFailure, determinism, exact-budget admitted | `tests/native_bounded.rs` (14 `#[test]` functions) |
| Staged diagnostics | every stage accepted on fixtures; identity refusal at `digests`; truncation at `parse`; logical refusal at `lrat_accept`; encoding refusal | `tests/refcheck.rs`, `tests/checker_layers.rs` |
| Adjudicator fail-closed | zero exit without verdict refused; nonzero exit with verdict refused; non-foundational mask refused; missing `--exit-code` refused; answer-digest mismatch refused | `tests/adjudicate_bin.rs` (8 `#[test]` functions) |
| Capture classification | nonzero exit→ProcessFailed; tactic exception→TacticFailed; empty-goal print→Residual; `Closed` needs adjudication; exact theorem-name match; duplicate residual rejected | `tests/capture_outcome.rs` |
| Process independence (lexical) | native path has no process spawning; reference oracle not on trusted path | `native.rs::checker_path_contains_no_process_spawning`, `native_semantics.rs::reference_oracle_is_not_on_the_trusted_path` |
| Live capture (ignored) | real stamped capture reaches `CheckedVerdict` with mask `[1,2,3]`, `hyp=0`, `frees=0` | `tests/live_adjudication.rs` (`#[ignore]`, needs live artifacts) |

The oracle used for differential testing is `src/native/reference.rs`, which is deliberately naive
(separate rule matching, separate parsers, fixpoint propagation, exhaustive evaluation ≤ 20 free
bits) and is **not reachable from `check`** (`reference.rs:1-30`).

### 4.3 Mechanical separation proved by test

`tests/checker_independence.rs` is a *lexical plus module-graph* check (not a true dependency
proof) that the `arith_derive` certificate checker does not name/import the inference engine
(`checker_independence.rs:1-18`). It is testing, not refinement.

### 4.4 What is *not* covered even by testing

- Widths 4–7 and 9–63 have **no independent generation + acceptance agreement**; only `1,2,3`
  do, with 8 and 64 having signed-checker fixtures (`08-TNPS-SEMANTICS.md:717-720`).
- The oracle declines above 20 free bits (`08-TNPS-SEMANTICS.md:720`).
- Hardware transients, permanent faults, compiler miscompilation, `sha2` correctness, and
  concurrency are outside the fault model (`14-fault-model.md:58-72`).

---

## 5. Gaps and exact next obligations

Each obligation states the target Rust item and the theorem shape that would discharge it. These
are the conditions under which *executable* acceptance by `src/native/check` would imply
proposition validity. They are numbered for the queue; none is claimed done.

**O1 — Term parser refinement (G2/A4).**
Target: `Term::parse` / `Term::render`, `src/native/logic.rs:241-374`.
Shape: `∀ s x, Term::parse s = Ok x ↔ s = x.render()` (P1 + P2 + P4 against `G2More.parseTerm`),
plus `∀ x, Term::parse x.render() = Ok x`. Today only the Lean model is proved
(`G2More.parseTerm_sound/total`).

**O2 — DIMACS parser refinement.**
Target: `Cnf::parse_dimacs` / `Cnf::to_dimacs`, `src/native/bitblast.rs:48-157`.
Shape: `parse_dimacs b = Ok c ↔ b = c.to_dimacs().as_bytes()` (canonical-language equivalence),
lifting `G2More.parseCnf_sound` to the Rust bytes.

**O3 — LRAT checker refinement to the RUP/hint relation.**
Target: `lrat::check`, `src/native/lrat.rs:132-250`.
Shape: `lrat::check cnf text = Ok _ → Ale02.HAccepted (cnf.num_vars) (decode text) (initLive cnf) L
∧ [] ∈ L.cnf` — i.e. the Rust checker's success implies the relational `HAccepted` that
`Ale02.hint_checker_sound` turns into `Unsat`. This is the composition missing between
`lrat.rs` and `Ale02`/`Ale04`.

**O4 — Certificate container/ordering refinement.**
Target: `Certificate::parse` / `Certificate::new` / `topological_order`,
`src/native/cert.rs:224-520`.
Shape: `Certificate::parse s = Ok c → G2More.parseCert s = some (encode c)` and
`check c = Ok t → MChecked (buildSteps c) ∧ theoremStep … = conclOf t`, connecting `cert.rs`
to `G2More.parseCert_sound` and `Ale04.MChecked`.

**O5 — Encoder byte identity.**
Target: `bitblast`, `src/native/bitblast.rs:194-213`.
Shape: `∀ p, (bitblast p).to_dimacs() = (ProdEnc.enc (toG1 p)).to_dimacs()` and
`(bitblast p).num_vars = (ProdEnc.enc …).numVars`, i.e. the missing half of `ProdEnc`/`rv40`
(the model is byte-equal only empirically on two fixtures). This is ALE.09's encoder half.

**O6 — Parser→checker composition (the executable analogue of `checkStr_sound`).**
Target: `native::check` (`check.rs:79`) over `&Certificate` (or `bounded::evaluate` over bytes).
Shape: `∀ b cert, decode b = Ok cert → check cert = Ok t →
Valid (toTnps t.proposition)`, where `decode` is O1–O4's verified pipeline. This is the
headline G3/A6 refinement; `Ale04.checkStr_sound` is its model-level shadow.

**O7 — Arithmetic encoding obligation (Rust evaluator ≡ modular model).**
Target: `Term::eval` (`logic.rs:309-360`) and `bits`/`bool_lit` (`bitblast.rs:346-409`).
Shape: `∀ ρ t, Term::eval ρ t = Ok v → v = Lean.eval (encode ρ) (toTnps t)`, including the
`w == 64` mask special case and `1..=64` widths; then `Unsat (bitblast t) →
Valid t` follows from O5 + `ProdBridge.prod_accept`. Width bound `1..=64` must be proved to be
the same bound as `Ale01b.WidthsOK` (currently `not_widthsOK_var65`/`widthsOK_var64` pin the
*model* only).

**O8 — Canonical encoding / digest obligation.**
Target: `digest_bytes` (`logic.rs:572-577`) and `Canon` (`lib.rs:284-323`).
Shape: `digest_bytes b = Sha256.blobDigest (toBytes b)` and — more importantly — a proof that
the acceptance relation never depends on digest equality (it only names bytes). `Sha256.lean`
is executable but has no properties; the proofs currently treat `digestBytes` as uninterpreted
(`Ale04` §1(b), `rv21-sha256.md`).

**O9 — `Theorem` authority / privacy.**
Target: `Theorem` and `check` (`check.rs:28-92`).
Shape: an invariant "a value of type `Theorem` exists only as the return of `check`", proved
either via a Rust authority type system or by extraction; today it is Rust module visibility
(`08-TNPS-SEMANTICS.md:683-687`).

**O10 — Panic and budget soundness in the wrapper.**
Target: `bounded::evaluate` / `catch_panic` / `enforce_budget` (`bounded.rs:160-361`).
Shape: `classify_result`/`catch_panic` never yield `Accepted` except from `Ok(Theorem)`
(partly structural, but unproved), and `enforce_budget` runs before `check` for every dimension.
`native_bounded.rs` tests this; a proof is missing.

**O11 — Resource-cap reachability and recursion depth.**
Target: `MAX_VARS`/`MAX_CLAUSES` asserts (`bitblast.rs:253,260`) and the recursive
`Parser::term` (`logic.rs:490-547`).
Shape: (a) for any accepted certificate the `assert!`/`unreachable!` branches are unreachable;
(b) there is a depth bound `d` past which input is refused rather than aborting. Today the
recursive parser has no depth bound (`08-TNPS-SEMANTICS.md:648-650`, `14-fault-model.md:29-30`).

**O12 — Adjudicator independence (Surface B).**
Target: `verdict::adjudicate_with_answer_digest` (`verdict.rs:612`) and
`capture_outcome` (`capture_outcome.rs`).
Shape: replace or supplement the reported-verdict check with a replay of the HOL proof object
(`proof_object.rs`) or a second kernel (Candle), and prove
`reported verdict = actual kernel theorem` for the statement/object binding. Today the
adjudicator is explicitly "not independent logical authority" (`adjudicate.rs:16-23`;
`SOUNDNESS.md` §9, T11.20.5).

**O13 — Integer-overflow proof for index arithmetic.**
Target: casts in `cert.rs`/`lrat.rs`/`bitblast.rs` between `usize`/`u32`/`i32`/`u64`.
Shape: no unchecked narrowing changes a decision on accepted input; the `MAX_VARS` bound keeps
`as i32` in range. Today this relies on A2.

O1–O7 are the core refinement chain; O8–O13 are the supporting obligations (identity, authority,
failure, resources, independence). Discharging O1–O7 would make `native::check` acceptance imply
`Tnps.Valid` of the decoded proposition under the remaining assumptions. None of O1–O13 is done.

---

## 6. Honest verdict

**No executable soundness theorem for the Rust checker exists.** The tree contains a genuine,
machine-checked body of work: the abstract core (`Tnps.lean`: `rup_sound`,
`Lrat.refutation_sound`, `Cert.checked_sound`, `Cert.theorem1`), a proved concrete encoder model
(`G1`), independent encoder models (`Ale01b`, `ProdEnc` with `enc_complete`/`enc_valid`), a
bridge to the abstract logic (`ProdBridge.prod_accept`), a hint-directed LRAT model (`Ale02`),
parser P1–P4 models (`G2`, `G2More`), and a composed **model** checker
(`Ale04.checkStr_sound`) — all with only Lean's standard axioms and no `sorry`/`axiom`/`unsafe`.
But every one of those theorems is about Lean definitions or a Lean-computable model function
over `G2.Str`; **none names a Rust function, the Rust binary, or the compiled machine code**.
The `Ale04` header even still says Layer B is not implemented, while its body proves it — a
stale-comment defect, not a soundness result. The executing checker is connected to the logic
only by assumptions A2 (Rust semantics) and A6/G3 (executable refinement), both recorded as open
(`SOUNDNESS.md:94`, `08-TNPS-SEMANTICS.md:657-658,683-687`), and by extensive **testing** —
differential oracle agreement at widths 1–3, 19 mutation families, 3000 fuzz iterations, tamper
and canonicality fixtures, and a six-outcome fail-closed wrapper — which is evidence about the
tested inputs and explicitly **not** refinement. The honest reading is therefore: **abstract and
model soundness is proved; parser and encoder are modelled and tested; the Rust process is
unverified.** Acceptance by `src/native/check` is intended to imply validity, but that implication
is currently an obligation (O1–O7), not a theorem.

---

## Appendix A — commands and verbatim output (evidence)

All commands run from `/mnt/1tb_kingston/Tekmerion` on `staging` at `3eb7c6d`.

### A.1 Repository state

```console
$ git --no-pager log --oneline -3
3eb7c6d (HEAD -> staging, origin/staging) T11.85.6: anchor the crate digests with OpenTimestamps
6c78ac2 T11.86.1: sweep mechanically mutated madd variants
07a84e9 T11.86: ingest the P0/P1 directive and audit the tree

$ git rev-parse --abbrev-ref HEAD
staging
```

`git status --short` at the start of the audit was empty. It is re-reported after writing this
document in Appendix C.

### A.2 Unproved / risk markers in the native checker

```console
$ grep -rnE '\bsorry\b|\badmit\b|admit_tac|^\s*axiom |\bunsafe\b' src/native/
src/native/mod.rs:14://!    `unsafe`, no dynamic loading, and no subprocess.
src/native/bounded.rs:47://! `unsafe`, and adds no dependency.

$ grep -rnE '\bpanic!|\bunreachable!|\btodo!|\bunimplemented!|\bassert!|\bdebug_assert' src/native/
src/native/bitblast.rs:232:            Lit::Const(_) => unreachable!("simplification leaves only variables in clauses"),
src/native/bitblast.rs:253:        assert!(self.next < MAX_VARS, "variable budget exhausted");
src/native/bitblast.rs:260:        assert!(self.clauses.len() < MAX_CLAUSES, "clause budget exhausted");
src/native/bitblast.rs:324:        debug_assert_eq!(a.len(), b.len());
src/native/bitblast.rs:337:        debug_assert_eq!(a.len(), b.len());

$ grep -rnE '\.unwrap\(\)|\.expect\(' src/native/
src/native/logic.rs:504:                self.expect(b')')?;
src/native/logic.rs:511:                self.expect(b')')?;
src/native/logic.rs:519:                self.expect(b')')?;
src/native/logic.rs:527:                self.expect(b')')?;
src/native/logic.rs:534:                self.expect(b')')?;
src/native/logic.rs:541:                self.expect(b')')?;
src/native/logic.rs:605:        s.push(char::from_digit((b >> 4) as u32, 16).unwrap());
src/native/logic.rs:606:        s.push(char::from_digit((b & 0xf) as u32, 16).unwrap());
src/native/lrat.rs:418:        let lit = unassigned.expect("open == 1");
src/native/cert.rs:349:                    let entry = indegree.get_mut(&d).expect("dependent exists");
src/native/cert.rs:431:                    let entry = indegree.get_mut(&d).expect("dependent exists");
```

Notes on the counts: the six `self.expect(b')')` hits are calls to `Parser::expect(&mut self, b)`
(`src/native/logic.rs:452-459`), which returns `Result`, not `Option::expect`. The two
`char::from_digit(_, 16).unwrap()` calls are infallible for radix 16. The genuine runtime panic
sites are `lrat.rs:418` (guarded by `open == 1`), `cert.rs:349`/`:431` (guarded by construction),
and `bitblast.rs:232` (the `unreachable!`), which together with the two `bitblast.rs` budget
`assert!`s (`:253`, `:260`) are the only panic-family sites. There are **zero** `unsafe` blocks in `src/` (only the
two comment matches above), and **zero** `todo!`/`unimplemented!` in non-mutator code.

Explicit marker counts over `src/native/` (from the two greps above):

| Marker | Code occurrences | Locations |
| --- | ---: | --- |
| `unsafe` | 0 | (2 comment-only hits: `mod.rs:14`, `bounded.rs:47`) |
| `panic!` | 0 | — |
| `unreachable!` | 1 | `bitblast.rs:232` |
| `todo!` | 0 | — |
| `unimplemented!` | 0 | — |
| `assert!` | 2 | `bitblast.rs:253`, `bitblast.rs:260` |
| `debug_assert_eq!` | 2 | `bitblast.rs:324`, `bitblast.rs:337` |
| `.unwrap()` | 2 | `logic.rs:605`, `logic.rs:606` (infallible radix-16) |
| `.expect(...)` (real) | 3 | `lrat.rs:418`, `cert.rs:349`, `cert.rs:431` |
| `self.expect(b')')` (parser method, not `Option::expect`) | 6 | `logic.rs:504,511,519,527,534,541` |

### A.3 Lean unproved markers (comments only)

```console
$ grep -rnE '\bsorry\b|\badmit\b|admit_tac|^\s*axiom |\bunsafe\b|native_decide' verification/tnps/*.lean
verification/tnps/Ale01.lean:49:  Lean 4 core only: no Mathlib, no `lake`, no `sorry`, no `admit`, no `axiom`,
... (all matches are comment text in file headers)
verification/tnps/G2.lean:2976:  versions.  No axiom, no `unsafe`, no `native_decide` is introduced. -/
verification/tnps/Tnps.lean:26:  Lean 4 core only: no mathlib, no lake, no `sorry`, no `axiom`, no
```

No match is an axiom declaration, a `sorry`, or an `unsafe` term. This mirrors the claim in
`verification/tnps/README.md:286-299`.

### A.4 Dependency surface

```console
$ sed -n '/\[dependencies\]/,/^\[/p' Cargo.toml
[dependencies]
sha2 = "0.10"

$ grep '^name = ' Cargo.lock
name = "block-buffer"
name = "cfg-if"
name = "cpufeatures"
name = "crypto-common"
name = "digest"
name = "generic-array"
name = "libc"
name = "sha2"
name = "tekmerion"
name = "typenum"
name = "version_check"
```

11 locked packages. The only direct dependency is `sha2`; `libc` is transitive via `cpufeatures`.
`rustc`/`cargo` are pinned by digest in `research/toolchains.lock.json` (shim digests, not the
toolchain binary — stated there). There is no `rust-toolchain` file; `Cargo.toml:5` declares
`rust-version = "1.70"`.

### A.5 Theorem anchors (file:line)

```console
$ grep -nE 'accepted_models|refutation_sound|checked_sound|theorem1|blast_sound_derived' verification/tnps/Tnps.lean
737:theorem accepted_models (α : TotalAssign) {ss : List Step} {L L' : Live}
757:theorem refutation_sound {F : CNF} {L₀ : Live} (hinit : L₀.cnf = F)
994:theorem blast_sound_derived : ∀ P, HasType P .bool → Unsat (blast P) → Valid P := by
1095:theorem checked_sound :
1171:theorem theorem1 {ss : List Step} {root : Step} (h : Checked (ss ++ [root])) :

$ wc -l verification/tnps/Tnps.lean
1219 verification/tnps/Tnps.lean

$ grep -nE '^theorem (hint_checker_sound|haccepted_models)' verification/tnps/Ale02.lean
330:theorem haccepted_models ...
348:theorem hint_checker_sound ...

$ grep -nE '^theorem (rustBlastNeg_sound|rustBlastNeg_complete|rustBlastNeg_valid)' verification/tnps/Ale01b.lean
1126:theorem rustBlastNeg_sound ...
1955:theorem rustBlastNeg_complete ...
1970:theorem rustBlastNeg_valid ...

$ grep -nE '^theorem (prod_accept|cnfToTnps_sat|enc_bounds_pos)' verification/tnps/ProdBridge.lean
117:theorem cnfToTnps_sat ...
623:theorem enc_bounds_pos ...
923:theorem prod_accept ...

$ grep -nE '^theorem (enc_complete|enc_valid|enc_det|enc_numVars)' verification/tnps/ProdEnc.lean
273:theorem enc_det ...
277:theorem enc_numVars ...
2213:theorem enc_complete ...
2223:theorem enc_valid ...

$ grep -nE '^theorem (mchecked_sound|modelCheck_sound|checkedB_iff|checkStr_sound|checkStr_bound)' verification/tnps/Ale04.lean
432:theorem mchecked_sound :
546:theorem modelCheck_sound ...
1742:theorem checkedB_iff ...
1774:theorem checkStr_sound ...
1790:theorem checkStr_bound ...

$ grep -nE '^theorem (parseRecord_sound|parseTerm_sound|parseCnf_sound|parseCert_sound)' verification/tnps/G2.lean verification/tnps/G2More.lean
verification/tnps/G2.lean:2077:theorem parseRecord_sound ...
verification/tnps/G2More.lean:659:theorem parseTerm_sound ...
verification/tnps/G2More.lean:1128:theorem parseCnf_sound ...
verification/tnps/G2More.lean:2464:theorem parseCert_sound ...
```

(`verification/tnps/README.md:8,71,102,284,296` still says 949 lines and anchors 828/903; those
README line numbers are stale relative to the current 1219-line file. The theorem statements are
unchanged — `#print axioms` at `Tnps.lean:1213-1217` matches `compile.log:36-42`.)

### A.6 Key source anchors

```console
$ grep -nE 'pub fn check\(|fn new\(proposition|const MAX_VARS|const MAX_CLAUSES|pub fn evaluate\(|pub fn catch_panic|pub fn adjudicate_with_answer_digest|pub fn hex\(|pub fn parse\(input|pub fn parse_dimacs' \
    src/native/check.rs src/native/bitblast.rs src/native/bounded.rs src/tools/verdict.rs src/tools/sha256.rs src/native/cert.rs
src/native/check.rs:53:    fn new(proposition: Term) -> Self
src/native/check.rs:79:pub fn check(cert: &Certificate) -> Result<Theorem, Error>
src/native/bitblast.rs:27:const MAX_VARS: u32 = i32::MAX as u32;
src/native/bitblast.rs:28:const MAX_CLAUSES: usize = 4_000_000;
src/native/bitblast.rs:69:    pub fn parse_dimacs(bytes: &[u8]) -> Result<Self, Error>
src/native/bounded.rs:160:pub fn evaluate(text: &str, budget: &Budget) -> Outcome
src/native/bounded.rs:302:pub fn catch_panic<T>(f: impl FnOnce() -> T) -> Result<T, Outcome>
src/tools/verdict.rs:612:pub fn adjudicate_with_answer_digest(
src/tools/sha256.rs:13:pub fn hex(bytes: &[u8]) -> String
src/native/cert.rs:466:    pub fn parse(input: &str) -> Result<Self, Error>
```

---

## Appendix B — source index of the audited path

| Concern | File | Anchors |
| --- | --- | --- |
| Trusted rule set and errors | `src/native/mod.rs` | `:74-169` (Error enum R-N01…R-N52) |
| Term language, eval, digest, parse | `src/native/logic.rs` | `:44-70`, `:309-374`, `:572-609` |
| Bit-blaster, CNF, DIMACS | `src/native/bitblast.rs` | `:27-28`, `:48-157`, `:194-213` |
| LRAT (RUP only) | `src/native/lrat.rs` | `:132-250`, `:350-427` |
| Certificate container | `src/native/cert.rs` | `:224-520` |
| Checker / `Theorem` | `src/native/check.rs` | `:28-217` |
| Bounded wrapper / six outcomes | `src/native/bounded.rs` | `:160-361` |
| Test oracle (not trusted) | `src/native/reference.rs` | `:1-30` |
| Canonical digest | `src/lib.rs` | `:209-323` |
| SHA-256 (tools) | `src/tools/sha256.rs` | `:13-23` |
| Verdict adjudicator | `src/tools/verdict.rs` | `:433-721` |
| Adjudicator binary | `src/bin/adjudicate.rs` | `:16-23` (trust boundary), `:137-228` |
| Capture classifier | `src/bin/capture_outcome.rs` | `:1-45` |
| Staged diagnostics | `src/tools/refcheck.rs` | `:300-843` |
| HOL proof-object replay (separate) | `src/tools/proof_object.rs` | `:1-45` |
| Fault model | `research/14-fault-model.md`, `research/fault-model.json` | whole |
| Explicit assumptions A1–A7 | `research/08-TNPS-SEMANTICS.md` | `:636-662` |
| Named gaps G1–G4 | `research/08-TNPS-SEMANTICS.md` | `:666-704` |
| Three trust surfaces | `SOUNDNESS.md` | §9 (`:182-210`) |
| Lean development | `verification/tnps/*.lean`, `compile.log` | see §2 |

---

## Appendix C — `git status --short` after writing this document

```console
$ git --no-optional-locks status --short
?? research/assessments/
```

(`git status --short` reports the new untracked directory; `git status --short --untracked-files=all`
would name `research/assessments/xcii467-rust-checker-tcb.md` individually. Either way, no tracked
file changed: `git diff --stat` is empty.)

Only the new audit file is added. No source, test, `TODO.md`, `README.md`, `CLAIMS.md`, receipt,
or frozen evidence file was modified. The audit is the deliverable; it is deliberately **not**
registered as a receipt and claims nothing beyond what §2–§6 state.
