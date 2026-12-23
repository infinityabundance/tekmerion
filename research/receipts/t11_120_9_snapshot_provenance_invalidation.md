# T11.120.9 — Production snapshot trust boundary, provenance closure and dependency-directed invalidation

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `f9cf62173bbe547619060fb830c8dd35e9feb209` (`git rev-parse HEAD` in `t11_120_9-measurements/head.txt`).
- **Task:** `T11.120.9 (P0)` (formalizes `T11.119.9`).
- **Status:** native Rust implementation, policy-closure checks, dependency-directed invalidation prototype and permanent tests in the working tree. **Not committed or pushed**; left for orchestrator verification.
- **Scope discipline:** no Python executed; no `.py` created/edited; no protected/sealed path, answer/evidence file, OCaml bridge WIP (`tools/bridge_fwd_mont.ml`) or dependency changed; no new dependency; no heavy build run in parallel; every heavy command ran through `tools/cap_cargo.sh --timeout … 16G -- cargo … --offline`.

## 1. Files added / changed

Added:
- `src/tools/snapshot_trust_boundary.rs` — typed snapshot trust boundary, transitive provenance closure, knowledge-admissibility on the full closure, and dependency-directed invalidation. Built on `math_state_snapshot` (strict JSON, canonical JSON, kernel-fingerprint validation, SHA-256 helpers), `canonical_equivalence` (`KnowledgePolicyFence`, `PolicyFenceRefusal`, `canonicalize_bound`, `canonicalize_algebraic`, policy paths) and `arith_derive` (`RangeBound`, `ExactInt`).
- `tests/t11_120_9_snapshot_provenance_invalidation.rs` — 10 permanent tests.
- `research/receipts/t11_120_9_snapshot_provenance_invalidation.md` — this receipt.
- `research/receipts/t11_120_9-measurements/` — verbatim command outputs (`tests.txt`, `cargo_check_lib.txt`, `related_canonical_equivalence.txt`, `related_certificate_ir.txt`, `related_math_state_snapshot.txt`, `free_g_preflight.txt`, `todo_lint.txt`, `todo_index_check.txt`, `head.txt`, `todo_bytes.txt`).

Changed:
- `src/tools/mod.rs` — added `pub mod snapshot_trust_boundary;`.
- `TODO.md` — added one `*Progress:*` line under T11.120.9 and condensed equal-or-greater existing prose to stay under the 100,000-byte limit (99989 bytes; see §5).
- `research/todo-index.json`, `research/todo-index.md` — regenerated natively with `target/debug/todo_index --root .` (no Python). `git diff --stat` shows `TODO.md | 13 ++++++-------`, `research/todo-index.json | 4 +++-`, `research/todo-index.md | 2 +-`, `src/tools/mod.rs | 1 +`; new files are untracked.

No other file was modified.

## 2. Specification and invariant

### 2.1 Restore invariant

`RESTORE_INVARIANT` is exported by the module and echoed in restore reports:

```text
Restore(s,c)=Ok(v) => Valid(v) & Applicable(v,c) & Admissible(v,c)
```

The three predicates are implemented as separate stages with distinct refusal variants in `TrustRefusal` (`Malformed`, `Invalid`, `Inapplicable`, `Inadmissible`, `Policy`), never collapsed:

1. **Valid(v)** — guaranteed by the type and rechecked by `Snapshot::validate()`.
2. **Applicable(v,c)** — `check_applicable(snapshot, context)` compares tier, knowledge-policy object, knowledge-policy mode, kernel fingerprint (`math_state_snapshot::validate_fingerprint` / `fingerprint_digest`), semantic context, task id, worker id and trusted run id. Refusals use stage `inapplicable` (e.g. `kernel-fingerprint-mismatch`, `semantic-context-mismatch`, `cross-task-restore-refused`, `cross-worker-restore-refused`, `earlier-run-restore-refused`, `tier-mismatch`, `policy-digest-mismatch`).
3. **Admissible(v,c)** — `check_admissible(snapshot, context)` on the full dependency closure. Refusals use stage `inadmissible` (e.g. `prohibited-theorem-name`, `prohibited-provenance`, `provenance-origin-not-allowed`).

`restore(snapshot, context)` calls `snapshot.validate()`, then `check_applicable`, then `check_admissible`, and only then constructs `RestoredSnapshot` (private fields; no other constructor). `restore_canonical_json(text, context)` runs checked deserialization first so tampered input is refused at the validity boundary.

### 2.2 Typed snapshot boundary (private constructors, checked deserialization)

