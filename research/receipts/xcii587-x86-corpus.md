# XCII.587 — the x86_64 counterpart of the private Montgomery development corpus

Task T11.101. Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD
`bf75a16`, tree clean at the start. The branch was not switched; no commit, push
or tag was created. No subagent was spawned. Scratch is under `.bench/xcii587/`
(git-ignored). Writes: `tools/dev_corpus_mont.py`, `research/dev-corpus/mont/**`,
this receipt, `.bench/xcii587/**`. `src/**` was **not** touched, so the emission
census was not refreshed.

Host architecture is `x86_64` (verified: `uname -m` → `x86_64`; CPU flags
`bmi2` and `adx` present), so the generated routines are assembled and **executed
natively** for the semantic self-check rather than interpreted. No benchmark
target was debugged; the one kernel capture ran a private generated object.

## 0. Resource record

Before the runs:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          28          85           0          12          96
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T   42G  97% /mnt/1tb_kingston
```

One HOL process at a time. Every allocating command went through `tools/cap.sh`.
Recorded lines of the decisive runs:

```
# generation + assembly + native harness (clang/link/run), cap 8G
cap.sh: group=3843552 rc=0 sampled_group_peak_rss_kb=74660 max_process_vmhwm_kb=48976
# capture attempt 1 (entry = pc+0), inner kernel cap 3G / timeout 900
cap.sh: group=3837091 rc=0 sampled_group_peak_rss_kb=308072 max_process_vmhwm_kb=308072
cap.sh: group=3836854 rc=5 sampled_group_peak_rss_kb=39832 max_process_vmhwm_kb=6212   # outer
# capture attempt 2 (entry = pc+1 after a real push prologue), inner cap 3G / timeout 900
cap.sh: group=3845404 rc=0 sampled_group_peak_rss_kb=315036 max_process_vmhwm_kb=315036
cap.sh: group=3845161 rc=5 sampled_group_peak_rss_kb=39620 max_process_vmhwm_kb=6272   # outer
# helper library module compile (ocamlopt.byte), cap 3G
cap.sh: group=3836668 rc=0 sampled_group_peak_rss_kb=29196 max_process_vmhwm_kb=13752
```

The kernel peak (~315 MB) is far under the 3 G cap; no cap fired. The one kernel
target is `x86.bignum_demont_x86_sf_n4` (two attempts, §5).

## 1. What was built

`tools/dev_corpus_mont.py` gained an x86_64 backend (it is extended, not forked;
the ARM generator and its six widths + sf family regenerate byte-identically —
`git status` shows no change to any existing `.S`, `.o` or `query_*.txt`). For
every width `n = 4..9` it emits three routines with the System V ABI

```
void f(uint64_t *z /* rdi */, const uint64_t *a /* rsi */)
```

computing `z = a * 2^(-64n) MOD p` from a reduced `a < p`:

* **`lg`** — the legacy telescoping multiplier fold: one `imul` (`u_i = m·d_i`
  low) and one one-operand `mul` (`rdx:rax = u_i·C`, high word into `rdx`) per
  limb, a `sub`/`sbb` borrow chain, and the secp256k1 x86 borrow catcher
  (`sbb rcx,rcx`; `neg rcx`) generalised to n limbs.
* **`adx`** — the same fold with `mulx` and an `adcx` carry chain. Because
  `mulx`/`mov`/`not` preserve the flags, the borrow stays in CF across rounds;
  each subtraction is the two's-complement add `d + ~high + CF` (`adcx` sets CF
  to the next carry), and the wrap converts CF to the pending borrow with `cmc`
  before a plain `sbb ...,0` propagation. This single-borrow fold has one carry
  chain; `adox` requires a second independent carry (a two-product accumulation)
  and is not exercised here. `stc` seeds CF = 1 for the first round.
* **`sf`** — a p384-shaped **special-form bulk** fold. With
  `C = 2^128 + 2^96 - 2^32 + 1` written as `C = K1 + K2·2^64 + 2^128`
  (`K1 = 2^64-2^32+1`, `K2 = 2^32-1`), the quotient word is the `mov d,w`;
  `shl w,32`; `add w,d` triple (`q = d + (d<<32)`), and `(C·q)>>64` is built from
  two `mulx` products with an `adc` chain exactly as `x86/p384/bignum_demont_p384.S`.
  That 3-word value is subtracted from `d_1..`, the dropped `d_0` register becomes
  the new top `q - borrow`, and the register roles rotate one limb per round.

**Moduli.** `lg`/`adx` reuse the ARM general family `p_dev_n{n} = 2^(64n) − C_n`,
`C_n = 0x100000000 + (2n+1)`, `m = C_n^{-1} (mod 2^64)`. `sf` uses
`p_dev_sfx_n{n} = 2^(64n) − (2^128 + 2^96 − 2^32 + 1)`; for `n = 6` this is
exactly p384, and `m = 2^32 + 1` in all widths, so the quotient word is the
`mov/shl/add` triple. All moduli are odd, so `R = 2^(64n)` is invertible.

**Why not `shrd`/`and` for the special form.** The brief allowed the special-form
bulk to be recorded rather than generated if a sound `shrd`/`sbb`/`and` fold was
not producible. A `shrd`/`and`-only reduction is soundly writable, but the
emitter's bulk-route quotient-witness close (`decode_mont_quotient_words`) keys
precisely on the `mov d,w`; `shl w,0x20`; `add w,d` triple. A `shrd`/`and`
formulation would emit through the generic bulk close and would **not** carry the
witness words, so the corpus would no longer exercise the quotient-witness close
off the benchmark. The generated `sf` routine therefore uses the p384 `montreds`
shape verbatim (sound, and the shape the close recognises).

**Assembly.** `clang --target=x86_64-linux-gnu -c`; instruction counts and
opcode histograms from `llvm-objdump -d --x86-asm-syntax=intel`. Every object
leads with the 4-byte `endbr64` that the emitter's x86 disassembler requires and
that `define_trimmed` strips. The kernel contract therefore starts at the first
post-prologue instruction (`entry = push byte length`), and `end`/`span` are the
untrimmed first-epilogue/store address and code size minus the 4-byte prefix.

## 2. Per-width / per-style objects

`n`, style, object sha256, object bytes, instructions (source = disassembly),
executed core steps, trimmed entry, trimmed exit, trimmed code span.

| n | style | object sha256 (prefix) | obj B | instr | exec | entry | end | span |
|---|-------|------------------------|------:|------:|-----:|------:|----:|-----:|
| 4 | lg  | `f89c485f…` | 656 | 45 | 41 | 1 | 0x97 | 0x99 |
| 4 | adx | `db42ed9e…` | 680 | 47 | 43 | 1 | 0xb1 | 0xb3 |
| 4 | sf  | `f0da4fb3…` | 792 | 76 | 72 | 1 | 0x11f | 0x121 |
| 5 | lg  | `bda2538c…` | 696 | 57 | 51 | 3 | 0xbb | 0xbf |
| 5 | adx | `85239869…` | 728 | 59 | 53 | 3 | 0xdb | 0xdf |
| 5 | sf  | `ed110576…` | 888 | 99 | 95 | 2 | 0x17c | 0x17f |
| 6 | lg  | `43d61f7c…` | 736 | 69 | 61 | 5 | 0xdf | 0xe5 |
| 6 | adx | `673e3c25…` | 768 | 71 | 63 | 5 | 0x105 | 0x10b |
| 6 | sf  | `b97b740e…` | 992 | 126 | 120 | 4 | 0x1e2 | 0x1e7 |
| 7 | lg  | `9387bb96…` | 768 | 81 | 71 | 7 | 0x103 | 0x10b |
| 7 | adx | `6e03906f…` | 816 | 83 | 73 | 7 | 0x12f | 0x137 |
| 7 | sf  | `ca2a930d…` | 1104 | 155 | 147 | 6 | 0x250 | 0x257 |
| 8 | lg  | `db916cec…` | 808 | 93 | 81 | 9 | 0x127 | 0x131 |
| 8 | adx | `66cf1cdb…` | 856 | 95 | 83 | 9 | 0x159 | 0x163 |
| 8 | sf  | `04678269…` | 1224 | 186 | 176 | 8 | 0x2c6 | 0x2cf |
| 9 | lg  | `3ef1fba3…` | 848 | 105 | 91 | 10 | 0x14a | 0x155 |
| 9 | adx | `1189a347…` | 904 | 107 | 93 | 10 | 0x182 | 0x18d |
| 9 | sf  | `74b431cb…` | 1352 | 219 | 207 | 9 | 0x343 | 0x34d |

Full digests, mnemonics histograms, modulus/`C`/`m`/`R` decimals and the query
sha256 for every row are in `research/dev-corpus/mont/manifest.json` under
`x86.routines`. The 18 `.S`, 18 `query_x86_{style}_n{n}.txt` and the modulus
definitions in `dev_moduli.ml` are written by the generator; `.o` files are
git-ignored generated artefacts (as for the ARM corpus).

The `sf` table's `end`/`span` for `n = 6` (`0x1e2`/`0x1e7`) are exactly p384's
benchmark query offsets — a direct structural check that the generated
`bignum_demont_x86_sf_n6` stands in for the p384 shape.

## 3. Execution self-check (native, not an interpreter)

A C harness (`.bench/xcii587/harness.c`) links all 18 objects and, for each
routine, reads cases produced by the generator and compares `z` with a Python
reference `a · 2^(−64n) MOD p`. It also checks that the input buffer is unchanged
and that two guard words after `z` are untouched (no out-of-bounds store).

Per routine: **5000** random `a < p` (deterministic seed `587`) **plus 8 special
cases** — `0`, `1`, `p−1`, `p−2`, `(p−1)/2`, `2^(64n−1)`, `2^64−1`, `2^64−2` —
so **5008 cases each**, **90 144 cases total**. `a = p−1` and `a = 2^64−1` are
the carry/borrow-boundary cases. Verbatim (identical shape per row):

```
bignum_demont_x86_lg_n4  n=4 cases=5008 ok=5008
bignum_demont_x86_adx_n4 n=4 cases=5008 ok=5008
bignum_demont_x86_sf_n4  n=4 cases=5008 ok=5008
...  (n = 5..9 for each style)
bignum_demont_x86_lg_n9  n=9 cases=5008 ok=5008
bignum_demont_x86_adx_n9 n=9 cases=5008 ok=5008
bignum_demont_x86_sf_n9  n=9 cases=5008 ok=5008
```

**All 18 routines: 5008/5008, zero mismatches, zero guard violations.** This
executes the generated machine code, so it is stronger than the ARM disassembly
interpreter used for the ARM corpus.

Two implementation defects were found and fixed by this self-check before any
emission: (a) the three-register `imul rax, d, m` is not encodable in baseline
x86-64 (LLVM emitted an APX/EVEX form that SIGILLs on this host) — replaced by
`mov rax, d; imul rax, m`; (b) the `adcx` two's-complement borrow chain inverted
the terminal propagation — fixed by `cmc` before the `sbb ...,0` chain, checked
against an exact Python model of the instruction semantics.

## 4. Emission (`target/release/emit_x86`, current HEAD binary)

Command per routine:

```
target/release/emit_x86 \
  --object research/dev-corpus/mont/<symbol>.o \
  --query research/dev-corpus/mont/query_x86_<style>_n<n>.txt \
  --theorem <symbol upper>_CORRECT --op demont \
  --dev-object-root research/dev-corpus --mode answer \
  --out .bench/xcii587/emitted/<symbol>.answer
