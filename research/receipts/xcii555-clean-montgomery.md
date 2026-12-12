# XCII.555 — clean-object Montgomery constructor test and the exposure-unknown x86 alt (T11.95.4)

Task: **T11.95.4**. Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
HEAD `921fdbbdef7996b35e8f3554fd67a9769f6c22fd`. The tracked tree was clean at the
start and is clean at the end; no commit, push, branch switch or tag was left
behind. `src/` and `tools/` were not written.

This receipt records:

1. a fresh, mechanically register-permuted ARM `demont_p256` object with no human
   proof, and a verified same-instruction-sequence-modulo-renaming disassembly;
2. the full experiment identity freeze and a guard freeze attestation, both
   verifying;
3. one jailed constructor run and one HOL kernel run on that synthetic object,
   which **closed** (`status=checked`);
4. one jailed constructor run and one HOL kernel run on
   `x86.bignum_demont_p256_alt`, which did **not** close (exact residual below);
5. the labels, including the plain statement that **no census Montgomery target
   is clean**, so **no census sealed result is available tonight**.

Verbatim repo state at the end of the task:

```
$ git --no-optional-locks status --short
?? research/experiments/xcii555/
?? research/receipts/xcii555-clean-montgomery.md
$ git rev-parse HEAD
921fdbbdef7996b35e8f3554fd67a9769f6c22fd
$ git tag | grep -i xcii555
(no output)
```

`.bench/xcii555/**` is git-ignored scratch and is not part of the change.

## 0. Resource record

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          25          89           0          11         100
Swap:            125          35          89
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T   48G  97% /mnt/1tb_kingston
```

Available RAM 100 GB (≥ 3× the 3 G per-run cap), disk 48 GB (≥ 5 GB). One HOL
process at a time; each kernel run was `tools/cap.sh --timeout 600 3G`.

## 1. The clean object (register permutation)

The source is the shipped `.bench/s2n-bignum/arm/p256/bignum_demont_p256.S`
(sha256 `7ba5ff29…` is the generated permuted file; the shipped `.S` itself is
read-only input).  The transformation is purely textual: only the seven
`#define` lines naming the working registers change.  The seven registers
`{x2..x8}` are cyclically shifted by +3:

| symbol | shipped | permuted |
|---|---|---|
| `d0` | x2 | x5 |
| `d1` | x3 | x6 |
| `d2` | x4 | x7 |
| `d3` | x5 | x8 |
| `u`  | x6 | x2 |
| `v`  | x7 | x3 |
| `w`  | x8 | x4 |

`x0` (`z`) and `x1` (`x`) keep their ABI argument roles; `ret` and `pc`
semantics are untouched.  The permutation is a bijection **on the set
{x2..x8}**, which is what makes it admissible against the *frozen* statement:
the sealed `demont_p256` query's write set is exactly

```
MAYCHANGE [PC; X2; X3; X4; X5; X6; X7; X8],, ...
```

so an invariant working set keeps the frozen postcondition/effect set exact.  A
permutation moving work into `x9..x15` would have invalidated the frozen query
and was not used.

Generation is mechanical and reproducible (`research/experiments/xcii555/make_permuted.py`,
sha256 `c7ed4382af0634287ca71631eb534677edf223dd764ccdf506efa93be48bedb9`):

```
$ python3 research/experiments/xcii555/make_permuted.py
wrote /mnt/1tb_kingston/Tekmerion/.bench/xcii555/demont_p256_perm.S (3789 bytes)
$ diff <(python3 research/experiments/xcii555/make_permuted.py --stdout) .bench/xcii555/demont_p256_perm.S
GENERATOR_REPRODUCES_BYTES
```

