# XCII.372 — T11.64.5b: the whole-body Go specification dialect in the emitter

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`. Base commit `1f3de9f` (`T11.64.5b: queue the whole-body Go
  specification dialect in the emitter`).
- **Task:** T11.64.5b. Parse the whole-body dialect of
  `research/specs/go-addmulvvw-statement-r2.txt` as a general form, without changing the
  statement, and either emit a generic-path candidate or name the exact remaining refusal.
- **Result in one line:** the emitter now parses the whole-body dialect (typed binders,
  quantified `PRE`/`POST` definitions, two `ensures x86` clauses) as a general capability and
  instantiates `PRE`/`POST` back to pre/post terms, but the statement's postcondition —
  `bignum_from_memory (z,16) s' + 2 EXP (64 * 16) * val (…) s' = Z + X * yv` — has **no engine
  representation**: `short_conclusion` returns `None` and `parse_conclusion` refuses with
  `unrecognised postcondition equality shape`. No candidate is emitted. The parser change is
  general and tested; the freeze is now stale and must be re-minted before any run.

## 1. Resources

```console
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          25          86           0          12          99
Swap:            125          38          86
```

Available memory 99 GB (well above 3 × the 8 GB build cap). No HOL process was started and no
proof build was run.

## 2. The constructs and what the old parser did with them

The r2 statement is a conjunction under one leading quantifier: premises, two quantified
predicate definitions, and two `ensures x86` clauses.

```text
`!z x yv pc sadr stk ra X Z (zi:num->num) (xi:num->num)
   (PRE:x86state->bool) (POST:x86state->bool).
     <13 premise conjuncts> /\
     (!s.  PRE s  <=> <pre body>) /\
     (!s'. POST s' <=> <post body>) /\
     ensures x86 (\s. PRE s /\ byte = 1)            POST <frame> /\
     ensures x86 (\s. PRE s /\ ~(byte = 1))         POST <frame>`
