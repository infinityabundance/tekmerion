# XCII.742 — T11.116.21 general multiplication/squaring product-lattice recognition

T11.116.21 (P1). Standalone decoded-instruction/effects prototype for general
product-lattice recognition independent of register allocation and scheduling,
with square diagonal/doubled-cross representation, a certified Karatsuba
split/recomposition, committed synthetic ARM64/x86_64 fixtures and typed
refusals. No `src/**` was changed (no refreeze/identity step was required), no
human proof file was opened or listed, no kernel/emitter/HOL process was run,
and no coverage, reserve, admission, soundness or HOL-speed claim is made.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commits `aa07966a` (recogniser, fixtures,
  tests, results) and `275404db` (TODO mark and derived-report refresh)
- supersedes: []
- superseded_by: null

Repository state line generated with `sh tools/receipt_state.sh` after the
implementation/TODO/dashboard commits and before this receipt was added:

```text
base=275404db014c60783d7c1113ca4ec4ca2689a332 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

Resource record immediately before the final lightweight checks:

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          60          45           0          19          65
Swap:            125          50          74
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  101G  93% /mnt/1tb_kingston
```

No heavy process was launched: only standard-library Python (capped 6G) and
compiler-only assembly validation (no execution, no object committed). Only one
capped command was run at a time (`tools/cap.sh` heavy lock enforced).

## 1. Deliverables

| path | role | sha256 |
|---|---|---|
| `tools/product_lattice.py` | standalone decoders (ARM64/x86_64 `.S` subset), typed decoded-effect IR, symbolic positional analysis, product/square lattice recogniser with typed refusals, exact deterministic numeric equivalence, canonical structure signature, Karatsuba certifier, deterministic report CLI | `4ef06d730d7495a9a40cbcf7acf1c9db33eb970a333eed13ab9573c272fc43d1` |
| `tools/product_lattice_fixtures.py` | deterministic generator for 9 positive schedule/architecture fixtures and 14 negative/adversarial fixtures (`--check`) | `b4c2dbcb182601dc2702c5236d6da0af0eac35bf78c4b13aacdd3ff40fe1d132` |
| `research/dev-corpus/product-lattice/` | committed generated fixtures + README (23 `.S` files: 9 positive, 14 `negative/`) | (per fixture sha256 in results JSON) |
| `tests/test_product_lattice.py` | 13 stdlib-only tests: generator/bytes, report freshness/rebuild, schedules/signatures, embedded mont product lattices, square representation, refusal codes, register-rename/comment invariance, static no-register/task-branch check, Karatsuba certification/refusal, forbidden-proof guard | `bd87d7f9f36252872b9ba9344bd8741e1cb2feef5d9837a7ae42586c05c4cd73` |
| `research/receipts/xcii742-product-lattice-results.json` | deterministic measured recognition/equivalence/Karatsuba report (30 fixtures) | `f5ce128c223f2643f6784d02b27a3f5d1b7f6939a550af90c141a1719d94326b` |
| `TODO.md`, `research/DASHBOARD.md`, `research/dashboard.json`, `research/axis-a/lifecycle-perf-receipt.{json,md}`, `research/axis-a/performance-ambitions.{json,md}` | task mark and refreshed derived reports (TODO byte changes refreshed) | (committed in `275404db`) |

`src/**`, frozen artifacts, coverage ledgers, sealed manifests, reserve files
and emission census were not modified.

## 2. Recogniser design

- **Decoded instruction/effect IR.** Two small generic decoders parse committed
  ARM64 and x86_64 Intel-syntax fixtures into typed operations (`load`,
  `store`, `move`, `const`, `mul_lo`, `mul_hi`, `mul128`, `add`/`sub` with
  carry/flag semantics, `logic`, `nop`). Malformed operands, unsupported
  mnemonics and unaligned/non-pointer memory accesses are typed refusals.
  Registers are opaque SSA tokens with no recognition branch on register names;
  the only ISA-implicit x86 registers (`rax`/`rdx`) are modelled in the x86
  decoder as machine semantics, not as recognition keys.
