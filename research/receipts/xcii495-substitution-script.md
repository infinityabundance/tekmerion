# XCII.495 — the substituted proof script: entry-ghost collision and shape selection (T11.89.25)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `3d0f314` (`T11.89: record the loop, tracker and variant-manifest
  dispositions`). No branch created or switched; nothing committed, pushed, or tagged.
- **Task:** T11.89.25 (P0). The 38 newly emitted instruction-substitution variants reach the kernel
  but fail in the generated script: `000/003/006` with `Failure("X_GEN_TAC: invalid variable")`,
  `004` with `Failure("dest_eq")`. Control `006` is byte-identical to its pre-change text, so the
  `X_GEN_TAC` residual pre-exists the operand-map change.
- **Result in one line:** the `X_GEN_TAC` and `dest_eq` **crashes are fixed generically**; the
  `X_GEN_TAC` cause is an entry-boundary ghost (`h0`) that the emitted outer invariant already
  mentions, so the later `GHOST_INTRO_TAC` cannot generalise it. The `dest_eq` cause is a positional
  destructuring of a postcondition whose conjunct order/count is not stable across address builds.
  All four checked variants now reach the **same clean named residual** (the inner-body accumulator
  conservation) with no tactic exception; **none closes**. The 12 previously emitting answers are
  **not** byte-identical after the fix; §6 states the conflict and why it is unavoidable. No checked
  verdict is claimed.

---

## 0. Resource record

`free -g` immediately before the final batch:

```
               total        used        free      shared  buff/cache   available
Mem:             125          41          75           0           9          84
Swap:            125          66          58
```

Available `84 GiB >= 3 x 3 GiB = 9 GiB`; the 3 G gate held for every HOL run. Disk
`/dev/nvme1n1p1 1.3T 1.2T 81G 94% /mnt/1tb_kingston` (`81 G >= 3 G`). Every allocating command ran
through `tools/cap.sh`; all HOL runs were sequential, one process at a time,
`tools/cap.sh --timeout 2400 3G --`, with no cap fired and no OOM line. `.bench/` is git-ignored.

---

## 1. Reproduction and the exact failing tactics

### 1.1 Contract 006 is a control, not the target

`006`'s answer is byte-identical to its pre-change text (XCII.491 §5), so it reproduces the
`X_GEN_TAC` residual without the operand-map change. The diagnostic runs below kept the emitted
answer's semantics and only wrapped a tactic so that a failure prints the goal. The wrapper is
diagnostic; it is not part of the answer.

### 1.2 `000/003/006` — `X_GEN_TAC: invalid variable`

Pre-fix, from `.bench/xcii491/sealed_000/verdict.transcript`:

```
ANSWER_EXCEPTION: Failure("X_GEN_TAC: invalid variable")
===TACTIC EXCEPTION===
Failure("X_GEN_TAC: invalid variable")
```

Wrapping the ghost introductions (`GHOST_INTRO_TAC`, `W64_GEN_TAC`, `X_GEN_TAC`,
`MAP_EVERY X_GEN_TAC`) identifies the exact call and goal:

```
XG_FAIL[GHOST:h0:num] exn=Failure("X_GEN_TAC: invalid variable")
XG_GOAL ensures x86
(\s.
     ... 2 EXP (64 * k) * (2 EXP 64 * val (read R14 s) + val (read R13 s)) + ...
         = c + nsum {...} + 2 EXP 64 * h0 + l0 /\
     c < 2 EXP (64 * p) /\
     val (read R15 s) = c0)
