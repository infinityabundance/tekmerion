# XCII.612 — live re-run of the shared bridge v2 on mod, Montgomery and madd (and a v2 regression fixed)

Task **T11.104.2 (P0)**. Repository `/mnt/1tb_kingston/Tekmerion`, branch
`staging`, starting commit `f3ff0a0` (observed with `git --no-pager log -n 5
--oneline`). Changes are left in the working tree; no branch, commit, push or
tag was made. No subagent was spawned.

**Result in one line:** with the v2 bridge as committed, the live x86 mod
capture dropped from v1's 18 transferred to 16 (two grammar-valid accumulator
equations were excluded by the goal-directed closure). The regression was
fixed in `research/dev-corpus/shared/x25_bridge.ml` (the two tactics keep the
grammar-complete transfer set while the closure still classifies/reports);
after the fix the three live families are: mod **18/18** (v1 18/18), demont
**16/16** (v1 16/16), madd **100/100** (v1 100/100), with `failed=0`
everywhere.

## 0. Resource record

Before the runs:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          26          67           0          33          99
Swap:            125          15         109
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme0n1p1  1.3T  1.2T   72G  95% /mnt/1tb_kingston
```

99 GB available (≥ 3× the 12G cap) and 72 GB free disk (above the 3 GB floor).
Every OCaml compile/link/self-check, both ARM probes, both x86 captures, the
release rebuild and both Rust suites ran through `tools/cap.sh`; one OCaml/HOL
process at a time. No cap fired and no timeout occurred.

| run | purpose | cap / timeout | `sampled_group_peak_rss_kb` |
|---|---|---|---|
| `gen` compiles (bridge, moduli, selfcheck, probe) | fresh build of v2 helper library | 3G / 900 s | 14 000–140 300 |
| `gen` links (selfcheck, ARM probe) | executables | 3G / 900 s | 29 752 / 37 400 |
| `probe-demont-n4` | ARM demont probe, v2 before fix | 3G / 900 s | 178 264 |
| `probe-madd-n4` | ARM madd probe, v2 before fix | 3G / 900 s | 231 980 |
| `capture-c1n4` | x86 mod capture, v2 before fix | 3G / 900 s | 385 604 |
| `debug-c1n4`, `debug2-c1n4` | scratch diagnostics (outside-closure identities) | 3G / 900 s | 385 456 / 385 824 |
| `selfcheck` | 45 assertions after fix | 3G / 900 s | 304 844 |
| `probe-demont-n4-fixed` | ARM demont probe after fix | 3G / 900 s | 177 464 |
| `probe-madd-n4-fixed` | ARM madd probe after fix | 3G / 900 s | 230 668 |
| `final-c1n4` | x86 mod capture after fix | 3G / 900 s | 384 612 |
| `cargo test --offline --lib` | library suite | 12G | 36 316 |
| `cargo test --offline` | full suite | 12G | 287 944 |

## 1. Files changed

| path | change |
|---|---|
| `research/dev-corpus/shared/x25_bridge.ml` | `dev_transfer_audit` gains `?(transfer_outside_closure = false)`; when true, grammar-valid candidates outside the target closure are transferred with contribution `outside-closure` and counted unused; `DEV_TRANSFER_ALL` / `DEV_TRANSFER_ALL_REPORT` pass `true`. Default `dev_transfer_audit ~target` minimal-closure selection is unchanged. |
| `tools/x25_bridge_selfcheck.ml` | one assertion added (`outside_closure_transfer_keeps_count`), 45 checks total |
| `research/receipts/xcii612-bridge-v2-live.md` | this receipt |

No `src/` or `tests/` file needed a change: the marker fields keep their
names and order and the new fields/lines remain additive; the only Rust
consumer is the `DEV_TRANSFER_ALL_REPORT` call emitted into the answer.
`research/dev-corpus/mod/dev_moduli_mod.ml` was not edited; the copies in
`.bench/xcii612/gen` are byte copies of the working-tree files.

Digests observed after the fix:

```text
$ sha256sum research/dev-corpus/shared/x25_bridge.ml tools/x25_bridge_selfcheck.ml \
    .bench/xcii612/gen/x25_bridge.ml .bench/xcii612/gen/dev_moduli_mod.ml \
    .bench/xcii612/gen/x25_bridge.cmx .bench/xcii612/gen/x25_bridge.cmi \
    .bench/xcii612/gen/dev_moduli_mod.cmx .bench/xcii612/gen/dev_moduli_mod.cmi \
    .bench/xcii612/out/c1_n4.answer target/release/emit_x86
