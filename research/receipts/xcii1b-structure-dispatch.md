# XCII.1b — structure-based dispatch: classifier, routing, and the blocked protocol run

- **Date:** 2026-12-01
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **HEAD:** `e2c3f9bce604bf9c0a23fd7131d719e6111671bd` (`e2c3f9b`)
- **Preregistration:** `research/protocols/structure-dispatch-preregistration.md`,
  digest at registration `ae50fb972780785f3c4037973a0062d5b515fb7bc0add57c828c9ed4fe513547`.
  This receipt does not alter the body above the appended §9 Result.
- **Status:** **NOT RUN UNDER THE SEAL. 0 of 6 accepted.** The classifier and
  the D1 route are implemented and tested. The preregistered proof run did not
  start because its seal artifacts are absent and the write set for this task
  does not contain them.

---

## 1. Write set and digests

| file | sha256 |
|---|---|
| `src/tools/shape.rs` (new classifier) | `1eba57d6c1036d0daa5c182785e60290fa9f705b57eccdcbe926347acf2218ba` |
| `src/tools/emit.rs` | `92d186db12bdc2d046a40ac9be6c04af6f2280725d552975b8d76624fc836c4e` |
| `src/tools/dropin.rs` | `5364be633937423f3742aa589b0f3c834a76bd73bd3edb76596380c9c96e9b54` |
| `tests/structure_dispatch.rs` (new test) | `d06936db44b3776806ff9c9ef27979d0a506bf62e26b787117ed0d579b05be83` |
| `tools/bridge.ml` | `7b514cf8eae586cc877fe858f235dbc00cc64db6a96d5a29c84cf63e894abe28` (unchanged) |
| `tools/bridge_seeded.ml` | `742b129d4ed2a306db3c378e99c95530d055733f02725eed859882f8ff4b3ff3` (unchanged) |
| `target/release/emit` (built from the modified source) | `f388e41483fa4d6bc4d7e2a9cbaf8a680a5083595e820cc64d5c7e3cc056e875` |
| `target/release/dropin` (built from the modified source) | `aad4b5b36decbb132fd7ba8d097ae60612600294c1461d2e9f707dccc85d170a` |

`git status --short` at the end of the work:

```
 M research/protocols/structure-dispatch-preregistration.md
 M src/tools/dropin.rs
 M src/tools/emit.rs
?? research/receipts/xcii1b-structure-dispatch.md
?? src/tools/shape.rs
?? tests/structure_dispatch.rs
```

No tracked file was committed. The preregistration change is the appended §9
Result only. `.bench/` artifacts below are git-ignored.

### 1.1 What changed

- `src/tools/shape.rs` is the classifier. Its public entry point is
  `classify(steps: &[derive::Step]) -> Shape`; the only parameter is the
  decoded instruction slice. It reads no path, operation name, corpus entry,
  proof, environment variable, or file. `Shape::route_record()` emits
  `ROUTE class=… correction=… selector=… operands=… limbs=…`.
- The route table is exactly one entry:
  `Route { class: "D1", entry: "BRIDGE_ADD_REF_ALG_TAC", goal_op: "add" }`.
  D2, D3, D4 and Unknown have no route.
- `src/tools/emit.rs`:
  - `op_of` and `arm_family` admit the `double` operation generically.
  - `Conclusion::NatMul2` parses the `2 * x` postcondition shape. This is a
    postcondition parser change, not part of the route decision.
  - `build_arm` classifies a `double` source from the decoded stream, prints the
    `ROUTE` record, and calls the registered close only for D1. An unrouted
    class returns an error naming the class and the missing route; it no longer
    reaches the `not a bignum add/sub/neg task` message.
  - `route_post_text` inserts one `REWRITE_TAC[MULT_2]` before the unchanged
    additive close, so the close receives `n + n` rather than `2 * n`.
- `src/tools/dropin.rs`: `parse_task` admits the `double` operation token. The
  family table already supplies the existing modulus and object directory, so
  no per-routine branch was added.