```

- `parse_spec` (`src/tools/emit.rs:976`) reads the binder list as a run of
  `[A-Za-z0-9_ ]` bytes (lines 985–996) and requires the next non-space byte to be `.`. The
  first `(` of `(zi:num->num)` stops the run, so it returns
  `query does not start with a universal quantifier`.
- `parse_short_spec` (`src/tools/emit.rs:6915`) repeats the same run-then-`.` check
  (lines 6922–6929) and returns `None`.
- `parse_nonoverlapping` (`src/tools/emit.rs:1127`) classifies spans. On the r2 text it
  returns `None` for two independent reasons, both verified by
  `whole_body_dialect_tests::the_shape_gate_rejects_the_r2_spans_for_two_named_reasons`:
  1. the first occurrence is the guarded aliasing premise
     `nonoverlapping (z,8 * 16) (x,8 * 16)`; the result-first reader
     (`parse_nonoverlapping_result_first_at`, line 1258) requires the second span to be
     `(word pc,…)`, and it is `(x,…)`;
  2. the code span in `nonoverlapping (word pc,902) (z,8 * 16)` is the **decimal** `902`;
     `parse_nonoverlapping_at` (line 1188) accepts only `0x…` (line 1200) or `LENGTH …`
     (line 1204), so it refuses (line 1215). The same span written `0x386` parses, so the
     refusal is the literal spelling, not the shape.
- `parse_conclusion` (`src/tools/emit.rs:1832`) has no branch for a carry-conservation
  equation; it returns `Err("unrecognised postcondition equality shape")` (line 1847).
- `short_conclusion` (`src/tools/emit.rs:6655`) returns `None` on the same text.

### 2.1 Mapping table

| Go-dialect construct | engine representation | status |
|---|---|---|
| plain binder `z`, `x`, `pc`, … | `WholeBodyBinder { name, ty: None }` | parsed (new) |
| typed binder `(zi:num->num)`, `(PRE:x86state->bool)`, … | `WholeBodyBinder { name, ty: Some("num->num") }` etc. | parsed (new) |
| `(!s. PRE s <=> body)` | `WholeBodyDefinition { name: "PRE", state: "s", body }` | parsed (new) |
| `(!s'. POST s' <=> body)` | `WholeBodyDefinition { name: "POST", state: "s'", body }` | parsed (new) |
| `ensures x86 (pre) (post) (frame)` | `WholeBodyEnsures { arch, pre, post, frame }` | parsed (new) |
| `read (memory :> bytes8 (word sadr)) s = word 1:byte` | carried verbatim in the pre / definition body | preserved, not interpreted |
| `MAYCHANGE [RIP; …],, MAYCHANGE [memory :> bignum(z,16)]` | carried verbatim as `frame` | preserved; routes derive frames from the object, not the statement |
| `(z = x \/ nonoverlapping (z,8 * 16) (x,8 * 16))` | carried verbatim as a premise | preserved; span classifier refuses it (§2) |
| `nonoverlapping (word pc,902) (z,8 * 16)` | carried verbatim as a premise | preserved; decimal span refused (§2) |
| `bignum_from_memory (z,16) s' + 2 EXP (64*16) * val (…) = Z + X * yv` | **none** | **design gap** |
| two `ensures x86` branch clauses sharing `PRE`/`POST` | **none** (`X86Info` holds one tactic; no branch selection) | **design gap** |
| ABI0 frame reads (`read (memory :> bytes64 stk) s = ra`, …) | **none** (routes require `C_ARGUMENTS` / `word_object_basename`) | **design gap** |

The three design gaps are representation gaps, not parse gaps:

1. **The postcondition.** `Conclusion` has no carry-conservation variant. The nearest form,
   `VarArith::Madd`, is parsed only from
   `bignum_from_memory (z,k) s = lowdigits (a * b + c) k` (`parse_variable_arith`,
   `src/tools/emit.rs:6367`, via `select_madd` / `postcond::madd_match`). The r2 statement
   writes the same mathematics as a weighted equation with a returned high word; the engine
   cannot represent it, and no route consumes one.
2. **Branch selection.** The statement has two `ensures x86` clauses. The second (guard
   `~(read (memory :> bytes8 (word sadr)) s = word 1:byte)`) is the generic path, the first
   (`= word 1:byte`) the ADX path. The emitter builds one tactic per theorem and has no
   structural rule to select a clause, nor a theorem name for a clause. Selecting by index or
   by a Go task id would be guessing, so it is not done.
3. **ABI binding.** The short/word/fixed routes call `word_object_basename(&query)` and
   `C_ARGUMENTS` (`build_short`, `src/tools/emit.rs:19167`; `c_arguments`, line 7027). The Go
   statement names ABI0 frame slots as memory reads instead. No existing reader maps those to
   argument registers.

Per the task's rule, these are reported before any attempt to invent a representation.

## 3. What changed

Only `src/tools/emit.rs` (proof text and benchmark routes untouched):

- New dialect reader at `src/tools/emit.rs:7016–7554`:
  `WholeBodyBinder`, `WholeBodyDefinition`, `WholeBodyEnsures`, `WholeBodySpec`;
  `parse_whole_body` (line 7088) with
  `parse_whole_body_binders` (7134), `parse_whole_body_definition` (7177),
  `parse_whole_body_ensures` (7200), `split_top_level_conjuncts` (7265),
  `split_hol_lambda` (7343), `validate` (7376), `instantiated_pre` (7402),
  `instantiated_post` (7418), `unsupported_detail` (7439),
  `substitute_hol_application` (7483), `conservation_subterm` (7540).
- Hook in `build_x86_with_spec` (`src/tools/emit.rs:29814`): `parse_whole_body` is called
  before the short/word/fixed routes. `Ok(None)` (no typed binder — every benchmark query)
  falls through unchanged; `Ok(Some(_))` prints
  `ROUTE_REASON reason=whole-body-dialect …` and returns `unsupported_detail()`; `Err(_)`
  returns the malformed-statement refusal.
- The dialect gate is **structural and general**: typed binders, quantified `<=>`
  definitions, and `ensures` clauses. No task id, routine name, register set or file name is
  consulted. `PRE`/`POST` instantiation replaces `NAME <state>` with `(<definition body>)`
  only when the argument is the definition's own state; any other application is refused
  rather than renamed.

## 4. Tests

Before the change (baseline, at `1f3de9f`):

```console
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 774 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1969248 rc=0 sampled_group_peak_rss_kb=25768 max_process_vmhwm_kb=26436

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 152 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1970102 rc=0 sampled_group_peak_rss_kb=454448 max_process_vmhwm_kb=435256
```

After the change:

```console
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 778 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=1984848 rc=0 sampled_group_peak_rss_kb=104496 max_process_vmhwm_kb=94444

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 152 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.24s
cap.sh: group=1985699 rc=0 sampled_group_peak_rss_kb=8828044 max_process_vmhwm_kb=1270496
```

Four new tests in `whole_body_dialect_tests` (774 → 778):

- `the_r2_whole_body_statement_parses_field_by_field` asserts the 13 binders and the four
  typed binders with their types, the 13 premises conjunct by conjunct, the `PRE`/`POST`
  definitions (names, state variables, `read RIP`, `bignum_from_memory (z,16)`,
  `bignum_from_memory (x,16)`, the `cc (i + 1) < 2 EXP 64` recurrence and the full
  conservation equation), the two `ensures x86` clauses and their frames, and the
  `instantiated_pre`/`instantiated_post` terms. It does not assert "no error": it asserts the
  arithmetic text field by field.
- `a_missing_post_definition_is_refused_not_guessed` removes the `POST` definition and
  requires `Err` naming `POST`; the same shape with both definitions parses.
- `the_shape_gate_rejects_the_r2_spans_for_two_named_reasons` pins the two span refusals of §2
  and shows the `0x386` spelling parses.
- `a_benchmark_query_is_not_the_whole_body_dialect` asserts `parse_whole_body` returns
  `Ok(None)` for a benchmark query, and that `parse_spec`/`parse_nonoverlapping` still refuse
  the raw r2 text exactly as before (this task adds a reader; it does not alter those).

Clippy:

```console
$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.41s
cap.sh: group=1988135 rc=0 sampled_group_peak_rss_kb=2773828 max_process_vmhwm_kb=880456
```

`cargo fmt --check` exits 1 on pre-existing drift that this task did not introduce. The
count for `src/tools/emit.rs` is **273** hunks both at `HEAD` (measured by running
`rustfmt --check` on `git show HEAD:src/tools/emit.rs`) and after this change, so the added
blocks add no drift; the same command reports unrelated pre-existing drift in
`src/tools/shape.rs` (87), `tests/structure_dispatch.rs` (29), `src/tools/shift_ir.rs` (16),
`src/tools/proof_dag.rs` (14) and others. The three added blocks, extracted and checked in
isolation with `rustfmt --check`, produce no diff (`RC=0`). No unrelated file was reformatted.

## 5. Emission attempts (verbatim)

### 5.1 The frozen release binary (before any rebuild)

```console
$ sha256sum target/release/emit_x86
51de3fcd03d0df69fa1fe56346038437d9f4422d3e24f071fd32a8b41364b9f7  target/release/emit_x86
$ stat -c '%y %s %n' target/release/emit_x86
2026-12-09 04:12:53.085632574 +0000 5669528 target/release/emit_x86
```

The digest is the one `research/sealed/frozen.json` pins. The frozen binary refuses exactly as
XCII.371 recorded:

```console
$ target/release/emit_x86 \
    --object .bench/goasm-upstream/go_addmulvvw1024_mc.o \
    --query research/specs/go-addmulvvw-statement-r2.txt \
    --theorem GO_ADDMULVVW1024_CORRECT \
    --task x86.go_addmulvvw1024.GO_ADDMULVVW1024_CORRECT \
    --mode answer --out .bench/xcii372/goaddmul/frozen.answer
ROUTE_REASON reason=deferred-op task=x86.go_addmulvvw1024.GO_ADDMULVVW1024_CORRECT
query does not start with a universal quantifier
RC=1
```

### 5.2 The debug build of this change

```console
$ tools/cap.sh 8G -- cargo build --offline --bin emit_x86
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 10.84s
cap.sh: group=1999191 rc=0 sampled_group_peak_rss_kb=1624676 max_process_vmhwm_kb=1712988
$ sha256sum target/debug/emit_x86
9d413b80dd83ed4617c52f74eacefd48c99ca0efda8dd2f8a5ab33d2a409b92c  target/debug/emit_x86
```

```console
$ target/debug/emit_x86 \
    --object .bench/goasm-upstream/go_addmulvvw1024_mc.o \
    --query research/specs/go-addmulvvw-statement-r2.txt \
    --theorem GO_ADDMULVVW1024_CORRECT \
    --task x86.go_addmulvvw1024.GO_ADDMULVVW1024_CORRECT \
    --mode answer --out .bench/xcii372/goaddmul/debug.answer
ROUTE_REASON reason=deferred-op task=x86.go_addmulvvw1024.GO_ADDMULVVW1024_CORRECT
ROUTE_REASON reason=whole-body-dialect binders=13 premises=13 definitions=2 ensures=2
REFUSED by representation: the whole-body specification parsed (13 binders, 4 typed, 13 premises, 2 state definitions, 2 `ensures x86` clauses), but its postcondition has no engine representation. `short_conclusion` = None; parse_conclusion: unrecognised postcondition equality shape on the subterm `bignum_from_memory (z,16) s' + 2 EXP (64 * 16) * val (read (memory :> bytes64 (word_add stk (word 32))) s') = Z + X * yv`. The multiply-accumulate form (`VarArith::Madd`) is parsed only from `bignum_from_memory (z,k) s = lowdigits (a * b + c) k`; the engine has no representation for a carry-conservation equation and no route consumes one. No candidate emitted.
RC=1
```

