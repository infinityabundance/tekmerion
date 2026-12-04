# XCII.52 — Bit/limb scan family: power-of-two write closed; six scan shapes obstruied

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `221256a`.
  `git --no-pager log --oneline -1` at start:
  `221256a (HEAD -> staging, origin/staging) XCII.51: verify optsub/optneg accepts, land ledger at 221, replay`.
  Tree clean.
- **Resources:** `free -g` before the work: total 125, **available 71 GB**
  (≥ 3× the 12 G cap); `/mnt/1tb_kingston` 195 G free. Every build, clippy,
  test and evaluator run went through `tools/cap.sh 12G --`; one evaluation at
  a time, one task per directory under `.bench/xcii52/wd_<TASK>/`.
- **Result (honest):** **2 of 18 accepted** — the `pow2` write shape, both
  architectures, judge `OK`. The remaining **16 tasks are evaluated and refused
  with a concrete, plan-derived obstruction** (§6); no answer is emitted for
  them, so nothing is handed to the evaluator. No `CHEAT_TAC` in any applied
  body, no `*_CORE_CORRECT` premise, no `new_axiom`, no `ASSUME`, statements
  unchanged, no benchmark/setup/evaluator/object edit.
- **Provenance (flagged):** both accepted answers measure **`lcs_coverage` ≥
  0.88** (`0.969780`, `0.971429`); they are therefore **`mixed`, not
  structural**. The proofs are synthesised from the decoded plan (registers,
  offsets and simulation lengths are recovered, not copied) but their arithmetic
  re-derives the same `bigdigit`/`DIV`/`MOD` steps the upstream proof uses, so
  the ordered-token overlap stays high. The orchestrator labels the ledger from
  the measurement; this receipt does **not** claim them structural.

## 1. What was implemented

`src/tools/emit.rs` gains a structural classifier and one close for the scan
family. The classifier (`parse_scan_family`, called first in `short_conclusion`)
parses nine postcondition shapes into typed `Conclusion` variants, selected by
the postcondition text, never by task id or routine name:

| shape | `Conclusion` variant | postcondition |
|---|---|---|
| `bitsize` | `BignumScan{form:Bitsize}` | `C_RETURN s = word(bitsize n)` |
| `digitsize` | `BignumScan{form:Digitsize}` | `C_RETURN s = word((bitsize n + 63) DIV 64)` |
| `clz` | `BignumScan{form:Clz}` | `C_RETURN s = word(64 * val k - bitsize n)` |
| `cld` | `BignumScan{form:Cld}` | `C_RETURN s = word((64 * val k - bitsize n) DIV 64)` |
| `ctz` | `BignumScan{form:Ctz}` | `C_RETURN s = if n = 0 then word(64*val k) else word(index 2 n)` |
| `ctd` | `BignumScan{form:Ctd}` | `C_RETURN s = if n = 0 then k else word(index 2 n DIV 64)` |
| `normalize` | `BignumNormalize` | `bignum_from_memory(z,val k) = 2 EXP (64*val k - bitsize n) * n` |
| `pow2` | `BignumPow2` | `bignum_from_memory(z,val k) = lowdigits (2 EXP (val n)) (val k)` |
| `bitfield` | `BignumBitfield` | `C_RETURN s = word((a DIV (2 EXP val n)) MOD (2 EXP val l))` |

`op_of` admits the nine operation tokens so the builds reach the structural
classifier rather than the id-keyed arithmetic gate.

The `pow2` close (`pow2_tactic`) is the one registered structural close. It
derives every register from the decoded plan: the destination/count argument
registers from `C_ARGUMENTS`, the counter from `LoopPlan.counter`, and the
three limb-select registers (`div_reg = n DIV 64`, `power_reg = 2 EXP (n MOD
64)`, `store_reg`) from the recovered `IndexSelect` (`bound`, `loaded`,
`result`). The head/test offsets and the init/body/back/exit simulation lengths
come from `LoopPlan` step indices. No routine name, family or constant is read.

## 2. The scan invariant actually emitted (ARM `pow2`, verbatim)

```
ENSURES_WHILE_UP_TAC `k:num` `pc + 0x14` `pc + 0x24`
`\dv s. read X0 s = word k /\
read X1 s = z /\
read X2 s = word(n DIV 64) /\
read X3 s = word(2 EXP (n MOD 64)) /\
read X4 s = word dv /\
bignum_from_memory(z,dv) s = lowdigits (2 EXP n) dv` THEN
```

