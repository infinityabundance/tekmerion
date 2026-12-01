# TODO open-item audit (2026-12-01)

- **Branch:** `staging`, base HEAD `ea1defc` (tree clean at start of this task).
- **Tool:** `src/bin/todo_triage.rs` (Rust, no new dependencies).
- **Test:** `tests/todo_triage.rs` (drives the real binary on a fixture).
- **Scope:** classify every `- [ ]` box in `TODO.md`, then hand-audit every
  `LIVE` box at or above line 8400 (the current programme: `LXXV` Aletheia,
  `LXXVI` Aporia, `LXXVII`–`XCII`).

The classifier is a heuristic. Section 7 states exactly what it can and cannot
do; the table in section 4 is the corrected, hand-checked truth for the current
programme. Numbers in this receipt come from the tool output in section 1, from
named rows of `research/axis-a/coverage-by-op.csv`, or from the named receipts
listed in section 2.1. Nothing is hand-typed.

---

## 1. Counts (produced by the tool)

Exact invocation:

```
cargo run --quiet --bin todo_triage -- --csv target/todo-triage.csv
```

Verbatim summary lines (the command writes 753 `LIVE` lines after these two,
and a CSV with a header plus 818 rows):

```
TODO_TRIAGE input=TODO.md since=0 total_boxes=1318 ticked=500 unticked=818 superseded=11 live=753 no_id=54
TODO_TRIAGE_CSV wrote target/todo-triage.csv rows=818
```

| quantity | value | derivation |
|---|---|---|
| total checkboxes | 1318 | `ticked + unticked` in the summary line |
| ticked `- [x]` | 500 | summary line; agrees with `grep -c '^- \[x\]' TODO.md` |
| unticked `- [ ]` | 818 | summary line; agrees with `grep -c '^- \[ \]' TODO.md` |
| superseded (heuristic) | 11 | summary line |
| live (heuristic) | 753 | summary line |
| no-id | 54 | summary line |

`live + superseded + no_id = 818 = unticked`, so every open box is classified
exactly once.

For the current programme only:

```
cargo run --quiet --bin todo_triage -- --since 8400 --csv target/todo-triage-8400.csv
```

```
TODO_TRIAGE input=TODO.md since=8400 total_boxes=97 ticked=34 unticked=63 superseded=7 live=56 no_id=0
TODO_TRIAGE_CSV wrote target/todo-triage-8400.csv rows=63
```

63 open boxes at or above line 8400; the heuristic called 56 of them `LIVE`.
After the hand audit (section 4), 14 of those 56 are actually closed and 2 boxes
the heuristic called `SUPERSEDED` are actually still open. Net: **44 boxes at or
above line 8400 are genuinely open or standing notes, 42 of them actionable.**

---

## 2. Live coverage queue (priority-ordered)

Priority is a judgement, anchored in the programme text, not a measurement. The
task count for every row is the `total` / `unsupported` column of the cited row
of `research/axis-a/coverage-by-op.csv`; every row below has `accepted = 0`, so
`total = unsupported`. The whole file sums to 898 total / 48 accepted / 850
unsupported (section 2.1).