Assembly (the task's required command form):

```
$ clang --target=aarch64-linux-gnu -I .bench/s2n-bignum/include \
    -c .bench/xcii555/demont_p256_perm.S -o .bench/xcii555/demont_p256_perm.o
assemble rc=0
```

A baseline re-assembly of the unmodified `.S` was first checked against the
shipped object to prove the toolchain reproduces the sequence:

```
.text  size both 00000094
diff <(strip addresses of reasm_baseline.dis) <(strip addresses of shipped.dis)
   only the "file format ..." object-name line differs
```

The permutation check (`research/experiments/xcii555/evidence/verify_perm.py`)
disassembles both objects, applies the `+3` map to the baseline instruction text
as whole-register tokens (`\bx[2-8]\b`, single pass), and compares line for line:

```
$ python3 .bench/xcii555/verify_perm.py
OK instructions=37 mismatches=0
OK first=: ldp	x5, x6, [x1]
OK last=: ret
OK argument_roles=x0,x1 intact; ret intact
verify rc=0
```

So the permuted object is the same 37-instruction straight-line sequence over
`0x94` bytes with `ret` at `0x90`, differing only by the consistent register
renaming.  Full disassemblies are stored in
`research/experiments/xcii555/evidence/{shipped,perm,reasm_baseline}.dis`.

Digests and sizes:

| artifact | sha256 | bytes |
|---|---|---|
| generated source `.bench/xcii555/demont_p256_perm.S` | `7ba5ff298312996ae7cccd98666334b994496dbdaf8ea11265196b71284aa301` | 3789 |
| **permuted object** `.bench/xcii555/demont_p256_perm.o` | **`89bcd4ddcfa5d0bc1e2488474ebc8d485a0668897219f77b2f8722fa946d7a5b`** | 976 |
| shipped ARM object (input) | `0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808` | 1296 |
| frozen query (input) | `03917cf54006c80d628827777c3d3faea3adad709789579b0466bf454aab668f` | — |

No human proof exists for `89bcd4dd…`; the human proof for the *source*
target is `.bench/s2n-bignum/arm/proofs/bignum_demont_p256.ml` and it was not
read by the engine (jail evidence in §3).  **This object is a clean-object
constructor test, not a benchmark and not a sealed-census target.**

## 2. Freeze and attest

### 2.1 Reproducible emitters

`tools/repro_build.sh` builds the two emitters twice into separate target dirs
and compares bytes (`CARGO_INCREMENTAL=0`, one codegen unit,
`--remap-path-prefix=<repo>=/tekmerion`, `--locked --offline`):

```
--- emit ---
  build_a sha256=7ad60f0ebf4c0abeb2e8c371922bfadaba82ccc64253eec22ef2dffeafc81dd2 bytes=5772192
  build_b sha256=7ad60f0ebf4c0abeb2e8c371922bfadaba82ccc64253eec22ef2dffeafc81dd2 bytes=5772192
  REPRODUCIBLE sha256=7ad60f0ebf4c0abeb2e8c371922bfadaba82ccc64253eec22ef2dffeafc81dd2 bytes=5772192
--- emit_x86 ---
  build_a sha256=4f4a1f13cd42cf65d1e8f2878e1a80f3c17e6fb30f5abe366d2015e040925a7a bytes=5812696
  build_b sha256=4f4a1f13cd42cf65d1e8f2878e1a80f3c17e6fb30f5abe366d2015e040925a7a bytes=5812696
  REPRODUCIBLE sha256=4f4a1f13cd42cf65d1e8f2878e1a80f3c17e6fb30f5abe366d2015e040925a7a bytes=5812696
repro_build: RESULT REPRODUCIBLE (all emitters byte-identical)
```

These exact bytes were installed into `target/release/{emit,emit_x86}` (the
pre-existing `target/release/emit` was a *different* build, `ee92d39b…`; it was
replaced by the reproducible `7ad60f0e…` before any run).  Verified:

```
7ad60f0ebf4c0abeb2e8c371922bfadaba82ccc64253eec22ef2dffeafc81dd2  target/release/emit
4f4a1f13cd42cf65d1e8f2878e1a80f3c17e6fb30f5abe366d2015e040925a7a  target/release/emit_x86
```

### 2.2 Experiment identity

Built with the shared `research/experiments/experiment_identity.py` through
`research/experiments/xcii555/freeze_run.py`; the full tuple is tracked at
`research/experiments/xcii555/sweep-freeze.json`.  Key leaves:

| leaf | value |
|---|---|
| `emitter_sha256` | `7ad60f0ebf4c0abeb2e8c371922bfadaba82ccc64253eec22ef2dffeafc81dd2` |
| `pass_close_sha256` (`src/tools/arith_derive/pass_close.rs`) | `627134d201aa618894e4682ccdb4669f9381f0d946087441e95339528d62637a` |
| `git_revision` | `921fdbbdef7996b35e8f3554fd67a9769f6c22fd` |
| `src_tree_sha256` (`git rev-parse HEAD:src`) | `4605cd3ecdcfc9c833edad92f51581921165c1be` |
| `src_clean` | `true` |
| `generator_sha256` | `c7ed4382af0634287ca71631eb534677edf223dd764ccdf506efa93be48bedb9` |
| `population_manifest_sha256` | `12305373f5c29c5ce13eb9ab643aa52a3fd289dcc0003cb4c275ce25d99d334a` |
| kernel `hol.sh` | `acb5e0f1dfcfe15be6ac07a39cc298301d2fce735fee5f962c4a704dc5a79f3e` |
| kernel `hol_lib.cmxa` | `789a58ca46f9bd59c581d8ca21574253286fba522d0e3f48681018263bab5970` |
| prelude `x25_prelude_arm.cmx` | `77c42eedb91bc00e3173175ea7e05cfd7e309d888d6ffca48001477e84803a5f` |
| prelude `x25_defs.cmx` | `e78b3c4b9717163192200a94b2e63f357f1dd85f1014ec672da761e6ee6f3405` |
| prelude `x25_prelude_x86.cmx` | `8c775dd402cd8f5d93c3c8623f72170f2f571e1dd2cc277b8c6bca66596e0484` |
| configuration | all declared `TEKMERION_*` = null |
| budgets | `cap=3G`, `timeout=600` |

```
$ python3 research/experiments/xcii555/freeze_run.py --write
wrote freeze: {"experiment_id": "b36e6759fb5d06805dace4e5441cdfe3105c235e8de2e02de99a8e14ec51c1c5"}
$ python3 research/experiments/xcii555/freeze_run.py --check
freeze matches experiment_id=b36e6759fb5d06805dace4e5441cdfe3105c235e8de2e02de99a8e14ec51c1c5
```

The x86 emitter digest is recorded out-of-band in
`research/experiments/xcii555/population.json`
(`4f4a1f13…`, 5812696 bytes); `src_tree_sha256` binds both emitter sources.

### 2.3 Guard freeze attestation (created and verified at HEAD)

A two-target guard manifest
(`research/experiments/xcii555/guard-manifest.json`, `freeze_commit` = HEAD,
`freeze_tag` = `freeze-xcii555-clean-montgomery`) was used to attest the frozen
`tools/` tree at HEAD.  A lightweight local tag was created at HEAD only for the
attestation/verification and then deleted; no commit was made and nothing was pushed.

```
$ GIT_EDITOR=true git tag freeze-xcii555-clean-montgomery 921fdbbdef7996b35e8f3554fd67a9769f6c22fd
$ target/release/guard --attest \
    --sealed-manifest research/experiments/xcii555/guard-manifest.json \
    --freeze-tag freeze-xcii555-clean-montgomery \
    --population-manifest research/experiments/xcii555/population.json \
    --attestation-out research/experiments/xcii555/freeze-attestation.json \
    --emitter arm=target/release/emit --emitter x86=target/release/emit_x86
ATTESTATION_WROTE path=research/experiments/xcii555/freeze-attestation.json manifest_sha256=7690814afdf794ca17af13d00618ba01ab4fa0c9af9d2f023f90ed3fd751a0c4 freeze_tag=freeze-xcii555-clean-montgomery freeze_commit=921fdbbdef7996b35e8f3554fd67a9769f6c22fd source_commit=921fdbbdef7996b35e8f3554fd67a9769f6c22fd tools_tree_digest=315800181e73db3453d2a6e4fab428561f4d7ab5d159c4e06df0995fc528758a emitters=arm,x86
$ target/release/guard --verify-attestation research/experiments/xcii555/freeze-attestation.json \
    --freeze-tag freeze-xcii555-clean-montgomery \
    --sealed-manifest research/experiments/xcii555/guard-manifest.json \
    --population-manifest research/experiments/xcii555/population.json
ATTESTATION_VERIFIED path=research/experiments/xcii555/freeze-attestation.json freeze_tag=freeze-xcii555-clean-montgomery source_commit=921fdbbdef7996b35e8f3554fd67a9769f6c22fd tools_tree_digest=315800181e73db3453d2a6e4fab428561f4d7ab5d159c4e06df0995fc528758a emitters=arm,x86
$ git tag -d freeze-xcii555-clean-montgomery
Deleted tag 'freeze-xcii555-clean-montgomery' (was 921fdbb)
```

This is an **identity attestation**, not the sealed population-2 census seal.
The sealed guard was not attached to the runs below (it is not needed for a
synthetic object); the jail's own denial is evidenced in §3.

## 3. Jail run — synthetic permuted object

The constructor was run inside `tools/sealed_jail.sh`, which binds only the
object, the frozen query, the emitter and runtime.  The sealed guard is not
attached (synthetic object).

```
$ tools/cap.sh --timeout 600 3G -- tools/sealed_jail.sh \
    arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT arm \
    /mnt/1tb_kingston/Tekmerion/.bench/xcii555/demont_p256_perm.o \
    /mnt/1tb_kingston/Tekmerion/research/sealed/population2/queries/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt \
    /mnt/1tb_kingston/Tekmerion/.bench/xcii555/jail-synth/answer.txt \
    /mnt/1tb_kingston/Tekmerion/.bench/xcii555/jail-synth
wrote /mnt/1tb_kingston/Tekmerion/.bench/xcii555/jail-synth/answer.txt mode=answer task=BIGNUM_DEMONT_P256_CORRECT accumulate=[1, 2, …, 36] bytes=1844
cap.sh: group=2012106 rc=0 sampled_group_peak_rss_kb=8744 max_process_vmhwm_kb=6272
```

Answer digest: `257f8e76d5995a525c30f0b77758878a00396c327ce6c634dee4a7da40cd32eb`
(1844 bytes).  It is the constructor tactic
`ARM_ACCSTEPS_TAC BIGNUM_DEMONT_P256_EXEC (1--36) (1--36)` over the decoded plan.

In-jail denial probe (same wrapper, `--run`; never reads proof content):

```
$ tools/sealed_jail.sh --run --object …/demont_p256_perm.o --workdir …/.bench/xcii555 -- /bin/sh …/probe.sh
ALLOWED object /repo/.bench/s2n-bignum/sealed/demont_p256_perm.o
DENIED /repo/.bench/s2n-bignum/arm/proofs/bignum_demont_p256.ml [absent]
DENIED /repo/.bench/s2n-bignum/arm/proofs [absent]
DENIED /repo/proofs [absent]
DENIED /repo/.bench/ml_files [absent]
DENIED /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_demont_p256.ml [absent]
DENIED /mnt/1tb_kingston/Tekmerion/proofs [absent]
probe rc=0
```

### The HOL run (one substantive kernel evaluation)

The jailed answer was applied once with the standard `tools/sealed_capture.sh`
producer (which is where `report_structured` lives; HOL is not present in the
jail, so application necessarily runs outside it), capped at 3 G / 600 s:

```
$ tools/cap.sh --timeout 600 3G -- tools/sealed_capture.sh \
    --task arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT --arch arm \
    --statement research/sealed/population2/queries/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt \
    --library-dir .bench/xcii34/gen \
    --answer .bench/xcii555/jail-synth/answer.txt \
    --object .bench/xcii555/demont_p256_perm.o \
    --cap 3G --timeout 600 --workdir .bench/xcii555/capture-synth
```

Decisive lines (verbatim, from `.bench/xcii555/capture-synth/driver.log`; also
stored at `research/experiments/xcii555/evidence/synth-driver-excerpt.txt`):

```
===EXPECTED=== f90aded4f491d3c61c0547c300af8e533540376b9e1f1925ccb072559a2c6dfc
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_P256_CORRECT conclusion_sha256=f90aded4f491d3c61c0547c300af8e533540376b9e1f1925ccb072559a2c6dfc hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=89bcd4ddcfa5d0bc1e2488474ebc8d485a0668897219f77b2f8722fa946d7a5b
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2012575 rc=0 sampled_group_peak_rss_kb=187364 max_process_vmhwm_kb=187364
```

So, for the **fresh permuted object**: `===CLOSED===`,
`status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3`, conclusion
`f90aded4f491d3c61c0547c300af8e533540376b9e1f1925ccb072559a2c6dfc` (identical to the
sealed original conclusion, because the spec is identical), object
`89bcd4ddcfa5d0bc1e2488474ebc8d485a0668897219f77b2f8722fa946d7a5b`.

The standard driver then ran its adjudicator, which refused — correctly — on the
only mismatch that a synthetic object can have:

```
Rejection: ObjectMismatch { expected: "0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808", found: "89bcd4ddcfa5d0bc1e2488474ebc8d485a0668897219f77b2f8722fa946d7a5b" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

The sealed manifest binds the *original* object digest `0083e9…`; the permuted
object is by construction a different executable (`89bcd4dd…`).  This refusal is
the expected artifact-binding behavior for a synthetic object, **not** a kernel
failure.  The kernel verdict above is therefore a **clean-object constructor
test result**, not an admitted `CheckedVerdict` and not a sealed-census claim.

## 4. Jail run — x86 alt (exposure unknown)

Target `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT`, object
`.bench/s2n-bignum/x86/p256/bignum_demont_p256_alt.o`
(sha256 `09790b968619bd6ecae2966a9aa098aa9ff6c3bc1d7d96ff0ff884c91234e766`, 1280
bytes; matches the sealed manifest).

Jailed constructor run:

```
$ tools/cap.sh --timeout 600 3G -- tools/sealed_jail.sh \
    x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT x86 \
    …/.bench/s2n-bignum/x86/p256/bignum_demont_p256_alt.o \
    …/research/sealed/population2/queries/x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT.txt \
    …/.bench/xcii555/jail-x86/answer.txt …/.bench/xcii555/jail-x86
ROUTE_REASON reason=deferred-op task=x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT
wrote …/jail-x86/answer.txt mode=answer task=BIGNUM_DEMONT_P256_ALT_CORRECT entry=0 last=59 neg=false accumulate=[1, …, 59] bytes=1848
```

Answer digest: `5d71fd4a40aab26c5988539b52aceec48a17ad08985ae3aad93a80331b130bcf`
(1848 bytes), `X86_ACCSTEPS_TAC BIGNUM_DEMONT_P256_ALT_EXEC (1--59) (1--59)`.

HOL run (one target; the driver's documented structural retry is described
below), capped at 3 G / 600 s:

```
$ tools/cap.sh --timeout 600 3G -- tools/sealed_capture.sh \
    --task x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT --arch x86 \
    --statement …/x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT.txt \
    --library-dir .bench/xcii34/gen \
    --answer .bench/xcii555/jail-x86/answer.txt \
    --object .bench/s2n-bignum/x86/p256/bignum_demont_p256_alt.o \
    --cap 3G --timeout 600 --workdir .bench/xcii555/capture-x86
```

Attempt 1 (`X86_MK_EXEC_RULE`) aborts instantly at the known constant-shape
mismatch — no proof search occurs (`6.1e-05` user CPU seconds):

```
ANSWER_EXCEPTION: Failure("X86_CONV: can't find `bytes_loaded .. .. bignum_demont_p256_alt_tmc` from ths")
```

The driver's structural retry rebuilds with `X86_MK_CORE_EXEC_RULE`.  Attempt 2
(the substantive kernel evaluation) raises inside the accumulator simulation:

```
===EXPECTED=== daec79b7c6eb1de7b518fa2a9259bbc801f1c34d6fe393698d91c6528ce04578
ANSWER_EXCEPTION: Failure("NO_TAC")
===TACTIC EXCEPTION===
Failure("NO_TAC")
===RESIDUAL===
1 subgoal (1 total)
```

Exact residual (the whole goal, unchanged):

```
`forall z x a pc.
     nonoverlapping (word pc,191) (z,8 * 4)
     ==> ensures x86
         (\s.
              bytes_loaded s (word pc) (BUTLAST bignum_demont_p256_alt_tmc) /\
              read RIP s = word pc /\
              C_ARGUMENTS [z; x] s /\
              bignum_from_memory (x,4) s = a)
         (\s.
              read RIP s = word (pc + 190) /\
              (a < p_256
               ==> bignum_from_memory (z,4) s =
                   (inverse_mod p_256 (2 EXP 256) * a) MOD p_256))
         (MAYCHANGE [RIP; RSI; RAX; RCX; RDX; R8; R9; R10; R11] ,,
          MAYCHANGE [memory :> bytes (z,8 * 4)] ,,
          MAYCHANGE SOME_FLAGS ,,
          MAYCHANGE [events])`
```

Adjudicator:

```
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=1
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

Caps: attempt 1 `rc=0 sampled_group_peak_rss_kb=307880`; attempt 2 `rc=0
sampled_group_peak_rss_kb=307808`; driver `rc=5`.  All well under 3 G.

**Outcome:** the x86 alt constructor emits a 59-step tactic but it does **not**
close; the exact residual is `Failure("NO_TAC")` in `X86_ACCSTEPS_TAC` with the
one original subgoal.  This is consistent with XCII.552 §6 ("x86 is emitted, not
checked"): the `_alt` hands need the per-step `word_sub x (word_neg y)` rewrite
and the trimmed `*_tmc` execution constant, which the generic x86 accumulator
simulation does not yet supply.  The x86 target's **exposure remains unknown**.

## 5. Labels

* **Synthetic permuted ARM object (`89bcd4dd…`) — clean-object constructor
  test.**  No human proof exists for it, and the constructor decoded it afresh;
  the kernel closed on it (`status=checked`, `hyp=0`, `frees=0`, mask `1,2,3`).
  This is **not a benchmark result, not a sealed-census result, and not an
  independent-synthesis claim.**  The source it was mechanically derived from is
  the development-exposed `demont_p256` target, so the underlying algorithm was
  still shaped by a consulted human proof.  The standard adjudicator refused it
  on `ObjectMismatch` because it is not the frozen object.
* **`x86.bignum_demont_p256_alt` — exposure unknown.**  It was emitted, not
  closed; the exact residual is recorded in §4.  No positive evidence exists
  that its human proof informed the constructor, and none that it did not; it is
  not "clean".
* **The four ARM census `demont_*` targets remain development-exposed** (their
  hand proofs' accumulator ranges were compared during development,
  `research/axis-a/construction-exposure.json`).  They were not run here.  The
  four x86 `demont*` remain `unknown`.
* **No target was upgraded to "sealed".**  No census Montgomery target is clean,
  so **no census sealed result is available tonight**.  The XCII.554
  `CheckedVerdict` for `arm.bignum_demont_p256` demonstrates the evidence path;
  it does not change the exposure class.

## 6. Non-claims and boundary

* The jail provides **filesystem isolation only**.  The same frozen emitter ran;
  the constructor was tree-isolated, but the emitted tactic was applied to the
  kernel outside the jail (HOL is not inside the jail).  The `===VERDICT===`
  line is the kernel's own read-out, with the object digest computed in the
  capture process from the ELF it actually asserted.
* The synthetic run is a genuine kernel check of a fresh executable, but its
  *conclusion* digest equals the sealed original's because the statement is the
  same.  It therefore tests the constructor's object decode + tactic on a
  renamed object; it does not manufacture an independently synthesised theorem.
* The x86 `NO_TAC` is reported as a negative result, not retried or reframed.
* No benchmark row, no `MachineSemanticCertified`, no sealed-census verdict is
  claimed.

## 7. Reproduction

```sh
# 1. clean permuted object
python3 research/experiments/xcii555/make_permuted.py
clang --target=aarch64-linux-gnu -I .bench/s2n-bignum/include \
  -c .bench/xcii555/demont_p256_perm.S -o .bench/xcii555/demont_p256_perm.o
python3 research/experiments/xcii555/evidence/verify_perm.py

# 2. reproducible emitters + freeze
tools/repro_build.sh
install -m 0755 .bench/repro-build/a/release/emit     target/release/emit
install -m 0755 .bench/repro-build/a/release/emit_x86 target/release/emit_x86
python3 research/experiments/xcii555/freeze_run.py --write
python3 research/experiments/xcii555/freeze_run.py --check

# 3. synthetic jail run + one HOL run
tools/cap.sh --timeout 600 3G -- tools/sealed_jail.sh \
  arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT arm \
  "$PWD/.bench/xcii555/demont_p256_perm.o" \
  "$PWD/research/sealed/population2/queries/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt" \
  "$PWD/.bench/xcii555/jail-synth/answer.txt" "$PWD/.bench/xcii555/jail-synth"
tools/cap.sh --timeout 600 3G -- tools/sealed_capture.sh \
  --task arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT --arch arm \
  --statement "$PWD/research/sealed/population2/queries/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt" \
  --library-dir "$PWD/.bench/xcii34/gen" \
  --answer "$PWD/.bench/xcii555/jail-synth/answer.txt" \
  --object "$PWD/.bench/xcii555/demont_p256_perm.o" \
  --cap 3G --timeout 600 --workdir "$PWD/.bench/xcii555/capture-synth"

# 4. x86 alt jail run + one HOL run
tools/cap.sh --timeout 600 3G -- tools/sealed_jail.sh \
  x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT x86 \
  "$PWD/.bench/s2n-bignum/x86/p256/bignum_demont_p256_alt.o" \
  "$PWD/research/sealed/population2/queries/x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT.txt" \
  "$PWD/.bench/xcii555/jail-x86/answer.txt" "$PWD/.bench/xcii555/jail-x86"
tools/cap.sh --timeout 600 3G -- tools/sealed_capture.sh \
  --task x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT --arch x86 \
  --statement "$PWD/research/sealed/population2/queries/x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT.txt" \
  --library-dir "$PWD/.bench/xcii34/gen" \
  --answer "$PWD/.bench/xcii555/jail-x86/answer.txt" \
  --object "$PWD/.bench/s2n-bignum/x86/p256/bignum_demont_p256_alt.o" \
  --cap 3G --timeout 600 --workdir "$PWD/.bench/xcii555/capture-x86"
```

## 8. Working tree

```
$ git --no-optional-locks status --short
?? research/experiments/xcii555/
?? research/receipts/xcii555-clean-montgomery.md
```

No commit, no push, no branch switch.  The temporary attestation tag
`freeze-xcii555-clean-montgomery` was deleted after verification.
