# XCII.645 — expanding the shared word-to-integer bridge to exact numeral power atoms

Task **T11.104.8 (P0)**. Repository `/mnt/1tb_kingston/Tekmerion`, branch
`staging`, starting HEAD `2634c6c832355076e7ac93cfbb00ce6d25b23ae8` (verified
with `git rev-parse HEAD`). No commit, push, branch switch, stash or tag was
made. `TODO.md`, `README.md`, `research/axis-a/**`, `research/sealed/**`,
generated dashboards/CSVs, `src/**`, `tests/**` and existing receipts were not
modified.

**Result in one line:** the bridge grammar now accepts exact numeral powers
(`&N pow M`, including `&2 pow 64`, and `&(B EXP M)`, including `&(2 EXP 64)`),
evaluates them to the exact `num` value, and emits `&(value)`; the live ARM
`sfs15_n5` special-form family moves from `count=0 considered=0 skipped=20`
(v2) to `count=20 considered=20 skipped=0` (new bridge), while the three
existing families stay at mod `18/18`, demont `16/16`, madd `100/100`.

## 0. Resource record

Before the runs:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          26          80           0          20          98
Swap:            125          66          59
$ df -h .
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T   63G  96% /mnt/1tb_kingston
```

Before the non-regression runs:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          26          50           0          49          98
Swap:            125          65          59
```

98 GB available (≥ 3× the 3G cap) and 63 GB free disk (above the 3 GB
floor). Every compile, link and OCaml/HOL run went through `tools/cap.sh
--timeout 900 3G --`, one HOL process at a time. No cap fired and no timeout
occurred.

Final build/run cap lines, verbatim:

```text
cap.sh: group=3972695 rc=0 sampled_group_peak_rss_kb=29252 max_process_vmhwm_kb=13552
cap.sh: group=3972730 rc=0 sampled_group_peak_rss_kb=142108 max_process_vmhwm_kb=143292
cap.sh: group=3972847 rc=0 sampled_group_peak_rss_kb=30592 max_process_vmhwm_kb=13720
cap.sh: group=3972883 rc=0 sampled_group_peak_rss_kb=29976 max_process_vmhwm_kb=13676
cap.sh: group=3972919 rc=0 sampled_group_peak_rss_kb=30560 max_process_vmhwm_kb=13732
cap.sh: group=3972955 rc=0 sampled_group_peak_rss_kb=37608 max_process_vmhwm_kb=23268
cap.sh: group=3972993 rc=0 sampled_group_peak_rss_kb=37340 max_process_vmhwm_kb=23144
cap.sh: group=3973030 rc=0 sampled_group_peak_rss_kb=29412 max_process_vmhwm_kb=22984
```

These are, in order: compile `x25_bridge.ml`, compile `dev_moduli_mod.ml`,
compile `x25_bridge_selfcheck.ml`, compile `x25_bridge_arm_probe.ml`, compile
`x25_bridge_family_probe.ml`, link `x25_bridge_selfcheck.exe`, link
`x25_bridge_arm_probe.exe`, link `x25_bridge_family_probe.exe` in
`.bench/xcii645/gen`.

The old-bridge comparison build in `.bench/xcii645/gen_old` (HEAD's
`x25_bridge.ml`, sha256 `1e452074e60401de9931b77faae92a02888d1ce29a94fb3991eaa1fa27851572`)
used the same recipe; its relevant cap lines were:

```text
cap.sh: group=3968955 rc=0 sampled_group_peak_rss_kb=31128 max_process_vmhwm_kb=13760
cap.sh: group=3968991 rc=0 sampled_group_peak_rss_kb=31220 max_process_vmhwm_kb=13716
cap.sh: group=3969026 rc=0 sampled_group_peak_rss_kb=29412 max_process_vmhwm_kb=22984
cap.sh: group=3970023 rc=0 sampled_group_peak_rss_kb=30652 max_process_vmhwm_kb=13728
cap.sh: group=3970058 rc=0 sampled_group_peak_rss_kb=37884 max_process_vmhwm_kb=23160
cap.sh: group=3970101 rc=0 sampled_group_peak_rss_kb=30172 max_process_vmhwm_kb=13904
cap.sh: group=3970136 rc=0 sampled_group_peak_rss_kb=29612 max_process_vmhwm_kb=23132
```

## 1. Files changed