| # | mechanism | tasks | `coverage-by-op.csv` row | programme anchor |
|---|---|---:|---|---|
| 1 | triple | 15 | `triple,15,0,15` (line 21) | `TODO.md:9616` (next mechanism after doubling) |
| 2 | half | 10 | `half,10,0,10` (line 35) | `TODO.md:9617` (parity-conditioned close) |
| 3 | optneg | 14 | `optneg,14,0,14` (line 22) | `TODO.md:9605` (conditional/selection variants) |
| 4 | cmul | 20 | `cmul,20,0,20` (line 15) | `TODO.md:9605`, family weight 2 in `src/bin/axis_a_families.rs:196` |
| 5 | mul | 32 | `mul,32,0,32` (line 8) | `TODO.md:9660` (`XCII.3`, multiplication/squaring/Montgomery) |
| 6 | sqr | 32 | `sqr,32,0,32` (line 7) | `TODO.md:9660` |
| 7 | montmul | 49 | `montmul,49,0,49` (line 5) | `TODO.md:9660` |
| 8 | montsqr | 49 | `montsqr,49,0,49` (line 4) | `TODO.md:9660` |
| 9 | mod | 65 | `mod,65,0,65` (line 2) | `TODO.md:9660` |
| 10 | inv | 30 | `inv,30,0,30` (line 9) | `TODO.md:9660` |
| 11 | edwards25519 | 54 | `edwards25519,54,0,54` (line 3) | `TODO.md:9521` (PRIMARY MISSION, 898 tasks) |
| 12 | p521 | 48 | `p521,48,0,48` (line 6) | `TODO.md:9521` |
| 13 | p256 | 27 | `p256,27,0,27` (line 10) | `TODO.md:9521` |
| 14 | p384 | 20 | `p384,20,0,20` (line 13) | `TODO.md:9521` |
| 15 | curve25519 | 20 | `curve25519,20,0,20` (line 14) | `TODO.md:9521` |
| 16 | sm2 | 16 | `sm2,16,0,16` (line 18) | `TODO.md:9521` |
| 17 | secp256k1 | 12 | `secp256k1,12,0,12` (line 29) | `TODO.md:9521` |
| 18 | mlkem | 22 | `mlkem,22,0,22` (line 11) | `TODO.md:9521` |
| 19 | mldsa | 22 | `mldsa,22,0,22` (line 12) | `TODO.md:9521` |
| 20 | word | 18 | `word,18,0,18` (line 16) | `TODO.md:9521` |
| 21 | aes | 13 | `aes,13,0,13` (line 25) | `TODO.md:9521` |
| 22 | sha3 | 10 | `sha3,10,0,10` (line 34) | `TODO.md:9521` |

Rows 1–2 are the continuation of the accepted doubling mechanism; rows 3–4 are
the next addressable families named at `TODO.md:9605`; rows 5–10 are the
multiply/square/Montgomery block labelled at `TODO.md:9660`; rows 11–22 are the
remaining curve/PQC/symmetric families. `montinv` (18, line 17) is part of the
same block but is not in the required 22-row list.

### 2.1 Coverage cross-check against receipts (not prose)

| claim | value | source (verbatim) |
|---|---|---|
| total corpus | 898 | `research/axis-a/coverage-summary.json` `"total": 898` |
| accepted | 48 | `coverage-summary.json` `"official_accepted": 48` |
| unsupported | 850 | `coverage-summary.json` `"unsupported": 850` |
| per-op rows sum | `total=898 accepted=48 unsupported=850` | `awk -F, 'NR>1{t+=$2;a+=$3;u+=$4} END{print ...}' research/axis-a/coverage-by-op.csv` (executed) |
| official verdict summary | `SUMMARY,` then `OK,48` | `research/receipts/xcii1-official-eval-48.csv:51-52`; also `xcii1-official-eval-48.md:12` (`collect-verdicts.py` summary: `OK,48`) |
| coverage fraction | 48 / 898 = 5.35 % | `xcii1-official-eval-48.md:81` |
| doubling set | 12 rows, 11 solver-assisted, solver-free only ARM p25519 | `research/receipts/xcii1-doubling-cost-ledger.md:13-24` (table), `:28-30` ("Only ARM Curve25519 (D1) closes on the solver-free algebraic residue route") |
| doubling strict counts | ARM p25519 D1 `2,236,913`; the other 11 range `47,170,891`–`120,987,915` | `xcii1-doubling-cost-ledger.md:13-24` |
| doubling wall times | `25` s (D1) up to `67` s | `xcii1-doubling-cost-ledger.md:13-24` (`wall (s)`) |
| POLY.2 | done: CakeLPR `s VERIFIED UNSAT` ×2, ten mutations refused | `research/receipts/poly2-cakelpr-federation.md:32-59`, `:65-72` |

The coverage side is consistent: 898 = 48 accepted + 850 unsupported, and the
per-operation table sums to the same three numbers.

---

## 3. Live assurance queue (required ids)

Verdicts are from the hand audit. `open` means no closing evidence exists;
`superseded` means a later line or receipt closed the acceptance criterion and
the box was never ticked. Line numbers are `TODO.md` lines.