Recovered plans (verbatim `ROUTE_REASON`):

```
reason=pow2-close direction=up counter=X4 dest=X1 div=X2 power=X3 store=X5 head=0x14 test=0x24 preamble=5 body=4 back=2 exit=2 zero_steps=1
reason=pow2-close direction=up counter=RCX dest=RSI div=RDX power=RAX store=R8 head=0x17 test=0x28 preamble=7 body=5 back=2 exit=2 zero_steps=2
```

The x86 plan recovers `div=RDX`, `power=RAX`, `store=R8` — exactly the
registers the (reference) upstream proof uses — from the `cmove`-conditioned
select alone.

## 3. Per-task evaluation (verbatim)

Driver: `.bench/xcii52/eval_one.sh <task> <arm|x86>`; logs
`.bench/xcii52/log_<task>.txt`. Combine then run, both under `tools/cap.sh`.

| task | `PROFILE` | judge | answer SHA-256 | body / lcs | `lcs_coverage` |
|---|---|---|---|---:|---:|
| `arm.bignum_pow2.BIGNUM_POW2_CORRECT` | `PROFILE arm.bignum_pow2.BIGNUM_POW2_CORRECT 0.656 OK` | `OK` | `506a076d2a9c77e4351d4dae895ecbd5fe344f59f3660c79791d60ea339278be` | 364 / 353 | **0.969780** (mixed) |
| `x86.bignum_pow2.BIGNUM_POW2_CORRECT` | `PROFILE x86.bignum_pow2.BIGNUM_POW2_CORRECT 0.868 OK` | `OK` | `e1dfd87ae46c5b3229fc2cd5f0b8d0bf485a9a07537684e7be9241927714f060` | 385 / 374 | **0.971429** (mixed) |

Verbatim `cap.sh` summary lines (combine then run):

```
arm combine: cap.sh: group=2874626 rc=0 sampled_group_peak_rss_kb=240632 max_process_vmhwm_kb=183060
arm run:     cap.sh: group=2874765 rc=0 sampled_group_peak_rss_kb=924304 max_process_vmhwm_kb=813392
x86 combine: cap.sh: group=2876132 rc=0 sampled_group_peak_rss_kb=314684 max_process_vmhwm_kb=183312
x86 run:     cap.sh: group=2876278 rc=0 sampled_group_peak_rss_kb=881304 max_process_vmhwm_kb=864940
```

Anti-cheat in the applied body (from the final `(fun g ->`), both answers:

```
CHEAT_TAC 0   CSAT_ 0   _CORE_CORRECT 0   new_axiom 0
```

(whole-file `CHEAT_TAC` is the single inert preamble comment, as in every prior
receipt.)

## 4. Token coverage

Measured with the `src/tools/provenance.rs` algorithm (`.bench/xcii42/prov.py`):

```
arm.bignum_pow2  body=364 lcs=353 coverage=0.969780
x86.bignum_pow2  body=385 lcs=374 coverage=0.971429
```

Range **0.9698–0.9714**. Both are **≥ 0.88 (mixed)** and are flagged as such;
neither is claimed structural, and neither reaches the 0.99 `ported` bound.

## 5. Non-regression (221 accepted rows)

`tools/cap.sh --timeout 1800 12G -- python3 .bench/xcii39/nonregress.py`:

```
accepted_rows=221
audit_entries_matching_rows=221
missing_from_audit=0 []
emitted_and_compared=221
MATCH=217
MISMATCH=4
EMIT_FAILED=0
```

The four mismatches are exactly `arm.bignum_{add,double,neg,sub}_p25519`; each
emitted SHA-256 equals its `answer_sha256_previous` in
`research/receipts/xcii25-dependency-closed-replay.json`:

```
add_p25519    990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1
double_p25519 e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b
neg_p25519    b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae
sub_p25519    0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430
```

All 217 other rows match byte-for-byte.

## 6. Obstruction per remaining target (verbatim, plan-derived)

The emitter classifies each of the remaining 16 into a typed shape, decodes its
loop and prints the recovered plan, then refuses **before emitting an answer**
(no evaluator run exists because there is no answer). Verbatim tails
(`emit --mode answer`):