| path | change |
|---|---|
| `research/dev-corpus/shared/x25_bridge.ml` | grammar extended with exact numeral power atoms (`&N pow M`, `&(B EXP M)`); exact `num` evaluation in linearization; proof step normalizes numeral powers via `REAL_OF_NUM_POW` + `NUM_REDUCE_CONV`; module header grammar comments updated |
| `tools/x25_bridge_selfcheck.ml` | positive power assertions (`&2 pow 64` exact conclusion, general `&3 pow 4`, `&(2 EXP 64)`, negative power factor), typed rejection of non-numeral powers and variable `EXP`, and power budget assertion; 54 checks total |
| `tools/x25_bridge_family_probe.ml` | new live family probe: captures raw pre-`DESUM_RULE` ARM accumulator facts, moves the leading coefficient term algebraically to produce candidate-shaped `&(val _) = rhs` equations without evaluating the power, and audits them |
| `research/receipts/xcii645-bridge-power-grammar.md` | this receipt |

Digests:

```text
b1189d97d1033b0bf0dfaa2eaefedda40f5cfe39c0b5743dbea80ebed8c249b4  research/dev-corpus/shared/x25_bridge.ml
bd6833a555fa89d4323ecd3b4b05db9c82a7ae940a9bab9bde86652a56d0c0f3  tools/x25_bridge_selfcheck.ml
54cf92b4d1d853004a82227843ede1ac110b78fadb3c8066a07af59869d9b224  tools/x25_bridge_family_probe.ml
b1189d97d1033b0bf0dfaa2eaefedda40f5cfe39c0b5743dbea80ebed8c249b4  .bench/xcii645/gen/x25_bridge.ml
ace0693902ee4d36e02ad4994b0234dd6f5b0d88ff14c4af698c2677f8a7c08c  .bench/xcii645/gen/dev_moduli_mod.ml
1eb4ca2108776307048f311b1bae9b29087c453cc53f9cc4450fac6ff19e7350  .bench/xcii645/gen/x25_bridge.cmx
8b1e3013cfa2e6fe075410e405fb91e55e89c1aa2cdbe8686098c12391a186cb  .bench/xcii645/gen/x25_bridge.cmi
36c7a17265b9f4a65b164b7f3a20b828e7144fa259f99557dd9058dfdbd4883b  .bench/xcii645/gen/dev_moduli_mod.cmx
28f7ef022fd0a1e81b050fa52f71c1d5ad770b6ee061de9f4bc7b2d7c519c557  .bench/xcii645/gen/dev_moduli_mod.cmi
```

## 2. Build and toolchain identity

The stamped HOL Light toolchain is `.bench/hol-light-stamp3/_opam`; the
preludes and `x25_defs` were copied from `.bench/xcii612/gen` into the fresh
`.bench/xcii645/gen` and used with the exact `ocamlopt.byte -pp` and
`ocamlfind ocamlopt` commands from `research/receipts/xcii612-bridge-v2-live.md`
§2, substituting `.bench/xcii645/gen`. `x25_bridge`, `dev_moduli_mod`,
`x25_bridge_selfcheck`, `x25_bridge_arm_probe` and
`x25_bridge_family_probe` were compiled fresh there. `.bench/xcii645/gen_old`
contains a fresh compile of the HEAD (`2634c6c`) `x25_bridge.ml` for the
before/after marker comparison. All commands ran under
`tools/cap.sh --timeout 900 3G --`, one process at a time.

Scratch logs and binaries under `.bench/xcii645/` (git-ignored):

```text
fe9edfa53020917894f32bccbd03c05d92661ce8668c0c84a8c979b6b50813ac  .bench/xcii645/sfs15_n5_old.log
d8b0fb5ef71373c7acef3b5271c6974d5a03a82ab2c0b618971abd52072e3390  .bench/xcii645/sfs15_n5_new.log
1b0b799a904818658e2b7070d21698ce4b26050562f1d6ab8318948c002cdda9  .bench/xcii645/selfcheck.log
3f337ef2e5f0059df0cd4590f2b23187198a23b78c1a5c3310c1b5a05d1210a7  .bench/xcii645/probe-demont-n4.log
032f2b1d26d9a3084fd6727052171642ac076b7a9e6f3aaacdac478a40801627  .bench/xcii645/probe-madd-n4.log
ee065b8ce22748c90569a3c5f923631f92845fd742d34570456fad3304fde025  .bench/xcii645/capture-c1n4.log
```

## 3. Grammar expansion

New accepted atom forms in `research/dev-corpus/shared/x25_bridge.ml`:

```text
atom ::= ... | &N pow M      (N and M numeral constants)
             | &(B EXP M)    (B and M numeral constants)
```