| id | line | verdict | evidence |
|---|---:|---|---|
| `ALE.S1` | 8422 | superseded | `TODO.md:9436` (`ProdEnc.enc_complete`/`enc_valid` proved); own text already says the modelled fragment is done |
| `ALE.S3` | 8427 | superseded | `TODO.md:8839` (RV.12 computable checker, ticked) and `TODO.md:9444` (`checkStr` accepts both fixtures) |
| `ALE.S4` | 8429 | superseded | `TODO.md:8763` (RV.3 bytes→proposition, ticked); `rv50-51-bridge-and-enforcement.md` §6 (`checkStr_bound`) |
| `ALE.S5` | 8431 | open | Rust refinement is `ALE.09` (`TODO.md:8545`); `rv50-51` §8 says the Rust binary is not proved to implement the model |
| `ALE.S6` | 8432 | open | depends on `ALE.10` (`TODO.md:8557`) |
| `ALE.S7` | 8434 | open | external reproduction not recorded anywhere |
| `ALE.05` | 8519 | open | no decision record/HOL4 source; Candle installed (`TODO.md:8525-8528`) |
| `ALE.06` | 8529 | open | no de Bruijn/substitution proof in `verification/tnps` |
| `ALE.07` | 8535 | open | no per-rule HOL inference proof |
| `ALE.08` | 8540 | open | no import/dependency-closure formalisation |
| `ALE.09` | 8545 | open | Kani installed, no spike yet (`TODO.md:8552-8556`) |
| `ALE.10` | 8557 | open | blocked on `ALE.05`/`ALE.09` |
| `ALE.11` | 8562 | open | no verified performance architecture |
| `ALE.12` | 8568 | open | no verified computational-certificate families landed |
| `ALE.13` | 8573 | open (partial) | `RV.44` covers the certificate-corruption subset (`TODO.md:9456`), not alpha/substitution/cycle/definition mutants |
| `ALE.14` | 8579 | open (partial) | comparators installed (`TODO.md:8585-8589`); identical-theorem comparison outstanding |
| `ALE.15` | 8590 | open | dashboard absent; duplicates `APO.7` |
| `POLY.1` | 9495 | open | no Nanoda/Lean4Lean federation record |
| `POLY.3` | 9506 | open | no Candle/OpenTheory proof-object interoperability |
| `POLY.4` | 9508 | open | no cross-foundational re-derivation |
| `POLY.5` | 9511 | open | no adversarial validation of the validators |
| `POLY.6` | 9514 | open | `research/frontier-validation.json` does not exist (`ls` returns "No such file") |
| `XC.1` | 9471 | superseded | `rv50-51-bridge-and-enforcement.md` §9 (verbatim `#print axioms` chain, first introducer named) |
| `XC.2` | 9475 | open | only two native fixtures exist; corpus generation/agreement matrix not done |
| `XC.3` | 9481 | superseded | `rv50-51-bridge-and-enforcement.md` §10 (`OLit`/`ZLit` wrappers; mixing is a type error) |
| `XC.4` | 9484 | open | airtight solver control not redone (`TODO.md:9484-9487`) |
| `APO.1` | 8687 | open | `research/blockers.json` does not exist (`ls` returns "No such file") |
| `APO.4` | 8704 | open (partial) | "Started" only (`TODO.md:8705-8707`); rows not closed by re-running original tests |
| `APO.5` | 8708 | open | no per-comparator translation |
| `APO.6` | 8711 | open | no Kani spike on a real component |
| `APO.7` | 8713 | open | dashboard absent |
| `RV.54` | 9405 | open | no preregistration of an unseen family |
| `RV.55` | 9410 | open | solver-independence hardening not done (overlaps `XC.4`) |
| `RV.56` | 9415 | open | dependency-closure comparison not done |

`POLY.2` is not in this list because it is **done** but still unticked — see
section 5. `RV.49`/`RV.50`/`RV.51`/`RV.41` are also done and unticked; they fall
outside the required id list but are listed in section 5.

---

## 4. Manual audit of every `LIVE` box at or above line 8400

The tool called 56 boxes `LIVE`. The verdict column is the hand decision:
`open` = genuinely open; `note` = a standing note with no acceptance criterion;
`superseded` = the tool missed the closure. Evidence cites a `TODO.md` line or a
named receipt.