```

Unmodified `src/`; the `--dev-object-root` develop-only allowance (XCII.582) is
used. **All 18 emit, `rc=0`.** The answer digest/size and the route selected by
the emitter's decoded fold:

| n | style | answer sha256 | B | route |
|---|-------|---------------|---|-------|
| 4 | lg  | `1ed90f192fd86d713bbe004b037a1c8632739230c3c3288319ca0f032bbd3c50` | 2091 | per-step (`neg`) |
| 4 | adx | `c4f22d0660bce57e09eee2554b21e19b832c0a7a11af94360567dc559728150b` | 2012 | bulk generic |
| 4 | sf  | `450fe532033175224df183d50905c215667288eef3840e562a675d5fa8013336` | 4077 | bulk + quotient witness |
| 5 | lg  | `d270ca8c878e178c3d1b1466ce9a79483e3fcdfb05d4ce57dc31af858a473da9` | 2091 | per-step |
| 5 | adx | `c6c3322330baeb40f9a3eeaaaecd4fbbca1d843379e95f8ade4e7900cff1fbbf` | 2012 | bulk generic |
| 5 | sf  | `fc4ab5ae4aad3ebf9b3d35a2bc79ba4ae3a2a239aa91b92bcc740c6ecc3a1bae` | 4091 | bulk + witness (5) |
| 6 | lg  | `49c3f7e9f5f99df9cca5966ce01bce9894e7b87f688ba22325e55e4fd14495e3` | 2091 | per-step |
| 6 | adx | `68c536dbc0f110e4749cc5cdf4ad79d3ae10b833f320e10ee19c43301dd99af8` | 2012 | bulk generic |
| 6 | sf  | `8426154ce511328114d93cc0ab91e418d514000fd5b1590d76bcb09ee35507a2` | 4107 | bulk + witness (6) |
| 7 | lg  | `5aa5ecddf03910089a33f09c9fbfdfc78699fdbf5f555879759f331d007b26f9` | 2091 | per-step |
| 7 | adx | `b86f3257fe8daf4051d4c9741337f7a087e7255eea83f403c87ed6af26858d9f` | 2012 | bulk generic |
| 7 | sf  | `6fb07c202ff415b6f9e7083c0686356bee8cbed87edd139aa0ef59ad8ccf06be` | 4124 | bulk + witness (7) |
| 8 | lg  | `b2efd8e298b8b5dd76412749be3beaf68a24d553fe77e5c731d14ff6500d5924` | 2091 | per-step |
| 8 | adx | `583534da5ab248eec8c8d0362138ff13aa68196ee276d0938d0b9b964f2f4976` | 2014 | bulk generic |
| 8 | sf  | `616961f3a1556c38f33ced8d70fa031fbee19831ecb33b68004bbeec3bd2640a` | 4139 | bulk + witness (8) |
| 9 | lg  | `7310beca1acba622362007b27efa40dd832d40539fc100a7efced75d624cce3e` | 2091 | per-step |
| 9 | adx | `c960cedb3992e5dfa915d1810e4b04e15cee9ea68a610d7d28008b9f23f4ee79` | 2014 | bulk generic |
| 9 | sf  | `20eb7a592667c13b110db6a8ab1884f8bf8c7a8a2f47b8d0e5de583a6a1b0780` | 4154 | bulk + witness (9) |

Route classification is mechanical from the emitted text: `MAP_EVERY (fun n -> …)`
is the per-step `<cc>_SIM` loop (the `lg` `neg` folds), `X86_ACCSTEPS_TAC … (1--N)`
is the bulk accumulator, and `EXISTS_TAC \`bignum_of_wordlist[sum_s…]\`` marks the
quotient-witness close. The `sf` answers carry **exactly `n`** witness words
(`sum_s7;23;39;55` at n=4, etc.), confirming `decode_mont_quotient_words`
recovered one quotient limb per round.