* `dev_rpow` is the `real_pow : real -> num -> real` constant and `dev_nexp`
  is `EXP : num -> num -> num`.
* `dev_num_pow_value` evaluates `N^M` with `Num.power_num`; failures
  (including exponent overflow) return `None` and are rejected as
  `ShapeUnsupported`, never silently accepted.
* `dev_atom_kind` / `dev_linear_shape` accept only numeral bases and numeral
  exponents. `&(val x) pow 4`, `(r:real) pow 4`, and `&(2 EXP n)` for a
  variable `n` remain outside the grammar (`ShapeUnsupported`).
* `dev_atom_num_term` replaces the raw `&` payload with the evaluated
  numeral (`mk_numeral`) during linearization, so `&2 pow 64`,
  `&(2 EXP 64)`, and `&N pow M` emit `&(value)` and the corresponding
  `value` in the `num` equation.
* `DEV_TRANSFER_TAC` rewrites numeral powers with `REAL_OF_NUM_POW` and runs
  `NUM_REDUCE_CONV` on both sides of the lifted real equation before
  `REAL_ARITH_TAC`. An intermediate revision applied the reduction only to
  the hypothesis; the madd probe rejected it because `2 EXP 64` inside
  `bitval` atoms was normalized on one side only. The final tactic reduces
  both sides consistently and all three existing families pass.

## 4. Self-check

Command (in `.bench/xcii645/gen` with the stamped toolchain, under
`tools/cap.sh --timeout 900 3G --`):

```text
./x25_bridge_selfcheck.exe
```

Relevant verbatim output:

```text
OK   candidate_accepts_pow64
     pow64: count=1 considered=1 skipped=0 failed=0
OK   pow64_transfers
OK   pow64_exact_num_conclusion
OK   general_pow_transfers
OK   exp64_transfers
OK   negative_pow_factor_transfers
OK   non_numeral_pow_base_is_shape_unsupported
OK   non_numeral_pow_product_is_shape_unsupported
OK   variable_exp_is_shape_unsupported
OK   power_budget_fires
...
X25_BRIDGE_SELFCHECK checks=54 fail=0
cap.sh: group=3973072 rc=0 sampled_group_peak_rss_kb=306716 max_process_vmhwm_kb=306812
```

The pre-existing 45 checks all still pass (the old `&2 pow 64` rejection check
was replaced by the positive/negative boundary checks; total 54).

## 5. Live family run: ARM special-form `sfs15_n5`

The raw ARM accumulator facts (pre-`DESUM_RULE`) of
`research/dev-corpus/mont/bignum_demont_sfs15_n5.o` contain `&2 pow 64`, e.g.:

```text
--(&2 pow 64) * &(bitval carry_s29) + &(val sum_s29) =
&(val mullo_s19) - &0 - &(bitval carry_s26)
```

The new probe `tools/x25_bridge_family_probe.ml` runs the ARM simulation,
captures those 20 raw facts, and algebraically moves the leading coefficient
term (`x * A + B = R ==> B = R - x * A`) to obtain the candidate-shaped
equation `&(val sum_s29) = ... + &2 pow 64 * &(bitval carry_s29)` without
evaluating or rewriting the power. All 20 raw facts move.

Command run for the **old v2 bridge** (`.bench/xcii645/gen_old`):

```text
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin \
  CAML_LD_LIBRARY_PATH=... LD_LIBRARY_PATH=... OCAMLPATH=... \
  HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 \
  X25_OBJECT=.../research/dev-corpus/mont/bignum_demont_sfs15_n5.o \
  X25_QUERY=.../research/dev-corpus/mont/query_sfs15_n5.txt \
  X25_MC=bignum_demont_dev_n5_mc X25_STEPS=31 X25_LIMBS=5 \
  X25_DIGITIZE=x X25_TAG=SFS15_N5 \
  /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- \
  /mnt/1tb_kingston/Tekmerion/.bench/xcii645/gen_old/x25_bridge_family_probe.exe \
  > /mnt/1tb_kingston/Tekmerion/.bench/xcii645/sfs15_n5_old.log 2>&1
```

Verbatim marker lines from `.bench/xcii645/sfs15_n5_old.log`:

```text
SFS15_N5_FAMILY raw=20 moved=20
DEV_TRANSFER_COUNT=0
DEV_TRANSFER_BRIDGE count=0 considered=0 skipped=20 failed=0 failures=[] irrelevant=0 unsupported=20 contributing=0 unused=0
SFS15_N5_FAMILY_TRANSFER raw=20 moved=20 transferred=0 failed=0
SFS15_N5_FAMILY_OK
SFS15_N5_RESIDUAL_GOALS=1
SFS15_N5_FAMILY_END
cap.sh: group=3970176 rc=0 sampled_group_peak_rss_kb=179284 max_process_vmhwm_kb=179348
```