| line | id | verdict | evidence / reason |
|---:|---|---|---|
| 8401 | `LX.7.5` | note | standing observation ("the optimisation target has moved"), no tick criterion |
| 8407 | `LIV.5.1` | note | standing caveat; the toolchain is now pinned to Lean 4.29.1 (`TODO.md:8699`, `rv50-51` header) |
| 8422 | `ALE.S1` | superseded | `TODO.md:9436` (`enc_complete`/`enc_valid`) |
| 8427 | `ALE.S3` | superseded | `TODO.md:8839`, `:9444` |
| 8429 | `ALE.S4` | superseded | `TODO.md:8763`; `rv50-51` §6 |
| 8431 | `ALE.S5` | open | = `ALE.09` |
| 8432 | `ALE.S6` | open | = `ALE.10` |
| 8434 | `ALE.S7` | open | external reproduction |
| 8519 | `ALE.05` | open | `TODO.md:8525-8528` |
| 8529 | `ALE.06` | open | no proof |
| 8535 | `ALE.07` | open | no proof |
| 8540 | `ALE.08` | open | no proof |
| 8545 | `ALE.09` | open | `TODO.md:8552-8556` |
| 8557 | `ALE.10` | open | blocked |
| 8562 | `ALE.11` | open | not started |
| 8568 | `ALE.12` | open | not started |
| 8573 | `ALE.13` | open (partial) | `TODO.md:9456` covers one subset only |
| 8579 | `ALE.14` | open (partial) | `TODO.md:8585-8589` |
| 8590 | `ALE.15` | open | dashboard absent |
| 8687 | `APO.1` | open | `research/blockers.json` absent |
| 8704 | `APO.4` | open (partial) | `TODO.md:8705-8707` |
| 8708 | `APO.5` | open | not started |
| 8711 | `APO.6` | open | not started |
| 8713 | `APO.7` | open | dashboard absent |
| 8808 | `RV.5` | open | provisioning; `RV.16` still partial (`TODO.md:8897-8900`) |
| 8815 | `RV.6` | open (partial) | CakeLPR done (`poly2-cakelpr-federation.md`); Verus/Aeneas/RefinedRust open |
| 8819 | `RV.7` | open | no Kani harness |
| 8822 | `RV.8` | superseded | `TODO.md:9463` (`tests/freeze_milestone1.sh` + CI `freeze` job) |
| 8826 | `RV.9` | open | no equivalent-derivation comparison |
| 8829 | `RV.10` | open | not started |
| 8831 | `RV.11` | open | duplicates `ALE.15`/`APO.7` |
| 8870 | `RV.17` | open (partial) | CakeLPR done (`poly2`); Verus/Aeneas/RefinedRust and Kani (`RV.18`) open; `RV.19` done via `TODO.md:9463` |
| 8934 | `RV.20` | superseded | `TODO.md:9444` (RV.41 reached); `rv50-51` §6 transcript; `TODO.md:9456` corruption layers |
| 8955 | `RV.24` | superseded | `TODO.md:9434` (RV.49 exact encoder complete); `TODO.md:9229` byte equality |
| 9002 | `RV.26` | superseded | same as `RV.24` |
| 9021 | `RV.29` | superseded | `TODO.md:9456` (RV.44/RV.52/RV.53) |
| 9025 | `RV.30` | open | NIST vectors are `#eval` prints (`verification/tnps/Sha256.lean:231-233`), not CI assertions |
| 9029 | `RV.31` | superseded | `TODO.md:9463` (freeze CI runs checker layers + `checkStr`) |
| 9030 | `RV.32` | superseded (alternative declined) | exact-encoder route taken (`TODO.md:9434`); no translation-validation work planned |
| 9212 | `RV.48` | open | only two fixtures byte-compared; no representation corpus |
| 9362 | `LXXXVII.1` | superseded | decision recorded: `research/decision-lean-checker-as-trusted-path.md`, referenced at `research/07-ASSURANCE-FRONTIER.md:11` |
| 9372 | `LXXXVIII.1` | open | status vocabulary not split |
| 9404 | `RV.50` (wording) | superseded | wording adopted: `rv50-51` §3 states `1 ≤ v ≤ numVars` and names the upper half as a gap |
| 9405 | `RV.54` | open | no preregistration |
| 9410 | `RV.55` | open | not done |
| 9415 | `RV.56` | open | not done |
| 9471 | `XC.1` | superseded | `rv50-51` §9 |
| 9475 | `XC.2` | open | corpus generation/agreement matrix not done |
| 9481 | `XC.3` | superseded | `rv50-51` §10 |
| 9484 | `XC.4` | open | airtight solver control not redone |
| 9495 | `POLY.1` | open | no federation record |
| 9506 | `POLY.3` | open | not done |
| 9508 | `POLY.4` | open | not done |
| 9511 | `POLY.5` | open | not done |
| 9514 | `POLY.6` | open | `research/frontier-validation.json` absent |
| 9660 | `XCII.3` | open | 286-task milestone not started |

