# T11.123 memory-efficiency part 2 receipt (.5/.6/.7/.13; blockers .8/.9/.12/.14)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `53596056500223023589e098cf17128605e33a81`.
- **Date:** 2026-12-22.
- **Scope:** Rust-native implementations, tests and deterministic measurements for T11.123.5 (compact exact arithmetic), T11.123.6 (symbolic expression sharing/factoring), T11.123.7 (proof/certificate replay) and T11.123.13 (non-authoritative shared-term kernel prototype), integrated into the existing `memory_efficiency` module/report/CLI. All work is **not on the verdict path**. No HOL Light/OCaml build or proof build was run. No protected path was opened. `tools/bridge_fwd_mont.ml` and active T11.135.1 root-elimination files were untouched. No `.py` file was created, edited, renamed or deleted. No dependency was added (`Cargo.toml`/`Cargo.lock` unchanged).
- **Limitations first:** byte/count numbers below are exact structural accounting over the declared Rust containers; they are not process resident set size (RSS), not HOL Light checker memory, and not emitted-answer improvements. Semantic equivalence claims for symbolic expressions are backed by exact evaluation on chosen assignments plus validated local rewrites, not a general theorem. The shared-term kernel is a prototype and does not replace kernel adjudication.

## 1. Changed / added files

Tracked modifications:

- `src/tools/memory_efficiency/mod.rs` — declares `arithmetic`, `symbolic`, `replay`, `shared_kernel`.
- `src/tools/memory_efficiency/bench.rs` — adds the four deterministic report sections, Markdown rendering and updated honest `programme_status` rows.
- `schemas/tekmerion.memory-efficiency.v1.json` — additive optional properties `compact_arithmetic`, `symbolic_sharing`, `proof_replay`, `shared_kernel` (not added to `required`).
- `tests/t11_134_8_support/schema_baseline.json` — regenerated after the additive schema change (`breaking=0`, `additive=0` on re-check).
- `research/receipts/t11_123_measurements/memory_efficiency_report.json` / `.md` — regenerated deterministic report including the four new sections.
- `research/receipts/t11_123_17-literature-ledger.md` — part-2 status rows and re-verified blocker note.
- `TODO.md` — part-2 progress note under T11.123.17; every checkbox remains open.

Added:

- `src/tools/memory_efficiency/arithmetic.rs` — T11.123.5 prototype and measurements.
- `src/tools/memory_efficiency/symbolic.rs` — T11.123.6 prototype and measurements.
- `src/tools/memory_efficiency/replay.rs` — T11.123.7 prototype and measurements.
- `src/tools/memory_efficiency/shared_kernel.rs` — T11.123.13 non-authoritative prototype and measurements.
- `tests/t11_123_memory_efficiency_part2.rs` — seven integration tests for .5/.6/.7/.13 and report/schema integration.
- `research/receipts/t11_123_memory_efficiency_part2.md` — this receipt.
- `research/receipts/t11_123_measurements/part2/` — raw small outputs: `free_before_build.txt`, `build_memory_efficiency.txt`, `tests_t11_123_memory_efficiency_part2.txt`, `tests_t11_123_memory_efficiency.txt`, `determinism_check.txt`, `report_sha256.txt`, `memory_efficiency_report.json`, `memory_efficiency_report.md`, `schema_baseline_write.txt`, `schema_conformance.json`, `receipt_lint.txt`, `proof_consultations_check.txt`, `git_status.txt`.

## 2. Implemented mechanisms and measured numbers

### 2.1 T11.123.5 — compact exact arithmetic

**Audit first (reuse, not duplication).** Inspected existing `src/tools/big_math.rs` (`BigInt` = `ExactInt`, `BigRat`), `arith_derive/exact_int.rs`, `arith_derive/linear_certificate.rs`, `arith_derive/compact_certificate.rs`, `tools/sparse_linear_bench.rs`, `tools/tiered_exact_arith_bench.rs`, and `arith_derive/check.rs`. Existing sparse/tiered benchmarks and receipts `xcii733`/`xcii737` were not re-run or duplicated. `arith_derive::check::Certificate::check` is the existing certificate replay boundary; the new module integrates with the existing linear-combination certificate search and the existing compact arithmetic certificate checker/serializer.

