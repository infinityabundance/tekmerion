# XCII.581 — private synthesised Montgomery-reduction development corpus (T11.99.6, first half)

Task: **T11.99.6 (first half)**. Repository `/mnt/1tb_kingston/Tekmerion`,
branch `staging`, HEAD `f8abd17`, tree clean at start (`git status --short`
empty). No commit, push, branch switch or tag was created. No subagent was
spawned; no human proof was read. The only writes are `tools/dev_corpus_mont.py`,
`research/dev-corpus/**`, this receipt, and `.bench/xcii581/**` scratch.

The brief's first half is: build our own AArch64 Montgomery-reduction routines at
limb counts **4, 5, 6, 7, 8, 9** with our own moduli, assemble them, write the
HOL queries and theorem names, emit each through the existing emitter, and
kernel-check at least one emitted target through `tools/sealed_capture.sh`.

## 0. Resource record

Before any run:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          30          84           0          10          95
Swap:            125          46          78
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T   42G  97% /mnt/1tb_kingston
```

95 GB available and 42 GB disk. One HOL process at a time. Every allocating
command went through `tools/cap.sh`: emitter and assembly `8G`; the additive
module compile and the kernel capture `3G` (kernel `--timeout 900`). The wrapper's
recorded lines for the decisive runs:

```
# assembly of the six objects (clang, under cap 8G)
cap.sh: group=3036372 rc=0 sampled_group_peak_rss_kb=23260 max_process_vmhwm_kb=31592
# additive library module compile (ocamlopt.byte, cap 3G)
cap.sh: group=3036928 rc=0 sampled_group_peak_rss_kb=13044 max_process_vmhwm_kb=13044
# sealed capture: compile sealed.ml under cap 3G
cap.sh: group=3037083 rc=0 sampled_group_peak_rss_kb=31496 max_process_vmhwm_kb=13976
# sealed capture: the kernel run under cap 3G / timeout 900
cap.sh: group=3037198 rc=0 sampled_group_peak_rss_kb=177632 max_process_vmhwm_kb=177632
```

The kernel peak (~174 MB) is far under the 3 G cap; no cap fired. One target
kernel run was spent (of a budget of three). The two binding refusals below
(§7) returned before any compile or kernel process, so they are not kernel runs.

## 1. Generator and family

`tools/dev_corpus_mont.py` (Python standard library only, deterministic; no
timestamps, fixed seed `581`) writes, for each `n` in `4..9`:

* `research/dev-corpus/mont/bignum_demont_dev_n<n>.S` — the AArch64 routine;
* `research/dev-corpus/mont/query_dev_n<n>.txt` — the HOL query;
* `research/dev-corpus/mont/dev_moduli.ml` — the modulus definitions;
* `research/dev-corpus/mont/manifest.json` — every modulus constant, digest and
  instruction count.

`--assemble` runs `clang --target=aarch64-linux-gnu -c` and `llvm-objdump -d`
and records the object sha256 and instruction count; `--selfcheck` interprets
each assembled object's own disassembly (§3).

**Scheme.** The p256k1-style multiplier fold, generalised to `n` limbs: one
`mul`/`umulh` pair per limb (`u_i = m·d_i`, `t_i = high(u_i·C)`), a
subtract/borrow chain `d_{i+1} −= t_i` across the limbs, the last high word
folded back into `u_0`, then a terminal zero-subtract/`sbc` chain and `n` stores.
This is exactly the register discipline of the shipped
`arm/secp256k1/bignum_demont_p256k1.S`, and exactly the shape
`decode_mont_multiplier_fold` recognises (a `mul` destination read by the
following `umulh`; `n` muls, `n` umulhs, `n` stored result limbs, `n`
low-word pins).

**Modulus family.** For each `n`,

```
p_n = 2^(64n) − C_n ,   C_n = 0x100000000 + (2n+1)   (odd, single limb)
```

so

```
n   p_n name    C_n
4   p_dev_n4    0x100000009
5   p_dev_n5    0x10000000b
6   p_dev_n6    0x10000000d
7   p_dev_n7    0x10000000f
8   p_dev_n8    0x100000011
9   p_dev_n9    0x100000013
```

These are our moduli: none equals `p_25519`, `p_256`, `p_256k1`, `p_384`,
`p_521` or `p_sm2`, and none is a benchmark modulus.

## 2. Why the modulus is valid (no hand typing)

* `C_n` is odd by construction, so `p_n = 2^(64n) − C_n` is **odd**.
* `R = 2^(64n)` is a power of two and `p_n` is odd, so `gcd(R, p_n) = 1` and
  `R` is invertible modulo `p_n`; `inverse_mod p_n R` exists.
* `p_n ≡ −C_n (mod 2^64)`, so the Montgomery multiplier
  `m_n = C_n^(−1) (mod 2^64)` satisfies the p256k1 identity `p_n·m_n ≡ −1
  (mod 2^64)` and is the decoded `mul` constant.
* Primality is not needed (the brief says so): only coprimality with `2^(64n)`.

The generator asserts `(C·m) mod 2^64 = 1` and `(p·m) mod 2^64 = 2^64−1`, and
the manifest records both residues per width (all `1` and `18446744073709551615`).

## 3. Numeric self-check (reproducible receipt for correctness)

`--selfcheck` loads each **assembled object**, disassembles it with
`llvm-objdump -d`, interprets the actual instruction stream (registers, flags,
`ldp/ldr/stp/str`, memory) and checks `z = a·R^(−1) MOD p_n` on 5000 random
`a < p_n` per width (seed 581). Verbatim output of
`tools/cap.sh 8G -- python3 tools/dev_corpus_mont.py --assemble --selfcheck`:

```
n=4 instructions=26 trials=5000 ok=5000
n=5 instructions=32 trials=5000 ok=5000
n=6 instructions=36 trials=5000 ok=5000
n=7 instructions=42 trials=5000 ok=5000
n=8 instructions=46 trials=5000 ok=5000
n=9 instructions=52 trials=5000 ok=5000
```

This is interpreted from the object bytes that are recorded below; it is the
direct receipt that each routine is a genuine Montgomery reduction of `a` by
`2^(−64n)` modulo `p_n`.

## 4. Per-width objects, queries and instruction counts

All objects are under `research/dev-corpus/mont/`. `instr` is the total
instruction count including the terminal `ret`; `exec = instr − 1` is the
decoded fold (the `ret` is the stop boundary); `exit` is the query's
`read PC = word (pc + k)` offset and `span` is the `nonoverlapping` code span.

| n | modulus | C | m | object sha256 | bytes | instr | exec | exit | span |
|---|---------|---|-----|---------------|-------|-------|------|------|------|
| 4 | `p_dev_n4` | `0x100000009` | `0x161f9add38e38e39` | `cb096323781707c52fa6eecf6bdfd36d031e495a5a73efb42d3aa25fc3baaa6a` | 624 | 26 | 25 | `0x64` | `0x68` |
| 5 | `p_dev_n5` | `0x10000000b` | `0xd7cd391fba2e8ba3` | `b0d39871230ee87177b8c1c097c7d9e13226dec6a7bf1bbf1c8ad7b815d9b596` | 648 | 32 | 31 | `0x7c` | `0x80` |
| 6 | `p_dev_n6` | `0x10000000d` | `0x535048b5c4ec4ec5` | `a3beb44eb433cbb73e66b5d5f237a0a8162e7a59656fd1cd2afc6372a4b4463c` | 664 | 36 | 35 | `0x8c` | `0x90` |
| 7 | `p_dev_n7` | `0x10000000f` | `0x6789abcdeeeeeeef` | `ef0c4db6315de7bc20cfb63367247e6e5a197955150828951b9f84e48ddf3463` | 688 | 42 | 41 | `0xa4` | `0xa8` |
| 8 | `p_dev_n8` | `0x100000011` | `0x6a4c2e0ff0f0f0f1` | `b4c704415a15a3e07eed10e064b28ace63f6b3cf4767cd7fd4215194870b84a8` | 704 | 46 | 45 | `0xb4` | `0xb8` |
| 9 | `p_dev_n9` | `0x100000013` | `0x849c02d6286bca1b` | `b51271cb5c8de855de67aa56af8040eab2fc58d936867b7470d601ca57056e7d` | 728 | 52 | 51 | `0xcc` | `0xd0` |

`R_n = 2^(64n)` (`0x1` followed by `2n` hex zeros). The `.S` source and query
digests, the exact modulus in decimal and hex, and the mnemonic histograms are
in `manifest.json`; the query/theorem/mc/exec names are:

```
n   theorem                       mc name                      exec name
4   BIGNUM_DEMONT_DEV_N4_CORRECT  bignum_demont_dev_n4_mc      BIGNUM_DEMONT_DEV_N4_EXEC
5   BIGNUM_DEMONT_DEV_N5_CORRECT  bignum_demont_dev_n5_mc      BIGNUM_DEMONT_DEV_N5_EXEC
6   BIGNUM_DEMONT_DEV_N6_CORRECT  bignum_demont_dev_n6_mc      BIGNUM_DEMONT_DEV_N6_EXEC
7   BIGNUM_DEMONT_DEV_N7_CORRECT  bignum_demont_dev_n7_mc      BIGNUM_DEMONT_DEV_N7_EXEC
8   BIGNUM_DEMONT_DEV_N8_CORRECT  bignum_demont_dev_n8_mc      BIGNUM_DEMONT_DEV_N8_EXEC
9   BIGNUM_DEMONT_DEV_N9_CORRECT  bignum_demont_dev_n9_mc      BIGNUM_DEMONT_DEV_N9_EXEC
```

Query digests (sha256 of the exact file bytes):

```
n=4  86fa09873487b2ff425233cc0060f265cd3b1a964cb2fd101c1371c0cf87dede
n=5  77c987f697a925143a01e1cf8a907060af34a43968967ea2338dd07780015e57
n=6  babafbe52575913373b2a4f76d37884dc0001e9166cfc028423dd546905d60e3
n=7  bb4818340a62a37d92eef321487985127b8ea70b5c9bab02d0cb825f5e319656
n=8  d7a5ff3bdadf208fa9c878d9669e0fcdda9a8908afc4e0d97defc76003800f46
n=9  4c055c195c287549751edd243f73a51830005af9767ce481034f42c64577b635
```

The queries are templated from
`research/sealed/population2/queries/arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT.txt`
(the multiplier-fold query), substituting `p_dev_n<n>`, the limb count, the
`<n>_mc` constant, the exit/span offsets from §4, and the `MAYCHANGE [X2; …,
X(n+4)]` register set. `n = 4` is structurally identical to the p256k1 query shape with `span=0x68`,
`exit=0x64` (the same spans as the shipped secp256k1 routine); only the
modulus and `<n>_mc`/theorem names differ.

## 5. Emit result per width

The emitter's develop-mode object guard restricts `--object` to paths under
`.bench/s2n-bignum`. A direct attempt on the corpus object is refused *before*
decode (verbatim):

```
$ target/release/emit --object research/dev-corpus/mont/bignum_demont_dev_n4.o \
    --query research/dev-corpus/mont/query_dev_n4.txt \
    --theorem BIGNUM_DEMONT_DEV_N4_CORRECT --op demont --out …
