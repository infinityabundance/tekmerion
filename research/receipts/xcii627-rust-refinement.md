# XCII.627 / T11.104.13 — executable refinement obligation for the native certificate checker

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `23d12e6` (working tree starts clean; nothing committed,
  pushed, tagged, or branched).
- **Task:** T11.104.13 (P1), acceptance: a refinement obligation with a proof or a named
  missing step.
- **New files only:** `research/receipts/xcii627-rust-refinement.md`,
  `tests/xcii627_refinement.rs`; scratch under `.bench/xcii627/` (git-ignored). No
  `src/**` change, so no census refresh is required.
- **Outcome in one line:** the Lean model's string-level checker has a checked
  soundness theorem (`Ale04.checkStr_sound : checkStr s = some P → Valid P`), and the
  Rust checker matches it on both committed fixtures, **but the unconditional
  "Rust accepts ⇒ model accepts" implication is FALSE today** (three concrete
  counterexamples below); the refinement is stated under explicit assumptions and the
  remaining executable-refinement step (G3 / ALE.09) is named unproved.
- **Lean toolchain status:** contrary to `xcii477-carry-mask.md` §5, the pinned
  toolchain **is present** at
  `/home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean` and was invoked
  successfully here. No claim about Rust↔Lean equivalence is made from that: Lean
  checked the **model**, not the Rust executable.

---

## 0. Resource record

`free -g` immediately before any work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          28          80           0          15          96
Swap:            125          37          87
```

Available `96 GiB ≥ 3 × 12 GiB`; disk on `/mnt/1tb_kingston` had `70 G` free
(`≥ 3 G`). Every build/test command ran through `tools/cap.sh`; no cap fired
(`rc=0` on every successful run). Verbatim `cap.sh` summary lines are in §6.5.

---

## 1. The Lean side: two models and their exact conclusions

There are two model layers in `verification/tnps/`; this receipt keeps them distinct.

### 1.1 Abstract certificate logic (`Tnps.lean`)

Compiled in this session; verbatim output from `.bench/xcii627/build.log`:

```
'Cert.theorem1' depends on axioms: [propext, Classical.choice, Quot.sound]
'Cert.blast_sound_derived' depends on axioms: [propext, Classical.choice, Quot.sound]
@Cert.theorem1 : ∀ {ss : List Cert.Step} {root : Cert.Step}, Cert.Checked (ss ++ [root]) → Valid root.conclusion
@Cert.checked_sound : ∀ {ss : List Cert.Step},
  Cert.Checked ss → ∀ (s : Cert.Step), s ∈ ss → HasType s.conclusion Ty.bool ∧ Valid s.conclusion
```

- `Cert.checked_sound` is at `verification/tnps/Tnps.lean:1095`;
  `Cert.theorem1` at `verification/tnps/Tnps.lean:1171`.
- `Cert.Step` (`Tnps.lean:1019`; see `Step` in Part 4) uses **premise
  positions** (`earlier[p]?`), not ids; `Cert.Checked` checks steps in list order.
- `Cert.blast` (`Tnps.lean:984`) is `Bridge.tCnf (G1.blast (G1.Term.not (Bridge.tT P)))`
  — the **G1** encoder, not the production `ProdEnc` model used by `Ale04`.
- Both theorems conclude `Valid root.conclusion` / `Valid s.conclusion`, where
  `Valid` (`Tnps.lean:108`) is
  `∀ ρ : Nat → Nat, eval ρ P = some (.bool true)`.

### 1.2 String-level production checker (`Ale04.lean` + `G2More` + `G2` + `ProdEnc` + `Ale02`)

Compiled in this session; verbatim output from `.bench/xcii627/build2.log`:

```
@Ale04.modelCheck_sound : ∀ {ss : List Ale04.MStep} {i : Nat} {P : Term}, Ale04.ModelAccepts ss i P → Valid P
@Ale04.checkStr_sound : ∀ {s : G2.Str} {P : Term}, Ale04.checkStr s = some P → Valid P
@Ale04.checkStr_bound : ∀ {s : G2.Str} {P : Term},
  Ale04.checkStr s = some P →
    ∃ cert ss ts,
      G2More.parseCert s = some cert ∧
        Ale04.buildSteps cert.val cert.val.steps = some ss ∧
          Ale04.theoremStep ss cert.val.thm = some ts ∧ P = Ale04.conclOf ts
