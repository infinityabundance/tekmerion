# XCII.354 — the structural-only coverage baseline (static)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `b3adf95` (`XCII.353: specification of the Go addMulVVW family for the blind run`).
- **Ticket:** T11.55.5.6 (pre-freeze integrity item).
- **Deliverable:** `research/axis-a/structural-baseline.csv` (255 rows) and this receipt.
- **Scope:** read-only. **No `src/`, `tools/bridge.ml`, `BIGNUM_OPS`, ledger, test, or fixture was
  edited.** No `cargo`, HOL, `tools/cap.sh`, capture, or sealed-target read/probe was run. The
  only tools used were `git`, `grep`, `awk`, `sed`, `head`, `wc`, `free`, and `python3` (stdlib)
  over committed files.

## 0. Resource state (verbatim)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125         100           7           0          15          24
Swap:            125          70          55
```

Available memory is **24 GB**, below the AGENTS §7a gate of `3 × 12 GB = 36 GB`. Per the brief and
§7a, **no allocating command was run**. This baseline is therefore **static**: it reads the
selection code and the accepted-task set; it does not disable the sites and re-emit.

## 1. What is measured, and what is not

The reviewer's item asks: *report the 255 `official_accepted` tasks with the text-keyed route sites
disabled, as a separate baseline.*

The authoritative site census is `research/receipts/xcii336-structural-dispatch-audit.md`
(committed at `6827492`): **A = 32** task-id / op-token / family dispatch sites, **B = 25**
specification / register-spelling sites, plus C = 9 (object/decoded-plan derived) and D = 10
(benign). One class-A site has since been removed: **A2**, the `x86.bignum_muladd10` name gate in
`op_of`, was deleted by XCII.342 (`research/receipts/xcii342-structural-dispatch.md`). The current
tree therefore carries **31 A + 25 B = 56** text-keyed decision sites, and the muladd10 route is now
admitted by the parsed conclusion plus the decoded artifact (XCII.342 §2).

This baseline classifies **selection dependence**, not proof-text similarity and not construction
provenance. It answers: *for each accepted task, does the branch that chooses its route/close read a
class-A or class-B site, or only class-C/D signals?*

## 2. Method (the classification rule)

For each accepted task I traced the route from the CLI entry (`emit_arm` / `emit_x86`) through the
top-level dispatch (`parse_short_spec`, `parse_word_spec`, `parse_fixed_width_spec`, `parse_spec`)
to the branch that selects the route and the close. I then applied one rule:

- **structural** — the decisive branch reads only class-C/D values: a typed `Conclusion` variant
  produced by a *structural grammar parser* (`parse_spec` / `parse_conclusion` /
  `find_fixed_width_conclusion` / `find_byte_order`, which the XCII.336 census does **not** count as
  B), a decoded `Step` stream classifier, or metadata. No class-A/B site is read in that branch. An
  op token read only for a label/log, or for object lookup outside the decisive branch, does not
  make a task text-keyed (the brief's "logging/reporting, not selection" clause).
- **text-keyed** — a class-A or class-B site is read in the decisive branch: an `op`/task/family
  string test that gates the branch (`if op == "double"`, `matches!(op, "sqr" | "mul")`,
  `ALGEBRAIC_CLOSE_TASKS.contains(&task)`, `ref_entry`/`post_text_entry`), or a spec-text /
  register-spelling classifier (`parse_variable_arith`, `parse_scan_family`, `short_conclusion`,
  `parse_word_bit_slice`, `classify_word_*`, `result_words`, `cset x0`).
- **unknown** — the evidence does not decide; not guessed.

This is the conservative reading: a class-A/B site that is *counterfactually necessary* for the
route counts, even when XCII.336 §2 calls the guard "redundant" and gives a structural replacement
that is not yet implemented. The sensitivity to that reading is reported in §7.

Two route families are net-new since the audit and are not in the 57-site census:
`parse_fixed_width_spec`/`find_fixed_width_conclusion` (XCII.36) and `find_byte_order` (XCII.33).
Both are whole-expression grammar parsers with arbitrary identifiers and are treated as class C by
the audit's own omission from the B list; their recognisers read only decoded `Step` records (with
two caveats noted below).

## 3. Counts

Source: `research/axis-a/structural-baseline.csv` (255 rows, one per `official_accepted` task),
derived from `research/axis-a/coverage.csv` (`official_accepted = 255`).

```
text-keyed = 217
structural =  38
unknown    =   0
---------------
total      = 255
```

### 3.1 The 38 structural tasks

All 38 select their route through a typed `Conclusion` and a decoded-object classifier, with the op
token used only to admit the CLI and locate the object.

| route | tasks | why structural |
|---|---:|---|
| `Conclusion::ByteOrder` → `classify_byte_order_*` | 28 | `bigendian`/`littleendian`/`fromlebytes`/`tolebytes`. Branch gated by `matches!(spec.conclusion, Conclusion::ByteOrder)` (`src/tools/emit.rs:27463` ARM, `29092` x86); close chosen by the parsed `(limbs,width,direction,input,output)` and the reconstructed permutation. Recogniser reads only `Step` operands; its x86 register alias table is parsing (D10), not a route key. XCII.33 §3.2: "No task id, routine name, object path or hard-coded byte constant selects a route." |
| `Conclusion::FixedWidthSelect` → `classify_fixed_width_*` (`Select`) | 4 | `mux_4`/`mux_6` (ARM+x86). Numeric-count statement parsed by `find_fixed_width_conclusion`; close chosen by `(Conclusion::FixedWidthSelect, FixedWidthIdiom::Select)` (`src/tools/emit.rs:21055`). XCII.36 §3.3: "The close is selected by the decoded idiom, not by the routine name." |
| `Conclusion::FixedWidthOptNeg` → `classify_fixed_width_*` (`NegBorrow`/`NegComplement`) | 6 | `optneg_p256`/`p384`/`p521` (ARM+x86). Same numeric-count path; close chosen by `(Conclusion::FixedWidthOptNeg, idiom)`. The recognisers use mnemonics and condition codes only. |

### 3.2 The 217 text-keyed tasks, by route family

| route (decisive site) | tasks | class | site |
|---|---:|---|---|
| schoolbook / Karatsuba / modmul | 26 | A17, A20–A22, A27, A29 (+B24/B25) | `emit.rs:27407/27478/27496/27517/27535/27549/28486–28570`; `shape.rs` `has_vector_partial_product`, `op.starts_with('x')` |
| fixed add/sub reference/algebraic close | 24 | A5, A6, A9, A10, A11 | `emit.rs:27380–27395`, `2842–2866`, `2897` |
| `classify_mont` Montgomery | 22 | A18, A28 | `emit.rs:27438`, `28555`/`29016` |
| `short_conclusion` / `parse_scan_family` (scan, pow2, copy, digit) | 18 | B15, B17 | `emit.rs:6376–6545`, `6547–6706` |
| reference triple close | 15 | A15, A23, A10, A11 | `emit.rs:27320`, `27910`, `2842–2866`, `2897` |
| `BignumCompare` (`eq`/`ge`/`gt`/`le`/`lt`) | 14 | B15/B17 family | `emit.rs:6547–6706`, `5950` |
| `build_word` (`word`, clz/ctz/max/min/popcount/negmodinv/bytereverse) | 14 | B1, B21, B22 (+A1) | `emit.rs:1880`; `shape.rs:4700`, `4825` |
| `shape::classify` doubling | 12 | A16 (+B18/B19) | `emit.rs:27385`; `shape.rs:221–244`, `546–567` |
| reference neg close | 12 | A10, A11, A12, A5 | `emit.rs:2842–2866`, `2897`, `3156` |
| reference half close | 10 | A10, A11 | `emit.rs:2842–2866`, `2897` |
| `classify_mod_condsub` | 8 | A19, A30 | `emit.rs:27454`, `28619`/`29080` |
| modular loop (`modadd`/`modsub`/`moddouble`/`modoptneg`) | 8 | B15 | `emit.rs:6270–6370` |
| `VarArith::Add/Sub` (variable-length `build_short`) | 6 | B5, B15, B16 | `emit.rs:6270–6370` |
| `BignumParity` (`even`/`odd`) | 4 | B15/B17 family | `emit.rs:6547–6706` |
| `FixedWidthIdiom::NonZero` (`nonzero_4`/`nonzero_6`) | 4 | **B23** | `shape.rs:5130` (`cset.operands.first()==Some("x0")`) |
| `VarArith::ShlSmall/ShrSmall` (`shl`/`shr`) | 4 | B15 | `emit.rs:6275–6278` |
| `BignumZeroTest` (`iszero`, `nonzero` generic) | 2 + 2 | B15/B17 family | `emit.rs:6547–6706` |
| `BignumSelect` (`mux` generic) | 2 | B15/B17 family | `emit.rs:6547–6706` |
| `BignumFromWord` (`of_word`) | 2 | B15/B17 family | `emit.rs:6547–6706` |
| `BignumOptAdd` (`optadd`) | 2 | B15 | `emit.rs:5992`, `6270` |
| `VarArith::VarOptNeg` (`optneg` generic) | 2 | B12 | `emit.rs:6307` |
| `VarArith::OptSub` (`optsub`) | 2 | B6 | `emit.rs:6292` |
| `VarArith::Madd` (`madd`) | 1 | **B2** | `emit.rs:6279` (`flat.contains("lowdigits (a * b + c)")`) |
| `VarArith::MulAddConst` (`muladd10`) | 1 | B15 | `emit.rs:6314–6315` |

The two largest single-site text-keyed families are the **op-gated object classifiers** (mul/sqr 26,
montmul/montsqr 22, mod 8, double 12 = **68 tasks**, class A) and the **spec-text short-predicate
parsers** (`parse_variable_arith`/`parse_scan_family`/`short_conclusion`, class B).

### 3.3 Unknown

**None.** Every one of the 255 tasks resolved to a route branch in the current tree. The tasks with
the least direct code comment — the generic `mux`/`nonzero`/`optneg` (`val k` count) — are pinned by
`parse_val_ref_head`, which requires the literal `val` (`emit.rs:5912`), so they reach
`short_conclusion`/`parse_variable_arith` and are B-classified; the numeric-count `mux_4/6` and
`optneg_p*` reach `build_fixed_width` and are structural.

## 4. The sharpest single finding

The only routes in the current tree that are **already** selection-structural are the two
whole-expression families added after the audit: **byte-order (28)** and the numeric-count
**fixed-width select / conditional-negation (10)**. Everything else still reads a text key to
choose its route: an op-token guard, a task allow-list, or a spec-text/register-spelling classifier.
In particular:

- `nonzero_4/6` reads the destination register spelling `cset x0` (**B23**) even though its close is
  otherwise `(Conclusion, idiom)`-selected. This is the one fixed-width route that is not structural.
- `muladd10` is **text-keyed** despite XCII.342: the *answer* gate (`decode_muladd_const_answer`) is
  structural, but admission to the `VarArith::MulAddConst` branch still requires the spec-text
  markers at `emit.rs:6314–6315` (**B15**). The audit's §7 claim is narrower — the object-side gate
  is structural; the conclusion classifier is not yet.
- The generic (`val k`) `mux`, `nonzero`, `optneg` are text-keyed; only their numeric-count
  siblings are structural. The family token `''` is **not** a reliable proxy for "variable-length";
  the count's *syntactic form* (`val k` vs numeral) is what routes them.

## 5. Sensitivity: if op guards are treated as redundant

XCII.336 §2 calls the op gates A16–A31 "redundant" and gives a structural replacement (match the
typed `Conclusion` instead of the op token). If that replacement is assumed — i.e. "structural" is
read as "the classifier is object/decoded-plan derived, and the op token is only a guard", and the
register-class reads B18/B19/B24/B25 are treated as part of decoding — then the 68 op-gated
object-classifier tasks also count as structural:

```
structural = 106   (38 + 68)
text-keyed = 149
unknown    =   0
```

The 68 are: `mul` 13, `sqr` 13, `montmul` 13, `montsqr` 9, `mod` 8, `double` 12. The primary table
keeps them **text-keyed** because (i) the op token is read in the decisive branch, (ii) the
Karatsuba/modmul recognisers read register class (B24/B25), and (iii) the doubling recogniser reads
`result_words` (`[x0]`) / `x86_result_words` (`[rdi]`) (B18/B19). The sensitivity is reported only so
the reviewer can see the ceiling; it is not the measured baseline.

## 6. Limitations

1. **Static, not a run.** No site was deleted and no answer was re-emitted. The baseline measures
   *selection dependence in the source*, not what the emitter would actually produce with the sites
   disabled. Actually disabling them requires a build and a full re-emission, which is memory-gated
   (`available = 24 GB < 36 GB`). A cap that fires would be a result, not a retry (AGENTS §7a).
2. **Selection, not provenance.** A task classified `structural` may still have ported or
   template-derived proof text; a `text-keyed` task may have a fully structural close. The classes
   concern *how the route is chosen*, not how the proof was constructed. `provenance` in
   `coverage.csv` is a separate axis and is not used here.
3. **Line numbers drift.** The A/B citations use the current tree (`b3adf95`) and the XCII.336
   numbering where the site is unchanged. A2 no longer exists; the census is 56 in this tree.
4. **B-census scope.** The short-predicate family (`short_conclusion`: `BignumCompare`,
   `BignumParity`, `BignumZeroTest`, `BignumDigit`, `BignumFromWord`, `BignumSelect`, `BignumCopy`)
   is classified with the B15/B17 cluster because it is the same fast spec-text classifier and the
   brief's class B includes substring/grammar keying. XCII.336 enumerated `parse_variable_arith`
   and `parse_scan_family` explicitly but did not list `short_conclusion` branch by branch; if the
   reviewer treats those branches as class C, they would move to structural. They are named
   individually in `structural-baseline.csv` so the decision is auditable per task.
5. **The op-token counterfactual is a judgement.** Whether `if op == "double" { classify(&steps) }`
   is "selection" or a "redundant guard" is the main ambiguity; §5 quantifies its effect (38 vs
   106). The conservative reading is used for the primary table.
6. **No sealed target was read or probed.** The 12 sealed queries/proofs were not opened.

## 7. Reproduction

```
$ free -g                                                  # recorded in §0: available = 24
$ python3 - <<'PY'
import csv
rows = [r for r in csv.DictReader(open('research/axis-a/coverage.csv'))
        if r['status'] == 'official_accepted']
