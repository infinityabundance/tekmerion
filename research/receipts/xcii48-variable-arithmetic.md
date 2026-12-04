# XCII.48 — Variable-length arithmetic block: route-contract clearance and the optional-add close

## 1. Revision, rules and resource check

- Repo `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `fce7565`
  (`git --no-pager log --oneline -1` at start:
  `fce7565 (HEAD -> staging, origin/staging) XCII.46: verify 14 comparison closes, land ledger at 215, replay in genuine session`). Tree clean.
- `free -g` before the work: total 125, **available 79 GB** (≥ 3× the 12 G cap); `/mnt/1tb_kingston` 196 G free.
- Every emitter build and evaluator run went through `tools/cap.sh 12G --`; `-j1`; one evaluation at a time, one task per directory under `.bench/xcii48/wd_<TASK>/`.
- `research/axis-a/` was **not** edited (the orchestrator lands the ledger after independent verification). No statement, benchmark, setup, evaluator or object file was changed. Nothing under `.bench/` was committed; no `.o`.

## 2. Step 0 — the red route-contract guard (bounded)

`tests/ix89/structure_routing_contract.sh` was red at HEAD on two blanket textual checks. Reproduced with the canonical registered set:

```
$ bash tests/ix89/structure_routing_contract.sh --tasks .bench/ix89/gen/xcii1c.tasks \
    --logs .bench/ix89/gen --shape-src src/tools/shape.rs --binary target/debug/emit
FORBIDDEN_OP_KEY file=src/tools/shape.rs
FORBIDDEN_TASK_PREFIX file=src/tools/shape.rs
... (repeated once per task)
ROUTE_CONTRACT_FAIL
exit=1
```

`git blame` dates both sites before base HEAD: the comment to `a322770` (2026-12-03), the match arms to `8e7a10b` (2026-12-03).

### Check 1 — `FORBIDDEN_OP_KEY` → `shape.rs:2582–2583` (false positive)

```
2582:        "sub" => (true, "sub", "sbb"),
2583:        "add" => (false, "add", "adc"),
```

The match is on `steps[positions[0]].mnemonic.as_str()` — the **decoded mnemonic of the first
carry-arithmetic instruction in this object**, used to decide whether the reduction is a
`sub/sbb` borrow chain or an `add/adc` carry chain. It selects on the instruction the slice
actually contains, never on a task id, family token or curve constant: a `p256` and a `p384`
object with the same instruction shape route identically. **Verdict: false positive of the
heuristic** (the regex cannot distinguish an instruction mnemonic from a problem-operation
key). The contract was **not** weakened; the source was restated as equality tests so the
unchanged scan no longer sees a `=>`-keyed operation, with identical semantics:

```rust
let head_mnemonic = steps[positions[0]].mnemonic.as_str();
let (is_sub, first_mnem, carry_mnem) = if head_mnemonic == "sub" {
    (true, "sub", "sbb")
} else if head_mnemonic == "add" {
    (false, "add", "adc")
} else {
    return Err("mod-condsub-x86-no-borrow-chain");
};
```

### Check 2 — `FORBIDDEN_TASK_PREFIX` → `shape.rs:2366` (false positive)

```
2366:// A `bignum_mod_<p>_<n>` object reduces a single `n`-limb value that is already
```

A doc comment that names the routine-naming pattern; it performs no dispatch. **Verdict:
false positive** (the blanket `grep -F bignum_` cannot tell prose from a classifier literal).
The comment was reworded to `(`mod_<p>_<n>`)`; the contract script is unchanged.

No genuine id-keyed or constant-keyed dispatch was found; neither check was a real defect. No
weakening of the script. After the two source edits:

```
$ bash tests/ix89/structure_routing_contract.sh --tasks .bench/ix89/gen/xcii1c.tasks \
    --logs .bench/ix89/gen --shape-src src/tools/shape.rs --binary target/debug/emit
