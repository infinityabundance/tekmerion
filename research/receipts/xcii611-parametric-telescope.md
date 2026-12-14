# XCII.611 — parametric weighted carry-chain telescope and terminal carry

Task **T11.104.1 (P0)**. Repository `/mnt/1tb_kingston/Tekmerion`, branch
`staging`, starting at commit `3dfae60`. Git history was left to the
orchestrator; the changes are in the working tree.

**Result in one line:** the weighted carry-chain telescope is now parametric in
`n` and proved by induction on `n` (`DEV_WC_TEL_LT`, `DEV_WC_TEL_N`), the
terminal-carry lemma is proved at every `n >= 1`
(`DEV_TERMINAL_CARRY_ZERO_N`), the existing 4-limb
`DEV_WEIGHTED_CARRY_TELESCOPE` is re-derived as its `n = 4` corollary with the
identical XCII.607 statement, width 5–9 instances all kernel-check with `hyp=0`,
the `c1_n4`/`c1_n6`/`c1_n8` varlen-mod captures remain admitted
(`status=checked`, `hyp=0`, `frees=0`), and the montmul corpus n=5–9 remains
refused at emission before any kernel close.

## 0. Resource record

Observed before the load-check and capture runs:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          25          69           0          31          99
Swap:            125          15         109
$ df -h /mnt/1tb_kingston/Tekmerion | tail -1
/dev/nvme0n1p1  1.3T  1.2T   72G  95% /mnt/1tb_kingston
```

Observed before the Rust suite:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          25          67           0          33          99
Swap:            125          15         109
```

All OCaml compiles, links, load-check runs, captures and Rust tests ran through
`tools/cap.sh`. No cap fired and no timeout occurred. Observed wrapper lines:

| step | cap | `cap.sh` line |
|---|---|---|
| compile `x25_bridge.ml` (load-check scratch) | 3G / 900 s | `cap.sh: group=1035271 rc=0 sampled_group_peak_rss_kb=29752 max_process_vmhwm_kb=13688` |
| compile `dev_moduli_mod.ml` (load-check scratch) | 3G / 900 s | `cap.sh: group=1035238 rc=0 sampled_group_peak_rss_kb=140452 max_process_vmhwm_kb=140676` |
| compile `dev_moduli_check.ml` | 3G / 900 s | `cap.sh: group=1035485 rc=0 sampled_group_peak_rss_kb=30928 max_process_vmhwm_kb=13676` |
| link `dev_moduli_check.exe` | 3G / 900 s | `cap.sh: group=1035522 rc=0 sampled_group_peak_rss_kb=37388 max_process_vmhwm_kb=23120` |
| run `dev_moduli_check.exe` | 3G / 900 s | `cap.sh: group=1035561 rc=0 sampled_group_peak_rss_kb=308140 max_process_vmhwm_kb=308140` |
| compile capture `x25_bridge.ml` | 3G / 900 s | `cap.sh: group=1036657 rc=0 sampled_group_peak_rss_kb=31148 max_process_vmhwm_kb=13888` |
| compile capture `dev_moduli_mod.ml` | 3G / 900 s | `cap.sh: group=1036695 rc=0 sampled_group_peak_rss_kb=141896 max_process_vmhwm_kb=141896` |
| capture `c1_n4` | 3G / 900 s | `cap.sh: group=1036997 rc=0 sampled_group_peak_rss_kb=378216 max_process_vmhwm_kb=378216` |
| capture `c1_n6` | 3G / 900 s | `cap.sh: group=1038874 rc=0 sampled_group_peak_rss_kb=523984 max_process_vmhwm_kb=523984` |
| capture `c1_n8` | 3G / 900 s | `cap.sh: group=1043569 rc=0 sampled_group_peak_rss_kb=768224 max_process_vmhwm_kb=768224` |
| `cargo test --offline --lib` | 12G | `cap.sh: group=1058476 rc=0 sampled_group_peak_rss_kb=25664 max_process_vmhwm_kb=25688` |
| `cargo test --offline` (required) | 12G | `cap.sh: group=1059560 rc=101 sampled_group_peak_rss_kb=217116 max_process_vmhwm_kb=146244` |

Disclosure: the two small scratch OCaml compiles of `x25_bridge.ml` and
`dev_moduli_mod.ml` (groups `1035238` and `1035271`) were issued in the same
parallel tool turn during the load-check build; each used about 140 MB and
neither was a HOL proof build. All kernel captures and all remaining OCaml
runs were strictly sequential, one at a time.

## 1. Files changed