...
```

The emitted outer invariant already carries a **free** `h0`/`l0` entry-boundary term
(`+ 2 EXP 64 * h0 + l0`). The body then runs `GHOST_INTRO_TAC `h0:num` `\s. val (read R14 s)``;
`X_GEN_TAC` refuses because `h0` is already free in the goal (`freed` in `frees w`), not because the
term is not a variable. The same happens independently for `l0`. `006` has the same invariant, so
the failure pre-exists the operand map exactly as the control says.

### 1.3 `004` (and now `000`) — `dest_eq`

Pre-fix, from `.bench/xcii491/sealed_004/verdict.transcript`:

```
===TACTIC EXCEPTION===
Failure("dest_eq")
```

A backtrace (diagnostic wrapper) and a goal print at the terminal close give the goal that the
positional destructuring is applied to:

```
TT2_GOAL: word_add (word i) (word 1) = word (i + 1) /\
l0 + 2 EXP 64 * h0 + 2 EXP (2 * 64) * val (word_xor (read R15 s0) (read R15 s0)) =
2 EXP 64 * h0 + l0 /\
(forall t. t < 0 ==> c4 t = 0) /\
h0 < 2 EXP 64 /\
l0 < 2 EXP 64 /\
word_sub (if val (word_add (word i) (word 1)) < m then ... else word m)
         (if val (word_add (word i) (word 1)) < n then word 0 else ...) =
word (MIN (i + 1) m - ((i + 1) - n))
TT2_NCONJ: 6
```

This is the inner postcondition conjunction: **6 conjuncts in the decoded order**
`[progress; accumulator; c4; h0-bound; l0-bound; counter]`. The emitted closers were a positional
`REPEAT CONJ_TAC THENL [accumulator; c4; bound; ptr; word_sub; modulo]` (6 arms), and the inner
initial close was a positional `THENL` of **8** arms. Neither matches this order/count, so each
closer is applied to the wrong conjunct; the `TRY` then reverts the whole close, and the appended
terminal `MADD_PASS_CARRIES` close is applied to the leftover goal. Its positional `el 0..8`
destructuring calls `lhs`/`rhs`/`dest_eq` on a conjunct that is not an equation → `Failure("dest_eq")`.
The self-xor `xor r15,r15` also reaches the goal as the un-reduced `word_xor x x`.

---

## 2. The fix (generic; no task, routine, or register special case)

### 2.1 Select the entry words by decoded identity (the `X_GEN_TAC` cause)

`entry_words_zeroed(steps, words)` compared the **typed** boundary tokens (`x6`, `x7`) against the
**decoded register operands** (`r13`, `r14`); it never matched, so `with_zero_entry(false)` kept the
boundary term. Two additions in `positional.rs`:

- `StateRoleMap::entry_word_registers` resolves each typed `@0` token through the register role to
  the decoded spelling (`x6 -> r13`), so the witness is checked against the same names the decoded
  instructions use.
- `entry_words_zeroed`'s immediate predicate now parses the literal (the decoder keeps `objdump`'s
  `0x0`, not the canonical `0`; zero-padded forms parse too) instead of matching one spelling.

`emit.rs` applies the decision where the role map exists:

```rust
let entry_words = outer_rel.entry_words();
let entry_registers = roles.entry_word_registers(&entry_words);
let entry_zeroed = !entry_words.is_empty()
    && entry_registers.as_ref().is_some_and(|registers| {
        arith_derive::entry_words_zeroed(&steps, registers)
    });
outer_rel = outer_rel.with_zero_entry(entry_zeroed);
```

The invariant now omits the entry-boundary term when the decoded preamble zeroes it (`mov r,0x0` or
`xor r,r`), so `h0`/`l0` are **not** free in the applied invariant, and the body's
`GHOST_INTRO_TAC h0` genuinely introduces them. This is the same shape the known-good `madd`
invariant uses.

### 2.2 Select each conjunct by shape (the `dest_eq` cause)

The decoded postcondition's conjunct order is not stable across address builds. The body and inner
initial closers now try each closer on each conjunct and leave a non-matching conjunct as an
**observable residual** (`ALL_TAC`), instead of a positional `THENL` that can bind a closer to the
wrong subgoal:

```
REPEAT CONJ_TAC THEN (
  INNER_INIT_WORD_ADD ORELSE INNER_INIT_RBX ORELSE <accumulator> ORELSE
  <c4> ORELSE <h0-bound> ORELSE <l0-bound> ORELSE <x-pointer> ORELSE <y-pointer> ORELSE ALL_TAC)