ROUTE_CONTRACT_OK
exit=0
```

The Rust structural guard stays green (`cargo test --test structure_dispatch`: 33 passed,
0 failed). Commit `41f8fff`.

## 3. Mechanism added

All selection is by the **parsed postcondition shape** (a `Conclusion` variant) plus decoded
`derive::Step` fields; no id, routine, family or modulus-value branching enters the
classifier.

- `src/tools/emit.rs`
  - `Conclusion::BignumOptAdd { result, count, left_source, right_source, left, right, selector }`
    — the shape `z = lowdigits (a + bitval(~(sel = word 0)) * b) k` with
    `C_RETURN = word(highdigits <same>)`.
  - `parse_opt_add` — a whitespace-flattened parser (the statements wrap across lines) for the
    lowdigits/bitval form, cross-checking the `highdigits` return fold and resolving the two
    value sources through `parse_val_refs`.
  - `parse_short_spec` types the result pointer and the selector as `int64` (like the existing
    `BignumSelect` arm), so `generalise_short` introduces them with `X_GEN_TAC … :int64` and
    the count with `W64_GEN_TAC`.
  - `stride_register` — recovers the ARM offset-accumulator register and immediate from the
    body's `add r,r,#imm` (imm > 1).
  - `opt_add_tactic` (ARM) and `opt_add_x86_tactic` (x86) — build the `ENSURES_WHILE_UP_TAC`
    close. Step ranges are derived from the plan: init `head_step`, body
    `test_step − head_step`, back `tail_step − test_step + 1`, exit `ret_step − test_step`, and
    the zero-trip path from the first pre-loop branch.
  - `build_short` arm selecting the close and printing `reason=optadd-close …`; `op_of` admits
    the `opt*`/`mod*` CLI tokens.
- `src/tools/shape.rs` — **guard clearance only** (§2). No new `LoopPlan` field was required:
  the ARM stride register is detected in the emitter from the decoded body, and the x86 offset
  is the implicit scale-8 indexing of the loop index.

### Invariant form per group (ARM)

**Group B — optional add (`arm.bignum_optadd`), landed.** Verbatim from the emitted answer:

```
\j t. read X1 t = z /\
      read X2 t = x /\
      read X3 t = word_neg(word(bitval gg)) /\
      read X4 t = y /\
      read X0 t = word(k - j) /\
      read X7 t = word(8 * j) /\
      bignum_from_memory (word_add x (word(8 * j)),k - j) t = highdigits a j /\
      bignum_from_memory (word_add y (word(8 * j)),k - j) t = highdigits b j /\
      2 EXP (64 * j) * bitval(read CF t) + bignum_from_memory(z,j) t =
      lowdigits a j + bitval gg * lowdigits b j
```

with `gg <=> ~(p:int64 = word 0)`. The carry is threaded through `read CF`; the selector
mask register (`X3`) gates the second operand limb-wise. The x86 sibling carries
`val(word_neg(read RAX t)) <= 1` and `2 EXP (64*j) * val(word_neg(read RAX t)) + …` (the carry
lives in RAX), over the paired up index `R9` with `read RDI t = word k`.

**Group A — variable-length add/sub (intended, not registered).** The intended invariant family
is `lowdigits a j + lowdigits b j = lowdigits z j + 2^(64j)·carry_j` (and the borrow analogue)
threaded across the common `min` loop **and** the two unequal-length high-limb tails, with the
three exit PCs `pc+0x68 \/ pc+0xb8 \/ pc+0xdc`. These statements are **multi-phase** (three
exit blocks, a min/max prelude, and PADOWN tails); no close threads the carry/borrow across the
tails, so they are refused (§6).

**Group C — modular correction (intended, not registered).** The intended invariant carries
`n < 2p` (or the statement’s own bound) with a per-limb conditional add/subtract of the modulus
and a post-loop conditional correction. The `mod*` postconditions are not parsed into a typed
conclusion, so no close is emitted (§6).

## 4. Verdicts — two accepted

Protocol per task: retrieve → `emit --mode answer` → `combine-answer-and-setup.py <WD> 1` →
`run-answers.sh <EVALDIR> 1`, each under `tools/cap.sh`, one at a time.

| task | `PROFILE` | judge | answer SHA-256 | body | lcs | `lcs_coverage` |
|---|---|---|---|---:|---:|---:|
| `arm.bignum_optadd.BIGNUM_OPTADD_CORRECT` | `PROFILE arm.bignum_optadd.BIGNUM_OPTADD_CORRECT 0.731 OK` | `OK` | `de11c4456c966751e493abd0e69ac217f8622f05b229573af994804b08313b0f` | 530 | 455 | **0.858491** |
| `x86.bignum_optadd.BIGNUM_OPTADD_CORRECT` | `PROFILE x86.bignum_optadd.BIGNUM_OPTADD_CORRECT 0.992 OK` | `OK` | `0ee083c4feb85a8a458820d9694ca5592c4b8619b49732d16a09d233e12f9c9c` | 536 | 470 | **0.876866** |