(`DEV_TRANSFER_UNSUPPORTED count=20` records each candidate as
`NonIntegralAtom:NonIntegralAtom&2 pow 64` in the old bridge.)

Same command with the **new bridge** (`.bench/xcii645/gen`):

```text
env PATH=... X25_OBJECT=.../research/dev-corpus/mont/bignum_demont_sfs15_n5.o \
  X25_QUERY=.../research/dev-corpus/mont/query_sfs15_n5.txt \
  X25_MC=bignum_demont_dev_n5_mc X25_STEPS=31 X25_LIMBS=5 \
  X25_DIGITIZE=x X25_TAG=SFS15_N5 \
  /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- \
  /mnt/1tb_kingston/Tekmerion/.bench/xcii645/gen/x25_bridge_family_probe.exe \
  > /mnt/1tb_kingston/Tekmerion/.bench/xcii645/sfs15_n5_new.log 2>&1
```

Verbatim marker lines from `.bench/xcii645/sfs15_n5_new.log`:

```text
SFS15_N5_FAMILY raw=20 moved=20
DEV_TRANSFER_COUNT=20
DEV_TRANSFER_BRIDGE count=20 considered=20 skipped=0 failed=0 failures=[] irrelevant=0 unsupported=0 contributing=0 unused=0
SFS15_N5_FAMILY_TRANSFER raw=20 moved=20 transferred=20 failed=0
SFS15_N5_FAMILY_OK
SFS15_N5_RESIDUAL_GOALS=1
SFS15_N5_FAMILY_END
cap.sh: group=3975533 rc=0 sampled_group_peak_rss_kb=185632 max_process_vmhwm_kb=185632
```

Both runs used one HOL process at a time; the family probe does not close the
final goal (residual 1), it audits the accumulator transfer.

## 6. Non-regression of the three existing families

### 6.1 ARM demont `n4`

Command (§4.2 of XCII.612 with `.bench/xcii645/gen`):

```text
env PATH=... HOLLIGHT_DIR=... \
  X25_OBJECT=.../research/dev-corpus/mont/bignum_demont_dev_n4.o \
  X25_QUERY=.../research/dev-corpus/mont/query_dev_n4.txt \
  X25_MC=bignum_demont_dev_n4_mc X25_STEPS=25 X25_LIMBS=4 \
  X25_DIGITIZE=x X25_TAG=MONT_DEMONT_N4 \
  tools/cap.sh --timeout 900 3G -- \
  .bench/xcii645/gen/x25_bridge_arm_probe.exe \
  > .bench/xcii645/probe-demont-n4.log 2>&1
```

Verbatim:

```text
DEV_TRANSFER_COUNT=16
DEV_TRANSFER_BRIDGE count=16 considered=16 skipped=0 failed=0 failures=[] irrelevant=0 unsupported=0 contributing=0 unused=0
MONT_DEMONT_N4_ACCUMULATOR desummed=16 transferred=16 failed=0
MONT_DEMONT_N4_PROBE_OK
MONT_DEMONT_N4_RESIDUAL_GOALS=1
MONT_DEMONT_N4_PROBE_END
cap.sh: group=3974794 rc=0 sampled_group_peak_rss_kb=176048 max_process_vmhwm_kb=176048
```

Matches v1/v2's 16/16.

### 6.2 ARM madd `n4`

Command (§4.3 of XCII.612 with `.bench/xcii645/gen`, `X25_DIGITIZE=x,y,w`,
`X25_STEPS=180`):

```text
env PATH=... HOLLIGHT_DIR=... \
  X25_OBJECT=.../research/dev-corpus/mont/bignum_madd_dev_n4.o \
  X25_QUERY=.../research/dev-corpus/mont/query_madd_n4.txt \
  X25_MC=bignum_madd_dev_n4_mc X25_STEPS=180 X25_LIMBS=4 \
  X25_DIGITIZE=x,y,w X25_TAG=MADD_N4 \
  tools/cap.sh --timeout 900 3G -- \
  .bench/xcii645/gen/x25_bridge_arm_probe.exe \
  > .bench/xcii645/probe-madd-n4.log 2>&1
```

Verbatim:

```text
DEV_TRANSFER_COUNT=100
DEV_TRANSFER_BRIDGE count=100 considered=100 skipped=0 failed=0 failures=[] irrelevant=0 unsupported=0 contributing=0 unused=0
MADD_N4_ACCUMULATOR desummed=100 transferred=100 failed=0
MADD_N4_PROBE_OK
MADD_N4_RESIDUAL_GOALS=1
MADD_N4_PROBE_END
cap.sh: group=3974078 rc=0 sampled_group_peak_rss_kb=232104 max_process_vmhwm_kb=232104
```

Matches v1/v2's 100/100.

### 6.3 x86 mod `c1_n4` capture

Re-run with the existing bound answer `.bench/xcii612/out/c1_n4.answer` and
manifest `.bench/xcii598/x86-mod-manifest.json`, new library
`.bench/xcii645/gen`, leaving `src/**` and the answer untouched:

```text
tools/cap.sh --timeout 900 3G -- tools/sealed_capture.sh \
  --task x86.bignum_mod_varlen_dev_c1_n4.BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT \
  --arch x86 \
  --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n4.txt \
  --library-dir .bench/xcii645/gen \
  --extra-module x25_bridge --extra-module dev_moduli_mod \
  --sealed-manifest .bench/xcii598/x86-mod-manifest.json \
  --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n4.o \
  --answer .bench/xcii612/out/c1_n4.answer \
  --exec-ctor X86_MK_CORE_EXEC_RULE \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii645/final-c1n4 \
  --cap 3G --timeout 900
```

Verbatim decisive lines from `.bench/xcii645/capture-c1n4.log`:

```text
DEV_TRANSFER_COUNT=9
DEV_TRANSFER_BRIDGE count=9 considered=9 skipped=1844 failed=0 failures=[] irrelevant=1844 unsupported=0 contributing=4 unused=5
DEV_TRANSFER_COUNT=9
DEV_TRANSFER_BRIDGE count=9 considered=9 skipped=1347 failed=0 failures=[] irrelevant=1347 unsupported=0 contributing=0 unused=9
DEV_TRANSFER_COUNT=18
DEV_TRANSFER_BRIDGE count=18 considered=18 skipped=1621 failed=0 failures=[] irrelevant=1621 unsupported=0 contributing=0 unused=18
===VERDICT=== status=checked theorem=BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT conclusion_sha256=1e9c307908b53c3cafc3d655479562207f09438c5ddafb18ba8d150aafb11ac8 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5ab06f0bb4adcddcbf8bc08cce33361fb407611d570c888b3cd05a5e664d1d37
===CLOSED===
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=3976412 rc=0 sampled_group_peak_rss_kb=386656 max_process_vmhwm_kb=386656
cap.sh: group=3976132 rc=0 sampled_group_peak_rss_kb=39536 max_process_vmhwm_kb=6212
```

The final report site is `count=18 considered=18 skipped=1621 failed=0`,
matching XCII.612's post-fix 18/18.

### 6.4 Side-by-side

| family | v1/v2 baseline | new bridge (XCII.645) |
|---|---|---|
| mod `c1_n4` final report site | `count=18 considered=18 skipped=1621 failed=0` | `count=18 considered=18 skipped=1621 failed=0` |
| demont `n4` | `count=16 considered=16 skipped=0 failed=0` | `count=16 considered=16 skipped=0 failed=0` |
| madd `n4` | `count=100 considered=100 skipped=0 failed=0` | `count=100 considered=100 skipped=0 failed=0` |
| sfs15 `n5` raw accumulator candidates (new live family) | old v2: `count=0 considered=0 skipped=20 failed=0` | new: `count=20 considered=20 skipped=0 failed=0` |

## 7. Not run / scope

* Only the `sfs15_n5` special-form ARM family was run as the live power-family
  probe; `sfs32` and the other `sfs15` widths were not separately probed.
  `sfs15_n5` is a real dev-corpus routine and its 20 raw accumulator facts all
  contain `&2 pow 64`; the old v2 bridge could not select or transfer any of
  them.
* The x86 mod capture re-used the existing bound answer and manifest; no
  answer was regenerated and no `src/**` change was made.
* No Rust test suite was run for this bridge-only change; no Rust source was
  modified.
* The family probe's algebraic move (`DEV_FAMILY_MOVE`) is a rearrangement
  used only to obtain the candidate-shaped equation from the raw pre-`DESUM_RULE`
  accumulator fact; it does not evaluate `&2 pow 64`. Power evaluation happens
  in the bridge's linearization, as required.