- **Input families and positions.** Loads from entry pointer tokens define
  input families and limb indices (byte offset / 8); stores define output
  families. Multiplication of two input-limb values creates a product event
  keyed by the two factor identities `(family, limb)`; ARM `mul`/`umulh` pairs
  are paired by operand identity and queueing so scheduling order does not
  matter, and an event missing its low or high half is `PartialProductWord`.
  Product low/high positions are `i+j` and `i+j+1`; additions/adcs/adc
  propagate positions with carry out at `position+1`; a mismatch in a pure
  product-phase operation is `PositionConflict`. Pure product-phase sink words
  are the last pure positioned values with product tokens per position.
- **Lattice validation and canonical signature.** Rectangular lattices require
  exactly two factor families, contiguous limb indices, and every cross pair
  once (`DuplicateTerm`, `IncompleteLattice`, `UnexpectedTerm`, `MixedFamilies`,
  `NonContiguousFamilyIndices`). Squares require one factor family, one diagonal
  occurrence and one or two unordered cross occurrences (canonical
  representation: diagonal weight 1 plus doubled cross terms weight 2;
  `cross_source` records `single_product_doubled` vs `two_ordered_products`).
  The structural signature is the canonical JSON of kind, sorted sizes,
  canonical weighted terms and addend descriptors; it excludes scheduling,
  register allocation, comments, family naming/orientation and surrounding
  non-product phases.
- **Schedule classification (structural, declared features).** Product event
  order is tested for complete row/column runs (`row_major`) and complete
  monotone diagonal runs (`diagonal_major`); natural row/diagonal groups are
  checked for cross-group token co-occurrence in pure values before the last
  group starts (`independent_partials`). Classification: multiple independent
  groups merging only after the product phase -> `independent_carry`; diagonal
  groups with early carry merge -> `comba`; row groups with early merge ->
  `schoolbook`; otherwise `interleaved`. These are structural schedule labels,
  not claims about any named routine.
- **Exact numeric equivalence.** For each recognized fixture the decoded
  program is replayed on 16 deterministic splitmix64 limb vectors (including
  zeros, all-ones, alternating, high-bit, small and patterned vectors) with
  exact Python integers: the weighted sum of pure product-phase sinks must
  equal the exact canonical product (plus addends); additionally, any pure
  product-phase stores are checked word-for-word against the canonical total.
  Failures are refused as `NumericEquivalenceFailed`.
- **Karatsuba.** `certify_karatsuba(width_bits, n, split)` validates `1..64`
  bit widths, `n >= 2` and `0 < split < n`, and certifies for 16 deterministic
  vectors the exact identities `A = A0 + B^split A1`,
  `z1 = (A0+A1)(B0+B1) - z0 - z2 = A0 B1 + A1 B0` and
  `Z = z0 + B^split z1 + B^(2 split) z2 = A B`; invalid widths/counts/splits
  are typed refusals.
- **Proof guard.** `guard_path` fails closed on `.ml` files, `.bench/ml_files`,
  `.bench/toplevel-thms` and `.bench/s2n-bignum/*/proofs`; `recognize_file`
  refuses before reading bytes (`sha256: null`).

## 3. Fixtures and measured structural/recognition results

Committed synthetic fixtures: `schoolbook_arm_n3.S`,
`schoolbook_arm_n3_altreg.S` (transposed rows, alternate registers),
`schoolbook_arm_n4.S`, `comba_arm_n3.S`, `independent_carry_arm_n3.S`,
`interleaved_arm_n3.S`, `schoolbook_x86_n3.S`, `square_arm_n3.S`
(`single_product_doubled`), `square_ordered_arm_n3.S`
(`two_ordered_products`), plus 14 `negative/` fixtures.  The report also reads
the existing committed private `research/dev-corpus/mont/bignum_madd_dev_n4.S`
and `bignum_montmul_dev_n4.S` .. `bignum_montmul_dev_n9.S` (no benchmark proof
file).  Positive synthetic fixtures were additionally assembled (compiler only,
scratch objects under `.bench/t11_116_21/asm/`, not committed): `9` objects
produced, `0` bytes of compiler diagnostics.

Measured report (`python3 tools/product_lattice.py --check`):

```text
product_lattice: OK (fixtures=30 recognized=16 refused=14 schedules={'comba': 2, 'independent_carry': 1, 'interleaved': 1, 'schoolbook': 12} architectures={'arm64': 15, 'x86_64': 1} kinds={'rectangular': 14, 'square': 2})
```

