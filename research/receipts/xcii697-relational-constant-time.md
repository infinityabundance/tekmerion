# XCII.697 — typed relational / constant-time obligation layer and development-corpus instance (T11.108.6)

- **Date:** 2026-12-16/17
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`
- **Base canonical HEAD at completion:** `ac67529c6bab2a409ca3e22f330351a9a2434cc0`
- **Scope:** Typed relational/constant-time proof-obligation layer
  (`src/tools/arith_derive/relational_ct.rs`), integration tests
  (`tests/relational_ct.rs`), a tracked HOL Light development-corpus instance
  (`research/experiments/xcii697/ct_n4.ml`, `run_ct_n4.sh`, README), and the
  generated identity-only emission census/dashboard refresh for the source
  change. No coverage row, synthesis claim or benchmark claim is made. No human
  proof file was opened by this completion; the proof tree stayed locked and
  `research/axis-a/proof-consultations.jsonl` stayed at 0 lines.
- **OOM incident context:** an interrupted earlier attempt of this task was
  running at 21:17 when the host kernel OOM killer killed `zed-editor`
  (journal: `oom-kill ... task=zed-editor ... anon-rss:60069832kB`). The
  completion was run after that under explicit 6G caps with single build job
  and single test thread; no cap fired. The incident and prevention actions are
  recorded separately in XCII.698.

## 1. Typed relational/constant-time obligation layer

`src/tools/arith_derive/relational_ct.rs` (1,918 lines) is additive (it does
not alter the arithmetic relation IR or the emitter). It defines:

- `DataClass` (Public/Secret), `PublicInput`/`PublicInputKind`,
  `SecretRelation` (Independent/…), `RelationalStatePair`, typed
  `AtomClassification`, explicit `LatencyPolicy` and `LatencyClass`;
- `RelationalCtObligationClass`/`RelationalCtObligation` for public-input
  invariant, secret-data relation, control-flow independence, address
  independence, memory-access independence, flag-path independence,
  instruction-schedule invariance, and fixed-latency class;
- typed `RelationalCtDischarge`, deterministic `RelationalCtCertificate` and
  `RelationalCtRefusal` (empty/missing obligation, missing relational
  semantics, unsupported semantics, conflicting classification, secret-dependent
  address/branch/flag path/control flow, variable-latency instruction);
- `certify_relational_ct(arch, &[Step], &RelationalCtSpec)` fails closed on
  missing explicit obligations or any decoded step violating the discipline.

The tests explicitly require obligations to be supplied by the caller; a
functional-correctness specification alone is refused (`EmptyObligations`).
The layer records obligations/facts; it is not itself a kernel proof.

## 2. Development-corpus instance (`bignum_demont_dev_n4`)

The chosen development component is the straight-line ARM development-corpus
routine `bignum_demont_dev_n4` (25 executed instructions, no control-flow
steps, public pointers x0/x1 and secret-derived x2..x6). The HOL Light source
`research/experiments/xcii697/ct_n4.ml` (sha256
`12f2d7c3080d7c87795b277f09de03a6f328f38678b730c62c877c6c204a8ceb`)
proves in the existing `uarch_event`/`ensures` prelude:

- `full_spec` — safety spec with event trace and `memaccess_inbounds`;
- `CT_N4_TWO_RUN` — two-run relational/constant-time statement sharing public
  `pc/z/x/events` while allowing independent secret inputs `a1/a2`.

Verification command (run by the orchestrator under 3G caps):

```text
$ sh research/experiments/xcii697/run_ct_n4.sh /mnt/1tb_kingston/Tekmerion/.bench/xcii697-orch/gen
...
CT_N4_SAFETY hyps=0 stamp=[1; 2; 3]
CT_N4_TWO_RUN hyps=0 stamp=[1; 2; 3]
CT_N4_SAFETY_OK
cap.sh: group=119753 rc=0 sampled_group_peak_rss_kb=159388 max_process_vmhwm_kb=159388 elapsed_s=31.288
```

The earlier run log `.bench/xcii697/ct_n4.run.log` records the same three
lines and cap line `group=41031 ... 159344 ... elapsed_s=31.203`. The tracked
source and script have no `.bench` proof input; they use the existing approved
prelude build `.bench/xcii34/gen/x25_prelude_arm` + `x25_defs` (environment
paths, as in the other ARM development captures).

## 3. Tests and derived verification

```text
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
  tools/cap.sh --timeout 900 6G -- cargo test --offline --test relational_ct
running 4 tests
test dev_corpus_component_refuses_missing_explicit_obligation ... ok
test dev_corpus_component_refuses_secret_dependent_address_and_variable_latency ... ok
test functional_correctness_alone_is_refused ... ok
test straight_line_demont_dev_corpus_component_certifies ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=116264 rc=0 sampled_group_peak_rss_kb=2886088 max_process_vmhwm_kb=2952868 elapsed_s=59.220
```

Full Rust suite under 6G cap, single build job/test thread
(`CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1
RUST_TEST_THREADS=1`, ledger `.bench/xcii697-orch/full.jsonl`):

```text
passed=2547 failed=0 ignored=9
cap.sh: group=120430 rc=0 sampled_group_peak_rss_kb=2699940 max_process_vmhwm_kb=2755216 elapsed_s=121.488
```

Python suite: `Ran 117 tests ... OK`; `research_dashboard.py --check` OK
(accepted 279/898, unsupported 619); `receipt_lint.py`: 0 offenders; proof
tree `"locked": true`; exposure log 0 lines.

Emission census refresh (identity-only; built debug emitter at current source):

```text
before_rows 279
after_rows 279
before_tasks_unique 279
after_tasks_unique 279
task_order_identical True
emitted_sha256 changed=0
audit_sha256 changed=0
matches changed=0
command changed=0
emission_path changed=0
compiler_revision changed=279
emitter_sha256 changed=279
emitter_bytes_sha256 changed=279
emitter_source_sha256 changed=279
before_matches {'yes': 233, 'no': 46}
after_matches {'yes': 233, 'no': 46}
```

Coverage remains **279/898**, `matches` yes 233 / no 46.

## 4. Changed/new files

New:
- `src/tools/arith_derive/relational_ct.rs`
- `tests/relational_ct.rs`
- `research/experiments/xcii697/ct_n4.ml`
- `research/experiments/xcii697/run_ct_n4.sh`
- `research/experiments/xcii697/README.md`
- `research/receipts/xcii697-relational-constant-time.md`

Modified:
- `src/tools/arith_derive/mod.rs` (module wiring + exports)
- `research/axis-a/current-emission.csv` (identity-only generated refresh)
- `research/DASHBOARD.md`, `research/dashboard.json`, `research/CLAIMS.md`
  (tool-regenerated identity lines only)

## 5. Limits

- This is a typed obligation/certificate layer plus one kernel-checked
  development-corpus straight-line instance; it is not a relational program
  logic, a general constant-time verifier, or a benchmark admission.
- Fixed-latency classification for `mul`/`umulh` is an explicit caller-supplied
  policy matching the prelude's `uarch_event` model; it is not proved from the
  hardware.
- The two-run HOL theorem establishes equal event trace/PC for the chosen
  straight-line component; it does not claim all ARM/x86 routines or variable
  latency memory models.
- No coverage/synthesis/official-evaluator claim; no historical receipt edited.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=78 elapsed_s=1902.768 max_session_s=901.026 nonzero_rc=14
<!-- END TEKMERION_HARNESS_SESSIONS -->
