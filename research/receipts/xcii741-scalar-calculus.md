# XCII.741 — T11.116.20 shared scalar arithmetic calculus

T11.116.20 (P1). This receipt records the shared typed scalar-arithmetic
calculus primitive layer, its reuse in existing relational-IR constructors,
the family/width/refusal/equivalence tests, before/after code metrics, the
mandatory `src/**` refreeze/identity protocol, the unchanged 279-row emission
census, and the unchanged kernel replay of an existing cmul-real fixture. No
human proof file was read or listed
(`research/axis-a/proof-consultations.jsonl` remains 0 lines), no reserve target
was spent, and no coverage, reserve or HOL/kernel speed claim is made.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, base commit `ddab9718` (this receipt precedes its commit)
- supersedes: []
- superseded_by: null

Repository state line generated with `sh tools/receipt_state.sh` before this
receipt was added:

```text
base=ddab971815a351933ce3ced2219e274051193a86 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Shared typed primitives and wiring

New module `src/tools/arith_derive/scalar_calculus.rs` (1,599 lines, 53,935
bytes, sha256 `6b838f5f4f1d758d17017b6fd11d21c628088bece2e185f24dc297bf9004a63d`)
is registered in `src/tools/arith_derive/mod.rs` and re-exported. It is
generic: no task id, routine symbol, modulus literal or machine register is a
key; every role is a decoded `Quantity`, widths are validated `ScalarWidth`
values, and symbolic moduli are `BasePoly` values.

Primitives:

- `ScalarWidth` — validated width `1..=64`, base `B = 2^bits`, limb mask and
  exact limb-range check; refuses zero width and widths above 64.
- `LocalLimbProductCarry` — the local relation
  `left * right + addend + carry_in = result + B * carry_out`
  (`a_i b_j + s + k = r + B k'`); optional addend `s` and carry-in `k`;
  squaring is admitted (`left == right`); distinct-role validation; lowers
  through the canonical `ProductAccumulator` relational IR; exact concrete
  evaluation/checking with out-of-width and `u128` overflow refusal.
- `WeightedLimbReconstruction` and `LimbSplit` — weighted limb reconstruction
  `result = Σ B^e * limb` with duplicate-exponent refusal and exact evaluation,
  and the carry split `total = low + B * high` lowering to both the canonical
  `CarryRecurrence` and weighted reconstruction.
- `carry_recurrence` — typed single-step carry/borrow recurrence exposed
  through the shared primitive.
- `PositionalLimbSum` — symbolic positional sum around `WeightedLimbSum`,
  now consumed by the `weighted_sum` constructor.
- `CarryTelescope` — consecutive linked carry-chain composition; validates
  step widths, consecutive exponents and `k'_j = k_{j+1}` links, builds the
  telescoped aggregate
  `Σ B^{e_j}(a_j b_j + s_j - r_j) + B^{e_0} k_0 - B^{e_last+1} k_last' = 0`,
  replays it against the weighted sum of local equations, and returns the
  written-limb weighting `result_reconstruction`.
- `QuotientRemainder` — `value = modulus * quotient + remainder` lowering via
  canonical `ModularCongruence`, with canonical remainder and overflow checks.
- `ConditionalCorrection` and `CorrectionBranch` — `raw = corrected +
  modulus * borrow` plus the `borrow = 0` keep and `borrow = 1` subtract branch
  equations; concrete branch checking and `raw < 2*modulus` refusal.
- `ScalarRefusal` — typed refusal enum covering zero/too-large width, empty or
  duplicate roles, out-of-range limbs, `u128` overflow, duplicate exponents,
  empty steps, non-consecutive exponents, mismatched carry links, telescope
  replay mismatch, zero modulus, out-of-range remainder/correction and
  concrete-evaluation mismatch.

Existing constructors refactored to consume the shared primitives:

- `src/tools/arith_derive/weighted_sum.rs` (`+5` lines): `definition_ir` now
  builds through `PositionalLimbSum::new(...).relational_relation()`.
- `src/tools/arith_derive/montgomery.rs` (`+7` lines): truncation and product
  splits use `LocalLimbProductCarry`; low-word recurrence uses
  `carry_recurrence`; accumulator and modulus splits use `LimbSplit`.
- `src/tools/arith_derive/relational_ir.rs` is unchanged (2,119 lines).