1e452074e60401de9931b77faae92a02888d1ce29a94fb3991eaa1fa27851572  research/dev-corpus/shared/x25_bridge.ml
995115efefee9cd8e7c13e3d7b710092b0d22dd209e0e520cc2367f167f772db  tools/x25_bridge_selfcheck.ml
1e452074e60401de9931b77faae92a02888d1ce29a94fb3991eaa1fa27851572  .bench/xcii612/gen/x25_bridge.ml
ace0693902ee4d36e02ad4994b0234dd6f5b0d88ff14c4af698c2677f8a7c08c  .bench/xcii612/gen/dev_moduli_mod.ml
8b71965181b05509b1324dd6763abe1af2c97fcf827e18b7b5da226af3405a13  .bench/xcii612/gen/x25_bridge.cmx
eda1d5cc183bc44cc7e748da479fd78049aa5c9d05dd959bc5d82ac92f4fc175  .bench/xcii612/gen/x25_bridge.cmi
3c7e9bfa00cb004727dca39a759f633a2de6263997dfcaae04dbe1abcfba2bdb  .bench/xcii612/gen/dev_moduli_mod.cmx
95effd5e702d5da31bfbcbc1d177ffde13c22cb259295b651cbe415789c870ec  .bench/xcii612/gen/dev_moduli_mod.cmi
237e314847e2fceb0d235a97748cafab42b3502a8b68e4d3020f9ad8e5cbb0d7  .bench/xcii612/out/c1_n4.answer
4c3867d871c257a781e8ea9f3d387a2a5a5b1613d40f7177ea38c1c9fd23bda8  target/release/emit_x86
```

The capture manifest recorded the same helper digests
(`helper_library=.../x25_bridge.ml sha256=1e452074…` and
`helper_library=.../dev_moduli_mod.ml sha256=ace06939…` in
`.bench/xcii612/final-c1n4.log`).

## 2. Build and toolchain identity

The stamped HOL Light toolchain is `.bench/hol-light-stamp3/_opam`; the
preludes and `x25_defs` were copied from `.bench/xcii34/gen` into
`.bench/xcii612/gen`. The release rebuild was incremental:

```text
$ tools/cap.sh 12G -- cargo build --release --offline 2>&1 | tail -20
Finished `release` profile [optimized] target(s) in 0.05s
cap.sh: group=1063959 rc=0 sampled_group_peak_rss_kb=21624 max_process_vmhwm_kb=24832
```

The binary digest is `4c3867d8…`.

The exact compile/link commands used for the fresh v2 library in
`.bench/xcii612/gen` (run from that directory; all under this exact
`env PATH=... CAML_LD_LIBRARY_PATH=... LD_LIBRARY_PATH=... OCAMLPATH=...
HOLLIGHT_DIR=...` prefix with `tools/cap.sh --timeout 900 3G --`):

```text
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlopt.byte -pp 'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3" pa_j.cmo' -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii612/gen -I . -I +unix -c x25_bridge.ml -w -a
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlopt.byte -pp 'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3" pa_j.cmo' -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii612/gen -I . -I +unix -c dev_moduli_mod.ml -w -a
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlopt.byte -pp 'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3" pa_j.cmo' -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii612/gen -I . -I +unix -c x25_bridge_selfcheck.ml -w -a
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlopt.byte -pp 'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3" pa_j.cmo' -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii612/gen -I . -I +unix -c x25_bridge_arm_probe.ml -w -a
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlfind ocamlopt -package zarith,unix -linkpkg /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/hol_lib.cmxa -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii612/gen /mnt/1tb_kingston/Tekmerion/.bench/xcii612/gen/x25_prelude_x86.cmx x25_bridge.cmx x25_bridge_selfcheck.cmx -o x25_bridge_selfcheck.exe
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlfind ocamlopt -package zarith,unix -linkpkg /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/hol_lib.cmxa -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii612/gen /mnt/1tb_kingston/Tekmerion/.bench/xcii612/gen/x25_prelude_arm.cmx x25_defs.cmx x25_bridge.cmx x25_bridge_arm_probe.cmx -o x25_bridge_arm_probe.exe
```

All four `-c` compiles exited 0 (`cap.sh: rc=0`, peak 13.7–140.3 MB) and both
links exited 0 (peak 29.8 MB and 37.4 MB). The pre-fix build and the post-fix
rebuild used the same commands.

`target/release/emit_x86` emitted the c1_n4 answer:

```text
$ target/release/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n4.o --query research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n4.txt --theorem BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT --op mod --dev-object-root research/dev-corpus --mode answer --out .bench/xcii612/out/c1_n4.answer
ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial
ROUTE_REASON reason=varlen-mod-x86 limbs=4 chain=[9, 10, 11, 12] flag=12 mask=13 restore=[16, 17, 18, 19] head=22 test=49 tail=49 counter=RSI result=["R8", "R9", "R10", "R11"] input=RCX
wrote .bench/xcii612/out/c1_n4.answer mode=answer task=BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT entry=10 last=72 neg=false accumulate=[3, 9, 10, 11, 12, 16, 17, 18, 19, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 44, 45, 46, 47] bytes=28957
```

## 3. The v2 regression: mod count dropped 18 → 16

Before any edit, the current answer captured with the v2 bridge produced
three `DEV_TRANSFER_ALL_REPORT` invocations (the current emitter's answer has
three report sites; the XCII.602 answer had one). Key lines from
`.bench/xcii612/capture-c1n4.log`:

```text
DEV_TRANSFER_COUNT=8
DEV_TRANSFER_BRIDGE count=8 considered=9 skipped=1844 failed=0 failures=[] irrelevant=1845 unsupported=0 contributing=4 unused=4
DEV_TRANSFER_COUNT=8
DEV_TRANSFER_BRIDGE count=8 considered=9 skipped=1347 failed=0 failures=[] irrelevant=1348 unsupported=0 contributing=0 unused=8
DEV_TRANSFER_COUNT=16
DEV_TRANSFER_BRIDGE count=16 considered=18 skipped=1621 failed=0 failures=[] irrelevant=1623 unsupported=0 contributing=0 unused=16
```

The final invocation is the one matching v1's recorded 18-candidate context
(`considered=18`), and its `count` had dropped to 16.

**Diagnosis.** Two grammar-valid candidates were outside the goal's syntactic
atom closure and v2's `DEV_TRANSFER_ALL`/`DEV_TRANSFER_ALL_REPORT` passed
`~target:concl` to the closure-filtered audit. A scratch instrumented copy of
the bridge (`.bench/xcii612/gen_dbg`, logs `.bench/xcii612/debug-c1n4.log` and
`debug2-c1n4.log`) printed the excluded candidates:

```text
DEV_BRIDGE_OUTSIDE f0dfdb08b5195eadb &(val sum_s11) =
-- &18446744073709551616 * &(bitval carry_s11) +
&(bitval (read CF s10)) +
&(val (read RBP s10))
DEV_BRIDGE_OUTSIDE f575326b7ebb4fa87 &(val sum_s20) =
&18446744073709551616 * &(bitval carry_s20) + -- &1 * &(bitval (read CF s19))
```

Neither atom set is reachable from the target atoms
`[bitval carry_s19, bitval carry_s17, bitval carry_s24, val (word_sub (word
(i + 1)) (word 1))]`, so the closure marked them `irrelevant` and excluded
them from `dev_transferred`. v1 transferred every grammar-valid candidate
regardless of reachability, hence the 18 → 16 drop. The proof still closed
after the drop, but the reviewer's parity criterion treats any count drop as a
v2 regression.

**Fix (`research/dev-corpus/shared/x25_bridge.ml`).** The goal-directed
closure remains the default selection and reporting mechanism for direct
`dev_transfer_audit ~target` callers (all existing self-check assertions pass),
but the two tactics now keep the v1 grammar-complete transfer set:

* `dev_transfer_audit` gains `?(transfer_outside_closure = false)`. When true,
  a grammar-valid candidate outside the closure is attempted/transferred like
  an in-closure candidate; its outcome keeps `dev_outcome_in_closure = false`,
  its contribution is `outside-closure`, and it is counted as `unused`.
* `DEV_TRANSFER_ALL` and `DEV_TRANSFER_ALL_REPORT` pass
  `~transfer_outside_closure:true`.
* `tools/x25_bridge_selfcheck.ml` pins the new behaviour with
  `outside_closure_transfer_keeps_count` (the synthetic `hG3` outside closure
  is transferred when the flag is true while `dev_outcome_in_closure=false` and
  `dev_contribution=["outside-closure"]`, `dev_unused=1`).

The self-check build updated: `X25_BRIDGE_SELFCHECK checks=45 fail=0` with
`cap.sh: group=1070252 rc=0 sampled_group_peak_rss_kb=304844
max_process_vmhwm_kb=304844` (44 pre-existing assertions plus the new one).

## 4. Three-family results

### 4.1 mod (x86, varlen corpus capture `c1_n4`)

Capture command (post-fix, fresh `.bench/xcii612/final-c1n4`, library
`.bench/xcii612/gen`):

```text
$ tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c1_n4.BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n4.txt --library-dir .bench/xcii612/gen --extra-module x25_bridge --extra-module dev_moduli_mod --sealed-manifest .bench/xcii598/x86-mod-manifest.json --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n4.o --answer .bench/xcii612/out/c1_n4.answer --exec-ctor X86_MK_CORE_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii612/final-c1n4 --cap 3G --timeout 900
```

Verbatim marker and outcome lines from `.bench/xcii612/final-c1n4.log`:

```text
DEV_TRANSFER_COUNT=9
DEV_TRANSFER_BRIDGE count=9 considered=9 skipped=1844 failed=0 failures=[] irrelevant=1844 unsupported=0 contributing=4 unused=5
DEV_TRANSFER_COUNT=9
DEV_TRANSFER_BRIDGE count=9 considered=9 skipped=1347 failed=0 failures=[] irrelevant=1347 unsupported=0 contributing=0 unused=9
DEV_TRANSFER_COUNT=18
DEV_TRANSFER_BRIDGE count=18 considered=18 skipped=1621 failed=0 failures=[] irrelevant=1621 unsupported=0 contributing=0 unused=18
DEV_TRANSFER_UNSUPPORTED count=0 failures=[]
DEV_TRANSFER_CONTRIBUTION target=[bitval carry_s19,bitval carry_s17,bitval carry_s24,val (word_sub (word (i + 1)) (word 1))] contributing=0 unused=18 transferred=[f3c2faedb13e209af:unused;f5c3d0cecc39c69f2:unused;f0eab7cd084c8b7fe:unused;f7a2ec369b3af59a5:unused;f0dfdb08b5195eadb:outside-closure;f40b5367569074aff:unused;f2699a7e49163483a:unused;f51b1e627507adf29:unused;f3a2986d3f2fddcfb:unused;f79f962cffa7bb2c9:unused;f5e63753b0a2c6d9f:unused;f6e2163c087e90a82:unused;f113a4a0e6201a37c:unused;f575326b7ebb4fa87:outside-closure;f037604882272cb82:unused;f0bc56f57f8f5c943:unused;f5f79bf3cc947c3a8:unused;f332e0f21d60df661:unused]
SHORT0_CLOSED
SHORT1_CLOSED
SHORT2_CLOSED
SHORT3_CLOSED
K4_CLOSED
INIT_BIGNUM_CLOSED
PRES_CLOSED
===VERDICT=== status=checked theorem=BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT conclusion_sha256=1e9c307908b53c3cafc3d655479562207f09438c5ddafb18ba8d150aafb11ac8 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5ab06f0bb4adcddcbf8bc08cce33361fb407611d570c888b3cd05a5e664d1d37
===RESIDUAL===
===CLOSED===
cap.sh: group=1072762 rc=0 sampled_group_peak_rss_kb=384612 max_process_vmhwm_kb=384612
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

