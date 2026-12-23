# T11.118.13 — ten width-parametric Montgomery helper lemmas checked in HOL Light

- **Task:** `T11.118.13` (P1), pulled-forward blocker from the 2026-12-23 review.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `997ec505`.
- **Date:** 2026-12-23.
- **Scope:** prove the ten generic width-parametric schemes from
  `src/tools/width_parametric.rs` once in a new separate HOL `.ml` file and
  check them on the committed stamped HOL Light image with the approved
  `X25_prelude_arm` + `X25_defs` modules. No HOL Light rebuild, no kernel
  change, no protected/sealed path, no `.py` file, no network, no new
  dependency, and no edit to `tools/bridge*.ml` or other OCaml bridge WIP. No
  commit or push was performed.

## 1. The ten lemma statements (recovered from `width_parametric.rs`)

The Rust generic statements are from `Family::generic_statement` and
`build_generic_composition_lemmas`:

| Rust family | generic statement |
|---|---|
| `weighted_wordlist` | `forall B xs. weighted_sum(B, xs) = bignum_of_wordlist_at(B, xs)` (tidy 2026-12-23; original fixed-base statement retained as `WEIGHTED_WORDLIST_64_SPECIALIZATION` at `2 EXP 64`, with general-base mismatch recorded) |
| `sum_word_lt_r` | `forall B xs. 1 < B /\ (!t <- xs. t < B) ==> weighted_sum(B, xs) < B^length(xs)` |
| `select_sum` | `forall B xs. (!i < n. selected(i) = branch(i)) ==> weighted_selected_sum = weighted_branch_sum` |
| `telescope_add` | `forall B v u c n. (!i < n. v(i) + B*c(i+1) = u(i) + c(i)) ==> sum_{i<n} B^i*v(i) + B^n*c(n) = sum_{i<n} B^i*u(i) + c(0)` |
| `telescope_prod` | `forall B h l q c n. (!i < n. B*h(i) + l(i) = c*q(i)) ==> B*sum_{i<n} B^i*h(i) + sum_{i<n} B^i*l(i) = c*sum_{i<n} B^i*q(i)` |
| `eq_to_mont` | `forall R C P B AB Q Tv H L. P = R - C ==> AB + R*Q = R*Tv + B*H + L ==> B*H + L = C*Q ==> AB + P*Q = R*Tv` |
| `t_lt_2p` | `forall R P Q AB Tv. 0 < R ==> 0 < P ==> Q < R ==> AB <= R*P ==> AB + P*Q = R*Tv ==> Tv < 2*P` |
| `tv_reassoc` | `forall xs b. right_nested_sum(xs, b) = left_sum(xs) + b` |
| `telescope_add_composition` | `cA1 + D1 + k0 = R1 + B^b*k_mid` and `cA2 + D2 + k_mid = R2 + B^d*k_end` compose to `c(A1 + B^b*A2) + (D1 + B^b*D2) + k0 = (R1 + B^b*R2) + B^(b+d)*k_end` |
| `telescope_prod_composition` | `B*H1 + L1 = c*Q1` and `B*H2 + L2 = c*Q2` compose through `H = H1 + P*H2`, `L = L1 + P*L2`, `Q = Q1 + P*Q2` to `B*H + L = c*Q` |

Carriers chosen for the HOL statements follow the committed per-width corpus:
`weighted_wordlist` and `sum_word_lt_r` are over `int64 list` using the
prelude `val`/`bignum_of_wordlist`; `eq_to_mont` is over `int` because `R - C`
is total integer subtraction; the remaining lemmas are over `num` (the
per-width `MONT_TEL_ADD`/`MONT_TEL_PROD`/`MONT_TV_REASSOC`/`T_LT_2P` carrier).
`weighted_sum` is defined as the list fold in `B`
(`weighted_sum B [] = 0`, `weighted_sum B (CONS h t) = val h + B * weighted_sum B t`)
and `right_nested_sum`/`left_sum` are the two list folds named in the Rust
`tv_reassoc` statement. The generic add-composition statement uses `D1v`/`D2v`
instead of `D1`/`D2` because `D1` and `D2` are ARM register constants in
`X25_prelude_arm`; this is only a bound-variable rename and carries no domain
content.