### 4.1 Two boxes the heuristic falsely closed

| line | id | tool verdict | corrected verdict | why |
|---:|---|---|---|---|
| 8863 | `RV.16` | `SUPERSEDED` (evidence 8897) | **open (partial)** | the cited line says "RV.16 **partly fixed**" and lists three remaining requirements (`TODO.md:8897-8900`); "fixed" fired inside "partly fixed" |
| 9015 | `RV.28` | `SUPERSEDED` (evidence 9280) | **open (partial)** | line 9280 is the `RV.53` box mentioning `RV.28`; `verification/tnps/Contracts.lean` has only the `RV.22` predicates (`CountermodelPreserving`/`UnsatValid`/`AcceptsImpliesValid`), not the parameterised checker, lifted `FSat`, `BindsStatement` or `NonVacuous` that `RV.28` requires |

Counting section 4: 56 tool-`LIVE` boxes − 14 superseded = 42 open/note, plus
`RV.16` and `RV.28` = **44 genuinely open or standing notes** (42 of them
actionable).

---

## 5. Stale-box table (done but the box was never ticked)

### 5.1 Superseded boxes the tool found

`id | original line | evidence line`

| id | original line | evidence line that closed it |
|---|---:|---:|
| `XXX.B1` | 6102 | 6146 |
| `SUB.1c` | 6806 | 6902 |
| `XLI.2.3` | 7550 | 7764 |
| `LX.5.3f` | 8304 | 8310 |
| `RV.41` | 9124 | 9444 (the tool's 9151 is a false positive: it is the `RV.43` box mentioning `RV.41`) |
| `RV.49` (next) | 9396 | 9434 |
| `RV.50` | 9265 | `rv50-51` §3–4 (the tool's 9391 is future-tense: "only then is RV.49 closed and RV.50/RV.51/RV.41 can start") |
| `RV.51` | 9271 | `rv50-51` §5 (tool evidence 9391 is the same future-tense line) |
| `POLY.2` | 9501 | 9667 (and `poly2-cakelpr-federation.md`) |

### 5.2 Receipt-backed DONE items the heuristic missed (flagged)

These have an unticked box but are closed by a named receipt or a later
`TODO.md` statement:

| id | original line | evidence that closed it |
|---|---:|---|
| `ALE.S1` | 8422 | `TODO.md:9436`; `xi-g2-blast-fragment.md` |
| `ALE.S3` | 8427 | `TODO.md:8839`, `:9444` |
| `ALE.S4` | 8429 | `TODO.md:8763`; `rv50-51` §6 |
| `RV.8` | 8822 | `TODO.md:9463` (`freeze_milestone1.sh` + CI `freeze` job) |
| `RV.19` (part of `RV.17`) | 8870 | `TODO.md:9463` |
| `RV.20` | 8934 | `TODO.md:9444`; `rv50-51` §6; `TODO.md:9456` |
| `RV.24` | 8955 | `TODO.md:9229`, `:9434` |
| `RV.26` | 9002 | `TODO.md:9434` |
| `RV.29` | 9021 | `TODO.md:9456` |
| `RV.31` | 9029 | `TODO.md:9463` |
| `RV.32` | 9030 | `TODO.md:9434` (exact-encoder route chosen instead) |
| `LXXXVII.1` | 9362 | `research/decision-lean-checker-as-trusted-path.md`; `research/07-ASSURANCE-FRONTIER.md:11` |
| `RV.50` (wording) | 9404 | `rv50-51` §3 |
| `XC.1` | 9471 | `rv50-51` §9 |
| `XC.3` | 9481 | `rv50-51` §10 |
| `POLY.2` | 9501 | `poly2-cakelpr-federation.md`; `TODO.md:9667-9679` |

The single most important flag is `POLY.2`: `poly2-cakelpr-federation.md:65-72`
records both real certificates accepted by the machine-code-verified CakeLPR
checker and all ten mutations refused, yet `TODO.md:9501` is still `- [ ]`.

---

## 6. Exact next actionable item

**One item: `XCII.2` — close the tripling mechanism (the top of the live
coverage queue, 15 tasks).**

Executable next step: on `arm.bignum_triple_p256`, force the structural path in
`emit`, dump the post-simulation goal and hypotheses, and fold the fused
`lsl x2,x3,#1; adds x2,x2,x3` telescope to a `SMALL_MULTIPLE_RESIDUE_NOCANON`
witness `3n = q*p + r, r < p` with the `TRIPLE_SHORT_RED` /
`SMALL_MULTIPLE_QUOTIENT_BOUND` bounds, then build `TRIPLE_RESIDUE_FOLD` and
re-prove all 15 tripling tasks (`TODO.md:9638-9645`).

Rationale for choosing it over the assurance-side items: `XCII` is the declared
PRIMARY MISSION (`TODO.md:9519`), doubling is complete (`TODO.md:9598-9604`),
and the programme itself names tripling as the next mechanism with a written
exact next step (`TODO.md:9638`). The assurance queue's generalisation item
`RV.54` (`TODO.md:9405`) remains open but does not displace the primary mission.

---

## 7. Method note and known failure modes

### How the classifier works

For each line beginning `- [ ]`, the tool records the nearest preceding heading
(`#`/`##`/`###`, `src/bin/todo_triage.rs` `classify`) and extracts the first
`**ID…` token whose id matches `[A-Z][A-Za-z0-9]*(\.[A-Za-z0-9]+)+`
(`extract_id`/`leading_id`). It then scans every **later** line for evidence that
the box was superseded, in this order:

1. a later `- [x]` line that names the id;
2. a later line that names the id and contains one of `DONE`, `done`,
   `complete`, `COMPLETE`, `closed`, `fixed`, `landed`, `provisioned`,
   `accepted`, `Result`, `RESULT`, `Update`;
3. a later bold `**ID …**` heading followed within ten lines by such a marker.

Token boundaries use `boundary_before`/`boundary_after`, so `RV.4` does not
match `RV.40` and `RV.4.1`, while a sentence period after an id (`RV.4.`) is
punctuation. A box with no id is `NO-ID`. `LIVE` = no evidence.

### Known failure modes (all observed in this run)

- **False closure on a partial phrase.** `RV.16` was closed by the line
  "RV.16 **partly fixed**", because `fixed` is a marker. Two boxes were affected
  this way (`RV.16`; `RV.28` was closed by a cross-reference in the `RV.53`
  box). Both are corrected in section 4.1.
- **False closure on future tense.** `RV.50`/`RV.51` were closed by the line
  "only then is RV.49 closed and RV.50/RV.51/RV.41 can start" (`TODO.md:9391`),
  which is a *precondition*, not a closure. The conclusion happened to be right
  for `RV.50`/`RV.51` (receipt `rv50-51`), but the cited evidence is wrong.
- **False closure on a cross-reference.** `RV.41` was closed by the `RV.43` box
  line (`TODO.md:9151`) that merely says it "blocks RV.41 execution". Correct
  conclusion (RV.41 is done, `TODO.md:9444`), wrong evidence.
- **Missed closures stated without the id.** `ALE.S1`, `ALE.S3`, `ALE.S4`,
  `RV.8`, `RV.20`, `RV.24`, `RV.26`, `RV.29`, `RV.31`, `LXXXVII.1`, `XC.1`,
  `XC.3` are done by later sections that describe the work without repeating the
  id, so the heuristic left them `LIVE`.
- **A marker word inside prose.** `accepted` and `complete` are common English
  words; a future cross-reference can satisfy the test without being evidence.
- **The heuristic cannot see receipts.** `XC.1`, `XC.3` and the `RV.50/51`
  content are closed by `research/receipts/rv50-51-bridge-and-enforcement.md`,
  which is not `TODO.md`; only the hand audit can use it.

The heuristic is conservative in one useful way: it reports a *candidate*
evidence line, so a reviewer can reject a false closure quickly. It should not
be used as the final authority — this receipt's section 4 is the authority for
the current programme, and sections 5.1–5.2 are the stale-box ledger.
