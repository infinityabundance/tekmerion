# T11.141.6 — Formal executable soundness and reflective certificate checking: bounded status and exact next obligations

- **Date (Coordinated Universal Time, UTC):** 2026-12-30
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging`, `ee49e2c539f594947aca83883bfa7d1f83f81351` with pre-existing working-tree changes for T11.141.3/.4/.5 and two pre-existing untracked files; none of that work was modified, and the two untracked files were not read.
- **Task:** T11.141.6 — advance formal executable soundness and reflective certificate checking; this receipt is a bounded, honest status/obstruction record with actual verification commands, not a claim of G2/G3 completion.
- **Status:** audit + bounded Lean/Rust verification receipt. No git write operation, no branch change, no push; no source, test, verification, documentation, TODO, decision, coverage, ledger, reserve, observation, expected-statement or artifact-binding file was edited.
- **Write set:** this receipt and `research/receipts/t11_141_6_formal_soundness_reflection_measurements/`; scratch `.olean` outputs live under the git-ignored `.bench/t11_141_foundations/oleans/`. Every written blob is below 8,388,608 bytes.
- **Measurements:** `research/receipts/t11_141_6_formal_soundness_reflection_measurements/` (`free_g_before.txt`, `free_g_before_lean.txt`, `free_g_before_rust_test.txt`, `lean_chain_build.txt`, `lean_status_extracts.txt`, `rust_refinement_tests.txt`, `checker_refinement_report.json`).

**Abbreviations:** G1 means trusted-base gap 1 (bit-blaster encoder equivalence); G2 means trusted-base gap 2 (parser specification and canonical-language refinement); G3 means trusted-base gap 3 (executable refinement between the Rust checker and the Lean model); HOL means Higher Order Logic; JSON means JavaScript Object Notation; LRAT means Linear Resolution with Asymmetric Tautology; RUP means Reverse Unit Propagation; SHA-256 means Secure Hash Algorithm 256-bit; TCB means trusted computing base; TSV means tab-separated values; UTC means Coordinated Universal Time; ALE.09 means the named unproved Rust-emitter refinement obligation in the TNPS receipts.

## 0. Compliance, boundaries and resource record

- **No Python.** No Python interpreter was executed for any inspection, edit, build, test or measurement, and no `.py` file was edited.
- **Protected/held-out access.** No protected or held-out target, proof tree, sealed outcome, reserve or coverage/admission ledger was read or edited. Only public committed source, committed receipts and committed certificate fixtures under `tests/fixtures/native/` were read. `research/axis-a/proof-consultations.jsonl` was not modified.
- **TCB and authority preservation.** The authoritative proof checker remains stock HOL Light; `native::check` remains the executable authoritative verdict path; this receipt records no new acceptance authority and no TCB expansion. The Rust refinement harness explicitly reports `tcb_expanded=false` and `unverified_native_computation_replaces_kernel=false` (`checker_refinement_report.json`). The Lean development is a machine-checked mathematical model, not a new oracle on the verdict path.
- **Memory preflight (`AGENTS.md` §7a).** `free -g` before the runs reported available 41 GiB (`free_g_before.txt`, `free_g_before_lean.txt`) and 42 GiB before the Rust tests (`free_g_before_rust_test.txt`). The 16 GiB default would be refused by the mandatory three-times preflight (it requires 48 GiB available), so no 16 GiB run was requested. The Lean chain ran under `tools/cap.sh --timeout 1800 12G` (3 × 12 = 36 GiB ≤ 41 GiB available; preflight verdict `allow`). The targeted Rust tests ran under `tools/cap_cargo.sh --timeout 900 8G` (3 × 8 = 24 GiB ≤ 42 GiB; preflight verdict `allow`). No cap override was used; no proof build (HOL Light) was run.

## 1. Current formal status (evidence-based)

The committed Lean development is substantially larger than the older `verification/tnps/README.md` and `verification/tnps/compile.log` describe. `README.md` still says `Tnps.lean` is 949 lines and still says G2 and G3 are "Not addressed at all" (`README.md:42-43`, `71`, `284`); the actual tracked tree has 14 Lean files and 20,496 lines, with `Tnps.lean` at 1,219 lines. `compile.log` records only the older two-step G1/Tnps build. This is a documentation/receipt drift, reported here and not silently edited (the allowed write set excludes `verification/tnps`). Source line counts and SHA-256 digests are in `lean_status_extracts.txt`.

### 1.1 Actual build: all 14 Lean modules compile, core-only, no extra axioms

Pinned Lean 4.29.1 was used from `/home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean`. Every module in the dependency order compiled to a scratch `.olean` with exit status 0 (`lean_chain_build.txt`):

```text
G1 Tnps G2 Sha256 G2More Ale01 Ale01b Ale02 ProdEnc ProdBridge Ale04 Contracts Replay EvalRefinement
```

The wrapper line was:

```text
cap.sh: group=1928310 rc=0 sampled_group_peak_rss_kb=740072 max_process_vmhwm_kb=735880 elapsed_s=26.515
```

Hygiene grep (`\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide`) matched only comment/header lines (`lean_status_extracts.txt`), never a declaration or proof. The `#print axioms` lines in the compiled output are all standard Lean kernel axioms; the unique counts are `propext` only (69), `propext, Quot.sound` (139), `propext, Classical.choice, Quot.sound` (86), and no axioms (8). No custom axiom, `sorryAx` or `native_decide` appears.