| path | change |
|---|---|
| `research/dev-corpus/mod/dev_moduli_mod.ml` | added XCII.611 helpers, `DEV_WC_TEL_LT`, `DEV_WC_TEL_N`, `DEV_TERMINAL_CARRY_ZERO_N`; replaced the 4-limb `DEV_WEIGHTED_CARRY_TELESCOPE` proof with an `n = 4` corollary of the parametric theorem (identical statement); kept `DEV_TERMINAL_CARRY_ZERO` unchanged |
| `tools/dev_corpus_mod.py` | `render_moduli` emits the same XCII.611 block; byte-identity verified below |
| `research/receipts/xcii611-parametric-telescope.md` | this receipt (new) |

No other tracked file was changed. Scratch work, compiled libraries, answers
and capture workdirs live only under git-ignored `.bench/xcii611/`.

Digests observed after editing:

```text
ace0693902ee4d36e02ad4994b0234dd6f5b0d88ff14c4af698c2677f8a7c08c  research/dev-corpus/mod/dev_moduli_mod.ml
27983c2a94941e3dbe681b6802afc7939961dcbada70fc75e961221c28c968b4  tools/dev_corpus_mod.py
```

## 2. Exact parametric statements

### 2.1 Induction form over `{i | i < n}`

Name: `DEV_WC_TEL_LT` (in `research/dev-corpus/mod/dev_moduli_mod.ml`). Observed
kernel-checked conclusion (`hyp=0 length=201`):

```text
|- forall B v u c n.
     (forall i. i < n ==> v i + B * c (i + 1) = u i + c i)
     ==> nsum {i | i < n} (\i. B EXP i * v i) + B EXP n * c n =
         nsum {i | i < n} (\i. B EXP i * u i) + c 0
```

This is the induction-friendly form: the base `n = 0` is the empty sum and the
step adds the `n`-th term.

### 2.2 General `nsum (0..n-1)` telescope

Name: `DEV_WC_TEL_N`. Observed conclusion (`hyp=0 length=208`):

```text
|- forall B v u c n.
     0 < n /\
     (forall i. i < n ==> v i + B * c (i + 1) = u i + c i)
     ==> nsum (0..n - 1) (\i. B EXP i * v i) + B EXP n * c n =
         nsum (0..n - 1) (\i. B EXP i * u i) + c 0
```

The `0 < n` hypothesis is required because HOL Light's numeral subtraction
`0 - 1` truncates to `0`; `DEV_WC_TEL_N` converts `{i | i < n}` to
`0..(n - 1)` with the proved helper
`DEV_NUMSEG_LT_POS : 0 < n ==> {x | x < n} = 0..(n - 1)`.

### 2.3 Terminal carry at any `n`

Name: `DEV_TERMINAL_CARRY_ZERO_N`. Observed conclusion (`hyp=0 length=250`):

```text
|- forall B v u c n.
     0 < n /\
     1 < B /\
     nsum (0..n - 1) (\i. B EXP i * v i) < B EXP n /\
     nsum (0..n - 1) (\i. B EXP i * u i) + c 0 < B EXP n /\
     (forall i. i < n ==> v i + B * c (i + 1) = u i + c i)
     ==> c n = 0
```

This is proved from `DEV_WC_TEL_N` by rewriting its conclusion as
`V + E * c n = W` with `E = B EXP n`, `V = nsum ... v`,
`W = nsum ... u + c 0`, showing `0 < E` with the generalized
`DEV_EXP_POS : 1 < B ==> 0 < B EXP n`, and applying the previously proved
`DEV_CARRY_ZERO_BOUND`.

### 2.4 Retained 4-limb statements (no regression)

`DEV_WEIGHTED_CARRY_TELESCOPE` is now proved as the `n = 4` instance of
`DEV_WC_TEL_N`. Its observed printed statement is unchanged from XCII.607
(`hyp=0 length=301`):

```text
|- forall B v0 v1 v2 v3 u0 u1 u2 u3 c c0 c1 c2 c3.
     v0 + B * c0 = u0 + c /\
     v1 + B * c1 = u1 + c0 /\
     v2 + B * c2 = u2 + c1 /\
     v3 + B * c3 = u3 + c2
     ==> v0 + B * v1 + B EXP 2 * v2 + B EXP 3 * v3 + B EXP 4 * c3 =
         u0 + B * u1 + B EXP 2 * u2 + B EXP 3 * u3 + c
```

`DEV_TERMINAL_CARRY_ZERO` was left unchanged and still checks with `hyp=0
length=336`; the literal limb-only `c < B` form remains false per XCII.607.

## 3. Induction and proof shape

`DEV_WC_TEL_LT` is proved with HOL Light `INDUCT_TAC` (i.e. `num_INDUCTION`) on
`n` after fixing `B, v, u, c`:

- **Base `n = 0`:** `NSUM_CLAUSES_NUMSEG_LT` makes the sum empty; `EXP`,
  `MULT_CLAUSES`, `ADD_CLAUSES` reduce both sides to `c 0`.