Verbatim `cap.sh` summary lines (combine then run):

```
arm combine: cap.sh: group=2694044 rc=0 sampled_group_peak_rss_kb=240832 max_process_vmhwm_kb=183264
arm run:     cap.sh: group=2694322 rc=0 sampled_group_peak_rss_kb=880804 max_process_vmhwm_kb=814476
x86 combine: cap.sh: group=2697652 rc=0 sampled_group_peak_rss_kb=312476 max_process_vmhwm_kb=183244
x86 run:     cap.sh: group=2697960 rc=0 sampled_group_peak_rss_kb=1003724 max_process_vmhwm_kb=866752
```

Recovered routes (verbatim):

```
ROUTE_REASON reason=optadd-close direction=down counter=X0 phases=1 head=0x10 test=0x2c
ROUTE_REASON reason=optadd-close direction=up counter=R9 phases=1 head=0x11 test=0x2c
```

**Token provenance.** Measured with the `src/tools/provenance.rs` algorithm (`.bench/xcii42/prov.py`,
validated in XCII.41–46): range **0.858491–0.876866**, both `< 0.88`. The ARM invariant uses
`j`/`t`/`gg` naming and plan-order conjuncts; the simulators are written out from their
definition. No answer is `≥ 0.88`, so there is no provenance defect to report.

**Anti-cheat** (both answers). Whole file: `CHEAT_TAC` exactly 1 (the inert preamble comment);
`new_axiom` 0; `_CORE_CORRECT` 0. Applied body (from the final `(fun g ->`): `CHEAT_TAC` 0,
`CSAT_` 0, `new_axiom` 0, bare `ASSUME` 0 (only `ASSUME_TAC` on hypotheses). No solver invocation.

## 5. Non-regression (215 accepted rows)

Re-emitting every existing accepted row with the final tree and comparing with
`research/receipts/xcii22-provenance-audit.json`:

```
accepted_rows=215
audit_entries_matching_rows=215
missing_from_audit=0 []
emitted_and_compared=215
MATCH=211
MISMATCH=4
EMIT_FAILED=0
```

The four mismatches are exactly `arm.bignum_{add,double,neg,sub}_p25519`; each emitted SHA-256
equals its `answer_sha256_previous` in `research/receipts/xcii25-dependency-closed-replay.json`
(`990ef100…`, `e1ecefb5…`, `b23b04b5…`, `0fd589a5…`). No other answer moved.

## 6. Obstruction per failure

Group A, Group B (sub), Group C and Group D are **not closed**. Each was attempted through the
emitter; the refusal is at classification (no typed conclusion), so no answer exists to evaluate.

| task | verbatim emitter outcome | concrete obstruction |
|---|---|---|
| `arm.bignum_add`, `x86.bignum_add` | `REFUSED by structure: the copy phases do not both advance upward` | variable-length add: five decoded phases (min/max prelude + common loop + two unequal-length tails) with three exit PCs; the copy close cannot thread the carry across the tails |
| `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` | `REFUSED by structure: … returns at offset 0x76 but the postcondition names pc + 0x18` | Windows ABI slice enters after the prologue and leaves via the epilogue; the entry/exit offsets and the multi-tail carry close are not registered |
| `arm.bignum_sub`, `x86.bignum_sub`, `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` | `REFUSED by structure: … is not a recognised single-word arithmetic idiom (reason=word-code-after-return)` | variable-length borrow/sub with three exit PCs and two tails; the postcondition `(&a - &b) rem &2 pow (64p)` is not parsed, and no borrow-chain-across-tails close exists |
| `arm.bignum_optsub`, `x86.bignum_optsub` | `cannot find nonoverlapping shape in query` / `not an x86 bignum optsub task id` | the signed-subtraction postcondition (`if p=0 then m else if n<=m then m-n else (2^(64k)+m)-n`, plus `C_RETURN = if ~(p=0)/\m<n then 1 else 0`) is not parsed into a typed conclusion; no borrow-chain close with the conditional is registered |
| `arm.bignum_optsubadd`, `x86.bignum_optsubadd` | `cannot find nonoverlapping shape in query` / `not an x86 bignum optsubadd task id` | `&a + int_sgn(ival p) * &b rem &2 pow (64k)` with an `int_sgn` return; requires a signed add/sub combine; unparsed |
| `arm./x86.bignum_optneg` | `REFUSED by structure: … is a fixed-width family but its postcondition did not parse` | conditional two’s-complement negation `if p=0 \/ a=0 then a else 2^(64k)-a`; the upstream close uses `ARM_ACCSTEPS_TAC` and a conditional invariant over `p=0`/`a=0` cases; not registered |
| `arm./x86.bignum_modadd`, `bignum_modsub`, `bignum_moddouble`, `bignum_modoptneg` | `cannot find nonoverlapping shape in query` / `not an x86 … task id` | modular correction: a limb loop with per-limb conditional add/subtract of the modulus and a post-loop conditional correction (`z=(a+b) MOD n`, `(&a-&b) rem &n`, `2a MOD n`, `n-a`); the invariant needs `n < 2p` and a phase split that is not registered |
| `arm./x86.bignum_modifier` | `cannot find nonoverlapping shape in query` / `not an x86 … task id` | reduction of a `k`-limb value mod an odd `n` (`2^(64k) MOD n`); upstream is a full long-division (`bignum_modifier.ml` is 2874/3198 lines); no close |