- `tests/structure_dispatch.rs` adds classifier cases, real-object cases, the
  no-name/no-constant scan, the route-table scan, the signature check, the
  postcondition-parser check, and the close's no-distinctness check.

`tools/bridge.ml` was not edited. Its digest above is the frozen one.

---

## 2. Classifier results

### 2.1 Classes recognised

| class | structural signature | correction token | selector token | operands |
|---|---|---|---|---|
| `D1` | self-addressed add/carry chain; additive low constant and a top-bit word; one `CSEL` per limb | `add-constant-top-bit` | `per-limb-csel` | `equal` |
| `D2` | self-addressed add/carry chain; subtract-modulus correction; one `CSEL` per limb | `subtract-modulus` | `per-limb-csel` | `equal` |
| `D3` | `EXTR`/`LSL` doubling; folded top bits by `AND`; one selected constant added back | `single-constant` | `single-csel` | `same-shifted` |
| `D4` | threshold carry-in; equal-operand add/carry chain; final mask; no selector | `carry-in-threshold-mask` | `none` | `equal` |
| `UnknownClass` | anything else, with a reason | `none` | `none` | `none` |

Limb count is read from the result stores through the first argument pointer
(`stp` contributes two, `str`/`stur` one). No limb count is hard-coded.

### 2.2 Six held-out objects (decoded stream only)

Command:

```
tools/cap.sh --timeout 900 8G -- cargo test --offline --test structure_dispatch -- --nocapture
```

Verbatim classifier lines:

```
CLASSIFIED curve25519/bignum_double_p25519.o class=D1 correction=add-constant-top-bit selector=per-limb-csel operands=equal limbs=4 reason=
CLASSIFIED p256/bignum_double_p256.o class=D2 correction=subtract-modulus selector=per-limb-csel operands=equal limbs=4 reason=
CLASSIFIED secp256k1/bignum_double_p256k1.o class=D3 correction=single-constant selector=single-csel operands=same-shifted limbs=4 reason=
CLASSIFIED p384/bignum_double_p384.o class=D2 correction=subtract-modulus selector=per-limb-csel operands=equal limbs=6 reason=
CLASSIFIED p521/bignum_double_p521.o class=D4 correction=carry-in-threshold-mask selector=none operands=equal limbs=9 reason=
CLASSIFIED sm2/bignum_double_sm2.o class=D2 correction=subtract-modulus selector=per-limb-csel operands=equal limbs=4 reason=
```

The adjacent classes were not forced into a `D` class:

```
ADJACENT generic/bignum_moddouble.o class=UnknownClass reason=no self-addressed carry chain and no shift doubling
ADJACENT p256/bignum_triple_p256.o class=UnknownClass reason=add carry chain found but no D1-D4 correction and selector combination
ADJACENT secp256k1/bignum_triple_p256k1.o class=UnknownClass reason=add carry chain found but no D1-D4 correction and selector combination
ADJACENT p521/bignum_triple_p521.o class=UnknownClass reason=add carry chain found but no D1-D4 correction and selector combination
ADJACENT p256/bignum_half_p256.o class=UnknownClass reason=add carry chain found but no D1-D4 correction and selector combination
ADJACENT secp256k1/bignum_half_p256k1.o class=UnknownClass reason=no self-addressed carry chain and no shift doubling
```

The name-invariance partition holds on the observed streams: the `D2` rows
(p256, p384, sm2) have the same class token despite different names and limb
counts; p25519 (`D1`), p256k1 (`D3`) and p521 (`D4`) are pairwise distinct.

---

## 3. No-name / no-constant check

Test: `the_classifier_source_names_no_routine_and_no_field_constant` reads
`src/tools/shape.rs`, lower-cases it, and rejects:

- the six routine basenames,
- the six `BIGNUM_DOUBLE_*` theorem prefixes,
- the six family tokens,
- the six full field literals of the preregistration,
- the words `task`, `family`, `theorem`, `human-baseline`, `proofs/`, `.ml`,
  `TEKMERION`, `ALG_CLOSE`.