**Implemented in `arithmetic.rs`:**

- `TierInt`: checked native `i128` `add`/`sub`/`mul` with promotion to existing `BigInt` on overflow; exact division rejects zero and inexact divisors; modular reduction of native/big values.
- Adaptive exact matrices: `DenseMatrix` row-major, `SparseMatrix` per-row parallel arrays, `SoaMatrix` flat structure-of-arrays (SoA) layout, and `AdaptiveMatrix` choosing dense at a declared `400,000` ppm density threshold or sparse otherwise. Matrix-vector products are exact and compared across representations.
- `DelayedRat`: unreduced rational accumulation without `gcd`; one explicit `normalise` to the existing `BigRat`. Eager `BigRat` comparison counted one normalisation per operation.
- Bareiss fraction-free determinant and fraction-free upper-triangular solve with exact division and delayed rational back-substitution; solution verified against the original system using exact `BigRat` arithmetic.
- Modular determinant modulo odd primes and signed CRT reconstruction; reconstruction is verified against the exact Bareiss determinant.
- `EliminationWorkspace`: reusable vector scratch buffers with allocation/reuse counters.
- Integration: existing `find_certificate` produces a linear-combination certificate and `verify_linear_certificate` independently replays `D * target = sum mu_i * fact_i` over the atom/constant coordinates; an out-of-span target is refused. Existing `build_synthetic_certificate` / `check_certificate` / `check_serialized` are used for compact arithmetic certificate checks and tamper refusal.

**Measured (`research/receipts/t11_123_measurements/memory_efficiency_report.json`, section `compact_arithmetic`):**

| Item | Measured result |
|---|---|
| Adaptive sparse 12x12 band (24 nonzero entries) | representation `sparse_soa_rows`; logical 864 B; allocated 2,304 B vs dense 4,608 B; flat SoA allocated 1,204 B; matvec terms 24; matvec matches dense |
| Adaptive denser 12x12 (72 nonzero entries) | representation `dense_row_major`; logical/allocated 4,608 B; flat SoA allocated 4,660 B; matvec terms 144; matvec matches dense |
| Bareiss 6x6 determinant | `183640` (18 bits); adds 0, subs 55, muls 110, exact divisions 30, promotions 0 |
| Fraction-free 6x6 solve | solvable true; verified exact true; equal to eager solution true; delayed normalisations 12; solution numerator bits `[2,1,1,2,3,3]` |
| Modular reconstruction 4x4 with primes `1000000007`, `1000000009` | exact determinant `519`; reconstructed `519`; residues `[519, 519]`; modulus product 60 bits; matches exact true; modular muls 499; inverses 10 |
| Delayed rational 24 terms | delayed normalisations 1 vs eager 24; numerator bits 53 → 9 and denominator bits 52 → 8 after normalisation; exact equal to eager true |
| Scratch workspace 4 runs + 2 prepares | allocations 2, reuses 4, outputs match true, scratch length 16 |
| Existing linear certificate (3 facts, target in span) | in span true, certified true, independently verified true, denominator `1`, lambda length 3, eliminations 63, fill-in 0; inconsistent target refused (`out_of_span_in_span=false`, `out_of_span_verified=false`) |
| Existing compact certificate width 8 | 64 local steps, 56 links, 128 boundary records, 72 unique boundary records, serialized 22,333 B, max live counts 1/1/1, retained derived theorems 0, canonical roundtrip true, tampered certificate refused |

**Certified vs prototype:** exact arithmetic core is checked by exact integer/rational operations and exact division remainders; the existing certificate checkers are used where applicable. The byte counts are exact structural/container accounting; `ExactInt` internal limb allocation capacity is private and is not claimed. This is a Rust prototype, not wired into emitted HOL proofs or the verdict path.

### 2.2 T11.123.6 — symbolic expression sharing and factoring

**Implemented in `symbolic.rs` on the existing `CanonicalDag`:**