- **Step `n -> SUC n`:** from the induction hypothesis (`P n`) and the incoming
  family of equations `heqs`:
  - restrict `heqs` to `i < n` using
    `DEV_LT_SUC_IMP : m < n ==> m < SUC n`, obtaining the prefix telescope
    `tel_pre`;
  - take the `n`-th equation using
    `DEV_LT_SUC : n < SUC n`, scale it by `B EXP n` with `AP_TERM` /
    `MK_COMB`, distribute with `LEFT_ADD_DISTRIB`, associate with
    `MULT_ASSOC`, and rewrite `(B EXP n) * B` to `B EXP (SUC n)` with
    `DEV_EXP_MUL_SUC`;
  - expand the two sums by one term using `NSUM_CLAUSES_NUMSEG_LT` instantiated
    with the exercise functions, beta-reducing with `BETA_RULE`;
  - combine the prefix telescope and the scaled equation using the small
    additive-algebra lemma `DEV_ADD_STEP`
    (`S + z = R + c /\ x + q = y + z ==> (S + x) + q = (R + y) + c`), whose
    proof uses `ADD_ASSOC`, `ADD_AC`, `AP_TERM`, `MK_COMB` and `TRANS`;
  - align `c (n + 1)` with `c (SUC n)` using `ADD1` (not an arithmetic solver).

No `ARITH_TAC`, `REAL_ARITH`, `REAL_RING` or `MESON_TAC` is applied to an
expanded telescope goal. The only `ASM_ARITH_TAC` use is the tiny set-membership
equivalence `DEV_NUMSEG_LT_POS`; the small linear `ARITH_RULE` facts are
`1 < B ==> 0 < B` and the existing terminal-carry helper facts from XCII.607.

The `n = 4` corollary instantiates `DEV_WC_TEL_N` with four-value
if-then-else functions for `v`, `u`, `c`, proves the pointwise side condition
by `EXPAND_CASES_CONV` + `NUM_REDUCE_CONV`, expands `nsum (0..3)` with
`EXPAND_NSUM_CONV` (after normalizing `4 - 1` to `3`), simplifies the
conditionals, and aligns the printed parentheses with `AC ADD_AC`. It leaves
`DEV_WEIGHTED_CARRY_TELESCOPE` syntactically identical to XCII.607.

## 4. Load check and width 5–9 instantiations

The stamped toolchain is `.bench/hol-light-stamp3/_opam`; the prelude is the
compiled `x25_prelude_x86.cmx` (referenced from `.bench/xcii609/gen` for the
load check and copied into `.bench/xcii611/gen_lib` for captures). The scratch
driver `.bench/xcii611/gen/dev_moduli_check.ml` reports the old and new lemmas
and builds closed width instances for `n = 5, 6, 7, 8, 9` by specializing
`DEV_WC_TEL_N` and `DEV_TERMINAL_CARRY_ZERO_N` and re-generalizing `B, v, u, c`.

Exact compile/link/run commands (all under `tools/cap.sh --timeout 900 3G`):

```text
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlopt.byte -pp 'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3" pa_j.cmo' -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii609/gen -I . -I +unix -c x25_bridge.ml -w -a
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlopt.byte -pp 'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3" pa_j.cmo' -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii609/gen -I . -I +unix -c dev_moduli_mod.ml -w -a
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlopt.byte -pp 'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3" pa_j.cmo' -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii609/gen -I . -I +unix -c dev_moduli_check.ml -w -a
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlfind ocamlopt -package zarith,unix -linkpkg /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/hol_lib.cmxa -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii609/gen -I . /mnt/1tb_kingston/Tekmerion/.bench/xcii609/gen/x25_prelude_x86.cmx x25_bridge.cmx dev_moduli_mod.cmx dev_moduli_check.cmx -o dev_moduli_check.exe
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- ./dev_moduli_check.exe
```

Verbatim filtered load-check output (`DEV_MODULI_CHECK checks=30 fail=0`,
`run_rc=0`):