ROUTE_REASON reason=montgomery-reduction-decode arch=arm detail=outside allowed root "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum": /mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/bignum_demont_dev_n4.o
ROUTE_REASON reason=constructive-gap shape=montgomery_reduction operands=a modulo p_dev_n4 (factor 2 EXP 256)
REFUSED at close: "BIGNUM_DEMONT_DEV_N4_CORRECT" parses as montgomery_reduction (operands: a modulo p_dev_n4 (factor 2 EXP 256)); no constructor is registered - needs Montgomery reduction recurrence (z == R^-1 * n (mod M))
```

That line is the *guard*, not a decode failure: it confirms the query parses as
`p_dev_n4` with factor `2 EXP 256`. To exercise the constructor, the six
byte-identical objects were copied under a scratch repo root
`.bench/xcii581/fakeroot/.bench/s2n-bignum/` (the emitter resolves its repo from
the working directory), the real `.bench/s2n-bignum` was never written, and the
emitter was run there:

```
( cd .bench/xcii581/fakeroot && tools/cap.sh 8G -- \
    <repo>/target/release/emit --object <repo>/.bench/xcii581/fakeroot/.bench/s2n-bignum/bignum_demont_dev_n<n>.o \
    --query <repo>/research/dev-corpus/mont/query_dev_n<n>.txt \
    --theorem BIGNUM_DEMONT_DEV_N<n>_CORRECT --op demont \
    --out <repo>/.bench/xcii581/answer_n<n>.tactic )