print(len(rows))                                       # 255
PY
$ wc -l research/axis-a/structural-baseline.csv        # 256 (header + 255)
$ grep -c ',structural,' research/axis-a/structural-baseline.csv   # NOTE: matches reason text too; use python
```

The per-task rows are in `research/axis-a/structural-baseline.csv`
(`task,class,route,site_or_receipt,reason`). The class counts are `38 / 217 / 0`.

## 8. What this receipt does and does not claim

- It **does** classify all 255 accepted tasks by whether their *current* route selection reads one
  of the 56 text-keyed decision sites (31 A + 25 B after A2's removal).
- It **does not** claim the freeze is structural: only 38 of 255 tasks (14.9%) select their route
  with no class-A/B read, and all 38 are the post-audit byte-order and fixed-width families.
- It **does not** claim the sites can be removed. That requires the postcondition expression parser
  XCII.336 §2.2 names (for B1–B17) and the measured certificate registry §2.1 names (for A5/A6/A9/A10),
  plus a build and re-emission.

## Correction — the x86 fixed-width nonzero tasks are structural (XCII.356)

The static table classified **both x86** fixed-width `nonzero` tasks as text-keyed because of
`shape.rs:5130`'s ARM check `cset.operands.first() == "x0"` (B23). That check is in
`fixed_nonzero_arm`. The x86 recogniser is a different function, `fixed_nonzero_x86`
(`shape.rs:5280`), which recognises `cmovne`, the `mov`, the immediate one and the OR count; it
never reads `cset x0`.

Corrected rows:

| task | class | basis |
| --- | --- | --- |
| `x86.bignum_nonzero_4` | **structural** | `fixed_nonzero_x86` (cmovne/mov/imm/OR count) |
| `x86.bignum_nonzero_6` | **structural** | same |

Corrected counts:

| class | published | corrected |
| --- | ---: | ---: |
| structural | 38 | **40** |
| text-keyed | 217 | **215** |
| unknown | 0 | 0 |
| total | 255 | 255 |

The ARM `nonzero_4`/`nonzero_6` remain text-keyed: their recogniser does use the `cset x0`
destination check. The distinction the audit should preserve is between a **legitimate ABI
constraint** (the result is required to be in `X0` by the verified calling convention) and an
**incidental register spelling**; the ARM check as written is the latter because it does not consult
the ABI predicate.

The 68 op-gated sensitivity (106 structural under the redundant-op-guard reading) is unchanged.
The dynamic structural-only re-emission is still memory-gated.

## Correction — the sensitivity figure is 108, not 106 (XCII.358)

§5 computed the redundant-op-guard sensitivity against the **pre-correction** baseline of 38:
`38 + 68 = 106`. The XCII.356 correction above moves two x86 fixed-width `nonzero` tasks from
text-keyed to structural, so the baseline is now 40. The sensitivity is therefore

```
structural = 108   (40 + 68)
text-keyed = 147
unknown    =   0
```

108 is **42.35%** of the 255-task accepted corpus. The line above that says the 106 figure is
"unchanged" is superseded by this note; §5's arithmetic is correct for the baseline it was written
against but stale after the correction. The primary, measured baseline remains **40/215/0**
(15.69%) — the 108 is the redundant-guard ceiling, not a measured result.
