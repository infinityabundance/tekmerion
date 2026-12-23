# T11.118.13 — compositional width-parametric proof construction (native Rust piece + exact OCaml/HOL blocker)

- **Task:** `T11.118.13` (P1) Compositional width-parametric proof construction.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `0998e4ba`.
- **Date:** 2026-12-23.
- **Scope:** native Rust implementation, CLI, tests and measurements of a real
  width-parametric construction over the repeated per-limb families of the
  committed development Montgomery helper corpus, plus the exact blocker for the
  unavailable kernel/production conversion. **Not on the verdict path.** No HOL
  Light (Higher Order Logic) build was run and no kernel verdict is claimed. No
  protected/sealed path, OCaml bridge file, `.py` file, dependency or Cargo
  manifest was touched. This task performed no commit, push, branch switch or
  stash.
- **Limitations first:** the Rust checks are exact `BigInt` polynomial
  identities, induction-step linear-combination certificates and ordered-ring
  sign certificates. They are not universally quantified HOL Light kernel
  theorems and not claims about the HOL Light kernel. Operation counts are
  deterministic structural counters over the declared algorithms; wall time is
  in-process `std::time::Instant` over a stated iteration count and is
  machine-dependent. The production/kernel conversion remains blocked by active
  `T11.135.1` OCaml work-in-progress; see §5.

## 1. What was already width-parametric and what was not

Inspected committed assets (line numbers from the base tree):

| asset | state |
|---|---|
| `research/dev-corpus/shared/mont_telescopes.ml` | width-parametric `DEV_WC_TEL_LT_R` (L223), `DEV_WC_TEL_N_R` (L261), `DEV_WC_TEL_LT_R_ALT` (L275), `DEV_WC_TEL_N_R_ALT` (L313) proved once by induction on `n` |
| `research/dev-corpus/mont/mont_help_extra.ml` | generic `mont_t_lt_2p_gen` (L211), `mont_select_mod_gen` (L235), `mont_inst_select_mod` (L273), `mont_correction_gen` (L309), `mont_inst_correction` (L354), per-limb `MONT_SELECT_VAL` (L21); n=4 per-width statements `SUM4_WORDLIST` (L380), `SUM4_WORD_LT_R` (L394), `MONT_SELECT_SUM` (L98), `MONT_TEL_ADD` (L129), `MONT_TEL_PROD` (L146), `MONT_EQ_TO_MONT` (L167), `MONT_T_LT_2P` (L179), `MONT_TV_REASSOC` (L484) |
| `src/tools/dev_corpus_generators.rs` | `gen_width` (L432) still emits eight per-width `prove(... ASM_ARITH_TAC)` families for widths 5..9 (`render_mont_help_widths` L692); only selection/correction are instantiations |
| `src/tools/certificate_generalisation.rs` | T11.125.2 four-level symbolic telescope on the synthetic family; concrete certificate still re-derived per width |
| `src/tools/conditional_select.rs` | T11.127.7 symbolic limb-select lemma and chain compression; standalone prototype |
| `tools/bridge_fwd_mont.ml` | production forward-Montgomery bridge with active `T11.135.1` work; not edited |

## 2. What changed

| path | change |
|---|---|
| `src/tools/width_parametric.rs` | new generic width-parametric construction: eight generic lemma schemas verified once (exact sparse multivariate polynomials with replayable linear-combination certificates; ordered-ring sign certificates for the two inequality lemmas), two generic block-composition lemmas (`telescope_add_composition`, `telescope_prod_composition`), before-path full per-width re-simulation with numeric powers, after-path instantiation plus block composition with symbolic powers, deterministic `OpCount` accounting, committed-asset check and `PRODUCTION_BLOCKER` |
| `src/bin/width_parametric.rs` | new measurement CLI (`--widths`, `--block-size`, `--iterations`, `--ops-only`, `--out`) |
| `src/tools/mod.rs` | declares `pub mod width_parametric;` |
| `tests/t11_118_13_width_parametric.rs` | six integration tests: generic-lemma verification and no-special-case scan, before/after verification and scaling at widths 4–12, committed-asset and parameter checks, tampered/bad-request refusals, block-size/width compositional checks through width 24, CLI determinism and measured-report shape |
| `TODO.md` | progress note for `T11.118.13`; box stays open until orchestrator verification and push/mirror |
| `research/todo-index.json`, `research/todo-index.md` | regenerated deterministically with `target/debug/todo_index --root .` |
| `research/receipts/t11_118_13_measurements/` | raw measurement, test, preflight and table outputs |

