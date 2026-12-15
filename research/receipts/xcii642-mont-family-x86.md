# XCII.642 — x86 Montgomery-reduction family (`lg` and `adx`) kernel capture capability matrix

Task T11.105.6. Scope: the twelve private x86 dev-corpus Montgomery-reduction
routines `bignum_demont_x86_lg_n{4..9}` and `bignum_demont_x86_adx_n{4..9}`
from `research/dev-corpus/mont/` (generated/emitted in XCII.587). Nothing in
`src/`, `tests/`, `TODO.md`, the corpus, or existing receipts was modified.
Scratch logs and the scratch sealed manifest are under `.bench/xcii642/`
(git-ignored).

## 0. Resource record

`free -g` before the runs (and unchanged after the two captures):

```
               total        used        free      shared  buff/cache   available
Mem:             125          41          72           1          14          83
Swap:            125          44          81
```

Available memory 83 GB ≥ 3 × 3G cap (9 GB). Disk free on the project volume:
`63G` (`df -h .`: `/dev/nvme0n1p1 1.3T 1.2T 63G 96% /mnt/1tb_kingston`).

## 1. Provenance verification

Branch `staging`, HEAD:

```
90419f154a48082ba175f60dfcc6d4716c4fa642
```

The 12 reused XCII.587 emitted answers were checked against the XCII.587
receipt table (`research/receipts/xcii587-x86-corpus.md`). The objects and
query files were checked against `research/dev-corpus/mont/manifest.json`:

```
all_match True
```

(each object sha256 = `object_sha256` and each query sha256 = `query_sha256`
in that manifest). Scratch manifest:

```
1ecae3ac8c4e9fe1298fd86ccca696b03f3bba6f17e623cf99914215a98a0ab3  .bench/xcii642/x86-manifest.json
```

It binds each task to `object_path`, `object_sha256`, and `statement_sha256`
for all 12 lg/adx targets, in the XCII.587 manifest shape.

Emitted answer sha256 (`.bench/xcii587/emitted/<symbol>.answer`), computed and
matching the XCII.587 table row-for-row:

| n | style | answer sha256 |
|---|-------|---------------|
| 4 | lg  | `1ed90f192fd86d713bbe004b037a1c8632739230c3c3288319ca0f032bbd3c50` |
| 4 | adx | `c4f22d0660bce57e09eee2554b21e19b832c0a7a11af94360567dc559728150b` |
| 5 | lg  | `d270ca8c878e178c3d1b1466ce9a79483e3fcdfb05d4ce57dc31af858a473da9` |
| 5 | adx | `c6c3322330baeb40f9a3eeaaaecd4fbbca1d843379e95f8ade4e7900cff1fbbf` |
| 6 | lg  | `49c3f7e9f5f99df9cca5966ce01bce9894e7b87f688ba22325e55e4fd14495e3` |
| 6 | adx | `68c536dbc0f110e4749cc5cdf4ad79d3ae10b833f320e10ee19c43301dd99af8` |
| 7 | lg  | `5aa5ecddf03910089a33f09c9fbfdfc78699fdbf5f555879759f331d007b26f9` |
| 7 | adx | `b86f3257fe8daf4051d4c9741337f7a087e7255eea83f403c87ed6af26858d9f` |
| 8 | lg  | `b2efd8e298b8b5dd76412749be3beaf68a24d553fe77e5c731d14ff6500d5924` |
| 8 | adx | `583534da5ab248eec8c8d0362138ff13aa68196ee276d0938d0b9b964f2f4976` |
| 9 | lg  | `7310beca1acba622362007b27efa40dd832d40539fc100a7efced75d624cce3e` |
| 9 | adx | `c960cedb3992e5dfa915d1810e4b04e15cee9ea68a610d7d28008b9f23f4ee79` |

## 2. Captures attempted

Both commands used the brief's exact template (one HOL process at a time,
3G cap, 900 s timeout) with `--library-dir .bench/xcii587/gen`
(read-only) and `--extra-module dev_moduli`.

### 2.1 `x86.bignum_demont_x86_lg_n4.BIGNUM_DEMONT_X86_LG_N4_CORRECT`

Command:

```
tools/cap.sh --timeout 900 3G -- tools/sealed_capture.sh --task x86.bignum_demont_x86_lg_n4.BIGNUM_DEMONT_X86_LG_N4_CORRECT --arch x86 --statement research/dev-corpus/mont/query_x86_lg_n4.txt --library-dir .bench/xcii587/gen --extra-module dev_moduli --sealed-manifest .bench/xcii642/x86-manifest.json --object research/dev-corpus/mont/bignum_demont_x86_lg_n4.o --answer .bench/xcii587/emitted/bignum_demont_x86_lg_n4.answer --exec-ctor X86_MK_CORE_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii642/capture-bignum_demont_x86_lg_n4 --cap 3G --timeout 900
```

Decisive excerpts verbatim (from `.bench/xcii642/lg_n4.log`; `...` marks omitted repetitive solver/CPU lines):

```
Stepping to state s41
CPU time (user): 0.015984
...
ANSWER_EXCEPTION: Failure("NO_TAC")
===TACTIC EXCEPTION===
Failure("NO_TAC")
===RESIDUAL===
1 subgoal (1 total)

`forall z x a pc.
     nonoverlapping (word pc,153) (z,8 * 4)
     ==> ensures x86
         (\s.
              bytes_loaded s (word pc) (BUTLAST bignum_demont_x86_lg_n4_tmc) /\
              read RIP s = word (pc + 1) /\
              C_ARGUMENTS [z; x] s /\
              bignum_from_memory (x,4) s = a)
         (\s.
              read RIP s = word (pc + 151) /\
              (a < p_dev_n4
               ==> bignum_from_memory (z,4) s =
                   (inverse_mod p_dev_n4 (2 EXP 256) * a) MOD p_dev_n4))
         (MAYCHANGE
          [RIP; RAX; RBX; RCX; RDX; RSI; RDI; RBP; R8; R9; R10; R11; R12;
           R13; R14; R15] ,,
          MAYCHANGE [memory :> bytes (z,8 * 4)] ,,
          MAYCHANGE SOME_FLAGS ,,
          MAYCHANGE [events])`
===END===
cap.sh: group=3870652 rc=0 sampled_group_peak_rss_kb=307836 max_process_vmhwm_kb=307836
===EXPECTED SOURCE=== source=sealed-manifest conclusion_sha256=ec36c1fd650723fb72292d52cfb5ed5eaecda242f536e7d065a8b32279a43cce object_sha256=f89c485f7550d4ff98f09b85f5bfcec53502dc349c0a1314029e3d408a68b928
===SEALED MANIFEST===
...
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3870445 rc=5 sampled_group_peak_rss_kb=30084 max_process_vmhwm_kb=6244
```

Outcome: **REFUSED** — `TacticException`, `Failure("NO_TAC")`, last stepped
state `s41`; residual is the whole unchanged goal (1 subgoal), not a named
closing identity.

### 2.2 `x86.bignum_demont_x86_adx_n4.BIGNUM_DEMONT_X86_ADX_N4_CORRECT`

Command:

```
tools/cap.sh --timeout 900 3G -- tools/sealed_capture.sh --task x86.bignum_demont_x86_adx_n4.BIGNUM_DEMONT_X86_ADX_N4_CORRECT --arch x86 --statement research/dev-corpus/mont/query_x86_adx_n4.txt --library-dir .bench/xcii587/gen --extra-module dev_moduli --sealed-manifest .bench/xcii642/x86-manifest.json --object research/dev-corpus/mont/bignum_demont_x86_adx_n4.o --answer .bench/xcii587/emitted/bignum_demont_x86_adx_n4.answer --exec-ctor X86_MK_CORE_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii642/capture-bignum_demont_x86_adx_n4 --cap 3G --timeout 900
```

Decisive excerpts verbatim (from `.bench/xcii642/adx_n4.log`; `...` marks omitted repetitive solver/CPU lines):

```
Stepping to state s43
CPU time (user): 0.015289
...
ANSWER_EXCEPTION: Failure("NO_TAC")
===TACTIC EXCEPTION===
Failure("NO_TAC")
===RESIDUAL===
1 subgoal (1 total)

`forall z x a pc.
     nonoverlapping (word pc,179) (z,8 * 4)
     ==> ensures x86
         (\s.
              bytes_loaded s (word pc) (BUTLAST bignum_demont_x86_adx_n4_tmc) /\
              read RIP s = word (pc + 1) /\
              C_ARGUMENTS [z; x] s /\
              bignum_from_memory (x,4) s = a)
         (\s.
              read RIP s = word (pc + 177) /\
              (a < p_dev_n4
               ==> bignum_from_memory (z,4) s =
                   (inverse_mod p_dev_n4 (2 EXP 256) * a) MOD p_dev_n4))
         (MAYCHANGE
          [RIP; RAX; RBX; RCX; RDX; RSI; RDI; RBP; R8; R9; R10; R11; R12;
           R13; R14; R15] ,,
          MAYCHANGE [memory :> bytes (z,8 * 4)] ,,
          MAYCHANGE SOME_FLAGS ,,
          MAYCHANGE [events])`
===END===
cap.sh: group=3873984 rc=0 sampled_group_peak_rss_kb=306720 max_process_vmhwm_kb=306720
===EXPECTED SOURCE=== source=sealed-manifest conclusion_sha256=5114c7cdcb25e3d230f0bb6077bafa4cd26bbe753d6d2ce9add43a8c5a5e3cc6 object_sha256=db42ed9ed5026a996ee140b4f461b2fff7633e20fea092e24bdd703f753e24ac
===SEALED MANIFEST===
...
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3873773 rc=5 sampled_group_peak_rss_kb=39748 max_process_vmhwm_kb=6296
```