The existing committed width-parametric real telescope `DEV_WC_TEL_N_R`
(`research/dev-corpus/shared/mont_telescopes.ml`) and the per-width statements
(`research/dev-corpus/mont/mont_help_widths.ml`) were inspected as the
induction pattern. No existing OCaml/bridge file was edited.

## 2. What changed

| path | change |
|---|---|
| `research/dev-corpus/shared/mont_width_lemmas.ml` | new separate HOL module proving the ten width-parametric lemmas once (`prove`/`define` only; no new axioms) |
| `research/dev-corpus/mont/mont_width_lemmas_check.ml` | report/axiom-mask check driver: prints each theorem with `hyps`, `mask` and statement, calls `check_axioms ()`, fails unless all ten have `hyps=0` and mask `[1,2,3]` |
| `research/dev-corpus/mont/run_mont_width_lemmas_check.sh` | deterministic capped runner (`tools/cap.sh`, default 16G) compiling/loading the module against the approved prelude/defs and running the check |
| `tests/t11_118_13_width_parametric.rs` | new static guard test asserting the proof file, check driver and runner carry the ten bindings and no `new_axiom` |
| `research/receipts/t11_118_13_measurements/hol_width_lemmas_report.txt` | verbatim report block from the HOL check log |
| `research/receipts/t11_118_13_measurements/hol_width_lemmas_cap.txt` | verbatim cap wrapper/preflight lines from the same run |
| `TODO.md`, `research/todo-index.*` | progress note for `T11.118.13`; index regenerated |

No `.py`, `tools/bridge*.ml`, `Cargo.toml`, `Cargo.lock` or protected/sealed
path was touched.

## 3. Preflight and invocation

`free -g` immediately before the final HOL run:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          60          39           1          23          65
Swap:            125         110          14
```

Available `65 GiB` exceeds the required `3 x 16 GiB = 48 GiB` for the 16G cap
(`tools/cap.sh` preflight printed `available_gb=65 requested_cap_kb=16777216
required_available_kb=50331648 verdict=allow`).

Commands (verbatim):

```sh
research/dev-corpus/mont/run_mont_width_lemmas_check.sh .bench/t11_118_13/mont_width_lemmas
tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --test t11_118_13_width_parametric
```

The runner invokes each OCaml compile/link and the proof executable sequentially
through `tools/cap.sh --timeout 900 16G -- ...`; one HOL process at a time, no
HOL Light rebuild (reused `.bench/hol-light-stamp3` and approved
`.bench/xcii34/gen/x25_prelude_arm.*` + `x25_defs.*`). Raw full log:
`.bench/t11_118_13/mont_width_lemmas/check.log` (sha256
`fabfe7c875756f15d5775af606ca29e6bcb91d48408ece5d0c88dee54b1b9862`, 787,950 B;
git-ignored). The proof file sha256 is
`d1e5d609246e9899a5863ec06627f3916c4576776ece1aee1559f69a1374a9eb`.

Cap wrapper lines for the final run (verbatim from
`research/receipts/t11_118_13_measurements/hol_width_lemmas_cap.txt`):

```text
cap.sh: preflight memory available_gb=65 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2120568 rc=0 sampled_group_peak_rss_kb=29020 max_process_vmhwm_kb=13464 elapsed_s=0.305
cap.sh: preflight memory available_gb=65 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2120627 rc=0 sampled_group_peak_rss_kb=29396 max_process_vmhwm_kb=13900 elapsed_s=0.147
cap.sh: preflight memory available_gb=65 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2120685 rc=0 sampled_group_peak_rss_kb=29772 max_process_vmhwm_kb=23384 elapsed_s=0.230
cap.sh: preflight memory available_gb=65 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2120743 rc=0 sampled_group_peak_rss_kb=159168 max_process_vmhwm_kb=159168 elapsed_s=30.930
```

The last cap line is the proof executable (prelude/defs module initialization
plus all ten kernel checks): peak sampled group RSS `159,168 kB`
(~155 MiB), elapsed `30.930 s`.

## 4. Verbatim HOL Light report

The module labels were printed in order
`L_WEIGHTED_WORDLIST_WIDTH`, `L_SUM_WORD_LT_R_WIDTH`, `L_SELECT_SUM_WIDTH`,
`L_TELESCOPE_ADD_WIDTH`, `L_TELESCOPE_PROD_WIDTH`, `L_EQ_TO_MONT_WIDTH`,
`L_T_LT_2P_WIDTH`, `L_TV_REASSOC_WIDTH`, `L_TELESCOPE_ADD_COMPOSITION_WIDTH`,
`L_TELESCOPE_PROD_COMPOSITION_WIDTH`. The verbatim report block (also saved at
`research/receipts/t11_118_13_measurements/hol_width_lemmas_report.txt`):

```text
WEIGHTED_WORDLIST_WIDTH hyps=0 mask=[1,2,3] statement=forall ws. weighted_sum (2 EXP 64) ws = bignum_of_wordlist ws
SUM_WORD_LT_R_WIDTH hyps=0 mask=[1,2,3] statement=forall B ws.
    1 < B /\ (forall w. MEM w ws ==> val w < B)
    ==> weighted_sum B ws < B EXP LENGTH ws