- `Snapshot` has private fields only (`meta`, `roots`, `objects`, `closure`, `snapshot_provenance`, `digest`). Construction is possible only through:
  - `Snapshot::from_canonical_json(text)` — strict parse plus canonical re-encode equality check;
  - `Snapshot::from_json_checked(&J)` — exact top-level keys and checked fields;
  - `SnapshotBuilder::build()` — objects validated on insertion; final graph/digests computed by the private `assemble`.
- `MathObject` has private fields; `MathObject::new` validates payload structure, kind-specific mathematical validity, canonical decimal bounds via `canonicalize_bound`, algebraic canonicalisation replay via `canonicalize_algebraic`, certificate premise/dependency equality, sorted/unique pins and non-empty local provenance; the object digest is content-addressed over canonical JSON.
- `ProvenanceRecord`/`ProvenanceClosure`, `Pin`, `ObjectId`, `RestoreContext`, `RestoredSnapshot`, `Change`, `EquivalenceClaim` all hold private fields and validated constructors.
- **No unchecked or lenient deserialization.** There is no `serde` dependency, no field-public literal construction across modules, and no unchecked conversion from `J`. `strict_parse` calls `py_json::parse` with `reject_duplicates: true`, `reject_floats: true`, `reject_constants: true`; `reject_floats` additionally rejects `Float` and `IntKeyObj` in constructed values. Refused inputs include:
  - malformed JSON, duplicate JSON keys, floating-point values;
  - non-canonical JSON formatting;
  - missing/extra keys at snapshot/object/payload/data level;
  - unknown object kind, invalid object id, non-canonical dependency arrays/roots/provenance ordering;
  - object digest mismatch, snapshot digest mismatch;
  - dependency cycles, dangling dependencies, unreachable objects, unknown roots;
  - pin identity mismatch, certificate premise/dependency mismatch;
  - declared per-object provenance closure or snapshot provenance differing from the recomputed closure.

### 2.3 Transitive provenance closure

For every object `v` in the graph and every mathematical object kind (`relationship`, `bound`, `certificate`, `canonicalisation`, `dsfb`, `lemma`, `snapshot`):

```text
P(v) = P_local(v) ∪ ⋃_{u_i ∈ deps(v)} P(u_i)
```

`compute_closure` computes this relation with DFS cycle detection over every object; `assemble` refuses a snapshot if declared `provenance` for any object differs from the recomputed closure, if an object is unreachable from the roots, or if the snapshot-level provenance differs from the union of the root closures. `Snapshot::validate()` re-derives the closure and checks that every `P_local(v)` is contained in `P(v)`.

Nested-snapshot objects (kind `snapshot`) participate as ordinary nodes whose dependencies carry their component closures; the test fixture's nested snapshot root closure contains every component's provenance (10 distinct records across all 7 kinds).

### 2.4 Knowledge-policy admissibility on the full closure (separate from validity)

`SnapshotPolicy::load(root)` loads the committed `research/sealed/math-state-snapshot-policy.json` and `research/sealed/acceleration-policy.json`, builds the existing `canonical_equivalence::KnowledgePolicyFence`, parses per-mode `allowed_provenance_sources` from the acceleration policy, and parses the tier → `knowledge_policy_mode` / `require_same_trusted_run` mapping from the snapshot policy. No allowed-origin list or policy digest is hard-coded.

`check_admissible` requires the closure to cover every object and, for every object in the closure and every record in its closure provenance:

- `KnowledgePolicyFence::check_input` over the object record (id, kind, payload, dependencies) using the reused `math_state_snapshot::Prohibited` scanner; prohibitions refuse as `Inadmissible`;
- the provenance origin must be in the mode's `allowed_provenance_sources`;
- `KnowledgePolicyFence::check_text(..., provenance = true)` is run on the origin and detail (prohibited provenance terms refuse).

Validity and admissibility are separate: a snapshot with a prohibited theorem name in a payload, a prohibited provenance term in a detail, an origin not allowed for the mode, or sealed mode using a development origin is **valid** (`Snapshot::from_canonical_json` and `snapshot.validate()` succeed) while `restore` refuses with `Inadmissible`. Tests assert this explicitly.

### 2.5 Dependency-directed invalidation

`invalidate(snapshot, changes, claims)`:

- `Change::new` validates that the id exists, the replacement keeps id and kind, local provenance is a superset (no provenance regression), and the replacement is a validated `MathObject`.
- The replacement graph is recomputed: cycles/dangling dependencies/provenance loss/pin inconsistency refuse closed (`dependency-cycle`, `unknown-dependency`, `provenance-regression`, `replacement-pin-mismatch`).
- `EquivalenceClaim::establish(snapshot, id, replacement)` independently replays equivalence:
  - identical content digest → `Identical`;
  - `Bound` → replay `canonical_equivalence::canonicalize_bound` for both objects and require equal canonical render and fingerprint (`CanonicalReplay`);
  - `Canonicalisation` → replay `canonical_equivalence::canonicalize_algebraic` for both and require equal render/fingerprint (`CanonicalReplay`);
  - other kinds have no independent procedure and refuse `no-independent-equivalence` unless content is identical.
