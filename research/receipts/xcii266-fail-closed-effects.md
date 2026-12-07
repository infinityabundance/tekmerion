# XCII.266 (T11.50) — typed instruction-effect semantics, fail-closed

**Branch:** `staging` · **HEAD before work:** `5e48a94`
**Scope:** `src/tools/derive.rs` (typed effects; `written_registers` wrapper),
`src/tools/emit.rs` (`first_write` only), `tests/xcii260_write_set.rs`
(updated to the `Result` interface), `tests/xcii266_fail_closed_effects.rs`
(new), this receipt. No commit, no push. `arith_derive`, sealed artifacts, HOL
sources, the prelude, coverage, freeze, kernels and the madd answer are
untouched.

## 1. The defect

XCII.260 introduced `written_registers(step, arch) -> Vec<String>`. It fixed the
operand-position guess, but it left four problems (review `bb642eb` §3):

1. an unknown mnemonic returned an **empty** vector, indistinguishable from a
   proven absence of effects;
2. `pop %rbx` writes RBX **and** RSP, but only RSP was recorded;
3. the architecture was inferred from register spelling at the call site;
4. register aliases (`wN`/`xN`, 32/16/8-bit x86 names), partial-register writes,
   and load/store base writeback were untreated.

## 2. The interface

```rust
pub struct InstructionEffects {
    pub registers: Vec<String>,   // general registers written (canonical names)
    pub writes_flags: bool,
    pub writes_memory: bool,
    pub control_flow: bool,       // branch/call/ret
}

pub enum UnsupportedSemantics { Mnemonic(String) }

pub fn instruction_effects(
    step: &Step,
    arch: &str,
) -> Result<InstructionEffects, UnsupportedSemantics>;

pub fn written_registers(
    step: &Step,
    arch: &str,
) -> Result<Vec<String>, UnsupportedSemantics>; // thin wrapper: registers only
```

`arch` is an explicit argument. `instruction_effects` normalises `x86`,
`x86_64`, `x86-64` to `x86`; every other spelling is treated as `arm`. The
architecture is not inferred from operand spelling anywhere inside the helper.

`UnsupportedSemantics` implements `Display` and `std::error::Error`; its message
is `unknown semantics: <mnemonic>`.

## 3. Register canonicalisation

| Architecture | Rule |
| --- | --- |
| AArch64 | `xN` -> `xN`; `wN` -> `xN` (partial write named full-width); `sp`/`wsp` -> `sp`; `xzr`/`wzr` -> no register; `x31`/`w31` -> no register |
| x86-64 | `rax`/`eax`/`ax`/`al`/`ah` -> `rax`; likewise RBX, RCX, RDX, RSI, RDI, RBP, RSP; `r8`..`r15` and `r8d`/`r8w`/`r8b` -> `r8`..`r15` |
| both | memory operands and immediates -> no register |

Names are lower-case. `InstructionEffects::default()` is the proven empty effect;
an unmodelled mnemonic is `Err`, never `Ok(default())`.

## 4. Per-class rules

### AArch64

| Mnemonic class | `registers` | `writes_flags` | `writes_memory` | `control_flow` |
| --- | --- | --- | --- | --- |
| `add` `adc` `sub` `sbc` `neg` `ngc` | operand 0 | no | no | no |
| `adds` `adcs` `subs` `sbcs` `negs` `ngcs` | operand 0 | yes | no | no |
| `and` `orr` `eor` `bic` `mvn` | operand 0 | no | no | no |
| `ands` `orrs` `eors` `bics` `mvns` | operand 0 | yes | no | no |
| `mov` `movz` `movk` `movn` | operand 0 | no | no | no |
| `lsl` `lsr` `asr` `ror` `shl` | operand 0 | no | no | no |
| `mul` `madd` `msub` `mneg` `smulh` `umulh` `umull` `smull` `umlal` `smlal` `mla` `mls` | operand 0 | no | no | no |
| `csel` `csinc` `csinv` `csneg` `cinc` `cinv` `cneg` `cset` `csetm` | operand 0 | no | no | no |
| `adr` `adrp` `bfi` `bfxil` `ubfx` `sbfx` `extr` `rbit` `rev` `rev16` `rev32` `clz` `cls` | operand 0 | no | no | no |
| `cmp` `cmn` `tst` `ccmp` `ccmn` | — | yes | no | no |
| `ldr` `ldur` `ldrb` `ldrh` `ldrsb` `ldrsh` `ldrsw` `ldar` `ldaxr` | operand 0, **plus base on writeback** | no | no | no |
| `ldp` `ldnp` `ldpsw` | operands 0, 1, **plus base on writeback** | no | no | no |
| `str` `stur` `strb` `strh` `stlr` | **base on writeback** (data registers are not written) | no | yes | no |
| `stp` `stnp` | **base on writeback** | no | yes | no |
| `b` `br` `ret` `cbz` `cbnz` `tbz` `tbnz` `b.<cond>` | — | no | no | yes |
| `bl` `blr` | `x30` | no | no | yes |
| `nop` `hint` `dmb` `dsb` `isb` `yield` `wfe` `wfi` `sev` | — | no | no | no |