```text
DEV_WEIGHTED_CARRY_TELESCOPE hyp=0 length=301
  concl=|- forall B v0 v1 v2 v3 u0 u1 u2 u3 c c0 c1 c2 c3.        v0 + B * c0 = u0 + c /\        v1 + B * c1 = u1 + c0 /\        v2 + B * c2 = u2 + c1 /\        v3 + B * c3 = u3 + c2        ==> v0 + B * v1 + B EXP 2 * v2 + B EXP 3 * v3 + B EXP 4 * c3 =            u0 + B * u1 + B EXP 2 * u2 + B EXP 3 * u3 + c
OK   DEV_WEIGHTED_CARRY_TELESCOPE_closed
OK   DEV_WEIGHTED_CARRY_TELESCOPE_nonempty
DEV_TERMINAL_CARRY_ZERO hyp=0 length=336
  concl=|- forall B v0 v1 v2 v3 u0 u1 u2 u3 c c0 c1 c2 c3.        1 < B /\        v0 + B * v1 + B EXP 2 * v2 + B EXP 3 * v3 < B EXP 4 /\        u0 + B * u1 + B EXP 2 * u2 + B EXP 3 * u3 + c < B EXP 4 /\        v0 + B * c0 = u0 + c /\        v1 + B * c1 = u1 + c0 /\        v2 + B * c2 = u2 + c1 /\        v3 + B * c3 = u3 + c2        ==> c3 = 0
OK   DEV_TERMINAL_CARRY_ZERO_closed
OK   DEV_TERMINAL_CARRY_ZERO_nonempty
DEV_WC_TEL_LT hyp=0 length=201
  concl=|- forall B v u c n.        (forall i. i < n ==> v i + B * c (i + 1) = u i + c i)        ==> nsum {i | i < n} (\i. B EXP i * v i) + B EXP n * c n =            nsum {i | i < n} (\i. B EXP i * u i) + c 0
OK   DEV_WC_TEL_LT_closed
OK   DEV_WC_TEL_LT_nonempty
DEV_WC_TEL_N hyp=0 length=208
  concl=|- forall B v u c n.        0 < n /\ (forall i. i < n ==> v i + B * c (i + 1) = u i + c i)        ==> nsum (0..n - 1) (\i. B EXP i * v i) + B EXP n * c n =            nsum (0..n - 1) (\i. B EXP i * u i) + c 0
OK   DEV_WC_TEL_N_closed
OK   DEV_WC_TEL_N_nonempty
DEV_TERMINAL_CARRY_ZERO_N hyp=0 length=250
  concl=|- forall B v u c n.        0 < n /\        1 < B /\        nsum (0..n - 1) (\i. B EXP i * v i) < B EXP n /\        nsum (0..n - 1) (\i. B EXP i * u i) + c 0 < B EXP n /\        (forall i. i < n ==> v i + B * c (i + 1) = u i + c i)        ==> c n = 0
OK   DEV_TERMINAL_CARRY_ZERO_N_closed
OK   DEV_TERMINAL_CARRY_ZERO_N_nonempty
WIDTH_TEL_5 hyp=0 length=197 concl=|- forall B v u c.        (forall i. i < 5 ==> v i + B * c (i + 1) = u i + c i)        ==> nsum (0..5 - 1) (\i. B EXP i * v i) + B EXP 5 * c 5 =            nsum (0..5 - 1) (\i. B EXP i * u i) + c 0
WIDTH_CT_5 hyp=0 length=248 concl=|- forall B v u c.        0 < 5 /\        1 < B /\        nsum (0..5 - 1) (\i. B EXP i * v i) < B EXP 5 /\        nsum (0..5 - 1) (\i. B EXP i * u i) + c 0 < B EXP 5 /\        (forall i. i < 5 ==> v i + B * c (i + 1) = u i + c i)        ==> c 5 = 0
OK   WIDTH_TEL_5_closed
OK   WIDTH_CT_5_closed
OK   WIDTH_TEL_5_mentions_n5
OK   WIDTH_CT_5_mentions_n5
WIDTH_TEL_6 hyp=0 length=197 concl=|- forall B v u c.        (forall i. i < 6 ==> v i + B * c (i + 1) = u i + c i)        ==> nsum (0..6 - 1) (\i. B EXP i * v i) + B EXP 6 * c 6 =            nsum (0..6 - 1) (\i. B EXP i * u i) + c 0
WIDTH_CT_6 hyp=0 length=248 concl=|- forall B v u c.        0 < 6 /\        1 < B /\        nsum (0..6 - 1) (\i. B EXP i * v i) < B EXP 6 /\        nsum (0..6 - 1) (\i. B EXP i * u i) + c 0 < B EXP 6 /\        (forall i. i < 6 ==> v i + B * c (i + 1) = u i + c i)        ==> c 6 = 0
OK   WIDTH_TEL_6_closed
OK   WIDTH_CT_6_closed
OK   WIDTH_TEL_6_mentions_n6
OK   WIDTH_CT_6_mentions_n6
WIDTH_TEL_7 hyp=0 length=197 concl=|- forall B v u c.        (forall i. i < 7 ==> v i + B * c (i + 1) = u i + c i)        ==> nsum (0..7 - 1) (\i. B EXP i * v i) + B EXP 7 * c 7 =            nsum (0..7 - 1) (\i. B EXP i * u i) + c 0
WIDTH_CT_7 hyp=0 length=248 concl=|- forall B v u c.        0 < 7 /\        1 < B /\        nsum (0..7 - 1) (\i. B EXP i * v i) < B EXP 7 /\        nsum (0..7 - 1) (\i. B EXP i * u i) + c 0 < B EXP 7 /\        (forall i. i < 7 ==> v i + B * c (i + 1) = u i + c i)        ==> c 7 = 0
OK   WIDTH_TEL_7_closed
OK   WIDTH_CT_7_closed
OK   WIDTH_TEL_7_mentions_n7
OK   WIDTH_CT_7_mentions_n7
WIDTH_TEL_8 hyp=0 length=197 concl=|- forall B v u c.        (forall i. i < 8 ==> v i + B * c (i + 1) = u i + c i)        ==> nsum (0..8 - 1) (\i. B EXP i * v i) + B EXP 8 * c 8 =            nsum (0..8 - 1) (\i. B EXP i * u i) + c 0
WIDTH_CT_8 hyp=0 length=248 concl=|- forall B v u c.        0 < 8 /\        1 < B /\        nsum (0..8 - 1) (\i. B EXP i * v i) < B EXP 8 /\        nsum (0..8 - 1) (\i. B EXP i * u i) + c 0 < B EXP 8 /\        (forall i. i < 8 ==> v i + B * c (i + 1) = u i + c i)        ==> c 8 = 0
OK   WIDTH_TEL_8_closed
OK   WIDTH_CT_8_closed
OK   WIDTH_TEL_8_mentions_n8
OK   WIDTH_CT_8_mentions_n8
WIDTH_TEL_9 hyp=0 length=197 concl=|- forall B v u c.        (forall i. i < 9 ==> v i + B * c (i + 1) = u i + c i)        ==> nsum (0..9 - 1) (\i. B EXP i * v i) + B EXP 9 * c 9 =            nsum (0..9 - 1) (\i. B EXP i * u i) + c 0
WIDTH_CT_9 hyp=0 length=248 concl=|- forall B v u c.        0 < 9 /\        1 < B /\        nsum (0..9 - 1) (\i. B EXP i * v i) < B EXP 9 /\        nsum (0..9 - 1) (\i. B EXP i * u i) + c 0 < B EXP 9 /\        (forall i. i < 9 ==> v i + B * c (i + 1) = u i + c i)        ==> c 9 = 0
OK   WIDTH_TEL_9_closed
OK   WIDTH_CT_9_closed
OK   WIDTH_TEL_9_mentions_n9
OK   WIDTH_CT_9_mentions_n9
DEV_MODULI_CHECK checks=30 fail=0
cap.sh: group=1035561 rc=0 sampled_group_peak_rss_kb=308140 max_process_vmhwm_kb=308140
```