- Shared symbolic expressions as `NodeId`s in a bounded hash-consed DAG (reusing T11.123.3, not a disconnected graph).
- Shared copy-on-write (COW) symbolic environments (`SymbolicEnv` over `PersistentState`), explicit substitution, and lazy substitution forced with `(root, env)` memoisation.
- Memoised normalisation emitting local rewrites as `TransformationCert`s that are replayed with the existing `CanonicalDag::validate_transformation`; deterministic commutative ordering uses content digests only to choose an order, never as semantic equality.
- Controlled/bounded equality saturation over a union-find: only endpoints of validated certified rewrites are unioned; an iteration/node bound hit is reported explicitly.
- Factored normal form: a product over a sum is retained as one opaque factor and not distributed.
- Compact weighted arithmetic relationships combining duplicate terms.
- Exact semantic evaluation of shared and naive expanded forms in `BigInt`.
- A measured hotspot in existing `src/tools/arith_derive/expr.rs`: `Expr::subst` recursively clones the unshared `Box` tree and inserts `term.clone()` at every occurrence. The existing `Expr::subst` was **not** modified; the measurement is reported honestly and the shared module is the prototype remedy.

**Measured (`symbolic_sharing`):**

| Depth | Shared nodes | Shared stored bytes | Naive expanded nodes | Naive expanded bytes | Semantic equal |
|---:|---:|---:|---:|---:|---|
| 2 | 3 | 464 | 7 | 228 | true |
| 4 | 5 | 780 | 31 | 1,008 | true |
| 6 | 7 | 1,096 | 127 | 4,128 | true |
| 8 | 9 | 1,412 | 511 | 16,608 | true |
| 10 | 11 | 1,728 | 2,047 | 66,528 | true |
| 12 | 13 | 2,044 | 8,191 | 266,208 | true |

(The shared-node byte accounting counts DAG node descriptors and labels; the naive baseline counts unshared tree nodes and label bytes. The shared node count is small but stored bytes include descriptor overhead, so the advantage becomes clear as depth grows.)

| Mechanism | Measured result |
|---|---|
| Factored `(a+b)*(c+d)` | factored terms 1, factor occurrences 1, factored form 93 B; manually expanded polynomial 4 terms, 11 nodes, 1,698 B; semantic equal true |
| Substitution | lazy cache hit true; lazy equals explicit true; shared result 8 nodes vs naive expanded 23 nodes; semantic equal true |
| Memoised normalisation | rewrites 2; certificates validated true; cache hit on repeat true; original 5 nodes → normalised 1 node; semantic equal true |
| Bounded saturation | commutation unions 1; classes 3; saturated true; validated rewrites 4; one-iteration bounded run reports `bounded_hit_iteration_bound=true` and `bounded_saturated=false`; identities merged true |
| Compact weighted relationship (16 terms, coefficient 3) | compact terms 1, 65 B; naive chain 48 nodes, 7,574 B; semantic equal true |
| Existing `Expr::subst` hotspot depth 8 / term 8 | input 511 nodes → output 4,095 nodes; shared substitution 23 unique nodes; ratio 178,043,478 ppm |
| Existing `Expr::subst` hotspot depth 10 / term 8 | input 2,047 nodes → output 16,383 nodes; shared substitution 25 unique nodes; ratio 655,320,000 ppm |

**Certified vs prototype:** local rewrites are structurally replayed certificates. Rebuilding a parent around normalized children is hash-consed congruence whose semantic equivalence is checked by evaluation on assignments, not proved for all assignments. Hash/digest equality alone is never accepted; the existing `verify_equivalence_claim` still requires identity or a validated certificate. No emitter fix is claimed.

### 2.3 T11.123.7 — proof construction and certificate replay

**Implemented in `replay.rs`:**

