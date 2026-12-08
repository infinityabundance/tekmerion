# XCII.364 — `madd` P3 re-run under the corrected weighted-telescoping rule (T11.60.2.1)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, HEAD `85e7e2d` (checked out; **no commit, no push**)
- Task: re-run the one discovered obligation (`madd` P3) under the corrected
  weighted-telescoping rule and byte-compare the discovered certificate with the
  recorded one.
- **Result, in one line: the discovered `madd` P3 certificate is unchanged.**
  The current engine output is identical to the recorded blocks in
  `xcii216-construction.md` and `xcii179-monomials-W.md` under whitespace
  normalisation; the only exact-text difference is a single trailing space on
  the empty right-hand side of the `D_T I` line, which the transcriptions
  dropped. The corrected rule is not on the `madd` discovery code path, and the
  one ratio-`B` pair it could touch has a vanishing `(B−ρ)` correction, so **no
  coefficient changed** and the discovered count still stands at **1**.

Constraints observed: no edit to `src/` or `TODO.md`, no code change at all.
This receipt is the only tracked addition. Test artefacts are under the
git-ignored `.bench/xcii364/` (log, comparison script).

## 1. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          16          75           0          33         108
Swap:            125          16         109
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.00 total=1710662237
full avg10=0.00 avg60=0.00 avg300=0.00 total=1680581063
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T  119G  91% /mnt/1tb_kingston
```

Available memory (~108 G) is far above 3× the 8 G cap; disk had 119 G free. All
commands ran through `tools/cap.sh` at 8 G, one at a time; none fired. No proof
build (HOL Light) was run — these are Rust test-level runs only.

## 2. Commands and output (verbatim)

### 2.1 `xcii179_monomials_w` — the test that prints the certificate

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --test xcii179_monomials_w -- --nocapture
Finished `test` profile [optimized + debuginfo] target(s) in 0.01s
     Running tests/xcii179_monomials_w.rs (target/debug/deps/xcii179_monomials_w-ccfa76ea282724cd)

running 6 tests
(W*a)[a := b+c] = W*b + W*c =
admission: defined_from `x1[x9]`, initial `1`, contributes true
frame: Z_{k+1} + W*x1[x9] = Z_k + W*x1[x9]'
ghost step: W' = B*W
test a_pivot_substitution_inside_a_monomial_is_exact ... ok
test the_exponential_ghost_records_initial_value_and_contribution ... ok
test the_frame_is_a_difference_and_has_no_remainder_atom ... ok
test the_exponential_ghost_steps_by_b_when_the_index_steps_by_one ... ok
D_T F = C_k*W = B*C_{k+1}*W
generators: C_k*W
chosen: (-1)*C_k*W
G =  = C_k*W
I = Z_k + C_k*W = S_k
D_T I =  =
certificate D_T I = W*x1[x9]' + B*C_{k+1}*W = W*x1[x9] + W*nsum {k | k < N} (\k. (x11 k * x12 k)) + C_k*W
test the_madd_discovery_returns_a_candidate_with_the_discovery_branch ... ok
chosen generator C_k*W with coefficient -1
test the_discovered_generator_is_named_by_the_residual_monomials ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=2171 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

(`sampled_group_peak_rss_kb=0` is the 0.5 s sampler missing a sub-0.1 s test
process; the runs finish in 0.00 s. `rc=0`, not a cap.)

### 2.2 `xcii216_construction` — the certificate consumer

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --test xcii216_construction -- --nocapture
Finished `test` profile [optimized + debuginfo] target(s) in 0.00s
     Running tests/xcii216_construction.rs (target/debug/deps/xcii216_construction-61c3a818bf512608)

running 5 tests
test a_certificate_without_a_symbolic_weight_is_refused_to_the_template ... ok
test a_wrong_signed_generator_is_refused_to_the_template ... ok
test a_zero_certificate_is_refused_to_the_template ... ok
test the_carrier_ledger_is_the_discovered_invariant ... ok
test the_emitted_carrier_records_the_discovered_p3 ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=2217 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

This test does not print the certificate; it pins the ledger
`(correction, z, sum) = ("1","1","1")`, weight `2 EXP (64 * i)`, and the
negative controls. It passes, so the certificate still yields the same ledger.

No other test prints the certificate / chosen generator / `D_T I` for `madd`.
`tests/xcii180_wired_invariant.rs` reads the same `discover_madd_correction`
result but asserts, it does not print. `tests/xcii364_mont_discovery.rs` prints
the Montgomery fold (the code path the corrected rule *does* cover), not `madd`
P3.

### 2.3 The corrected rule's own tests (supporting)

```
$ tools/cap.sh --timeout 600 8G -- cargo test --offline --lib arith_derive::fold
...
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 651 filtered out; finished in 0.00s
cap.sh: group=2390 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

