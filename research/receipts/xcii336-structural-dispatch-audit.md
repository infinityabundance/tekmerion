# XCII.336 — read-only audit of name/task-id dispatch, with the structural replacement plan

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `6827492` (`XCII.335: add the canonical current-evidence resolver`).
- **Ticket:** T11.54.3.1 / T11.54.3.2 (read-only audit and plan).
- **Scope:** `src/tools/` and `src/bin/`, read-only. **No `src/`, `tools/bridge.ml`,
  `BIGNUM_OPS`, ledger CSV, test, or fixture was edited.** No build, test, clippy, HOL,
  `tools/cap.sh`, or capture was run. No sealed target's query or proof was read or probed.
- **Reviewer's finding:** the `muladd_const` route is admitted by the task name
  (`op_of` special-cases `x86.bignum_muladd10`, `src/tools/emit.rs:29399–29409`), so a sealed
  target cannot reach it from the object and specification. This is the same defect class as
  XCII.283: behaviour keyed on spelling, not structure.

## 0. Resource state (verbatim)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125         111           8           0           6          14
Swap:            125          99          25
```

Available memory is **14 GB**, below the AGENTS §7a gate of `3 × 12 GB = 36 GB`. Per the
brief and §7a, **no allocating command was run**. The only commands used were `git`,
`grep`, `sed`, `ls`, `wc`, and `free`.

---

## 1. Census

A production **route site** is a site whose condition can change which proof text, close,
object, family, or decode is selected. Tests and receipts are named separately in §7 and are
not counted. Classification:

- **A** — task-id / op-token / family dispatch that selects a proof route.
- **B** — specification-variable-name / spelling matching (including register spelling) that
  selects a shape.
- **C** — operation token or plan derived from the object or the decoded plan; acceptable
  because it is not a task-id lookup.
- **D** — benign (logging, guard allow-lists, benchmark metadata, reporting, parsing).

Counts: **A = 32, B = 25, C = 9, D = 10** (76 production sites). B splits into
**B1 = 14 literal-variable sites** and **B2 = 11 marker-only/grammar sites** (see the `kind`
column); B2 is rename-robust but still text-format keyed.

### 1.1 A sites — task-id / op / family dispatch

| # | file:line | condition | decision | class |
|---|---|---|---|---|
| A1 | `src/tools/emit.rs:29396` | `task.contains(".word_")` | returns op token `"word"` | A |
| A2 | `src/tools/emit.rs:29404–29409` | `task.strip_prefix("x86.")` then `rest.strip_prefix("bignum_muladd10")` and next byte `_`/`.` | returns op token `"muladd10"`; **the reviewer's site** | A |
| A3 | `src/tools/emit.rs:29412–29420` | `BIGNUM_OPS` scan of the body after `bignum_` | returns the op token from the task string | A |
| A4 | `src/tools/emit.rs:29471`, `29615` | `(None, Some(task)) => op_of(task)` | CLI derives the op token from `--task` | A |
| A5 | `src/tools/emit.rs:2809`, `2847`, `26945` | `ALGEBRAIC_CLOSE_TASKS.contains(&task)` | selects the folded algebraic close / residue route | A |
| A6 | `src/tools/emit.rs:2836`, `2843` | `SEEDED_CLOSE_TASKS.contains(&t)` | selects the seeded (biased) close | A |
| A7 | `src/tools/emit.rs:20677`, `26897` | `arm_family(task)` parses `arm.bignum_<op>_<family>.` | derives the family used for object search and close selection (non-object path only) | A |
| A8 | `src/tools/emit.rs:20718`, `28532` | `x86_family(op, task)` parses `x86.bignum_<op>_<family>.` | same, x86 (non-object path only) | A |
| A9 | `src/tools/emit.rs:21097–21099` | `arch == "arm" && family == "p25519" && matches!(op, "add"\|"sub"\|"neg")` | `solver_free_close_default` selects the solver-free close | A |
| A10 | `src/tools/emit.rs:2843–2857` | `(op, gated)` with `gated` from the task list | `ref_entry` chooses `BRIDGE_*_REF_ALG_TAC` vs `BRIDGE_*_REF_TAC` | A |
| A11 | `src/tools/emit.rs:2898–...` | `match op { "add" \| "sub" \| "neg" \| "triple" \| "half" ... }` | `post_text_entry` emits a different post-amble per token | A |
| A12 | `src/tools/emit.rs:3156` | `if op == "neg"` | swaps `BRIDGE_NEG_REF_TAC` → `BRIDGE_NEG_REF_ZERO_TAC` | A |
| A13 | `src/tools/emit.rs:26769` | `matches!(op, "add" \| "sub")` | ARM short accumulate contract | A |
| A14 | `src/tools/emit.rs:26861` | `matches!(op, "optneg" \| "mux" \| "nonzero")` | refuses a fixed-width token whose postcondition did not parse | A |
| A15 | `src/tools/emit.rs:26871`, `26882` | `k != 2 && !(op == "triple" && k == 3)` | admits/refuses small-multiple coefficients | A |
| A16 | `src/tools/emit.rs:26935` | `if op == "double"` | runs `shape::classify` for doubling | A |
| A17 | `src/tools/emit.rs:26957`, `26968` | `matches!(op, "sqr" \| "mul")` | runs `classify_mul` / `classify_modmul` | A |
| A18 | `src/tools/emit.rs:26988` | `matches!(op, "montmul" \| "montsqr")` | runs `classify_mont` | A |
| A19 | `src/tools/emit.rs:27004` | `if op == "mod"` | runs `classify_mod_condsub` | A |
| A20 | `src/tools/emit.rs:27028`, `27046` | `if op == "sqr"` | Karatsuba square recognisers | A |
| A21 | `src/tools/emit.rs:27067`, `27085` | `if op == "mul"` | Karatsuba multiply recognisers | A |
| A22 | `src/tools/emit.rs:27121` | `if op == "mul"` | product/Karatsuba selection | A |
| A23 | `src/tools/emit.rs:27460` | `if op == "triple" && !spec.guard.is_empty()` | guarded tripling close | A |
| A24 | `src/tools/emit.rs:27479` | `matches!(op, "add" \| "sub")` | ARM accumulate contract | A |
| A25 | `src/tools/emit.rs:28386` | `matches!(op, "add" \| "sub")` | x86 short accumulate contract | A |
| A26 | `src/tools/emit.rs:28486`, `28495`, `28497`, `28513` | `matches!(op, "optneg"\|"mux"\|"nonzero")`; `op == "triple" && k == 3` | fixed-width refusal; tripling admission | A |
| A27 | `src/tools/emit.rs:28545` | `matches!(op, "sqr" \| "mul")` | x86 `classify_mul` | A |
| A28 | `src/tools/emit.rs:28555` | `matches!(op, "montmul" \| "montsqr")` | x86 `classify_mont` | A |
| A29 | `src/tools/emit.rs:28570` | `matches!(op, "sqr" \| "mul")` | x86 `classify_mulx_dual_carry` | A |
| A30 | `src/tools/emit.rs:28619` | `if op == "mod"` | x86 `classify_mod_condsub` | A |
| A31 | `src/tools/emit.rs:28862` | `if op == "double"` | x86 `classify_x86` | A |
| A32 | `src/tools/emit.rs:28911` | `matches!(op, "add" \| "sub")` | x86 accumulate contract | A |

Note on A5/A6: `src/tools/emit.rs:29301` (`STRICT_CERT_NOT_APPLIED route={op} task={task}`) is
only a log line; it is D, not A.

### 1.2 B sites — specification / register spelling

`K` = literal-variable key (B1, a true rename dependence); `G` = grammar/marker only with
arbitrary identifiers (B2, rename-robust but format-keyed).

| # | file:line | condition | decision | kind |
|---|---|---|---|---|
| B1 | `src/tools/emit.rs:1881`, `1888` | `q.find("i < ")`, `q.find("(8 * i,")` | parses `WordBitSlice` by the binder name `i` | K |
| B2 | `src/tools/emit.rs:6263` | `flat.contains("lowdigits (a * b + c)")` | `VarArith::Madd` | K |
| B3 | `src/tools/emit.rs:6265` | `flat.contains(" = n (val ")` | `VarArith::Mux16` | K |
| B4 | `src/tools/emit.rs:6267–6269` | `bignum_from_memory (table, …)`, `(z, …)`, `word_add table (word (8 * val idx` | `VarArith::CopyRow` | K |
| B5 | `src/tools/emit.rs:6274` | `(add_shape(&flat) \|\| flat.contains("(a + b) MOD 2 EXP"))` | `VarArith::Add`; the literal is the XCII.283 leftover fast path | K |
| B6 | `src/tools/emit.rs:6276` | `flat.contains("then m else if")` | `VarArith::OptSub` | K |
| B7 | `src/tools/emit.rs:6278–6280` | `ODD n`, ` MOD n`, `2 EXP (64 * val` | `VarArith::Modifier` | K |
| B8 | `src/tools/emit.rs:6283` | `a <= n ==>`, `else n - a` | `VarArith::ModOptNeg` | K |
| B9 | `src/tools/emit.rs:6285` | `(2 * a) MOD n` | `VarArith::ModDouble` | K |
| B10 | `src/tools/emit.rs:6287` | ` rem &n`, `a < n /\ b < n` | `VarArith::ModSub` | K |
| B11 | `src/tools/emit.rs:6289` | ` MOD n`, `(a + b)` | `VarArith::ModAdd` | K |
| B12 | `src/tools/emit.rs:6291` | `if p = word 0 \/ a = 0 then a else 2 EXP` | `VarArith::VarOptNeg` | K |
| B13 | `src/tools/emit.rs:6305` | `ODD n`, ` MOD n` (ConstPowMod branch) | `VarArith::ConstPowMod` | K |
| B14 | `src/tools/emit.rs:6323` | `flat.contains("(x EXP ")` | `VarArith::PowMod` | K |
| B15 | `src/tools/emit.rs:6257–6261`, `6273`, `6293–6296`, `6300–6319`, `6329–6331` | keyword markers (`int_sgn(ival`, `lowdigits (2 EXP (val`, `DIV 2 EXP (val`, ` rem &2 pow`, `lowdigits (`, ` * `, ` + val `, `(mod `, `inverse_mod `, `C_RETURN s = word(`, ` MOD val `, …) | the remaining `VarArith` forms | G |
| B16 | `src/tools/emit.rs:6180–6246` | `add_shape` / `add_shape_at`: arbitrary identifiers in `( <id> + <id> ) MOD 2 EXP (64 * val <id>)` | `VarArith::Add` structural fast path | G |
| B17 | `src/tools/emit.rs:6360–6529` | `parse_scan_family` markers (`= lowdigits (2 EXP (val`, `= 2 EXP (64 * val`, `C_RETURN s = word(`, `C_RETURN s = if`, …) with arbitrary identifiers | `BignumPow2`, `BignumNormalize`, `BignumScan`, `BignumBitfield` | G |
| B18 | `src/tools/shape.rs:227`, `235` | `step.operands[2].contains("[x0")`, `operands[1].contains("[x0")` | `result_words` counts result stores; feeds shape selection | K (register) |
| B19 | `src/tools/shape.rs:552` | `s.operands[0].contains("[rdi")` | `x86_result_words` | K (register) |
| B20 | `src/tools/shape.rs:2787` | `operands.iter().any(\|o\| o.contains("[x0"))` | `is_store_to_result`; last-store selection | K (register) |
| B21 | `src/tools/shape.rs:4706–4790` | `word_operand(...) == "x0"` / `"x1"` in `classify_word_arm` | selects `LeadingZero`, `TrailingZero`, … | K (register) |
| B22 | `src/tools/shape.rs:4831–4908` | `word_operand(...) == "rax" \| "rdi" \| "rsi" \| "edx"` in `classify_word_x86` | selects `SelectMax`, `SelectMin`, `LeadingZero`, `TrailingZero`, `ByteReverse` | K (register) |
| B23 | `src/tools/shape.rs:5130` | `cset.operands.first() == Some("x0")` | `FixedWidthIdiom::NonZero` | K (register) |
| B24 | `src/tools/shape.rs:3354–3362` | vector destination `d.starts_with('v')` | `has_vector_partial_product` | G (register class) |
| B25 | `src/tools/shape.rs:1881` | `op.starts_with('x')` | collects ARM `x`-register stores in `classify_karatsuba_mul` | G (register class) |

### 1.3 C sites — object/decoded-plan derived (acceptable)

| # | file:line | condition | decision |
|---|---|---|---|
| C1 | `src/tools/emit.rs:26652` | `family_from_object(object, op, query)` from the file stem or the query's `bignum_<op>_<family>_mc` | family for object-driven builds; never a task id |
| C2 | `src/tools/emit.rs:26676` | `op_from_object(object)` from `bignum_<op>_...` using `BIGNUM_OPS` | op token from the object stem |
| C3 | `src/tools/emit.rs:26728`, `28346` | `spec_override.op.as_deref().unwrap_or(op)` | explicit `--op` overrides the caller token |
| C4 | `src/tools/emit.rs:29468`, `29612` | `(Some(op), _) => op.clone()` | explicit `--op` is used verbatim |
| C5 | `src/tools/arith_derive/eliminate.rs:1571` | `decode_muladd_const(steps)` | decoded counter/base/stride/multiplier/carry/addend/result plan |
| C6 | `src/tools/arith_derive/eliminate.rs:1749` | `decode_muladd_const_answer(steps)` | plan plus exactly one memory write at `plan.store_step` |
| C7 | `src/tools/emit.rs:18503`, `18779` | `match &spec.conclusion { Conclusion::VariableArith { form, .. } }` | typed postcondition class selects the close |
| C8 | `src/tools/emit.rs:19637` | `VarArith::MulAddConst =>` | the `muladd_const` close branch |
| C9 | `src/tools/emit.rs:29673–29679` | certificate `route` from `Conclusion::VariableArith { form: VarArith::MulAddConst }` | ledger route from the decoded conclusion, not the task id (XCII.323) |

### 1.4 D sites — benign

| # | file:line | site | why benign |
|---|---|---|---|
| D1 | `src/tools/guard.rs:179`, `193`, `227`, `256`, `268` | `canonical_task_id`, `parse_task_id`, `parse_bignum_file`, `task_id_for_object`, `task_id_for_proof` | guard/sealed allow-list; a scope decision, not a proof route |
| D2 | `src/tools/guard.rs:917`, `922` | `check_task`, `check_task_opt` | guard allow-list |
| D3 | `src/tools/emit.rs:29301` | `STRICT_CERT_NOT_APPLIED route=… task=…` | log line only |
| D4 | `src/tools/emit.rs:21029–21054` | `route_support_sources` matches `BRIDGE_*` names in the emitted tactic | maps an already-selected tactic to support sources; not an input dispatch |
| D5 | `src/tools/emit.rs:5393`, `12142`, `11538` | default binder names `a`, `b`, `z`, `n` | proof-internal fallbacks, not route selection |
| D6 | `src/bin/axis_a_families.rs:68`, `120–160`, `218–223` | benchmark family/verb metadata | benchmark metadata |
| D7 | `src/bin/provenance_tokens.rs:41`, `101`, `118` | task-id split / `#` skip / arch prefix | measurement metadata |
| D8 | `src/bin/capture_outcome.rs:422–429`, `525–554` | conclusion substring heuristics | capture classifier/reporting, not a proof route |
| D9 | `src/bin/residual_loop.rs:158`, `186` | task-name and `acc=` config parsing | harness config metadata |
| D10 | `src/tools/shape.rs` (mnemonic `starts_with("cmov"\|"b."\|"j")`), `src/tools/derive.rs` (register canonicalisation) | instruction-syntax parsing | parsing, not name dispatch |

`DEPENDENCY_ASSEMBLY_DEFAULT_TASKS` (`src/tools/emit.rs:4774`) has **no production or test
reference** in the tree (`grep -rn DEPENDENCY_ASSEMBLY_DEFAULT_TASKS --include=*.rs .` returns
only the definition). It is dead benchmark metadata, class D.

### 1.5 `src/bin/` summary

`src/bin/emit.rs` and `src/bin/emit_x86.rs` are two-line wrappers around
`tools::emit::run_arm` / `run_x86`; they add no dispatch. No other `src/bin/` file calls
`op_of`, `op_from_object`, `family_from_object`, `arm_family`, `x86_family`,
`parse_variable_arith`, `parse_short_spec`, `build_arm*`, `build_x86*`,
`solver_free_close_default`, or `ALGEBRAIC_CLOSE_TASKS` (verified by
`grep -rn` over `src/bin`). The `src/bin` sites in the census are metadata/reporting (D6–D9).

---

## 2. Structural signal and exact replacement for every A/B

The structural signals that already exist:

- the typed postcondition class `emit::Conclusion` (`VariableArith { form, result, count, operands }`,
  `WordFunction`, `ByteOrder`, `NatProduct`, …), produced by `parse_spec` / `parse_short_spec`;
- the decoded `shape::LoopPlan` from `shape::analyze_loop` (`src/tools/shape.rs:7183`);
- the decoded `arith_derive::MulAddConstPlan` from `decode_muladd_const` and the answer gate
  `decode_muladd_const_answer`;
- the decoded role map `BTreeMap<String,String>` from `argument_registers`
  (`src/tools/emit.rs:6917`, ABI order from `C_ARGUMENTS`) and the typed write set from
  `derive::written_registers` (XCII.260).

| A/B | structural signal already available | exact replacement |
|---|---|---|
| A1 | `Conclusion::WordFunction` from `parse_word_spec` (`emit.rs:2004`) | return `"word"` only when the parsed conclusion is `WordFunction`, not when `task.contains(".word_")` |
| A2 | `Conclusion::VariableArith { form: MulAddConst }` + `decode_muladd_const_answer` | delete the block; reach the route from the conclusion (§3) |
| A3 | `Conclusion` / explicit `--op` / object stem | delete the `BIGNUM_OPS` scan of the task; keep `BIGNUM_OPS` only for the object stem |
| A4 | `--op`, `op_from_object`, parsed conclusion | task-id branch may return a *label* only; it must not decide a route |
| A5, A6, A9, A10 | `solver_free_close_default(arch, family, op)` with `family` from `family_from_object` and `op` from `Conclusion` | replace the task lists with the (arch, object-family, conclusion-op) predicate; **no full structural predicate exists for measured certificate availability** (§2.1) |
| A7, A8 | `family_from_object(object, op, query)` (`emit.rs:26652`) | require the object-driven path (`--object`), or derive the family from the query's `bignum_<op>_<family>_mc`; drop the task-id parser |
| A11, A12 | `Conclusion` op token; `uses_neg` decoded at `emit.rs:28614` | pass `form.token()` / the decoded `uses_neg`, not the raw `op` |
| A13, A24, A25, A32 | `Conclusion::VariableArith { form: Add \| Sub, .. }` | gate the accumulate contract on the conclusion form |
| A14, A26 | `Conclusion::FixedWidth*` | refuse from the conclusion, not the op token |
| A15, A23 | `Conclusion` small-multiple field / `small_multiple_k` + `doubling_flag(&spec.conclusion)` | use only `doubling_flag` / the parsed coefficient; `triple` is a conclusion, not a token |
| A16, A31 | `Conclusion::NatSquare` / small-multiple `k = 2` | `if let Conclusion::… = &spec.conclusion` |
| A17, A20, A21, A22, A27, A29 | `Conclusion::NatProduct`/`NatSquare`/`NatProductMod`/`NatSquareMod` | run the recogniser from the conclusion variant; the outer `op` gate is redundant |
| A18, A28 | `Conclusion::NatMontMul`/`NatMontSqr`/`NatAMontMul` | same |
| A19, A30 | `Conclusion::NatMod*`/`FixedWidth` | same |
| B1 | the statement's quantifier binder is already in `Spec.variables`; `Conclusion::WordBitSlice` carries `slices`, `bits`, `reversed` | parse the binder after `!` and use that identifier; do not search for `i < ` |
| B2–B14 | the typed `Conclusion` *after* classification; the object-side decoders `decode_*` | parse the postcondition into an expression and match operators/moduli/operands. **No postcondition expression AST exists in the tree** (§2.2) |
| B15–B17 | same | replace marker scans with the expression match; B16 (`add_shape`) already uses arbitrary identifiers and is the model |
| B18–B23 | decoded role map `regs` / `argument_registers` (ABI order), and `derive::written_registers` | use “the first argument register” and “the decoded destination register” instead of literal `[x0]`/`[rdi]`/`rax`/`rsi` |
| B24, B25 | decoded write set (`written_registers`) and register class from the decoded operand | classify by the written-register class, not the spelling prefix |

### 2.1 The one site with no full structural signal

`solver_free_close_default` / `ALGEBRAIC_CLOSE_TASKS` (A5/A6/A9/A10). The source comment at
`emit.rs:21088–21100` states that the Rust recognisers are deliberately weaker than the OCaml
certificate recogniser, so routing on the Rust approximation would emit unprovable answers.
There is therefore **no structural predicate for “the certificate will recognise this
object”**. The honest replacement is (a) derive `family` from the object stem
(`family_from_object`, already present) and `op` from the `Conclusion`, and (b) keep a
measured (arch, family, op) registry, which is what `solver_free_close_default` already is.
The remaining spelling dependence is the non-object `arm_family`/`x86_family` fallback (A7/A8),
which disappears when the build is object-driven.

### 2.2 What must be built for the B sites

There is no postcondition-expression parser in `arith_derive`: `arith_derive::expr` is a
*decoded-value* algebra (`Base`, `BasePoly`, `LinearEquation`, products), and `proof_ir` is a
proof-obligation IR. `parse_variable_arith` / `parse_scan_family` are themselves the
classifier, so they have no independent AST to key on. A small HOL-postcondition expression
parser (operators, `MOD`, `DIV`, `lowdigits`, `highdigits`, `val`, integer literals, binders)
must be added before the B1 keys can be removed. The object-side structural signal for
`MulAddConst` (`decode_muladd_const_answer`) **is** already present and is sufficient for the
`muladd10` case in §3.

---

## 3. The `muladd10` case

### 3.1 Current gate (verbatim, `src/tools/emit.rs:29393–29409`)

```rust
fn op_of(task: &str) -> std::result::Result<String, String> {
    // The single-word families carry no `bignum_` infix. The token only admits
    // the CLI; the build chooses the word path from the parsed postcondition.
    if task.contains(".word_") {
        return Ok("word".to_string());
    }
    // XCII.322: `bignum_muladd10` is a single object with no `_<family>` infix,
    // so the `bignum_<op>_<family>` grammar below cannot spell it.  Admit the
    // token only through the exposed x86 analogue's task id: the sealed ARM
    // target (`arm.bignum_muladd10...`) must stay unconstructible through this
    // task registry path, so the prefix is `x86.` and never a global op token.
    if let Some(rest) = task.strip_prefix("x86.") {
        if let Some(after) = rest.strip_prefix("bignum_muladd10") {
            if matches!(after.as_bytes().first(), Some(b'_') | Some(b'.')) {
                return Ok("muladd10".to_string());
            }
        }
    }
```

This is **A2**: the route is admitted by the literal `x86.bignum_muladd10` task prefix. The
token is returned before the `BIGNUM_OPS` scan (A3). It is the shape XCII.283 fixed for the
parser, reintroduced at the CLI.

### 3.2 Proposed structural gate

The route must be reached by the **decoded conclusion plus the fail-closed shape gate**, not
by the task string:

```rust
// build_short (already present, src/tools/emit.rs:18503 and 19637)
let Conclusion::VariableArith { form, .. } = &spec.conclusion else { … };
match form {
    VarArith::MulAddConst => {
        if muladd_answer_requested() {
            // decode_muladd_const_answer: exactly one memory write, and that
            // write is the decoded destination store.
            let tactic = muladd_const_answer_tactic(arch, &spec, &exec, &plan, &steps, &regs, &query)?;
            …
        }
    }
    …
}
```

Exact replacement condition:

```
matches!(spec.conclusion,
         Conclusion::VariableArith { form: VarArith::MulAddConst, .. })
&& arch == "x86"
&& decode_muladd_const_answer(&steps).is_some()
```

`decode_muladd_const_answer` (`src/tools/arith_derive/eliminate.rs:1749`) is already the
fail-closed gate: `decode_muladd_const` first refuses a missing role, then the answer gate
requires `writes.len() == 1 && writes[0].index == plan.store_step`. No task id is read.

The op token is **not** used by this route: `build_short` selects the close from `form`
(`emit.rs:18779`), and `muladd_const_partial_tactic` / `muladd_const_answer_tactic` gate on
`arch`, not on `op`. This is why the task-id admission can be deleted without changing an
emitted byte.

### 3.3 The object must drive it

The object-driven path already exists and is byte-identical (XCII.322 §2):

```
emit_x86 \
  --object .bench/s2n-bignum/x86/generic/bignum_muladd10.o \
  --query  <muladd10 statement file> \
  --theorem BIGNUM_MULADD10_CORRECT \
  --op muladd10 --mode answer --out /tmp/xm10.answer
# 5760 bytes, sha256 9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8
```

`emit_x86` accepts `(Some(op), _) => op.clone()` (`emit.rs:29612`), and
`build_x86_with_spec` skips `problems.json` when object + query + theorem are all supplied
(`emit.rs:28324–28332`). A sealed target can therefore be constructed with no task id.

Optional hardening: teach `op_from_object` (`emit.rs:26676`) to recognise a single-object
`bignum_<name>` stem with no `_<family>` infix through a **separate** single-object op set, so
`--op` can be omitted. It must not consult the task id, and it must not go through
`BIGNUM_OPS` (see §3.4).

### 3.4 No sealed task id in `BIGNUM_OPS`

`BIGNUM_OPS` is the **operation** table (`emit.rs:29337`). Adding the string `"muladd10"` to
it would make the `op_of` scan at `emit.rs:29412–29420` match **both** `x86.bignum_muladd10…`
and `arm.bignum_muladd10…`: after `find_from(…, b"bignum_", …)` the body is `muladd10.BIGNUM_…`,
which `starts_with("muladd10")` and is followed by `.`. That would make the sealed ARM task id
constructible through the task registry, which XCII.322 deliberately prevents (`emit.rs:29402–
29403`: “the sealed ARM target … must stay unconstructible through this task registry path, so
the prefix is `x86.` and never a global op token”). **Do not add it.** Use `--op` or a separate
single-object op set consulted only for object-derived tokens.

---

## 4. Property-test plan (standing gates to add)

No code is written here; these are the test locations and fixtures. Tests are not route sites
and are excluded from §1.

1. **XCII.283 renaming extended to `muladd10`** — `tests/xcii283_renaming.rs`.
   Add `muladd10_specification_variable_renaming_is_recognised` using the existing
   `rename_tokens`, `x86_build`, and `obligation` helpers, with a renamed map on the
   `MulAddConst` fixture (e.g. `k→p, z→r, d→v, n→m`). Assert both builds succeed, both parse as
   `Conclusion::VariableArith { form: VarArith::MulAddConst, .. }`, and the `result`, `count`,
   `operands` fields commute with the map. New fixture:
   `tests/fixtures/xcii336/muladd10_query.txt` (the exposed x86 analogue statement).
   The generic `x86_build` currently hard-codes the add fixture; add a query-path parameter.

2. **Register permutation (XCII.259/260 machinery)** — `tests/xcii259_semantic_ordering.rs`
   and `tests/xcii260_write_set.rs`.
   Reuse the `astep`/`muladd10_steps` helpers (in `arith_derive::eliminate`’s test module) to
   permute the decoded steps’ register names (`RSI↔RDI`, `RCX↔RDX`, `RAX→R10`, `R8→R11`)
   without changing order. Assert `decode_muladd_const_answer` returns the same plan with the
   permuted names and that the emitted tactic is the token-renamed copy. This is the direct
   check that no `[x0]`/`[rdi]`-style spelling entered the `muladd10` path.

3. **Specification-variable renaming (alpha-equivalence)** — `tests/xcii283_renaming.rs` (the
   obligation-level test above) plus a unit test in `src/tools/emit.rs` `mod backend_tests`
   next to `add_shape_tests`: `parse_short_spec` on a renamed `MulAddConst` statement yields
   `VarArith::MulAddConst` with the renamed fields. This pins the B15 marker path (the
   `MulAddConst` classifier is already identifier-agnostic; the test proves it).

4. **Benchmark type-annotation obfuscation (where applicable)** — `tests/axis_a_ledger.rs` or a
   new `tests/xcii336_obfuscation.rs`. Drive the object-driven build with the query's
   `:int64`/`:num` annotations and binder names altered in the benchmark’s obfuscation form;
   assert the parsed `Conclusion` and the decoded plan are unchanged. If the benchmark exposes
   no such obfuscation for this object, record that and run the renaming test instead.

5. **Negative controls that must still refuse** — `src/tools/arith_derive/eliminate.rs`
   `#[cfg(test)] mod` (beside the existing `the_muladd_answer_gate_refuses_*` tests):
   - **wrong stride**: replace `[rsi + r8*8]` with `[rsi + r8*4]`; `decode_muladd_const` must
     return `None`.
   - **second store**: already pinned by
     `the_muladd_answer_gate_refuses_a_second_destination_store`; extend it to assert the
     emitted tactic is never produced.
   - **intervening clobber**: insert a write to the multiplier register between the seeding
     `mov` and the `mul`; `decode_muladd_const` must return `None` (new
     `the_muladd_decoder_refuses_an_intervening_multiplier_clobber`).
   - Add the T11.54.3.3/4 cases at the same place: wrong carry source, off-by-one loop bound,
     limb-width drift.

Where each belongs, in one line: rename → `tests/xcii283_renaming.rs`; permutation →
`tests/xcii259_semantic_ordering.rs` / `tests/xcii260_write_set.rs`; decoder negatives →
`src/tools/arith_derive/eliminate.rs` tests; `op_of`/object admission →
`src/tools/emit.rs` `mod backend_tests`; obfuscation → `tests/axis_a_ledger.rs` or
`tests/xcii336_obfuscation.rs`.

---

## 5. Ordered change plan (minimal edits)

Builds are **not allowed now** (14 GB available < 36 GB). Each step names the expected failure
and the gate to run once builds are allowed. The goldens are the XCII.323 acceptance set:

| golden | bytes | sha256 |
|---|---|---|
| `arm.bignum_add` | 29473 | `8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14` |
| `arm.bignum_madd` | 123653 | `f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05` |
| `x86.bignum_add` | 25663 | `2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d` |
| `x86.bignum_muladd10` | 5760 | `9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8` |

Source of the numbers: `research/receipts/xcii323-strict-dryrun.md:69–72`.

1. **Add the standing gates first** (§4.1–4.3). Expected: pass on the current tree (the
   `MulAddConst` classifier is already keyword-based and the object-driven path works). If a
   rename gate fails, stop: that is a new B finding, not a reason to weaken the test.

2. **Delete the `op_of` `muladd10` block** (`emit.rs:29399–29409`). Expected failures:
   `muladd10_is_admitted_only_through_the_x86_task_id` (`emit.rs:30417`); any test invoking
   `--task x86.bignum_muladd10…` (`tests/axis_a_ledger.rs:443`, `provenance_tokens`).
   Fix: pass `--op muladd10` (or the object) and rewrite the unit test to assert
   `op_of("x86.bignum_muladd10…")` is `Err` while the object-driven build succeeds.
   Goldens: `x86.muladd10` **must stay 5760 / `9c605873…`**; the other three untouched.

3. **Make the op token non-decisive for the short routes.** The CLI derives `op` before the
   query is parsed (`emit_arm`/`emit_x86`), so A1/A3 cannot be replaced by the conclusion
   without moving derivation. Minimal form: allow `--op` to be absent for a fully external
   build and let `build_short` use `form.token()`; keep `op` only for `ref_entry`/`post_text`.
   Expected failure: word-family tests that rely on `op == "word"` before parsing. Fix:
   `parse_word_spec` / `Conclusion::WordFunction` already decides the word path.

4. **Replace the task allow-lists** A5/A6 with `solver_free_close_default(arch,
   family_from_object(object, op, query), form.token())`. Expected failure:
   `the_default_solver_free_set_is_the_measured_family_and_operation_set`
   (`emit.rs:30006`) still passes because family/op are identical; the residue route for
   `arm.bignum_add_p25519` must still fire. Golden: `arm.add` **29473 / `8daa5155…`**.

5. **Delete the `(a + b) MOD 2 EXP` fast path** at `emit.rs:6274` (keep `add_shape`). Expected:
   `arm_renamed_addition_query_is_recognised` / `x86_renamed_addition_query_is_recognised`
   still pass; if they fail, `add_shape` has a gap. No byte change expected.

6. **Replace register-spelling gates** B18–B23 with the decoded role map / typed write set.
   Expected failure: `classify_word_*` and `result_words` tests in `shape.rs`; the fix is to
   read the first argument register from `argument_registers` and the destination from
   `written_registers`. Goldens: all four unchanged.

7. **Build the postcondition expression parser** (§2.2) before removing B1–B14. This is the
   largest item and should be its own ticket; it is not required for `muladd10`.

Acceptance command once builds are allowed (AGENTS §7a; the cap is mandatory):

```
tools/cap.sh 12G -- cargo test --offline
tools/cap.sh 12G -- cargo clippy --offline --tests -- -D warnings
# plus the four-golden harness of research/receipts/xcii323-strict-dryrun.md
```

No builds were run for this receipt; the commands above are the plan, not a result.

---

## 6. Tests and receipts named separately (not route sites)

- `src/tools/emit.rs` tests: `op_of` tests at `29891–30430`
  (`muladd10_is_admitted_only_through_the_x86_task_id` at `30417`);
  `sealed_muladd10_classifies_as_muladd_const` at `31303`;
  `add_shape_tests` at `31539`, `31549`;
  `the_default_solver_free_set_is_the_measured_family_and_operation_set` at `30006`.
- `src/tools/arith_derive/eliminate.rs` tests at `3282–3430`
  (`muladd10_steps`, decoder negatives, answer-gate positives/negatives).
- `tests/xcii259_semantic_ordering.rs`, `tests/xcii260_write_set.rs` (significance order and
  typed write set).
- `tests/xcii283_renaming.rs` (6 tests; the renaming property).
- `tests/tools_arith_derive.rs` (`x86.bignum_madd` live-route refusal).
- `tests/axis_a_ledger.rs:443` (`x86.bignum_muladd10` acceptance row).
- Receipts: `xcii283-renaming.md`, `xcii318`/`xcii321`/`xcii322` (muladd route),
  `xcii323-strict-dryrun.md` (goldens), `xcii327-x86-madd-backend-map.md` (`BIGNUM_OPS`
  location).

---

## 7. Honest limitations

- **No build or test was run.** The `muladd10` behaviour is read from the source and from the
  XCII.321/322 receipts; the byte identity claims are the receipts' claims, not a fresh run.
- **No sealed target was read.** The 12 sealed queries/proofs were not opened. The ARM
  `muladd10` refusal is inferred from `op_of` returning `Err` for `arm.bignum_muladd10…`
  (the `x86.` prefix does not match), which the XCII.322 receipt records as an observed
  refusal.
- **The B-site count is a count of decision sites, not of `contains` calls.** Consecutive
  `contains` clauses in one `else if` branch are one site (B15/B17 group them).
- **A5/A6/A9 have no full structural signal.** Measured certificate availability is not
  decodable from the object; the plan reduces the key to (arch, object family, conclusion op),
  which is the strongest honest form.
- **B1–B14 need a postcondition expression parser that does not exist yet.** Until it is
  built, those sites remain text-keyed. The `MulAddConst` case in §3 does **not** depend on
  them; its object-side gate is already structural.
