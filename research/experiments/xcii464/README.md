# XCII.464 — mutation-operator suite for `bignum_madd` (emission only)

This directory holds a mechanical, non-cherry-picked generalisation study of the
x86 `bignum_madd` implementation under **three mutation operators**, each run
through the **unmodified** `emit_x86` under **two query arms**.

**Scope: emission only.** No HOL process was run and no kernel verdict is
claimed for any variant. `pass_close.rs` is byte-identical to before. The frozen
query, the sealed original object and the golden answer were not edited. No
`cargo` command is run.

## Operators

1. **`register_permutation`** — the seeded register-role sweep from T11.77.20:
   permute the eight internal roles `c h l x y i k m` over
   `{rbx, rbp, r10…r15}`, rewrite only the eight `#define` lines, assemble.
2. **`schedule_reordering`** — reorder instructions only when a conservative
   checker proves them independent (no shared register read/write, no shared
   flag read/write, no possible memory aliasing). Adjacent swaps and window
   moves up to three positions, composed by a seeded random walk. Every
   instruction, label and branch target is kept.
3. **`instruction_substitution`** — replace `xor r,r` with `mov r,0`, and
   `lea r,[base+index*scale]` with an equivalent `mov`/`add` sequence, only when
   a forward scan proves the written flags are dead (no flag read before a full
   flag writer, stopping at control flow). Sites that cannot be proved safe are
   not generated.

## Query arms

- **`frozen_query`** — the frozen statement
  `.bench/xcii339/x86madd/query.txt` is used unchanged. This arm is
  layout-coupled: a mutation that changes instruction lengths shifts the
  trimmed span / exit label, and the emitter refuses at `short-exit-mismatch`.
- **`generated_query`** — for each assembled object the decoded `ret` offset is
  read from `objdump -d` (minus the 4-byte `endbr64` strip), and a per-variant
  query is derived that changes **only** the two layout numerals
  `(word pc,0x8f)` and `pc + 0x84`. The theorem, ABI, memory and arithmetic
  postcondition are byte-identical. This is a **specification-layout adaptation
  for a generality test, not an official benchmark pass@1 result**.

The two arms are always reported separately.

## Provenance

| input | path | sha256 |
| --- | --- | --- |
| implementation source (allowed; not a proof) | `.bench/s2n-bignum/x86/generic/bignum_madd.S` | `731e447230bccb2bdcb5c914cd89917d7245a99858d7c09cb9950c657c345a4e` |
| frozen statement (not edited) | `.bench/xcii339/x86madd/query.txt` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` |
| sealed original object (not edited) | `.bench/s2n-bignum/x86/generic/bignum_madd.o` | `2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80` |
| unmodified close (not edited) | `src/tools/arith_derive/pass_close.rs` | `27ffd799febab34826874b6f5cfecb294f1dd37a62b46f785ad77ec28a651272` |
| semantic harness | `research/experiments/xcii460/madd_harness.c` | reused unchanged |

Baseline control on the sealed object with the frozen query: rc `0`, answer
`ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, 169177 B —
the published golden.

## Layout derivation (generated-query arm)

`objdump -d` reports `endbr64` at `0x0` and the sealed `ret` at `0x92`; the
emitter numbers the trimmed code after the 4-byte strip, so `ret = 0x8e`. The
six fixed `pop`s between `Lbignum_madd_end` and `ret` are 10 bytes, independent
of mutation, so:

- `span = ret_stripped + 1`;
- `exit = ret_stripped - 10`.

The generator verifies these deltas on the original (`ret=0x8e`, `span=0x8f`,
`exit=0x84`) and that the generated original query is byte-identical to the
frozen query before applying them. For the reordering operator the instruction
encodings are unchanged, so `ret` stays `0x8e` and the generated query is
byte-identical to the frozen one for all 50 variants.

## Method

### Common pipeline

Each operator yields a deterministic, seeded list of variant sources. For each:

1. assemble with the s2n-bignum rule
   `gcc -E -I.bench/s2n-bignum/include <v>.S | as -o <v>.o -`
   (the new operators' sources are clean preprocessed Intel assembly; the
   cleaned original assembles byte-identically to the sealed object);