SELECT_SUM_WIDTH hyps=0 mask=[1,2,3] statement=forall B sel branch n.
    (forall i. i < n ==> sel i = branch i)
    ==> nsum {i | i < n} (\i. B EXP i * sel i) =
        nsum {i | i < n} (\i. B EXP i * branch i)
TELESCOPE_ADD_WIDTH hyps=0 mask=[1,2,3] statement=forall B v u c n.
    (forall i. i < n ==> v i + B * c (i + 1) = u i + c i)
    ==> nsum {i | i < n} (\i. B EXP i * v i) + B EXP n * c n =
        nsum {i | i < n} (\i. B EXP i * u i) + c 0
TELESCOPE_PROD_WIDTH hyps=0 mask=[1,2,3] statement=forall B c h l q n.
    (forall i. i < n ==> B * h i + l i = c * q i)
    ==> B * nsum {i | i < n} (\i. B EXP i * h i) +
        nsum {i | i < n} (\i. B EXP i * l i) =
        c * nsum {i | i < n} (\i. B EXP i * q i)
EQ_TO_MONT_WIDTH hyps=0 mask=[1,2,3] statement=forall R C P B AB Q Tv H L.
    P = R - C /\ AB + R * Q = R * Tv + B * H + L /\ B * H + L = C * Q
    ==> AB + P * Q = R * Tv
T_LT_2P_WIDTH hyps=0 mask=[1,2,3] statement=forall R P Q AB Tv.
    0 < R /\ 0 < P /\ Q < R /\ AB <= R * P /\ AB + P * Q = R * Tv
    ==> Tv < 2 * P
TV_REASSOC_WIDTH hyps=0 mask=[1,2,3] statement=forall xs b. right_nested_sum xs b = left_sum xs + b
TELESCOPE_ADD_COMPOSITION_WIDTH hyps=0 mask=[1,2,3] statement=forall c A1 D1v k0 R1 P1 A2 D2v kmid R2 P2 kend Ptot.
    c * A1 + D1v + k0 = R1 + P1 * kmid /\
    c * A2 + D2v + kmid = R2 + P2 * kend /\
    Ptot = P1 * P2
    ==> c * (A1 + P1 * A2) + (D1v + P1 * D2v) + k0 =
        (R1 + P1 * R2) + Ptot * kend
TELESCOPE_PROD_COMPOSITION_WIDTH hyps=0 mask=[1,2,3] statement=forall B c P SH1 SL1 SQ1 SH2 SL2 SQ2 SHt SLt SQt.
    B * SH1 + SL1 = c * SQ1 /\
    B * SH2 + SL2 = c * SQ2 /\
    SHt = SH1 + P * SH2 /\
    SLt = SL1 + P * SL2 /\
    SQt = SQ1 + P * SQ2
    ==> B * SHt + SLt = c * SQt
