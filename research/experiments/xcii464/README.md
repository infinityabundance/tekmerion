# XCII.464 — mechanical register-permutation generalisation test for `bignum_madd`

This directory holds the **mechanical, non-cherry-picked** strengthening of the
T11.77.20 / P0.1 sibling test. One deterministic set of 50 register-map variants
is assembled, and the **unmodified** `emit_x86` is run over every object under
**two clearly separate query arms**:

- **`frozen_query`** — the frozen statement
  `.bench/xcii339/x86madd/query.txt` is used unchanged. A register rename that
  changes x86 instruction lengths shifts the trimmed span / exit label, so the
  emitter refuses those variants at `short-exit-mismatch`. This is the
  layout-coupled arm.
- **`generated_query`** — for each assembled object the decoded `ret` offset is
  read from `objdump -d` (the same object the emitter consumes, minus the
  4-byte `endbr64` strip), and a per-variant query is derived that changes
  **only** the two layout numerals `(word pc,0x8f)` and `pc + 0x84`. The
  theorem, ABI, memory and arithmetic postcondition are byte-identical. This is
  a **specification-layout adaptation for a generality test, not an official
  benchmark pass@1 result.**

The two arms are reported separately below; their rates are never mixed.

**Scope: emission only.** No HOL run was made, no kernel verdict is claimed for
any variant, and the close was not edited. Kernel adjudication of these variants
remains pending on available memory.

## Provenance

| input | path | sha256 |
| --- | --- | --- |
| implementation source (allowed; not a proof) | `.bench/s2n-bignum/x86/generic/bignum_madd.S` | `731e447230bccb2bdcb5c914cd89917d7245a99858d7c09cb9950c657c345a4e` |
| frozen statement (not edited) | `.bench/xcii339/x86madd/query.txt` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` |
| sealed original object (not edited) | `.bench/s2n-bignum/x86/generic/bignum_madd.o` | `2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80` |
| unmodified close (not edited) | `src/tools/arith_derive/pass_close.rs` | `27ffd799febab34826874b6f5cfecb294f1dd37a62b46f785ad77ec28a651272` |
| semantic harness | `research/experiments/xcii460/madd_harness.c` | reused unchanged |

Baseline control, run by the generator on the sealed object with the frozen
query: rc `0`, answer
`ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, 169177 B —
the published x86 `madd` golden.

## Layout derivation (generated-query arm)

The emitter strips the leading 4-byte `endbr64` and numbers the trimmed code
from 0. On the sealed object `objdump -d` reports `endbr64` at `0x0` and `ret`
at `0x92`; the trimmed `ret` is therefore `0x92 - 4 = 0x8e`.

- `span = ret_trimmed + 1` — the `ret` is the last byte, so the trimmed code
  span is `0x8f`.
- `exit = ret_trimmed - 10` — between `Lbignum_madd_end` and `ret` are the six
  fixed `pop`s (2+2+2+2+1+1 = 10 bytes), independent of role renaming. The exit
  label is `0x84`.

The generator **verifies these deltas on the original object before applying
them** (`ret=0x8e`, `span=0x8f`, `exit=0x84`), and checks that the generated
original query is byte-identical to the frozen query. Only then does it derive
`span`/`exit` for a variant from that variant's own `ret`.

## Method

1. **Roles and registers.** The eight internal roles are
   `c h l x y i k m` (ABI `p=rdi`, `z=rsi`, `n=r8`, `a=rax`, `d=rdx`, and the
   `mul` result `rax:rdx` stay fixed). The eight registers are
   `{rbx, rbp, r10, r11, r12, r13, r14, r15}`.
2. **Deterministic sequence.** Take all `8! = 40320` role→register bijections
   (roles in file order), then `random.Random(464).shuffle` them. Walk that
   shuffled sequence and take the **first 50 that assemble**. No permutation is
   hand-picked or rejected for being "hard". The seed is `464`; every selected
   map and its canonical permutation index are recorded in `manifest.json`.
