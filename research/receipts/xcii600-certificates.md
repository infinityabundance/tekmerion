# XCII.600 — denominator-cleared certificates, zero as an integer, and budgeted sparse elimination (T11.101.4–.6)

- **Date:** 2026-12-13
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `1f224d9` (not switched, not committed, not tagged)
- **Files written:** `src/tools/arith_derive/linear_certificate.rs`,
  `src/tools/arith_derive/mod.rs` (re-exports), this receipt,
  `.bench/xcii600/**`, and the census refresh
  `research/axis-a/current-emission.csv`.
- **Result in one line:** a rational solution now yields a denominator-cleared
  integer certificate `D * e = Σ μ_i f_i`; zero reports as an integer;
  rank/solve use sparse rows with explicit atom/row/coefficient-bit budgets that
  return a typed `BudgetExceeded`; all targeted and non-regression tests pass and
  the census refresh changed no emitted answer or match verdict (0/0).

## 0. Resource record

`free -g` before the build: **125 total / 50 free / 88 available** GB. Disk
`/mnt/1tb_kingston`: **20 GB** available at the start. Every cargo, census and
ledger command ran through `tools/cap.sh 8G`, one process group at a time; no cap
fired.

Peak group RSS (from the wrapper's stderr line):

| step | `sampled_group_peak_rss_kb` | `max_process_vmhwm_kb` |
|---|---:|---:|
| targeted `--lib linear_certificate` | 4 216 732 | 4 551 788 |
| full `--lib` | 69 368 | 29 328 |
| `clippy --all-targets` | 3 412 792 | 1 555 812 |
| census (`emission_census.py`, 272 tasks) | 330 004 | 186 512 |
| `evidence_lifecycle` | 6 287 856 | 5 401 192 |
| `axis_a_ledger` | 226 556 | 256 024 |

## 1. Denominator-cleared certificates (T11.101.4, P0)

### The rule implemented

`solve_linear` still returns the free-variables-zero rational solution
`λ : target = Σ_i λ_i f_i`.  `find_certificate_with_budgets` now:

1. computes the positive common denominator `D = lcm_i(den(λ_i))` of the
   reduced coefficients (`common_denominator`, `lcm` over `ExactInt`);
2. sets `μ_i = D · λ_i = num(λ_i) · (D / den(λ_i))`, which is exact because `D`
   is a common multiple (`Fraction::to_scaled_integer`);
3. returns `Certificate { lambda: Some(μ), denominator: D, .. }`, representing

   ```text
       D * target = Σ_i μ_i * fact_i ,   μ_i ∈ Z,   D > 0.
   ```

The integral case is the fast path `D = 1` (`μ = λ`), so every existing integer
certificate is unchanged.  The old refusal (`is_integer` on the free-variable
solution) is gone: an in-span target always has a denominator-cleared
certificate; only an out-of-span target or a fired budget refuses.

### The kernel conclusion step

For `D > 1`, the certificate gives `D * e = 0` with `D > 0` (so `D ≠ 0`).  The
emitted conclusion lemma is **`EQ_MULT_LCANCEL`**
(`conclusion_lemma()`), instantiated at `x = D`, `y = e`, `z = 0`:

```text
EQ_MULT_LCANCEL  |- !x y z. (x * y = x * z) <=> (x = 0) \/ (y = z)
```

With `D ≠ 0` this cancels to `e = 0`.  For `D = 1` the identity is already
`e = 0` and no cancellation is needed.  `render_scaled_certificate` renders
`(D) * (target) = Σ μ_i (fact_i)`; `render_conclusion_step` renders the
cancellation, e.g. for `D = 2`:

```text
EQ_MULT_LCANCEL: (D) * (a) = 0 /\ D = 2 > 0 ==> a = 0
```

### Fixture results (before / after)

The required fixture is `f1 = 2x`, `f2 = x`, target `e = x`.

| | old finder | new finder |
|---|---|---|
| free-variable-zero `λ` | `(1/2, 0)` | `(1/2, 0)` |
| `lambda` field | `None` (1/2 not integral) | `Some([1, 0])` (`μ`) |
| `denominator` | n/a | `2` |
| certificate | refused | `2·x = 1·(2x) + 0·(x)` |

The integral representation `D = 1`, `μ = (0, 1)` (`x = 1·(x)`) is equally
valid; the test accepts either and asserts exact reconstruction
`D·target == Σ μ_i · fact_i` (test
`the_required_two_fact_fixture_is_certified`).  A second fixture
(`a_target_outside_the_span_is_refused`: facts on `x`, target `y`) confirms the
finder still refuses when no combination exists: `in_span()` false,
`lambda == None`, `rational_lambda == None`, no budget stop.

## 2. Zero is an integer (T11.101.5, P1)

`Fraction::is_integer` was `!num.is_zero() && den.is_one()`.  Since every reduced
zero is normalised to `0/1`, the correct predicate is `den.is_one()`.  It now
returns `true` for `Fraction::zero()`, `from_i64(0)`, and `new(0, d)`.

`to_integer` was simplified to the same denominator test (zero already returned
`Some(0)`; nonzero integral values and `None` are unchanged).  A grep over
`src/` and `tests/` found no caller of `is_integer` other than its definition, so
nothing relied on the old behaviour (`to_integer` is used only by
`find_certificate`).  Test: `zero_is_an_integer`.

## 3. Sparse elimination and budgets (T11.101.6, P1)

### Sparse representation

Each row is now `BTreeMap<usize, Fraction>` (`SparseRow`), an atom-slot index to
a nonzero coefficient.  `find_certificate_with_budgets` builds an atom-name to
slot map once, projects each `LinearForm` into a sparse row (`sparse_row`), and
runs:

- `rank_rows_sparse` — Gauss–Jordan over the nonzero entries only: each column is
  visited once, its pivot row normalised, and only rows with a nonzero entry in
  that column are cleared;
- `solve_linear_sparse` — the same elimination on the transposed system (rows are
  atom slots, columns are facts), with the right-hand side carried alongside.

The elimination is exact (fully reduced rationals, no floating point); the
certificate itself is made fraction-free by the `D`-scaling in §1.  Every
coefficient produced by normalisation, multiplication or subtraction is passed to
`check_fraction_bits`.

### Budgets and typed refusal

```rust
pub struct Budgets { pub max_atoms: u64, pub max_rows: u64,
                     pub max_coefficient_bits: u64 }
// Default: 4096 atoms, 4096 rows, 65_536 coefficient bits.

pub enum BudgetKind { MaxAtoms, MaxRows, MaxCoefficientBits }
pub struct BudgetExceeded { pub kind: BudgetKind, pub limit: u64, pub observed: u64 }
```

- `max_atoms` is checked against the number of distinct atoms (constant slot not
  counted).
- `max_rows` is checked against the number of facts and against the width of the
  transposed solve (its number of equations).
- `max_coefficient_bits` is checked on every intermediate numerator and
  denominator; `ExactInt` exposes no limb length, so `bit_length` finds
  `floor(log2 |v|) + 1` by comparing against exact powers of two built by
  squaring (`O(log bits)` multiplications).  The common denominator `D` and the
  final `μ` are checked too.

`find_certificate_with_budgets` returns `Result<Certificate, BudgetExceeded>` and
returns the error **before** materialising the over-budget coefficient.  The
historical `find_certificate` keeps its `Certificate` shape: it calls the
budgeted version with `Budgets::default()` and, on a budget stop, reports it in
`Certificate::budget_exceeded`; `Certificate::in_span()` is false whenever a
budget fired, so a stopped search is never mistaken for a span result.

### Budget tests (just at the limit / just past it)

| test | at the limit | past the limit |
|---|---|---|
| `the_atom_budget_admits_at_the_limit_and_refuses_past_it` | `max_atoms = 2`, observed 2 → `Ok` | `max_atoms = 1` → `MaxAtoms { limit: 1, observed: 2 }` |
| `the_row_budget_admits_at_the_limit_and_refuses_past_it` | `max_rows = 2` → `Ok` | `max_rows = 1` → `MaxRows { limit: 1, observed: 2 }` |
| `the_coefficient_bit_budget_admits_at_the_limit_and_refuses_past_it` | coefficient `256 = 2^8`; observed 9, `max_coefficient_bits = 9` → `Ok`, `D = 256` | `max_coefficient_bits = 8` → `MaxCoefficientBits { limit: 8, observed: 9 }` |

`bit_length_counts_the_top_bit` checks `bit_length(2^k) = k+1` and
`bit_length(2^k − 1) = k` for `k = 0..=70`.

## 4. Tests (verbatim)

```console
$ tools/cap.sh 8G -- cargo test --offline --lib linear_certificate
running 16 tests
...
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 977 filtered out; finished in 0.03s
cap.sh: group=1122309 rc=0 sampled_group_peak_rss_kb=4216732 max_process_vmhwm_kb=4551788
```

The 16 are the previous 8 plus:
`zero_is_an_integer`, `a_fractional_solution_is_cleared_by_its_denominator`,
`the_required_two_fact_fixture_is_certified`, `a_target_outside_the_span_is_refused`,
`a_scaled_certificate_renders_its_form_and_conclusion`,
`the_atom_budget_admits_at_the_limit_and_refuses_past_it`,
`the_row_budget_admits_at_the_limit_and_refuses_past_it`,
`the_coefficient_bit_budget_admits_at_the_limit_and_refuses_past_it`,
`bit_length_counts_the_top_bit` (the old
`a_non_integral_solution_is_reported_but_not_certified` is superseded by the
denominator-clearing tests, since that solution is now certified).

```console
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 993 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.32s
cap.sh: group=1124104 rc=0 sampled_group_peak_rss_kb=69368 max_process_vmhwm_kb=29328

$ tools/cap.sh 8G -- cargo test --offline --test evidence_lifecycle
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.87s
cap.sh: group=1129630 rc=0 sampled_group_peak_rss_kb=6287856 max_process_vmhwm_kb=5401192

$ tools/cap.sh 8G -- cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=1133428 rc=0 sampled_group_peak_rss_kb=226556 max_process_vmhwm_kb=256024

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.77s
cap.sh: group=1125178 rc=0 sampled_group_peak_rss_kb=3412792 max_process_vmhwm_kb=1555812
```

The non-regression set is green: 993 lib tests (baseline was 985 + the 8 new
tests), `evidence_lifecycle` 25, `axis_a_ledger` 7, clippy clean.

## 5. Census refresh (src changed)

`linear_certificate.rs` and `mod.rs` are in `emitter_source_identity`
(`tools/evidence_dimensions.py` hashes every `src/**/*.rs`), so the census source
identity moved.  The 272-task list is the committed `.bench/xcii597/tasks.txt`
(272 lines).  The refresh used both spent scopes that the last census used, plus
the disclosed development allow-list (the brief names it as
`disclosed-development-allow-list.json`; the file on disk is
`disclosed-development-allowlist.json`):

```console
$ tools/cap.sh --timeout 1800 8G -- python3 tools/emission_census.py \
    --tasks-file .bench/xcii597/tasks.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --spent-manifest research/axis-a/disclosed-development-allowlist.json \
    --out research/axis-a/current-emission.csv
cap.sh: group=1126550 rc=0 sampled_group_peak_rss_kb=330004 max_process_vmhwm_kb=186512
```

Measured identity and compare against `HEAD` (from a column diff of the
preserved `.bench/xcii600/old-emission.csv`):

| column | old | new |
|---|---|---|
| rows | 272 | 272 |
| `matches` | yes=226 no=46 | yes=226 no=46 |
| `emitter_source_sha256` | `f158b314…97d4abc` | `99941e8ead1001bb7fcee80c1db3996b1dc877ed1af11cbfe72cfc8f6e561331` |
| `compiler_revision` | `856949d…` | `1f224d9961c1c704e95496fb9d3cf10a90be4d92` |
| added / removed rows | — | `0` / `0` |
| `emitted_sha256` changed | — | `0` |
| `matches` changed | — | `0` |
| `emission_path` / `command` changed | — | `0` |

The compare is exactly **0/0**: no emitted answer and no match verdict moved; only
the two identity metadata columns changed.

```console
$ python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 272
  changed 0
  emitter_source_sha256 99941e8ead1001bb7fcee80c1db3996b1dc877ed1af11cbfe72cfc8f6e561331

$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
emitter_source_sha256 99941e8ead1001bb7fcee80c1db3996b1dc877ed1af11cbfe72cfc8f6e561331
emitter_binary_sha256 arm=f884fe671e92b548493c3be05b5bea577dbcb601cfa832a14f19eaead222cbbb
emitter_binary_sha256 x86=39bb846906c8ad54b0d2739c808cb71aee13d543c45098d4940679e5fe644b9f
rows 272
currently_reproducible_yes 226
currently_reproducible_not_yes 46
```

Only `research/axis-a/current-emission.csv` changed under `research/axis-a/`;
`--refresh-emission` reported `changed 0`, so `evidence-dimensions.csv`,
`evidence-keys.csv` and the completeness files were not rewritten.

## 6. Working tree

```console
$ git --no-optional-locks status --short
 M research/axis-a/current-emission.csv
 M src/tools/arith_derive/linear_certificate.rs
 M src/tools/arith_derive/mod.rs
?? research/receipts/xcii600-certificates.md
```

`.bench/xcii600/` (the preserved old census, the old evidence-dimensions table,
and the compare data) is git-ignored.  No branch was switched, nothing was
committed, pushed or tagged.