Writeback is `[xN], #imm` / `[xN], xM` (post-index: any operand after the memory
operand) or `[xN, #imm]!` (pre-index). **`stp` writeback is modelled**: the data
operands are not registers written, the base is. Any AArch64 mnemonic not in
the table is `Err(UnsupportedSemantics::Mnemonic(..))`.

### x86-64 (Intel destination-first; AT&T destination-last)

| Mnemonic class | `registers` | `writes_flags` | `writes_memory` | `control_flow` |
| --- | --- | --- | --- | --- |
| `add` `adc` `sub` `sbb` `and` `or` `xor` `adcx` `adox` | destination | yes | if destination is memory | no |
| `cmp` `test` | — | yes | no | no |
| `mov` `movzx` `movsx` `movsxd` `movabs*` | destination | no | if destination is memory | no |
| `lea` | destination | no | no | no |
| `neg` `inc` `dec` | destination | yes | if destination is memory | no |
| `not` | destination | no | if destination is memory | no |
| `shl` `shr` `sar` `sal` `rol` `ror` `rcl` `rcr` | destination | yes | if destination is memory | no |
| `mul` `div` `idiv` | `rax`, `rdx` | yes | no | no |
| one-operand `imul` | `rax`, `rdx` | yes | no | no |
| two/three-operand `imul` | destination | yes | if destination is memory | no |
| `mulx` | its two named destinations | no | no | no |
| `btr` `btc` `bts` | destination | yes | if destination is memory | no |
| `bt` `stc` `clc` `cmc` | — | yes | no | no |
| `cmov*` `set*` | destination | no | if destination is memory | no |
| `push` | `rsp` | no | yes | no |
| `pop` | destination **and** `rsp` | no | yes | no |
| `call` `ret` | `rsp` | no | yes | yes |
| `jmp` `j<cc>` | — | no | no | yes |
| `cdq` `cqo` `cwd` | `rdx` | no | no | no |
| `cdqe` `cwde` `cbw` | `rax` | no | no | no |
| `syscall` | `rcx`, `r11` | no | no | yes |
| `nop` `endbr64` `endbr32` `hlt` `ud2` `pause` `lfence` `sfence` `mfence` | — | no | no | no |

AT&T width suffixes (`addq`, `movl`, `mulq`, `retq`, ...) are stripped by the
existing `canonical_mnemonic`; unknown stems are not reinterpreted. Any x86
mnemonic not in the table is `Err(UnsupportedSemantics::Mnemonic(..))`.

## 5. Fail-closed policy in `first_write`

`inner_padown_close_checked` has no architecture parameter, so the architecture
is derived **once** at the top from the decoded register spelling (the existing
`decoded_arch(steps)`), then passed explicitly to every `instruction_effects`
call. `first_write` now takes `(token, arch)` and returns
`Result<usize, EmitError>`:

```rust
for abs in body_start..body.inner.1 {
    let Some(step) = steps.get(abs.saturating_sub(1)) else { continue };
    match derive::instruction_effects(step, arch) {
        Ok(effects) => {
            if effects.registers.iter().any(|r| r.eq_ignore_ascii_case(token)) {
                return Ok(abs - body_start + 1);
            }
        }
        Err(derive::UnsupportedSemantics::Mnemonic(mnemonic)) => {
            return Err(EmitError::Other(format!("unknown semantics: {mnemonic}")));
        }
    }
}
Ok(body_len + 1)
```

An unmodelled instruction encountered **before** the token's proven first write
means the write set is unknown, so emission is refused. Once the first write is
proven, the scan returns, so later steps are ignored — they cannot change the
answer. The empty-set case is unreachable for an unknown mnemonic: that is an
`EmitError`, not `body_len + 1`.

### Why madd does not change

Every mnemonic in the `arm.bignum_madd` body is modelled: `cbz`, `mov`, `ldr`,
`adds`, `adcs`, `adc`, `add`, `cmp`, `csel`, `subs`, `b.ls`, `lsl`, `sub`,
`mul`, `umulh`, `b.ne`, `str`, `b.lo`, `ret`. No step yields `Err`, so the
fail-closed branch is never taken. The only write-set expansions relative to
XCII.260 are the writeback base (`ldr x11, [x14], #8` now also names `x14`) and
the x86 stack rules; none of those registers is an accumulator token (`x6`,
`x7`, `x8`), and the first writes of those three tokens are the same `mov` /
`adds` / `adcs` / `adc` steps as before. The decoded word order is therefore
unchanged, and the emitted tactic is byte-identical.

## 6. Tests

`tests/xcii260_write_set.rs` (11 tests) was updated to the `Result` interface
(`.expect("mnemonic is modelled")`). Its assertions are not weakened; the
`popq %rbx` case was corrected to the new typed truth `["rbx", "rsp"]`.