No `.py`, OCaml, `tools/bridge_fwd_mont.ml`, `Cargo.toml` or `Cargo.lock` file
changed.

## 3. Generic construction (verified once, parametric in `n`)

The eight generic statements are listed below verbatim from
`ops_scaling.json` (`generic_lemmas[].statement`); each is verified once by
exact polynomial replay and has no routine id, modulus literal, task id or atom
name (`tests/t11_118_13_width_parametric.rs` scans for forbidden tokens and
numeric literal runs). The two composition lemmas are `telescope_add_composition`
and `telescope_prod_composition`.

| family | generic statement | checks | verified |
|---|---|---|---|
| weighted_wordlist | forall B xs. weighted_sum(B, xs) = bignum_of_wordlist(xs) | base, step | true |
| sum_word_lt_r | forall B xs. 1 < B /\ (!t <- xs. t < B) ==> weighted_sum(B, xs) < B^length(xs) | base, step | true |
| select_sum | forall B xs. (!i < n. selected(i) = branch(i)) ==> weighted_selected_sum = weighted_branch_sum | base, step | true |
| telescope_add | forall B v u c n. (!i < n. v(i) + B*c(i+1) = u(i) + c(i)) ==> sum_{i<n} B^i*v(i) + B^n*c(n) = sum_{i<n} B^i*u(i) + c(0) | base, step | true |
| telescope_prod | forall B h l q c n. (!i < n. B*h(i) + l(i) = c*q(i)) ==> B*sum_{i<n} B^i*h(i) + sum_{i<n} B^i*l(i) = c*sum_{i<n} B^i*q(i) | base, step | true |
| eq_to_mont | forall R C P B AB Q Tv H L. P = R - C ==> AB + R*Q = R*Tv + B*H + L ==> B*H + L = C*Q ==> AB + P*Q = R*Tv | direct-algebraic | true |
| t_lt_2p | forall R P Q AB Tv. 0 < R ==> 0 < P ==> Q < R ==> AB <= R*P ==> AB + P*Q = R*Tv ==> Tv < 2*P | direct-algebraic, direct-sign | true |
| tv_reassoc | forall xs b. right_nested_sum(xs, b) = left_sum(xs) + b | base, step | true |
| telescope_add_composition | two verified weighted-carry blocks sharing a boundary carry compose by shifting the second block by the first block power | true |
| telescope_prod_composition | two verified product blocks compose through shifted total sums with the shared power | true |

The commitment to the committed corpus is checked in code: `check_committed_assets`
reads `mont_telescopes.ml`, `mont_help_extra.ml` and `mont_help_widths.ml`,
requires the committed generic assets above, and for widths 4..9 checks every
per-width family name and the exact `R = 2^(64n)`, `C = 2^32 + 2n + 1`,
`P = R - C` numerals. Verbatim measurement field:

```json
{"all_present": true, "families_checked": 48, "missing": [], "widths_checked": 6}
```

## 4. Measured operation count and wall time (actual outputs)