## 5. Corpus captures

### 5.1 Varlen mod `C = 1` regression captures (L = 4, 6, 8)

The parametric lemmas are additive; the varlen helper path
(`dev_weighted_carry_chain` / `dvg_carry_tel_n`) was not rewritten. To confirm
the new helper module does not regress the corpus, the three `c1` rows were
re-emitted and captured with `.bench/xcii611/gen_lib` (fresh `x25_bridge.cmx`
and `dev_moduli_mod.cmx` from the current working tree).

Emit lines (`target/release/emit_x86`):

```text
$ target/release/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n4.o --query research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n4.txt --theorem BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT --op mod --dev-object-root research/dev-corpus --mode answer --out .bench/xcii611/out/c1_n4.answer
ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial
ROUTE_REASON reason=varlen-mod-x86 limbs=4 chain=[9, 10, 11, 12] flag=12 mask=13 restore=[16, 17, 18, 19] head=22 test=49 tail=49 counter=RSI result=["R8", "R9", "R10", "R11"] input=RCX
wrote .bench/xcii611/out/c1_n4.answer mode=answer task=BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT entry=10 last=72 neg=false accumulate=[3, 9, 10, 11, 12, 16, 17, 18, 19, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 44, 45, 46, 47] bytes=28957

$ target/release/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n6.o --query research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n6.txt --theorem BIGNUM_MOD_VARLEN_DEV_C1_N6_CORRECT --op mod --dev-object-root research/dev-corpus --mode answer --out .bench/xcii611/out/c1_n6.answer
ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial
ROUTE_REASON reason=varlen-mod-x86 limbs=6 chain=[11, 12, 13, 14, 15, 16] flag=16 mask=17 restore=[20, 21, 22, 23, 24, 25] head=28 test=65 tail=65 counter=RSI result=["R8", "R9", "R10", "R11", "RBX", "R12"] input=RCX
wrote .bench/xcii611/out/c1_n6.answer mode=answer task=BIGNUM_MOD_VARLEN_DEV_C1_N6_CORRECT entry=10 last=100 neg=false accumulate=[3, 11, 12, 13, 14, 15, 16, 20, 21, 22, 23, 24, 25, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 58, 59, 60, 61, 62, 63] bytes=48003

$ target/release/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n8.o --query research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n8.txt --theorem BIGNUM_MOD_VARLEN_DEV_C1_N8_CORRECT --op mod --dev-object-root research/dev-corpus --mode answer --out .bench/xcii611/out/c1_n8.answer
ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial
ROUTE_REASON reason=varlen-mod-x86 limbs=8 chain=[13, 14, 15, 16, 17, 18, 19, 20] flag=20 mask=21 restore=[24, 25, 26, 27, 28, 29, 30, 31] head=34 test=81 tail=81 counter=RSI result=["R8", "R9", "R10", "R11", "RBX", "R12", "R13", "R14"] input=RCX
wrote .bench/xcii611/out/c1_n8.answer mode=answer task=BIGNUM_MOD_VARLEN_DEV_C1_N8_CORRECT entry=10 last=128 neg=false accumulate=[3, 13, 14, 15, 16, 17, 18, 19, 20, 24, 25, 26, 27, 28, 29, 30, 31, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 72, 73, 74, 75, 76, 77, 78, 79] bytes=74928
```

