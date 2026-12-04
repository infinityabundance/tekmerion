# XCII.91 — definition-tracking dependency slice (T10.2.1, T10.2.2; T10.2.3 assessed)

**Task.** The review's objection to `src/tools/derive.rs::arith_chain_form`: the backward
slice from the destination store is register-only. It does not follow carry-flag definitions,
memory dependencies/aliasing, control-flow joins/path predicates, register-width aliases, or
unsupported instructions that overwrite a needed value. The canonical failing case was

```
adcs x3, x3, x4
ldr  x3, [x5]
str  x3, [x2]
```

whose stored value comes from the load, not from `adcs`.

**Outcome.** The slice now walks *definitions*, not just written registers. Loads and
unmodelled writes terminate a value; a read-only carry consumer follows its flag definition;
a narrower write terminates; a conditional-branch join whose fallthrough defines a needed
value is refused as ambiguous. The six required tests fail on the committed slice and pass
after the change. The two anchor emissions are byte-identical.

---

## 1. Environment and memory

`free -g` before the runs (recorded, as required):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          18           6           0          99         106
Swap:            125           0         125
```

Cap used: `12G` (available 106 G ≥ 3 × cap). Disk: 187 G available on the project volume
(≥ 3 GB required). Every build/test/clippy/emit command below ran through
`tools/cap.sh`; no proof was rebuilt; no network.

```
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  187G  86% /mnt/1tb_kingston
```

---

## 2. The six tests: failing on the committed slice, passing after

All eight tests live in `src/tools/derive.rs`, module
`tools::derive::dependency_slice_tests`, next to `carry_encoding_tests`. The six required
tests were first run against the committed implementation (`git show HEAD:src/tools/derive.rs`)
unchanged; the assertions below are the actual panic texts.

Command (before fix):

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 12G -- \
    cargo test --offline --lib tools::derive::before_fix_tests
```

Result: `0 passed; 6 failed`.

| # | Test | Failing assertion text on the committed slice | After fix |
|---|------|-----------------------------------------------|-----------|
| 1 | `a_store_of_a_loaded_value_is_not_attributed_to_an_earlier_add` | `assertion left == right failed: the stored value comes from the load, not from adcs: Some(Add)` (`left: Some(Add)`, `right: None`) | `None`, `ChainIssue::MemoryDefinition` |
| 2 | `a_flag_only_consumer_is_followed` | `assertion left == right failed: an adc with no earlier flag definition is not attributed: Some(Add)` (`left: Some(Add)`, `right: None`) | ungrounded `None` (`UngroundedFlag`); `subs` producer `None` (`ConflictingForms`); `adds` producer `Some(Add)` |
| 3 | `an_aliased_store_and_load_breaks_the_chain` | `assertion left == right failed: a reload through the destination pointer breaks the register slice: Some(Add)` (`left: Some(Add)`, `right: None`) | `None`, `ChainIssue::AliasedMemory` |
| 4 | `a_join_where_one_arm_writes_the_destination_is_ambiguous` | `assertion left == right failed: one arm overwrites the stored value and the other does not: Some(Add)` (`left: Some(Add)`, `right: None`) | `None`, `ChainIssue::AmbiguousPath` |
| 5 | `a_narrower_write_terminates_the_chain` | `assertion left == right failed: a 32-bit write does not define the 64-bit stored value: Some(Add)` (`left: Some(Add)`, `right: None`) | `None`, `ChainIssue::WidthMismatch` |
| 6 | `an_unsupported_write_to_a_needed_register_terminates_the_chain` | `assertion left == right failed: an unmodelled write to the stored register cuts the slice: Some(Add)` (`left: Some(Add)`, `right: None`) | `None`, `ChainIssue::UnsupportedDefinition` |

Two additional guards were added after the fix. Neither changes a required case; both protect
against over-termination:

- `a_load_feeding_the_add_does_not_break_the_chain` — the real bignum-add shape
  `ldr x3,[x0]; ldr x4,[x5]; adcs x3,x3,x4; str x3,[x2]` must still be `Some(Add)`.
- `an_x86_narrower_write_terminates_the_chain` — `adc rax,[rcx]; mov eax,[rdx]; mov [rsi],rax`
  is `None` (`WidthMismatch`).

After the fix:

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 12G -- \
    cargo test --offline --lib tools::derive::dependency_slice_tests