**Comparison to v1.** v1 (`research/receipts/xcii602-bridge.md` §4.1):

```text
DEV_TRANSFER_COUNT=18
DEV_TRANSFER_BRIDGE count=18 considered=18 skipped=1565 failed=0 failures=[]
```

Post-fix v2: `count=18 considered=18 failed=0` — matches v1. `skipped=1621`
is **larger**, not a drop: the current emitted answer is 28 957 bytes with
three `DEV_TRANSFER_ALL_REPORT` sites (XCII.602's stored answer
`.bench/xcii602/c1n4.answer` was 6 590 bytes with one site), so the live
context contains 1 639 assumptions rather than v1's 1 583 (18 considered +
1 621 skipped here; 18 + 1 565 there, a 56-assumption difference). The same
`skipped=1621` appears in the already-committed `.bench/xcii609/final-c1n4.log`
and `.bench/xcii611/capture-c1n4.log`; it is a property of the current answer
context, not a v2 bridge change. The first two report sites also rose from
8/9 to 9/9 after the fix (the same outside-closure `sum_s13` candidate is now
transferred).

### 4.2 Montgomery (ARM demont corpus capture `n4`)

Probe command (post-fix; the pre-fix run used `.bench/xcii612/gen` before the
edit and the same env overrides):

```text
$ cd /mnt/1tb_kingston/Tekmerion/.bench/xcii612/gen && env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 X25_OBJECT=/mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/bignum_demont_dev_n4.o X25_QUERY=/mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/query_dev_n4.txt X25_MC=bignum_demont_dev_n4_mc X25_STEPS=25 X25_LIMBS=4 X25_DIGITIZE=x X25_TAG=MONT_DEMONT_N4 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/xcii612/gen/x25_bridge_arm_probe.exe > /mnt/1tb_kingston/Tekmerion/.bench/xcii612/probe-demont-n4-fixed.log 2>&1
```