### 1.2 G1 status

- The abstract fragment is discharged in `verification/tnps/G1.lean` (gate layer, ripple-carry add/sub, word/Boolean encoders, `blast_equiv`, `blast_sound`, `blast_complete`, `encWord_inj`).
- The exact production encoder is modelled in `verification/tnps/ProdEnc.lean` with proved `enc_complete` (countermodel preservation) and `enc_valid` (unsatisfiable encoding implies validity), both choice-free. `verification/tnps/ProdBridge.lean` proves one-based bridge satisfaction (`cnfToTnps_sat`), output-variable bounds `enc_bounds_pos`/`enc_bounds_le`/`enc_bounds`, and `prod_accept` (`Unsat (cnfToTnps (enc t).clauses) -> ProdEnc.Valid t`).
- `verification/tnps/Ale01b.lean` is an independent Rust-shaped encoder model with its own soundness/completeness and `Contracts.lean` proves the two-axis soundness contracts plus negative controls for a broken encoder.
- **Open G1 residual:** no theorem states that `src/native/bitblast.rs` emits the same clauses as `ProdEnc.enc` (ALE.09, named in `research/receipts/rv50-51-bridge-and-enforcement.md` §8 and `research/receipts/rv40-exact-encoder.md`). Byte agreement with `tests/fixtures/native/add_comm_8.cert` and `sub_add_64.cert` is `#eval` evidence, not a refinement proof.

### 1.3 G2 status

- `G2.lean` proves P1–P4 and determinism for the declared canonical decimal, lowercase hex, single-separator token layer, LRAT records (including annotated deletions) and LRAT files (`parseRecord_*`, `parseFile_*`, `parseDec_*`, `parseHex_*`, `parseDel_*`).
- `G2More.lean` proves P1–P4 and determinism for the term grammar, DIMACS grammar and certificate grammar (`parseTerm_*`, `parseCnf_*`, `parseCert_*`), with `parseCert` requiring byte-for-byte canonical re-render and `WellFormedCert` enforcing ascending unique ids, sorted unique digests and digest/content agreement.
- Blob digests are now the real executable `Sha256.blobDigest` over the production domain-separated encoding (`G2More.digestBytes`, `G2More.WellFormedCert`), and `Sha256.lean` computes a real SHA-256. The axioms of `G2More`/`Sha256` are standard only.
- Known Rust↔Lean grammar divergences: `research/receipts/xcii651-rust-checker-alignment.md` records that forward premise references, trailing LRAT space and empty deletion `d 0` are now refused on the Rust side as the Lean model refuses them (the three XCII.627 witnesses are rejected by both). The repeated-identical-literal difference remains: Rust is stricter (`LratError::AmbiguousClause`) while Lean `Lrat.NonTaut` only forbids a literal and its negation, so Rust⇒Lean acceptance is not obstructed but bidirectional equivalence is.
- **Open G2 residual:** no theorem connects Rust `src/native/cert.rs` / `lrat.rs` / `logic.rs` parsing and rendering to `G2More.parseCert`/`renderCert` (byte/UTF-8 encoding A1, parser canonicality A2, LRAT grammar A3, digest agreement A6). `G2`/`G2More` are models of the abstract grammar, not proved refinements of the Rust code.

### 1.4 G3 and reflective certificate checking status

- The computable string-level Lean model is `Ale04.checkStr` (`verification/tnps/Ale04.lean`). Proved: `checkedB_iff : checkedB ss = true ↔ MChecked ss`, `checkStr_sound : checkStr s = some P -> Valid P`, and `checkStr_bound : checkStr s = some P -> parseCert/buildSteps/theoremStep return the bound conclusion P`. `Ale04` uses the exact production encoder (`ProdEnc`/`ProdBridge`), the one-based initial LRAT live set and conformance-checked blob decoding.
- The compiled `#eval` transcript in `lean_chain_build.txt` shows the model checker accepting both committed fixtures and returning their propositions:
  ```text
  ../../tests/fixtures/native/add_comm_8.cert: checkStr = SOME Term.eq 8 (Term.add 8 (Term.var 8 121) (Term.var 8 122)) (Term.add 8 (Term.var 8 122) (Term.var 8 121)) (steps 1, blobs 2)
  ../../tests/fixtures/native/sub_add_64.cert: checkStr = SOME Term.eq 64 (Term.sub 64 (Term.add 64 (Term.var 64 121) (Term.var 64 122)) (Term.var 64 122)) (Term.var 64 121) (steps 1, blobs 2)
  ```
  `Replay.lean` also replays both LRAT refutations (`lrat_replay_accepts=true`), rejects a perturbed first hint (`lrat_replay_accepts=false`), checks conformance, and reports `stage=checkedB ACCEPT theorem=0` for both real certificate parses.