===MONT_WIDTH_LEMMAS_OK (count=10)===
MONT_WIDTH_LEMMAS_MODULE_OK
```

`check_axioms ()` completed with no output/failure and every row shows the
standard mask `[1,2,3]` (ETA_AX, SELECT_AX, INFINITY_AX) and `hyps=0`.
Runtime was of the same class for the earlier repeated run
(`elapsed_s=31.235` vs `30.930`).

## 5. Tests (verbatim)

Preflight for the test run: `free -g` showed `available 65 GiB`. Command and
result summary:

```sh
tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --test t11_118_13_width_parametric
```

```text
running 7 tests
test cli_ops_only_is_deterministic_and_measured_report_is_well_formed ... ok
test committed_assets_supply_generic_lemmas_and_every_width_parameter ... ok
test compositional_telescopes_verify_for_several_block_sizes_and_large_widths ... ok
test conversion_verifies_widths_four_to_twelve_and_reduces_operation_scaling ... ok
test generic_lemmas_are_width_parametric_and_verified_once ... ok
test hol_width_lemmas_file_and_runner_carry_the_ten_bindings ... ok
test instantiation_refuses_tampered_parameters_and_bad_requests ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
```

The new test is the seventh; the previous six remain unchanged and pass.

## 6. Blocker / remaining work

The pulled-forward blocker (ten width-parametric lemmas checked in a new
separate `.ml` file) is **complete**. The wider `T11.118.13` item remains
open because its acceptance addition also asks to connect the generic HOL
lemmas to the production bridge and re-run `dev_real_p384` before/after
comparing kernel time and memory. That connection is blocked by the active
`T11.135.1` root-elimination work-in-progress in `tools/bridge_fwd_mont.ml`
(and `T11.137.2` is the pulled-forward modular-closure dependency); this task
did not edit the bridge or run a bridge proof, and no verdict-path/kernel
verdict is claimed beyond the ten standalone HOL theorems above. No new
axiom, no HOL rebuild, and no trusted-base change occurred.

## 7. TODO / index check (verbatim)

```text
$ target/debug/todo_index --root .
todo_index: wrote research/todo-index.json (2139166 B) and research/todo-index.md (1280703 B); total=3634 open=2065 done=1569 active=110 open_backlog=1955 archive=1569

$ target/debug/todo_index --root . --check
todo_index: OK

$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=99716 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
```

`T11.118.13` keeps its open box with the new progress/remaining note pointing
at this receipt; the box closes only after the bridge connection and
`dev_real_p384` before/after kernel time/memory measurement or its exact
blocker, plus orchestrator verification/push.

## 8. Review tidy 2026-12-23 — provenance, generality, real 2+4->6, discovery

See `research/receipts/t11_118_13_lemma_tidy.md`. Summary:

- All ten statements are labelled **hand-supplied statements under decision
  0038** (HOL proofs new; statements not engine-discovered); the check driver
  prints `origin=hand-supplied-decision-0038`.
- `WEIGHTED_WORDLIST_WIDTH` is now general over base `B` against
  `bignum_of_wordlist_at`; `WEIGHTED_WORDLIST_64_SPECIALIZATION` keeps the
  `2 EXP 64` prelude equality and `WEIGHTED_WORDLIST_32_HALVES` proves the
  `word_subword` 32-bit-half base-`2 EXP 32` instance. The definitional
  base-`2 EXP 64` restriction of the prelude `bignum_of_wordlist` is recorded
  explicitly (the literal equality is false at other bases).
- New real composition theorems `TELESCOPE_ADD_COMPOSITION_WIDTH_2_4_6`
  (`B^2`, `B^4`, `B^6`), `TELESCOPE_PROD_COMPOSITION_WIDTH_2_4_SHIFT`
  (`B^2`) and `TELESCOPE_ADD_REAL_2_4_6` (width-2 + width-4 -> width-6)
  are checked with `hyps=0`, mask `[1,2,3]`; the capped runner emits both
  `MONT_WIDTH_LEMMAS_OK (count=10)` and `MONT_WIDTH_TIDY_OK (count=5)`.
- The discovery experiment hides the ten lemmas: the engine generalises its
  own 16 certificates into one weighted-carry telescope, with 0/10 exact
  statement matches (schema-adjacent only `telescope_add`; honest negative in
  the tidy receipt).