Key measured outcomes from the committed results JSON:

- 16 recognized: 7 synthetic rectangular + 2 synthetic square + 7 existing
  mont/madd rectangular; 14 refused with 11 distinct typed codes:
  `DuplicateTerm=1`, `IncompleteLattice=4`, `MalformedInstruction=1`,
  `MixedFamilies=1`, `NoLatticeProduct=1`, `NonContiguousFamilyIndices=1`,
  `NumericEquivalenceFailed=1`, `PartialProductWord=1`, `PositionConflict=1`,
  `UnalignedLimbAccess=1`, `UnsupportedMnemonic=1`.
- One equivalence group contains all six n=3 rectangular fixtures
  (`schoolbook_arm_n3`, `schoolbook_arm_n3_altreg`, `comba_arm_n3`,
  `independent_carry_arm_n3`, `interleaved_arm_n3`, `schoolbook_x86_n3`) with
  identical structure signature
  `250a6f98ff31729fdf1347b7126b818a58a5a5ed6cbe0c30cbd3d6d2a38e7883`.
  All six pass 16/16 exact vectors and 9/9 canonical terms.
- `research/dev-corpus/mont/bignum_montmul_dev_n4.S` and synthetic
  `schoolbook_arm_n4.S` share signature
  `b14894efb42ce864396688039cebc8f1ff012b57577546c487a5ed25917117c4`
  (embedded Montgomery product lattice = standalone 4x4 schoolbook signature);
  `bignum_montmul_dev_n4..n9` are all recognized as 4..9 rectangular
  schoolbook lattices with 16..81 terms, 16/16 exact sink vectors, and
  `output_checked=false` (stores are outside the pure product phase);
  `bignum_madd_dev_n4.S` is recognized with a 4-limb addend at indices 0..3,
  16/16 exact vectors and `output_checked=true`.
- Both square fixtures share signature
  `283a93734ac63cda23077408c93203e6e01c5f51f4d9eeec664e00fb87d69417`,
  have canonical 6 terms (3 diagonal weight 1, 3 cross weight 2; weighted
  count 9), pass 16/16 exact vectors, and differ only in recorded
  `cross_source` (`single_product_doubled` vs `two_ordered_products`).
- Schedule classes measured: all four synthetic rectangular schedules,
  alternate allocation and x86 fixture are recognized at the declared class
  (`schoolbook`, `comba`, `independent_carry`, `interleaved`); existing
  mont/madd fixtures are `schoolbook`.
- Karatsuba report: `status=certified`, 5 cases (`64/2/1`, `64/3/1`,
  `64/4/2`, `64/6/3`, `32/4/2`) all 16/16 pass, 5 invalid cases refused
  (`InvalidWidth`, `InvalidWidth`, `InvalidLimbCount`, `InvalidSplit`,
  `InvalidSplit`).

## 4. Tests and checks (actual outputs)

```text
$ tools/cap.sh --timeout 1200 6G -- python3 -m unittest tests.test_product_lattice -v
Ran 13 tests in 0.505s
OK
cap.sh: group=2139910 rc=0 sampled_group_peak_rss_kb=24324 max_process_vmhwm_kb=26728 elapsed_s=0.548

$ tools/cap.sh --timeout 1200 6G -- python3 tools/product_lattice.py --check
product_lattice: OK (fixtures=30 recognized=16 refused=14 schedules={'comba': 2, 'independent_carry': 1, 'interleaved': 1, 'schoolbook': 12} architectures={'arm64': 15, 'x86_64': 1} kinds={'rectangular': 14, 'square': 2})
cap.sh: group=2139982 rc=0 sampled_group_peak_rss_kb=26424 max_process_vmhwm_kb=27808 elapsed_s=0.238

$ tools/cap.sh --timeout 1200 6G -- python3 tools/product_lattice_fixtures.py --check
product_lattice_fixtures: OK (23 fixtures)
cap.sh: group=2140028 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.035

$ tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 408 tests in 53.341s
OK (skipped=1)
cap.sh: group=2176731 rc=0 sampled_group_peak_rss_kb=526596 max_process_vmhwm_kb=505008 elapsed_s=53.420
```