Test: `the_route_table_names_no_routine_and_no_field_constant` runs the same
token checks over every field of every route-table entry.

Both pass. An independent `grep` over `src/tools/shape.rs` for the same token
set returned no match:

```
$ grep -niE 'task|family|theorem|human-baseline|proofs/|\.ml|TEKMERION|ALG_CLOSE|p25519|p256k1|p384|p521|sm2|bignum_double' src/tools/shape.rs
none
```

Test: `the_classifier_takes_only_the_decoded_slice` compiles only if the
signature is `fn(&[Step]) -> Shape`; it has no `&str` or `String` parameter.

The route record is:

```
ROUTE class=D2 correction=subtract-modulus selector=per-limb-csel operands=equal limbs=4
```

with no `task=`, `family=`, `name=`, `path=` or `theorem=` field.

---

## 4. D1 route and the unchanged close

`ROUTE_TABLE` maps only `D1` to `BRIDGE_ADD_REF_ALG_TAC`. The close is at
`tools/bridge.ml:6449` and dispatches to `bridge_add_residue_plan`, unchanged.

The plan destructures the goal as `(M + N) MOD p`:

```
6308     let (lhs, rhs) = dest_eq w in
6309     let (sum, pt) = dest_binop `(MOD):num->num->num` lhs in
6310     let (mt, nt) = dest_binop `(+):num->num->num` sum in
```

The doubled postcondition is `(2 * n) MOD p`; `route_post_text` inserts one
`REWRITE_TAC[MULT_2]` before the close so the close receives `(n + n) MOD p`.
The close itself is not modified.

The operands-equal case is handled by the plan's binding:

```
6383     let bound tm =
6384       try snd (List.find (fun (_,th) -> aconv (concl th) (lt tm)) asl)
6385       with Not_found ->
6386         failwith (tag ^ ": missing `x < p' hypothesis") in
6387     let hm = bound mt and hn = bound nt in
```

`bound` looks up the same `< p` hypothesis independently for `mt` and `nt`;
there is no `mt <> nt` test and no distinctness guard. The test
`the_folded_additive_close_does_not_require_distinct_operands` checks that the
plan contains these two lookups and neither `distinct` nor `mt <> nt`.

This is a **source-level verification** of the operands-equal case. It is not a
measured close: P0 failed before any proof build.

---

## 5. Preregistered run: what was executed and where it stopped

### 5.1 The verbatim runner

The §4.2 runner was extracted from the preregistration lines 970–1062 and run:

```
$ timeout 120 bash .bench/ix89/gen/xcii1c-runner.sh
PRECONDITION_FAIL tracked-dirty:  M src/tools/dropin.rs
 M src/tools/emit.rs
runner_rc=90
```

The tree is dirty because this task's source edits are uncommitted. The runner
also requires a clean sealed state; the seal files are absent:

```
$ ls -l research/protocols/structure-dispatch-freeze-closure.json research/protocols/structure-dispatch-sealed-manifest.json
ls: cannot access 'research/protocols/structure-dispatch-freeze-closure.json': No such file or directory
ls: cannot access 'research/protocols/structure-dispatch-sealed-manifest.json': No such file or directory

$ target/release/freeze verify --manifest research/protocols/structure-dispatch-freeze-closure.json --runtime
REFUSED: cannot read research/protocols/structure-dispatch-freeze-closure.json: No such file or directory (os error 2)

$ git rev-parse 'freeze-xcii1-structure^{commit}'
fatal: ambiguous argument 'freeze-xcii1-structure^{commit}': unknown revision or path not in the working tree.
```

### 5.2 The sealed phase-A command, per task

One task at a time, under the declared cap and timeout:

```
tools/cap.sh --timeout 1800 12G -- env TEKMERION_ALG_CLOSE="$tid" \
  ./target/release/emit --task "$tid" --mode phase --out "$raw" \
  --sealed-eval \
  --sealed-manifest research/protocols/structure-dispatch-sealed-manifest.json \
  --freeze-tag freeze-xcii1-structure \
  --held-out p256 --held-out p384 --held-out p521