2. copy the object to a new `bignum_madd_xcii464_<operator>_NNN.o` under
   `.bench/s2n-bignum` (never `bignum_madd.o`);
3. decode `ret`, derive `span`/`exit`, and write the per-variant query;
4. run the unmodified emitter with the frozen query and with the generated
   query;
5. record rc, route lines, answer sha256/size, close-body marker, refusal
   text/class, and duplicate answers;
6. run the 128-bit `a*b+c` harness on five variants per arm.

Objects, answers, logs and queries live under the git-ignored `.bench/xcii464/`;
only the generator, the helper module, the manifest and this README are tracked.
No `.o`, answer or binary is committed.

### `register_permutation`

All `8!` role→register bijections are shuffled with `random.Random(464)`; the
first 50 that assemble are used. Only the eight `#define` lines change (the
generator asserts this). The role maps and canonical permutation indices are in
the manifest.

### `schedule_reordering`

The cleaned preprocessed assembly is parsed into instructions with modeled
register/flag/memory effects:

- implicit effects are included (`mul` reads `rax`, writes `rax`/`rdx`/flags;
  `push`/`pop` touch `rsp` and memory);
- `inc`/`dec` preserve `CF`; `adc`/`sbb`/`cmovcc`/`jcc` read flags;
- `lea` reads base/index but does not access memory;
- any two memory touches are treated as possibly aliasing (conservative).

Two instructions are independent only if neither writes a register the other
reads or writes, neither writes a flag the other reads or writes, and no memory
write meets any other memory access. Runs are bounded by labels, directives and
control-flow instructions; blank lines and cpp line markers are removed because
they do not affect the object. The generator enumerates sound single moves
(adjacent or within a window of three) and then composes them with a seeded
random walk (`random.Random(4641)`), re-checking independence on the current
state before each move. The first 50 assembled, distinct objects are kept; no
check is weakened to reach 50.

### `instruction_substitution`

Two guards use a forward scan from the site:

- `xor r,r` → `mov r,0`: the flags `xor` would write must not be read before a
  full flag writer (`add/sub/adc/sbb/cmp/test/xor/and/or/neg`);
- `mov r,0` → `xor r,r`: the introduced flag write must likewise be dead;
- `lea r,[base+index*scale]` → `mov r,index; add r,r` (×log2(scale));
  `add r,base`; `add r,disp`: the added flag writes must be dead.

The scan treats labels as transparent (a path entering at a label skips the
substitution) and stops at any control-flow instruction; seeing any flag read
first rejects the site. All non-empty subsets of the seven base sites are
enumerated, the final program is re-parsed, and each substituted site is
re-checked in that final program. Only safe subsets are emitted. The seven base
sites are five `xor r,r` and two `lea`; the reverse `mov r,0` form has no
candidate in this source.

## Results (per operator, arms separate)

`gen == frozen` marks arms whose generated query is byte-identical to the frozen
query (reordering: instruction lengths unchanged).

| operator | assembled | frozen emitted | frozen refused | frozen classes | generated emitted | generated refused | generated classes | distinct answers (frozen / generated) |
|---|---|---|---|---|---|---|---|---|
| `register_permutation` | 50/50 | 23 | 27 | exit-offset-mismatch:27 | 50 | 0 | {} | 23 / 50 |
| `schedule_reordering` | 50/50 | 41 | 9 | outer-composition-refused:9 | 41 | 9 | outer-composition-refused:9 | 2 / 2 |
| `instruction_substitution` | 50/50 | 0 | 50 | exit-offset-mismatch:26, refused-by-structure:24 | 12 | 38 | outer-composition-refused:38 | 0 / 7 |

### `register_permutation`

- Frozen arm: 23/50 emitted (46.0%), 27/50 refused, all `exit-offset-mismatch`
  (23 at trimmed `ret=0x8d`, 4 at `0x8f`).
- Generated arm: 50/50 emitted, 0 refused; 50 distinct answers, each 169177 B.
- The 23 fixed-point variants (`ret=0x8e`) have identical answers in both arms;
  the 27 length-shifted variants newly emit under the generated query.