- `EvalRefinement.lean` proves the Rust-shaped evaluator model `evalR` corresponds to `Tnps.eval` (`evalR_corresponds`, `Tnps_eval_to_evalR`, `evalR_bool_true_iff`) under total environments, but the executing Rust code is not extracted or interpreted; `RustEvalRefinesModel` is an explicit modelling assumption (see `research/receipts/xcii696-rust-refinement-progress.md`).
- The executable obligation harness in `src/tools/checker_refinement.rs` (T11.128.8) was run natively (`target/debug/t11_128 checker-refinement --json`, log `checker_refinement_report.json`): 29 obligations in the matrix, 4 accept cases validated by `native::check`, 25 reject cases never accepted, 10 of 10 G3 acceptance obligations passed, `formal_refinement_status = "open"`, `formal_proof_blocker.status = "open"`, `tcb_expanded = false`.
- Targeted Rust tests passed under the 8G cap (`rust_refinement_tests.txt`): `t11_125_certificate_ir` 10 passed, 0 failed; `t11_128_refinement` 4 passed, 0 failed; wrapper `cap.sh: group=1930873 rc=0 sampled_group_peak_rss_kb=279932 max_process_vmhwm_kb=246988 elapsed_s=0.902`.
- `certificate_ir.rs` provides a structural certificate DAG/streaming-replay prototype with bounded live state and tamper/cycle tests, but it is not a mechanised reflective checker and is not on the authoritative verdict path. The HOL compact-checker specification/soundness proof remains open (`research/receipts/t11_125_quotient_calculus_and_certificate_ir.md` §5; T11.124.10 and T11.123.12 blockers).
- **Open G3 residual:** there is no mechanised theorem relating `native::Certificate::parse` + `native::check` to `Ale04.checkStr`. `research/receipts/xcii627-rust-refinement.md` §7 enumerates the missing chain and assumptions A1–A11; the harness and the Lean model are evidence about a model, not a Rust refinement proof.

## 2. Bounded verification commands actually run

The exact commands and full outputs are stored in the measurement files; the decisive lines are:

1. Lean dependency-order build (`lean_chain_build.txt`): all 14 modules `rc=0`, elapsed 26.515 s, peak group RSS 740,072 kB, 12G cap preflight allowed at 41 GiB available.
2. Rust refinement harness and certificate IR tests (`rust_refinement_tests.txt`): 10 and 4 tests passed; preflight `available_gb=42 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0`.
3. Native report (`checker_refinement_report.json`): 29 obligations (4 accept validated, 25 reject never accepted), 10/10 G3 obligations, formal status open, `tcb_expanded=false`.

## 3. Exact next mechanised theorem / obligation

### 3.1 Blocking G3 obligation (requires a Rust code-to-model bridge)

The precise missing refinement statement (to live in a dedicated Lean interface module, for example `verification/tnps/RustRefinement.lean`) is:

```lean
-- RustAccept(b) is native::Certificate::parse b = Ok c and native::check c = Ok t.
theorem rust_check_refines_checkStr :
  ∀ (b : ByteArray) (P : RustTerm),
    RustAccept b = some P →
    ∃ (s : G2.Str) (P' : Term),
      s = bytesToStr b ∧ Ale04.checkStr s = some P' ∧
      statementCorresponds P P'
```

where `statementCorresponds` relates the Rust theorem proposition to the translated Lean `Term` under `nameNat` and `EvalRefinement.toTnps`. This is **not** proved and cannot be proved from the current repository: the executing Rust functions (`src/native/{logic,cert,lrat,bitblast,check}.rs`) have no formal semantics or extraction in Lean. The required staged obligations are the N1–N7 list in `research/receipts/xcii627-rust-refinement.md` §7 with A1–A11:

- `rust_parse_cert_refines_G2More_parseCert` and render agreement (A1/A2/A3; the three known language divergences are closed on the Rust side per xcii651, leaving the repeated-literal asymmetry);
- `rust_lrat_check_implies_Ale02_HAccepted` (A3/A7) and `rust_check_implies_Ale04_checkStr` (A4: Rust Kahn order versus Lean list-order premise check);
- `rust_bitblast_equals_ProdEnc_enc` (A5/ALE.09);
- digest equality `∀ payload, Sha256.blobDigest payload = Rust logic::digest_bytes payload` (A6/N4);
- `rust_eval_refines_Tnps_eval` (A11/N6), discharging the explicit `RustEvalRefinesModel` assumption of `EvalRefinement.lean`;
- runtime/resource/arithmetic model for `u64`, `usize`, allocation caps and panic freedom (A8/N7), with A9 trusted I/O and statement binding, A10 name translation.