3. **Rewrite only the eight `#define` lines.** A copy of the source is rewritten
   line-by-line; the licence header, comments and every instruction are kept
   verbatim. The generator asserts that exactly eight lines changed and that no
   other line moved.
4. **Assemble** with the s2n-bignum rule:
   `gcc -E -I.bench/s2n-bignum/include <variant.S> | as -o <variant.o> -`.
   The assembled object is copied to a **new** filename under
   `.bench/s2n-bignum/x86/generic/bignum_madd_xcii464_NNN.o` (the emitter's
   input-root guard requires it there; `bignum_madd.o` is never touched).
5. **Derive the per-variant query.** `objdump -d` the same object, take the
   single `ret` address, subtract the 4-byte `endbr64` strip, then
   `span = ret + 1`, `exit = ret - 10`. Replace only `(word pc,0x8f)` and
   `pc + 0x84` in a copy of the frozen query; assert exactly two lines changed
   (zero for the fixed-point original layout). Write it to
   `.bench/xcii464/query/variant_NNN.query`.
6. **Emit twice per variant** with the unmodified binary, once with the frozen
   query and once with the generated query:
   `./target/debug/emit_x86 --object <obj> --query <q> --theorem BIGNUM_MADD_CORRECT --op madd --mode answer --out <answer>`.
7. Record per arm: rc, route lines, answer sha256/size, refusal text/class,
   whether the answer carries the spliced closing body, and duplicate answers.
8. **Semantics.** Verify five assembled variants per arm with the existing
   128-bit schoolbook `a*b+c` harness
   (`research/experiments/xcii460/madd_harness.c`). The generated arm's
   selection includes a newly-emitted variant. Assembly success alone is not
   treated as semantic evidence.

Everything produced by the run lives under the git-ignored `.bench/xcii464/`
(`src/`, `obj/`, `query/`, `answer/`, `logs/`, `sem/`) and the copied objects
under `.bench/s2n-bignum/x86/generic/`. Only the generator and `manifest.json`
are tracked.

## Results — two arms, kept separate

Both arms consume the **same 50 assembled objects**; they differ only in the
query file. The frozen query was never edited.

### Arm 1: `frozen_query` (frozen statement, unchanged)

```
assembled=50  emitted=23  refused=27  assemble_failures=0
emitted/assembled = 23/50 = 46.0%
refused/assembled = 27/50 = 54.0%
refusal classes   = { exit-offset-mismatch: 27 }
distinct answer hashes = 23 (no duplicate answers)
```

- 23 variants decode the return at `0x8d` (the sealed layout decodes `0x8e`);
  4 decode it at `0x8f`. The frozen statement pins the exit label `pc+0x84`
  and the trimmed span `(word pc,0x8f)`; the ±1-byte shift moves the
  instruction boundaries, so `pc+0x84` is no longer an instruction boundary
  and the gate refuses before the close is entered.
- This is a byte-layout refusal, not an arithmetic failure.

### Arm 2: `generated_query` (per-variant layout only)

```
assembled=50  emitted=50  refused=0  assemble_failures=0
emitted/assembled = 50/50 = 100.0%
refused/assembled =  0/50 =   0.0%
refusal classes   = {} (none)
distinct answer hashes = 50 (no duplicate answers)
```

- All 27 variants that the frozen arm refused now emit; no variant that emitted
  under the frozen query regresses. `newly_emitted_vs_frozen` has 27 indices.
- Every generated-arm answer is 169177 B, byte-distinct, and carries the
  spliced closing body (`MADD_PASS_CARRIES`). None equals the golden
  `ac6c4c0e…`. The literal token `PASS_CLOSE_TACTIC` is the Rust constant name
  and does not appear in the emitted text (0/50).
- **The generated-query arm is a specification-layout adaptation for a
  generality test, not an official benchmark pass@1 result.** It changes only
  the two numerals that the frozen statement derived from the sealed byte
  layout; the mathematics is untouched.

### Consistency between the arms