Outcome: **REFUSED** — `TacticException`, `Failure("NO_TAC")`, last stepped
state `s43`; residual is the whole unchanged goal (1 subgoal).

No `CheckedVerdict`, no `sealed: CHECKED`, and no cap firing occurred in either
run (`sampled_group_peak_rss_kb` ~308 MB, far below the 3G cap).

## 3. Capability matrix

Early stop applied: both n=4 family representatives refused with the same
residual (`TacticException` / `Failure("NO_TAC")`, entire unchanged goal), so
n=5..9 were not run.

| n | style | task | emitted answer verified | kernel outcome |
|---|-------|------|-------------------------|----------------|
| 4 | lg  | `x86.bignum_demont_x86_lg_n4.BIGNUM_DEMONT_X86_LG_N4_CORRECT` | yes | REFUSED: `TacticException` / `Failure("NO_TAC")` at s41; residual = unchanged full goal |
| 4 | adx | `x86.bignum_demont_x86_adx_n4.BIGNUM_DEMONT_X86_ADX_N4_CORRECT` | yes | REFUSED: `TacticException` / `Failure("NO_TAC")` at s43; residual = unchanged full goal |
| 5 | lg  | `x86.bignum_demont_x86_lg_n5.BIGNUM_DEMONT_X86_LG_N5_CORRECT` | yes | NOT ATTEMPTED (early stop) |
| 5 | adx | `x86.bignum_demont_x86_adx_n5.BIGNUM_DEMONT_X86_ADX_N5_CORRECT` | yes | NOT ATTEMPTED (early stop) |
| 6 | lg  | `x86.bignum_demont_x86_lg_n6.BIGNUM_DEMONT_X86_LG_N6_CORRECT` | yes | NOT ATTEMPTED (early stop) |
| 6 | adx | `x86.bignum_demont_x86_adx_n6.BIGNUM_DEMONT_X86_ADX_N6_CORRECT` | yes | NOT ATTEMPTED (early stop) |
| 7 | lg  | `x86.bignum_demont_x86_lg_n7.BIGNUM_DEMONT_X86_LG_N7_CORRECT` | yes | NOT ATTEMPTED (early stop) |
| 7 | adx | `x86.bignum_demont_x86_adx_n7.BIGNUM_DEMONT_X86_ADX_N7_CORRECT` | yes | NOT ATTEMPTED (early stop) |
| 8 | lg  | `x86.bignum_demont_x86_lg_n8.BIGNUM_DEMONT_X86_LG_N8_CORRECT` | yes | NOT ATTEMPTED (early stop) |
| 8 | adx | `x86.bignum_demont_x86_adx_n8.BIGNUM_DEMONT_X86_ADX_N8_CORRECT` | yes | NOT ATTEMPTED (early stop) |
| 9 | lg  | `x86.bignum_demont_x86_lg_n9.BIGNUM_DEMONT_X86_LG_N9_CORRECT` | yes | NOT ATTEMPTED (early stop) |
| 9 | adx | `x86.bignum_demont_x86_adx_n9.BIGNUM_DEMONT_X86_ADX_N9_CORRECT` | yes | NOT ATTEMPTED (early stop) |

## 4. Verdict

Neither private x86 Montgomery-reduction family (`lg` per-step route, `adx`
bulk generic route) kernel-closes at n=4: both stop with `Failure("NO_TAC")`
and leave the entire query as the unmatched 1-subgoal residual. No target
produced a `CheckedVerdict`, and no sealed result or coverage is claimed.
Widths n=5..9 were not attempted under the brief's early-stop condition.
