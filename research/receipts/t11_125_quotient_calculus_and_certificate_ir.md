# T11.125 quotient calculus, certificate generalisation, certificate IR and streaming replay receipt (.1/.2/.3/.5; blockers .4/.6)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `722ed4e60631113b530dc59b15b6bf5d614efd3f`.
- **Date:** 2026-12-22.
- **Scope:** native Rust implementations, CLIs, schema, tests and deterministic measurements for T11.125.1, T11.125.2, T11.125.3 and T11.125.5, plus exact blockers for T11.125.4 and T11.125.6. Everything here is **not on the verdict path**. No HOL Light/OCaml build or proof build was run. Protected paths (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`, answer texts) were never opened. `tools/bridge_fwd_mont.ml` and active T11.135.1 root-elimination files were untouched. No `.py` file was created, edited, renamed or deleted. No dependency was added (`Cargo.toml`/`Cargo.lock` unchanged). Worktree edits await orchestrator verification/publication.
- **Limitations first:** All arithmetic checks here are exact `BigInt`/`ExactInt` concrete verifications or exact integer-coefficient symbolic derivations; they are not universally quantified HOL kernel theorems and are not claims about the HOL Light kernel. Sharing, certificate byte sizes and streaming live-state numbers are exact canonical-JSON structural accounting over the declared Rust containers, not process RSS, not kernel allocation and not emitted-proof measurements. The HOL Light compact-checker specification and soundness proof for T11.125.5 remains open (exact blocker); no authoritative verdict path is changed. T11.125.4 and T11.125.6 are not completed and their exact blockers are recorded below. Checkboxes in `TODO.md` stay open.

## 1. Changed / added files

Tracked modifications:

- `src/tools/mod.rs` — declares `certificate_generalisation`, `certificate_ir`, `quotient_calculus`.
- `tests/t11_134_8_support/schema_baseline.json` — regenerated after adding the additive schema.
- `TODO.md` — T11.125 progress note only; boxes remain open.

Added:

- `src/tools/quotient_calculus.rs` — T11.125.1 exact quotient calculus and certificate checkers.
- `src/tools/certificate_generalisation.rs` — T11.125.2 four reuse levels, weighted-carry telescope, compact-family transfer and measurements.
- `src/tools/certificate_ir.rs` — T11.125.3 compact certificate IR/DAG validator, canonical serialization, sharing measurement and hooks; T11.125.5 streaming replay with bounded live state.
- `src/bin/quotient_calculus.rs` — measurement/check CLI.
- `src/bin/certificate_ir.rs` — measurement/validator CLI.
- `schemas/tekmerion.certificate-ir.v1.json` — additive public schema `tekmerion.certificate-ir/1`.
- `tests/t11_125_quotient_calculus.rs` — T11.125.1 positive/negative tests and generic Barrett-fixture transfer.
- `tests/t11_125_certificate_generalisation.rs` — T11.125.2 four-level tests and compact-family transfer.
- `tests/t11_125_certificate_ir.rs` — T11.125.3/.5 validation, tamper/cycle/missing-reference, schema, sharing, replay and CLI tests.
- `research/receipts/t11_125_quotient_calculus_and_certificate_ir.md` — this receipt.
- `research/receipts/t11_125_measurements/` — raw outputs (`free_before_build.txt`, `build.txt`, `tests_t11_125.txt`, `tests_schema_lifecycle.txt`, `quotient_calculus_measurements.json`, `certificate_ir_measurements.json`, `schema_baseline_write.txt`, `schema_conformance.json`, `schema_conformance_summary.json`, `oracle_parity.txt`, `port_parity.txt`, `git_status_py.txt`, `proof_consultations_check.txt`, later `receipt_lint.txt`).

## 2. T11.125.1 — shared certified quotient calculus

Implemented in `src/tools/quotient_calculus.rs` with exact `BigInt` (= `ExactInt`) arithmetic and no floating point:

- floor and ceiling division identities, including `ceil(x/p) = -floor(-x/p)`, `x = floor_q*p + floor_r` with `0 <= floor_r < p`, and `x = ceil_q*p + ceil_r` with `-p < ceil_r <= 0`;
- truncation-toward-zero and signed remainder relationships: `x = trunc_q*p + trunc_r`, `|trunc_r| < p`, sign matches the dividend, and `floor_r - trunc_r` is `0` or `p` with quotient delta `0` or `1`;
- radix decomposition `x = high*B + low` (`0 <= low < B`) and high-word product identity `left*right = high*B + low` with the full cross-term expansion `(lh*B+ll)(rh*B+rl)`;
- Barrett-style reciprocal approximation: `mu = floor(B^(2k)/m)`, `qhat = floor(x*mu/B^(2k))`, `q - k <= qhat <= q`, `0 <= x - qhat*m < (k+1)*m`, and at most `k` conditional subtractions, with preconditions checked (`B >= 2`, `k >= 1`, `m > 0`, `0 <= x < B^(2k)`);
- congruence witnesses `lhs - rhs = modulus*quotient`, congruence preservation under scaling/addition, and a bridge that reuses the existing symbolic `ModularCongruence` relation (`symbolic_modular_congruence`);
- conditional correction with one recorded step per subtraction, termination check, result check and exact step count;
- typed `QuotientRefusal` for every precondition and identity failure. The checkers verify **concrete supplied parameters** by recomputing the exact identities; the algebraic derivation statements are symbolic/integer reasoning, not a universal HOL kernel proof.

Concrete CLI witness (`research/receipts/t11_125_measurements/quotient_calculus_measurements.json`):

```json
{"barrett":{"base":"8","conditional_subtractions":1,"modulus":"17","mu":"240","q_hat":"158","quotient":"159","quotient_error":"1","r0":"17","remainder":"0","scale":2,"x":"2703"},"barrett_checks":{"corrections_at_most_k":true,"quotient_error_bound":true,"r0_below_k_plus_one_times_modulus":true,"verified":true}}
```

The generic transfer test `generic_transfer_to_committed_modular_arith_barrett_fixture` reads the committed `tests/fixtures/t11_131_7c/modular_arith/cases.json`, iterates every successful `reduce_barrett` case without modulus/target/atom special-casing, calls the existing `modular_arith::reduce_barrett`, and requires our derived quotient and remainder to equal the existing certificate's `reduction.quotient` and `reduction.final_remainder`. The existing `ModularCongruence` relation is exercised in the congruence test.

## 3. T11.125.2 — certificate generalisation across four reuse levels

Implemented in `src/tools/certificate_generalisation.rs`. The general weighted-carry telescoping identity is established over formal symbols once:

```text
c*a_i + b_i + k_i = r_i + B*k_{i+1}   =>   c*A + D + k_0 = R + B^n*k_n
```

with `A = sum_i B^i a_i`, `D = sum_i B^i b_i`, `R = sum_i B^i r_i`; weighting local row `i` by `B^i` cancels every intermediate carry `k_1..k_{n-1}`. The symbolic linear certificate is an exact integer-coefficient row-combination certificate; concrete instantiations are independently recomputed and checked.

| Reuse level | Implemented scope | Measured instances from `quotient_calculus_measurements.json` |
|---|---|---:|
| instance | concrete exact `WeightedCarryTelescopeCertificate` | 8 |
| structural | role/register renaming and schedule-order transfer of symbolic rows | 8 |
| parametric | width/base/coefficient/modulus-policy instantiation with independent concrete re-check | 8 |
| compositional | composition of two verified segments sharing a boundary carry | 8 |

Measured widths 2..9 (all values copied from `quotient_calculus_measurements.json` section `generalisation.results`):

| width | local equations | carries | intermediate carries cancelled | symbolic terms | symbolic canonical bytes | concrete canonical bytes | compact transfer chains | compact transfer local steps | compact transfer telescope checks |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 | 2 | 3 | 1 | 8 | 445 | 188 | 2 | 4 | 2 |
| 3 | 3 | 4 | 2 | 11 | 597 | 214 | 3 | 9 | 3 |
| 4 | 4 | 5 | 3 | 14 | 756 | 237 | 4 | 16 | 4 |
| 5 | 5 | 6 | 4 | 17 | 922 | 260 | 5 | 25 | 5 |
| 6 | 6 | 7 | 5 | 20 | 1095 | 283 | 6 | 36 | 6 |
| 7 | 7 | 8 | 6 | 23 | 1275 | 306 | 7 | 49 | 7 |
| 8 | 8 | 9 | 7 | 26 | 1462 | 329 | 8 | 64 | 8 |
| 9 | 9 | 10 | 8 | 29 | 1656 | 354 | 9 | 81 | 9 |

Measured totals from the same JSON object: `width_count=8`, `telescope_checks=8`, `symbolic_canonical_bytes=8208`, `concrete_canonical_bytes=2171`, `compact_transfer_local_steps=284`. The compact-family transfer reads `build_synthetic_certificate(width)` local steps, derives weighted-carry telescopes from their boundary words/carries and operation products, and independently checks each chain; no target, modulus or atom is special-cased. The structural level verifies reversing the evaluation schedule and renaming all role prefixes, and refuses colliding renamings and non-permutation schedules. The parametric level instantiates widths/constants and admissible-modulus policies (`Odd`, `AnyPositive`) and refuses inadmissible moduli. The compositional level refuses mismatched bases/coefficients and shared carries. No kernel allocation or production discovery-cost reduction was measured (no HOL build, no production emitter wiring); the measured quantities are exact certificate sizes and intermediate counts.

## 4. T11.125.3 — shared compact certificate IR and DAG

Implemented in `src/tools/certificate_ir.rs` with eight node variants: `LinearCombination`, `Inequality`, `QuotientBound`, `Congruence`, `ProductIdentity`, `RangePreservation`, `Instantiation`, `Composition`. Objects are declared once (exact `Constant`, `Variable`, `LinearForm`, `Polynomial`, and statement kinds `Equation`, `Inequality`, `Congruence`, `ProductEquation`, `Range`, `VarRange`, `QuotientBound`) and referenced by compact identifiers (`o...`, `n...`). The validator `validate_document` resolves references, checks every node's mathematical consequence and applicability, enforces exact dependency closure, and refuses missing dependencies, extra/unused dependencies, unknown node/object references, wrong kinds, duplicate ids, non-canonical forms, self-dependencies and cycles fail-closed with typed `IrError` codes.

Canonical serialization is deterministic sorted JSON; `canonical_digest` is SHA-256 over those bytes. The schema is `schemas/tekmerion.certificate-ir.v1.json` (`tekmerion.certificate-ir/1`). Measured from `certificate_ir_measurements.json`:

| Measurement | Value |
|---|---:|
| demo document objects / nodes / roots | 41 / 9 / 7 |
| demo checked nodes | 9 |
| demo canonical bytes | 5887 |
| demo canonical SHA-256 | `6e330789abb0a2e47aa755c7d60709db0b250bb96c64609f4d8881e83306b539` |
| demo compact bytes vs expanded bytes | 5592 vs 6912 |
| demo sharing reduction | 190972 ppm |
| demo expanded node occurrences vs reachable nodes | 10 vs 9 |
| demo expanded object occurrences vs reachable objects | 67 vs 39 |
| fanout compact bytes vs expanded bytes | 1316 vs 3368 |
| fanout sharing reduction | 609263 ppm |
| fanout expanded object occurrences vs unique reachable objects | 32 vs 3 |
| dependency closure count | 48 |
| dependent closure count (for `o_f_eq_xy`) | 5 |
| memory plan graph vertices / schedule | 48 / `sethi_ullman` |
| memory plan peak vs declaration peak | 1715 vs 2578 |
| memory plan reduction | 334755 ppm |

Foundation hooks implemented: dependency closure, forward dependent-closure invalidation, canonicalisation/roundtrip/snapshot digest, instantiation/generalisation statement substitution, and a memory-aware plan using the existing T11.123 `DepGraph`/liveness/scheduler machinery. Tests cover every node type, canonical roundtrip, schema acceptance/rejection, coefficient/range/product/quotient/congruence/instantiation tampering, wrong references, missing dependencies, unused dependencies, self-dependency, cycles, duplicate parsing, sharing measurement and hooks. The schema baseline regeneration wrote `schema_conformance: wrote baseline tests/t11_134_8_support/schema_baseline.json (71 schema(s))`; conformance reports `ok=true`, `schema_count=71`, `breaking_changes=0`, `additive_changes=0`.

## 5. T11.125.5 — compact certificate DAG streaming replay

Implemented in `certificate_ir.rs` as `streaming_replay`: it topologically replays and re-validates the DAG, loads object premises on demand, refuses if a dependency/premise is not live, releases nodes and premises after their last use, records reclamation events, and optionally refuses fail-closed with `live-bound-exceeded` when a declared live-byte bound is crossed. Measured demo replay from `certificate_ir_measurements.json`:

```json
{"streaming_replay":{"bounded_at_exact_peak_ok":true,"bounded_peak_live_bytes":2051,"final_retained_bytes":0,"order":["n_cong","n_ineq","n_lc0","n_inst","n_lc1","n_comp","n_prod","n_quot","n_range"],"peak_live_bytes":2051,"peak_live_nodes":7,"peak_live_objects":8,"peak_reduction_ppm":633226,"reachable_nodes":9,"reachable_objects":39,"reclamation_events":48,"retained_bytes":5592,"retained_nodes":9,"retained_objects":39,"total_allocated_bytes":5592}}
```

The replay is a structural live-state model with exact canonical-entry byte accounting, not RSS. The test `streaming_replay_releases_dead_nodes_and_premises_with_bounded_live_state` checks topological ordering, peak below retained, premise release, successful replay at the exact peak, typed refusal one byte below the peak, and tamper refusal. **Exact blocker:** a HOL Light compact-checker specification and soundness proof remains open; no HOL reflective checker is claimed and no authoritative verdict path is changed. Next step is formalising the compact checker specification/soundness proof inside HOL and adjudicating the independent Rust replay against it under kernel/stock-HOL constraints.

## 6. T11.125.4 / T11.125.6 exact blockers

- **T11.125.4:** requires closing the quotient-integer-rounding/decide-outside gap and obtaining a completed authoritative kernel verdict with measured peak memory, including quotient-atom range computation and Chvátal–Gomory-style rounding. Exact blocker: active T11.135.1 root-elimination/decide-outside work-in-progress and protected `tools/bridge_fwd_mont.ml`; this brief forbids touching OCaml WIP and forbids HOL/proof builds. Recorded current state from `TODO.md` T11.135.1 progress: latest development `tomont_p384` run ends in `FWD_UNCERTIFIABLE_ATOM` (residual quotient atom `&(val sum_s160)`), and the earlier T11.124.1 receipt records `FWD_UNCERTIFIABLE_ATOM` for residual quotient atoms; no completed authoritative verdict is claimed here. Next step after WIP lands: run the bounded development verdict under `tools/cap.sh` with measured peak memory and verify quotient-atom range/Chvátal–Gomory rounding and permanent guards.
- **T11.125.6:** requires production integration with snapshots, canonicalisation, generalisation, liveness, residual-directed discovery (DSFB), dependency invalidation and memory-aware planning plus end-to-end production measurements and 898/898 coverage tracking. Exact blocker: the new certificate IR and hooks are standalone Rust modules/CLIs not wired into the production emitter/snapshot/canonicalisation/discovery pipeline; active OCaml T11.135.1 WIP is protected; no authoritative production verdict or coverage increment was measured. Next step: wire the hooks into the production path after the WIP and refreeze boundary.

## 7. Literature / prior-art note (verified sources)

Fetched on 2026-12-22; failed fetches are recorded and not cited as evidence.

| Topic | Verified source | Status / use |
|---|---|---|
| Barrett reduction / reciprocal approximation | "Barrett reduction", Wikipedia, <https://en.wikipedia.org/wiki/Barrett_reduction> | fetched ok; documents `m = floor(2^k/n)`, `q = (a*m) >> k`, the `[0,2n)` bound and one conditional subtraction, matching the floor-reciprocal calculus and quotient-error/remainder bounds checked here. |
| Euclidean division and remainder intervals | "Euclidean division", Wikipedia, <https://en.wikipedia.org/wiki/Euclidean_division> | fetched ok; division theorem `a = bq + r`, `0 <= r < |b|`, other remainder intervals (centered/truncation variants). |
| Floor and ceiling identities | "Floor and ceiling functions", Wikipedia, <https://en.wikipedia.org/wiki/Floor_and_ceiling_functions> | fetched ok; floor/ceiling equivalences, negation relations, quotient identities used for the floor/ceiling checker. |
| Chvátal–Gomory / cutting planes | "Cutting-plane method", Wikipedia, <https://en.wikipedia.org/wiki/Cutting-plane_method> | fetched ok; Gomory cut derivation using floor of coefficients, context for the CG-style rounding requirement in T11.125.4 (not implemented here). Attempt to fetch <https://en.wikipedia.org/wiki/Chv%C3%A1tal%E2%80%93Gomory_inequality> returned HTTP 404 (Wikipedia reports no article with that exact name); not cited. |
| Certifying algorithms | "Certifying algorithm", Wikipedia, <https://en.wikipedia.org/wiki/Certifying_algorithm> | fetched ok; output plus independently checkable certificate, simpler checker, extended-Euclid witness example; context for the certificate checkers. |
| Proof compression / proof DAGs | "Proof compression", Wikipedia, <https://en.wikipedia.org/wiki/Proof_compression> | fetched ok; resolution proofs as DAGs, compression of proof DAGs; context for compact shared certificate DAGs. |
| Structural sharing | "Hash consing", Wikipedia, <https://en.wikipedia.org/wiki/Hash_consing> | fetched ok; structural sharing, pointer equality, weak references; context for compact reference-based IR and sharing accounting. |
| Certifying algorithms (arXiv API) | `http://export.arxiv.org/api/query?search_query=all:"certifying%20algorithms"&start=0&max_results=3` returned entries including arXiv:2306.03368v1 (A Combinatorial Certifying Algorithm for Linear Programming Problems with Gainfree Leontief Substitution Systems), arXiv:1810.08414v3 (Bilu-Linial stability, certified algorithms and the Independent Set problem), arXiv:0907.3497v1 (A certifying algorithm for 3-colorability of P5-free graphs) | verified via arXiv API response on 2026-12-22; used as prior-art context only. |
| Proof compression (arXiv API) | `http://export.arxiv.org/api/query?search_query=all:"proof%20compression"&start=0&max_results=3` returned entries including arXiv:1907.03858v2, arXiv:2505.20009v1 (Proof Compression via Subatomic Logic and Guarded Substitutions), arXiv:2011.09262v2 | verified via arXiv API response on 2026-12-22; context for shared/proof compression; no claim about these methods being implemented. |
| Barrett reduction (arXiv API) | `http://export.arxiv.org/api/query?search_query=all:"Barrett%20reduction"&start=0&max_results=3` returned entries including arXiv:2509.04070v1, arXiv:2604.24670v2, arXiv:2608.11563v1 | verified via arXiv API response on 2026-12-22; context for Barrett reduction variants; the concrete algorithm checked here is the elementary floor reciprocal definition, not those papers. |

No citation is fabricated; the HTTP 404 above is recorded honestly.

## 8. Commands and raw outputs (verbatim)

### 8.1 `free -g` before build

```text
               total        used        free      shared  buff/cache   available
Mem:             125          24          99           0           2         101
Swap:            125          56          69
```

Available 101 GiB is at least 3 × 8 GiB cap.

### 8.2 Capped build

```sh
tools/cap.sh --timeout 900 8G -- env \
  CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_OPT_LEVEL=0 \
  cargo build --offline -j1 --bin schema_conformance --bin certificate_ir --bin quotient_calculus
```

Decisive lines from `research/receipts/t11_125_measurements/build.txt`:

```text
warning: `tekmerion` (lib) generated 241 warnings (run `cargo fix --lib -p tekmerion` to apply 122 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 0.01s
cap.sh: group=630681 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.030
```

### 8.3 New test suites

```sh
tools/cap.sh --timeout 900 8G -- env \
  CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_OPT_LEVEL=0 \
  cargo test --offline -j1 \
    --test t11_125_quotient_calculus \
    --test t11_125_certificate_generalisation \
    --test t11_125_certificate_ir
```

Verbatim test summaries from `research/receipts/t11_125_measurements/tests_t11_125.txt`:

```text
running 8 tests
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
running 10 tests
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
running 7 tests
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=630849 rc=0 sampled_group_peak_rss_kb=639456 max_process_vmhwm_kb=455536 elapsed_s=54.380
```

Touched schema lifecycle suite (`research/receipts/t11_125_measurements/tests_schema_lifecycle.txt`):

```text
running 7 tests
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.66s
cap.sh: group=644078 rc=0 sampled_group_peak_rss_kb=131696 max_process_vmhwm_kb=35836 elapsed_s=1.126
```

### 8.4 Schema baseline and conformance

```sh
./target/debug/schema_conformance --root . --write-baseline tests/t11_134_8_support/schema_baseline.json
./target/debug/schema_conformance --root . --json
```

Verbatim write output:

```text
schema_conformance: wrote baseline tests/t11_134_8_support/schema_baseline.json (71 schema(s))
```

Verbatim summary from `research/receipts/t11_125_measurements/schema_conformance_summary.json` (full JSON in `schema_conformance.json`):

```json
{
  "ok": true,
  "schema_count": 71,
  "breaking_changes": 0,
  "additive_changes": 0,
  "errors": [],
  "evolution": []
}
```

### 8.5 Measurement CLIs

```sh
./target/debug/quotient_calculus --json
./target/debug/certificate_ir --json
```

Raw outputs saved as `research/receipts/t11_125_measurements/quotient_calculus_measurements.json` and `research/receipts/t11_125_measurements/certificate_ir_measurements.json`. Exact demo replay object and sharing values are quoted in sections 4 and 5.

### 8.6 Oracle freeze, port parity, `.py` status and proof consultations

```sh
./target/debug/oracle_parity --verify-freeze --root .
./target/debug/port_parity --root . --check
git status --porcelain -- '*.py'
wc -l research/axis-a/proof-consultations.jsonl
```

Verbatim decisive lines (`oracle_parity.txt`, `port_parity.txt`, `git_status_py.txt`, `proof_consultations_check.txt`):

```text
ORACLE_PARITY_FREEZE_OK manifest=research/rust-oracle-manifest.json manifest_sha256=791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe manifest_bytes=25306 oracles=29 bytes=1687612
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1025844 markdown_bytes=70569
0 research/axis-a/proof-consultations.jsonl
```

`git status --porcelain -- '*.py'` produced no lines. The full oracle output with all `ORACLE_FREEZE_OK` lines is stored in `research/receipts/t11_125_measurements/oracle_parity.txt`.

### 8.7 Receipt lint

```sh
./target/debug/receipt_lint research/receipts
```

Verbatim final line (`research/receipts/t11_125_measurements/receipt_lint.txt`; the full run also lists corrected historical receipts):

```text
receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 9. What is deliberately not claimed

- No HOL Light kernel proof, no new axiom, no trusted-base change and no authoritative verdict-path change.
- No universal quantified theorem; concrete certificate checkers verify supplied parameters/blocks and symbolic linear certificates verify the exact algebraic row combination for the stated widths.
- No measured RSS, kernel allocation or emitted-proof improvement; byte/count numbers are exact structural accounting over canonical Rust/JSON representations.
- No production integration into snapshots, canonicalisation, generalisation, liveness, residual-directed discovery (DSFB), dependency invalidation, memory-aware planning or 898/898 coverage; those are recorded as T11.125.6 blockers.
- No claim that T11.125.4 is complete; its quotient-ring/decide-outside path remains blocked by the active T11.135.1/OCaml WIP and absent kernel verdict.