`tests/xcii266_fail_closed_effects.rs` (14 tests) covers:

* unknown mnemonic -> `Err(Mnemonic("frobnicate"))`; `written_registers` too;
* a known no-effect instruction (`nop`) -> empty `Ok` effect;
* x86 `pop %rbx` -> `rbx`, `rsp`; `push %rax` -> `rsp`; `ret` -> `rsp`;
* x86 conditional branch -> `control_flow`, no registers;
* ARM `ldr x0, [x1], #8` -> `x0`, `x1`; `ldr x0, [x1, #8]!` -> `x0`, `x1`;
* ARM `stp x0, x1, [x2], #16` -> memory, register `x2` (writeback modelled);
* ARM plain `str` -> memory only; `ldp x8, x9, [x1]` -> `x8`, `x9`;
* ARM `w3` -> `x3`; x86 `eax` -> `rax`;
* ARM `cmp` -> flags only; `adds` -> destination and flags.

## 7. Acceptance — actual output

### 7.1 Resources

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          43          54           0          26          81
Swap:            125          57          68
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  140G  89% /mnt/1tb_kingston
```

Available memory is above `3 × 12G`; disk is above 3 GB. All heavy commands ran
through `tools/cap.sh 12G`, one at a time.

### 7.2 Byte-identical madd

```
$ tools/cap.sh 12G -- cargo build --offline --bin emit
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.72s
cap.sh: group=1980591 rc=0 sampled_group_peak_rss_kb=24588 max_process_vmhwm_kb=24588

$ TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/x245e.tactic
wrote /tmp/x245e.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470313

$ sha256sum /tmp/x245e.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/x245e.tactic
$ wc -c /tmp/x245e.tactic
470313 /tmp/x245e.tactic
```

Matches the required `9b72b5a0…` and 470313 bytes exactly.

### 7.3 Six anchors

`emit` and `emit_x86` rebuilt after the last edit, then the six anchor tasks
were re-emitted in `--mode answer`:

```
$ sha256sum /tmp/a_arm_add.txt /tmp/a_arm_sub.txt /tmp/a_x86_add.txt \
            /tmp/a_x86_sub.txt /tmp/a_x86_addw.txt /tmp/a_x86_subw.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  /tmp/a_arm_add.txt   (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  /tmp/a_arm_sub.txt   (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  /tmp/a_x86_add.txt   (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  /tmp/a_x86_sub.txt   (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  /tmp/a_x86_addw.txt  (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  /tmp/a_x86_subw.txt  (377206 B)
```

All six match the recorded anchors (`fec6d538…`, `74f29f03…`, `04a6a56e…`,
`674d3ed9…`, `9e5fe2d5…`, `035e1634…`) and byte counts.

### 7.4 Required suites

```
$ tools/cap.sh 12G -- cargo test --offline --test xcii260_write_set \
    --test xcii266_fail_closed_effects --test tools_emit --test xcii245_zero_trip
     Running tests/tools_emit.rs (target/debug/deps/tools_emit-44a3c087a55bd137)
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s
     Running tests/xcii245_zero_trip.rs (target/debug/deps/xcii245_zero_trip-d302b390ad71346e)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/xcii260_write_set.rs (target/debug/deps/xcii260_write_set-eac05c02603e24d8)
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/xcii266_fail_closed_effects.rs (target/debug/deps/xcii266_fail_closed_effects-87a7d90793c9f01a)
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=1938735 rc=0 sampled_group_peak_rss_kb=3140348 max_process_vmhwm_kb=1475580
```

### 7.5 Full suite

```
$ tools/cap.sh 12G -- cargo test --offline
FAILED lines: 0
nonzero-failed lines: 0
result lines: 177
cap.sh: group=1941328 rc=0 sampled_group_peak_rss_kb=9744996 max_process_vmhwm_kb=866484
```

Every one of the 177 `test result:` lines reports `0 failed`; `rc=0`.

### 7.6 Clippy

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.43s
cap.sh: group=1935222 rc=0 sampled_group_peak_rss_kb=2064876 max_process_vmhwm_kb=733148
```

Clean (`rc=0`, no warnings).

### 7.7 Diff

```
$ git --no-pager diff --stat
 src/tools/derive.rs        | 505 ++++++++++++++++++++++++++++++++++++++++++++++++++---------------
 src/tools/emit.rs          |  59 ++++----
 tests/xcii260_write_set.rs |   9 +-
 3 files changed, 428 insertions(+), 145 deletions(-)
```

Plus the new `tests/xcii266_fail_closed_effects.rs` (129 lines) and this receipt.
`src/tools/emit.rs` was spliced textually; the diff is confined to the
`first_write` block (`emit.rs` was not reformatted).

## 8. What was not touched

The madd answer, six anchors, coverage, freeze, `arith_derive`, sealed
artifacts, HOL sources, the prelude, `.bench/` and kernel files are unchanged.
No commit and no push were made. No network was used.