| # | c | h | l | x | y | i | k | m | trimmed ret | frozen | generated | frozen answer (12) | generated answer (12) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 00 | r12 | rbx | rbp | r14 | r11 | r10 | r13 | r15 | 0x8d | exit-offset-mismatch | emitted | - | a9bce5889aa6 |
| 01 | r12 | r11 | r15 | r13 | rbp | r10 | rbx | r14 | 0x8f | exit-offset-mismatch | emitted | - | bd919d65628b |
| 02 | rbp | r14 | r11 | r15 | r13 | r12 | r10 | rbx | 0x8e | emitted | emitted | 36d1d834c693 | 36d1d834c693 |
| 03 | rbp | r14 | r10 | r15 | r12 | r13 | r11 | rbx | 0x8d | exit-offset-mismatch | emitted | - | fab1ae3b6127 |
| 04 | r11 | rbp | rbx | r13 | r15 | r14 | r12 | r10 | 0x8e | emitted | emitted | c306c4d03117 | c306c4d03117 |
| 05 | r11 | r14 | rbp | r15 | r12 | r13 | rbx | r10 | 0x8d | exit-offset-mismatch | emitted | - | 8f056c6e24cd |
| 06 | r14 | r11 | rbx | r12 | r10 | r13 | r15 | rbp | 0x8e | emitted | emitted | ad016d907569 | ad016d907569 |
| 07 | r10 | r13 | rbp | r15 | r12 | r14 | r11 | rbx | 0x8d | exit-offset-mismatch | emitted | - | 2129a8ed7970 |
| 08 | r10 | rbx | r11 | rbp | r15 | r12 | r14 | r13 | 0x8e | emitted | emitted | 9b288c790a7c | 9b288c790a7c |
| 09 | rbp | r12 | r14 | r13 | rbx | r10 | r15 | r11 | 0x8e | emitted | emitted | edd38445a557 | edd38445a557 |
| 10 | r10 | rbp | rbx | r14 | r12 | r11 | r15 | r13 | 0x8d | exit-offset-mismatch | emitted | - | 2f5e2aa9d744 |
| 11 | r12 | r14 | rbp | rbx | r10 | r15 | r11 | r13 | 0x8d | exit-offset-mismatch | emitted | - | 647bf1ae727a |
| 12 | r14 | r11 | r15 | rbp | r13 | r10 | r12 | rbx | 0x8f | exit-offset-mismatch | emitted | - | 8965b0bd2e1c |
| 13 | rbp | r10 | r11 | r14 | r12 | r13 | r15 | rbx | 0x8d | exit-offset-mismatch | emitted | - | 91352f8aea56 |
| 14 | rbx | rbp | r11 | r14 | r10 | r12 | r13 | r15 | 0x8d | exit-offset-mismatch | emitted | - | ce0549212325 |
| 15 | r10 | rbp | r12 | r13 | r14 | r15 | r11 | rbx | 0x8e | emitted | emitted | ea51a0d729d6 | ea51a0d729d6 |
| 16 | r11 | r14 | r15 | rbp | r13 | rbx | r10 | r12 | 0x8f | exit-offset-mismatch | emitted | - | 5cfd66a450b1 |
| 17 | r14 | r10 | rbp | rbx | r13 | r15 | r11 | r12 | 0x8e | emitted | emitted | 50cc6ac1529c | 50cc6ac1529c |
| 18 | r10 | rbx | r13 | r15 | r11 | rbp | r14 | r12 | 0x8d | exit-offset-mismatch | emitted | - | 2d56baae81e8 |
| 19 | r14 | r11 | r12 | rbp | rbx | r15 | r13 | r10 | 0x8e | emitted | emitted | 036830bc6b30 | 036830bc6b30 |
| 20 | rbx | r15 | r13 | r14 | r11 | r10 | rbp | r12 | 0x8d | exit-offset-mismatch | emitted | - | 4f96b44e1493 |
| 21 | r12 | rbp | r14 | r10 | r13 | r11 | rbx | r15 | 0x8e | emitted | emitted | 0796053d607a | 0796053d607a |
| 22 | r13 | r15 | r14 | rbp | r12 | r11 | r10 | rbx | 0x8e | emitted | emitted | ab0bfd761d1c | ab0bfd761d1c |
| 23 | r15 | r10 | rbp | r12 | r14 | r13 | r11 | rbx | 0x8e | emitted | emitted | b69a9eae1e85 | b69a9eae1e85 |
| 24 | r13 | r10 | rbp | r11 | r12 | r14 | r15 | rbx | 0x8d | exit-offset-mismatch | emitted | - | 2c0000ffc007 |
| 25 | r14 | r12 | r11 | r15 | rbp | r10 | r13 | rbx | 0x8e | emitted | emitted | d2f7c5430f73 | d2f7c5430f73 |
| 26 | rbx | r12 | r14 | r10 | r11 | rbp | r15 | r13 | 0x8d | exit-offset-mismatch | emitted | - | 3eb8f40d26e9 |
| 27 | r14 | r12 | r10 | r15 | r11 | r13 | rbx | rbp | 0x8d | exit-offset-mismatch | emitted | - | c9ed64b2ce7e |
| 28 | rbp | r12 | rbx | r14 | r13 | r15 | r11 | r10 | 0x8e | emitted | emitted | 4dbc6b3ddd86 | 4dbc6b3ddd86 |
| 29 | r14 | r11 | rbx | r12 | r15 | rbp | r10 | r13 | 0x8e | emitted | emitted | 8e4c458090a8 | 8e4c458090a8 |
| 30 | r14 | r13 | rbp | rbx | r10 | r11 | r15 | r12 | 0x8d | exit-offset-mismatch | emitted | - | 8f2223aeca12 |
| 31 | r12 | r13 | rbx | rbp | r14 | r11 | r15 | r10 | 0x8e | emitted | emitted | 25536e783774 | 25536e783774 |
| 32 | r10 | r12 | r15 | r14 | r13 | rbx | r11 | rbp | 0x8e | emitted | emitted | 4aa430c3eb30 | 4aa430c3eb30 |
| 33 | r12 | rbp | r11 | r14 | r10 | rbx | r15 | r13 | 0x8d | exit-offset-mismatch | emitted | - | 94d8f28d3bee |
| 34 | r13 | r14 | rbp | r10 | r12 | r15 | rbx | r11 | 0x8d | exit-offset-mismatch | emitted | - | c57a014e6efe |
| 35 | r10 | r13 | rbp | r14 | rbx | r11 | r12 | r15 | 0x8d | exit-offset-mismatch | emitted | - | aa8fdbe72149 |
| 36 | rbx | r11 | r15 | r13 | r12 | r10 | rbp | r14 | 0x8e | emitted | emitted | 4ba8f7f59de9 | 4ba8f7f59de9 |
| 37 | r12 | rbp | r11 | r14 | rbx | r15 | r13 | r10 | 0x8d | exit-offset-mismatch | emitted | - | 4addac35c4e0 |
| 38 | r10 | r12 | rbp | rbx | r14 | r13 | r15 | r11 | 0x8d | exit-offset-mismatch | emitted | - | 7957d4367b53 |
| 39 | r13 | rbp | r14 | r11 | r15 | r10 | r12 | rbx | 0x8d | exit-offset-mismatch | emitted | - | 06e0aec018fa |
| 40 | rbx | r11 | r13 | r12 | r10 | r14 | rbp | r15 | 0x8e | emitted | emitted | dae165901b65 | dae165901b65 |
| 41 | rbx | r15 | r13 | r11 | r14 | r12 | rbp | r10 | 0x8d | exit-offset-mismatch | emitted | - | e0490b0f71eb |
| 42 | rbp | r13 | r15 | r10 | r12 | r14 | rbx | r11 | 0x8d | exit-offset-mismatch | emitted | - | 233608f9f06c |
| 43 | r15 | rbx | r10 | r13 | r14 | r12 | r11 | rbp | 0x8e | emitted | emitted | f7c519dfd199 | f7c519dfd199 |
| 44 | rbx | r10 | r14 | r12 | r15 | r13 | rbp | r11 | 0x8e | emitted | emitted | 1d82ec7934a1 | 1d82ec7934a1 |
| 45 | rbp | r10 | r15 | r12 | r11 | r14 | r13 | rbx | 0x8e | emitted | emitted | c070ca5d6bd9 | c070ca5d6bd9 |
| 46 | rbx | r13 | rbp | r14 | r10 | r12 | r15 | r11 | 0x8d | exit-offset-mismatch | emitted | - | b92b9684be42 |
| 47 | r13 | rbx | r14 | r10 | rbp | r15 | r11 | r12 | 0x8e | emitted | emitted | be4553fc2117 | be4553fc2117 |
| 48 | r12 | r15 | rbx | rbp | r13 | r14 | r10 | r11 | 0x8f | exit-offset-mismatch | emitted | - | 90342ffabf24 |
| 49 | r11 | r12 | r10 | rbx | r13 | r15 | rbp | r14 | 0x8e | emitted | emitted | 96c2ce4e77dd | 96c2ce4e77dd |

