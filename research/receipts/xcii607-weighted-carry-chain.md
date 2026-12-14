# XCII.607 — certified weighted carry-chain composition and terminal carry

Task **T11.102.3** and **T11.102.4**. Repository
`/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting HEAD `c8ce5f5`
(observed with `git --no-pager log -n 3 --oneline`). No commit, push, branch
switch or tag was made; changes remain in the working tree.

Reviewer's points:

- **T11.102.3** — add a kernel-checked HOL Light lemma with symbolic base `B`
  and four carry equations as hypotheses concluding the weighted telescoped
  identity, constructed mechanically from small scaling, addition,
  distribution and cancellation steps rather than one monolithic
  `ARITH_TAC`/`REAL_ARITH`/`MESON_TAC` on the expanded goal.
- **T11.102.4** — add a second kernel-checked lemma proving the terminal carry
  `c3 = 0` from range constraints, and record the exact statement and proof
  shape.

**Result in one line:** both `DEV_WEIGHTED_CARRY_TELESCOPE` and
`DEV_TERMINAL_CARRY_ZERO` are kernel-checked with no hypotheses and load in the
stamped x86 environment; the literal limb-only terminal-carry form with only
`c < B` is false (explicit counterexample below), so the terminal lemma is
stated with the weighted-sum bounds used by the fold-2 bridge (XCII.598 §18.1),
and the discrepancy is recorded.

## 0. Resource record

Before the runs:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          30          22           0          73          94
Swap:            125           0         124
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme0n1p1  1.3T  1.2T   76G  95% /mnt/1tb_kingston
```

All OCaml compile/link/load-check steps and the Rust suite ran through
`tools/cap.sh`. Observed wrapper lines:

| step | cap | `cap.sh` line |
|---|---|---|
| compile `x25_bridge.ml` | 3G / 900 s | `cap.sh: group=516973 rc=0 sampled_group_peak_rss_kb=13304 max_process_vmhwm_kb=13304` |
| compile `dev_moduli_mod.ml` | 3G / 900 s | `cap.sh: group=517045 rc=0 sampled_group_peak_rss_kb=19252 max_process_vmhwm_kb=13308` |
| compile `dev_moduli_check.ml` | 3G / 900 s | `cap.sh: group=517086 rc=0 sampled_group_peak_rss_kb=19124 max_process_vmhwm_kb=13172` |
| link `dev_moduli_check.exe` | 3G / 900 s | `cap.sh: group=517125 rc=0 sampled_group_peak_rss_kb=30052 max_process_vmhwm_kb=23620` |
| run `dev_moduli_check.exe` | 3G / 900 s | `cap.sh: group=517163 rc=0 sampled_group_peak_rss_kb=307316 max_process_vmhwm_kb=307316` |
| `cargo test --offline` (required) | 12G | `cap.sh: group=518211 rc=101 sampled_group_peak_rss_kb=225184 max_process_vmhwm_kb=146016` |

No cap fired. No HOL Light proof build and no s2n-bignum `make` was run.

## 1. Files changed

| path | change |
|---|---|
| `research/dev-corpus/mod/dev_moduli_mod.ml` | added `DEV_WEIGHTED_CARRY_TELESCOPE` (T11.102.3), `DEV_TERMINAL_CARRY_ZERO` (T11.102.4), and their mechanically-constructed helpers |
| `tools/dev_corpus_mod.py` | `render_moduli` now emits the same XCII.607 block; regeneration is byte-identical |
| `research/receipts/xcii607-weighted-carry-chain.md` | this receipt |

No other file was changed. In particular `TODO.md`, `Cargo.toml`,
`Cargo.lock`, `README.md`, `AGENTS.md`, other receipts, `src/`, `tests/` and
`research/axis-a/**` were not touched. Scratch build files live only under the
git-ignored `.bench/xcii607/`.

Digests observed after editing:

```text
5703309efb36a8ee35d4d8ff0e8de11cea9c0119458394713c4cfdf40613e1d5  research/dev-corpus/mod/dev_moduli_mod.ml
79801da7d071eb356aae13f14cff7e708ae212151ccff3aa4cd288a0d8f49b25  tools/dev_corpus_mod.py
```

## 2. T11.102.3 — weighted carry-chain telescope

### 2.1 Lemma (kernel-checked, no hypotheses)

Name: `DEV_WEIGHTED_CARRY_TELESCOPE` (in `dev_moduli_mod.ml`). Observed
conclusion from the load check:

```text
|- forall B v0 v1 v2 v3 u0 u1 u2 u3 c c0 c1 c2 c3.
     v0 + B * c0 = u0 + c /\
     v1 + B * c1 = u1 + c0 /\
     v2 + B * c2 = u2 + c1 /\
     v3 + B * c3 = u3 + c2
     ==> v0 + B * v1 + B EXP 2 * v2 + B EXP 3 * v3 + B EXP 4 * c3 =
         u0 + B * u1 + B EXP 2 * u2 + B EXP 3 * u3 + c
```

Observed theorem facts: `hyp=0 length=301`.

### 2.2 Constructive proof shape

The proof is built mechanically in OCaml and reuses one helper over any list of
contiguous carry equations:

- `DEV_EXP_MUL`: `(B EXP m) * B = B EXP (m + 1)`, proved by rewriting with
  `EXP_ADD` and `EXP_1` (no arithmetic search).
- `dev_powstep B i`: instantiates `DEV_EXP_MUL` and normalises the ground
  numeral `i + 1` with `NUM_REDUCE_CONV`.
- `dev_scale_eq B i th`: forms `(B EXP i) * th` with `AP_TERM`/`MK_COMB`,
  distributes with `LEFT_ADD_DISTRIB`, reassociates with `MULT_ASSOC`,
  rewrites `(B EXP i) * B` with `dev_powstep`, and normalises `B EXP 1` with
  `EXP_1`.
- `dev_add_eq th1 th2`: adds two equations on both sides with
  `MK_COMB(AP_TERM (+) th1, th2)`.
- `dev_weighted_carry_chain B eqs`: decomposes each equation
  `lhs_i + B * carry_i = rhs_i + prev_i`, checks the chain predecessor, scales
  equation `i` by `B^i`, adds it to the accumulated equation, and cancels the
  common internal carry atom with `CONV_RULE NUM_CANCEL_CONV` (pure additive
  AC cancellation). The initial equation is left unscaled; the helper rejects
  a base mismatch or a chain discontinuity.
- The proof of `DEV_WEIGHTED_CARRY_TELESCOPE` extracts the four conjuncts from
  an `ASSUME`d antecedent, calls `dev_weighted_carry_chain`, converts the
  sorted associated result to the exact printed form with `AC ADD_AC` and
  `TRANS`, discharges the antecedent with `DISCH`, and quantifies with `GENL`.

No `ARITH_TAC`, `REAL_ARITH`, `REAL_RING` or `MESON_TAC` is applied to the
expanded telescope goal; the weighted combination and cancellation are
constructed from the equations. The only decision procedures are
`NUM_REDUCE_CONV` on ground numerals and three tiny closed linear
`ARITH_RULE` facts used by the terminal-carry helper below.

## 3. T11.102.4 — terminal-carry condition

### 3.1 The literal limb-only statement is false

The statement suggested in the brief, with only `1 < B`, all `v_i < B`, all
`u_i < B`, `c < B`, and the four carry equations, does **not** imply `c3 = 0`.
For any `B >= 2` take `v_i = 0`, `u_i = B - 1`, `c = 1`, and
`c0 = c1 = c2 = c3 = 1`: every equation becomes `B = B`, every bound holds,
and `c3 = 1`. The extra headroom in `u0 + B*u1 + B^2*u2 + B^3*u3 + c` can
reach `B^4`, so `B^4 * c3` need not be `< B^4`. Observed check:

```text
$ tools/cap.sh --timeout 60 3G -- python3 .bench/xcii607/counterexample.py
B=2 eqs=[True, True, True, True] bounds=True c3=1 counterexample=True
B=3 eqs=[True, True, True, True] bounds=True c3=1 counterexample=True
B=4 eqs=[True, True, True, True] bounds=True c3=1 counterexample=True
B=5 eqs=[True, True, True, True] bounds=True c3=1 counterexample=True
B=18446744073709551616 eqs=[True, True, True, True] bounds=True c3=1 counterexample=True
cap.sh: group=518190 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

Accordingly the kernel-checked terminal lemma uses the sufficient weighted-sum
bounds that the fold-2 bridge actually supplies in XCII.598 §18.1
(`F1 < E` and `w1 + c10 < E`, with `E = B^4`), rather than the false weaker
form. No proof of the false form was attempted or claimed.

### 3.2 Lemma (kernel-checked, no hypotheses)

Name: `DEV_TERMINAL_CARRY_ZERO`. Observed conclusion from the load check:

```text
|- forall B v0 v1 v2 v3 u0 u1 u2 u3 c c0 c1 c2 c3.
     1 < B /\
     v0 + B * v1 + B EXP 2 * v2 + B EXP 3 * v3 < B EXP 4 /\
     u0 + B * u1 + B EXP 2 * u2 + B EXP 3 * u3 + c < B EXP 4 /\
     v0 + B * c0 = u0 + c /\
     v1 + B * c1 = u1 + c0 /\
     v2 + B * c2 = u2 + c1 /\
     v3 + B * c3 = u3 + c2
     ==> c3 = 0