Answer digests:

```text
237e314847e2fceb0d235a97748cafab42b3502a8b68e4d3020f9ad8e5cbb0d7  .bench/xcii611/out/c1_n4.answer
534ab9581bbe48747d4dc55fcf8911aefff408b8c89b923f540d96ad4362f15c  .bench/xcii611/out/c1_n6.answer
abbb1b43e52e677214d7827132776ad06fe37ec177d0ab4f006cdf2ce1b3adaf  .bench/xcii611/out/c1_n8.answer
```

Capture commands (all via `tools/sealed_capture.sh --cap 3G --timeout 900`
against `--library-dir .bench/xcii611/gen_lib --extra-module x25_bridge
--extra-module dev_moduli_mod --sealed-manifest
.bench/xcii598/x86-mod-manifest.json --exec-ctor X86_MK_CORE_EXEC_RULE`):

```text
$ tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c1_n4.BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n4.txt --library-dir .bench/xcii611/gen_lib --extra-module x25_bridge --extra-module dev_moduli_mod --sealed-manifest .bench/xcii598/x86-mod-manifest.json --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n4.o --answer .bench/xcii611/out/c1_n4.answer --exec-ctor X86_MK_CORE_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii611/capture-c1n4 --cap 3G --timeout 900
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
cap.sh: group=1036997 rc=0 sampled_group_peak_rss_kb=378216 max_process_vmhwm_kb=378216
CheckedVerdict theorem=BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT conclusion_sha256=1e9c307908b53c3cafc3d655479562207f09438c5ddafb18ba8d150aafb11ac8 answer_sha256=237e314847e2fceb0d235a97748cafab42b3502a8b68e4d3020f9ad8e5cbb0d7 object_sha256=5ab06f0bb4adcddcbf8bc08cce33361fb407611d570c888b3cd05a5e664d1d37 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_mod_varlen_dev_c1_n4.BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0

$ tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c1_n6.BIGNUM_MOD_VARLEN_DEV_C1_N6_CORRECT --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n6.txt --library-dir .bench/xcii611/gen_lib --extra-module x25_bridge --extra-module dev_moduli_mod --sealed-manifest .bench/xcii598/x86-mod-manifest.json --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n6.o --answer .bench/xcii611/out/c1_n6.answer --exec-ctor X86_MK_CORE_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii611/capture-c1n6 --cap 3G --timeout 900
SHORT0_CLOSED
SHORT1_CLOSED
SHORT2_CLOSED
SHORT3_CLOSED
SHORT4_CLOSED
SHORT5_CLOSED
K4_CLOSED
INIT_BIGNUM_CLOSED
PRES_CLOSED
===VERDICT=== status=checked theorem=BIGNUM_MOD_VARLEN_DEV_C1_N6_CORRECT conclusion_sha256=0ed346101cccce947981c20ad9a3be00a2e3bcfd41d5a66ef67bb7f1ac7c7b6b hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=0d1c2d08db4158baf28823e5dece4b2a9ba683909a3f0eeef4c7284838b56407
===RESIDUAL===
===CLOSED===
cap.sh: group=1038874 rc=0 sampled_group_peak_rss_kb=523984 max_process_vmhwm_kb=523984
CheckedVerdict theorem=BIGNUM_MOD_VARLEN_DEV_C1_N6_CORRECT conclusion_sha256=0ed346101cccce947981c20ad9a3be00a2e3bcfd41d5a66ef67bb7f1ac7c7b6b answer_sha256=534ab9581bbe48747d4dc55fcf8911aefff408b8c89b923f540d96ad4362f15c object_sha256=0d1c2d08db4158baf28823e5dece4b2a9ba683909a3f0eeef4c7284838b56407 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_mod_varlen_dev_c1_n6.BIGNUM_MOD_VARLEN_DEV_C1_N6_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0

$ tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c1_n8.BIGNUM_MOD_VARLEN_DEV_C1_N8_CORRECT --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n8.txt --library-dir .bench/xcii611/gen_lib --extra-module x25_bridge --extra-module dev_moduli_mod --sealed-manifest .bench/xcii598/x86-mod-manifest.json --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n8.o --answer .bench/xcii611/out/c1_n8.answer --exec-ctor X86_MK_CORE_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii611/capture-c1n8 --cap 3G --timeout 900
SHORT0_CLOSED
SHORT1_CLOSED
SHORT2_CLOSED
SHORT3_CLOSED
SHORT4_CLOSED
SHORT5_CLOSED
SHORT6_CLOSED
SHORT7_CLOSED
K4_CLOSED
INIT_BIGNUM_CLOSED
PRES_CLOSED
===VERDICT=== status=checked theorem=BIGNUM_MOD_VARLEN_DEV_C1_N8_CORRECT conclusion_sha256=918ebc01830413249a5b16b8f85fd62408020674fd0ebc1b382785fe4325f0c1 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=9da5c8e79d7992c8732954d64a6c6fabb5d8e5c6d032a0afa4eca5a16fc4e7b1
===RESIDUAL===
===CLOSED===
cap.sh: group=1043569 rc=0 sampled_group_peak_rss_kb=768224 max_process_vmhwm_kb=768224
CheckedVerdict theorem=BIGNUM_MOD_VARLEN_DEV_C1_N8_CORRECT conclusion_sha256=918ebc01830413249a5b16b8f85fd62408020674fd0ebc1b382785fe4325f0c1 answer_sha256=abbb1b43e52e677214d7827132776ad06fe37ec177d0ab4f006cdf2ce1b3adaf object_sha256=9da5c8e79d7992c8732954d64a6c6fabb5d8e5c6d032a0afa4eca5a16fc4e7b1 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_mod_varlen_dev_c1_n8.BIGNUM_MOD_VARLEN_DEV_C1_N8_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

### 5.2 Montmul corpus n=5..9 — exact refusal status

The montmul corpus is ARM (`query_montmul_n*.txt` uses `ensures arm`, registers
`X0..`, `STP`/`LDP`). The current `target/release/emit` refuses the `n = 5..9`
objects at route selection before any answer or kernel capture is produced:

```text
$ target/release/emit --object research/dev-corpus/mont/bignum_montmul_dev_n5.o --query research/dev-corpus/mont/query_montmul_n5.txt --theorem BIGNUM_MONTMUL_DEV_N5_CORRECT --op montmul --dev-object-root research/dev-corpus --mode answer --out .bench/xcii611/out/mont_n5.answer
ROUTE_REASON reason=montgomery-word-limb-count op=montmul limbs=5
REFUSED by structure: "BIGNUM_MONTMUL_DEV_N5_CORRECT" (montmul) is a Montgomery statement whose decoded plan has no sound close (reason=montgomery-word-limb-count)
n=5 rc=1 out_exists=no
ROUTE_REASON reason=montgomery-word-no-nprime-multiply op=montmul limbs=6
REFUSED by structure: "BIGNUM_MONTMUL_DEV_N6_CORRECT" (montmul) is a Montgomery statement whose decoded plan has no sound close (reason=montgomery-word-no-nprime-multiply)
n=6 rc=1 out_exists=no
ROUTE_REASON reason=montgomery-word-limb-count op=montmul limbs=7
REFUSED by structure: "BIGNUM_MONTMUL_DEV_N7_CORRECT" (montmul) is a Montgomery statement whose decoded plan has no sound close (reason=montgomery-word-limb-count)
n=7 rc=1 out_exists=no
ROUTE_REASON reason=montgomery-word-limb-count op=montmul limbs=8
REFUSED by structure: "BIGNUM_MONTMUL_DEV_N8_CORRECT" (montmul) is a Montgomery statement whose decoded plan has no sound close (reason=montgomery-word-limb-count)
n=8 rc=1 out_exists=no
ROUTE_REASON reason=montgomery-word-limb-count op=montmul limbs=9
REFUSED by structure: "BIGNUM_MONTMUL_DEV_N9_CORRECT" (montmul) is a Montgomery statement whose decoded plan has no sound close (reason=montgomery-word-limb-count)
n=9 rc=1 out_exists=no
```

Accordingly no montmul corpus answer was written and no kernel capture was run
for n=5..9. The recorded residual in `xcii589-montmul-core.md` /
`xcii601-product-assembly.md` is not this weighted carry telescope: XCII.589's
n=4 close stopped at a `132/133` rank-1 gap (nonlinear product assembly on
product-low / `q_i*C` reduction pins), and the current decoder refuses the
corpus objects before any close. The parametric carry telescope does not change
that emission refusal; the unmodified residual status is recorded here rather
than forcing a capture.

## 6. Generator byte identity

Command and verbatim output:

```text
$ python3 -c "import sys; sys.path.insert(0,'tools'); import dev_corpus_mod as m; from pathlib import Path; specs=[m.modulus_constants(n,C) for n in m.WIDTHS for C in m.C_VARIANTS]; r=m.render_moduli(specs); d=Path('research/dev-corpus/mod/dev_moduli_mod.ml').read_text(); print('byte_identical=', r==d, 'rendered_len=', len(r), 'disk_len=', len(d))"
byte_identical= True rendered_len= 164265 disk_len= 164265
```

## 7. Rust tests (verbatim tails)

```text
$ tools/cap.sh 12G -- cargo test --offline --lib 2>&1 | tail -10
test tools::proof_object::tests::frontier_releases_theorems_on_their_last_consumer ... ok
test tools::config::tests::declared_binary_vars_match_the_source ... ok
test tools::arith_derive::linear_certificate::tests::the_montmul_product_reduction_telescope_is_an_integer_certificate ... ok
test tools::proof_object::tests::alpha_eq_oracle_generated_corpus ... ok
test tools::emit::backend_tests::the_madd_query_declares_the_trimmed_code_span ... ok
test tools::emit::backend_tests::the_default_madd_answer_is_byte_identical_without_the_baseline_flag ... ok