Verbatim marker lines from `probe-demont-n4-fixed.log`:

```text
DEV_TRANSFER_COUNT=16
DEV_TRANSFER_BRIDGE count=16 considered=16 skipped=0 failed=0 failures=[] irrelevant=0 unsupported=0 contributing=0 unused=0
DEV_TRANSFER_UNSUPPORTED count=0 failures=[]
MONT_DEMONT_N4_ACCUMULATOR desummed=16 transferred=16 failed=0
MONT_DEMONT_N4_PROBE_OK
MONT_DEMONT_N4_RESIDUAL_GOALS=1
MONT_DEMONT_N4_PROBE_END
cap.sh: group=1071258 rc=0 sampled_group_peak_rss_kb=177464 max_process_vmhwm_kb=177464
```

The pre-fix run (`probe-demont-n4.log`) produced the identical counts
(`count=16 considered=16 skipped=0 failed=0`, `desummed=16 transferred=16
failed=0`; `cap.sh: group=1062658 rc=0 sampled_group_peak_rss_kb=178264`).
**Matches v1's 16/16.**

### 4.3 madd (ARM private corpus routine `n4`)

Probe command (post-fix; `X25_DIGITIZE=x,y,w`, `X25_STEPS=180`):

```text
$ cd /mnt/1tb_kingston/Tekmerion/.bench/xcii612/gen && env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 X25_OBJECT=/mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/bignum_madd_dev_n4.o X25_QUERY=/mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/query_madd_n4.txt X25_MC=bignum_madd_dev_n4_mc X25_STEPS=180 X25_LIMBS=4 X25_DIGITIZE=x,y,w X25_TAG=MADD_N4 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/xcii612/gen/x25_bridge_arm_probe.exe > /mnt/1tb_kingston/Tekmerion/.bench/xcii612/probe-madd-n4-fixed.log 2>&1
```