```

Observed theorem facts: `hyp=0 length=336`.

### 3.3 Proof shape

The statement is proved from the four carry equations (not by assuming the
telescope as an extra premise), using the same mechanical chain helper:

- `DEV_EXP4_POS`: `1 < B ==> 0 < B EXP 4`, via `LT_NZ`, `EXP_LT_0`, ground
  `NUM_REDUCE_CONV` for `4 = 0`, and a tiny linear `ARITH_RULE` for
  `1 < B ==> 0 < B`.
- `DEV_CARRY_ZERO_MULT`: `0 < E /\ E * c < E ==> c = 0`, via
  `LT_MULT_LCANCEL`, `MULT_CLAUSES` and tiny linear `ARITH_RULE`
  `c < 1 ==> c = 0`.
- `DEV_CARRY_ZERO_BOUND`:
  `0 < E /\ V < E /\ W < E /\ V + E * c = W ==> c = 0`, using a tiny linear
  `ARITH_RULE` `v + x = w ==> x <= w` plus `LET_TRANS` and
  `DEV_CARRY_ZERO_MULT`.
- `DEV_TERMINAL_CARRY_ZERO`: extracts the four equations, builds the telescope
  with `dev_weighted_carry_chain`, aligns it to the grouped form with
  `AC ADD_AC`/`TRANS`, applies `DEV_EXP4_POS` to `1 < B`, and closes with
  `DEV_CARRY_ZERO_BOUND`.

The range arithmetic is genuinely linear and tiny; no `ARITH_TAC` is applied to
the expanded goal, and no hypothesis is left undisproved.

## 4. Load check (build commands and verbatim output)

Scratch workdir: `/mnt/1tb_kingston/Tekmerion/.bench/xcii607/gen` (git-ignored).
The stamped x86 prelude is `.bench/xcii34/gen/x25_prelude_x86.cmx`, the kernel
library is `.bench/hol-light-stamp3/hol_lib.cmxa`, and `x25_bridge.ml` is
compiled in the same sequence as XCII.606 (prelude, bridge, moduli module,
driver). Files copied into the scratch directory first:

```text
# working directory: /mnt/1tb_kingston/Tekmerion/.bench/xcii607/gen
cp /mnt/1tb_kingston/Tekmerion/research/dev-corpus/shared/x25_bridge.ml x25_bridge.ml
cp /mnt/1tb_kingston/Tekmerion/research/dev-corpus/mod/dev_moduli_mod.ml dev_moduli_mod.ml
```

The small driver `.bench/xcii607/gen/dev_moduli_check.ml` opens `Hol_lib`,
`X25_prelude_x86`, `X25_bridge` and `Dev_moduli_mod`, then for each of
`DEV_WEIGHTED_CARRY_TELESCOPE` and `DEV_TERMINAL_CARRY_ZERO` prints its name,
`hyp` count, printable theorem length and flattened `concl`, and checks that
`hyp = 0` and the theorem text is non-empty.

Exact compile/link/run commands (all through `tools/cap.sh`):

```text
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlopt.byte -pp 'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3" pa_j.cmo' -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen -I +unix -c x25_bridge.ml -w -a
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlopt.byte -pp 'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3" pa_j.cmo' -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen -I . -I +unix -c dev_moduli_mod.ml -w -a
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlopt.byte -pp 'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3" pa_j.cmo' -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen -I . -I +unix -c dev_moduli_check.ml -w -a
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlfind ocamlopt -package zarith,unix -linkpkg /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/hol_lib.cmxa -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen -I . /mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen/x25_prelude_x86.cmx x25_bridge.cmx dev_moduli_mod.cmx dev_moduli_check.cmx -o dev_moduli_check.exe
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- ./dev_moduli_check.exe > /mnt/1tb_kingston/Tekmerion/.bench/xcii607/loadcheck.log 2>&1
```

Each compile/link exited 0 (`cap.sh` lines in §0). The full run log has
`22050` lines; filtering out the prelude/bridge proof-search chatter with:

```text
grep -E '^(OK|FAIL|DEV_|  concl=)|Fatal|Failure|cap.sh' /mnt/1tb_kingston/Tekmerion/.bench/xcii607/loadcheck.log | tail -30
```

prints verbatim:

```text
DEV_WEIGHTED_CARRY_TELESCOPE hyp=0 length=301
  concl=|- forall B v0 v1 v2 v3 u0 u1 u2 u3 c c0 c1 c2 c3.        v0 + B * c0 = u0 + c /\        v1 + B * c1 = u1 + c0 /\        v2 + B * c2 = u2 + c1 /\        v3 + B * c3 = u3 + c2        ==> v0 + B * v1 + B EXP 2 * v2 + B EXP 3 * v3 + B EXP 4 * c3 =            u0 + B * u1 + B EXP 2 * u2 + B EXP 3 * u3 + c