running 8 tests
test tools::derive::dependency_slice_tests::a_join_where_one_arm_writes_the_destination_is_ambiguous ... ok
test tools::derive::dependency_slice_tests::a_flag_only_consumer_is_followed ... ok
test tools::derive::dependency_slice_tests::a_load_feeding_the_add_does_not_break_the_chain ... ok
test tools::derive::dependency_slice_tests::a_narrower_write_terminates_the_chain ... ok
test tools::derive::dependency_slice_tests::a_store_of_a_loaded_value_is_not_attributed_to_an_earlier_add ... ok
test tools::derive::dependency_slice_tests::an_unsupported_write_to_a_needed_register_terminates_the_chain ... ok
test tools::derive::dependency_slice_tests::an_aliased_store_and_load_breaks_the_chain ... ok
test tools::derive::dependency_slice_tests::an_x86_narrower_write_terminates_the_chain ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 397 filtered out
cap.sh: group=105779 rc=0 sampled_group_peak_rss_kb=1238888 max_process_vmhwm_kb=1267120
```

---

## 3. Diff rationale

Only `src/tools/derive.rs` changed on the code path (plus `TODO.md`, `CHANGELOG.md`, this
receipt). `src/tools/emit.rs` was not touched; the public `arith_chain_form` signature is
unchanged.

The slice is now over **definitions**:

- `canonical_register` maps `x3`/`w3` (and x86 `rax`/`eax`/`ax`/`al`) to one architectural
  register and the width of the spelling. `needed` is `BTreeMap<register, required width>`.
- `step_definitions` returns what each step defines:
  - a modelled add/sub with a GPR destination → `DefinitionKind::Arithmetic(form)`;
  - a load (`ldr*`/`ldp*` on ARM; `mov`/`movzx`/`movsx`/`movsxd` from memory on x86) →
    `DefinitionKind::Load { base }`;
  - a store, branch, compare/test, or no-GPR write → nothing;
  - any other destination-first instruction → `DefinitionKind::Unsupported` from operand 0.
- Walking backwards, the first definition of a needed value is authoritative:
  - arithmetic: classify `Form`, then require its sources (read-own keeps the register
    live); a read-carry/no-write-carry form (`adc`/`sbc`/`ngc`) must find a preceding flag
    writer, and a *value* add/sub producer contributes its form (`adds` → Add, `subs` → Sub);
    read-and-write carry forms (`adcs`/`sbcs`, every x86 arithmetic form) self-ground across
    the loop back-edge;
  - load: remove the value from `needed` and record `MemoryDefinition`, or `AliasedMemory`
    when the load's base is the destination pointer itself;
  - unsupported: remove the value and record `UnsupportedDefinition`;
  - width: an arithmetic definition must match the required width exactly; a load/write must
    cover at least it. Otherwise remove the value and record `WidthMismatch`.
- A conditional branch before the anchor store whose fallthrough block `(branch, target)`
  defines a register the store needs is refused as `AmbiguousPath` before the slice runs.
- `ChainDiagnosis { form, issue }` exposes the reason; `arith_chain_form` is
  `arith_chain_diagnosis(..).form`, so existing callers and refusals are preserved.

No second mnemonic table was added for arithmetic classification: the form still comes from
`default_semantics`/`x86_semantics`. The operand-0 rule is a *definition* rule (both ISAs are
destination-first), with stores, branches, compares/tests and non-register first operands
excluded; it does not decide add vs sub.

The existing refusals in `a_form_that_disagrees_with_its_carry_chain_is_refused` and
`an_unrelated_carry_chain_does_not_set_the_sign` still pass (25/25 `backend_tests`).

---

## 4. Non-regression

### 4.1 Full test suite

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- cargo test --offline
...
running 405 tests
test result: ok. 405 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
...
test accepted_count_matches_the_verdict_csvs ... ok
...
test result: ... 0 failed   (every test binary; 91 `test result: ok` lines)
cap.sh: group=107964 rc=0 sampled_group_peak_rss_kb=2885588 max_process_vmhwm_kb=1461264
```

The ledger test asserts exactly **249** `official_accepted` rows and passed. No test failed.

### 4.2 Anchor emissions

`emit` rebuilt, then both tasks re-emitted with the evaluator protocol used in XCII.89:

```
$ sha256sum .../arm.bignum_add.BIGNUM_ADD_CORRECT/answer.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  .../answer.txt   (376129 B)

$ sha256sum .../arm.bignum_sub.BIGNUM_SUB_CORRECT/answer.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  .../answer.txt   (376644 B)
```

Both match the expected SHAs (`fec6d538…` add, `74f29f03…` sub). No accepted emission changed.