The integration test `tests/t11_116_20_scalar_calculus.rs` (407 lines, 13,935
bytes, sha256 `afbe417049d83220feb3c7a9d2e521c42489478ee13f1fcf0546fed941b44cef`)
instantiates the same primitives for `cmul`, `cmadd`, `madd`, `tomont`,
`montmul` and `montsqr` at widths 32 and 64 using generic decoded role names,
builds linked multi-step carry telescopes, checks exact evaluation and refusal
cases, and verifies equality with the existing `ProductAccumulator`,
`WeightedSumGhost`, `EntryCancellation`, `FirstLimbComposition` and
`ModularCongruence` derivations.

## 2. Before/after code metrics and reuse counts

Reproducible tool: `tools/scalar_calculus_metrics.py` (216 lines, sha256
`5ece30effe5e65aa90134321fd5927a77cbbb05ddb43e8390bd39a7f0f48762c`), comparing
committed refs `595bcd3d5d3ad18ab2f6aee47af9fb65055a5c30` (before) and
`74d9c2a87f0063a2ac5c735c1d7dad476eef16b6` (code consolidation). Committed
output: `research/receipts/xcii741-scalar-calculus-metrics.json` (8,091 bytes,
sha256 `da21455d63f7785098f2450c6888d26ab557a66018cc7dc6a8b2e225dcf80fae`).

Measured deltas:

```text
src/tools/arith_derive/scalar_calculus.rs   0 -> 1599 lines (+1599, 53,935 bytes)
src/tools/arith_derive/mod.rs             574 ->  576 lines (+2, 22,185 bytes)
src/tools/arith_derive/weighted_sum.rs   1719 -> 1724 lines (+5, 69,813 bytes)
src/tools/arith_derive/montgomery.rs     2638 -> 2645 lines (+7, 104,936 bytes)
src/tools/arith_derive/relational_ir.rs  2119 -> 2119 lines (+0)
tests/t11_116_20_scalar_calculus.rs         0 ->  407 lines (+407, 13,935 bytes)
consolidated modules (mod + weighted_sum + montgomery) 4931 -> 4945 lines (+14)
shared module public declarations/methods: 65 (see metrics JSON list)
reuse call sites: montgomery.rs +5, weighted_sum.rs +1; scalar_calculus imports 1 each
```

Measured capped session costs (one heavy process at a time, 16G build/test cap
or appropriate cap; no cap fired):

```text
release build: cap.sh group=2054898 rc=0 sampled_group_peak_rss_kb=2926728 max_process_vmhwm_kb=2936752 elapsed_s=85.931
debug build:   cap.sh group=2058521 rc=0 sampled_group_peak_rss_kb=3214256 max_process_vmhwm_kb=3230352 elapsed_s=19.232
census:        cap.sh group=2060853 rc=0 sampled_group_peak_rss_kb=336460 max_process_vmhwm_kb=190472 elapsed_s=257.968
cargo test:    cap.sh group=2075293 rc=0 sampled_group_peak_rss_kb=481228 max_process_vmhwm_kb=441064 elapsed_s=55.429
kernel replay: cap.sh group=2070514 rc=0 sampled_group_peak_rss_kb=40124 max_process_vmhwm_kb=6216 elapsed_s=74.214
python tests:  cap.sh group=2116191 rc=0 sampled_group_peak_rss_kb=520840 max_process_vmhwm_kb=501156 elapsed_s=52.817
```

No proof-cost comparison is claimed: the proof texts and emitted answer bytes
are unchanged (§4–§5), and no new kernel proof was generated.

## 3. Tests (actual outputs)

Rust, capped 16G, one job/test thread:

```text
$ tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --lib scalar_calculus
running 9 tests
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 1130 filtered out; finished in 0.00s
cap.sh: group=2010215 rc=0 sampled_group_peak_rss_kb=3600080 max_process_vmhwm_kb=3655144 elapsed_s=66.326

$ tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --test t11_116_20_scalar_calculus
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=2031780 rc=0 sampled_group_peak_rss_kb=28004 max_process_vmhwm_kb=146288 elapsed_s=0.361

$ tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --lib arith_derive
test result: ok. 459 passed; 0 failed; 0 ignored; 0 measured; 680 filtered out; finished in 2.91s

$ tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --test tools_arith_derive --test checker_controls --test xcii364_mont_discovery
tools_arith_derive/checker_controls: 186 passed; 0 failed
xcii364_mont_discovery: 15 passed; 0 failed

$ tools/cap_cargo.sh --timeout 1800 16G -- cargo clippy --all-targets --offline -- -D warnings
Finished `dev` profile [unoptimized] target(s) in 21.65s; rc=0

$ tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --no-fail-fast
all lib/integration/doc tests passed; test result: ok. 8 passed; 0 failed; 1 ignored (doc-tests); rc=0
cap.sh: group=2075293 rc=0 sampled_group_peak_rss_kb=481228 max_process_vmhwm_kb=441064 elapsed_s=55.429
```