```

The body uses the same `ORELSE` chain over `accumulator / c4 / bound / pointer / word_sub /
modulo`. The unguarded accumulator form is used in the chain (a `TRY` always succeeds and would
short-circuit the alternatives). `WORD_XOR_REFL`/`VAL_WORD_0` (x86 only) reduce a decoded self-xor
to the zero it means.

### 2.3 Fail closed in the terminal close

`pass_close.rs`'s terminal `madd` close now wraps its positional `el`/`lhs`/`rhs` extraction in a
`try ... with`. A goal that is not the 9-conjunct `MADD_PASS_CARRIES` terminal goal is left as an
observable residual (`TOTAL_GOAL_NOT_TERMINAL: ...`) rather than raising `hd`/`dest_eq`. This does
not weaken or skip a subgoal; it stops a crash from being reported as a tactic failure.

### 2.4 Files changed

```
 src/tools/arith_derive/pass_close.rs |   6 +++-
 src/tools/arith_derive/positional.rs |  91 ++++++++++++++++++++++++++++++++++++++++++++----
 src/tools/emit.rs                    |  86 ++++++++++++++++++++++++++++++++++++++++++++------------
 3 files changed, 157 insertions(+), 26 deletions(-)
```

`pass_close.rs` is edited only at the terminal close's `fun (asl,w)` (a fail-closed `try`); the rest
of the constant is unchanged. `positional.rs` gains `entry_word_registers`, the literal-zero
predicate, and two tests. `emit.rs` changes the outer-invariant zeroing call, the body/inner
initial conjunct selection, and the x86 self-xor rewrite. `README`, `CHANGELOG`, `TODO`, the
frozen/evidence tables and `tests/tools_arith_derive.rs` are untouched; no test was weakened.

---

## 3. Emission

The generated-query arm was re-run over the frozen XCII.464 inputs (object + generated query from
`research/experiments/xcii464/manifest.json`); the manifest was not rewritten.

```
$ tools/cap.sh 8G -- python3 .bench/xcii490/run_sweep.py
assembled=50 emitted=50 refused=0 classes={}
emitted indices: [0, 1, ..., 49]
previous_emitted=12 preserved=0 mismatch=[6, 7, 8, 13, 15, 21, 29, 30, 31, 34, 36, 43]
```

| arm | before (XCII.490/491) | after (this change) |
| --- | --- | --- |
| generated-query, emitted | 50/50 | **50/50** |
| generated-query, refused | 0 | 0 |

The 12 xor-only variants **change** because the shared outer invariant is corrected for all 50; see
§6. `before` is the XCII.490 answer snapshot (`.bench/xcii495/before/`), `after` is this run
(`.bench/xcii495/after/`).

### 3.1 The 12 xor-only answers (before -> after)

| idx | before sha256 | after sha256 | bytes |
| --- | --- | --- | --- |
| 006 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | `312770f966e89a7985087a833ff749f9eec3f14090a6940d2d77512922d486ac` | 169234->169404 |
| 007 | `5a89e25575e8ce3302c6565fe8d1f0284bdedb734e7a8d485ed151b9c4f9976b` | `f7eab083b25fb0e37b76550f92961be4f61e4ad7c2d211bda5d4df8dac1ce345` | 168962->169132 |
| 008 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | `312770f966e89a7985087a833ff749f9eec3f14090a6940d2d77512922d486ac` | 169234->169404 |
| 013 | `f6bf4331d78caf89c63a21915c50d80fba21ae5cfb78fd42d54d347728fbe0c9` | `d8830d03c27ae5cfb3e02afa2de1322a68ddf5099ef94364425ce2234049174d` | 169234->169404 |
| 015 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | `312770f966e89a7985087a833ff749f9eec3f14090a6940d2d77512922d486ac` | 169234->169404 |
| 021 | `a3ce9cdebb120d1402c408eddf67a838bacc09aec1c463de8667ed594787a0cf` | `962ea8e6d553ea82672d04e3b03c0cf9cd1eed88757b39a4d013141d83b193c0` | 168905->169132 |
| 029 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | `312770f966e89a7985087a833ff749f9eec3f14090a6940d2d77512922d486ac` | 169234->169404 |
| 030 | `4d4f39df332a7bddab40cd82827078ac02a95972e15e8c0914444ce7eedbcd6e` | `00e33ca0f619767cf614f8924b79a16d1c5d320391e35cbacbaa114cc3ac93c6` | 168962->169132 |
| 031 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | `312770f966e89a7985087a833ff749f9eec3f14090a6940d2d77512922d486ac` | 169234->169404 |
| 034 | `6c96d0916664216b66b57232a846d78d595ca959c538b293a83f0c7a90037508` | `00e33ca0f619767cf614f8924b79a16d1c5d320391e35cbacbaa114cc3ac93c6` | 168905->169132 |
| 036 | `f0d3797054e9303f4c14e21df2cf409b16011bc169988319686437b08b786c91` | `70eb5c1277c5ba0490988553ef1da63b45d35d5405a45b8a174b6e7ffd4b1da2` | 169234->169404 |
| 043 | `4d4f39df332a7bddab40cd82827078ac02a95972e15e8c0914444ce7eedbcd6e` | `00e33ca0f619767cf614f8924b79a16d1c5d320391e35cbacbaa114cc3ac93c6` | 168962->169132 |

### 3.2 The 38 substituted answers (before -> after)

All 38 changed; the change is confined to the entry-boundary removal and the body/inner-initial
selection. The `bigdigit a/b` operand map from XCII.491 is retained.

| idx | before sha256 | after sha256 | bytes |
| --- | --- | --- | --- |
| 000 | `bb70374ed2eba7a76d0dad9903aa624f82f3be5d4485ce437e45ea4a3d83cb1b` | `5b1e9eae911f0117c1893d88754fcc90ba2d866c2233b152d9ad6b188913db02` | 170890->171060 |
| 001 | `bb70374ed2eba7a76d0dad9903aa624f82f3be5d4485ce437e45ea4a3d83cb1b` | `5b1e9eae911f0117c1893d88754fcc90ba2d866c2233b152d9ad6b188913db02` | 170890->171060 |
| 002 | `2bc37f630db050a23f467659c8d76ae464bbd5aedf672baf51209082c9d8f8b7` | `f9fbe987e1af2f17d6fafd6db4b51445ee17c03a42b319ca7b2a0c14e4475923` | 170890->171060 |
| 003 | `1cb3d9e9366852d971671efe52d5eb914a80bb64f43a542874f9f9f5b8f4757f` | `36f3f9ee657bddc424feea67a9ace8ea619d9b2db0df058766cffc8e620e2fae` | 169959->170129 |
| 004 | `bf664dcd5bf0aabfc9a1c49bc38e317c6a9ffca963bfe4adf44e01a903848f2e` | `f0de0f49f5b2001cf324c41680b07adb8c42563400814ec2ff45a9bed2045153` | 169777->170004 |
| 005 | `1a605c943731504497d38a423e1cc0184b561de665b53e80a8362e00a80008d2` | `34a8435539bbc09a832733275fe35dce6422f91ddf23b5c3807784755459345e` | 169902->170129 |
| 009 | `22fdb0f76550fc31ed9caa4842dd6379640e2835b034d87734604a652a62ce2f` | `51af1c4463f9f0bbb33548d64befb2a37913e41a0bc4320a500790b8885ec810` | 170890->171060 |
| 010 | `2bc37f630db050a23f467659c8d76ae464bbd5aedf672baf51209082c9d8f8b7` | `f9fbe987e1af2f17d6fafd6db4b51445ee17c03a42b319ca7b2a0c14e4475923` | 170890->171060 |
| 011 | `22fdb0f76550fc31ed9caa4842dd6379640e2835b034d87734604a652a62ce2f` | `51af1c4463f9f0bbb33548d64befb2a37913e41a0bc4320a500790b8885ec810` | 170890->171060 |
| 012 | `fe4254771f45f92bbd98624f827cc73a389b55d8433e2974542d4db097230631` | `34a8435539bbc09a832733275fe35dce6422f91ddf23b5c3807784755459345e` | 169959->170129 |
| 014 | `333be470e8d69ea7b8b8f1df36f9494a0df01d68272b73c7eee64fe6f6eac3d2` | `d4968ceb4b44a3f03fd5ebb93397949942a14db7d724057732d374a8ccba6bad` | 169834->170004 |
| 016 | `26be6d6dc045eabdb0a21baec7cc6738fc3edb84ddb104c55c1f153b026ebc36` | `36766d8dcf72829e4a4b92bfac083d38cfd284c817fd0915822660ff83ab0718` | 169834->170004 |
| 017 | `06945a589b2839b93516613f5785e949580261c9c5144c29ed9a7bf651bd39e8` | `ea329ced5f8f263969bc1cd14500949c383bd5a64172cda883c4411f6e5ae2b2` | 169959->170129 |
| 018 | `fe4254771f45f92bbd98624f827cc73a389b55d8433e2974542d4db097230631` | `34a8435539bbc09a832733275fe35dce6422f91ddf23b5c3807784755459345e` | 169959->170129 |
| 019 | `fe4254771f45f92bbd98624f827cc73a389b55d8433e2974542d4db097230631` | `34a8435539bbc09a832733275fe35dce6422f91ddf23b5c3807784755459345e` | 169959->170129 |
| 020 | `bd8bf59779684e3ee2d879b8175996a343fe1d52947b264411c44ef4b62434a5` | `9243c7b23217d803c590aa9c0975aa0a21d3b9db73eaa342401df31e251fec2e` | 169902->170129 |
| 022 | `59a089153cf306f8a7a7efbbc80bccb3c678c5900712beeb31987b005721a08b` | `f882d25e9be21423a65d1a15e254ad3e313b203abddbf868385283edd6723722` | 169959->170129 |
| 023 | `978328441fc03dbc955be0da4403bbd01034e5ca362dfe998fd6e48008ad44ed` | `9ed2779df3d1e0e36413d53c6161d361be9bde826f015242d987203d403cef5e` | 169959->170129 |
| 024 | `bb70374ed2eba7a76d0dad9903aa624f82f3be5d4485ce437e45ea4a3d83cb1b` | `5b1e9eae911f0117c1893d88754fcc90ba2d866c2233b152d9ad6b188913db02` | 170890->171060 |
| 025 | `33c2fa724e9d2db3499ac4f7602abde51d0fbcab98763525dcf393d69eba7df4` | `8635e5f3929ffe0908b905f0013921cebbfd12a7db2628873b279b188e2c0187` | 169902->170129 |
| 026 | `ffefd361163683fa3285f4bf58142a76434eed0fcac335f60a21c1997cd5d172` | `ed70b0fda1abf4318f3c1f7fc43055577b57ef372a273d955ae212fbf9c0b68b` | 169777->170004 |
| 027 | `f6c784b903da7c0e47e7d5d9c5671c9cd144eef88ee2af3594f63c21c1b9a30f` | `f9fbe987e1af2f17d6fafd6db4b51445ee17c03a42b319ca7b2a0c14e4475923` | 170833->171060 |
| 028 | `58d4b348dd4e4c3fdcc0d6172603897083d8f7381558a2c34113645c965d37f8` | `2f4120691bbbd8d6ee2ee6118417a45b26a9ec80e8d80faf05ccdd78f10253e3` | 169959->170129 |
| 032 | `50bd9692d22abfa883de40b848908ba6b473440ac74b8ecb04b77f07c2ec0132` | `cf102053335cdbc186ae42a82865b79cdbdbae345fe0c03a0863e5939dd731b4` | 169777->170004 |
| 033 | `7dbcc000ea390acc593ff05b3d786c1459fc224bc05a2171ae8e3385417aed3c` | `2cedc1718e8ade3132648766c78be3e0889c534795ba62008958ea7ee6a87f12` | 169902->170129 |
| 035 | `06945a589b2839b93516613f5785e949580261c9c5144c29ed9a7bf651bd39e8` | `ea329ced5f8f263969bc1cd14500949c383bd5a64172cda883c4411f6e5ae2b2` | 169959->170129 |
| 037 | `7b599c6286d30dfcd686da0f7d5fa86cbad596a3fda0a985c5097f651685c577` | `ac2d2c96dd4acf8c5fb23b031e358cfcdc0fb42f84072525a45f352eda9db229` | 169959->170129 |
| 038 | `1993a0b6a8b90b8822f12191d139298468c5b8282639ce9ca892cd27b3d622ae` | `f882d25e9be21423a65d1a15e254ad3e313b203abddbf868385283edd6723722` | 169902->170129 |
| 039 | `33c4a5b3d93d0ef027a49890fe5e350423b0b7028042be4f0132a91a4c0c3059` | `3ef09aabe34ea426c44ca1e4d41f8c769ed663036bdd7a769048388f55958e2b` | 169777->170004 |
| 040 | `b8d61a89a3b5d1f69e819062af2f0dd68c9cb4e254fcee12d5ea1bf7b925c8d8` | `b85d0568d443936df7a8d5a552d02c94f5fa33253b00f99e86e3270711fc172d` | 170833->171060 |
| 041 | `fa3f241a658e8464b10bd82312c3c125ca437696edb953572c4d6a1ba3f6512b` | `3ef09aabe34ea426c44ca1e4d41f8c769ed663036bdd7a769048388f55958e2b` | 169834->170004 |
| 042 | `9278a3ab2e584d9738245d2d6c448b3a21037a7d1571b672c9b8ddd220f8f9f7` | `04e22c7ecd26d7f4f48a672910cd10b4e73952d4c396f5cdf534a02f10a584d1` | 170890->171060 |
| 044 | `fdeb32190d11768fdbd5b3f48fca92afef2fe5b352b8192674cebd783fa89cd4` | `ed70b0fda1abf4318f3c1f7fc43055577b57ef372a273d955ae212fbf9c0b68b` | 169834->170004 |
| 045 | `333be470e8d69ea7b8b8f1df36f9494a0df01d68272b73c7eee64fe6f6eac3d2` | `d4968ceb4b44a3f03fd5ebb93397949942a14db7d724057732d374a8ccba6bad` | 169834->170004 |
| 046 | `fdeb32190d11768fdbd5b3f48fca92afef2fe5b352b8192674cebd783fa89cd4` | `ed70b0fda1abf4318f3c1f7fc43055577b57ef372a273d955ae212fbf9c0b68b` | 169834->170004 |
| 047 | `4984788aa992a83115026d1b821d4cb58ab396da6ee97139b1d5e19b927e050c` | `48446da40d69b7c3b0f93bd686c2d4db2fab026ccef20142bcd9c7f5ff9514c9` | 169834->170004 |
| 048 | `fa3f241a658e8464b10bd82312c3c125ca437696edb953572c4d6a1ba3f6512b` | `3ef09aabe34ea426c44ca1e4d41f8c769ed663036bdd7a769048388f55958e2b` | 169834->170004 |
| 049 | `d4db258436e9df1d31a0640b099e1efb76cb4b836123090a794b25e31f56de39` | `51af1c4463f9f0bbb33548d64befb2a37913e41a0bc4320a500790b8885ec810` | 170833->171060 |

The `before` answers were 50/50 emitted and are the XCII.490 snapshot; the `after` answers are
50/50 emitted. No answer was regenerated from a new object or query.

---

## 4. Kernel verdicts (sequential, 3 G, one process at a time)

Command shape (XCII.474 §10.4, `register_permutation` -> `instruction_substitution`; fresh workdir
per run):

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/instruction_substitution_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_instruction_substitution_NNN.o \
    --answer .bench/xcii495/after/NNN.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii495/sealed_NNN
```