OK   DEV_WEIGHTED_CARRY_TELESCOPE_closed
OK   DEV_WEIGHTED_CARRY_TELESCOPE_nonempty
DEV_TERMINAL_CARRY_ZERO hyp=0 length=336
  concl=|- forall B v0 v1 v2 v3 u0 u1 u2 u3 c c0 c1 c2 c3.        1 < B /\        v0 + B * v1 + B EXP 2 * v2 + B EXP 3 * v3 < B EXP 4 /\        u0 + B * u1 + B EXP 2 * u2 + B EXP 3 * u3 + c < B EXP 4 /\        v0 + B * c0 = u0 + c /\        v1 + B * c1 = u1 + c0 /\        v2 + B * c2 = u2 + c1 /\        v3 + B * c3 = u3 + c2        ==> c3 = 0
OK   DEV_TERMINAL_CARRY_ZERO_closed
OK   DEV_TERMINAL_CARRY_ZERO_nonempty
DEV_MODULI_CHECK checks=4 fail=0
cap.sh: group=517163 rc=0 sampled_group_peak_rss_kb=307316 max_process_vmhwm_kb=307316
```

## 5. Generator consistency

`render_moduli` in `tools/dev_corpus_mod.py` was updated with the same block;
the edited module on disk was rendered by that function and compared byte for
byte:

```text
$ python3 .bench/xcii607/render_check.py
render_moduli_matches_dev_moduli_mod: True
```

## 6. Rust suite (required command, verbatim tail)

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
  freeze engine_binaries target/release/emit: no digest-mismatch:recorded=9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219:actual=775b747d06c0a110eaa534ce5c25486cb33a94a39edb00fbc5ab283f1e806536
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:recorded=75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb:actual=5055a5ee000d5363d759205caab88c0de28e3435aea9b083a4eda345c0bb9243
  freeze cargo_lock Cargo.lock: no digest-mismatch:recorded=ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3:actual=2e996d2f5b12528184546ed9e1119eb5a9d3b44d3b529c281a51f0daaf10542d

note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    regenerated_dimensions_reproduce_the_hand_guided_row

test result: FAILED. 24 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.62s

error: test failed, to rerun pass `--test evidence_lifecycle`
cap.sh: group=518211 rc=101 sampled_group_peak_rss_kb=225184 max_process_vmhwm_kb=146016
```

The only failure is the known pre-existing
`evidence_lifecycle::regenerated_dimensions_reproduce_the_hand_guided_row`;
no new failure was introduced.

## 7. Receipt lint, git status and diff stat

Command:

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

Commands:

```text
$ git --no-optional-locks status --short
$ git --no-pager diff --stat
```

Output:

```text
 M research/dev-corpus/mod/dev_moduli_mod.ml
 M tools/dev_corpus_mod.py
?? research/receipts/xcii607-weighted-carry-chain.md
 research/dev-corpus/mod/dev_moduli_mod.ml | 193 ++++++++++++++++++++++++++++++++++++++++++
 tools/dev_corpus_mod.py                   | 193 ++++++++++++++++++++++++++++++++++++++++++
 2 files changed, 386 insertions(+)
```

## 8. What was not run or verified

- **The literal limb-only `c3 = 0` statement was not proved** because it is
  false; the observed counterexample above refutes it. The kernel-checked
  `DEV_TERMINAL_CARRY_ZERO` replaces it with the weighted-sum bounds matching
  the fold-2 bridge context.
- **No benchmark proof build, sealed capture, census refresh, clippy run or
  `tools/receipt_state.sh` invocation** was performed; only the requested load
  check, generator check, Rust suite, receipt lint and git status/diff were run.
- **The ARM prelude was not rebuilt or exercised.** The load check used the
  stamped x86 prelude and `x25_bridge.ml` compiled from the current shared
  source.
- The scratch driver and logs are under `.bench/xcii607/` (git-ignored) and are
  not committed.