| task | decoded plan | obstruction |
|---|---|---|
| `arm.bignum_bitsize` | up `X5` head=0x10 test=0x24 memory=(X1,X5) | needs the two-register top-limb witness + `WORD_CLZ_BITSIZE` |
| `arm.bignum_clz` | up `X5` head=0x10 test=0x24 memory=(X1,X5) | same |
| `x86.bignum_bitsize` | up `R8` head=0x12 select=(RAX,RCX,R8) | same |
| `x86.bignum_clz` | up `R8` head=0x12 select=(RAX,RCX,R8) | same |
| `arm.bignum_digitsize` | up `X4` head=0xc test=0x1c | needs the `highdigits`-zero boundary induction |
| `arm.bignum_cld` | up `X4` head=0xc test=0x1c | same |
| `x86.bignum_digitsize` | up `RDX` head=0xb test=0x19 | same |
| `x86.bignum_cld` | up `RDX` head=0xb test=0x19 | same |
| `arm.bignum_ctz` | down `X0` head=0xc test=0x20 | needs the `lowdigits`-zero trailing-limb induction |
| `arm.bignum_ctd` | down `X0` head=0x8 test=0x18 | same |
| `x86.bignum_ctz` | down `RDI` head=0x13 test=0x26 | same |
| `x86.bignum_ctd` | down `RDI` head=0xe test=0x1d | same |
| `arm.bignum_normalize` | up `X7` head=0x68 tail=0x88 pre=3 memory-load+store | three-phase: find-top + cross-limb shift + `64*k-bitsize` return |
| `x86.bignum_normalize` | up `R8` head=0x64 tail=0x7c pre=3 memory-load+store | same |
| `arm.bignum_bitfield` | up `X6` head=0x18 tail=0x30 | bounded scan + index split `n DIV 64` + bit mask `n MOD 64` |
| `x86.bignum_bitfield` | up `R9` head=0x1b tail=0x30 | same |

**Why not closed.** The six size/count scans carry, across a `CSEL`/`cmove` on
`limb <> 0`, a witness register (the index of the top/bottom nonzero limb, and
for `bitsize`/`clz` also that limb's value) and prove a boundary predicate
`bigdigit n i <> 0` with `highdigits`/`lowdigits` zero above/below it. A
structural (non-ported) close must derive that induction and the CLZ/`index`
arithmetic; the plan recovers the counter, the walked region and (on x86) a
select, but the close that emits the witness induction is not written. These
are recorded as precise negative results rather than forced ports. `normalize`
and `bitfield` additionally need a multi-phase sequence/cross-limb shift and a
bounded digit-pair select respectively.

## 7. Gates

```
tools/cap.sh --timeout 2400 12G -- cargo test --offline
  rc=0 (all suites ok)

tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile …; rc=0

tests/ix89/structure_routing_contract.sh --tasks .bench/ix89/gen/xcii1c.tasks \
  --logs .bench/ix89/gen --shape-src src/tools/shape.rs --binary target/debug/emit
  ROUTE_CONTRACT_OK  (exit 0)
```

The Rust guard `structure_dispatch` passed inside `cargo test`. No
`research/axis-a/` file was touched; the classifier branches on the parsed
postcondition and the decoded plan, never on id/routine/family/constant.

## 8. Files and commits

- Changed: `src/tools/emit.rs` — `ScanForm`, the four `Conclusion` variants and
  their `modulus`/`kind` arms, `parse_scan_family`, the `BignumPow2` close
  (`pow2_tactic`) and its dispatch, the nine `op_of` tokens, and specific
  obstruction strings for the remaining shapes.
- Not changed: benchmark/setup/evaluator, `research/axis-a/**`, `Cargo.*`,
  objects, retrieved problems. `.bench/xcii52/**` is git-ignored; no `.o` and
  nothing under `.bench/` committed.
- Commit on `staging`: this cycle's commit (see `git log`).

## 9. Reproduction

```
free -g
tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86
bash .bench/xcii52/eval_one.sh arm.bignum_pow2.BIGNUM_POW2_CORRECT arm
bash .bench/xcii52/eval_one.sh x86.bignum_pow2.BIGNUM_POW2_CORRECT x86
python3 .bench/xcii42/prov.py .bench/xcii52/wd_<TASK>/<TASK>/answer.txt .bench/s2n-bignum/<arch>/proofs/<routine>.ml
tools/cap.sh --timeout 1800 12G -- python3 .bench/xcii39/nonregress.py
tools/cap.sh --timeout 2400 12G -- cargo test --offline
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
```

To reproduce the refusals, run the emitter on any of the 16 tasks in §6; each
prints its `ROUTE_REASON reason=short-loop-unregistered …` plan line and the
obstruction, and exits non-zero without writing an answer.