test result: ok. 1002 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s

cap.sh: group=1058476 rc=0 sampled_group_peak_rss_kb=25664 max_process_vmhwm_kb=25688
```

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

test result: FAILED. 24 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.58s

error: test failed, to rerun pass `--test evidence_lifecycle`
cap.sh: group=1059560 rc=101 sampled_group_peak_rss_kb=217116 max_process_vmhwm_kb=146244
```

The only failure is the known pre-existing
`evidence_lifecycle::regenerated_dimensions_reproduce_the_hand_guided_row`; no
new failure was introduced.

## 8. Receipt lint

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

The five offenders are the pre-existing `xcii572`, `xcii576`, `xcii582`,
`xcii583`, `xcii589`; this receipt is not an offender.

## 9. Git status and diff stat

```text
$ git --no-optional-locks status --short
 M research/dev-corpus/mod/dev_moduli_mod.ml
 M tools/dev_corpus_mod.py
?? research/receipts/xcii611-parametric-telescope.md
$ git --no-pager diff --stat
 research/dev-corpus/mod/dev_moduli_mod.ml | 199 +++++++++++++++++++++++++++++++++++++++++++-------
 tools/dev_corpus_mod.py                   | 199 +++++++++++++++++++++++++++++++++++++++++++-------
 2 files changed, 346 insertions(+), 52 deletions(-)
```