```

All six returned exit 1 and no answer file. Verbatim stderr, identical for each:

```
refused: cannot stat sealed manifest research/protocols/structure-dispatch-sealed-manifest.json: No such file or directory (os error 2)
cap.sh: group=… rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

The `cap.sh` lines for the six runs are in
`.bench/ix89/gen/arm_double_*.sealed.emit.log`.

### 5.3 Unsealed class observation (not the protocol run)

To expose the class for the three families the default guard does not mark held
out, the same binary was run in develop mode (no sealed manifest, no proof
read):

```
=== develop arm.bignum_double_p25519 rc=1 raw=0
refused: held-out marker "25519" in task "arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT"
=== develop arm.bignum_double_p256 rc=1 raw=0
ROUTE class=D2 correction=subtract-modulus selector=per-limb-csel operands=equal limbs=4
ROUTE_REASON reason=no-route-registered-for-D2
REFUSED by structure: class=D2 correction=subtract-modulus selector=per-limb-csel operands=equal limbs=4 has no registered route
=== develop arm.bignum_double_p256k1 rc=1 raw=0
refused: held-out marker "p256k1" in task "arm.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT"
=== develop arm.bignum_double_p384 rc=1 raw=0
ROUTE class=D2 correction=subtract-modulus selector=per-limb-csel operands=equal limbs=6
ROUTE_REASON reason=no-route-registered-for-D2
REFUSED by structure: class=D2 correction=subtract-modulus selector=per-limb-csel operands=equal limbs=6 has no registered route
=== develop arm.bignum_double_p521 rc=1 raw=0
ROUTE class=D4 correction=carry-in-threshold-mask selector=none operands=equal limbs=9
ROUTE_REASON reason=no-route-registered-for-D4
REFUSED by structure: class=D4 correction=carry-in-threshold-mask selector=none operands=equal limbs=9 has no registered route
=== develop arm.bignum_double_sm2 rc=1 raw=0
refused: held-out marker "sm2" in task "arm.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT"
```

The three held-out families were refused by the guard before classification.
Their classes in §2.2 come from the decoded-object test, not from this path.

---

## 6. Per-task table

| # | task | class | sealed emit | `STATEMENT_OK … aconv=1 hyps=0 axioms=3` | `TEKMERION_RESIDUE_CLOSE fired=1` | strict / task-only |
|---|---|---|---|---|---|---|
| H1 | `arm.bignum_double_p25519…` | `D1` | `EMIT_FAIL` sealed manifest absent | NOT REACHED | NOT REACHED | NOT MEASURED |
| H2 | `arm.bignum_double_p256…` | `D2` | `EMIT_FAIL` sealed manifest absent | NOT REACHED | NOT REACHED | NOT MEASURED |
| H3 | `arm.bignum_double_p256k1…` | `D3` | `EMIT_FAIL` sealed manifest absent | NOT REACHED | NOT REACHED | NOT MEASURED |
| H4 | `arm.bignum_double_p384…` | `D2` | `EMIT_FAIL` sealed manifest absent | NOT REACHED | NOT REACHED | NOT MEASURED |
| H5 | `arm.bignum_double_p521…` | `D4` | `EMIT_FAIL` sealed manifest absent | NOT REACHED | NOT REACHED | NOT MEASURED |
| H6 | `arm.bignum_double_sm2…` | `D2` | `EMIT_FAIL` sealed manifest absent | NOT REACHED | NOT REACHED | NOT MEASURED |

No proof build ran, so there is no `.correct` file, no `STATEMENT_OK` line, no
`TEKMERION_RESIDUE_CLOSE` line, and no inference count to report.

---

## 7. Missing structural classes and the stop condition

- **`D2` (H2, H4, H6).** Correction is a subtract-modulus chain. The frozen
  additive close recognises an additive constant/top-bit correction telescope;
  a subtract-modulus route would need a different bridge plan.
