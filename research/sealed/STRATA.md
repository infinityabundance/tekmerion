# Sealed pilot difficulty strata — pre-registration (XCII.227 / T11.43.3)

**Pre-registered: 2026-12-06, before the first sealed run.**

> **The expected outcomes below are predictions, not claims.** They say what the
> pilot is expected to do on each frozen target, committed before the run so that
> a 0/12 or a mixed result is interpretable. A different observed outcome is a
> result to report, not a reason to edit this file.

- Manifest: `research/sealed/targets.json`
- **Manifest SHA-256: `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`**
- Classifier: `tools/classify_sealed_targets.py`
- Machine-readable record: `research/sealed/strata.json`
- Target set: **unchanged** (12 frozen targets: 6 ARM + 6 x86, 11 distinct ops).

## 1. Contamination rule and attestation

In this local clone the machine code is embedded in the upstream proof `.ml`
files, so **opening one of those files counts as taint**. Classification
therefore uses the object code only:

- The classifier runs `llvm-objdump -d --no-show-raw-insn <object>` on the `.o`
  file named in the manifest. GNU `objdump` on this host cannot decode the
  AArch64 objects (`file format elf64-little` → `can't disassemble for
  architecture UNKNOWN`), so `llvm-objdump` is used for both architectures.
- The upstream `.ml` proof/spec paths and digests are copied from the manifest
  for identity only. **No `.ml` file was opened, parsed or read** in producing
  this record.
- Object bytes were SHA-256 hashed and checked against the manifest before
  disassembly; a mismatch is a hard error.
- The target set was not changed, and no target-specific hand tuning was applied.

The `attestation` field in `strata.json` records `object_code_only: true`,
`upstream_proofs_opened: false`, and `upstream_spec_content_read: false`.

## 2. How the features are derived

Every feature comes from the disassembly; nothing is inferred from the proof
text or the routine name.

| feature | rule |
|---|---|
| `instruction_count` | decoded instructions in the object (all functions) |
| `backward_branch_count` | branch instructions whose static target ≤ the branch address (a candidate loop) |
| `nested_loop_count` | candidate loops whose `[target, branch]` range is strictly inside another candidate loop |
| `max_loop_nesting_depth` | maximum number of loops containing a given loop |
| `calls` | `bl` / `blr` (ARM); `call` / `callq` (x86) |
| `shape` | `call_heavy` if calls ≥ 2; else `nested_loop` if nesting ≥ 1; else `multiple_loops` if loops ≥ 2; else `single_loop` if loops = 1; else `straight_line` |
| `large` | `instruction_count ≥ 100` |
| `loop_bound_register_parameter` | `yes` if a loop compares against a register that is not written in that loop (or the back-edge tests a register counter stepped by an immediate); `no` if only immediate compares; `unknown` if the disassembly does not decide; `not_applicable` if there is no loop |
| `parameter_length_heuristic` | whether a bound register traces to an ABI argument register at entry (directly, or through a short `mov`/`add`/`sub`/`csel`/self-update chain). It does **not** claim which argument is the length. |

The precise `shape`/stratum decision order is recorded in the `decision_rules`
object of `strata.json`.

## 3. The four strata and their pre-registered outcomes

| stratum | name | criterion | expected outcome |
|---|---|---|---|
| `S1` | straight-line / small | `shape = straight_line` and not `large` | `Close` |
| `S2` | single loop | `shape = single_loop` and not `large` | `Residual` |
| `S3` | nested loop / large | `shape ∈ {nested_loop, multiple_loops}` or `large` | `Residual` |
| `S4` | call-heavy | `calls ≥ 2` | `Refuse` |

Outcome vocabulary, aligned with `PROTOCOL.md` §5:

- **`Close`** — the capture closes (protocol `proved`).
- **`Residual`** — the engine produces obligations but leaves residual subgoals
  (protocol `refused`, as the `madd` development instance does at 5 subgoals).
- **`Refuse`** — the engine declines before producing obligations
  (`Obstruction` / `Unsupported` / `BudgetExhausted`).

`S2` and `S3` are pre-registered as `Residual`, not `Close`: the conservative
prediction is that loop obligations remain open, and a `Close` on one of them is
a positive surprise. `S4` is `Refuse` because multiple callees require
composition the sealed path does not support.

**No target is in `S1`.** Every frozen target has at least one candidate loop or
is at/above the large threshold, so this pilot does not contain a straight-line
small routine. Consequently the pre-registration predicts **zero `Close`
outcomes**. A 0/12 result is therefore the expected baseline, not evidence that
the engine is broken; a `Close` anywhere is the informative event.

## 4. Per-target classification