## 5. Single kernel capture

**One routine** was kernel-checked: `bignum_demont_x86_sf_n4` (the bulk-route
quotient-witness close at the smallest width). The decisive run is attempt 2;
attempt 1 is recorded because it reached the kernel and exposed an entry-offset
property of the s2n core-exec rule, not a close verdict.

Binding: scratch sealed manifest `.bench/xcii587/x86-manifest.json` (the target
is a fresh private object with no `research/axis-a/` row), additive helper module
`dev_moduli`, and a scratch library directory `.bench/xcii587/gen` containing
**symlinks** to the approved x86 library files plus the compiled corpus moduli.
This is the same documented `--extra-module` mechanism as XCII.581/582; the only
deviation from the brief's literal `--library-dir .bench/xcii34/gen` is the
directory that carries the additive module (the recorded library digests are the
approved ones):

```
library=x25_prelude_x86.cmx sha256=8c775dd402cd8f5d93c3c8623f72170f2f571e1dd2cc277b8c6bca66596e0484
library=x25_defs.cmx        sha256=e78b3c4b9717163192200a94b2e63f357f1dd85f1014ec672da761e6ee6f3405
helper_library=dev_moduli.cmx sha256=cb7dfdac23bbc5e3a93f3eb9f9d1844653a9833b839c576240c0da04d31c44e2
object=research/dev-corpus/mont/bignum_demont_x86_sf_n4.o sha256=f0da4fb3b46414a4d938f35926cb7f0dd94844ff4abb5a2c9ada380573c42e23
statement=…/query_x86_sf_n4.txt sha256=1c3d98dcb9cc69e6f66101ead67c64728a5e746b0eab7c9b43879d40fcf48623
answer sha256=450fe532033175224df183d50905c215667288eef3840e562a675d5fa8013336 (4077 B)
```