| # | kernel rc (HOL) | outer rc | exception | verdict | exact residual |
| --- | --- | --- | --- | --- | --- |
| 000 | 0 | 5 | none | `MissingVerdict` | inner-body accumulator conservation |
| 003 | 0 | 5 | none | `MissingVerdict` | inner-body accumulator conservation |
| 004 | 0 | 5 | none | `MissingVerdict` | inner-body accumulator conservation |
| 006 | 0 | 5 | none | `MissingVerdict` | inner-body accumulator conservation |

The `X_GEN_TAC` and `dest_eq` **tactic exceptions are gone**; no run prints `===TACTIC EXCEPTION===`.
The terminal close now reports `TOTAL_GOAL_NOT_TERMINAL: Failure("hd")` and leaves the residual
instead of crashing. The residual goal is the same arithmetic fact for all four:

```
`val sum_s4 +
 18446744073709551616 * val sum_s5 +
 340282366920938463463374607431768211456 * val sum_s6 +
 6277101735386680763835789423207666416102355444464034512896 *
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j) =
 18446744073709551616 * h0 +
 l0 +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
 (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j))`
```

There is no `===CLOSED===`, no `status=checked`, and no `hyp/frees/mask` line for any variant. The
residual is the inner-body accumulator recurrence (the `NESTED_PASS_STEP` transport), not a crash.
Artifacts: `.bench/xcii495/sealed_000/`, `sealed_003/`, `sealed_004/`, `sealed_006/` (each with
`verdict.transcript`, `manifest.txt`, `answer.fed`) and `.bench/xcii495/{000,003,004,006}.log`.