'Ale04.checkStr_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.checkStr_bound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.checkedB_iff' depends on axioms: [propext, Quot.sound]
```

- `Ale04.checkStr : G2.Str → Option Term` (`Ale04.lean:1765`) is the computable
  string-level checker: `parseCert → buildSteps → theoremStep → checkedB`.
- `Ale04.checkStr_sound` (`Ale04.lean:1774`) gives **`Valid P`**, the same conclusion
  predicate as `Cert.theorem1` (`Valid root.conclusion`). It proves validity directly
  through `mchecked_sound` (`Ale04.lean:432`), `Ale02.hint_checker_sound`
  (`Ale02.lean:348`), and `ProdBridge.prod_accept` (`ProdBridge.lean:923`); it does not
  produce a `Tnps.Cert.Checked` object.
- Production encoder bridge: `ProdEnc.enc_valid` (`ProdEnc.lean:2223`),
  `ProdBridge.enc_bounds` (`ProdBridge.lean:915`),
  `ProdBridge.prod_accept` (`ProdBridge.lean:923`).
- Parser/grammar results: `G2More.parseCert_sound` (`G2More.lean:2464`),
  `parseCert_render` (`G2More.lean:2486`), `G2.parseFile` (`G2.lean:2250`),
  `G2.conformForB` (`G2.lean:2703`).

**What this is not.** There is no theorem in `verification/tnps/` that any function in
`src/native/*.rs` implements `G2More.parseCert`, `ProdEnc.enc`, `Ale02.checkHints`,
`G2.parseFile`, or `Ale04.checkStr`. That is exactly the missing executable
refinement (G3 / ALE.09).

---

## 2. The refinement obligation (exact statement)

### 2.1 Notation

Let `b : Vec<u8>` be certificate bytes, `s` a statement term, and define:

```text
rust_accepts(b)  :=  ∃ (text : String) (cert : Certificate) (thm : Theorem),
      std::str::from_utf8(b) = Ok text
    ∧ native::cert::Certificate::parse(text) = Ok cert
    ∧ native::check::check(&cert) = Ok thm
    ∧ s = thm.proposition()
```

(`bounded::evaluate_certificate` / `evaluate` reach the same `check` verdict whenever
its pre-check budget does not fire; `Outcome::Accepted{proposition,..}` corresponds to
`check = Ok` with the same proposition.)

Define the conversion of accepted bytes/terms into the Lean model:

```text
encodeBytes(b)  : G2.Str := b.map (fun byte => Char.ofNat byte)      -- Ale04.bytesToStr
translateTerm(t : Term) : Tnps.Term := Ale04.toTnps (translateRaw t)
  -- Bool/Not/Eq/Add/Sub/Const constructor-wise;
  -- Var{width, name} -> Term.var width (Ale04.nameNat (name.toList))
translateRaw(t) : G2More.RawTerm       -- the same tree with G2.Str names
```

The model prediction for `b` is:

```text
model_check(b, s)  :=  Ale04.checkStr (encodeBytes b) = some (translateTerm s)
```

### 2.2 The obligation

**Refinement obligation (R).** Under the enumerated assumptions A1–A11 in §4:

```text
rust_accepts(b, s)  ⇒  Ale04.checkStr (encodeBytes b) = some (translateTerm s)
```

and consequently, by the already checked `Ale04.checkStr_sound`,

```text
rust_accepts(b, s)  ⇒  Tnps.Valid (translateTerm s)
```

`Tnps.Valid (translateTerm s)` is the conclusion form of `Tnps.Cert.theorem1`
(`Valid root.conclusion`) and the validity conjunct of `Tnps.Cert.checked_sound`.
(If "the conclusion holds for `s`" means `s` is valid under the **Rust** evaluator
`Term::eval`, one additionally needs an evaluator-refinement lemma A11; see §4.)

### 2.3 The unconditional statement is false today

Three concrete certificate inputs are **accepted by the Rust checker** and return
`Ale04.checkStr = none` in the Lean model. They are in §6.3. Therefore (R) cannot be
asserted without either the assumptions below or a fix to Rust/the model. They are
named missing steps in §7, not hidden in prose.

---

## 3. Mapping table (Lean model ↔ executing Rust)

All paths relative to the repository root. "Correspondence" is the intended
input/output relation; none of the rows is a proved refinement unless stated.

| Component | Lean model (file:line) | Rust implementation (file:line) | Input/output correspondence and refusal paths |
|---|---|---|---|
| Certificate input text | `G2.Str = List Char` (`G2.lean:79`); `bytesToStr` (`Ale04.lean:797`) | `Certificate::parse(input: &str)` (`src/native/cert.rs:466`); UTF-8 bytes via `std::str` (`check.rs:161-166` for LRAT) | Accepted certificate is ASCII canonical render, so `encodeBytes` agrees char-for-char with `&str`. Non-UTF-8 / non-ASCII is outside the statement (A1). |
| Term grammar / render | `G2More.RawTerm` (`271`), `widthOf`/`WellTyped` (`282`,`295`), `renderRaw` (`327`), `parseTerm` (`436`), `parseTerm_sound` (`659`), `parseTerm_render` (`686`) | `Term` (`src/native/logic.rs:44`), `Term::parse` (`363`), `Term::render` (`241`), `Term::validate` (`171`), `Term::eval` (`311`) | Same seven constructors; widths `1..=64`; const fits width; canonical ASCII names; strict re-render equality. Rust rejects non-UTF-8/unknown tags/widths/overflow; Lean `WellTyped` accepts the same typed fragment. |
| Names → model variables | `Ale04.nameNat` (`104`), `nameNat_injective` (`112`) | Rust `String` name in `Term::Var` (`logic.rs:52-55`); `canonical_name` (`79`) | Same-name ↔ same `nameNat`; distinct ASCII names encode distinctly (`nameNat_injective` proved). Numbers > ASCII in Lean are unreachable from Rust (A10). |
| Term translation | `Ale04.toTnps` (`160`), `sortOf` (`734`), `wellTyped_hasType` (`750`) | no Rust counterpart (definitional translation of `Term`) | Structure-preserving; `Var` uses `nameNat`; `Const` values are `u64` in Rust, `< 2^w` after validation, matching `WellTyped` (`G2More.lean:295`). |
| Statement semantics | `Ty` (`Tnps.lean:29`), `HasType` (`65`), `eval` (`85`), `Valid` (`108`), `eval_bool` (`125`) | `Sort` (`logic.rs:20`), `Term::sort` (`155`), `Term::eval` (`311`), `Value` (`37`) | Intended `eval_refinement`: `Term::eval` masks to width and wraps add/sub with `wrapping_add`/`wrapping_sub`; Lean `eval` masks with `% 2^n`. Not proved; A11 names it. |
| CNF container / DIMACS | `G2More.CnfRaw` (`862`), `WellFormedCnf` (`868`), `renderCnf` (`879`), `parseCnfLoose` (`927`), `parseCnf` (`947`), `parseCnf_sound` (`1128`), `parseCnf_render` (`1150`) | `Cnf` (`src/native/bitblast.rs:32`), `to_dimacs` (`48`), `parse_dimacs` (`69`) | Canonical `p cnf <vars> <clauses>` plus one `... 0` line per clause; lowercase/leading-zero/range checks; Rust additionally enforces `MAX_VARS`, `MAX_CLAUSES` (`bitblast.rs:27-28`, `98-103`) and UTF-8. Rust-accepted canonical DIMACS ⇒ Lean parse (A2, A5). |
| Bit-blaster model | `ProdEnc.initialSt` (`121`), `lookupVar` (`124`), `allocBits` (`129`), `andL` (`142`), `xorL` (`152`), `orL` (`162`), `xnorL` (`167`), `majL` (`172`), `addBitsL` (`182`), `eqBitsL` (`192`), `bitsL` (`202`), `boolLitL` (`224`), `assertNeg` (`245`), `enc` (`253`) | `bitblast` (`bitblast.rs:194`), `Blaster` (`237`), `fresh` (`252`), `clause` (`259`), `and` (`264`), `or` (`285`), `xor` (`289`), `xnor` (`311`), `majority` (`315`), `add_bits` (`323`), `eq_bits` (`336`), `bits` (`346`), `bool_lit` (`389`) | Intended structural equality: same one-based fresh counter, gate clause order, constant folding, ripple-carry/sub two's-complement, equality chain, `top.neg()` assertion, `numVars = next-1`. **Only empirical fixture byte equality**, no refinement theorem (A5). |
| Encoder soundness | `ProdEnc.enc_complete` (`2213`), `enc_valid` (`2223`), `ProdBridge.cnfToTnps` (`69`), `litToTnps` (`63`), `cnfToTnps_sat` (`117`), `enc_bounds` (`915`), `prod_accept` (`923`); also independent `Ale01b.rustBlastNeg_valid` | `native::bitblast` (`bitblast.rs:194`) and `native::check::apply_rule` bitblast branch (`check.rs:153-169`) | Model proves `Unsat (cnfToTnps (enc t).clauses) → Valid t`; Rust checks equality of `attached` and freshly computed `bitblast(conclusion)` then checks LRAT refutation. Needs encoder equality/soundness refinement (A5); `Ale04` uses `ProdEnc`, `Tnps.Cert` uses `G1.blast`/`Cert.blast`. |
| Certificate AST / canonical rules | `G2More.BlobKind` (`1529`), `Rule` (`1542`), `RStep` (`1552`), `RBlob` (`1558`), `RCert` (`1564`), `renderCert` (`1593`), `WellFormedCert` (`1643`), `parseCertLoose` (`2417`), `parseCert` (`2438`) | `BlobKind` (`cert.rs:35`), `Rule` (`95`), `Step` (`130`), `Blob` (`59`), `Certificate` (`216`), `Certificate::new` (`224`), `validate` (`287`), `render` (`443`), `parse` (`466`), `parse_step` (`523`), `parse_blob` (`570`) | Same five rules/arities; conclusions Boolean and well-typed; strictly ascending unique step ids; blobs sorted by `(kind,digest)` (`Cnf < Lrat`, bytewise lexicographic digest); unique blob digests; every referenced blob present/used under right kind; canonical re-render. Rust sorts in `new` then requires `render()==input`; Rust rejects dangling refs at parse, Lean rejects at `MChecked`/`checkedB` (Rust stricter/earlier is safe). |
| Blob identity / hex | `G2More.Digest` (`1420`), `renderHex`/`parseHex` (`G2.lean:777`, etc.), `G2More.digestBytes` (`1435`), `Sha256.blobDigest` (`Sha256.lean:171`) | `Digest` (`src/lib.rs:211`), `Digest::parse_hex` (`230`), `logic::digest_bytes` (`src/native/logic.rs:573`), `Canon::new/bytes/finish` (`src/lib.rs:287,298,317`), `decode_hex` (`logic.rs:580`), `parse_blob` (`cert.rs:570`) | Both length-prefix and domain-separate the payload; Lean computes SHA-256 executably; Rust uses `sha2`. Accepted blob identity requires hash agreement (A6) and lowercase hex (Rust `render`/`decode_hex` enforce lowercase; `Digest::parse_hex` accepts uppercase but re-render rejects). |
| LRAT grammar / file | `G2.File` (`G2.lean:2243`), `G2.parseFile` (`2250`), `G2.parseRecord` (`1732`), `parseDel` (`1684`), `parseAdd` (`1697`), `parseAnnDel` (`1716`), `conformFrom`/`conformForB` (`2631`,`2703`) | `lrat::check` (`src/native/lrat.rs:132`), line loop (`157-244`), `token` (`252`), `parse_ids` (`273`), `parse_literals` (`296`), `parse_hints` (`330`), `parse_u64` (`429`), `parse_i64` (`442`) | Intended: same decimal tokens, `id lits 0 hints 0`, `d ids 0`, `<id> d ids 0`, final newline, single spaces, annotations, positive canonical ids/literals, no records after empty clause. **Two known language gaps** (trailing space, empty deletion `d 0`) and Lean is more permissive on repeated identical literals; see §6.3/§7. |
| LRAT conformance/history | `G2.conformForB initial records` (`G2.lean:2703`), `G2.ConformFor` (`G2.lean:2699`), `G2.conformFrom_add_ids_gt` (`G2.lean:2723`), `G2.initial_ids_below` (`G2.lean:2752`), `recordToHSteps` (`Ale04.lean:866`), `decLratBlobFor` (`943`) | `lrat::check`: initial id map `i+1` (`145-147`), `max_id` monotonic (`149`, `219-221`, `235-237`), deletion live/duplicate (`169-211`), annotation `last_added == Some(id)` (`191-197`) | Both require additions strictly above initial clause count and previous ids, deletions live, deleted ids not reused, annotation follows most recent addition, no records after empty clause. Rust checks deletion live in the same pass; Lean `conformForB` checks history and `HAccepted` checks live. |
| Hint-directed RUP | `Tnps.scan` (`Tnps.lean:440`), `Tnps.Rup`/`rup_sound` (`641`,`646`), `Ale02.falsify` (`64`), `lookup` (`69`), `checkHints` (`76`), `HintsOK` (`88`), `HStep` (`298`), `InRange` (`303`), `NoAfterEmpty` (`307`), `HAccepted` (`316`), `haccepted_models` (`330`), `hint_checker_sound` (`348`) | `lrat::check_rup` (`350-427`): falsify candidate (`358-364`), per-hint unit/sat/conflict scan (`367-421`), conflict must be final (`400-409`), initial `assign` size `num_vars+1`; literal range (`306`), repeated/taut clause refusal (`310-321`), empty-clause requirement (`239-248`) | Same falsifying convention (`+lit ↦ var=false`, `-lit ↦ var=true`), hint order, unit propagation, final-conflict-only, no RAT hints, deletions remove live ids, final empty clause required. `falsify` tie-breaking differs only on duplicate/tautological clauses, which Rust rejects for added clauses and `HAccepted` requires `NonTaut`; `hints_sound` additionally assumes `NodupCnf` but `mchecked_sound` uses semantic `hint_checker_sound`. |
| Certificate rule checker | `Ale04.MRule` (`324`), `MStep` (`338`), `conclOf` (`346`), `encCnf` (`355`), `encNumVars` (`358`), `atConcl` (`368`), `ShapeOK` (`387`), `MChecked` (`413`), `mchecked_sound` (`432`), `buildStep` (`968`), `buildSteps` (`988`), `runHA` (`1254`), `bitblastB` (`1627`), `shapeOKB` (`1656`), `checkedFrom` (`1688`), `checkedB` (`1695`), `checkStr` (`1765`), `theoremStep` (`523`) | `native::check::check` (`src/native/check.rs:79`), `apply_rule` (`94-170`), `premise` (`173`), `as_eq` (`177`), `congruent` (`185`), `Theorem` (`33`); `Certificate::topological_order` (`cert.rs:410`) | Same rules; premise resolved by id (`atConcl` ↔ `proved.get`/`Certificate::validate` id lookup). Rust uses Kahn topological order (allows forward refs); Lean `checkedB` checks list order and premises in prefix ⇒ needs A4 (premise id < step id). Bitblast compares clause list and numVars (`encCnf`/`encNumVars`) and runs hint checker from `initLive cnf`; Rust compares parsed CNF `Cnf` (clauses+num_vars) with `bitblast(conclusion)` and runs `lrat::check`. |
| Initial live set / range bound | `Ale04.initLiveFrom` (`211`), `initLive` (`219`), `initLive_cnf` (`228`), `initLive_id_bounds` (`270`) | `lrat::check`: `clauses` seeded `(i+1)` (`145-147`); `assign` length `num_vars+1` (`358`); additions range-checked against `cnf.num_vars()` (`296-308`, `350`) | Lean initial ids `1..|cnf|`, matching Rust; `fuel` is DIMACS `numVars`, and `ShapeOK` checks `fuel = encNumVars(c)`; Rust `Cnf` equality checks `num_vars` equality too. |
| Wrapper / verdict surfaces | no Lean model for `Budget`/`Outcome`; `Ale04.checkStr` is the logical checkpoint | `bounded::evaluate` (`bounded.rs:160`), `evaluate_certificate` (`177`), `enforce_budget` (`316`); `tools/refcheck.rs` diagnostic (not verdict path); `src/bin/refcheck.rs` CLI | `Outcome::Accepted` is produced only when `check` returns `Ok` and budget does not fire; diagnostics do not alter acceptance. Model completeness for budgets is not claimed. |
| Soundness conclusion | `Ale04.checkStr_sound` (`1774`), `Ale04.checkStr_bound` (`1790`), `modelCheck_sound` (`546`), `checkedB_iff` (`1742`); abstract `Cert.checked_sound` (`Tnps.lean:1095`), `Cert.theorem1` (`1171`) | `Theorem::new` (`check.rs:53`), `check` returns root proposition (`79-92`) | Target conclusion `Tnps.Valid (translateTerm s)`; `checkStr_sound` supplies it once `model_check(b,s)` holds. `Theorem.digest` is not in the Lean model. |

---

## 4. Enumerated assumptions (for obligation (R))

These are the side conditions under which the stated implication is intended. They
are **assumptions/obligations**, not proved facts.

- **A1 — Byte/text encoding.** `b` is valid UTF-8 and, for an accepted certificate,
  the canonical render is ASCII, so `bytesToStr b` equals the `&str` character list;
  LRAT/DIMACS payloads of accepted certificates are likewise ASCII/UTF-8.
  *(Why needed: `bytesToStr` maps bytes `0..255` to codepoints; Rust rejects non-UTF-8
  LRAT and its canonical certificate render is ASCII. Derivable from A2/A7 but not
  yet proved as a separate lemma.)*

- **A2 — Certificate grammar/canonicality.** Every Rust-accepted certificate string
  is accepted by `G2More.parseCert` and `renderCert (parse structure) = s`; Rust
  numeric fields fit `u32`/`usize` (`< 2^32`, `usize`), names are in the lean
  `isName` ASCII subset, blob sorting agrees with `blobSorted` (`Cnf < Lrat`,
  bytewise digest order), and Rust's canonical re-render check is exactly
  `G2More.parseCert`'s canonicality check. *(No single theorem yet; parser-to-parser
  refinement is open.)*

- **A3 — LRAT canonical grammar.** For a Rust-accepted LRAT payload, the text is in
  `G2.parseFile`'s grammar: ends in one `\n`, no empty lines, no leading/trailing/
  double spaces, every deletion list is non-empty, decimal formatting canonical.
  This is **not** automatic today: Rust accepts trailing spaces and `d 0` (§6.3).
  Either exclude these (A3) or fix the parser/model (named step N2).

- **A4 — Topological premise order.** In every Rust-accepted certificate, each
  premise id is strictly less than the conclusion step's id (so ascending id order is
  a topological order and equals the deterministic Kahn order). This is **not**
  guaranteed by Rust's acyclic Kahn check; a forward reference is accepted by Rust
  and rejected by `Ale04.checkedB` (§6.3). Either assume A4 or align Rust/Lean
  (named step N3).

- **A5 — Production bit-blaster refinement.** For every well-typed Boolean
  `Term t`, Rust `native::bitblast::bitblast(t)` produces the same CNF (variable
  count and clause list, and hence canonical DIMACS) as `ProdEnc.enc (translateTerm
  t)` (or at minimum the same `Unsat ⇒ Valid` implication). Only empirical byte
  agreement on the two committed fixtures is recorded (§6.4); no theorem relates
  `src/native/bitblast.rs` to `ProdEnc` or `G1.blast`/`Cert.blast`. *(Named step N1.)*

- **A6 — Digest/SHA-256 agreement.** For every payload, Rust `logic::digest_bytes`
  (`Canon` + `sha2`) equals Lean `G2More.digestBytes` (`Sha256.blobDigest`), and
  the 32-byte digest rendering/parsing matches. Lean's SHA-256 is executable and
  matches NIST vectors and both fixture blobs (§6.4), but equality with the `sha2`
  crate is not proved. *(Named step N4.)*

- **A7 — LRAT semantic checker match.** For every parsed/conforming LRAT file from
  an accepted certificate, Rust `lrat::check` accepting is matched by
  `Ale02.HAccepted` for the erased `HStep` list from `[1..|CNF clauses|]`, with
  `n = CNF numVars`: same falsification, hint inclusion/liveness/unit/conflict
  conditions, final empty clause, monotonic fresh ids, live deletions, annotation
  rule, and no records after the empty clause. Repeated identical literals are
  refused by Rust (R-L12) while Lean `NonTaut` does not forbid them — Rust is
  stricter there, so this does not obstruct Rust⇒model acceptance; `falsify`'s
  duplicate tie-break is irrelevant under `Legal`/`NonTaut`. *(Named step N1.)*

- **A8 — Rust execution and arithmetic semantics.** The check completes without
  panic/stack overflow/allocation failure; `assert!` bounds in `bitblast` (`next <
  i32::MAX`, clauses `< 4_000_000`) hold; on a 64-bit target `u32`/`usize`/`i64`/`u64`
  conversions have no wrap (Lean uses unbounded `Nat`); `Term::eval` wrapping-add/sub
  and width masks agree with Lean `eval` (`% 2^width`); `sha2`/Rust compiler/runtime
  are trusted. LRAT has no explicit resource caps beyond `i32::MAX`-sized variable
  allocation and input size; budget wrappers are outside the logical theorem.

- **A9 — Trusted I/O and statement binding.** `b` is the exact certificate byte
  sequence supplied to parse/check; no external process/SAT solver/CNF producer is
  trusted; the returned `Theorem::proposition()` is the statement `s`; no caller
  modifies the certificate/proposition or relies on `Theorem::digest` equivalence
  (the digest is not modelled by `Tnps`/`Ale04`); `refcheck` diagnostics are not on
  the verdict path.

- **A10 — Name representation correspondence.** Rust `String` equality on accepted
  canonical ASCII names corresponds to equality of `Ale04.nameNat (name.toList)`
  (`nameNat_injective` is proved in `Ale04.lean:112`), and `translateTerm` preserves
  syntactic equality for `sym`/`trans`/`congr` matching. *(Rust term equality is
  structural; Lean uses `toTnps`; a general `toTnps` injectivity lemma is not in the
  current Lean file but follows from the constructor-wise definition and
  `nameNat_injective`.)*

- **A11 — Statement-evaluator refinement (only if "holds for `s`" is read in Rust
  `eval` terms).** For every well-typed `Term t` and assignment `env`,
  `Term::eval(env, t) = Value::Bool(true)` iff `Tnps.eval (encodeEnv env) (translateTerm
  t) = some (.bool true)`, under widths `1..=64` and const-fits-width. The current
  obligation's target is the Lean `Valid (translateTerm s)`; this evaluator bridge is
  a separate named missing lemma (N6).

---

## 5. What is and is not established

**Established.**

1. The Lean chain compiles under Lean 4.29.1 core and the string-level/abstract
   soundness theorems are present with only `{propext, Classical.choice, Quot.sound}`
   (§1, §6.1).
2. On the two committed certificates the Rust checker and `Ale04.checkStr` both accept
   and agree on the exact translated statement (§6.2); the new test pins this.
3. The Rust checker and the Lean model **disagree** on three concrete inputs (§6.3),
   so the naive refinement statement without A3/A4 is false; the receipt records how
   the statement must be qualified.
4. A full mapping and assumption list (§3–§4) and named next obligations (§7).

**Not established / not claimed.**

- No proof or extraction that the executing Rust code (`src/native/cert.rs`,
  `check.rs`, `logic.rs`, `bitblast.rs`, `lrat.rs`) implements the Lean model
  functions.
- No proof that `ProdEnc` or `G1`/`Cert.blast` is byte-identical to Rust
  `bitblast.rs`; only `#eval` fixture bytes (`model numVars … fixture numVars …` and
  fixture digest `match=true`).
- No proof that `Sha256.blobDigest` equals Rust `sha2`/`digest_bytes`.
- No proof of the `G2` grammar/whitespace/deletion language inclusion or of the
  topological-order condition.
- No construction of a `Tnps.Cert.Checked` proof object by `Ale04.checkStr`;
  `checkStr_sound` proves the same `Valid` conclusion independently. If the task's
  "Cert.checked_sound/theorem1 conclusion" is required as a checked `Cert.Checked`
  object with `Cert.Step` premises, the bridge from `Ale04.MStep`/`MChecked` to
  `Cert.Checked` is not proved (N5).
- No Rust refinement of `Term::eval` to `Tnps.eval` (N6).

---

## 6. Concrete checked evidence and counterexamples

### 6.1 Lean toolchain and build

Commands (run from repository root; scratch oleans in `.bench/xcii627/oleans`, no
olean in the source tree):

```
tools/cap.sh --timeout 2400 12G -- sh -c 'cd verification/tnps && LEAN_PATH=/mnt/1tb_kingston/Tekmerion/.bench/xcii627/oleans /home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean --version'
```

`--version` prints:

```
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)
```

Chain build (one invocation; the first attempted order omitted `Sha256` before
`G2More` and failed with `unknown module prefix 'Sha256'`; `Sha256` was compiled
before `G2More` in the successful run):

```
cd verification/tnps
LEAN_PATH=... lean -o .../G1.olean G1.lean
LEAN_PATH=... lean -o .../Tnps.olean Tnps.lean
LEAN_PATH=... lean -o .../G2.olean G2.lean
LEAN_PATH=... lean -o .../Sha256.olean Sha256.lean
LEAN_PATH=... lean -o .../G2More.olean G2More.lean
LEAN_PATH=... lean -o .../Ale02.olean Ale02.lean
LEAN_PATH=... lean -o .../ProdEnc.olean ProdEnc.lean
LEAN_PATH=... lean -o .../ProdBridge.olean ProdBridge.lean
LEAN_PATH=... lean -o .../Ale04.olean Ale04.lean
```

`cap.sh` line for the successful build (verbatim):

```
cap.sh: group=1899176 rc=0 sampled_group_peak_rss_kb=768844 max_process_vmhwm_kb=763144
```

`G2.lean` emitted two non-fatal unused-variable linter warnings (`hints` at
lines 2635/2657); all modules exited 0. `#print axioms` outputs are quoted in §1.
The fixture transcript printed by `Ale04.lean`'s `#eval` is:

```
../../tests/fixtures/native/add_comm_8.cert: checkStr = SOME Term.eq 8 (Term.add 8 (Term.var 8 121) (Term.var 8 122)) (Term.add 8 (Term.var 8 122) (Term.var 8 121)) (steps 1, blobs 2)
../../tests/fixtures/native/sub_add_64.cert: checkStr = SOME Term.eq 64 (Term.sub 64 (Term.add 64 (Term.var 64 121) (Term.var 64 122)) (Term.var 64 122)) (Term.var 64 121) (steps 1, blobs 2)
```

### 6.2 Rust probe on the committed fixtures

The scratch probe (`.bench/xcii627/probe.rs`, linked against
`target/debug/libtekmerion.rlib`) ran with:

```
tools/cap.sh --timeout 120 4G -- rustc --edition=2021 .bench/xcii627/probe.rs \
  --extern tekmerion=target/debug/libtekmerion.rlib \
  -L dependency=target/debug/deps -o .bench/xcii627/probe
tools/cap.sh --timeout 120 4G -- .bench/xcii627/probe
```

Verbatim output relevant to the fixtures:

```
fixture add_comm_8.cert: ACCEPT: (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))
fixture sub_add_64.cert: ACCEPT: (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
```

The Rust propositions, translated by `nameNat` (`"x" ↦ 121`, `"y" ↦ 122`), are
exactly the Lean `#eval` outputs in §6.1.

`cap.sh` lines (verbatim):

```
cap.sh: group=1905726 rc=0 sampled_group_peak_rss_kb=186264 max_process_vmhwm_kb=195052
cap.sh: group=1905825 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

### 6.3 Boundary witnesses: Rust accepts, Lean model rejects

The probe generated three self-consistent certificate files (digests recomputed);
the Lean driver `.bench/xcii627/check_mutated.lean` ran `Ale04.checkStr` on the same
bytes. Verbatim Rust output:

```
forward reference (rust): ACCEPT: (eq bv8 (var bv8 x) (var bv8 x))
lrat trailing space (rust): ACCEPT: (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))
lrat empty deletion (rust): ACCEPT: (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))
```

Direct LRAT checker witnesses on the one-clause CNF `[[]]` (`bitblast(true)`,
`num_vars=0`):

```
cnf tru num_vars=0 clauses=[[]]
lrat canonical: ACCEPT LratStats { additions: 1, deletions: 0, hints: 1, max_clause_id: 2 }
lrat trailing_space: ACCEPT LratStats { additions: 1, deletions: 0, hints: 1, max_clause_id: 2 }
lrat empty_del: ACCEPT LratStats { additions: 1, deletions: 0, hints: 1, max_clause_id: 2 }
```

Verbatim Lean driver output (run through
`tools/cap.sh --timeout 300 12G -- sh -c 'LEAN_PATH=.../.bench/xcii627/oleans lean .bench/xcii627/check_mutated.lean'`):

```
fixture-add: parseCert=some(steps 1) checkStr=SOME Term.eq 8 (Term.add 8 (Term.var 8 121) (Term.var 8 122)) (Term.add 8 (Term.var 8 122) (Term.var 8 121))
fixture-sub: parseCert=some(steps 1) checkStr=SOME Term.eq 64 (Term.sub 64 (Term.add 64 (Term.var 64 121) (Term.var 64 122)) (Term.var 64 122)) (Term.var 64 121)
lrat_trailing_space: parseCert=some(steps 1) checkStr=none
lrat_empty_del: parseCert=some(steps 1) checkStr=none
forward_ref: parseCert=some(steps 2) checkStr=none
```

`cap.sh` line (verbatim):

```
cap.sh: group=1905982 rc=0 sampled_group_peak_rss_kb=509436 max_process_vmhwm_kb=513124
```

Interpretation of the three witnesses:

1. **Forward reference.** `Certificate::new`/`topological_order` accepts acyclic
   step 1 `sym 2` over step 2 `refl` via Kahn order `[2, 1]`; `G2More.parseCert`
   accepts the canonical bytes, but `Ale04.checkedB` checks in ascending id order
   and refuses because premise `2` is not in the prefix. This is a premise-order
   mismatch (A4/N3).
2. **LRAT trailing space.** `lrat::token` splits `"0 "` into `("0", "")`, so Rust
   accepts `... 0 \n`; `G2.parseFile` splits fields with `fieldsOn SP` and rejects
   the empty trailing field. This is a grammar mismatch (A3/N2).
3. **Empty deletion `d 0`.** `lrat::parse_ids` returns an empty list and treats the
   record as a no-op; `G2.parseDel` refuses an empty id list. This is a grammar
   mismatch (A3/N2).

These are not failures of `Ale04.checkStr_sound` (the model is sound on what it
accepts); they show that the **unconditional** Rust⇒model implication is not true of
the current tree.

### 6.4 Empirical hash/encoder agreement (not theorems)

From the Lean build output `.bench/xcii627/build2.log`:

```
fixture add_comm_8.cert
  cnf: len=4247 match=true
  lrat: len=9146 match=true
fixture sub_add_64.cert
  cnf: len=42928 match=true
  lrat: len=72822 match=true
...
  model numVars=121 clauses=370   fixture numVars=121 clauses=370
  model numVars=1018 clauses=3117   fixture numVars=1018 clauses=3117
```

This is `#eval` evidence only (statement in `ProdEnc.lean`/`Sha256.lean` explicitly
says "not a theorem"). It does not close A5 or A6.

### 6.5 New integration test (executable correspondence witness)

Added `tests/xcii627_refinement.rs` (only new test; no `src/**` change). It:
- parses/checks both committed fixtures and asserts their Rust propositions translated
  by `nameNat` equal the Lean `checkStr` statements quoted in §6.1;
- asserts the fixtures satisfy premise-id-before-step-id and LRAT canonical spacing/
  non-empty deletion checks;
- pins the three boundary witnesses (forward reference, trailing space, `d 0`) and
  direct `check_lrat` witnesses as characterization of the named gaps (clearly
  marked as not correctness wins).

Command and verbatim output:

```
$ tools/cap.sh --timeout 900 12G -- cargo test --offline --test xcii627_refinement -- --nocapture
Compiling tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 0.44s
     Running tests/xcii627_refinement.rs (target/debug/deps/xcii627_refinement-18d2956fba9f161a)

running 2 tests
test boundary_witnesses_accepted_by_rust_rejected_by_lean_model ... ok
test committed_fixtures_match_the_lean_check_str_statements ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=1919620 rc=0 sampled_group_peak_rss_kb=28156 max_process_vmhwm_kb=147176
```

No `src/**` change, so the emission census/evidence-dimension refresh was not run.

---

## 7. Named missing steps (exact remaining obligations)

These are the honest blockers; none is dressed up as proved.

1. **N1 — Executable refinement of Rust functions to the Lean model (G3 / ALE.09).**
   *Missing theorem/property:* no statement in `verification/tnps/` relates any
   `src/native/*.rs` function to the model. The exact chain needed is a set of
   forward-simulation/equality lemmas:
   - `rust_parse_cert_refines_G2More_parseCert` (and `render` agreement),
   - `rust_ternary_term_parse_refines_parseTerm` / term validation,
   - `rust_bitblast_equals_ProdEnc_enc` (or `Unsat (rust_bitblast t) → Valid t`),
   - `rust_lrat_check_implies_Ale02_HAccepted` (under A3/A7 and range/freshness),
   - `rust_check_implies_Ale04_checkStr` (combining the above and A4),
   - `rust_eval_refines_Tnps_eval` (A11).
   *Next files:* add a dedicated Lean interface module (e.g.
   `verification/tnps/RustRefinement.lean`) with these theorem statements; on the
   Rust side the only current evidence is differential tests (`tests/native_semantics.rs`,
   `tests/xcii627_refinement.rs`, fixtures) and the independent oracle in
   `src/native/reference.rs` (which is also not proved to be the Lean model). A
   realistic route is a verified extraction/translation-validation layer or an
   executable-model bridge, not an analytic table.

2. **N2 — LRAT canonical-grammar gap (A3).**
   *Exact witnesses:* `lrat_trailing_space.cert` and `lrat_empty_del.cert` (Rust
   `ACCEPT`, Lean `checkStr=none`). *Next files:* tighten `src/native/lrat.rs`
   (`token` line 252, `parse_ids` 273, `parse_literals` 296, `parse_hints` 330) to
   reject trailing/leading/doubled spaces and empty deletion lists, **or** extend
   `verification/tnps/G2.lean` (`fieldsOn`/`parseDel`) to accept them; then prove the
   inclusion/equivalence lemma `rust_lrat_grammar ⊆ G2.parseFile` (modulo canonical
   rendering). Also note the opposite-direction difference for repeated identical
   literals (Rust rejects at `lrat.rs:310-315`; Lean `NonTaut` permits it): harmless
   for Rust⇒model but blocks any bidirectional equivalence claim.

3. **N3 — Premise order / forward references (A4).**
   *Exact witness:* `forward_ref.cert` (Rust ACCEPT with Kahn order `[2,1]`; Lean
   `checkStr=none`). *Next files:* either restrict Rust (`src/native/cert.rs::validate`
   / `check.rs::check` require `premise < step.id`, or renumber/topological-renumber
   before checking) and add `premise_ids_ascending` lemma, or generalise
   `verification/tnps/Ale04.lean` (`ShapeOK`/`MChecked`/`checkedFrom` around lines
   387/413/1688) to resolve premises in Kahn topological order; then prove
   `rust_accept ⇒ ascending id order is a topological order`.

4. **N4 — Digest/SHA-256 equality (A6).**
   *Missing property:* `∀ payload, Sha256.blobDigest payload = Rust digest_bytes
   payload` (and decode/hex correspondence). *Next files:* `verification/tnps/Sha256.lean`
   and a Rust/SHA model; the current evidence is NIST vectors and fixture
   `match=true` (`#eval`, not proof). Note soundness of `checkStr_sound` does not use
   collision resistance; this assumption is needed to transport *acceptance*
   (WellFormedCert), not the logical implication from an accepted refutation.

5. **N5 — Bridge to `Tnps.Cert.checked_sound` / `Cert.theorem1` object.**
   `Ale04.checkStr_sound` proves `Valid` directly and `Ale04` does not construct a
   `Tnps.Cert.Checked` derivation (`Cert.Step` uses positional premises, `Cert.blast`
   is `G1.blast`, whereas `Ale04.MStep` uses ids and `ProdEnc`). If the deliverable
   must exhibit an actual `Cert.Checked` certificate for the Rust input, the missing
   theorem is a translation `MChecked ss → ∃ (ss' : List Cert.Step) (root),
   Cert.Checked (ss' ++ [root]) ∧ Valid root.conclusion` with `root.conclusion =
   translateTerm s` (and the corresponding `Cert.blast` ⇔ `ProdEnc`/Rust CNF link).
   The conclusion predicate itself is already identical (`Valid`).

6. **N6 — Evaluator/statement interpretation (A11).**
   If "the Lean conclusion holds for the Rust statement `s`" means under Rust
   `Term::eval`, the missing lemma is the evaluator refinement
   `Term::eval ↔ Tnps.eval` under `translateTerm`/`nameNat` and width/const bounds;
   `Term::eval` (`logic.rs:311`) and `Tnps.eval` (`Tnps.lean:85`) are currently not
   related by a theorem (the fixture-level proposition is parameterised only by
   variable names, not evaluated in the receipt).

7. **N7 — Rust runtime/resource and arithmetic model (A8).**
   Prove or explicitly assume: no panic/OOM/stack overflow on accepted certificates,
   `MAX_VARS`/`MAX_CLAUSES` and `usize`/`u64` conversions (Lean `Nat` is unbounded),
   and exact wrapping/masking match between Rust `u64` arithmetic in `bitblast`/
   `Term::eval` and Lean `% 2^width` arithmetic. This is a runtime/compiler trust
   boundary item, not a Lean finding.

---

## 8. Commands, files, status

**Commands run (summary; all builds/tests through `cap.sh`):**

```
free -g
tools/cap.sh --timeout 2400 12G -- sh -c 'cd verification/tnps && LEAN_PATH=... lean -o .../G1.olean G1.lean && ...'
tools/cap.sh --timeout 1800 12G -- sh -c '... Sha256 ... G2More ... Ale02 ... ProdEnc ... ProdBridge ... Ale04 ...'
tools/cap.sh --timeout 120 4G -- rustc --edition=2021 .bench/xcii627/probe.rs --extern tekmerion=target/debug/libtekmerion.rlib -L dependency=target/debug/deps -o .bench/xcii627/probe
tools/cap.sh --timeout 120 4G -- .bench/xcii627/probe
tools/cap.sh --timeout 300 12G -- sh -c 'LEAN_PATH=... lean .bench/xcii627/check_mutated.lean'
tools/cap.sh --timeout 900 12G -- cargo test --offline --test xcii627_refinement -- --nocapture
git --no-optional-locks status --short
```

**Files changed/added:**

- `research/receipts/xcii627-rust-refinement.md` (new, this file)
- `tests/xcii627_refinement.rs` (new)
- `.bench/xcii627/**` scratch (git-ignored: `probe.rs`, `probe`, `check_mutated.lean`,
  `*.cert`, build/check logs, `oleans/`). No `.olean` in `verification/tnps/`.

**`git --no-optional-locks status --short`** after writing this receipt (expected):

```
?? research/receipts/xcii627-rust-refinement.md
?? tests/xcii627_refinement.rs
```

Nothing was committed, pushed, or tagged; `src/**` was not modified, so no census
refresh was needed.