Preflight before the measurement binaries (`free_before.txt`, `disk_before.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          40          83           0           2          85
Swap:            125         117           7
/dev/nvme0n1p1  1.3T  1.3T   21G  99% /mnt/1tb_kingston
```

Command (captured to `ops_scaling.json` and `measured_scaling.json` under
`research/receipts/t11_118_13_measurements/`):

```sh
tools/cap.sh --timeout 300 1G -- ./target/debug/width_parametric --ops-only \
  --widths 4,5,6,7,8,9,10,11,12,16,24,32
tools/cap.sh --timeout 300 1G -- ./target/debug/width_parametric \
  --widths 4,5,6,7,8,9,10,11,12,16,24,32 --iterations 30
```

Repeated `--ops-only` output was byte-identical (`cmp` returned 0; the raw file
sha256 is `1450ae62e2a274d739c1c946e24b440974d803ee58fd8a38164abac3e82771ab`).
Raw measured file sha256 is
`af5bedbca2e4b9d75ee163e3449025ba9e124d2fc5cd72fea1ab91e4aa3e08f1`.

Per-width operation counts (`table_ops.txt`, verbatim `jq` output columns
`width before_weighted_ops after_weighted_ops before_verified after_verified`):

```text
4	1441	114	true	true
5	1990	148	true	true
6	2624	172	true	true
7	3345	196	true	true
8	4155	220	true	true
9	5056	254	true	true
10	6050	278	true	true
11	7139	302	true	true
12	8325	326	true	true
16	14079	432	true	true
24	30851	644	true	true
32	55495	856	true	true
```

Per-width wall time in milliseconds (`table_timing.txt`, verbatim `jq` output
columns `width before_wall_ms after_wall_ms`; after is per-width instantiation
and excludes the one-time generic build):

```text
4	0.2413254666666667	0.005665633333333332
5	0.3010952666666667	0.005502333333333333
6	0.3808076	0.006071966666666666
7	0.46665683333333335	0.006577533333333333
8	0.5581968	0.0069978
9	0.6659508666666668	0.008088433333333332
10	0.8030975666666665	0.009396866666666667
11	0.8988290666666668	0.009196233333333331
12	1.0237057333333333	0.009468600000000002
16	1.6242012666666665	0.012658833333333333
24	3.207598133333333	0.018830666666666662
32	5.353443933333333	0.023487133333333333
```

One-time generic build wall time in the same run: `generic_wall_ms=0.320307`,
`composition_generic_wall_ms=0.097562` (verbatim fields of
`measured_scaling.json`). Totals from `ops_scaling.json` (verbatim):

```json
{
  "after_generic_and_instantiation": {
    "bigint_ops": 572,
    "bigint_word_ops": 1628,
    "proof_applications": 228,
    "symbolic_ops": 2020,
    "weight_nodes": 1539,
    "weighted_ops": 5415
  },
  "after_instantiation": {
    "bigint_ops": 96,
    "bigint_word_ops": 1152,
    "proof_applications": 228,
    "symbolic_ops": 1554,
    "weight_nodes": 1008,
    "weighted_ops": 3942
  },
  "after_scaling_exponent_milli": 957,
  "before": {
    "bigint_ops": 12022,
    "bigint_word_ops": 120334,
    "proof_applications": 288,
    "symbolic_ops": 6000,
    "weight_nodes": 13928,
    "weighted_ops": 140550
  },
  "before_over_after_weighted_ops_ppm": 25955678,
  "before_scaling_exponent_milli": 1759,
  "width_count": 12
}
```

The operation-count exponent fit drops from `1.759` before to `0.957` after
over widths 4..32, and the total before/after weighted-operation ratio is
`25.955678x` (`25955678` parts per million as encoded by the tool). At width 32
the per-width ratio is `55495 / 856` from the table above.

## 5. Kernel/production blocker (exact)

The production and kernel conversion is **not** done here. Exact blocker
(encoded in `PRODUCTION_BLOCKER` and `ops_scaling.json`):

```text
production conversion is blocked by the active T11.135.1 root-elimination work-in-progress in tools/bridge_fwd_mont.ml (fwd_close_branch_tac_body at line 4357, FWD_SPLIT_LIMIT caps at lines 4668/4680/4796, fwd_close_branch_tac at line 4840); this task must not edit the OCaml bridge or run a HOL Light proof build, so no kernel-checked width-parametric instance is claimed here
```

The committed per-width statements in `mont_help_widths.ml` still carry
per-width `prove(... ASM_ARITH_TAC)` proof bodies; replacing them with HOL
instantiations of `DEV_WC_TEL_N_R` and the generic selection/correction lemmas
additionally requires adding generic helper declarations in the OCaml
`mont_help_extra.ml` surface and regenerating the marshaled
`mont_help.image` / `mont_help_image.semantics.txt` through a capped HOL build.
Neither the OCaml surface nor the image was changed, and no kernel verdict is
claimed.

## 6. Tests (verbatim commands and result summaries)

Host preflight before the two test commands: `free_before_tests.txt` shows
`Mem: 125 total, 83 free, 2 buff/cache, 85 available`, above the 48 GiB
requirement for the 16G cap.

```sh
tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --lib width_parametric::tests
tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --test t11_118_13_width_parametric
```

Verbatim result summaries from `tests_lib_full.txt` and
`tests_integration_full.txt`:

```text
running 2 tests
test tools::width_parametric::tests::before_and_after_verify_at_widths_four_to_twelve ... ok
test tools::width_parametric::tests::generic_lemmas_are_verified_once ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 1370 filtered out; finished in 0.01s

running 6 tests
test cli_ops_only_is_deterministic_and_measured_report_is_well_formed ... ok
test committed_assets_supply_generic_lemmas_and_every_width_parameter ... ok
test compositional_telescopes_verify_for_several_block_sizes_and_large_widths ... ok
test conversion_verifies_widths_four_to_twelve_and_reduces_operation_scaling ... ok
test generic_lemmas_are_width_parametric_and_verified_once ... ok
test instantiation_refuses_tampered_parameters_and_bad_requests ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

Cap wrapper lines (verbatim):

```text
cap.sh: group=1802383 rc=0 sampled_group_peak_rss_kb=4632476 max_process_vmhwm_kb=4627944 elapsed_s=110.031
cap.sh: group=1806595 rc=0 sampled_group_peak_rss_kb=7192656 max_process_vmhwm_kb=7192248 elapsed_s=358.733
```

## 7. TODO and index check (verbatim)

```text
$ target/debug/todo_index --root .
todo_index: wrote research/todo-index.json (2139003 B) and research/todo-index.md (1280432 B); total=3634 open=2065 done=1569 active=110 open_backlog=1955 archive=1569

$ target/debug/todo_index --root . --check
todo_index: OK

$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=97231 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
```

The `T11.118.13` box remains open with a progress note pointing at this receipt;
the acceptance clause "pushed/mirrored" is not performed by a subagent task.

## 8. Review correction — 2026-12-23 intake

- The measured before/after numbers are a **model of proof cost** (the module's
  own declared algorithms), not real emitter or kernel proof steps; the exact
  algebra was checked in Rust, not in HOL Light.
- A hand-supplied-provenance note is recorded under decision 0038: the
  per-width Montgomery helpers were written/guided by hand, so the lemmas in
  `width_parametric.rs` carry hand-supplied/hand-guided provenance.
- New ask: put the ten lemmas in a new separate `.ml` file and check them in HOL
  Light today (induction structure + certificates already exist), then connect
  to the bridge and re-run `dev_real_p384` before/after comparing kernel time
  and memory.

## 9. Review tidy — 2026-12-23

Addressed in `research/receipts/t11_118_13_lemma_tidy.md`:

- `WEIGHTED_WORDLIST_WIDTH` is now stated/proved for arbitrary base `B`
  against `bignum_of_wordlist_at`; the fixed-base prelude equality is a
  separate `2 EXP 64` specialization and the exact mismatch/32-bit-half
  applicability is explicit in Rust (`WEIGHTED_WORDLIST_GENERALITY_NOTE`) and
  HOL (`WEIGHTED_WORDLIST_64_SPECIALIZATION`, `WEIGHTED_WORDLIST_32_HALVES`).
- Real width-2 + width-4 -> width-6 composition is proved in HOL
  (`TELESCOPE_ADD_COMPOSITION_WIDTH_2_4_6`, `TELESCOPE_ADD_REAL_2_4_6`, plus
  `TELESCOPE_PROD_COMPOSITION_WIDTH_2_4_SHIFT`).
- The ten statements are labelled hand-supplied under decision 0038
  (`LEMMA_PROVENANCE` in the report; `origin=hand-supplied-decision-0038` in
  the HOL check).
- The discovery experiment (`run_discovery_experiment`, `--discovery`) hides
  the ten lemmas and reports an honest negative: 16 own certificates are
  anti-unified into one weighted-carry telescope, 0/10 exact matches,
  schema-adjacent only to `telescope_add`; exact gap recorded in the receipt
  and `discovery_experiment.json`.
- Integration tests now 8 passed (including the discovery test); lib tests 2
  passed; HOL runner 10 + 5 checks pass `hyps=0 mask=[1,2,3]`. Production /
  bridge conversion remains blocked by T11.135.1/T11.137.2 WIP as above.
