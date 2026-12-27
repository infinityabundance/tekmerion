# 0044 — Freeze binds loaded construction sources and effective configuration (T11.139.25)

- **Status:** Accepted for T11.139.25 (owner-review requirement; freeze tooling
  and documentation only; not on the verdict path)
- **Date:** 2026-12-27
- **Author:** T11.139.25 implementation agent
- **Related:**
  - `TODO.md` T11.139.25 (P0 freeze completeness)
  - `src/tools/sealed_engine_freeze.rs` (native freeze and verify)
  - `research/sealed/frozen.json` (sealed-engine-freeze/v2)
  - `tests/t11_139_25_freeze_completeness.rs` (fail-closed negative and
    positive controls)
  - `research/receipts/t11_139_freeze_completeness.md` and
    `research/receipts/t11_139_freeze_completeness_measurements/`
  - T11.131.6b native port of `tools/freeze_sealed_engine.py`
  - Decision 0010 (16 GiB memory cap) and `AGENTS.md` §7a
  - Decisions 0042/0043 (admission evidence and isolated official evaluator;
    unchanged here)

## Defect

The `sealed-engine-freeze/v1` document pinned the release engine binaries, the
Cargo lockfile and dependency closure, the kernel scripts, the stamped HOL
Light image entry point and library, and the compiler versions. It did **not**
bind the construction dependencies that are actually loaded when the emitter
constructs a proof answer, and it had no native fail-closed verifier. A
one-byte edit to a bridge source, the Cadical readers, the `csat_lib.ml`
support library or an arithmetic-derive script would leave the freeze
unchanged. The same gap applied to effective inference configuration and
defaults, target/expected-statement identities, execution-environment
identities beyond compiler version strings, and declared resource conditions
(caps, timeouts, worker configuration).

## Decision

1. **Schema change.** The freeze document schema advances from
   `sealed-engine-freeze/v1` to `sealed-engine-freeze/v2`. The new top-level
   fields are:
   - `construction_sources`, `construction_source_count`,
     `construction_source_closure_sha256`;
   - `inference_config`;
   - `target_identity`;
   - `execution_environment`;
   - `resource_conditions`.

   All v1 fields are retained with their previous values. A recorded v1
   document is refused fail-closed by verification (`schema: ...`), as is a
   document missing any v2 field.

2. **Binding authority for the loaded construction-source closure.** The
   closure is derived from the authoritative loader and route definitions,
   never from a filename glob:
   - `src/tools/emit.rs`: the compiled `ANSWER_SOURCES` constant and its
     source block (five sources: `Cadical/dimacs.ml`, `Cadical/cnf.ml`,
     `Cadical/ldrup.ml`, `tools/csat_lib.ml`, `tools/bridge.ml`);
   - `src/tools/emit.rs`: every branch of `route_support_sources` (the eight
     route support bridges `tools/bridge_signed.ml`, `tools/bridge_seeded.ml`,
     `tools/bridge_fwd_mont.ml`, `tools/bridge_cmul.ml`,
     `tools/bridge_triple_ref.ml`, `tools/bridge_half_compat.ml`,
     `tools/bridge_half.ml`, `tools/bridge_half_ref.ml`);
   - `src/tools/inline_answer.rs`: its `SOURCES` list (the same five answer
     sources);
   - `src/tools/arith_derive` compiled script constants (`MADD_CORE_SCRIPT`,
     `MADD_PRELUDE_SCRIPT`, `MADD_PRELUDE_X86_SCRIPT`,
     `MADD_BRIDGE_X86_SCRIPT`, `CMADD_LIBRARY_SCRIPT`,
     `CMADD_TACTIC_TEMPLATE`);
   - transitive `loadt`, `needs`, `#use` and `#load` directives found in any
     loaded source, resolved under the repository root, `.bench/hol-light`,
     `.bench/s2n-bignum` and `.bench/hol-light-stamp3`. An unresolvable
     transitive include is an error, not a silent omission.

   The authoritative loader source is embedded at compile time
   (`include_str!`) and parsed deterministically; the result is sorted by
   path. Each entry records `path`, `present`, `bytes` and `sha256`; the
   aggregate digest hashes a canonical NUL-separated material over the sorted
   entries. In the sealed tree the closure contains **19** files and its
   aggregate digest is
   `b2e7da411812a4a55f0eaae91f6ceacbfed414841769edf6de3b6bfb07761e54`.