Command (absolute `--workdir`, `--arch x86`, `--exec-ctor X86_MK_CORE_EXEC_RULE`,
cap 3G / 900 s, one process):

```
tools/cap.sh --timeout 900 3G -- tools/sealed_capture.sh \
  --task x86.bignum_demont_x86_sf_n4.BIGNUM_DEMONT_X86_SF_N4_CORRECT --arch x86 \
  --statement research/dev-corpus/mont/query_x86_sf_n4.txt \
  --library-dir .bench/xcii587/gen --extra-module dev_moduli \
  --sealed-manifest .bench/xcii587/x86-manifest.json \
  --object research/dev-corpus/mont/bignum_demont_x86_sf_n4.o \
  --answer .bench/xcii587/emitted/bignum_demont_x86_sf_n4.answer \
  --exec-ctor X86_MK_CORE_EXEC_RULE \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii587/capture-sf-n4b \
  --cap 3G --timeout 900
```

### 5.1 Attempt 1 (entry `pc+0`) — reached the kernel, failed at the first step

The first version of the n=4 `sf` routine needed no callee-saved register, so
its post-`endbr64` entry was `pc+0`. The decode for offset 0 is present
(diagnosed: `dec 0 : 3,MOV (% r8) (Memop Quadword (%% (rsi,0)))`), but the s2n
core-exec rule cannot start a simulation at the `word (pc + 0)` step: the first
`X86_STEPS_TAC` prints `Stepping to state s1` and raises `Failure("tryfind")`
before any proof search. The transcript is preserved at
`.bench/xcii587/capture-sf-n4-entry0-attempt1/`. This is a property of the
exec/decode entry, not of the close; the fix is structural (below).