Python, capped 6G:

```text
$ tools/cap.sh --timeout 1200 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 395 tests in 52.734s
OK (skipped=1)
cap.sh: group=2116191 rc=0 sampled_group_peak_rss_kb=520840 max_process_vmhwm_kb=501156 elapsed_s=52.817
```

## 4. Refreeze / identity protocol (`src/**` changed)

`src/tools/arith_derive/{scalar_calculus,mod,weighted_sum,montgomery}.rs`
changed, so the mandatory refreeze protocol was performed.

- Release build: `tools/cap_cargo.sh --timeout 1800 16G -- cargo build --release --offline`, rc=0.
  - Before: `target/release/emit` sha256
    `d87c42a2e8486bad5ab6fbbcf3b5dbba52288409fd3ba332d0f4e30c9f4bd87b`;
    `target/release/emit_x86` sha256
    `263912c64160d08a25dfb1f210d9b4388b497d7454502f75b6c0b5296c9d62b9`.
  - After: `target/release/emit` sha256
    `5f5d7457c9f7f2900a12ba805d06ccfdfe6ad9fc34bb311b468b0bcc92900ce4`
    (6,174,416 B); `target/release/emit_x86` sha256
    `427d5f8fbc8f57bcf00fc7b6641dac54e4ed15d856992ae6344db667355b6bcc`
    (6,320,912 B). `Cargo.lock` unchanged:
    `1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1`;
    `src/tools/emit.rs` unchanged:
    `f714791d711c3b894dfe14441ad510d4c516eb0de1e45228945cc66e4207e9ef`
    (2,038,465 B).
- Deterministic double freeze: `.bench/t11_116_20/frozen_run1.json` and
  `frozen_run2.json` byte-identical, sha256
  `a24558a38dabbee55ddcfa68acbc3dbda997294729e896f084b23f8a44a04572`;
  `research/sealed/frozen.json` identical.
- `tools/frozen_artifact.py store`/`verify` (capped 4G, rc=0): new `.xz`
  artifacts
  `research/sealed/artifacts/sha256/5f5d7457c9f7f2900a12ba805d06ccfdfe6ad9fc34bb311b468b0bcc92900ce4.xz`
  (stored 1,778,504 B, sha256
  `d3957c1674a6f8b0dcc69cf51562d7885605551f35cae60a9784c6a40a1d4a5a`) and
  `research/sealed/artifacts/sha256/427d5f8fbc8f57bcf00fc7b6641dac54e4ed15d856992ae6344db667355b6bcc.xz`
  (stored 1,806,968 B, sha256
  `63b04bbe5c208debfa0fac86979c1041d84c40674bfe42da7afc617497862a81`);
  verify `verify=ok artifacts=2 store=research/sealed/artifacts`. Both under
  8,388,608 B.
- Debug emitters rebuilt: `target/debug/emit` sha256
  `c7e0245883e31d97dcba435a7038762d30d93999c35505ba50f8196cd4331445`
  (18,826,776 B), `target/debug/emit_x86` sha256
  `b0a125d4492c7a8842679302db9dbd266f254cb703165c71c7adc7449148da12`
  (19,222,872 B).