### 5.3 The release build of this change

```console
$ tools/cap.sh 8G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 18.31s
cap.sh: group=1999791 rc=0 sampled_group_peak_rss_kb=2043752 max_process_vmhwm_kb=2186508
$ sha256sum target/release/emit_x86
1f21c6d6871d63f32b5b4c05710954e45d849d0129a73457d0a5cb5346ce79a6  target/release/emit_x86
```

The rebuilt release binary gives the same refusal as §5.2:

```console
$ target/release/emit_x86 \
    --object .bench/goasm-upstream/go_addmulvvw1024_mc.o \
    --query research/specs/go-addmulvvw-statement-r2.txt \
    --theorem GO_ADDMULVVW1024_CORRECT \
    --task x86.go_addmulvvw1024.GO_ADDMULVVW1024_CORRECT \
    --mode answer --out .bench/xcii372/goaddmul/release-current.answer
ROUTE_REASON reason=deferred-op task=x86.go_addmulvvw1024.GO_ADDMULVVW1024_CORRECT
ROUTE_REASON reason=whole-body-dialect binders=13 premises=13 definitions=2 ensures=2
REFUSED by representation: the whole-body specification parsed (13 binders, 4 typed, 13 premises, 2 state definitions, 2 `ensures x86` clauses), but its postcondition has no engine representation. `short_conclusion` = None; parse_conclusion: unrecognised postcondition equality shape on the subterm `bignum_from_memory (z,16) s' + 2 EXP (64 * 16) * val (read (memory :> bytes64 (word_add stk (word 32))) s') = Z + X * yv`. The multiply-accumulate form (`VarArith::Madd`) is parsed only from `bignum_from_memory (z,k) s = lowdigits (a * b + c) k`; the engine has no representation for a carry-conservation equation and no route consumes one. No candidate emitted.
RC=1
```