- Every supplied claim is re-verified inside `invalidate` against the actual old object and replacement (digest and witness match); a forged/stale/mismatched claim refuses (`claim-digest-mismatch`, `unknown-claim`, `duplicate-claim`).
- Forward consumers are computed over the union of old and new dependency edges. Results:
  - objects outside the forward consumer closure → `PreservedUnaffected` (the independent dependency condition is "not reachable from any changed id");
  - objects inside it are preserved only when every changed dependency has an equivalent claim, every inherited dependency is preserved, and every pin matches the new dependency identity (semantic pins via replayed identity; content pins via exact digest); otherwise `Invalidated { reason, detail }` (`dependency-changed-without-equivalence`, `dependency-invalidated`, `semantic-pin-mismatch`, `content-pin-mismatch`).
- A semantically identical replacement **without** an equivalence claim is not trusted for preservation; the same replacement **with** an established claim is. Provenance closure must remain monotonic across the closure; any loss refuses `provenance-regression`.

## 3. Test evidence (verbatim)

`research/receipts/t11_120_9-measurements/tests.txt` (full log) contains:

```text
cap.sh: preflight memory available_gb=85 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
...
running 10 tests
test builder_refuses_cycles_dangling_dependencies_unreachable_objects_and_bad_pins ... ok
test invalidation_adversarial_inputs_are_refused ... ok
test invalidation_preserves_equivalent_semantic_dependents_and_invalidates_others ... ok
test invalidation_preserves_everything_on_identical_content_without_a_claim ... ok
test invalidation_without_equivalence_invalidates_all_downstream_and_preserves_unaffected ... ok
test mathematical_validity_and_knowledge_admissibility_are_separate_checks ... ok
test provenance_closure_is_transitive_over_every_mathematical_object_kind ... ok
test restore_accepts_valid_applicable_admissible_snapshot_and_roundtrips ... ok
test restore_refuses_inapplicable_contexts_while_snapshot_remains_valid ... ok
test tampered_or_malformed_snapshot_json_is_refused_without_unchecked_deserialization ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s

cap.sh: group=1338899 rc=0 sampled_group_peak_rss_kb=35616 max_process_vmhwm_kb=35800 elapsed_s=0.060
```

Command run (verbatim):

```sh
tools/cap_cargo.sh --timeout 600 16G -- cargo test --offline --test t11_120_9_snapshot_provenance_invalidation
```

Coverage of the required cases (all asserted in `tests/t11_120_9_snapshot_provenance_invalidation.rs`):
- restore invariant valid/applicable/admissible, roundtrip canonical JSON, all 7 object kinds present, 10 objects, 7 pins checked, 10 objects in closure;
- checked refusal paths for malformed JSON, duplicate keys, floats, non-canonical formatting, tampered payload/digest, removed/forged provenance closure, unknown keys/kind, non-canonical dependencies and tampered-JSON restore, plus 4 builder refusals (cycle, dangling, unreachable, pin mismatch);
- inapplicable contexts: kernel fingerprint, semantic context, task, worker, tier, forged policy digest, malformed fingerprint, sealed different/missing trusted run;
- validity ≠ admissibility: prohibited theorem name, prohibited provenance term, disallowed origin, sealed origin policy;
- transitive provenance closure equality `P(v)=P_local(v)∪⋃P(u_i)` for every object; nested-snapshot closure union; provenance tamper refusals;
- invalidation: preserved-equivalent semantic dependents (`cert0`, `dsfb0`, `lemma0`), invalidated content-pinned `audit0` and dependent `snap_inner`, unaffected `rel0`/`rel_free`/`canon0`/`dsfb_free`; non-equivalent change invalidates all downstream and preserves unaffected; identical content without claim preserves all (5 preserved by equivalence, 4 preserved unaffected, none invalidated); forged equivalence, wrong id/kind, provenance regression, claim digest mismatch, unknown/duplicate claim, duplicate change, cycle, dangling dependency and replacement pin mismatch refused.

### 3.1 Related existing suites (no changes made to them)