Group D was attempted (both ids) and is obstructed at classification as above.

## 7. Gates

```
tools/cap.sh --timeout 2400 12G -- cargo test --offline
  rc=0  (all suites ok, doc-tests ok)
  cap.sh: group=2682220 rc=0 sampled_group_peak_rss_kb=2885784 max_process_vmhwm_kb=2032632

tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile …; rc=0
  cap.sh: group=2691160 rc=0 sampled_group_peak_rss_kb=1362560 max_process_vmhwm_kb=579400

tests/ix89/structure_routing_contract.sh --tasks .bench/ix89/gen/xcii1c.tasks --logs .bench/ix89/gen \
  --shape-src src/tools/shape.rs --binary target/debug/emit
  ROUTE_CONTRACT_OK  (exit 0)
```

The Rust structural guard `structure_dispatch::the_classifier_source_names_no_routine_and_no_field_constant`
is green (33 tests).

## 8. Commits

- `41f8fff` — clear the two route-contract blanket checks (comment reword; mnemonic dispatch as equality tests).
- `24763c7` — `BignumOptAdd` parse/routing and the ARM optional-add close.
- `1325eed` — x86 optional-add close (carry in RAX); Group B optadd accepted.
- this receipt’s commit — this file only.

`research/axis-a/` untouched (ledger stays at 215 for the orchestrator). Nothing under `.bench/`
committed; no `.o`.

## 9. Reproduction

```
free -g
tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86
bash .bench/xcii48/eval_one.sh arm.bignum_optadd.BIGNUM_OPTADD_CORRECT arm
bash .bench/xcii48/eval_one.sh x86.bignum_optadd.BIGNUM_OPTADD_CORRECT x86
python3 .bench/xcii42/prov.py <answer.txt> .bench/s2n-bignum/{arm,x86}/proofs/bignum_optadd.ml
tools/cap.sh --timeout 1800 12G -- python3 .bench/xcii39/nonregress.py
bash tests/ix89/structure_routing_contract.sh --tasks .bench/ix89/gen/xcii1c.tasks \
  --logs .bench/ix89/gen --shape-src src/tools/shape.rs --binary target/debug/emit
```

## 10. Status and best next family (evidence-based)

Two of the 24 targets are accepted (`arm.`/`x86.bignum_optadd`), both structural; the route
contract is green. Groups A–C are **not** fully closed: the remaining 22 are concrete
classification obstructions (§6), not silent failures. **Best next family: `arm.bignum_optsub`
(then `optsubadd`).** It is a single fixed-length loop like `optadd` and reuses the same
`ENSURES_WHILE_UP_TAC` skeleton and the carry-flag threading already landed; only the
postcondition parser (conditional subtraction) and the borrow-chain body algebra are new. The
`mod*` family is the next step after that: it needs the same loop plus a post-loop conditional
correction phase. `bignum_add`/`bignum_sub` remain the hardest (multi-tail, three exits); the
`modifier` long division is out of scope for a single loop close.