No candidate was produced; `.bench/xcii372/goaddmul/` contains no answer file. No HOL process
was started.

## 6. The exact remaining refusal

`parse_conclusion` (`src/tools/emit.rs:1832`) returns, at line 1847,
`unrecognised postcondition equality shape` on the subterm

```text
bignum_from_memory (z,16) s' + 2 EXP (64 * 16) * val (read (memory :> bytes64 (word_add stk (word 32))) s') = Z + X * yv
```

`short_conclusion` (`src/tools/emit.rs:6655`) returns `None` on the same text. This is a
representation gap (§2.1), not a matcher that a small extension could satisfy: the nearest
form, `VarArith::Madd`, is a `lowdigits` application with a `val` limb count, while this is a
weighted equation with a returned high word and a fixed numeral limb count. Adding a
`Conclusion` variant would also require a route, branch selection and an ABI mapping (§2.1
items 2–3). That is a design decision, so it is reported rather than guessed.

## 7. Freeze status

The engine bytes have changed: `target/release/emit_x86` is now
`1f21c6d6…` (was the frozen `51de3fcd…`). `research/sealed/frozen.json` still pins
`51de3fcd…` and `87daeb60…`, so the descriptor **no longer authenticates the release
binaries** and the recorded freeze is stale. This change is a `src/**` edit made after the
freeze stamp; the freeze must be re-minted (by the XCII.370 procedure, under a recorded
decision) before T11.64.5 can run. The r2 statement, the object and every sealed/axis-A
artefact are unchanged by this task.

## 8. What this does and does not establish

- Establishes: the emitter can read the whole-body dialect as a general form; the r2
  statement parses into the representation field by field without any change to the
  statement; a missing predicate definition is refused rather than guessed; and the exact
  remaining representation gap is named.
- Does not establish: any proof about `GO_ADDMULVVW1024_CORRECT`, any candidate, any
  closure, any axiom mask. Go is not one of the 898 benchmark targets and no published count
  changes.