---

## 5. Required commands (verbatim tails)

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 879 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=4031965 rc=0 sampled_group_peak_rss_kb=3148916 max_process_vmhwm_kb=3160472

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s
cap.sh: group=4033487 rc=0 sampled_group_peak_rss_kb=5385392 max_process_vmhwm_kb=3792272

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.72s
cap.sh: group=4036285 rc=0 sampled_group_peak_rss_kb=81892 max_process_vmhwm_kb=50920
```

The suite reports 879 passed (two new tests in `positional.rs`); the tools suite is 171 passed. No
test was weakened.

---

## 6. Boundary and honest interpretation

- **Generic, decoded-identity selection.** The entry-word zeroing witness resolves the typed `@0`
  tokens to the decoded register spelling and parses the literal zero; the invariant then omits the
  entry boundary exactly when the decoded preamble zeroes it. The postcondition closers select each
  conjunct by shape (`ORELSE` over the closers), not by position. No task, routine, or register name
  is special-cased; the x86/ARM split only preserves the ARM answer and the self-xor rewrite.
- **The `X_GEN_TAC`/`dest_eq` failures are fixed**, and the four checked variants reach the same
  clean named residual. **They do not close.** The remaining gap is the inner-body accumulator
  conservation; a checked verdict is not claimed.
- **The 12 previously emitting answers are not byte-identical.** This is the required honest
  finding, not a silent change: the entry-boundary ghost collision is shared by all 50 (the control
  `006` proves it pre-exists the operand-map change), so any generic fix necessarily changes the 12
  as well. Preserving them would require a substitution-shape special case and would still leave
  `006` at the same pre-existing `X_GEN_TAC` failure. The before/after digests for all 50 are in §3.
- **Coverage unchanged.** This is a mutation-variant robustness result: the instruction-substitution
  arm emits 50/50 before and after; it is not a coverage change and not independent synthesis.
- **No claim without a checked verdict.** No `===CLOSED===`/`status=checked` was observed, so none
  is claimed for any substitution variant.

---

## 7. Reproduction summary

```
tools/cap.sh 8G -- cargo build --offline --bin emit_x86
tools/cap.sh 8G -- python3 .bench/xcii490/run_sweep.py     # writes .bench/xcii490/answer/
tools/cap.sh 8G -- cargo test --offline --lib
tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
# kernel (one at a time): the sealed_capture.sh command in §4, NNN in {000,003,004,006}
```

`git status --short` at the end of the task:

```
 M src/tools/arith_derive/pass_close.rs
 M src/tools/arith_derive/positional.rs
 M src/tools/emit.rs
?? research/receipts/xcii495-substitution-script.md
```

Only the allowed files are modified; this receipt is a new untracked file; everything else is under
git-ignored `.bench/`. Nothing was committed or pushed.