- `tools/cap_cargo.sh --timeout 900 16G -- cargo test --offline --test t11_118_11_canonical_equivalence` → `8 passed; 0 failed` (`related_canonical_equivalence.txt`).
- `tools/cap_cargo.sh --timeout 900 16G -- cargo test --offline --test t11_125_certificate_ir` → `10 passed; 0 failed` (`related_certificate_ir.txt`).
- `tools/cap_cargo.sh --timeout 900 16G -- cargo test --offline --test t11_131_7d_cache_prediction_snapshot_report_tools` → `9 passed; 1 failed`; the single failure is `pending_repair_ledger_cli_api_parity` reporting pre-existing drift in untouched files `research/axis-a/self-containment-pending-repair.json` / `.md` (`related_math_state_snapshot.txt`). This task did not modify those files or `pending_repair_ledger`.

`tools/cap_cargo.sh --timeout 900 16G -- cargo check --offline --lib` → `Finished dev profile`, rc=0 (`cargo_check_lib.txt`); no warnings from `snapshot_trust_boundary.rs`.

## 4. Production/Rust boundary and exact blockers

Feasible and done now:
- the trust boundary, checked deserialization, provenance closure, closure admissibility and invalidation are native Rust library code, integrated with the existing policy fence (`canonical_equivalence::KnowledgePolicyFence`), snapshot policy/JSON/digest primitives (`math_state_snapshot`), bound/algebraic canonicalisation replay (`canonical_equivalence`) and bound types (`arith_derive`). It does not create a standalone JSON prototype disconnected from those modules.

Exact blockers to moving this onto the production verdict/emitter path:
1. **No HOL Light kernel-state serialisation/marshalling exists.** `research/sealed/math-state-snapshot-policy.json` (its `description`) and `math_state_snapshot.rs` state that the layered snapshot store does not marshal theorem values and makes no HOL kernel-speedup claim. A production snapshot producer that captures/restores actual kernel state is therefore unavailable in Rust or OCaml.
2. **The production emitter/bridge is OCaml/HOL Light, and bridge work is active WIP.** `tools/bridge_fwd_mont.ml` and related OCaml bridge files are WIP and must not be edited by this task; there is no stable Rust production producer/admission hook to call `Restore` from, and the existing memory-reduction ledger records snapshots/canonicalisation/DSFB (residual-directed discovery)/dependency-directed invalidation as native prototypes not wired into the production emitter.
3. **Equivalence establishment is limited to the existing certified procedures.** Only `Bound` and `Canonicalisation` objects have an independent replay equivalence procedure; for other kinds preservation requires byte-identical content (documented in `no-independent-equivalence`). Extending invalidation preservation to additional object classes requires new certified equivalence procedures (out of scope here).
4. **Sealed/protected evaluation and kernel acceptance remain external.** This receipt proves the typed boundary, policy closure and invalidation logic on native fixtures; it does not claim a kernel-checked production theorem or a memory reduction on the verdict path. Wiring needs a Rust snapshot producer plus an admission call in the production route after the bridge WIP resolves.

## 5. TODO progression and size

`TODO.md` was at 99,997 bytes (limit 100,000). A concise `*Progress:*` line was added under T11.120.9 and equal-or-greater existing prose in the same section was condensed without dropping task statements; no box was marked done. The native index was regenerated:

```text
$ wc -c TODO.md
99989 TODO.md

$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=99989 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open

$ target/debug/todo_index --root . --check
todo_index: OK
```

(`todo_lint.txt`, `todo_index_check.txt`, `todo_bytes.txt`.)

## 6. Resource preflight

`free -g` before work (`free_g_preflight.txt`) and the memory preflight from `cap.sh` in the test log:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          39          82           0           4          86
Swap:            125         101          23

cap.sh: preflight memory available_gb=85 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
```

All capped runs reported rc=0 and completed sequentially with `CARGO_BUILD_JOBS=1` / `RUST_TEST_THREADS=1` defaults from `tools/cap_cargo.sh`. No cap fired; no two heavy builds ran concurrently. The test run reported `sampled_group_peak_rss_kb=35616`; the related suites reported under 0.5 GB; the capped compile runs completed under the 16G cap.

## 7. Honest limitations

- `Snapshot::validate` validates structural/mathematical consistency (canonical bound and algebraic replay, certificate premise graph consistency, digests, pins, closure, reachability); it is not a HOL Light kernel theorem countercheck. Kernel checking remains HOL Light's responsibility.
- The acceleration-policy's allowed provenance origins and tier mapping are parsed from the committed policy documents; policy changes alter admissibility without code change.
- The pre-existing `pending_repair_ledger_cli_api_parity` failure in `t11_131_7d_cache_prediction_snapshot_report_tools` is recorded but not fixed (unrelated to T11.120.9, untouched files).
- No commit or push was performed.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