| task | arch | op | shape | instr | loops | nested | calls | bound reg? | stratum | expected |
|---|---|---|---|---|---|---|---|---|---|---|
| `arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT` | arm | `amontredc` | nested_loop | 77 | 5 | 1 | 0 | yes | **S3** | `Residual` |
| `arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT` | arm | `cdiv` | single_loop | 47 | 1 | 0 | 0 | yes | **S2** | `Residual` |
| `arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT` | arm | `divmod10` | single_loop | 19 | 1 | 0 | 0 | yes | **S2** | `Residual` |
| `arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT` | arm | `ksqr` | call_heavy | 541 | 0 | 0 | 3 | not_applicable | **S4** | `Refuse` |
| `arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT` | arm | `montifier` | nested_loop | 243 | 20 | 4 | 0 | yes | **S3** | `Residual` |
| `arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT` | arm | `muladd10` | single_loop | 16 | 1 | 0 | 0 | yes | **S2** | `Residual` |
| `x86.bignum_cdiv.BIGNUM_CDIV_CORRECT` | x86 | `cdiv` | multiple_loops | 178 | 2 | 0 | 0 | yes | **S3** | `Residual` |
| `x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT` | x86 | `cmnegadd` | multiple_loops | 48 | 2 | 0 | 0 | yes | **S3** | `Residual` |
| `x86.bignum_cmod.BIGNUM_CMOD_CORRECT` | x86 | `cmod` | single_loop | 107 | 1 | 0 | 0 | yes | **S3** | `Residual` |
| `x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT` | x86 | `kmul` | straight_line | 936 | 0 | 0 | 0 | not_applicable | **S3** | `Residual` |
| `x86.bignum_modexp.BIGNUM_MODEXP_CORRECT` | x86 | `modexp` | call_heavy | 524 | 28 | 6 | 8 | yes | **S4** | `Refuse` |
| `x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT` | x86 | `montredc` | nested_loop | 121 | 6 | 1 | 0 | yes | **S3** | `Residual` |

Stratum counts: **S1 = 0, S2 = 3, S3 = 7, S4 = 2.**

### 4.1 Rationale per target

- **`arm.bignum_amontredc`** (S3, `Residual`): 5 candidate loops with 1 nested;
  inner loop `[0xa4,0xd0]` lies inside outer `[0x80,0x104]`, so the nested
  invariant obligations are expected to remain as `Residual`.
- **`arm.bignum_cdiv_exact`** (S2, `Residual`): one candidate loop `[0x68,0xb4]`
  with a register bound (`x2`, plus `x0`); the loop invariant obligation remains
  open after a single-pass attempt, so `Residual` is pre-registered.
- **`arm.bignum_divmod10`** (S2, `Residual`): one candidate loop `[0x14,0x40]`
  with a register counter bound (`x0`); the loop obligation remains open, so
  `Residual` is pre-registered.
- **`arm.bignum_ksqr_16_32`** (S4, `Refuse`): 3 direct calls to
  `Lbignum_ksqr_16_32_local_sqr_8_16` require composing a callee summary; the
  sealed construction path has no composition rule for multiple callees, so
  `Refuse` is pre-registered.
- **`arm.bignum_montifier`** (S3, `Residual`): 20 candidate loops with 4 nested
  (for example `[0x30,0x48]` inside `[0x24,0x50]`); nested invariant obligations
  are expected to remain as `Residual`.
- **`arm.bignum_muladd10`** (S2, `Residual`): one candidate loop `[0x8,0x34]`
  with a register bound (`x0`); the loop obligation remains open, so `Residual`
  is pre-registered.
- **`x86.bignum_cdiv`** (S3, `Residual`): 2 disjoint loops (`[0xff,0x120]`,
  `[0x208,0x244]`) with no containment; each is a separate loop obligation, so
  `Residual` is pre-registered.
- **`x86.bignum_cmnegadd`** (S3, `Residual`): 2 disjoint loops (`[0x3b,0x5f]`,
  `[0x7e,0x88]`) with no containment; each is a separate loop obligation, so
  `Residual` is pre-registered.
- **`x86.bignum_cmod`** (S3, `Residual`): 107 instructions is at or above the
  100-instruction large threshold, with 1 loop; the obligation set is large, so
  `Residual` is pre-registered rather than a one-pass `Close`.
- **`x86.bignum_kmul_16_32`** (S3, `Residual`): 936 straight-line instructions
  (no backward branch), above the large threshold; the fully inlined Karatsuba
  body is a large obligation set, so `Residual` is pre-registered.
- **`x86.bignum_modexp`** (S4, `Refuse`): 8 direct calls to
  `Lbignum_modexp_local_amontifier`, `Lbignum_modexp_local_amontmul`,
  `Lbignum_modexp_local_demont` and `Lbignum_modexp_local_mux` require composing
  callee summaries; `Refuse` is pre-registered.
- **`x86.bignum_montredc`** (S3, `Residual`): 6 candidate loops with 1 nested
  (`[0xe2,0x104]` inside `[0xbe,0x131]`); the nested invariant obligations are
  expected to remain as `Residual`.

## 5. What this pre-registration does and does not say

It **does** fix, before any run, the structural stratum of each frozen target and
the outcome predicted for that stratum, so that the result cannot be reframed
after the fact.

It **does not**:

- claim that any target closes or fails;
- assert which argument register is the length parameter (the heuristic only says
  a bound traces to an argument register at entry);
- replace the selection record (`SELECTION.md`) or change the frozen target set;
- prove that no one has read the upstream proofs — sealing is a separate
  operator attestation (`PROTOCOL.md` §3).

## 6. Reproduction

```
python3 tools/classify_sealed_targets.py
python3 tools/classify_sealed_targets.py --out /tmp/x227-a.json
python3 tools/classify_sealed_targets.py --out /tmp/x227-b.json
cmp -s /tmp/x227-a.json /tmp/x227-b.json          # byte-identical
cmp -s /tmp/x227-a.json research/sealed/strata.json
sha256sum research/sealed/targets.json            # 4437f90f…
```

The classifier has no network access, does not build anything, and does not read
the upstream `.ml` files. Per-target disassembly commands and object digests are
recorded in `strata.json`.