- 279-row census refreshed (`tools/cap.sh --timeout 1800 6G -- python3
  tools/emission_census.py --tasks-file .bench/xcii700/tasks.txt
  --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest
  research/axis-a/disclosed-development-allowlist.json --out
  research/axis-a/current-emission.csv`, rc=0, cap elapsed 257.968 s):
  before/after 279 rows; `task`, `emission_path`, `emitted_sha256`,
  `audit_sha256`, `matches`, `command` changed=0; matches before/after
  `{'yes': 233, 'no': 46}`; changed fields only `compiler_revision`,
  `emitter_sha256`, `emitter_bytes_sha256`, `emitter_source_sha256` (279 each);
  compiler revision `74d9c2a87f0063a2ac5c735c1d7dad476eef16b6`; emitter source
  identity `6f1859639fdeeaed7bf8b36dcdcacee7ff20cd3893487d074ca018fadd5982ce`.
  `x86.bignum_cmadd` emitted `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`
  and `x86.bignum_madd` emitted
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`
  unchanged.
- The sealed performance gate candidate
  `research/sealed/perf-gate-candidate-incremental-dsfb.json` advanced its
  `base_ref` to `b60a91186a157b333c6f89da23e0a615e0a77def` in commit
  `6e32ed5f`.
- Construction records: no changed path
  (`scalar_calculus.rs`, `mod.rs`, `weighted_sum.rs`, `montgomery.rs`) is cited
  as evidence by any construction record; `tools/hand_choices.py --records
  research/axis-a/construction-records` remains 3 hand choices across 7 records
  (3 routine-specific hand-authored texts, 0 still-hand-supplied historical
  items; 47 derived, 5 no longer needed). `tools/evidence_dimensions.py
  --check-dimensions research/axis-a/evidence-dimensions.csv`: `rows 279`,
  `dimensions_checked 2511`, `policy_differences_recorded 0`,
  `allowed_transitions 0`, `policy_regressions 0`.

## 5. Kernel replay of existing fixture (unchanged verified output)

An existing private cmul-real fixture was re-emitted with the refrozen debug
emitter (`answer_sha256=eae4fb9e...`, 416,087 B, byte-identical to the previous
fixture answer) and kernel-replayed sequentially through
`tools/sealed_capture.sh` under 16G (no preloaded image; upstream proof
`reachable=no read=no`):

```text
$ tools/cap.sh --timeout 900 16G -- tools/sealed_capture.sh \
    --task x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT --arch x86 \
    --statement research/dev-corpus/cmul-real/query_bignum_cmul_real_x86_p384.txt \
    --library-dir .bench/t111153/lib --extra-module dev_moduli_cmul_real \
    --answer .bench/t11_116_20/x86_p384.answer \
    --object research/dev-corpus/cmul-real/bignum_cmul_real_x86_p384.o \
    --mc-name bignum_cmul_real_x86_p384_mc --exec-name P_CMUL_REAL_X86_P384_EXEC \
    --exec-ctor X86_MK_CORE_EXEC_RULE \
    --sealed-manifest research/dev-corpus/cmul-real/sealed-manifest.json \
    --cap 16G --timeout 900 --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_116_20/work_x86_p384_replay
CheckedVerdict theorem=P_CMUL_REAL_X86_P384_CORRECT conclusion_sha256=d5c56d4812d436ff64254818080f7dc2fe4838a689b8ef00b2b7d50614757df9 answer_sha256=eae4fb9e6dcc720a620a48ba1bd9b82d8db5ee1dc6ece6849072d3c4bffc930b object_sha256=fba2f67a45bfcd16c596d5216c62ccd76645b8be5ca47158f8068027ca7346d1 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=2070514 rc=0 sampled_group_peak_rss_kb=40124 max_process_vmhwm_kb=6216 elapsed_s=74.214
```

The conclusion digest and answer digest match the prior XCII.720 fixture
(`d5c56d...` and `eae4fb...`), so the verified output is unchanged.

## 6. Checks (verbatim summaries)

```text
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

$ python3 research/experiments/xcii708/report.py --check
report: OK /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.json /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.md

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

Derived-report refresh after the census/refreeze was committed in
`6d4a9c4d` and `ddab9718` (dashboard, marginal cost, lifecycle receipt,
performance ambitions, coverage frontier and XCII.708 report); the full Python
suite above was then re-run to `OK`.

## 7. Blob sizes, limits and honesty

- New/changed evidence blobs: `scalar_calculus.rs` 53,935 B;
  `tests/t11_116_20_scalar_calculus.rs` 13,935 B; `tools/scalar_calculus_metrics.py`
  6,855 B; `research/receipts/xcii741-scalar-calculus-metrics.json` 8,091 B;
  stored artifacts 1,778,504 B and 1,806,968 B — all under 8,388,608 B.
- The exact evaluator uses `u128` and therefore caps widths at 64 bits; the
  symbolic lowering still uses the `B = 2^64` positional base of the existing
  arithmetic IR. Wider limbs would need an arbitrary-precision evaluator and
  are refused rather than approximated.
- The primitives encode and replay algebraic obligations in Rust; they do not
  mint kernel proofs and introduce no axiom. This is a consolidation/refactor,
  not a coverage change.
- `LocalLimbProductCarry` and `CarryTelescope` demonstrate reuse across six
  families in tests, but full migration of the OCaml bridges
  (`tools/bridge_cmul.ml`, `tools/bridge_fwd_mont.ml`) remains future work; the
  changed Rust constructors are `weighted_sum` and `montgomery`, and the
  emitted proof text is unchanged.
- No new HOL proof was generated; the kernel replay is of an existing fixture.
  No human proof file was accessed (exposure log 0 lines). No coverage, reserve,
  admission, soundness or kernel-speed claim is made.