No benchmark target, `research/axis-a/**`, coverage ledger or published claim
was touched; no sealed benchmark claim is made.

## 10. Unverified / notes

- The montmul corpus n=5..9 was not kernel-captured: the emitter refuses all
  five objects at route selection (`rc=1`, no answer), as quoted above. Its
  recorded blocker is not this telescope.
- `DEV_TERMINAL_CARRY_ZERO` (the existing 4-limb theorem) was kept with its
  XCII.607 proof unchanged; `DEV_TERMINAL_CARRY_ZERO_N` is the new inductive
  n-general theorem derived from `DEV_WC_TEL_N`. The 4-limb statement was not
  separately re-derived from `_N` because the existing theorem already has the
  same statement and the requested corollary target was the weighted telescope.
- The varlen helper `dev_weighted_carry_chain` / `dvg_carry_tel_n` was left
  unchanged; the three `c1` captures are the regression confirmation.
- The width 5–9 driver instances keep the literal substitution
  `nsum (0..L - 1)` in their printed conclusions rather than reducing the
  ground subtraction `L - 1`; the width numerals `L`, `B EXP L` and `c L` are
  explicit in every conclusion and all instances have `hyp=0`.
- The ARM prelude was not rebuilt or exercised; the load check and captures use
  the stamped x86 prelude (and the ARM montmul corpus objects were only fed to
  the emitter, where they were refused before a capture).
- Scratch directories `.bench/xcii611/**` are git-ignored and not part of the
  working-tree change list.