- 23 variants have `ret = 0x8e`, so their generated query is **byte-identical**
  to the frozen query; their answers are identical across the two arms.
- 27 variants have `ret = 0x8d` or `0x8f`; their queries differ in exactly the
  two layout numerals, and their answers differ accordingly. This is the
  layout-only set that the frozen arm rejected.

## Semantics (128-bit schoolbook `a*b+c`)

Five variants per arm, including two emitted and three refused in the frozen
arm, and a newly-emitted variant in the generated arm. All print
`cases=1455 failures=0` / `SEMANTICS_PASS`.

| arm | selected indices | result |
| --- | --- | --- |
| `frozen_query` | 2, 0, 1, 3, 4 | all `SEMANTICS_PASS` |
| `generated_query` | 0, 1, 2, 3, 4 | all `SEMANTICS_PASS` |

The three frozen-arm refusals in the selection (0, 1, 3) are semantically
correct, and they are exactly the kind of layout-only refusal the generated
query re-tests.

## The 50 variants

### Frozen-query arm

`splice` means the emitted answer contains the closing body marker
`MADD_PASS_CARRIES`; `dup` lists any byte-identical emitted answer.

| # | c | h | l | x | y | i | k | m | obj B | object sha256 (12) | rc | class | answer sha256 (12) | splice | dup |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 00 | r12 | rbx | rbp | r14 | r11 | r10 | r13 | r15 | 1456 | 7798f2d346fd | 1 | exit-offset-mismatch | - | - | - |
| 01 | r12 | r11 | r15 | r13 | rbp | r10 | rbx | r14 | 1456 | 6ef2967a23e8 | 1 | exit-offset-mismatch | - | - | - |
| 02 | rbp | r14 | r11 | r15 | r13 | r12 | r10 | rbx | 1456 | 720e02418df7 | 0 | emitted | 36d1d834c693 | yes | - |
| 03 | rbp | r14 | r10 | r15 | r12 | r13 | r11 | rbx | 1456 | f71679961494 | 1 | exit-offset-mismatch | - | - | - |
| 04 | r11 | rbp | rbx | r13 | r15 | r14 | r12 | r10 | 1456 | c607207916bb | 0 | emitted | c306c4d03117 | yes | - |
| 05 | r11 | r14 | rbp | r15 | r12 | r13 | rbx | r10 | 1456 | 2c4d0d9e07be | 1 | exit-offset-mismatch | - | - | - |
| 06 | r14 | r11 | rbx | r12 | r10 | r13 | r15 | rbp | 1456 | 216bfc162829 | 0 | emitted | ad016d907569 | yes | - |
| 07 | r10 | r13 | rbp | r15 | r12 | r14 | r11 | rbx | 1456 | 1278462102c5 | 1 | exit-offset-mismatch | - | - | - |
| 08 | r10 | rbx | r11 | rbp | r15 | r12 | r14 | r13 | 1456 | e36573ddbbbc | 0 | emitted | 9b288c790a7c | yes | - |
| 09 | rbp | r12 | r14 | r13 | rbx | r10 | r15 | r11 | 1456 | 061ae19cab63 | 0 | emitted | edd38445a557 | yes | - |
| 10 | r10 | rbp | rbx | r14 | r12 | r11 | r15 | r13 | 1456 | 25b3c59cdd24 | 1 | exit-offset-mismatch | - | - | - |
| 11 | r12 | r14 | rbp | rbx | r10 | r15 | r11 | r13 | 1456 | 7bda879deec8 | 1 | exit-offset-mismatch | - | - | - |
| 12 | r14 | r11 | r15 | rbp | r13 | r10 | r12 | rbx | 1456 | 02964af6e40b | 1 | exit-offset-mismatch | - | - | - |
| 13 | rbp | r10 | r11 | r14 | r12 | r13 | r15 | rbx | 1456 | b950b8dc0385 | 1 | exit-offset-mismatch | - | - | - |
| 14 | rbx | rbp | r11 | r14 | r10 | r12 | r13 | r15 | 1456 | e59d482700bb | 1 | exit-offset-mismatch | - | - | - |
| 15 | r10 | rbp | r12 | r13 | r14 | r15 | r11 | rbx | 1456 | bfb82d8fba60 | 0 | emitted | ea51a0d729d6 | yes | - |
| 16 | r11 | r14 | r15 | rbp | r13 | rbx | r10 | r12 | 1456 | 23a967d9d8c8 | 1 | exit-offset-mismatch | - | - | - |
| 17 | r14 | r10 | rbp | rbx | r13 | r15 | r11 | r12 | 1456 | 8fc3d14f848d | 0 | emitted | 50cc6ac1529c | yes | - |
| 18 | r10 | rbx | r13 | r15 | r11 | rbp | r14 | r12 | 1456 | 3f9be8dad151 | 1 | exit-offset-mismatch | - | - | - |
| 19 | r14 | r11 | r12 | rbp | rbx | r15 | r13 | r10 | 1456 | 247aff6c4d0e | 0 | emitted | 036830bc6b30 | yes | - |
| 20 | rbx | r15 | r13 | r14 | r11 | r10 | rbp | r12 | 1456 | 3c0cda0dc578 | 1 | exit-offset-mismatch | - | - | - |
| 21 | r12 | rbp | r14 | r10 | r13 | r11 | rbx | r15 | 1456 | 77bd5473ff8d | 0 | emitted | 0796053d607a | yes | - |
| 22 | r13 | r15 | r14 | rbp | r12 | r11 | r10 | rbx | 1456 | 2e023ae2d8f1 | 0 | emitted | ab0bfd761d1c | yes | - |
| 23 | r15 | r10 | rbp | r12 | r14 | r13 | r11 | rbx | 1456 | ad35579ad5a6 | 0 | emitted | b69a9eae1e85 | yes | - |
| 24 | r13 | r10 | rbp | r11 | r12 | r14 | r15 | rbx | 1456 | c84037269621 | 1 | exit-offset-mismatch | - | - | - |
| 25 | r14 | r12 | r11 | r15 | rbp | r10 | r13 | rbx | 1456 | c8b8dd91283c | 0 | emitted | d2f7c5430f73 | yes | - |
| 26 | rbx | r12 | r14 | r10 | r11 | rbp | r15 | r13 | 1456 | 204bf9062945 | 1 | exit-offset-mismatch | - | - | - |
| 27 | r14 | r12 | r10 | r15 | r11 | r13 | rbx | rbp | 1456 | 80f723ab0501 | 1 | exit-offset-mismatch | - | - | - |
| 28 | rbp | r12 | rbx | r14 | r13 | r15 | r11 | r10 | 1456 | 7f6029fccc74 | 0 | emitted | 4dbc6b3ddd86 | yes | - |
| 29 | r14 | r11 | rbx | r12 | r15 | rbp | r10 | r13 | 1456 | 6f2a8b2d0cd1 | 0 | emitted | 8e4c458090a8 | yes | - |
| 30 | r14 | r13 | rbp | rbx | r10 | r11 | r15 | r12 | 1456 | 77806a961bd6 | 1 | exit-offset-mismatch | - | - | - |
| 31 | r12 | r13 | rbx | rbp | r14 | r11 | r15 | r10 | 1456 | 760b55b848d1 | 0 | emitted | 25536e783774 | yes | - |
| 32 | r10 | r12 | r15 | r14 | r13 | rbx | r11 | rbp | 1456 | 9f67731ff701 | 0 | emitted | 4aa430c3eb30 | yes | - |
| 33 | r12 | rbp | r11 | r14 | r10 | rbx | r15 | r13 | 1456 | d3d48d67a966 | 1 | exit-offset-mismatch | - | - | - |
| 34 | r13 | r14 | rbp | r10 | r12 | r15 | rbx | r11 | 1456 | a1e2934266bf | 1 | exit-offset-mismatch | - | - | - |
| 35 | r10 | r13 | rbp | r14 | rbx | r11 | r12 | r15 | 1456 | 546e9fa954df | 1 | exit-offset-mismatch | - | - | - |
| 36 | rbx | r11 | r15 | r13 | r12 | r10 | rbp | r14 | 1456 | 89d3da0dc725 | 0 | emitted | 4ba8f7f59de9 | yes | - |
| 37 | r12 | rbp | r11 | r14 | rbx | r15 | r13 | r10 | 1456 | b5734160f939 | 1 | exit-offset-mismatch | - | - | - |
| 38 | r10 | r12 | rbp | rbx | r14 | r13 | r15 | r11 | 1456 | c6aeb4cb7280 | 1 | exit-offset-mismatch | - | - | - |
| 39 | r13 | rbp | r14 | r11 | r15 | r10 | r12 | rbx | 1456 | 5c7e82ea9edf | 1 | exit-offset-mismatch | - | - | - |
| 40 | rbx | r11 | r13 | r12 | r10 | r14 | rbp | r15 | 1456 | 889cb076213b | 0 | emitted | dae165901b65 | yes | - |
| 41 | rbx | r15 | r13 | r11 | r14 | r12 | rbp | r10 | 1456 | 533594d2d023 | 1 | exit-offset-mismatch | - | - | - |
| 42 | rbp | r13 | r15 | r10 | r12 | r14 | rbx | r11 | 1456 | 3f5fc63aa59c | 1 | exit-offset-mismatch | - | - | - |
| 43 | r15 | rbx | r10 | r13 | r14 | r12 | r11 | rbp | 1456 | 90afdf01340f | 0 | emitted | f7c519dfd199 | yes | - |
| 44 | rbx | r10 | r14 | r12 | r15 | r13 | rbp | r11 | 1456 | c99ee8969890 | 0 | emitted | 1d82ec7934a1 | yes | - |
| 45 | rbp | r10 | r15 | r12 | r11 | r14 | r13 | rbx | 1456 | af586efe19ea | 0 | emitted | c070ca5d6bd9 | yes | - |
| 46 | rbx | r13 | rbp | r14 | r10 | r12 | r15 | r11 | 1456 | 887b852f9c25 | 1 | exit-offset-mismatch | - | - | - |
| 47 | r13 | rbx | r14 | r10 | rbp | r15 | r11 | r12 | 1456 | c5ee41083bdb | 0 | emitted | be4553fc2117 | yes | - |
| 48 | r12 | r15 | rbx | rbp | r13 | r14 | r10 | r11 | 1456 | b765f2f460a9 | 1 | exit-offset-mismatch | - | - | - |
| 49 | r11 | r12 | r10 | rbx | r13 | r15 | rbp | r14 | 1456 | 11f7664b8bef | 0 | emitted | 96c2ce4e77dd | yes | - |