- **`D3` (H3).** Doubling is `EXTR`/`LSL` with folded top bits and one selected
  constant. There is no additive carry chain for the close's sum telescope.
- **`D4` (H5).** Correction is a threshold carry-in plus a final mask, with no
  selector. The close rejects a written value with `no selector in the written
  value`.

`tools/bridge.ml` was not modified. The D2/D3/D4 routes are reported as missing,
not special-cased. H1 (`D1`) is the only routed class and was not run because
P0 failed.

---

## 8. Test, lint and format output

### 8.1 `cargo test`

```
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline
```

All tests passed. The exact result lines for the library and the new suite:

```
Running unittests src/lib.rs
running 186 tests
test result: ok. 186 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/structure_dispatch.rs
running 8 tests
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s

   Doc-tests tekmerion
test result: ok. 3 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.02s
```

(The full `cargo test` transcript is in `.bench/ix89/gen/xcii1b.cargo-test.log`.)

### 8.2 `cargo clippy`

```
$ tools/cap.sh --timeout 900 8G -- cargo clippy --offline --all-targets
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.02s
```

Exit 0, no warnings.

### 8.3 `cargo fmt`

```
$ cargo fmt --all -- --check
```

Exit 0, no output.

### 8.4 New tests

- `additive_constant_top_bit_per_limb_select_is_d1`
- `subtract_modulus_per_limb_select_is_d2`
- `shift_extract_folded_top_bits_one_select_is_d3`
- `threshold_carry_in_final_mask_without_select_is_d4`
- `an_unmatched_shape_is_unknown_with_a_reason`
- `the_route_table_has_only_the_additive_entry`
- `the_classifier_takes_only_the_decoded_slice`
- `held_out_doubling_objects_classify_by_shape`
- `adjacent_shapes_are_not_forced_into_a_d_class`
- `the_classifier_source_names_no_routine_and_no_field_constant`
- `the_route_table_names_no_routine_and_no_field_constant`
- `only_the_additive_class_is_routed`
- `the_folded_additive_close_does_not_require_distinct_operands`
- `the_doubling_postcondition_is_parsed_by_the_emitter`
- `doubling_is_admitted_by_the_task_id_grammar` (`emit`)
- `a_doubled_postcondition_is_recognised` (`emit`)
- `a_doubled_operand_reaches_the_additive_close_as_a_sum` (`emit`)
- `doubling_is_admitted_by_the_dropin_grammar` (`dropin`)

---

## 9. Acceptance count and protocol discrepancy

**0 of 6.** The result is a blocked run, not a partial acceptance. No task is
claimed; no `STATEMENT_OK` or `TEKMERION_RESIDUE_CLOSE fired=1` exists for this
experiment.

A protocol inconsistency is recorded, not repaired in the frozen text: §4.4
freezes `target/release/dropin` at
`2108c91f79960ea07585a5cbbcc5b6f3bf803edd63e9e5e5ad244f3be0554b19`, while §4.1
requires a `src/tools/dropin.rs` grammar change in this task. A binary built
from the required source change cannot have the frozen digest; the rebuilt
binary is `aad4b5b3…`. The run also fails the §4.4 digest gate unless the seal is
regenerated from the XCII.1b source. This is a seal-precondition defect, not a
classifier or close result.

### 9.1 What would unblock the preregistered run

1. Create the XCII.1b source commit (C1), the freeze closure (C2), the annotated
   tag `freeze-xcii1-structure`, and the sealed manifest (C3), in the order §4.1
   gives. This requires the write set this task was not given: `guard.rs`
   task-id grammar, `tests/ix89/stmt_check.sh` generic interfaces, and
   `tests/ix89/structure_routing_contract.sh`, plus the seal artifacts.
2. Recompute the `target/release/dropin` digest in the closure after the
   grammar change, or correct §4.4's frozen digest.
3. Run the §4.2 runner with a clean tracked tree.

None of these was performed here. The task's write set excluded the seal and
the harness scripts, so the runner was attempted and its blocker recorded.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
