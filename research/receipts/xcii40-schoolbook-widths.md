# XCII.40 — schoolbook widths to 8/9 limbs: premise contradicted by the decoded objects

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `16ced8c`.
- **Objective (as briefed):** extend the schoolbook product machinery from
  4/6 limbs to 8/9 limbs and close the eight scalar unoptimised
  multiplication/squaring tasks (Group 1), then the four optimised p521
  tasks (Group 2).
- **Result: obstructed, with no accepted answer.** The brief's premise — that
  the targets are schoolbook objects — is **false**. Every Group 1 object is a
  signed-magnitude **Karatsuba** object (8_16: two-level Karatsuba over ADK 4x4
  blocks; p521: 9-limb signed Karatsuba plus the `p_521` fold). `classify_mul`
  refuses all eight with a named structural reason. The schoolbook column-sum
  route is mathematically inapplicable: the objects compute a *signed*
  middle term, which an unsigned additive convolution cannot express (the
  measured gap recorded in XCII.3/XCII.4). Group 2 is refused for a second,
  independent reason: the optimised p521 objects are **NEON**, not scalar
  (44 and 126 vector instructions), and the p521 square postcondition does not
  parse.

  No code was changed this cycle. Nothing is claimed. All gates and the 185-row
  non-regression are green (details below).

## 1. The brief's load-bearing claims, checked against the tree

| claim | evidence | verdict |
|---|---|---|
| "All are scalar (no vector instructions)" | Group 1: `llvm-objdump` `\bv[0-9]+\.` count = 0 on all four `unopt/*_base.o` | true for Group 1 |
| "the 8_16 UNOPT cores are scalar too" | `bignum_{mul,sqr}_8_16_base.o`: 0 vector instructions | true |
| "The optimised p521 objects are ALSO scalar" | `arm/p521/bignum_mul_p521.o` = **44** vector instructions; `bignum_sqr_p521.o` = **126** | **false** |
| "extend the existing schoolbook ... machinery" | Group 1 objects contain `cneg/csetm/cinv/eor/subs/sbcs/sbc` (and `extr/lsr/lsl` for the p521 fold) | **not schoolbook** |
| schoolbook machinery hard-codes 4/6? | `classify_mul` (shape.rs §708) reads only mnemonics and operands; `schoolbook_accumulate` (emit.rs §6595) reads only mnemonics; `column_sum_post_text` (§6627) is parameterised by the parsed operands | already limb-count-generic — nothing to generalise |

The schoolbook machinery already closed **8-limb** objects: XCII.5 accepted
`arm.bignum_{mul,sqr}_8_16_alt` (both `official_accepted`, `structural`). The
"extend to 8" half of the brief is therefore already done for the schoolbook
objects; the 8-limb targets named here are a *different* (Karatsuba) object.

## 2. Decoded objects (the declaration drives the object, per XCII.39)

`emit` resolved each target through its declared `*_mc`. Counts from
`llvm-objdump -d --no-show-raw-insn`:

| target family | declared ELF | instrs | vector | Karatsuba/fold markers |
|---|---|---:|---:|---:|
| `bignum_mul_8_16` UNOPT | `arm/fastmul/unopt/bignum_mul_8_16_base.o` | 464 | 0 | 179 |
| `bignum_sqr_8_16` UNOPT | `arm/fastmul/unopt/bignum_sqr_8_16_base.o` | 295 | 0 | 64 |
| `bignum_mul_p521` UNOPT | `arm/p521/unopt/bignum_mul_p521_base.o` | 635 | 0 | 216 |
| `bignum_sqr_p521` UNOPT | `arm/p521/unopt/bignum_sqr_p521_base.o` | 419 | 0 | 95 |
| `bignum_mul_p521` optimised | `arm/p521/bignum_mul_p521.o` | 675 | **44** | 248 |
| `bignum_sqr_p521` optimised | `arm/p521/bignum_sqr_p521.o` | 534 | **126** | 186 |

The 8_16 upstream proof states the recursion in its own header
(`arm/proofs/bignum_mul_8_16.ml:7`): *"8x8 -> 16 multiply (pure Karatsuba and
then ADK for the 4x4 bits)"*, and its core proof uses `ADK_48_TAC`,
`lemma1`, `lemma2` (§534–552). The p521 core proof (§816 onward) performs a
"4x4 multiplication of the low portions and its rebasing" and a `p_521` fold
with a borrow correction — not a plain schoolbook convolution.

