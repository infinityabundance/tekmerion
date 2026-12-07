# XCII.260 (T11.44.8.2) — the typed write set for first-write detection

**Branch:** `staging` · **HEAD before work:** `33e0264`
**Scope:** `src/tools/derive.rs` (new helper), `src/tools/emit.rs`
(`first_write` only), `tests/xcii260_write_set.rs` (new), this receipt.
No commit, no push. `arith_derive`, sealed artifacts, HOL sources, the prelude,
coverage, freeze, kernels and the madd answer are untouched.

## The defect

`inner_padown_close_checked` decides whether a body step writes an accumulator
word by comparing `step.operands.first()` to the token. That assumes the
destination is operand 0, which is the AArch64 shape. It is wrong for:

* x86 AT&T, where the destination is usually the **last** operand;
* two-destination loads (`ldp`/`ldnp`);
* implicit writes (`mul`/`div` → `rdx:rax`, `push`/`pop` → `rsp`);
* stores, which write memory and no general register.

## The helper

`src/tools/derive.rs` now exposes `pub fn written_registers(step: &Step, arch:
&str) -> Vec<String>`. It is built on the existing typed representation:

* add/sub/flag-only forms take their destination from
  `InstructionSemantics::dest` (the x86 AT&T index is the last operand);
* every other instruction is classified by the complete lifter's typed
  `StateEffectKind` via `arith_derive::state_effects`;
* the implicit writes the effect does not name are added explicitly.

```rust
pub fn written_registers(step: &Step, arch: &str) -> Vec<String> {
    let arch = if matches!(arch, "x86" | "x86_64" | "x86-64") {
        "x86"
    } else {
        "arm"
    };
    let mnemonic = canonical_mnemonic(&step.mnemonic, arch);
    let semantics = if arch == "x86" { x86_semantics() } else { default_semantics() };
    let info = semantics.get(mnemonic.as_str()).copied().unwrap_or(NO_SEMANTICS);

    // Add/sub forms already encode the destination index.
    if info.form.is_some() {
        let Some(dest) = info.dest else {
            return Vec::new(); // flag-only compare (cmp/cmn)
        };
        let index = if arch == "x86" && is_att_syntax(step) {
            step.operands.len().checked_sub(1)
        } else {
            Some(dest)
        };
        return index
            .and_then(|i| step.operands.get(i))
            .and_then(|operand| general_register_name(operand))
            .into_iter()
            .collect();
    }

    if let Some(writes) = implicit_writes(step, &mnemonic, arch) {
        return writes;
    }

    // Everything else is classified by the typed effect; AT&T operands are
    // reversed into the Intel order the classifier assumes.
    let mut normalized = step.clone();
    normalized.mnemonic = mnemonic;
    if arch == "x86" && is_att_syntax(step) {
        normalized.operands.reverse();
    }
    let arch = if arch == "x86" { Arch::X86 } else { Arch::Arm };
    match crate::tools::arith_derive::state_effects(arch, std::slice::from_ref(&normalized)) {
        Ok(effects) => effects
            .first()
            .map(|effect| match &effect.kind {
                StateEffectKind::Load { destinations } => destinations.clone(),
                StateEffectKind::Move { destination, .. } if !destination.is_empty() => {
                    vec![destination.clone()]
                }
                _ => Vec::new(),
            })
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}
```

Supporting, arch-aware, deterministic rules:

| Mnemonic class | Rule |
| --- | --- |
| add/sub form (`add(s)`, `adc(s)`, `sub(s)`, `sbc(s)`, `neg(s)`, `ngc(s)`, x86 `add`/`adc`/`sub`/`sbb`/`neg`/`adcx`/`adox`) | `InstructionSemantics::dest` (ARM 0; x86 AT&T last) |
| flag-only `cmp`/`cmn` (dest `None`), `tst` (typed `FlagWrite`) | none |
| AArch64 `ldr`/`ldur`/`ldp`/`ldnp`/`mov` | typed `Load { destinations }` / `Move { destination }` (`ldp`/`ldnp` give both) |
| ARM `str`/`stp` etc. | typed `Store` → empty (memory, not a register) |
| x86 one-operand `mul`/`imul`, `div`/`idiv` | `rax`, `rdx` |
| x86 `mulx` | its two named destinations |
| x86 `push`/`pop`/`call`/`ret` | `rsp` |
| AT&T width suffix (`addq`, `mulq`, `movq`, …) | stripped to the canonical mnemonic by `canonical_mnemonic` (unknown stems are not reinterpreted) |