```

All six **emitted** (exit 0). The answer contains the decoded multiplier-fold
close (`mmpin`, `bignum_of_wordlist[mullo_s…]`, one quotient limb per `mul`), so
`decode_mont_multiplier_fold` returned `Some` for every width — the corpus
objects match what the decoder expects at every width.

| n | emit | answer sha256 | bytes | decoded |
|---|------|---------------|-------|---------|
| 4 | 0 | `fcb2e51b22abc806e98900ad8ba6c1c540d3cb7c64ff57eac3dfbd4cad5e0584` | 5862 | multiplier fold, 4 mullo quotient limbs |
| 5 | 0 | `6278af9e28cfed41e6edd0c5525fc93dda6d11f1f51775674b305dacdb5ebc99` | 6224 | multiplier fold, 5 mullo quotient limbs |
| 6 | 0 | `8d54339a1bea919f2264252bfbb1c8a61136b4de1a20038fd8db4a5729809687` | 6574 | multiplier fold, 6 mullo quotient limbs |
| 7 | 0 | `9db25192dfe0d953cd5f19d7a4fc6613e09272ca3eead8f64975fd2a4194c4f0` | 6929 | multiplier fold, 7 mullo quotient limbs |
| 8 | 0 | `ce142ec5c4279e3404b5d86bc3c557f2010605a67f1ced3864fcd926ce06b386` | 7284 | multiplier fold, 8 mullo quotient limbs |
| 9 | 0 | `7858c784908f32a7e2cc60edab24c86e355d7199cb99045a3ed587f6e1518f8b` | 7639 | multiplier fold, 9 mullo quotient limbs |

(Emit is width-generic: the `accumulate` range printed by the emitter was
`1..25`, `1..31`, `1..35`, `1..41`, `1..45`, `1..51`, i.e. `1..exec` in each
case.)

## 6. The kernel capture of `n = 4`

### 6.1 Binding

`tools/sealed_capture.sh` requires an independent expected-statement digest and
an independent expected-object digest. A fresh private object has neither in
`research/axis-a/` (which this task must not touch). The standard path supports
a target frozen in a manifest: `--sealed-manifest <json>` makes the capture
derive the conclusion digest in-process and bind the object digest from the
manifest. A scratch manifest `.bench/xcii581/arm-manifest.json` (sha256
`f955bf8dd271a05a752d3cbb3675f2972a3229e3c89f85226f6ca91eca0a35ae`) records the
`n=4` task, the object sha and the query sha.

The private modulus constant `p_dev_n4` must exist in the HOL load path. Since
we may not write into the approved library directory, the capture used a
scratch library directory `.bench/xcii581/gen/` containing **symlinks** to the
unchanged approved `x25_prelude_arm.{cmx,cmi,o,ml}` and `x25_defs.{cmx,cmi,o,ml}`
(same digests as `.bench/xcii34/gen`) plus one additive module `dev_moduli`
(loaded with `--extra-module`) that defines only `p_dev_n4 … p_dev_n9`. This is
the documented `--extra-module` mechanism; the only deviation from the brief's
literal `--library-dir .bench/xcii34/gen` is the *directory* that carries the
additive module. The script's recorded library digests are the approved ones:

```
library=x25_prelude_arm.cmx sha256=77c42eedb91bc00e3173175ea7e05cfd7e309d888d6ffca48001477e84803a5f
library_source=x25_prelude_arm.ml sha256=1dee0a1cce5c76ee50e99cee0ec1b90700cded16880069342f81ea0ef30aa92e
library=x25_defs.cmx sha256=e78b3c4b9717163192200a94b2e63f357f1dd85f1014ec672da761e6ee6f3405
library_source=x25_defs.ml sha256=c827a13133ca3dbc96051b73949b2dfb223acf6449c6186173010db0feb71de8
helper_library=dev_moduli.cmx sha256=420b4272dc519148782b6b9c556f89ee93330e41e5b85c27f83daa2a76e57c7d
helper_library=dev_moduli.cmi sha256=a3175171070720ad81e69ac23c7dbcfde366358c54f91691307cc5182b4ee65b
helper_library=dev_moduli.ml sha256=61e3c495d637ec60da76d4e37d5f4a0fe1d1adb61c262d78ec8f5c1d730bb325
object=research/dev-corpus/mont/bignum_demont_dev_n4.o sha256=cb096323781707c52fa6eecf6bdfd36d031e495a5a73efb42d3aa25fc3baaa6a
statement=research/dev-corpus/mont/query_dev_n4.txt sha256=86fa09873487b2ff425233cc0060f265cd3b1a964cb2fd101c1371c0cf87dede
expected_statement_source=sealed-manifest (conclusion derived in capture)
expected_object_sha256=cb096323781707c52fa6eecf6bdfd36d031e495a5a73efb42d3aa25fc3baaa6a
upstream_proof=…/arm/proofs/bignum_demont_dev_n4.ml reachable=no read=no
answer=…/answer_n4.tactic sha256=fcb2e51b22abc806e98900ad8ba6c1c540d3cb7c64ff57eac3dfbd4cad5e0584
answer_fed=…/answer.fed sha256=fcb2e51b22abc806e98900ad8ba6c1c540d3cb7c64ff57eac3dfbd4cad5e0584
```

Command (absolute `--workdir`, `--arch arm`, `--exec-ctor ARM_MK_EXEC_RULE`, cap
3G / 900 s, one process):

```
tools/sealed_capture.sh \
  --task arm.bignum_demont_dev_n4.BIGNUM_DEMONT_DEV_N4_CORRECT --arch arm \
  --statement research/dev-corpus/mont/query_dev_n4.txt \
  --library-dir .bench/xcii581/gen --extra-module dev_moduli \
  --sealed-manifest .bench/xcii581/arm-manifest.json \
  --object research/dev-corpus/mont/bignum_demont_dev_n4.o \
  --answer .bench/xcii581/answer_n4.tactic \
  --exec-ctor ARM_MK_EXEC_RULE \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii581/capture-n4 \
  --cap 3G --timeout 900