### The exact refusals (verbatim first lines of `emit --mode answer`)

```
mul_8_16 UNOPT_CORE   ROUTE_REASON reason=modmul-structure detail=modmul-no-pseudo-mersenne-fold
                      ROUTE_REASON reason=signed-magnitude-karatsuba detail=cneg-cinv-sign-register-combine
                      ROUTE_REASON reason=not-schoolbook-for-mul class=borrow-chain
sqr_8_16 UNOPT_CORE   ROUTE_REASON reason=modmul-structure detail=modmul-no-pseudo-mersenne-fold
                      ROUTE_REASON reason=not-schoolbook-for-sqr class=borrow-chain
mul_p521 UNOPT_CORE   ROUTE_REASON reason=modmul-structure detail=modmul-521-no-borrow-correction
                      ROUTE_REASON reason=signed-magnitude-karatsuba detail=cneg-cinv-sign-register-combine
                      ROUTE_REASON reason=not-schoolbook-for-mul class=non-schoolbook-instruction
sqr_p521 UNOPT_CORE   ROUTE_REASON reason=modmul-structure detail=modmul-521-no-borrow-correction
                      ROUTE_REASON reason=not-schoolbook-for-sqr class=borrow-chain
```

All eight Group 1 targets return the same refusal as their `_CORRECT` sibling
(`emit_rc=1`, no `answer.txt`). Work dirs:
`.bench/xcii40/wd_mul_8_16/…`, `.bench/xcii40/wd_mul_p521/…` (git-ignored).

Group 2 (`arm.bignum_{mul,sqr}_p521.{..._CORE_CORRECT,..._CORRECT}`):

```
mul_p521 CORE/CORRECT   ROUTE_REASON reason=not-schoolbook-for-mul class=non-schoolbook-instruction
                        (object is the NEON optimised .o, 44 vector instrs)
sqr_p521 CORE/CORRECT   unrecognised postcondition equality shape   (fails before decode;
                        object bignum_sqr_p521.o is NEON, 126 vector instrs)
```

## 3. Why the schoolbook mechanism cannot be applied

`classify_mul` (unchanged) returns `MulClass::Other("borrow-chain")` on
`subs/sbcs/sbc` and `Other("non-schoolbook-instruction")` on `extr`/`lsl`/...
These are the Karatsuba difference and the p521 fold, not incidental noise.
The unsigned column-sum close (`column_sum_post_text`) proves
`bignum_from_memory(z,N) = Σ a_i B^i * Σ b_j B^j` by `DECARRY_RULE` +
`REAL_ARITH_TAC`; it has no term for the signed middle product
`±|a_hi−a_lo|·|b_hi−b_lo|` and no term for the `p_521` fold. This is the
same measured gap recorded in `xcii3-sqr48-obstruction.md` and
`xcii4-sqr48alt-schoolbook-close.md` §5.

The existing Karatsuba recognisers are deliberately narrow and do **not**
generalise to these objects:

- `classify_karatsuba_mul` (shape.rs §1790) is documented "exactly two
  `mul2x2` product blocks … Larger or differently-recursed objects (the
  3-limb-half ADK 3x3, the SIMD 8_16) are refused, not reproved." It matches a
  2-way 4-limb `muldiffn` product.
- `classify_karatsuba_mul_adk` / `classify_karatsuba_sqr_adk` require
  `half == 3` (6 limbs).
- The 8_16 target is a **two-level** recursion (8 = 2×4, each 4×4 an ADK
  block); the p521 target is 9 limbs (odd) with a fold. Neither is a
  limb-count bump of an existing recogniser, and the closes would need new
  kernel-checked certificates (a 4-limb ADK block identity and a 4-limb
  sign-magnitude difference). That is new mathematics, not
  "apply the existing mechanism to its siblings".

### Secondary, independent obstruction: the executed span

Every target query states the stop as `read PC s = word (pc + LENGTH
<core>_mc)` — a symbolic length, e.g. `query.txt:10`:

```
read PC s = word (pc + LENGTH bignum_mul_8_16_unopt_core_mc)
```

`arm_entry_and_end` (emit.rs §12080) rejects a symbolic `LENGTH` offset:

```
ARM query uses a symbolic `LENGTH <sym>` PC offset; the executed span is the
function's core sublist and is not derivable from the query alone
```