### Generated-query arm: the 27 variants that newly emit

These are exactly the frozen-arm refusals. The other 23 variants have
`ret = 0x8e`, so their generated query is byte-identical to the frozen query
and their answer hash equals the frozen-arm hash listed above.

| # | ret (trimmed) | span | exit | frozen arm | generated rc | generated answer sha256 (12) |
|---|---|---|---|---|---|---|
| 00 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | a9bce5889aa6 |
| 01 | 0x8f | 0x90 | 0x85 | exit-offset-mismatch | 0 | bd919d65628b |
| 03 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | fab1ae3b6127 |
| 05 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | 8f056c6e24cd |
| 07 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | 2129a8ed7970 |
| 10 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | 2f5e2aa9d744 |
| 11 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | 647bf1ae727a |
| 12 | 0x8f | 0x90 | 0x85 | exit-offset-mismatch | 0 | 8965b0bd2e1c |
| 13 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | 91352f8aea56 |
| 14 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | ce0549212325 |
| 16 | 0x8f | 0x90 | 0x85 | exit-offset-mismatch | 0 | 5cfd66a450b1 |
| 18 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | 2d56baae81e8 |
| 20 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | 4f96b44e1493 |
| 24 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | 2c0000ffc007 |
| 26 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | 3eb8f40d26e9 |
| 27 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | c9ed64b2ce7e |
| 30 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | 8f2223aeca12 |
| 33 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | 94d8f28d3bee |
| 34 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | c57a014e6efe |
| 35 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | aa8fdbe72149 |
| 37 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | 4addac35c4e0 |
| 38 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | 7957d4367b53 |
| 39 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | 06e0aec018fa |
| 41 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | e0490b0f71eb |
| 42 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | 233608f9f06c |
| 46 | 0x8d | 0x8e | 0x83 | exit-offset-mismatch | 0 | b92b9684be42 |
| 48 | 0x8f | 0x90 | 0x85 | exit-offset-mismatch | 0 | 90342ffabf24 |