## Integration in `first_write`

Inside `inner_padown_close_checked`, the architecture is inferred once from the
decoded register spelling (`xN`/`wN` → arm, r-named GPRs → x86, table-driven),
and the predicate becomes:

```rust
let first_write = |token: &str| -> usize {
    (body_start..body.inner.1)
        .find(|&abs| {
            steps
                .get(abs.saturating_sub(1))
                .map(|step| {
                    derive::written_registers(step, arch)
                        .iter()
                        .any(|register| register.eq_ignore_ascii_case(token))
                })
                .unwrap_or(false)
        })
        .map(|abs| abs - body_start + 1)
        .unwrap_or(body_len + 1)
};
```

The return convention is unchanged (1-based within the inner body; `body_len+1`
if never written).

## Tests

`tests/xcii260_write_set.rs` (11 tests) constructs `Step`s directly:

* ARM `adds x19, x19, x21` → `x19`; `ldr x8, [x1, x9, lsl #3]` → `x8`;
  `ldp x8, x9, [x1]` → `x8`, `x9`; `str x6, [x1, x9, lsl #3]` → none;
  `cmp`/`cmn`/`tst x11, x2` → none.
* x86 AT&T `addq %r13, %r14` → `r14` (not `r13`); `addq %r13, (%rsi)` → none;
  `mulq %rcx` → `rax`, `rdx`; `movq %r14, %r13` → `r13`;
  `movq (%rsi), %r13` → `r13`; `pushq`/`popq %rbx` → `rsp`.

Verbatim tail of the targeted suite (`cargo test --test xcii260_write_set
--test xcii259_semantic_ordering --test xcii245_zero_trip --test
xcii251_madd_fence --test tools_emit`):

```text
     Running tests/xcii260_write_set.rs (target/debug/deps/xcii260_write_set-eac05c02603e24d8)

running 11 tests
test arm_adds_writes_the_destination_operand ... ok
test arm_flag_only_operations_write_no_general_register ... ok
test arm_load_writes_its_destination ... ok
test arm_pair_load_writes_both_destinations ... ok
test arm_store_writes_no_general_register ... ok
test x86_att_add_writes_the_last_operand_not_the_first ... ok
test x86_att_load_mov_writes_the_register_destination ... ok
test x86_att_memory_read_modify_write_writes_no_register ... ok
test x86_att_mov_writes_the_last_operand ... ok
test x86_implicit_mul_writes_rax_and_rdx ... ok
test x86_stack_operations_write_rsp ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

The other selected suites in the same run:
`tools_emit` 15 passed, `xcii245_zero_trip` 5 passed,
`xcii251_madd_fence` 3 passed, `xcii259_semantic_ordering` 3 passed, all
`0 failed`.

## Acceptance — actual output

### Byte-identical madd

```text
$ tools/cap.sh 12G -- cargo build --offline --bin emit
Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.57s
cap.sh: group=1542084 rc=0 sampled_group_peak_rss_kb=1366912 max_process_vmhwm_kb=1509760

$ TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/x245c.tactic
...
wrote /tmp/x245c.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470313

$ sha256sum /tmp/x245c.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/x245c.tactic

$ wc -c /tmp/x245c.tactic
470313 /tmp/x245c.tactic
```

Matches the required `9b72b5a0…` and 470313 bytes exactly.

### Full suite — 0 FAILED

`tools/cap.sh 12G -- cargo test --offline` returned `rc=0`; no line contains
`FAILED`, and every `test result:` line reads `0 failed`. Representative tails:

```text
running 453 tests
...
test result: ok. 453 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s

running 9 tests
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s

cap.sh: group=1584213 rc=0 sampled_group_peak_rss_kb=530016 max_process_vmhwm_kb=511676
```

### Clippy

```text
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 13.92s
cap.sh: group=1582778 rc=0 sampled_group_peak_rss_kb=2120848 max_process_vmhwm_kb=808496
```

Clean (`rc=0`, no warnings).

### Diff

```text
$ git --no-pager diff --stat
 src/tools/derive.rs | 212 ++++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/tools/emit.rs   |  31 ++++++++++-
 2 files changed, 241 insertions(+), 2 deletions(-)
```

Plus the new `tests/xcii260_write_set.rs` and this receipt.
