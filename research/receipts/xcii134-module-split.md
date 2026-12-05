# XCII.134 — split `arith_derive` by responsibility, with a checker that does not import the engine (T11.22.12)

**Task.** `src/tools/arith_derive.rs` had grown to 11,045 lines. The review asked
for separated responsibilities and a small, auditable certificate checker that
does not depend on the inference engine.

**Outcome.** The module is now a directory of seven submodules behind an
unchanged facade. `check.rs` holds only the certificate data and
`EliminationCertificate::check`; it imports `expr`, and `expr` imports only
`exact_int` (plus the proof IR's `CarryEncoding`). A new
`tests/checker_independence.rs` fails if the checker names `lift`, `sum`,
`defect`, `eliminate`, or `emit`, or reaches them over the `use super::` module
graph. Behaviour is unchanged: all six anchors are byte-identical, the full suite
passes (1,217 passed, 0 failed), and clippy `-D warnings` is clean. `emit.rs` was
not touched and no HOL build ran.

---

## 1. Environment

`free -g` before the work (recorded, as required):

```
               total        used        free      shared  buff/cache   available
Mem:             125          32          53           0          39          92
Swap:            125          33          92
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          33          55           0          37          92
Swap:            125          32          92
```

Cap = `min(12 G, available/3) = min(12 G, 92/3 G) = 12 G`, so every build, test,
clippy and emit ran through `tools/cap.sh 12G --` (emits used `--timeout 300 4G`).
Disk stayed above the 3 GB floor:

```
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  160G  88% /mnt/1tb_kingston
```

No network, no HOL rebuild, no proof ran.

---

## 2. File layout

```
src/tools/arith_derive/
  mod.rs        the module documentation, the `mod` declarations, `pub use`
                re-exports, and the in-file unit tests
  exact_int.rs  signed arbitrary-precision integers (no internal dependency)
  expr.rs       typed expressions, products, indexed sums, substitution,
                the linear form `LinearEquation`, channel invariants
  lift.rs       machine-state lifter: carry recurrences, SSA versions, state
                effects, widening pairing, `WideningShape`
  eliminate.rs  composition and exact elimination, the elimination certificate
                construction, and the outer-loop composition
  sum.rs        certified loop domain, symbolic summation, telescoping binding,
                proposition/obligation evidence
  defect.rs     transition difference, residual reduction, correction solver,
                overflow/range elimination
  check.rs      the certificate data (`CertificateEquation`, `CertificateTerm`,
                `SideCondition`, `CertificateError`, `EliminationCertificate`)
                and `EliminationCertificate::check` only
```

`mod.rs` re-exports every submodule (`pub use expr::*;`, …), so
`use crate::tools::arith_derive::*` and the explicit imports in
`tests/tools_arith_derive.rs` are unchanged. `src/tools/emit.rs` was not edited.

### 2.1 Line counts

| file | before | after |
|---|---:|---:|
| `src/tools/arith_derive.rs` | 11,045 | — (removed) |
| `src/tools/arith_derive/check.rs` | — | 294 |
| `src/tools/arith_derive/defect.rs` | — | 1,595 |
| `src/tools/arith_derive/eliminate.rs` | — | 2,236 |
| `src/tools/arith_derive/exact_int.rs` | — | 320 |
| `src/tools/arith_derive/expr.rs` | — | 1,505 |
| `src/tools/arith_derive/lift.rs` | — | 2,078 |
| `src/tools/arith_derive/mod.rs` | — | 389 |
| `src/tools/arith_derive/sum.rs` | — | 2,740 |
| **total (module tree)** | **11,045** | **11,157** |

The +112 lines are the seven module headers, the explicit import blocks, and the
facade declarations/re-exports. The code itself was moved, not rewritten.

### 2.2 What moved where

The split is a mechanical slice at item boundaries; the only code relocations
that were needed to keep `expr` a base are:

- `RegionWrites::from_body` and `CarryValue::from_term` moved from `expr` to
  `lift` (they name the lifter's `Arch`, `WideningShape`, `Step`, `CarryTerm`);
- `LIMB_BITS`, `split_version`, and `MultiChannelInvariant` /
  `MultiChannelRefusal` moved to `expr` (they are expression-layer values);
- private items referenced across a boundary were widened to `pub(crate)`
  (`ExactInt::{is_one,is_minus_one,div_exact,gcd}`,
  `BasePoly::{divide_exact,div_exact_poly}`, `BodyLift` and its fields,
  `RegionWrites` fields, `ObligationId`'s tuple field,
  `CertificateEquation::{from_relation,to_relation}` plus a handful of helper
  functions).

---

## 3. The checker and its independence test

`check.rs` is 294 lines. It imports exactly:

```rust
use super::expr::{
    BasePoly, LinearEquation, ProductSemantics, ProductTerm, Quantity, SignedProductSign,
};
```

`expr.rs` imports only `super::exact_int::ExactInt` and
`crate::tools::proof_ir::CarryEncoding`. There is no path
`check → expr → lift/sum/defect/eliminate`.

`tests/checker_independence.rs` performs four assertions:

1. `the_checker_source_never_names_an_inference_module` — after stripping
   `//` and `/* */` comments, the word-boundary tokens `lift`, `sum`, `defect`,
   `emit`, `eliminate` do not occur in `check.rs` (`Summation` does not match
   `sum`);
2. `the_checker_only_imports_expr_and_exact_int` — every `use super::<name>` in
   `check.rs` names `expr` or `exact_int`;
3. `the_facade_declares_the_checker_and_its_basis` — `mod.rs` declares all seven
   submodules;
4. `the_module_graph_has_no_path_from_the_checker_to_the_inference_engine` —
   builds the graph over the `use super::` edges of all seven modules and asserts
   no node in `{lift, eliminate, sum, defect}` is reachable from `check`.

```
$ cargo test --offline --test checker_independence
running 4 tests
test the_checker_source_never_names_an_inference_module ... ok
test the_checker_only_imports_expr_and_exact_int ... ok
test the_facade_declares_the_checker_and_its_basis ... ok
test the_module_graph_has_no_path_from_the_checker_to_the_inference_engine ... ok
test result: ok. 4 passed; 0 failed; 0 ignored
cap.sh: group=1846725 rc=0 sampled_group_peak_rss_kb=4315188 max_process_vmhwm_kb=3118156
```

**This is not a true dependency-boundary proof.** It is a lexical check plus a
`use super::` graph assertion. Rust still links one crate, so a type-level
reachability could survive; and the checker shares `ExactInt`/`BasePoly` with the
engine by construction (see §6).

---

## 4. Six anchors byte-identical

`emit` and `emit_x86` rebuilt after the split, then all six anchors re-emitted
from `.bench`, one capped process at a time:

```
$ sha256sum .bench/xcii134/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   (377206 B)
```

All six match the published identities and byte counts. No accepted emission
changed.

---

## 5. Test and clippy tails

```
$ tools/cap.sh --timeout 3000 12G -- cargo test --offline
     Running unittests src/lib.rs
running 437 tests
test result: ok. 437 passed; 0 failed; 0 ignored
...
     Running tests/tools_arith_derive.rs
test result: ok. 89 passed; 0 failed; 0 ignored
     Running tests/axis_a_ledger.rs
test result: ok. 7 passed; 0 failed; 0 ignored
...
   Doc-tests tekmerion
running 9 tests
test result: ok. 8 passed; 0 failed; 1 ignored
cap.sh: group=1849316 rc=0 sampled_group_peak_rss_kb=9558160 max_process_vmhwm_kb=2614768
```

Aggregate over the 103 result lines: **1,217 passed, 0 failed, 7 ignored**; rc =
0; no `FAILED` line and no `panicked at`. The 43 library/bin binaries plus 59
integration binaries plus doctests all pass. `accepted_count_matches_the_verdict_csvs`
passes, so the ledger is untouched at **253**.

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.33s
cap.sh: group=1861356 rc=0 sampled_group_peak_rss_kb=2076008 max_process_vmhwm_kb=1035972
```

rc = 0, no warning.

---

## 6. What remains

- **The checker still shares `ExactInt` and `BasePoly` with the engine.** The
  split makes the checker's *module* dependencies small and auditable, but it
  does not give the checker a separately proved arithmetic refinement. A
  refinement theorem connecting `EliminationCertificate::check`'s replay to the
  certificate's denotation is outstanding.
- **The independence test is lexical/graph-based, not a true dependency-boundary
  proof**, as stated in §3; it catches the intended regression, not every
  possible reachability.
- **The outer-loop composition lives in `eliminate.rs`**, not a separate module;
  it is composition, but that file is still 2,236 lines.
- **No proof ran.** The split changes no rendered text; the six anchors are the
  behavioural evidence, and no evaluator or HOL build was invoked.

---

## 7. Diff

```
 CHANGELOG.md                        |    22 +
 TODO.md                             |    16 +-
 src/tools/arith_derive.rs           | 11045 ----------------------------------------------
 src/tools/arith_derive/check.rs     |   294 ++
 src/tools/arith_derive/defect.rs    |  1595 ++++++++
 src/tools/arith_derive/eliminate.rs |  2236 +++++++++++
 src/tools/arith_derive/exact_int.rs |   320 ++
 src/tools/arith_derive/expr.rs      |  1505 ++++++++
 src/tools/arith_derive/lift.rs      |  2078 ++++++++++
 src/tools/arith_derive/mod.rs       |   389 ++
 src/tools/arith_derive/sum.rs       |  2740 ++++++++++++++
 tests/checker_independence.rs       |   172 +
 12 files changed, 11364 insertions(+), 11048 deletions(-)
```

`src/tools/emit.rs`, `src/bin/*`, the ledger/aggregates, `REPORT.md`, README,
and tags were not touched. `.bench/**` holds only the git-ignored anchor outputs
and the splitter script.