### `schedule_reordering`

- Assembled: 50/50; 0 assembly failures; `ret` stays `0x8e` for all, so the
  generated query equals the frozen query and both arms are identical.
- Frozen (and generated) arm: 41/50 emitted (82.0%), 9/50 refused (18.0%), all
  `outer-composition-refused`. The emitter re-identifies the loop shape after
  certain tail moves (a refused sample reports `direction=down counter=RBX`
  instead of the outer loop), so this is an order-sensitivity of the route, not
  a semantics failure.
- Emitted answers: **2 distinct hashes** — the golden `ac6c4c0e…` (27 answers,
  169177 B) and `2e636a1e…` (14 answers, 148434 B). There are no singleton
  emitted answers: every emitted answer is byte-identical to at least one
  other variant. All carry the closing body marker.
- The 9 refusals are all walks that move the accumulator-rotation tail
  (`mov r14,r15`, `mov r13,r14`, `cmp r10,rdi`) or cross it.

| # | kind | moves | trimmed ret | frozen | generated | answer (12) |
|---|---|---|---|---|---|---|
| 00 | single | 1 | 0x8e | outer-composition-refused | outer-composition-refused | - |
| 01 | single | 1 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 02 | single | 1 | 0x8e | emitted | emitted | 2e636a1e8eb4 |
| 03 | single | 1 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 04 | single | 1 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 05 | single | 1 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 06 | single | 1 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 07 | single | 1 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 08 | single | 1 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 09 | single | 1 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 10 | single | 1 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 11 | single | 1 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 12 | single | 1 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 13 | single | 1 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 14 | walk | 2 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 15 | walk | 6 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 16 | walk | 7 | 0x8e | outer-composition-refused | outer-composition-refused | - |
| 17 | walk | 9 | 0x8e | emitted | emitted | 2e636a1e8eb4 |
| 18 | walk | 10 | 0x8e | emitted | emitted | 2e636a1e8eb4 |
| 19 | walk | 11 | 0x8e | emitted | emitted | 2e636a1e8eb4 |
| 20 | walk | 12 | 0x8e | emitted | emitted | 2e636a1e8eb4 |
| 21 | walk | 14 | 0x8e | emitted | emitted | 2e636a1e8eb4 |
| 22 | walk | 4 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 23 | walk | 5 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 24 | walk | 6 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 25 | walk | 7 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 26 | walk | 8 | 0x8e | emitted | emitted | 2e636a1e8eb4 |
| 27 | walk | 9 | 0x8e | emitted | emitted | 2e636a1e8eb4 |
| 28 | walk | 10 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 29 | walk | 12 | 0x8e | emitted | emitted | 2e636a1e8eb4 |
| 30 | walk | 13 | 0x8e | emitted | emitted | 2e636a1e8eb4 |
| 31 | walk | 14 | 0x8e | emitted | emitted | 2e636a1e8eb4 |
| 32 | walk | 15 | 0x8e | emitted | emitted | 2e636a1e8eb4 |
| 33 | walk | 16 | 0x8e | emitted | emitted | 2e636a1e8eb4 |
| 34 | walk | 17 | 0x8e | emitted | emitted | 2e636a1e8eb4 |
| 35 | walk | 19 | 0x8e | outer-composition-refused | outer-composition-refused | - |
| 36 | walk | 20 | 0x8e | outer-composition-refused | outer-composition-refused | - |
| 37 | walk | 21 | 0x8e | outer-composition-refused | outer-composition-refused | - |
| 38 | walk | 22 | 0x8e | outer-composition-refused | outer-composition-refused | - |
| 39 | walk | 23 | 0x8e | outer-composition-refused | outer-composition-refused | - |
| 40 | walk | 24 | 0x8e | outer-composition-refused | outer-composition-refused | - |
| 41 | walk | 25 | 0x8e | outer-composition-refused | outer-composition-refused | - |
| 42 | walk | 26 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 43 | walk | 27 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 44 | walk | 28 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 45 | walk | 29 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 46 | walk | 30 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 47 | walk | 31 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 48 | walk | 32 | 0x8e | emitted | emitted | ac6c4c0ed89f |
| 49 | walk | 33 | 0x8e | emitted | emitted | ac6c4c0ed89f |

