# XCII.94 — Structural provenance independence (graph check; crate split planned)

**Tasks:** T10.7.3.
**Base:** `staging` at `8032447` (clean, pushed). This receipt is committed by the
XCII.94 commit on `staging`.
**Scope:** `tests/provenance_dependency.rs`, this receipt, `TODO.md`,
`CHANGELOG.md` `[Unreleased]`. **No `src/` file is changed by the commit.** A
temporary probe in `src/tools/proof_ir.rs` is recorded in §4 and was reverted.
No ledger/aggregates, `.bench/`, evaluator/setup/objects, README or tags were
touched.

## 1. Resource record

Before the runs:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          20           2           0         101         105
Swap:            125           0         125
```

Cap = min(12 G, available/3 = 35 G) = **12 G**. Every build/test/clippy command
ran through `tools/cap.sh 12G -- …`, one at a time. No HOL build was performed.

## 2. What the lexical guard does not establish

`tests/provenance_independence.rs` (T8.5.2) strips comments from a fixed list of
construction files and fails if executable text contains `provenance_tokens`,
`token_run`, `token_coverage`, `lcs_coverage` or `provenance::`. That is a
*lexical* check over a hand-maintained file list. It does not establish that the
construction subsystem cannot *reach* provenance through a module it imports:
a construction module can call a helper in another file, and only the helper
would spell the metric. The review asked for the separation to be structural:
enforced now by a dependency-graph check, and durably by a crate boundary.

This receipt lands the graph check and records the crate-split plan. It does
**not** perform the split; §6 states that decision explicitly.

## 3. The graph check — `tests/provenance_dependency.rs`

### 3.1 Rules

The test parses the crate's module graph directly from source. It adds no
dependency.

* **Nodes.** Modules declared from `src/lib.rs` (the six top-level modules),
  the file-backed `mod name;` declarations throughout `src/**`, and each
  `src/bin/*.rs` as its own crate root named `bin::<stem>`. Inline
  `mod tests { … }` blocks are not files and are not separate nodes. The
  `#[path = "…"]` attribute is honoured relative to the declaring file, which
  attaches:
  * `src/tools/shape.rs` → `tools::emit::shape`,
  * `src/tools/mod_loop_templates.rs` → `tools::emit::mod_loop_templates`,
  * `src/tools/engine.rs` → `tools::disasm::engine`.
* **Edges.** For every module, `parent → child` for each file-backed `mod`
  declaration (a child's public surface is reachable from its parent), and every
  `crate::…` / `tekmerion::…` path in the module's (comment-stripped) source,
  resolved to the longest known module prefix. Scanning every occurrence, not
  only `use` statements, matters: `src/tools/residual.rs` reaches
  `tools::verdict` through inline `crate::tools::verdict::EXCEPTION_MARKER` /
  `VERDICT_MARKER` in expressions, with no `use` line. A `use`-only scan would
  have missed that edge.
* **Construction roots.** As required: `tools::emit`, `tools::proof_ir`,
  `tools::shift_ir`, `tools::lowering`, `tools::mod_loop_templates`,
  `tools::closed_loop`, `tools::residual`, `tools::derive`, `tools::shape`,
  `bin::residual_loop`. The short names `tools::shape` and
  `tools::mod_loop_templates` are resolved by their unique `::name` suffix to
  `tools::emit::shape` and `tools::emit::mod_loop_templates`; an ambiguous or
  missing root is a hard panic, never a silent pass.
* **Exposing modules.** A node is forbidden if it is `tools::provenance`, or if
  any of its **public** item lines mentions `provenance_tokens`, `token_run`,
  `token_coverage` or `lcs_coverage`.
  * The lexical guard's fifth needle, `provenance::`, is represented
    structurally by the explicit module `tools::provenance`. It is *not* used as
    a bare substring because `episteme::provenance` is an unrelated module whose
    public re-export line (`pub use provenance::{…}`) contains `provenance::`
    but exposes no token metric. A bare-substring rule would flag it wrongly.
  * A path in a string literal also creates an edge. The scan therefore
    over-approximates reachability (conservative: it can report a false
    positive, never hide a real path). Like the lexical guard, it scans whole
    files including `#[cfg(test)]` modules.
* **Check.** Breadth-first search from every root; the first forbidden node
  yields the *shortest offending path* (`emit -> helper -> provenance`), which
  the assertion prints. `max_hops = Some(1)` restricts the search to direct
  dependencies for the negative control.

### 3.2 Actual closure on the real graph

The positive control prints the closure under `--nocapture`:

```text
construction closure (20 modules): {"bin::residual_loop", "tools::closed_loop",
"tools::config", "tools::derive", "tools::disasm", "tools::disasm::engine",
"tools::emit", "tools::emit::mod_loop_templates", "tools::emit::shape",
"tools::freeze", "tools::guard", "tools::inline_answer", "tools::instrument",
"tools::json", "tools::lowering", "tools::proof_ir", "tools::residual",
"tools::sha256", "tools::shift_ir", "tools::verdict"}
positive control: transitive violation = None
```

`tools::provenance` is **not** in the closure and no closure member is exposing.
The parser also proves it can follow real multi-hop and `#[path]` structure:
`tools::emit -> tools::disasm -> tools::disasm::engine` and
`tools::emit -> tools::json` are asserted directly.

The closure reaches `tools::guard -> {tools::freeze, tools::config}` (through
`guard::verify_freeze`/`sealed_policy` in production code) and
`tools::residual -> tools::verdict` (the two marker constants). None of these
exposes provenance; they matter for the crate-split plan in §6.

### 3.3 Controls

**Negative control** (synthetic graph, built in the test):
`emit -> helper -> provenance`, with `provenance` marked exposing.

```text
negative control: transitive path = Some(["emit", "helper", "provenance"])
negative control: one-hop result = None
```

So the checker reports the two-hop violation, and a checker that looked only one
hop would miss it. The test also asserts that a *direct* `emit -> provenance`
edge is still caught by the one-hop check, so the `None` above is not an
accidental inability to find anything.

**Positive control** (real graph): `positive control: transitive violation =
None`; the test passes only while that holds. If the real graph were to violate
the rule, the panic names the exact path and the test fails — the assertion is
not weakened to hide a finding.

**Exposure predicate control:** `pub fn` lines naming `lcs_coverage` or
`token_run` are exposing; a private helper is not; `episteme::provenance`'s
`EvidenceStore` is not (it has no token metric).

## 4. Deliverable C — the check is not vacuous

Green run on the unmodified tree:

```text
$ cargo test --offline --test provenance_dependency
running 3 tests
test the_checker_detects_a_multi_hop_violation ... ok
test the_exposure_predicate_is_not_vacuous ... ok
test the_real_construction_closure_does_not_reach_provenance_measurement ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Temporary probe (not committed). Inserted after `use std::fmt;` in
`src/tools/proof_ir.rs`:

```rust
use crate::tools::provenance; // TEMPORARY T10.7.3 probe — reverted before commit
```

Result:

```text
test the_real_construction_closure_does_not_reach_provenance_measurement ... FAILED
thread '…' panicked at tests/provenance_dependency.rs:530:9:
the construction path reaches provenance measurement: tools::proof_ir -> tools::provenance
offending path (1 hops): ["tools::proof_ir", "tools::provenance"]
test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
```

The probe was reverted with `git checkout -- src/tools/proof_ir.rs`; `git status`
then showed only the untracked `tests/provenance_dependency.rs`. The probe edge is
itself direct; the *multi-hop* sensitivity is established by the §3.3 negative
control, not by this probe.

## 5. Non-regression

```text
$ cargo test --offline
… test result: ok. 4 passed; 0 failed; 1 ignored; …   (doc-tests; all targets green)
cap.sh: group=252105 rc=0 … max_process_vmhwm_kb=232840

$ cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile …
cap.sh: group=252029 rc=0 … max_process_vmhwm_kb=28944
```

No `src/` file differs from `8032447`; emitted answers and accepted emissions are
untouched. T10.7.3 is **not** closed because the durable crate boundary is only
planned here.

## 6. Deliverable B — the crate-boundary plan (not performed)

**Decision: do not perform the split in this task.** The move touches every
construction file, every `crate::tools::…` path inside them, the workspace
layout, and the publish order. The 249 accepted emissions must not be put at
risk for a refactor that the graph check already enforces at source level. The
split is scheduled as its own task, gated by `cargo test --offline` and this
graph test at every step.

### 6.1 Target crates and ownership

| Crate | Owns | Depends on |
|---|---|---|
| `tekmerion-core` (new) | `json`, `sha256`, `markers` (the two verdict constants) | `sha2` only |
| `tekmerion-policy` (new) | `guard`, `freeze`, `config` | `tekmerion-core`, `sha2` |
| `tekmerion-construct` (new) | `emit` (+`shape`, `mod_loop_templates`), `proof_ir`, `shift_ir`, `lowering`, `closed_loop`, `residual`, `derive`, `disasm` (+`engine`), `inline_answer`, `instrument` | `tekmerion-core`, `tekmerion-policy` |
| `tekmerion` (main) | everything else, including `provenance`, `verdict`, all `src/bin/*` | core, policy, construct |

The durable guarantee is a Cargo property: `tekmerion-construct` has **no
dependency edge** (direct or transitive) to the crate that contains
`tools::provenance`. It cannot name the metric because the item is not in its
dependency graph, not because a text scan forbids it.

**Who owns `Json` / `sha256`.** A new neutral `tekmerion-core` owns them, not
`tekmerion-construct`. Both are shared: `json` is used by construction (`emit`,
`guard`) *and* non-construction modules (`config`, `freeze`, `challenge`,
`fcdist`, `sealed_court`, `todo_inventory`, `trace_conformance`,
`trust_cutset`, and the binaries) and by `provenance_tokens`; `sha256` is used by
`disasm` *and* `freeze`, `instrument`, `refcheck`, `todo_inventory`, and
`provenance_tokens`. Putting them in `tekmerion-construct` would force the
provenance side to depend on the construct crate — directionally safe for the
information-flow rule, but it would make "construct" the foundation and invert
the intended layering. A neutral core crate avoids both
`tekmerion-construct → tekmerion` and `tekmerion → tekmerion-construct` becoming
load-bearing for the invariant.

**Why `guard`, `freeze`, `config` are a separate policy crate.** They form a real
production cycle today: `guard::verify_freeze`/`sealed_policy` calls
`freeze`/`config`, while `freeze` and `config` import `guard::{Refused, Result,
is_hex40, valid_tag}`. Cargo forbids a dependency cycle, so they must live in one
crate. `emit` needs `guard::{ModeArgs, policy_from_args, repo_root, take_value,
GuardPolicy, Refused}`, so the triad is on the construction path. Isolating it as
`tekmerion-policy` keeps release/sealing code out of `tekmerion-construct` while
satisfying the cycle and keeping construction provenance-free.

**Why the two verdict constants go to core.** `residual` needs only
`verdict::VERDICT_MARKER` and `verdict::EXCEPTION_MARKER`, not `adjudicate`.
Moving the constants to `tekmerion-core::markers` (with `verdict` re-exporting
them) lets `residual` depend on core instead of pulling the whole acceptance
authority, `verdict`, into the construct crate. `verdict` and `adjudicate` stay
in main; `bin::residual_loop` depends on both main and construct.

### 6.2 Public surface of `tekmerion-construct`

The surface is exactly what external callers use today:

* `emit::{run_arm, run_x86}` plus the error/conclusion types the binaries and
  main re-export (`EmitError`, `Conclusion`, `Spec`, `VarArith`, …).
* `closed_loop::{measure_from_residual, merge_residual_terms, run_loop,
  shuffled_search_control, Candidate, Outcome, Prover, ResidualMeasure,
  ResidualTerms, Trajectory, TrustLedger}` (used by `bin/residual_loop`).
* `residual::{classify_goal, parse_capture_output, refine_from_typed_residual,
  select_typed_conjunct, split_conjuncts, Residual, ResidualContext, Symbol,
  TypedRefinement}` (used by `bin/residual_loop`).
* `derive`, `proof_ir`, `shift_ir`, `lowering`, `disasm`, `inline_answer`,
  `instrument` as reachable through main's `tools` re-exports.

Main keeps `pub use tekmerion_construct::{emit, proof_ir, shift_ir, lowering,
closed_loop, residual, derive, disasm, inline_answer, instrument};` (and the
policy/core re-exports) in `src/tools/mod.rs`, so every existing
`tekmerion::tools::…` path in `src/bin` and the integration tests compiles
unchanged. Bins remain in main.

### 6.3 Migration order (each step gated by `cargo test --offline` and `tests/provenance_dependency.rs`)

0. **Precondition (this commit).** Graph test green on the single-crate tree.
1. **`tekmerion-core`.** Create the crate; move `json.rs`, `sha256.rs`, add a
   `markers` module holding `VERDICT_MARKER`/`EXCEPTION_MARKER`. In main,
   replace `pub mod json; pub mod sha256;` with `pub use tekmerion_core::{json,
   sha256};` and have `verdict` re-export the markers. Gate.
2. **`tekmerion-policy`.** Create the crate; move `guard`, `freeze`, `config`.
   Rewrite their intra-set paths (`crate::tools::guard` → `crate::guard`);
   `crate::tools::json`/`sha256` → `tekmerion_core::…`. Main re-exports the three
   modules. Gate.
3. **`tekmerion-construct`, leaves.** Move `proof_ir`, `lowering`, `derive`,
   `disasm` (+`engine`), `instrument`, `inline_answer`, rewriting
   `crate::tools::*` to `crate::*`/core/policy as appropriate. Main re-exports
   them. Gate.
4. **`tekmerion-construct`, mutually recursive group.** Move `emit` (+`shape`,
   `mod_loop_templates`), `shift_ir`, `residual`, `closed_loop` **together**:
   `emit ↔ shift_ir` and `{emit, shift_ir} ↔ residual` are mutual, and
   `closed_loop ↔ residual` is mutual through tests, so they cannot be split
   across crates. Gate.
5. **Boundary test.** Replace/augment the source scan with a Cargo-boundary
   assertion: parse the workspace manifests (no dependency) and assert that
   `tekmerion-construct` declares no dependency on `tekmerion` (or any crate that
   contains `provenance`), and that `cargo tree -p tekmerion-construct` has no
   `tekmerion` node. Move the source scanner into `tekmerion-construct`'s own
   tests so it keeps guarding intra-crate paths. Keep `bin::residual_loop` in the
   graph roots and assert it still cannot reach provenance.
6. **Release.** Workspace path dependencies carry versions; publish in the order
   core → policy → construct → main; extend the release gate (`T10.9.1`) to the
   four crates.

At no step may the graph test regress from green to red except at the
*deliberate* boundary-test migration in step 5, which replaces the check rather
than deleting it.

## 7. Honest status

* **Done:** the transitive module-dependency check (`tests/provenance_dependency.rs`)
  with a negative control that fails a one-hop implementation, a non-vacuous
  exposure predicate control, and a positive control on the real graph. The real
  construction closure is 20 modules and contains no provenance measurement.
  Non-regression: `cargo test --offline` and clippy `-D warnings` both pass.
* **Not done:** the crate split. It is planned in §6 and deliberately deferred
  (§6 opening). `T10.7.3` is therefore `[~]`, not `[x]`.
* **Limits of the check (stated so it is not over-claimed):** it is a
  source-level over-approximation. It follows file-backed `mod` declarations,
  `#[path]`, and every textual `crate::`/`tekmerion::` path; it does not model
  macro expansion, re-export aliasing through a type, or paths assembled from
  strings (which it conservatively still counts if written as a literal). The
  durable guarantee is the Cargo boundary, not this scan.