So the Karatsuba recognisers are not even entered (`None`), and the
schoolbook branch would fail at `arm_entry_and_end(&query)?` even if the class
were schoolbook. Resolving this is a parser improvement on the declared
program, but it alone does not make the targets closable: they remain
Karatsuba (+fold). It is recorded here as the next prerequisite, not attempted.

## 4. What was generic vs hard-coded; the change

- **Schoolbook recogniser** (`shape::classify_mul`): limb-count-agnostic
  already (mnemonics + operands only). It already accepted the 8-limb `_alt`
  objects (XCII.5). **No change needed or made.**
- **Schoolbook close** (`schoolbook_accumulate`, `schoolbook_plan`,
  `column_sum_post_text`): limb-count-agnostic; operands come from the parsed
  conclusion. **No change needed or made.**
- **Karatsuba recognisers/close**: deliberately narrow (4-limb 2×2,
  6-limb half-3 ADK). They are not a parameterised family over limb count, and
  the targets are 2-level/9-limb recursions. **No change made** — changing them
  would be new mathematics and would not stay `lcs_coverage < 0.88` against the
  reference objects.
- **Code change this cycle:** none. The receipt is the deliverable.

## 5. No-cheat evidence

- No answer is emitted for any of the twelve targets, so no answer inlines or
  cites a `_CORE_CORRECT`, `CHEAT_TAC`, `new_axiom` or `ASSUME`. The
  no-cheat condition is met vacuously.
- The benchmark `setup.ml` for `mul_8_16` **does** cheat the upstream helper
  lemmas `lemma1`/`lemma2` with `CHEAT_TAC` (`setup.ml:41015–41033`), but it
  does **not** define `BIGNUM_MUL_8_16_UNOPT_CORE_CORRECT` (`grep` over the
  41058-line `setup.ml` finds no such name). A future close must prove those
  sign-magnitude lemmas itself; it may not cite the cheated stubs.
- `git --no-optional-locks status --porcelain` before commit: clean except
  untracked `.bench/xcii40` (git-ignored at commit time).

## 6. Token coverage

No new answer exists, so there is no `lcs_coverage` to report. For reference,
the analogous calibrated **port** in XCII.39 measured
`lcs_coverage=0.998438 ≥ 0.88` and was rejected as a port, not structural. A
port of these reference objects would sit in the same band; no structural
answer was available.

## 7. Non-regression (185 `official_accepted` rows)

Re-emitted with the unchanged debug binary under
`.bench/xcii39/spent-union.json`, compared with
`research/receipts/xcii22-provenance-audit.json`:

```
accepted_rows=185
audit_entries_matching_rows=185
missing_from_audit=0 []
emitted_and_compared=185
MATCH=181
MISMATCH=4
EMIT_FAILED=0
cap.sh: group=1853029 rc=1 sampled_group_peak_rss_kb=206448 max_process_vmhwm_kb=185300
```