### 4.3 Clippy

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.22s
cap.sh: group=116867 rc=0 sampled_group_peak_rss_kb=1991328 max_process_vmhwm_kb=807308
```

---

## 5. T10.2.3 — machine-state SSA: assessed, left open

**Not implemented.** The API boundary does permit it without touching `emit.rs` (a versioned
graph could sit behind `arith_chain_form`/`arith_chain_diagnosis`), but a correct SSA over
registers, flags and memory is a CFG/phi/memory-versioning engine, not a patch. A half-built
version would be a fake, and would be untestable against the frozen emissions within this
task's budget. `T10.2.3` remains open.

### 5.1 What the slice now handles, and what it still cannot represent

1. **Carry-flag definitions.**
   - Handled: a read-carry/write-carry form self-grounds across the loop back-edge (the real
     bignum loops use `adcs`/`sbcs`); a read-only carry consumer (`adc`/`sbc`/`ngc`) is
     followed to the nearest earlier flag writer, and a value add/sub producer contributes
     its form.
   - Not handled: multi-iteration loop-carried flag phis as first-class values; flags other
     than carry; `adox`'s OF chain (modelled only as a flag reader by the existing table);
     flag definitions through a branch; OS/flag merges.
2. **Memory dependencies and aliasing.**
   - Handled: a load terminates the value; an exact-base reload through the destination base
     is named `AliasedMemory`.
   - Not handled: store→load forwarding (memory SSA), offset/index aliasing, multiple memory
     versions, and range overlap. A legitimate chain that goes through memory is refused
     rather than resolved.
3. **Control-flow joins and path predicates.**
   - Handled: one forward conditional branch before the anchor store whose fallthrough block
     defines a needed value is refused as ambiguous.
   - Not handled: computed joins/phis, branches whose target leaves the linear slice,
     multiple or nested branches, backward branches before the store, and predicates over the
     carry/flag that select the value. The check is a conservative refusal, not a join.
4. **Register-width aliases.**
   - Handled: ARM `x`/`w` and x86 64/32/16/8 canonicalisation; a definition narrower than the
     required value terminates (`WidthMismatch`); an exact-width arithmetic definition is
     required.
   - Not handled: sub-register merges, ARM `W` zero-extension modelled as a real value,
     high-byte x86 aliasing (treated conservatively as a partial `rax`), flag registers,
     FP/SIMD.
5. **Unsupported instructions.**
   - Handled: structural operand-0 definitions for destination-first data-processing
     instructions; stores, branches, compares/tests and non-register first operands are
     excluded.
   - Not handled: implicit destinations (`mul`/`div`/`cpuid`/`lods`/`stos`/`stxr` status,
     `mrs`), and instructions whose first operand is a read rather than a write.
6. **Adversarial tests.** Handled for the six named dimensions plus the two guards above.

### 5.2 Concrete design and migration order

The structural fix is one versioned graph:

- **Values:** `Reg(base, version)`, `Flag(bit, version)` (at least CF, with OF tracked
  separately for `adox`), `Mem(region, version)` where a region is a base+index expression,
  not a register name.
- **CFG:** successors from decoded branch targets and fallthrough; loop headers become phi
  nodes for loop-carried registers and flags.
- **Translation:** each `Step` becomes def/use over versions using the existing
  `InstructionSemantics` (`form`, `dest`, `sources`, `reads_carry`, `writes_carry`); a load
  adds a `Mem` use and a `Reg` def, a store adds a `Mem` def unless the slices alias.
- **Slice:** reachability in the def-use graph from the store's value; the arithmetic form is
  read from the add/sub nodes that actually reach the store on *every* path.
- **Predicates:** gate phis by path conditions where the arms disagree; refuse when the value
  is not defined on all paths to the store.

Migration order:

1. Build the CFG and register SSA inside `derive.rs` behind `arith_chain_diagnosis`, and run
   it in **shadow mode** against the current slice on the frozen 249 accepted tasks and the
   eight tests here. Require agreement before any switch.
2. Add flag versions (CF first, then OF) and re-check shadow agreement.
3. Add memory versions with a conservative alias relation; only then allow a chain to pass
   through a store/reload.
4. Switch `arith_chain_form` to the SSA answer and retire the linear slice. No `emit.rs`
   change is needed at any step because the public API stays the same.

The blocker for doing this now is not the API boundary; it is that steps 1–3 need a
shadow-mode corpus comparison that this task did not have budget for. The honest state is:
the six dimensions are now handled conservatively (no false attribution), three of them
(2, 3, 5) by refusal rather than resolution; full machine-state SSA is still the structural
fix and remains open.

---

## 6. Scope of change

- `src/tools/derive.rs`: definition-tracking slice, `ChainIssue`/`ChainDiagnosis`,
  `arith_chain_diagnosis`, eight tests.
- `research/receipts/xcii91-dependency-slice.md`: this receipt.
- `TODO.md`: `T10.2.1` and `T10.2.2` marked done; `T10.2.3` left open with the measured
  statement.
- `CHANGELOG.md` `[Unreleased]`: one entry.
- No `src/tools/emit.rs` change, no ledger/aggregate change, no evaluator/setup/object
  change, no `.bench/**` content committed, no `.o` commit, no tags.