## Honest limits

- **Emission-level only.** No HOL process ran; no variant has a kernel verdict.
  The 50 generated-query answers are candidates, not checked theorems.
  Adjudication is pending on memory.
- **Keep the arms separate.** The frozen arm's 23/50 is a layout-coupled
  emission rate. The generated arm's 50/50 is a **specification-layout
  adaptation**, not an official benchmark pass@1 result: it re-derives two
  numerals the frozen statement fixed from the sealed byte layout. It does not
  change the theorem, ABI, memory or arithmetic postcondition, and it does not
  itself prove anything.
- **The generated arm does not hide a semantic result.** All 27 newly-emitted
  variants were refused solely at `short-exit-mismatch` under the frozen query;
  five harness runs (including newly-emitted variants) are all
  `SEMANTICS_PASS`. The refusals were layout-only.
- **No cherry-picking.** The sequence is `random.Random(464).shuffle` over all
  8! bijections; the first 50 that assemble are used unchanged. All 50
  assembled, so no permutation was skipped. The sealed role map itself is not
  among the 50; the baseline original run is recorded separately.
- Only the eight `#define` lines change in each source; the generator asserts
  this. Assembled objects, answers, generated queries and logs are not
  committed.
- No network access is used. The generator refuses (exit 2) if any required
  input or tool is absent; it never fetches anything.