The 21 include `a_unit_carried_pair_is_not_the_plain_difference`,
`a_unit_carried_pair_with_unit_radix_is_the_plain_difference`,
`a_general_ratio_carried_pair_uses_the_weighted_correction`,
`a_ratio_b_carry_pair_telescopes_geometrically` — the corrected rule is present
and green.

## 3. The current discovered certificate (extracted from the log)

Extracted by `.bench/xcii364/compare_p3.py` from
`.bench/xcii364/xcii179_current.log` (the fresh run in §2.1), selecting the
lines that begin with `D_T F`, `generators:`, `chosen:`, `G =`, `I =`, `D_T I`,
`certificate D_T I`. Byte-exact, one line per `println!`:

```
D_T F = C_k*W = B*C_{k+1}*W
generators: C_k*W
chosen: (-1)*C_k*W
G =  = C_k*W
I = Z_k + C_k*W = S_k
D_T I =  =
certificate D_T I = W*x1[x9]' + B*C_{k+1}*W = W*x1[x9] + W*nsum {k | k < N} (\k. (x11 k * x12 k)) + C_k*W
```

Read through the equation renderer: `D_T F = W*C − B*W*C'`; the only proposed
generator is `C_k*W`; the chosen coefficient is `-1`, so `G = −W*C`;
`I = Z + W*C − S`; `D_T I = 0`; and the certificate view is
`D_T I = W*(per-pass)`.

## 4. Byte comparison with the recorded certificate

Recorded blocks compared against:

1. `research/receipts/xcii216-construction.md`, block under
   `### The certificate the ledger reads (engine output, verbatim)`.