(`rc=1` is the script's mismatch exit, not an emit failure.) The four
mismatches are exactly the permitted p25519 identities; each emitted hash
equals `answer_sha256_previous` in
`research/receipts/xcii25-dependency-closed-replay.json` (verified
programmatically — all four `True`):

| task | emitted = `answer_sha256_previous` |
|---|---|
| `arm.bignum_add_p25519…` | `990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1` |
| `arm.bignum_double_p25519…` | `e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b` |
| `arm.bignum_neg_p25519…` | `b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae` |
| `arm.bignum_sub_p25519…` | `0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430` |

## 8. Gates

```
$ free -g                      # total 125 used 42 free 68 available 83
$ tools/cap.sh 12G -- cargo build --offline --bin emit
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.00s
    cap.sh: group=1852661 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0

$ tools/cap.sh 12G -- cargo test --offline
passed=953 failed=0 ignored=6
    cap.sh: group=1856775 rc=0 sampled_group_peak_rss_kb=201024 max_process_vmhwm_kb=224376

$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.02s
    cap.sh: group=1864258 rc=0 sampled_group_peak_rss_kb=49544 max_process_vmhwm_kb=28380
```

### Source guard — pre-existing red, not a regression

`tests/ix89/structure_routing_contract.sh` currently prints
`ROUTE_CONTRACT_FAIL` for `src/tools/shape.rs` on two blanket checks:

```
FORBIDDEN_OP_KEY       -> shape.rs:2582 "sub" => (true, "sub", "sbb"),
                          shape.rs:2583 "add" => (false, "add", "adc"),
FORBIDDEN_TASK_PREFIX  -> shape.rs:2366 (a doc comment containing `bignum_`)
```

`git blame` dates these to `8e7a10b` (2026-12-03) and `a322770` (2026-12-03),
both **before** base HEAD `16ced8c`; `git status` is clean, so this cycle did
not touch `shape.rs`. The schoolbook-mechanism guard
(`structure_dispatch::the_column_sum_mechanism_names_no_task_id`) is green
inside the 953 passing tests. This stale blanket scan is reported, not
silently "fixed" (editing the `mod`/`condsub` dispatch arms or the doc comment
is unrelated to this task).

## 9. Solver invocations

Zero. No answer was emitted, so no tactic — and therefore no `CSAT_*`/
`BRIDGE_*` solver entry point — was run. External/SAT solver invocations: **0**.

## 10. Obstruction per target

| tasks | last obstruction |
|---|---|
| `arm.bignum_mul_8_16.BIGNUM_MUL_8_16_UNOPT_{CORE_,}CORRECT` | object is a two-level Karatsuba (`class=borrow-chain`); schoolbook column sum cannot express the signed middle term. Needs a 4-limb ADK-block certificate + 4-limb sign-magnitude difference (new mathematics). |
| `arm.bignum_sqr_8_16.BIGNUM_SQR_8_16_UNOPT_{CORE_,}CORRECT` | same (`class=borrow-chain`). |
| `arm.bignum_mul_p521.BIGNUM_MUL_P521_UNOPT_{CORE_,}CORRECT` | object is a 9-limb signed Karatsuba plus the `p_521` fold (`class=non-schoolbook-instruction`); also `modmul-521-no-borrow-correction`. Needs the 9-limb signed product *and* the fold correction. |
| `arm.bignum_sqr_p521.BIGNUM_SQR_P521_UNOPT_{CORE_,}CORRECT` | same (`class=borrow-chain`). |
| `arm.bignum_mul_p521.BIGNUM_MUL_P521_{CORE_,}CORRECT` (Group 2) | optimised object is **NEON** (44 vector instrs), out of the scalar schoolbook scope; `class=non-schoolbook-instruction`. |
| `arm.bignum_sqr_p521.BIGNUM_SQR_P521_{CORE_,}CORRECT` (Group 2) | postcondition does not parse (`unrecognised postcondition equality shape`); object is NEON (126 vector instrs). |

## 11. Reproduction

```sh
ROOT=/mnt/1tb_kingston/Tekmerion; cd $ROOT
tools/cap.sh 12G -- cargo build --offline --bin emit

# decode evidence
for f in \
  .bench/s2n-bignum/arm/fastmul/unopt/bignum_{mul,sqr}_8_16_base.o \
  .bench/s2n-bignum/arm/p521/unopt/bignum_{mul,sqr}_p521_base.o \
  .bench/s2n-bignum/arm/p521/bignum_{mul,sqr}_p521.o; do
  printf '%s vec=%s\n' "$f" \
    "$(llvm-objdump -d --no-show-raw-insn "$f" | grep -cE '\bv[0-9]+\.')"
done

# per-target structural refusal (one at a time)
./target/debug/emit --task arm.bignum_mul_8_16.BIGNUM_MUL_8_16_UNOPT_CORE_CORRECT \
  --mode answer --out /tmp/x.answer    # ROUTE_REASON ... class=borrow-chain ; rc=1

# gates
tools/cap.sh 12G -- cargo test --offline
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
tools/cap.sh --timeout 900 12G -- python3 .bench/xcii39/nonregress.py
```

## 12. Files

- Added: `research/receipts/xcii40-schoolbook-widths.md` (this file).
- Not changed: `src/tools/{emit,shape,derive,guard}.rs`, `tests/**`,
  `tools/*.ml`, the evaluator/setup, `research/axis-a/**`, `Cargo.*`.
  `.bench/xcii40/**` is git-ignored and not committed.

## 13. Best next target (evidence-based)

The shortest real route to these objects is **not** the schoolbook close. It is
to (a) resolve the symbolic `LENGTH …_mc` stop from the declared program (so
the executed span is derivable — the one piece already proven possible by the
XCII.39 object resolver), then (b) build a 4-limb ADK-block certificate
(the `ADK_48` analogue, kernel-checked, not the cheated `lemma1`/`lemma2`)
and a 4-limb sign-magnitude difference, and recognise the two-level 8-limb
recursion. That closes `bignum_{mul,sqr}_8_16` UNOPT first; p521 then adds the
9-limb fold on top. This is a new-mathematics cycle, not a width bump.