- Authoritative verdicts remain `crate::native::check` for native certificates and `proof_object::validate_with` for proof objects. The module adds diagnostic measurement and replay.
- Five-rule incremental replay over native terms in topological order (matching `native::check`'s Kahn order), with frontier release after last premise consumer vs retained baseline.
- Dependency-aware certificate step ordering using the existing `liveness` scheduler and modeled space certificate derivation/admissibility.
- Compact arithmetic certificate replay measurement using the existing `compact_certificate` streaming checker (max live boundary/step/link counts vs full record model).
- Proof-object fixtures built from the existing public term/type API, finalized with existing `proof_object::finalize`, scanned with `scan_stream`, and replayed with `validate_with` in `ReplayMode::Frontier` and `ReplayMode::Retained`.

**Measured (`proof_replay`):**

| Native certificate case | Authoritative accepted | Frontier accepted | Frontier peak terms / bytes | Retained peak terms / bytes | Agreement | Reclamations |
|---|---|---|---|---|---|---|
| `chain_64_valid` | true | true | 3 / 294 B | 64 / 6,272 B | true | 63 |
| `invalid_congr` | false (`rule-mismatch`) | false (`rule-mismatch`) | 1 / 98 B | 1 / 98 B | true | 0 |

The valid chain's modeled space certificate bound is 392 B for measured 294 B (tightness 0.75, within 2×, admissible true); the scheduler plan is `sethi_ullman` with no reduction on this already-linear chain. The invalid congr certificate is refused by authoritative check, frontier replay and retained replay with the same category.

| Compact arithmetic replay | Measured result |
|---|---|
| Width 8 compact certificate | 64 local steps, 56 links, 128 boundary records, streamed max live 1/1/1; retained derived theorems 0; streaming retained bytes model 360 B vs full records model 28,160 B; reduction 987,215 ppm; tamper refused |

| Proof-object case | Nodes | Frontier accepted / peak live | Retained accepted / peak live | Modes agree | Statements match |
|---|---:|---|---|---|---|
| `simple_refl` | 1 | true / 1 | true / 1 | true | true |
| `chain_128` | 128 | true / 2 | true / 128 | true | true |
| `spliced_invalid` | 3 | false (`rule-failure`) / 0 | false (`rule-failure`) / 0 | true | true |

**Limits:** emitted HOL proof construction and OCaml script order were not changed. Proof-object fixtures are small diagnostic objects; peak live is the existing `proof_object` metric, not a process RSS measurement. No theorem statement, assumption or authoritative acceptance semantics were replaced.

### 2.4 T11.123.13 — second memory kernel prototype with maximal sharing

**Implemented in `shared_kernel.rs`; NOT on the verdict path and NOT part of the trusted base:**

- Bounded hash-consed shared term arena (`SharedTermId(u32)`, `SharedNode`, FIFO bounded interning) with copy-on-write-free immutable nodes and memoised structural equality across distinct ids after eviction.
- Checker for the same five-rule `native::Certificate` calculus: `refl`, `sym`, `trans`, `congr` implemented over the shared arena; `bitblast` delegates to the existing `crate::native::bitblast`, `Cnf::parse_dimacs` and `crate::native::check_lrat` primitives.
- Corpus agreement tests against `crate::native::check` for valid four-rule and bitblast certificates, invalid `sym`/`trans`/`congr`, forward premise order, malformed LRAT, and structural dangling-reference refusal.
- Sharing stress and bounded-interning measurements.

**Measured (`shared_kernel`):**

| Corpus case | Native accepted | Shared accepted | Agreement | Proposition matches | Category (both) |
|---|---|---|---|---:|---|
| `valid_refl_sym_trans_congr` | true | true | true | true | — |
| `valid_add_comm_bitblast` | true | true | true | true | — |
| `invalid_sym` | false | false | true | true | `rule-mismatch` |
| `invalid_trans` | false | false | true | true | `rule-mismatch` |
| `invalid_congr` | false | false | true | true | `rule-mismatch` |
| `forward_premise_order` | false | false | true | true | `dangling-ref` |
| `malformed_lrat` | false | false | true | true | `lrat` |

Corpus summary: 7 cases, all agree, 2 accepted and 5 refused. The dangling-reference certificate is refused structurally by `Certificate::new` (`DanglingRef(7)`).

| Sharing / interning measurement | Value |
|---|---:|
| 64-step stress certificate, shared arena nodes | 15 |
| total intern hits / misses | 3,249 / 15 |
| native retained-term byte model | 107,136 B |
| shared arena + table byte model | 1,113 B |
| sharing ratio | 96,258,760 ppm |
| peak live terms (frontier) | 2 |
| bounded arena table bound 8 | accepted after 1,934 evictions; 1,942 arena nodes |

**Soundness / trusted-base analysis (explicit):**

- No file in `src/native/` was modified; no verdict, admission, certificate-constructor or sealed path calls this module; no new rule, axiom or trusted-base entry was added.
- `SharedTheorem` is this module's own type and cannot be converted to `crate::native::Theorem`; acceptance by this prototype has no authoritative meaning.
- `refl`/`sym`/`trans`/`congr` are implemented independently over shared terms; `bitblast` reuses the existing bit-blaster, DIMACS parser and LRAT checker, so this is **not** a fully independent second implementation of those two primitives. A full second kernel agreeing with stock HOL Light remains open.
- The structural-equality fast path is id equality only when the interner returned the same id; distinct ids produced after eviction are compared structurally. No digest equality is used as semantic equality.
- No admission or trusted-base change is proposed here, so no decision record is added.

### 2.5 T11.123.8/.9/.12/.14 — re-verified exact blockers

- **T11.123.8** (profile stock HOL Light): exact blocker remains; no authorized stock HOL Light/OCaml profiling run was performed. Stage 0 receipt `research/receipts/t11_123_1-tomont-memory-diagnosis.md` stands.
- **T11.123.9** (emitter bounded-live-state/sharing/arithmetic): blocked by protected active work-in-progress (`tools/bridge_fwd_mont.ml`, T11.135.1 root-elimination files); untouched, no refreeze/re-emission.
- **T11.123.12** (reflective arithmetic in stock HOL Light): exact blocker remains; requires a formal HOL soundness proof and stock-HOL integration. Verified prior art arXiv:2305.02521 remains the ledger note.
- **T11.123.14** (beat human proofs on cost): exact blocker remains; protected upstream proofs were never opened, `research/axis-a/proof-consultations.jsonl` remains 0 lines, and no Decision-0002-compliant jailed resource comparison was run.

## 3. Commands and raw outputs (verbatim)

### 3.1 `free -g` before build

```text
               total        used        free      shared  buff/cache   available
Mem:             125          23         102           0           1         102
Swap:            125          43          82
```

Available 102 GiB ≥ 3 × 8 GiB cap; allowed.

### 3.2 Capped build

```sh
tools/cap.sh --timeout 900 8G -- env \
  CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo build --offline -j1 --bin memory_efficiency
```

Decisive lines (full log `research/receipts/t11_123_measurements/part2/build_memory_efficiency.txt`):

```text
warning: `tekmerion` (lib) generated 234 warnings (run `cargo fix --lib -p tekmerion` to apply 120 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 0.02s
cap.sh: group=3377455 rc=0 sampled_group_peak_rss_kb=27180 max_process_vmhwm_kb=27384 elapsed_s=0.071
```

### 3.3 New part-2 tests

```sh
tools/cap.sh --timeout 900 8G -- env \
  CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline -j1 --test t11_123_memory_efficiency_part2
```

Verbatim decisive output (`research/receipts/t11_123_measurements/part2/tests_t11_123_memory_efficiency_part2.txt`):

```text
running 7 tests
test t11_123_5_checked_promotion_and_delayed_rational_are_exact ... ok
test t11_123_7_frontier_certificate_replay_agrees_with_authoritative_check ... ok
test t11_123_7_proof_object_frontier_vs_retained_replay ... ok
test t11_123_6_shared_expressions_factoring_substitution_and_hotspot ... ok
test t11_123_5_fraction_free_modular_adaptive_and_certificates ... ok
test t11_123_13_shared_kernel_agrees_with_native_checker ... ok
test t11_123_part2_report_sections_are_deterministic_and_schema_valid ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.61s

cap.sh: group=3374512 rc=0 sampled_group_peak_rss_kb=188244 max_process_vmhwm_kb=35360 elapsed_s=2.943
```

### 3.4 Existing memory-efficiency tests (no regression)

```sh
tools/cap.sh --timeout 900 8G -- env \
  CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline -j1 --test t11_123_memory_efficiency
```

Verbatim decisive output (`research/receipts/t11_123_measurements/part2/tests_t11_123_memory_efficiency.txt`):

```text
test t11_123_15_benchmark_is_deterministic_and_matches_committed_receipt ... ok
test t11_123_cli_outputs_deterministic_json_and_refuses_bad_args ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.89s

cap.sh: group=3375587 rc=0 sampled_group_peak_rss_kb=261492 max_process_vmhwm_kb=225644 elapsed_s=2.092
```

### 3.5 Deterministic CLI benchmark and report regeneration

```sh
tools/cap.sh --timeout 300 4G -- ./target/debug/memory_efficiency \
  --root . --verify-determinism \
  --out research/receipts/t11_123_measurements/memory_efficiency_report.json \
  --markdown research/receipts/t11_123_measurements/memory_efficiency_report.md
```

```text
cap.sh: preflight memory available_gb=103 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
memory_efficiency: determinism ok digest=c3eaa8f40754d85265895a8537660da85c0b1b8eab5675de597508c648bf6e17
memory_efficiency: wrote research/receipts/t11_123_measurements/memory_efficiency_report.json digest=c3eaa8f40754d85265895a8537660da85c0b1b8eab5675de597508c648bf6e17
memory_efficiency: wrote research/receipts/t11_123_measurements/memory_efficiency_report.md (34791 bytes)
cap.sh: group=3377524 rc=0 sampled_group_peak_rss_kb=27152 max_process_vmhwm_kb=27552 elapsed_s=0.643
```

Report file hashes (`research/receipts/t11_123_measurements/part2/report_sha256.txt`):

```text
62418a5e12d20ea0acfd7fe27ba714b7cd55d130b28e2fdd1230f25e12a8bd53  research/receipts/t11_123_measurements/memory_efficiency_report.json
c53a831aedfeeae087e4ae552f0ab40366ce85f41728914f60bc401531df0841  research/receipts/t11_123_measurements/memory_efficiency_report.md
```

### 3.6 Schema conformance and baseline

After the additive schema properties, before baseline regeneration:

```text
ok True breaking 0 additive 4 count 65 errors []
evolution [{'detail': 'optional property "compact_arithmetic" was added (additive minor change)', ...}, {'detail': 'optional property "proof_replay" was added (additive minor change)', ...}, {'detail': 'optional property "shared_kernel" was added (additive minor change)', ...}, {'detail': 'optional property "symbolic_sharing" was added (additive minor change)', ...}]
```

Baseline regeneration:

```sh
./target/debug/schema_conformance --root . --write-baseline tests/t11_134_8_support/schema_baseline.json
```

```text
schema_conformance: wrote baseline tests/t11_134_8_support/schema_baseline.json (65 schema(s))
```

Final `./target/debug/schema_conformance --root . --json` (full JSON at `research/receipts/t11_123_measurements/part2/schema_conformance.json`):

```text
ok True breaking 0 additive 0 count 65 errors []
```

### 3.7 Protected-path, `.py`, consultation and blob checks

```text
$ git status --porcelain -- *.py
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
$ find research/receipts/t11_123_measurements -type f -size +8388608c
```

- `git status --porcelain -- '*.py'` is empty; no `.py` file was created, edited, renamed or deleted.
- `research/axis-a/proof-consultations.jsonl` has 0 lines.
- No evidence blob under `research/receipts/t11_123_measurements/` exceeds 8,388,608 bytes.
- `Cargo.toml` and `Cargo.lock` are unchanged; no dependency was added.
- Protected paths (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`, answer texts), `tools/bridge_fwd_mont.ml`, `src/native/*` and active T11.135.1 files were not opened or modified.

### 3.8 Receipt lint

Command:

```sh
./target/debug/receipt_lint research/receipts
```

Final line of verbatim output (full output at `research/receipts/t11_123_measurements/part2/receipt_lint.txt`):

```text
receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 4. Measurement methodology and honest status

- **Accounting:** deterministic exact structural accounting over reachable nodes/containers; no wall-clock timing, no timestamps, no host-specific values in the report. Hash-consed shared bytes count arena/table slots and string capacities, excluding allocator metadata and map node overhead; native retained-term bytes use an explicit owned-term model (`size_of::<Term>()` per node plus string capacity). The shared-kernel byte comparison is a model comparison, not an allocator trace.
- **Certified vs prototype:** exact arithmetic operations and certificate checks are exact; symbolic semantic equality is checked on assignments; local symbolic rewrites are validated structural certificates; the shared kernel is a non-authoritative prototype whose bitblast/LRAT rules delegate to the existing checker primitives.
- **Items remain open:** all `TODO.md` checkboxes for T11.123 remain unchecked. .5/.6/.7/.13 now have native prototypes, tests and measured receipts; .8/.9/.12/.14 retain the exact blockers recorded above; emitted-proof and stock-HOL integration remain undone.