Verbatim marker lines from `probe-madd-n4-fixed.log`:

```text
DEV_TRANSFER_COUNT=100
DEV_TRANSFER_BRIDGE count=100 considered=100 skipped=0 failed=0 failures=[] irrelevant=0 unsupported=0 contributing=0 unused=0
DEV_TRANSFER_UNSUPPORTED count=0 failures=[]
MADD_N4_ACCUMULATOR desummed=100 transferred=100 failed=0
MADD_N4_PROBE_OK
MADD_N4_RESIDUAL_GOALS=1
MADD_N4_PROBE_END
cap.sh: group=1071848 rc=0 sampled_group_peak_rss_kb=230668 max_process_vmhwm_kb=230668
```

The pre-fix run (`probe-madd-n4.log`) produced the identical counts
(`count=100 considered=100 skipped=0 failed=0`, `desummed=100 transferred=100
failed=0`; `cap.sh: group=1063248 rc=0 sampled_group_peak_rss_kb=231980`).
**Matches v1's 100/100.**

### 4.4 Side-by-side

| family | v1 expected | v2 before fix | v2 after fix |
|---|---|---|---|
| mod `c1_n4` (final report site) | `count=18 considered=18 skipped=1565 failed=0` | `count=16 considered=18 skipped=1621 failed=0` | `count=18 considered=18 skipped=1621 failed=0` |
| demont `n4` | `count=16 considered=16 skipped=0 failed=0` | `count=16 considered=16 skipped=0 failed=0` | `count=16 considered=16 skipped=0 failed=0` |
| madd `n4` | `count=100 considered=100 skipped=0 failed=0` | `count=100 considered=100 skipped=0 failed=0` | `count=100 considered=100 skipped=0 failed=0` |