2. `research/receipts/xcii179-monomials-W.md`, block under
   `## 3. The real decoded madd run` (following "prints exactly what the engine
   returned (verbatim):").

Both recorded blocks are themselves identical to each other.

**Normalisation, exactly.** Each of these was applied to *both* sides, then the
results compared with string equality:

- **N0** — no normalisation: lines joined with `\n`, no trailing newline.
- **N1** — right-strip every line (remove trailing whitespace only).
- **N2** — collapse every run of whitespace to one space, then strip.

**Result (from `.bench/xcii364/compare_p3.py`, `exit=1` only because N0 fails):**

| source | N0 (exact) | N1 (rstrip) | N2 (collapse) |
|---|---|---|---|
| `xcii216-construction.md` | DIFFERENT | **IDENTICAL** | **IDENTICAL** |
| `xcii179-monomials-W.md` | DIFFERENT | **IDENTICAL** | **IDENTICAL** |

The **only** exact-text difference, in both comparisons, is the trailing space
on line 6:

```
first difference at line 6:
  current:  'D_T I =  = '     (engine output: empty RHS, renderer leaves a trailing space)
  recorded: 'D_T I =  ='      (transcription dropped the trailing space)
```

No other line differs under N0; under N1 the strings are byte-identical. This is
whitespace-only: the right-hand side of `D_T I` is the zero equation, and the
renderer emits ` = ` around it, leaving one trailing space.

**Verdict: identical** (whitespace-only difference; the sole delta is a trailing
space on an empty right-hand side).

## 5. Does the ratio-`B` / unit-ratio rule apply? Do coefficients change?

**Rule under test** (`src/tools/arith_derive/fold.rs::sum_weighted_fold`, as
corrected in `xcii364-mont-discovery.md` §8.1): a radix-weighted sum of a
carried difference is **not** `a_N − a_0`; with `c1 = −ρ·c0`,

```
Σ_{i<N} B^i (c1·a_{i+1} + c0·a_i)
    = c0·(a_0 − B^N·a_N + (B−ρ)·Σ_{i<N} B^i·a_{i+1}).
```

**It does not apply to this certificate, for two independent reasons.**

1. **Not on the code path.** `madd` P3 is produced by
   `discover_madd_correction` → `madd_frame` → `FrameSystem::discover_with`
   (the exponential-ghost frame difference + the exact inverse telescoper). The
   corrected rule lives only in `fold::sum_weighted_fold`. Its only call sites
   are `fold.rs` itself, `sum_weighted_fold_composition`, and
   `tests/xcii364_mont_discovery.rs`; `remainder.rs` (the `madd` discovery
   module) does not reference it. So the corrected rule never runs for `madd`
   P3.

2. **Even if it did, the correction vanishes.** The one ratio-`B` carried pair
   here is the ghost weight itself: the test prints `ghost step: W' = B*W`, i.e.
   `ρ = B`. The corrected term is `(B−ρ)·Σ … = 0` on a ratio-`B` pair, which is
   exactly why `xcii364-mont-discovery.md` §8.2 records that the ratio-`B`
   branch was already exact.

**Therefore the corrected rule changes no coefficient:** the certificate
`D_T I = W*x1[x9]' + B*C_{k+1}*W = W*x1[x9] + W*nsum … + C_k*W`, the residual
`D_T F = W*C − B*W*C'`, the chosen `(−1)*C_k*W`, `G = −W*C`, and
`I = Z + W*C − S` are all unchanged. The ledger stays `(1,1,1)` with weight
`2 EXP (64 * i)` (pinned by `the_carrier_ledger_is_the_discovered_invariant`,
green in §2.2).

## 6. What changed and the discovered count

- **The discovered certificate did not change** (§4: identical modulo one
  trailing space).
- **The discovered count still stands at 1.** The `madd` P3 obligation is the
  one discovered obligation recorded in `T11.59.0` ("discovered obligations 1")
  and `T11.59.5.8` ("the discovered count remains 1"). Since the discovery
  output is unchanged, no obligation is added, removed or relabelled.
- **No new certificate to record**: the certificate is the one already in §3 /
  §4.

## 7. Honest scope

- **This is test-level discovery, not a new machine-code proof.** No HOL Light
  run, no kernel verdict, no evaluator, no emitted-tactic re-capture. The
  certificate is what the Rust discovery engine (`discover_madd_correction`)
  computes on the decoded `bignum_madd` slice; the kernel status of `madd`
  (`superseded`) and the ledger (253) are untouched by this task.
- The comparison is against the *transcribed* certificate blocks in
  `xcii216-construction.md` / `xcii179-monomials-W.md`. Those blocks were
  produced at earlier commits (XCII.216's base was `62bc605`); this run is at
  `85e7e2d`. The comparison is therefore a genuine before/after on the
  discovered text, and it succeeds.
- The decode slice is the fixed ARM `bignum_madd` listing built in the two test
  files (identical to the one the recorded receipts used). A change to that
  slice or to the decoder would be a different object, not a re-run of this one.
- The `D_T I =  = ` trailing space is a renderer artefact of an empty
  right-hand side, not content; I stripped trailing whitespace only and did not
  otherwise rewrite either side.

## 8. Tree state

Only this receipt is added; no tracked file is modified.

```
$ git --no-pager diff --stat
$ git --no-optional-locks status --short
?? research/receipts/xcii364-madd-p3-rerun.md
$ git --no-pager rev-parse --short HEAD
85e7e2d
```

`git --no-pager diff --stat` is empty (the receipt is untracked; `.bench/xcii364/`
is git-ignored). No commit, no push.