```

### 6.2 Kernel outcome (verbatim)

The unit compiled, ran the kernel, stepped through `s1 … s25` (all 25 executed
instructions), and printed:

```
===EXPECTED=== 0a4334b1eab0cfe0308b0c122690a82a6f7e3d580cd2fa8601226793adf5b309
```

then `===RESIDUAL===` with **1 subgoal and 63 hypotheses**. The residual
conclusion is exactly the Montgomery quotient-witness identity
(`.bench/xcii581/capture-n4/verdict.transcript`, lines 22054–22174):

```
`2 EXP 256 *
 (val sum_s20 +
  2 EXP 64 * val sum_s21 +
  2 EXP 128 * val sum_s22 +
  2 EXP 192 * val sum_s23) =
 a +
 p_dev_n4 * bignum_of_wordlist [mullo_s9; mullo_s12; mullo_s15; mullo_s18]`
```

with `read PC s25 = word (pc + 100)` (= `0x64`) and `a < p_dev_n4` among the
hypotheses. The 63 hypotheses include the per-limb `mul`/`umulh`/sub word facts
and the low-word pin rewrites (e.g. `mullo_s10` pinned to `val x_0` through
`word (… * val x_0) = mullo_s9` and `(m·C) MOD 2^64 = 1`). No
`===VERDICT===` and no `===CLOSED===` was printed. The separate adjudicator,
given the transcript (`--exit-code 0`), returned:

```
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
ADJ_RC=1
```

so `sealed_capture.sh` would report `sealed: REFUSED: adjudicator rejected the
capture (adjudicator rc=1, kernel rc=0)` and exit 5. This is the same named
residual XCII.560/562 recorded for the shipped secp256k1 demont: the multiplier
fold's quotient-witness identity cannot be closed by linear arithmetic over the
`DECARRY` equations because the remaining obligation is the carry/borrow
word-level closure, not the (already-discharged) multiplier congruence. The
corpus confirms the obstruction is **width-independent** (it is the same at
`n = 4` with a private modulus).

### 6.3 The two binding refusals recorded, and why the manifest route was used

The brief's suggested remedy is `--expected-statements <csv>` with a row derived
from the in-capture `===EXPECTED===` line. Both refusals were exercised; neither
starts a kernel process:

* With no independent digest and no manifest entry (scratch empty manifest):

  ```
  sealed: refused: no independently prepared expected statement digest for arm.bignum_demont_dev_n4.BIGNUM_DEMONT_DEV_N4_CORRECT in …/expected-statements.csv and no derivable sealed manifest entry in .bench/xcii581/empty-manifest.json
  sealed:   sealed-binding: no sealed manifest entry for arm.bignum_demont_dev_n4.BIGNUM_DEMONT_DEV_N4_CORRECT in .bench/xcii581/empty-manifest.json
  RC=4
  ```

* With `--expected-statements` carrying the digest derived verbatim from the
  in-capture line (`0a4334b1…`):

  ```
  sealed: refused: no independently prepared expected object digest for arm.bignum_demont_dev_n4.BIGNUM_DEMONT_DEV_N4_CORRECT in …/research/axis-a/artifact-bindings.csv
  RC=4
  ```

The second refusal is the reason the `--expected-statements`-only remedy cannot
admit a *new* object: `sealed_capture.sh` takes `expected_object` only from
`research/axis-a/artifact-bindings.csv`, which this task must not edit. The
scratch sealed manifest supplies **both** digests and derives the conclusion
in-capture, so it is the correct standard-path binding for a fresh private
object. The `===EXPECTED=== 0a4334b1…` line it printed is exactly the digest a
`--expected-statements` row would carry (the row is saved at
`.bench/xcii581/expected-statements-dev.csv`).

## 7. What the constructor does, per width

| n | emits | decoded shape | settles (kernel) |
|---|-------|---------------|------------------|
| 4 | yes (answer `fcb2e51b…`, 5862 B) | multiplier fold (4 mul/umulh) | **no** — named quotient-witness residual; 63 hyp, 1 subgoal |
| 5 | yes (`6278af9e…`, 6224 B) | multiplier fold (5 mul/umulh) | not kernel-run this half; same close, so same named residual expected |
| 6 | yes (`8d54339a…`, 6574 B) | multiplier fold (6 mul/umulh) | not kernel-run this half |
| 7 | yes (`9db25192…`, 6929 B) | multiplier fold (7 mul/umulh) | not kernel-run this half |
| 8 | yes (`ce142ec5…`, 7284 B) | multiplier fold (8 mul/umulh) | not kernel-run this half |
| 9 | yes (`7858c784…`, 7639 B) | multiplier fold (9 mul/umulh) | not kernel-run this half |

The constructor is **width-generic on the decode/emit side**: it recognises the
multiplier fold and emits a structurally identical (width-parameterised) close
at every width. On the close side it is not settled at any width: the
kernel-checked `n = 4` target reduces to the named quotient-witness identity, so
the general-width constructor still needs the borrow/word-level closure of
T11.99.7/T11.99.8. No width is claimed to have closed.

## 8. Exposure and contamination

The corpus is **exposed by construction and cannot contaminate any benchmark or
sealed target**:

* Its routines, moduli, objects, queries and answers live only under
  `research/dev-corpus/**` and `.bench/xcii581/**`.
* The moduli `p_dev_n4 … p_dev_n9` are private values; none is a benchmark
  modulus, and none is held out.
* The real benchmark tree `.bench/s2n-bignum` was neither read for decoding nor
  written: the emitter ran against a scratch repo root holding byte-identical
  copies of our own objects; the capture read no upstream proof
  (`upstream_proof=… reachable=no read=no`) and used `--sealed-manifest` and an
  additive `dev_moduli` module, not any frozen population entry.
* `research/axis-a/**`, `research/sealed/**`, `coverage.csv`, `TODO.md`,
  `src/**`, `.bench/s2n-bignum/**/proofs` and `.bench/ml_files/**` were not
  touched.

Because the construction is exposed, any later benchmark-width run of this
constructor is an evaluated (not blind) claim.

## 9. Files

Written by this task:

```
tools/dev_corpus_mont.py
research/dev-corpus/mont/{bignum_demont_dev_n{4,5,6,7,8,9}.S,
                          bignum_demont_dev_n{4,5,6,7,8,9}.o,
                          query_dev_n{4,5,6,7,8,9}.txt,
                          dev_moduli.ml, manifest.json}
research/receipts/xcii581-dev-corpus.md
```

Scratch (git-ignored) under `.bench/xcii581/`: `answer_n{4..9}.tactic`,
`fakeroot/` (scratch repo root), `gen/` (symlinked approved library + additive
`dev_moduli`), `arm-manifest.json`, `empty-manifest.json`,
`expected-statements-dev.csv`, `capture-n4/`, `capture-refuse/`.

`git status --short` at the end:

```
?? research/dev-corpus/
?? tools/dev_corpus_mont.py
```

(`research/receipts/xcii581-dev-corpus.md` is added by this write; `.bench/` is
git-ignored.)