The earlier full-suite run before refreshing the TODO-byte-derived reports had
4 failures in `test_lifecycle_perf_receipt` and
`test_performance_ambitions_report`; after regenerating those committed reports
with `tools/lifecycle_perf_receipt.py` and
`tools/performance_ambitions_report.py`, the full suite passed as shown.  A
later rerun after adding this receipt file had one unrelated timing-sensitive
failure in `test_bounded_parallel` (`max_active` 1 < 2); rerunning that test
alone passed (`Ran 1 test in 4.240s`, `OK`).

Repository checks (verbatim summaries):

```text
$ python3 tools/receipt_lint.py --self-test
receipt_lint self-test ok: 11 cases

$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)

$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=59 measured_kernel_sessions=2700 measured_elapsed_s=104837.710 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md

$ python3 tools/coverage_frontier.py --check
coverage_frontier: OK (total=898 accepted=279 unsupported=619 classified=619 capabilities=9)

$ python3 tools/lifecycle_perf_receipt.py --check
lifecycle_perf_receipt: check=ok runs=3 stages=10 json=research/axis-a/lifecycle-perf-receipt.json md=research/axis-a/lifecycle-perf-receipt.md

$ python3 tools/performance_ambitions_report.py --check
performance_ambitions_report: check=ok metrics=6 kernel_startup=gap, exact_certificate=achieved_stretch, relationship_discovery=achieved_initial, peak_memory=gap, end_to_end_sealed=gap, multi_task_throughput=gap

$ python3 tools/arith_boundary.py --check
arith_boundary: refusals=0
arith_boundary: check=ok

$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0

$ python3 tools/frozen_artifact.py verify
verify=ok artifacts=2 store=research/sealed/artifacts

$ sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)

$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

## 5. Blob sizes and honesty

Staged new/changed blobs before the receipt (AGENTS §7b check) were all well
under 8,388,608 bytes; largest new blobs:

```text
214953 research/receipts/xcii742-product-lattice-results.json
66069  tools/product_lattice.py
20359  tests/test_product_lattice.py
16331  tools/product_lattice_fixtures.py
```

Limits and honest blockers:

- This is a **standalone prototype**, not constructor integration. It emits no
  proof text, does not mint kernel proofs, and does not touch the Rust emitter
  (`src/tools/emit.rs`, `src/tools/arith_derive/**`) or OCaml bridges
  (`tools/bridge_mul.ml`, `tools/bridge_cmul.ml`, `tools/bridge_fwd_mont.ml`).
  **Named integration blocker:** the prototype's Python decoded-effect IR is
  not wired to the Rust relationship/arithmetic-derive pipeline or the OCaml
  bridge constructors, so no new routine is admitted and no proof is produced.
- **Migration plan:** (1) adapt the existing decoded instruction/effect stream
  in the Rust emitter/decoder (`src/tools/instruction_effect.rs` /
  `arith_derive` relational IR) to the typed product-lattice IR; (2) route the
  recognised `rectangular`/`square` signature and schedule class into
  constructor-specific proof templates instead of routine-specific text;
  (3) keep the typed refusals as fail-closed route classifications; (4) only
  then add the mandatory `src/**` refreeze/identity protocol and a kernel
  replay/checked demo; none of that is claimed here.
- The decoders cover only the small typed subset used by the committed dev
  fixtures (ARM64 and x86_64); other instructions/ABIs are refused as
  unsupported/malformed rather than approximated. Numeric equivalence is
  evaluated on the decoded instruction semantics in Python (exact integers),
  not by executing hardware or running the kernel; synthetic fixtures were
  only compiler-assembled (no objects committed).
- Schedule classes are declared structural features (`row_major`,
  `diagonal_major`, `independent_partials`) with a fixed priority, not a claim
  about a particular upstream implementation; a schedule that is both
  row-major and diagonal-major (some compact square orders) is classified
  `comba` by that declared priority.
- No human proof file was accessed or listed (`proof-consultations.jsonl`
  remains 0 lines); no benchmark proof file was read; no reserve target spent;
  no coverage, admission, soundness, reserve or HOL/kernel-speed claim is made.