No failure appeared in any family (`failed=0` everywhere). The mod `skipped`
delta is the current answer's 56 extra in-scope assumptions, documented in §4.1.

## 5. Tests

### 5.1 OCaml self-check

After the fix:

```text
$ env PATH=... tools/cap.sh --timeout 900 3G -- ./.bench/xcii612/gen/x25_bridge_selfcheck.exe
...
OK   marker_unsupported_line
X25_BRIDGE_SELFCHECK checks=45 fail=0
cap.sh: group=1070252 rc=0 sampled_group_peak_rss_kb=304844 max_process_vmhwm_kb=304844
```

(Exit status 0; the 44 pre-existing assertions all passed and the added
`outside_closure_transfer_keeps_count` assertion passed. The pre-fix run had
`checks=44 fail=0`.)

### 5.2 Rust library suite (verbatim tail)

```text
$ tools/cap.sh 12G -- cargo test --offline --lib 2>&1 | tail -10
test tools::proof_object::tests::frontier_releases_theorems_on_their_last_consumer ... ok
test tools::config::tests::declared_binary_vars_match_the_source ... ok
test tools::arith_derive::linear_certificate::tests::the_montmul_product_reduction_telescope_is_an_integer_certificate ... ok
test tools::proof_object::tests::alpha_eq_oracle_generated_corpus ... ok
test tools::emit::backend_tests::the_madd_query_declares_the_trimmed_code_span ... ok
test tools::emit::backend_tests::the_default_madd_answer_is_byte_identical_without_the_baseline_flag ... ok

test result: ok. 1002 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.31s

cap.sh: group=1074427 rc=0 sampled_group_peak_rss_kb=36316 max_process_vmhwm_kb=28412
```

### 5.3 Rust full suite (verbatim tail)