### `instruction_substitution`

- Assembled: 50/50; 0 assembly failures; all 50 changed layout (`text` and
  `ret` grow).
- Frozen arm: 0/50 emitted. 26 `exit-offset-mismatch` and 24
  `refused-by-structure` (the latter report that the frozen exit `0x84` is not
  the epilogue entry, e.g. `0xaa is "mov", not a pop`).
- Generated arm: 12/50 emitted (24.0%), 38/50 refused, all
  `outer-composition-refused`. **All 12 emitted variants are xor-only; all 38
  lea-containing variants refuse at close** because the inserted `add`s change
  the decoded outer/inner operand structure ("the two inner operand indices do
  not have a constant sum: expected two inner operand loads, decoded 1").
- Emitted answers: 12 answers, **7 distinct hashes** in three sizes
  (169234/168962/168905 B); two duplicate groups (5 and 2) and five singletons.
  All carry the closing body marker.
- Interpretation: the `xor` → `mov` substitution is layout-only and recovers
  under the generated query; the `lea` → `mov`/`add` substitution is
  semantically valid (harness passes) but not composable by the current
  outer-composition mechanism.

| # | substitutions | text | trimmed ret | frozen | generated | generated answer (12) |
|---|---|---|---|---|---|---|
| 00 | xor+xor+xor+lea+lea | 0xbc | 0xb7 | refused-by-structure | outer-composition-refused | - |
| 01 | xor+xor+xor+lea+lea | 0xbc | 0xb7 | refused-by-structure | outer-composition-refused | - |
| 02 | xor+xor+lea+lea | 0xb8 | 0xb3 | exit-offset-mismatch | outer-composition-refused | - |
| 03 | xor+lea | 0xa9 | 0xa4 | refused-by-structure | outer-composition-refused | - |
| 04 | lea | 0x9e | 0x99 | exit-offset-mismatch | outer-composition-refused | - |
| 05 | xor+xor+lea | 0xad | 0xa8 | refused-by-structure | outer-composition-refused | - |
| 06 | xor+xor | 0x9b | 0x96 | refused-by-structure | emitted | d00e6156cac6 |
| 07 | xor+xor+xor+xor | 0xa3 | 0x9e | exit-offset-mismatch | emitted | 5a89e25575e8 |
| 08 | xor+xor | 0x9b | 0x96 | refused-by-structure | emitted | d00e6156cac6 |
| 09 | xor+xor+lea+lea | 0xb8 | 0xb3 | exit-offset-mismatch | outer-composition-refused | - |
| 10 | xor+xor+lea+lea | 0xb8 | 0xb3 | exit-offset-mismatch | outer-composition-refused | - |
| 11 | xor+xor+lea+lea | 0xb8 | 0xb3 | exit-offset-mismatch | outer-composition-refused | - |
| 12 | xor+xor+lea | 0xad | 0xa8 | refused-by-structure | outer-composition-refused | - |
| 13 | xor+xor+xor | 0x9f | 0x9a | refused-by-structure | emitted | f6bf4331d78c |
| 14 | xor+xor+xor+lea | 0xae | 0xa9 | exit-offset-mismatch | outer-composition-refused | - |
| 15 | xor+xor | 0x9b | 0x96 | refused-by-structure | emitted | d00e6156cac6 |
| 16 | xor+xor+xor+xor+lea | 0xb2 | 0xad | refused-by-structure | outer-composition-refused | - |
| 17 | xor+xor+xor+lea | 0xb1 | 0xac | exit-offset-mismatch | outer-composition-refused | - |
| 18 | xor+xor+lea | 0xad | 0xa8 | refused-by-structure | outer-composition-refused | - |
| 19 | xor+xor+lea | 0xad | 0xa8 | refused-by-structure | outer-composition-refused | - |
| 20 | lea | 0xa1 | 0x9c | exit-offset-mismatch | outer-composition-refused | - |
| 21 | xor | 0x97 | 0x92 | exit-offset-mismatch | emitted | a3ce9cdebb12 |
| 22 | xor+xor+lea | 0xad | 0xa8 | refused-by-structure | outer-composition-refused | - |
| 23 | xor+xor+xor+lea | 0xb1 | 0xac | exit-offset-mismatch | outer-composition-refused | - |
| 24 | xor+xor+xor+lea+lea | 0xbc | 0xb7 | refused-by-structure | outer-composition-refused | - |
| 25 | xor+lea | 0xa5 | 0xa0 | refused-by-structure | outer-composition-refused | - |
| 26 | xor+xor+lea | 0xa6 | 0xa1 | exit-offset-mismatch | outer-composition-refused | - |
| 27 | xor+xor+lea+lea | 0xb8 | 0xb3 | exit-offset-mismatch | outer-composition-refused | - |
| 28 | xor+xor+xor+xor+lea | 0xb5 | 0xb0 | refused-by-structure | outer-composition-refused | - |
| 29 | xor+xor | 0x9b | 0x96 | refused-by-structure | emitted | d00e6156cac6 |
| 30 | xor+xor+xor | 0x9f | 0x9a | refused-by-structure | emitted | 4d4f39df332a |
| 31 | xor+xor | 0x9b | 0x96 | refused-by-structure | emitted | d00e6156cac6 |
| 32 | xor+xor+lea | 0xa6 | 0xa1 | exit-offset-mismatch | outer-composition-refused | - |
| 33 | xor+lea | 0xa9 | 0xa4 | refused-by-structure | outer-composition-refused | - |
| 34 | xor+xor+xor | 0x9f | 0x9a | refused-by-structure | emitted | 6c96d0916664 |
| 35 | xor+xor+xor+lea | 0xb1 | 0xac | exit-offset-mismatch | outer-composition-refused | - |
| 36 | xor+xor+xor+xor | 0xa3 | 0x9e | exit-offset-mismatch | emitted | f0d3797054e9 |
| 37 | xor+xor+xor+xor+lea | 0xb5 | 0xb0 | refused-by-structure | outer-composition-refused | - |
| 38 | xor+xor+lea | 0xad | 0xa8 | refused-by-structure | outer-composition-refused | - |
| 39 | xor+xor+lea | 0xaa | 0xa5 | exit-offset-mismatch | outer-composition-refused | - |
| 40 | xor+lea+lea | 0xb4 | 0xaf | exit-offset-mismatch | outer-composition-refused | - |
| 41 | xor+xor+lea | 0xaa | 0xa5 | exit-offset-mismatch | outer-composition-refused | - |
| 42 | xor+xor+xor+xor+lea+lea | 0xc0 | 0xbb | exit-offset-mismatch | outer-composition-refused | - |
| 43 | xor+xor+xor | 0x9f | 0x9a | refused-by-structure | emitted | 4d4f39df332a |
| 44 | xor+xor+lea | 0xa6 | 0xa1 | exit-offset-mismatch | outer-composition-refused | - |
| 45 | xor+xor+xor+lea | 0xae | 0xa9 | exit-offset-mismatch | outer-composition-refused | - |
| 46 | xor+xor+lea | 0xa6 | 0xa1 | exit-offset-mismatch | outer-composition-refused | - |
| 47 | xor+xor+lea | 0xaa | 0xa5 | exit-offset-mismatch | outer-composition-refused | - |
| 48 | xor+xor+lea | 0xaa | 0xa5 | exit-offset-mismatch | outer-composition-refused | - |
| 49 | xor+xor+lea+lea | 0xb8 | 0xb3 | exit-offset-mismatch | outer-composition-refused | - |

## Semantics

Five variants per arm per operator (the generated-arm selections are shown),
using the unchanged 128-bit schoolbook `a*b+c` harness. Every run prints
`cases=1455 failures=0` / `SEMANTICS_PASS`.

| operator | generated-arm selected indices | result |
| --- | --- | --- |
| `register_permutation` | 0, 1, 2, 3, 4 | all pass |
| `schedule_reordering` | 1, 0, 2, 3, 4 | all pass |
| `instruction_substitution` | 6, 0, 1, 2, 3 | all pass |

The frozen-arm selections (`register_permutation` 2,0,1,3,4;
`schedule_reordering` 1,0,2,3,4; `instruction_substitution` 0,1,2,3,4) also all
pass. For substitution this includes refused variants, so the refusals are
shape/route refusals, not arithmetic failures.

## Honest interpretation and limits

- **Emission-level only, no kernel verdict.** No HOL ran; every emitted answer
  is a candidate, not a checked theorem. Adjudication remains pending on
  memory.
- **The generated-query arm is not an official pass@1.** It re-derives two
  numerals the frozen statement fixed from the sealed byte layout; the theorem,
  ABI, memory and arithmetic postcondition are unchanged. It does not itself
  prove anything.
- **The independence and equivalence checks were not weakened to reach 50.**
  Reordering uses only proved-independent moves; substitution uses only
  proved-dead-flag sites. All 50 assembled in each operator with zero assembly
  failures and zero label/target changes.
- **Order sensitivity is an emitter property, not a semantics result.** 9
  reorderings and all 38 lea-containing substitutions are semantically correct
  (harness passes) but refused at close because the emitter's decoded loop
  shape changes.
- **Answers are not unique.** Reordering collapses to two byte-identical groups;
  substitution yields seven distinct answers among twelve emissions. This is
  reported rather than treated as a defect.
- No network access; no query/object/golden/proof edit; no `.bench/ml_files/**`
  and no `math/big mulAddVWW` was touched.

## Files

- `experiment_xcii464_generate_variants` (native; `src/bin/experiment_xcii464_generate_variants.rs`, `src/tools/generate_variants.rs`) — deterministic three-operator generator/runner. The Python prototypes `generate_variants.py` and `asm_mutations.py` are retired in `research/rust-port-deletions.json`.
- `manifest.json` — `operators.{register_permutation,schedule_reordering,
  instruction_substitution}`; each has its own generated metadata, `variants`
  (role map / operation list / substitution site list, object and query
  hashes, decoded layout) and `arms.{frozen_query,generated_query}` (counts,
  rates, refusal classes, per-variant results, semantics).
- `README.md` — this file.

## Reproduce

From the repository root:

```sh
target/debug/experiment_xcii464_generate_variants
```

This rebuilds everything under `.bench/xcii464/` and
`.bench/s2n-bignum/x86/generic/` (new `bignum_madd_xcii464_*` names only) and
rewrites `manifest.json`. It runs 300 emitter invocations (3 operators × 50
variants × 2 arms, ~140 MB RSS each, no `tools/cap.sh` needed) and 30 small
harness builds. It runs no HOL and no `cargo`. Re-running reproduces the
manifest byte-for-byte (verified).

Inspect the operators:

```sh
jq -r '.operators_order[] as $name | ["frozen_query","generated_query"][] as $arm | .operators[$name].arms[$arm] as $a | "\($name) \($arm) \($a.emitted) \($a.refused) \($a.refusal_class_counts)"' research/experiments/xcii464/manifest.json
```

The verbatim run transcript, harness outputs, hashes and `git status` are in
`research/receipts/xcii464-register-mutations.md`.