What exists now: model-level Lean proofs, `EvalRefinement` model correspondence, differential tests (`tests/xcii627_refinement.rs`, `tests/native_semantics.rs`, fixtures), the independent Rust oracle in `src/native/reference.rs` (itself not proved equal to Lean), and the `checker_refinement` executable obligation harness. None of these is a refinement theorem. A realistic route requires a verified extraction/translation-validation layer or an executable-model bridge, not a hand table.

### 3.2 Next pure-Lean mechanised theorem (achievable without Rust extraction)

The next concrete lemma that closes the common-representation gap between the production-encoder checker and the abstract `Tnps.Cert` theorem is the semantic equivalence of the two encoders on well-typed Boolean terms:

```lean
theorem prodEnc_blast_valid_iff (P : Term) (hty : HasType P Ty.bool) :
  Unsat (ProdBridge.cnfToTnps (ProdEnc.enc (Bridge.tT P)).clauses) ↔
  Unsat (Cert.blast P)
```

Both directions are supported by existing ingredients: `ProdBridge.prod_accept`/`ProdEnc.enc_valid` and `ProdEnc.enc_complete` for the production side, and `Cert.blast_sound_derived` plus the completeness direction available from `G1.blast_equiv`/`G1.blast_complete` transported through `Bridge` for the abstract side (the abstract completeness lemma is not currently exported from `Tnps.lean`). Once this is proved, the obstruction to translating `Ale04.MChecked` into `Tnps.Cert.Checked` is isolated: `Tnps.Cert.Justified.bitblast` currently requires an accepted LRAT refutation of `Cert.blast` (the G1 encoding), whereas `Ale04` carries an LRAT refutation of the production `ProdEnc` CNF; a translation theorem `checkStr_to_Cert` therefore also needs either an LRAT-refutation transfer lemma between the two CNFs or a parameterised `Tnps.Cert` rule `bitblastProd` with its own soundness proof. Files: `verification/tnps/Tnps.lean`, `ProdEnc.lean`, `ProdBridge.lean`, `Ale04.lean`; tests/harness: `tests/t11_128_refinement.rs`, `tests/t11_125_certificate_ir.rs`, the two native certificate fixtures, and the current `#eval` acceptance transcript.

### 3.3 Reflective checking in stock HOL

No HOL reflective checker is mechanised. Exact blockers recorded in committed receipts: T11.125.5 (HOL Light compact-checker specification and soundness proof open), T11.124.10 (formal compact certificate-checker specification/soundness inside HOL plus executable-checker integration not claimed), T11.123.12 (reflective arithmetic in stock HOL requires a formal HOL soundness proof and stock-HOL integration; not attempted). The next formal step is a HOL Light specification of a compact certificate checker plus a soundness proof against the stock kernel; until then `checkStr` and `certificate_ir::streaming_replay` must remain models/prototypes, not acceptance authority, and no TCB member may be added without a decision record.

## 4. Preserved stock-HOL / TCB boundaries

- Authoritative acceptance remains stock HOL Light and the existing `native::check` verdict path; the Lean development and the Rust obligation harness do not decide acceptance.
- The Lean development uses only Lean's standard axioms (`propext`, `Quot.sound`, and `Classical.choice` through classical case splits in `Ale04.checkStr`/`Tnps`); no custom axiom, `sorry`, `admit`, `unsafe` or `native_decide` is present.
- `checker_refinement` reports `tcb_expanded=false`, `unverified_native_computation_replaces_kernel=false`, and `formal_proof_produced=false`; its budget is a declared structural envelope, not a kernel/memory claim.
- No sealed/holdout/reserve/coverage state was accessed or changed; no new trusted base member or acceptance channel was introduced.

## 5. Honest limits

- This receipt records actual formal progress already present in the tracked Lean tree and verifies that the whole current chain compiles and that both committed fixtures are accepted by the model checker; it does **not** prove G2/G3, does **not** discharge `RustEvalRefinesModel`, does **not** prove ALE.09, and does **not** produce a mechanised HOL reflective checker.
- `verification/tnps/README.md` and `compile.log` are stale relative to the tree (line counts and "G2/G3 not addressed" statements); that drift is reported here rather than edited.
- The Lean build executed the real parser/checker only on the two committed certificate fixtures; this is bounded execution evidence, not a general correctness or performance claim.
- The exact next pure-Lean theorem and the G3 refinement statement are proposed obligations; neither is claimed as proved in this task.