```text
$ tools/cap.sh 12G -- cargo test --offline 2>&1 | tail -30
independently_constructed: yes=0 no=45 unknown=227
statement_bound: yes=272 no=0 unknown=0
revoked: yes=0 no=272 unknown=0
currently_admissible: yes=271 no=1 unknown=0
evidence_key: available=0 unavailable=272
proof_key: available=0 unavailable=272
construction_key: available=0 unavailable=272
observation_key: available=0 unavailable=272
collection_key: unknown reason=unavailable-observation-key n=272 type=ordered-log
evidence_key_admitted 0 refused 272
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 46 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=0 unavailable=0 current_artifact_superseded=0
freeze_authenticity: no
bindings: statement=272/272 executable=272/272 certificate=226/272 semantics=272/272 dependencies=272/272 target_manifest=272/272 kernel=0/272 engine=0/272 configuration=0/272 ledger=272/272 observation=272/272 transcript=0/272 verdict=272/272
  freeze engine_binaries target/release/emit: no digest-mismatch:recorded=9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219:actual=1583f4212060bcd17365fa4769c870fd7eade3dcca8d077cb66735dda30326b7
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:recorded=75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb:actual=4c3867d871c257a781e8ea9f3d387a2a5a5b1613d40f7177ea38c1c9fd23bda8
  freeze cargo_lock Cargo.lock: no digest-mismatch:recorded=ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3:actual=2e996d2f5b12528184546ed9e1119eb5a9d3b44d3b529c281a51f0daaf10542d

note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    regenerated_dimensions_reproduce_the_hand_guided_row

test result: FAILED. 24 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.62s

error: test failed, to rerun pass `--test evidence_lifecycle`
cap.sh: group=1075506 rc=101 sampled_group_peak_rss_kb=287944 max_process_vmhwm_kb=146172
```

The only failure is the known pre-existing
`evidence_lifecycle::regenerated_dimensions_reproduce_the_hand_guided_row`;
no new failure appeared. The 1002-test library suite passed.

## 6. Receipt lint and working tree

Receipt lint command and tail (this new receipt is not an offender; the five
listed offenders are pre-existing receipts):

```text
$ python3 tools/receipt_lint.py 2>&1 | tail -12
334: [no-commit-claim] tactics plus `p256_alt.answer` / `madd.answer`, and the test log. No commit or push.
REFUSED receipts/xcii589-montmul-core.md
  361: [no-commit-claim] `residual-n4*.txt`, and `arm-manifest.json`. No commit or push.
receipt_lint: 7 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
receipt_lint: 5 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Working tree at the end (changes are left uncommitted for the orchestrator):

```text
$ git --no-optional-locks status --short
 M research/dev-corpus/shared/x25_bridge.ml
 M tools/x25_bridge_selfcheck.ml
?? research/receipts/xcii612-bridge-v2-live.md
$ git --no-pager diff --stat
 research/dev-corpus/shared/x25_bridge.ml | 68 +++++++++++++++++++++++++++++++++-------------------
 tools/x25_bridge_selfcheck.ml            | 13 ++++++++++
 2 files changed, 57 insertions(+), 24 deletions(-)
```

## 7. Unverified / not reached

* `research/axis-a/**` was not modified and no sealed claim was added; the
  three families are development-exposed corpus runs (mod capture is a corpus
  capture whose verdict is ADMITTED, not a sealed axis-a claim).
* No `cargo clippy` run was made in this task (not requested); only the
  required `cargo test` commands were run.
* The `free -g` record is before the long runs; no post-run `free -g` snapshot
  was taken.
* The pre-fix mod capture and both pre-fix probes used the same compiled v2
  library from the working tree prior to the edit; the post-fix re-runs used a
  clean rebuild from the edited working-tree file (same source digest recorded
  in the capture manifest).
* The two excluded candidates (`sum_s11`, `sum_s20`) were identified via a
  scratch instrumented copy of the bridge; the patch is not part of any
  committed file, and the scratch logs remain under git-ignored `.bench/xcii612`.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