### 5.2 Attempt 2 (entry `pc+1`) — stepped the whole fold, reduced to the named identity

The n=4 `sf` builder now uses the callee-saved `rbx` as its top window limb, so
the routine has a real `push rbx` prologue and a nonzero executable entry
(`read RIP s = word (pc + 0x1)`). The emitted tactic bytes are unchanged
(`450fe532…`), because the entry skips the push exactly as p384's contract skips
its two pushes. The kernel stepped `s1 … s72` (72 core instructions), printed
`PRODMODS=8`, then `===RESIDUAL===` with **1 subgoal**:

```
`2 EXP 256 *
 (val sum_s64 +
  2 EXP 64 * val sum_s65 +
  2 EXP 128 * val sum_s66 +
  2 EXP 192 * val sum_s68) =
 a +
 p_dev_sfx_n4 *
 (val sum_s7 +
  2 EXP 64 *
  (val sum_s23 +
   2 EXP 64 * (val sum_s39 + 2 EXP 64 * (val sum_s55 + 2 EXP 64 * 0))))`
```

with `read RIP s72 = word (pc + 287)` and `a < p_dev_sfx_n4` among the 84
hypotheses (indices 0–83). This is the exact integer identity `2^(64n)·t = a + p·q` with
`q = bignum_of_wordlist[sum_s7; sum_s23; sum_s39; sum_s55]` — the same named
residual XCII.576 recorded for the p384 benchmark. There is **no**
`===VERDICT===` / `===CLOSED===`; the adjudicator returned:

```
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

**Verdict: the x86 bulk-route quotient-witness close emits and reduces off the
benchmark, but does not close.** This confirms on a private, freshly generated
object what the p384 benchmark showed: the quotient identity is not discharged by
the retained `DECARRY` linear arithmetic. The residual is the named identity, not
the whole postcondition. Nothing is claimed sealed or covered.

## 6. Non-regression (verbatim)

* **x86 `madd`** `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`,
  **169177 B** — matches.
* **Four ARM `demont` partial answers** (`target/release/emit`, `--mode partial`;
  `--spent` for the held-out ids) — all four **match**:

  ```
  p256     f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638  (1681 B)
  p256k1   0dd3a8169b99fd28fe9d247cf8ae2ea3b870faffac216dca50c5979a0dcedc40  (5686 B)
  sm2      43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7  (1680 B)
  p521     eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7  (6614 B)
  ```

* **x86 `demont_p256_alt`** `bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7`,
  **2054 B** — matches (via `--object` + task id; the montgomery route requires
  an explicit object, which is how XCII.570 produced it).
* **Tests** (`tools/cap.sh 8G -- cargo test --offline …`):
  `--lib arith` → `349 passed; 0 failed`; `--lib constructive_shape_tests` →
  `21 passed; 0 failed`; `--test evidence_lifecycle` → `25 passed; 0 failed`;
  `--test axis_a_ledger` → `7 passed; 0 failed`.
* **Clippy.** `tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings`
  → `rc=0`.

`src/**` was not modified, so the emission census was not refreshed (nothing to
reconcile; the 0/0 compare is vacuous).

## 7. Exposure statement

**The corpus is exposed by construction.** Every routine is generated from the
family definitions in `tools/dev_corpus_mont.py`; none is copied from, renamed
from, or an excerpt of any benchmark or sealed target. The `sf` family uses the
p384 reduction *shape* (the identical `montreds` macro geometry, hence the
identical `0x1e2`/`0x1e7` offsets at n=6) but with the private moduli
`p_dev_sfx_n{n}`; it is a structural stand-in, not p384. `lg`/`adx` use the
private `p_dev_n{n}` family. No coverage row, sealed census or
`kernel_checked_by_constructor` claim is made.

## 8. Working tree

```
$ git --no-optional-locks status --short
 M research/dev-corpus/mont/dev_moduli.ml
 M research/dev-corpus/mont/manifest.json
 M tools/dev_corpus_mont.py
?? research/dev-corpus/mont/bignum_demont_x86_{lg,adx,sf}_n{4..9}.S     (18)
?? research/dev-corpus/mont/query_x86_{lg,adx,sf}_n{4..9}.txt           (18)
?? research/receipts/xcii587-x86-corpus.md
```

`research/dev-corpus/mont/*.o` are git-ignored generated artefacts (as for the
ARM corpus). `.bench/xcii587/**` is git-ignored scratch (the C harness, vectors,
emitted answers, `emit-results.json`, the decode diagnostic, the helper module,
and both capture transcripts).