## Files

- `generate_variants.py` — the deterministic generator and runner. It refuses
  if inputs/tools are absent, rewrites only the eight role defines, assembles,
  derives the per-variant layout from `objdump`, runs the unmodified emitter
  under both arms, checks five variants per arm with the 128-bit harness, and
  writes `manifest.json`.
- `manifest.json` — seed, role order, original map, layout derivation, and a
  `variants` array with each variant's canonical permutation index, role map,
  object sha256/size, decoded `ret`/span/exit, and generated-query path/hash.
  The two arms live under `arms.frozen_query` and `arms.generated_query`, each
  with its own counts, rates, refusal classes, per-variant results and
  semantics. The frozen-arm numbers now live under `arms.frozen_query`; they
  are unchanged from the first run.
- `README.md` — this file.

## Reproduce

From the repository root:

```sh
python3 research/experiments/xcii464/generate_variants.py
```

This rebuilds everything under `.bench/xcii464/` and `.bench/s2n-bignum/x86/generic/`
(new `bignum_madd_xcii464_*.o` names only) and rewrites `manifest.json`. It runs
100 emitter invocations (50 per arm; ~140 MB RSS each, no `tools/cap.sh`
needed) and ten small harness builds. It runs no HOL and no `cargo test`.
Re-running reproduces the manifest byte-for-byte (verified).

Inspect the two arms:

```sh
python3 - <<'PY'
import json
m = json.load(open('research/experiments/xcii464/manifest.json'))
for arm in ('frozen_query', 'generated_query'):
    a = m['arms'][arm]
    print(arm, a['emitted'], a['refused'], a['refusal_class_counts'])
PY
```

The verbatim run transcript, harness outputs, hashes and `git status` are in
`research/receipts/xcii464-register-mutations.md`.