3. **Effective inference configuration and defaults.** `inference_config`
   records:
   - the authority for each group;
   - all top-level non-negative integer `fwd_*` constants extracted from
     `tools/bridge_fwd_mont.ml` (for example `fwd_split_limit = 4`,
     `fwd_wc_sim_samples = 64`, `fwd_wc_max_atoms = 512`,
     `fwd_wc_max_rows = 512`, `fwd_wc_sim_min_valid = 16`);
   - the default of the `TEKMERION_FWD_DISABLE_MASK_PAIRS` mask-pair switch
     (disabled when unset) and of `bridge_slice_control` in
     `tools/bridge.ml`;
   - the sorted `TEKMERION_*` environment-variable names read through
     `Sys.getenv` by any loaded construction source;
   - the sorted emitter `TEKMERION_*` environment-variable names extracted
     from the embedded `src/tools/emit.rs`, together with the effective
     compiled defaults (`sim_backend`, strict/break flags, residual-directed
     discovery (DSFB) baseline, dependency-assembly flags, partial/muladd
     answer flags, prologue guard, algorithm close, problems environment and
     loop-conjunct default).

4. **Target, execution, kernel and resource identities.** Verified as
   immutable records:
   - `target_identity` pins the sealed target manifest, sealed queries,
     sealed harness manifest, expected statements, artifact bindings,
     reserve target contracts, proof-spec digests and the problems corpus;
   - `execution_environment` pins the stamped `ocamlc` executable and
     `.bench/s2n-bignum/common/for_hollight.ml`;
   - the existing `kernel_library`, `hol` entry point/library and `toolchain`
     records remain;
   - `resource_conditions` pins the default proof-capture and emitted-capture
     memory caps and timeouts, the cargo cap and timeout, the build-job and
     test-thread defaults, the single-heavy-session lock policy, and the
     hashes of the five wrapper scripts (`tools/sealed_capture.sh`,
     `tools/capture_emitted.sh`, `tools/cap_cargo_direct.sh`,
     `tools/cap_cargo.sh`, `tools/cap.sh`).

5. **Fail-closed verification.** `freeze_sealed_engine --verify` rebuilds the
   freeze document from the current tree and diffs it field-by-field against
   the recorded document. Verification fails when:
   - a bound source is modified (field-level sha256/bytes difference);
   - a bound source is removed or becomes unreadable (`present` changes, plus
     an explicit `bound source removed or missing` error);
   - an unbound source enters the loaded closure (new `loadt`/`needs`
     target, or a recorded source missing from the current closure);
   - an effective inference constant or default changes;
   - a bound kernel, execution, target, resource, engine or closure identity
     changes;
   - the schema is legacy v1 or any expected field is missing.

   Fresh freeze generation and verification use canonical sorted keys and
   sorted arrays, so repeated runs are byte-identical.

6. **Refreeze path.** `research/sealed/frozen.json` is regenerated only by
   the native `freeze_sealed_engine` binary. Engine binaries are not rebuilt
   by this task; their digests remain unchanged
   (`emit` `d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f`,
   `emit_x86` `2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163`).

## Honest limits

- **Egress is unverified.** The document states `egress: unverified`; it
  pins bytes on the host, not their transport off the host.
- **Defaults, not transient runtime overrides.** The freeze binds the
  effective default values and the names of environment variables that can
  override them. A run that sets an override at capture time performs
  behaviour outside the default-freeze assertion; the override variables are
  recorded, and the emitter binary digest pins the compiled code.
- **Union closure.** The loaded-source closure is the union of every route
  branch and arithmetic-derive script reachable by any emission, which is a
  conservative superset of the files loaded by a single proof; it is still
  derived from the authoritative loaders rather than a glob.
- **Generated inline text.** Strings generated in memory (for example the ARM
  simulation tactic and the composed `madd_library`) are bound through the
  engine binary digest and the hashed script sources, not as standalone files.
- **Reaching external inputs.** `.bench/problems.json` is hashed when
  present; the locked proof tree is not read or unlocked. The reusable
  template-prefix measurement path is not part of the judged answered-answer
  construction and is not in the closure.
- **Bytes, not semantics.** Digests pin byte identity. Semantic validation is
  the kernel's job; this freeze is a provenance descriptor and is not on the
  verdict path.
- **Refreezing is privileged.** Once a freeze is recorded, changing any bound
  input requires an explicit refreeze by the native tool and review of the
  resulting digest change.

## Consequences

- A modified, removed or newly introduced construction dependency, an
  effective inference configuration change, or a changed kernel, execution,
  target, resource or engine identity is refused by `--verify` with a
  field-level error.
- Existing v1 freezes are refused fail-closed rather than silently accepted.
- The freeze fixture (`tests/fixtures/t11_131_6b/freeze_sealed_engine/`) and
  live records that pin the freeze digest were updated for the new schema and
  digest by native paths; see the T11.139.25 receipt for the ripple list.
