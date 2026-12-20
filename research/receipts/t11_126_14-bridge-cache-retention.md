# T11.126.14 — Remove source-level retention in `tools/bridge.ml` global caches

- **Task:** T11.126.14 (P0) — audit and eliminate cross-attempt lifetime
  retention in the three process-global caches of `tools/bridge.ml`, with
  attempt-scoped clearing and bounded insertion at source level (no forced GC),
  preserving proof semantics, kernel verdicts and all extraction anchors.
- **Starting point:** `staging` at `c5ccef86`; git and publishing are handled by
  the orchestrator.
- **Constraints observed:** no answer text, protected proof path,
  `.bench/ml_files` or `.bench/toplevel-thms/*.ml` was read, listed or
  modified; `research/axis-a/proof-consultations.jsonl` was not written;
  `TODO.md`, generated ledgers/dashboards, pinned/frozen/sealed evidence,
  historical receipts, `.ots` anchors and pinned values were not modified; one
  heavy process at a time; heavy runs went through `tools/cap.sh`; all committed
  evidence blobs are small (largest here is 13,042 B, far below 8,388,608 B);
  the full 2,113,341 B witness JSON is referenced out-of-band in `.bench/` by
  path, size and SHA-256.
- **Evidence directory:** `research/receipts/t11_126_14-measurements/`.

## 1. Audit of the three global caches in `tools/bridge.ml`

| Cache | Content | Population sites | Read sites | Growth bound before | Lifetime before | Retention / contamination risk |
|---|---|---|---|---|---|---|
| `bridge_aggregate_cache : (string * thm) list ref` | Association list of `(chain_key, aggregate_theorem)`; key is the serialized weights plus `string_of_term` of each limb equation conclusion; value is a real kernel theorem with its hypotheses. | `bridge_aggregates`, `build ()` on cache miss or stale entry (line ~2522 after edit). | `bridge_aggregates`, `List.assoc_opt key` (line ~2526). | Unbounded across calls and attempts; stale duplicate keys were also prepended rather than replaced. | Process-global, never cleared. | Retains large limb/aggregate terms and theorems after success or failure; linear scan grows with history. Cross-attempt reuse is guarded by `reusable` (all carried hypotheses in current context; kernel re-checks every use), so soundness was not compromised, but memory retention was unbounded. |
| `bridge_aggregate_context : term list ref` | List of `concl th :: hyp th` terms for every assumption in `asl` at the start of the hoist/oracle tactic. | `BRIDGE_HOIST_AGG_FACTS_TAC` (line ~3635) and `BRIDGE_ORACLE_TAC` (line ~3839), immediately before `bridge_aggregates`. | `bridge_aggregates` only, for `in_context`/`reusable`. | Overwritten per branch, never cleared; held the last branch's context indefinitely. | Process-global, never cleared; even an early `n < 2` return in `bridge_aggregates` left the freshly assigned context in the ref. | Retained all branch hypothesis/conclusion terms after an attempt returned or raised. Both call sites reset it before use, so no stale-context correctness contamination was observed, but it was a long-lived retaining reference and an exception between assignment and read could leave it populated. |
| `bridge_cert_carrier_cache : (term * term * (num * lf * thm * thm option)) list ref` | `(conclusion, carrier, (ke, tform, hL, hid))`; `hL` and optional `hid` are proved kernel ring-identity theorems over the conclusion/carrier terms. | `bridge_cert_carrier_kit` on miss (line ~3085 after edit). | `bridge_cert_carrier_kit`, linear `List.find_opt` with `aconv` on conclusion/carrier (line ~3052). | Unbounded across distinct conclusions/carriers and attempts. | Process-global, never cleared. | Retains theorem values and both key terms after an attempt; grows linearly across repeated/abandoned constructions. The kit depends only on the equation and carrier (the carrier coefficient is recovered from the equation), and every built step is derived-rule/kernel-checked, so no cross-attempt proof contamination was found; the defect is unbounded retention and lookup cost. |

Other process-state refs in `tools/bridge.ml` are small scalars
(`bridge_slice_task`, `bridge_fallback_count`) and do not retain terms or
theorems.

## 2. Source-level fix

Files changed:

- `tools/bridge.ml`:
  - Added `bridge_cache_limit = 64` and `bridge_cache_bounded_cons`, which
    prepends a new entry and keeps only the newest `bridge_cache_limit` entries.
    Both growing caches now insert through it.
  - `bridge_aggregates` consumes `!bridge_aggregate_context` at entry and
    immediately resets it to `[]`, before the `n < 2` early return and before
    any use, so the context ref's lifetime is the single call rather than the
    process.
  - Added `bridge_clear_attempt_caches ()` resetting all three refs, a
    reentrant `bridge_attempt_depth` counter, and `bridge_attempt_tac`, which:
    increments the depth on entry, clears all caches when entering the
    outermost attempt (depth 1), and on both normal return and exception exit
    decrements the depth, clears all caches when the outermost attempt exits
    (depth 0), and re-raises exceptions. No forced GC is used.
  - Wrapped the shared algebraic close `BRIDGE_FINISH_KEEP_ALG_TAC` and all
    public algebraic entry points (`BRIDGE_ADD_REF_ALG_TAC`,
    `BRIDGE_ADD_RESIDUE_ALG_TAC`, `BRIDGE_SUB_REF_ALG_TAC`,
    `BRIDGE_NEG_REF_ALG_TAC`, `BRIDGE_SUB_RESIDUE_ALG_TAC`) with
    `bridge_attempt_tac`. The nested depth guard preserves cross-branch reuse
    inside one attempt: inner wraps do not clear at exit, and an exception that
    escapes the attempt clears at the outer boundary.
  - The emitter's phase-marker anchors in `src/tools/emit.rs` were checked to
    still match exactly once each (all 18 checked anchors), including the
    `BRIDGE_ADD_REF_ALG_TAC` anchor whose two-line prefix was kept verbatim.
- `tools/bridge_fwd_mont.ml`:
  - `fwd_close_branch_tac` now also calls `bridge_clear_attempt_caches ()` on
    entry, on normal return and on exception, alongside the existing
    `fwd_clear_attempt_refs ()`. The `FWD_CERT_STANDALONE` and
    `FWD_WORD_STANDALONE` blocks are outside this wrapper and unchanged; the
    `FWD_CERT_STANDALONE` extraction hash remains
    `55b18c3a14337417c6a519beda758ff52634631db03e3af09e755b8e99b0688c`
    (the `FWD_WORD_STANDALONE` hash remains
    `6694ad8c492a6d2568cb3d41f849625a37b3c083b14c5fcbe37b1e04043762a5`).
- New tests:
  - `tests/test_bridge_cache_retention.py` — structural tests for the limit,
    bounded insertion, immediate context consumption/clearing, normal and
    exception clearing in the wrapper, wrapped entry points, preserved
    `reusable` guard, fwd coordination, and unique extraction anchors.
  - `tests/bridge_cache_retention_selftest.sh` +
    `tests/bridge_cache_retention_selftest_driver.ml` — real HOL Light kernel
    selftest that extracts the shipped `tools/bridge.ml` prefix through
    `BRIDGE_FINISH_KEEP_ALG_TAC` (with `BIGNUM_OF_WORDLIST_EQ_0 = TRUTH` as a
    shim only for an unused conversion branch) and exercises bounded growth,
    immediate context clearing, within-attempt reuse, normal/exception/nested
    attempt exits, and the direct clearing hook. It skips cleanly when the
    stamped HOL image is absent.

Semantics preservation: no inference rule, tactic step, statement, axiom or
`prove` call was added or changed by the lifetime code; a bounded-cache miss
rebuilds exactly as before; the existing `reusable` hypothesis guard is
unchanged; kernel terms are still ordinary kernel theorems. Attempt depth returns
to 0 on every tested path.

## 3. Measurements (real HOL Light kernel, real bridge cache code)

Both measurements load `tools/csat_lib.ml` and the `tools/bridge.ml` prefix
through `BRIDGE_FINISH_KEEP_ALG_TAC` in the pinned
`.bench/hol-light-stamp3/hol.sh` image under `tools/cap.sh --timeout 420 1G`,
one process at a time. The driver builds two-limb real kernel equations with
fresh integer variables and `&(bitval b)` carry atoms, calls
`bridge_aggregates`, builds distinct carrier kits with
`bridge_cert_carrier_kit`, and reports structural cache entries, context terms
and retained payload (sum of key length plus term/conclusion sizes; this is a
structural retention measure, not process RSS or OS memory return).

`free -g` before the measurement runs (`free_before_measure.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125         113           3           0           8          11
Swap:            125           8         116
```

### Before the fix (`tools/bridge.ml` at `7b514cf8…`)

```text
#   MEASURE after_agg_loop built=200 agg_entries=200 ctx_terms=4 agg_payload=32552 elapsed_s=0.417
#   MEASURE after_carrier_loop ok=200 carrier_entries=200 carrier_payload=34664 elapsed_s=0.116
#     MEASURE before_abandoned_retained agg_entries=201 ctx_terms=4 carrier_entries=201 agg_payload=32724 carrier_payload=34923
# MEASURE before_no_attempt_hook=1
# cap.sh: group=3155162 rc=0 sampled_group_peak_rss_kb=247636 max_process_vmhwm_kb=241600 elapsed_s=66.895
```

### After the fix (`tools/bridge.ml` at `a24ac4c6…`)

```text
#   MEASURE after_agg_loop built=200 agg_entries=64 ctx_terms=0 agg_payload=10624 elapsed_s=0.412
#   MEASURE after_carrier_loop ok=200 carrier_entries=64 carrier_payload=11968 elapsed_s=0.112
#     MEASURE after_attempt agg_ok1=1
MEASURE after_attempt agg_ok2=1
MEASURE after_attempt agg_len_first=1
MEASURE after_attempt agg_len_reuse=1
MEASURE after_attempt carrier_ok1=1
MEASURE after_attempt carrier_ok2=1
MEASURE after_attempt carrier_len_first=1
MEASURE after_attempt carrier_len_reuse=1
MEASURE after_attempt ctx_terms_inside=0
MEASURE after_attempt_exit agg_entries=0 ctx_terms=0 carrier_entries=0
#                     MEASURE after_exception_inside_before_raise agg_entries=1 ctx_terms=0 carrier_entries=1
#   MEASURE after_exception_exit caught=1 agg_entries=0 ctx_terms=0 carrier_entries=0
#               MEASURE after_normal_inside_before_exit agg_entries=1 ctx_terms=0 carrier_entries=1
#   MEASURE after_normal_exit agg_entries=0 ctx_terms=0 carrier_entries=0
#   MEASURE after_constants cache_limit=64 attempt_depth=0
# cap.sh: group=3161904 rc=0 sampled_group_peak_rss_kb=249160 max_process_vmhwm_kb=243096 elapsed_s=66.528
```

Interpretation (all numbers verbatim from the two outputs above):

- 200 distinct aggregate constructions: cache entries 200 -> 64 (cap),
  retained aggregate payload 32,552 B -> 10,624 B; context terms held after
  the call 4 -> 0.
- 200 distinct carrier-kit constructions: all 200 kits built in both runs;
  cache entries 200 -> 64; retained carrier payload 34,664 B -> 11,968 B.
- Abandoned construction: before the fix, after the aborted construction the
  global refs still held 201 aggregate entries, 4 context terms and 201
  carrier entries (27,724 B + 34,923 B payload). After the fix, the exception
  path clears all three to 0 entries; normal exit also clears all three to 0;
  within one attempt, reuse still works (first insertion length 1, second call
  length remains 1 for both caches; context terms 0), and nested attempts keep
  the cache until the outer exit.
- `cache_limit=64` and `attempt_depth=0` confirmed in the after run.

The existing `tools/failed_construction_benchmark.py` / driver exercises only
the verbatim `FWD_CERT_STANDALONE` block of `tools/bridge_fwd_mont.ml` (which
does not load `tools/bridge.ml` or touch these caches), so it is not the
measurement path for these bridge caches; the focused driver above runs the
shipped bridge cache code with real HOL Light kernel terms.

## 4. Tests (actual outputs)

### Python tests

Command:

```bash
python3 -m unittest tests.test_bridge_fwd_cert tests.test_failed_construction_benchmark tests.test_bridge_cache_retention tests.test_mathematical_transaction -v
```

Actual output (`unittest_focused.out`, exit 0; tail):

```text
----------------------------------------------------------------------
Ran 47 tests in 0.103s

OK
```

### Cache-retention real-HOL selftest

Command:

```bash
bash tests/bridge_cache_retention_selftest.sh
```

Actual output (`cache_selftest.out`, exit 0):

```text
OK: bridge_cache_retention_selftest (#     BRIDGE_CACHE_RETENTION_OK checks=19 failures=0)
```

### Required 4G `bridge_fwd_cert_selftest.sh`

`free -g` before the attempt showed available 10G (`10,485,760 kB`), below the
3x preflight requirement of `12,582,912 kB` for a 4G cap. The exact required
command was attempted and refused fail-closed; nothing ran under the 4G cap:

Command:

```bash
tools/cap.sh --timeout 900 4G -- bash tests/bridge_fwd_cert_selftest.sh
```

Actual output (`fwd_cert_selftest_attempt.out`, exit 3):

```text
cap.sh: REFUSE: available=10G (10485760 kB) < 3x requested cap (4194304 kB; need 12582912 kB); stop and report instead of running (CAP_GUARD_OVERRIDE=1 is test-only)
cap.sh: preflight memory available_gb=10 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=refuse override=0
```

As a supplementary diagnostic only, the same test script was copied to
`.bench/t11_126_14/fwd_cert_selftest_2g.sh` with its cap changed to 2G (which
passes the 3x preflight at 10G available) and the unchanged extracted
`FWD_CERT_STANDALONE` / `FWD_WORD_STANDALONE` blocks plus the unchanged driver
were run. Actual output (`fwd_cert_selftest_2g.out`, exit 0):

```text
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=140 failures=0)
```

This diagnostic does not replace the required 4G command; the 4G refusal is
reported as the actual result for that command.

## 5. Private development witness `dev_real_p384`

Because the host had available memory below the 3x preflight for a 4G outer
wrapper (10G available vs 12G required), the witness was run with a 2G outer
`tools/cap.sh` cap matching the harness `--cap 2G` (same harness/options as the
T11.126.10 receipt otherwise). `free -g` before the run
(`free_before_dev.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125         114           1           0           9          10
Swap:            125           9         116
```

Command:

```bash
tools/cap.sh --timeout 900 2G -- python3 tools/tomont_memory_diagnosis.py \
  --workload dev_real_p384 --kind dev \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --op tomont \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --theorem P_TOMONT_REAL_P384_CORRECT \
  --manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
  --dev-object-root research/dev-corpus/tomont-real \
  --workdir .bench/t11_126_14/dev_real_p384 --full-gc all --cap 2G \
  --inner-timeout 480 --outer-timeout 600 --objects 8 --top-relations 8 \
  --limb-width 6 --out .bench/t11_126_14/dev_real_p384.json
```

Actual output (`dev_real_p384.out`, exit 0):

```text
cap.sh: preflight memory available_gb=10 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=320 out=.bench/t11_126_14/dev_real_p384.json
tomont_memory_diagnosis: peak_marker=bridge:combined rss_kb=239632 gc_live_words=13552782 gc_heap_words=15482047 unique_nodes=42108 total_nodes=160707 sharing_ratio=3.816543
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=3168711 rc=0 sampled_group_peak_rss_kb=367068 max_process_vmhwm_kb=273260 elapsed_s=171.931
```

Verdict (verbatim from `dev_real_p384_summary.json`, which records the full
JSON hash/size; the 2,113,341 B JSON `dev_real_p384.json` has sha256
`fab52523c7e191dab7f292dc8784e4533a064d734635be2fe7ede68fdd045a5b`):

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
```

The conclusion hash, hypotheses/frees and axiom mask are identical to the
prior witness receipt (`0a8ded2b…`, 0, 0, 1,2,3). Metrics from
`dev_real_p384_summary.json`: markers 320; `bridge:entry` 4; `bridge:done` 4;
peak marker `bridge:combined` rss_kb 239,632, gc_live_words 13,552,782,
gc_heap_words 15,482,047, unique_nodes 42,108, total_nodes 160,707,
sharing_ratio 3.816543; max marker gc_live_bytes 162,281,288; max marker
gc_alloc_bytes 121,269,767,824; max marker rss_kb 239,632; rss_summary
max_bytes 328,368,128 and max_peak_bytes / cgroup memory.peak_bytes
348,102,656; compile cap elapsed 6.911 s; capture elapsed 163.251 s; phase
answer 550,399 B sha256 `56c35739…`; patched answer 555,064 B sha256
`efab4ed0…`.

Gate (`gate_dev.json`, `.stdout` exit 3):

```text
memory_ledger: gate=not_comparable comparable=False matched_workload=True matched_instrumentation=False comparison_mode=permanent_pin gate_scope=overall compile_policy=mismatch_recorded_vs_unrecorded sha256=66efb76ce0657f56cbaf9e719905d5c5f5d52eb5993beec21d595bc4c39b50a1
```

The permanent pin remains verified (`permanent_pin_verified = true`,
`peak_cgroup_bytes = 404275200`); the comparison is `not_comparable` because
the historical pinned baseline recorded no compile policy while this candidate
records `_,linscan=1,nodynlink=1,compact=1` (same reason as T11.126.13).
Non-gating metric pairs from the gate JSON: `peak_live_bytes` 105,262,376 ->
105,299,160; `peak_rss_kb` 237,560 -> 239,632; `allocated_in_run_bytes`
23,175,948,472 -> 24,415,643,728; `peak_cgroup_bytes` 404,275,200 ->
348,102,656 (ratio 0.861054); `peak_sharing_ratio` 3.816796 -> 3.815704.
Honest limitation:
the 2G outer RLIMIT_AS was inherited by the inner harness, so `cap_rss.sh`
logged `inherited RLIMIT_AS=2097152 is active; cgroup memory.max is not the
sole memory limit`; the gate is reported as `not_comparable`, not as a pass.

## 6. Hash / fingerprint constraints and follow-up

- `tools/bridge.ml` is inlined into every shipped answer; its SHA-256 moved
  from `7b514cf8eae586cc877fe858f235dbc00cc64db6a96d5a29c84cf63e894abe28` to
  `a24ac4c6c2095e290da5855a404eae5f7a637ba012cc1e8242ae19129a1bef3a`
  (314,341 B). `tests/tools_receipt.rs` pins that digest as `BRIDGE_DIGEST` and
  pins `instrument_text` phrase count 346 (now 351: the five new top-level
  bindings) and inlined-answer part count 390 (now 395), plus recorded
  instrument/inline-answer digests. Those golden updates are a deliberate
  library-change record (the existing source comment says to re-record and
  update `BRIDGE_DIGEST` in the same commit); `tests/tools_receipt.rs` and the
  recorded goldens were re-recorded deliberately in the authorized follow-up
  (section 9); see that section for the new values and passing Rust tests.
  All 18 emitter phase-marker anchors checked by `src/tools/emit.rs` still
  match exactly once.
- `tests/bridge_fwd_cert.py`, `tests/failed_construction_benchmark.py` and the
  standalone extraction blocks are unaffected. `tools/bridge_fwd_mont.ml` hash
  moved to
  `b39adb0c6a42afa1996d271513a31d7ae8f943113108af42bd013b9e9d952433`; its
  `FWD_CERT_STANDALONE` / `FWD_WORD_STANDALONE` blocks are unchanged.
- `tools/failed_construction_benchmark.py` records the `bridge_fwd_mont.ml`
  SHA-256 at run time in its report; no pinned baseline hash was modified.

## 7. Honest limitations

- The exact required 4G `bridge_fwd_cert_selftest.sh` command was refused by
  `tools/cap.sh` because the host had 10G available (< 12G required). The
  2G-capped diagnostic copy of the same script passed 140 checks, and the
  1G-capped real-HOL cache-retention selftest passed 19 checks.
- The bridge-cache before/after measurement uses the shipped bridge prefix in
  the real HOL Light kernel with two-limb synthetic kernel equations and real
  `bridge_aggregates` / `bridge_cert_carrier_kit` calls; it measures structural
  cache entries/context terms/retained payload, not process RSS or OS page
  return. It does not run a full curve proof, so no whole-proof inference count
  is claimed.
- The witness ran with a 2G outer cap (matching its 2G inner cap) because the
  4G outer preflight could not pass; the inner harness logged the inherited
  RLIMIT_AS warning, and the memory gate is `not_comparable` for the unchanged
  compile-policy mismatch reason.
- No claim is made about editing pinned/frozen evidence or goldens; the
  expected `BRIDGE_DIGEST` / golden moves are recorded above for the
  orchestrator.

## 8. Receipt lint

Command: `python3 tools/receipt_lint.py`

Actual output (`receipt_lint.out`, exit 0):

```text
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 9. Follow-up: golden re-record, Rust tests and final verification

With explicit authorization, `tests/tools_receipt.rs` and the one golden fixture
it pins (`tests/fixtures/curve_check_bridge.txt`) were re-recorded for the
deliberate T11.126.14 bridge cache change. No unrelated tests, historical
receipts or pinned/frozen evidence were modified.

Changes recorded:

- `BRIDGE_DIGEST` in `tests/tools_receipt.rs` moved from
  `7b514cf8eae586cc877fe858f235dbc00cc64db6a96d5a29c84cf63e894abe28` to
  `a24ac4c6c2095e290da5855a404eae5f7a637ba012cc1e8242ae19129a1bef3a`.
- A T11.126.14 boundary comment describes the bounded caches (64-entry cap),
  immediate aggregate-context consumption/clear and attempt-scoped clear on
  entry and normal/exception exit via `bridge_attempt_tac`.
- `instrument_reproduces_the_recorded_output`: phrase count 346 -> 351 and
  output digest
  `8303c0d5ebf3c8e55feb72fecf228ce319276ab77d1dca320921e0c75cc1828a` ->
  `cfda69e3daece1c2c63ea20d11890e4287c418dc8fc4bb05e9f98618246e8beb`.
- `inline_answer_reproduces_all_four_recorded_digests`: inlined part count
  390 -> 395 and four digests updated; see
  `research/receipts/t11_126_14-measurements/golden_rerecord.txt` for all old
  and new values.
- `tests/fixtures/curve_check_bridge.txt` regenerated from the new
  `tools/bridge.ml` (`statements=118 hits=0`; lemma line numbers shifted by the
  inserted cache-policy and wrapper lines; fixture sha256
  `398b7e267ee835dafd99c986ad1be60e7e9eabf884b389466152cf1adbd34914`).

### Rust test command and actual output

`free -g` before the passing run (`free_before_cargo_tools_receipt_lowmem.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          82          36           0           7          42
Swap:            125          50          74
```

Default-profile builds under 2G/4G/8G caps failed in `rustc` with LLVM/archive
allocation errors (`rustc-LLVM ERROR: out of memory` at peaks 1,632,396 kB and
3,074,300 kB; `failed to map object file: Cannot allocate memory` at 5,014,452 kB
peak). The passing command uses semantically neutral test-profile memory
overrides (debuginfo off, 16 codegen units, opt-level 0) under a 4G cap:

```bash
tools/cap.sh --timeout 600 4G -- env CARGO_PROFILE_TEST_DEBUG=0   CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0   cargo test --offline --test tools_receipt
```

Actual output (`cargo_tools_receipt.out`, exit 0):

```text
cap.sh: preflight memory available_gb=42 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
   Compiling typenum v1.20.1
   Compiling cfg-if v1.0.5
   Compiling cpufeatures v0.2.17
   Compiling generic-array v0.14.7
   Compiling block-buffer v0.10.4
   Compiling crypto-common v0.1.7
   Compiling digest v0.10.7
   Compiling sha2 v0.10.9
   Compiling tekmerion v0.5.7 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [unoptimized] target(s) in 11.85s
     Running tests/tools_receipt.rs (target/debug/deps/tools_receipt-1283aa7b1ef82f46)

running 10 tests
test curve_check_strips_comments_before_reporting ... ok
test dropin_sweep_argument_parsing ... ok
test inline_answer_splits_phrases_and_skips_directives ... ok
test sealed_court_truncates_templates_to_the_prefix ... ok
test instrument_wraps_a_three_phrase_fixture ... ok
test sealed_court_reads_linenum_from_the_first_inlined_location ... ok
test curve_check_hit_changes_the_exit_code ... ok
test instrument_reproduces_the_recorded_output ... ok
test inline_answer_reproduces_all_four_recorded_digests ... ok
test curve_check_reproduces_the_recorded_report ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s

cap.sh: group=3193373 rc=0 sampled_group_peak_rss_kb=3339024 max_process_vmhwm_kb=1899308 elapsed_s=11.930
```

### Re-runs of existing tests

Host memory later rose to 42G available, so the exact required 4G bridge
selftest was retried and passed (`fwd_cert_selftest_4g.out`, exit 0):

```text
cap.sh: preflight memory available_gb=42 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=140 failures=0)
cap.sh: group=3195786 rc=0 sampled_group_peak_rss_kb=338792 max_process_vmhwm_kb=304904 elapsed_s=63.557
```

`python3 -m unittest tests.test_bridge_fwd_cert tests.test_failed_construction_benchmark tests.test_bridge_cache_retention tests.test_mathematical_transaction -v`
re-run (`unittest_followup.out`, exit 0): `Ran 47 tests in 0.103s / OK`.
`python3 tools/receipt_lint.py`: `0 offender(s)` (`receipt_lint_followup.out`).

All tests run in this task remain green; the only tooling caveat is that the
default Rust test profile exceeds the 8G RLIMIT_AS during `rustc` compilation,
so the passing Rust command uses the explicit low-memory test-profile env
overrides above.

## 10. Evidence index

All committed blobs in `research/receipts/t11_126_14-measurements/`
(largest below 8 MiB):

| File | Bytes | SHA-256 |
|---|---:|---|
| `cache_selftest.out` | 91 | `5ac68fc23b013fc1b063d29bf338229c10f3c626c421557a8c6872d0715fb923` |
| `cargo_tools_receipt.out` | 1380 | `3e9df80f2c6bc3e8c86e6df828cb76c743d5a961f7cd0144ef94ecf8e6b42ef8` |
| `changed_files.sha256.txt` | 793 | `2b5880cf887e4621f43b45640a2e04688c02ee931b20c3e6052e94c66fe3373b` |
| `dev_real_p384.out` | 550 | `88faab716a30b2d24e42883b2daf3e46019b6821326fc2636d8ca3d0a9cd54d5` |
| `dev_real_p384_summary.json` | 4124 | `34d454e45c045bd9e165278b8365c59b249853e958ded5770142e230b86c7770` |
| `free_before_cache_selftest.txt` | 207 | `2f856182a11b9efb36c4f8f55dcff11083fff751d0753f46fc43233a2fdeff87` |
| `free_before_cargo_tools_receipt_lowmem.txt` | 207 | `5d405681bdadf5676e82c3f78b76fb5a788d824b556dc2d4a1f29b3fda8a27a5` |
| `free_before_dev.txt` | 207 | `c04ce4ff97110fee8c254f4dca334f2b8577983600afe47f2e7b8f6f5f4fe343` |
| `free_before_fwd_cert_4g_retry.txt` | 207 | `823f17e5920cc36bd8ceb76d0bc9883d67473e9f8507453ff8d7794c48ebc520` |
| `free_before_measure.txt` | 207 | `36434cf5cf1ae7647455ffbd1ca4d07d8914123d16bf1ec9429845ecd515928d` |
| `fwd_cert_selftest_2g.out` | 76 | `d6288f8f961aefe43f57407598c56e3d3bd7ca6ef4f3649ff4ac6c55ca418edb` |
| `fwd_cert_selftest_4g.out` | 319 | `dbec9dfdb7760affbaa30beb3b3285506c2588bfc241745e1b6c3e679379de36` |
| `fwd_cert_selftest_attempt.out` | 305 | `15260b93eed054a61803934cffb5183b97714afa354753cfca7a82a70f42963a` |
| `gate_dev.json` | 13042 | `66efb76ce0657f56cbaf9e719905d5c5f5d52eb5993beec21d595bc4c39b50a1` |
| `gate_dev.stdout` | 272 | `5c90ca5fc2e27485a3e2f196bc51bb1118d2207025e15ae24582e81660744818` |
| `golden_rerecord.txt` | 1377 | `dc538c97050089c1ada2b654d06e9294d75d202bc0f364838dcdee25945fb0d3` |
| `measure_after.extract.txt` | 1143 | `cf79468f13bb21a05d0a8a6ab62aa6521393b5dff4b9d77a7389dec2d69536f0` |
| `measure_before.extract.txt` | 465 | `086b70f039d23e0d279d684bface18646346ce0a44db38994a1bf50145273710` |
| `receipt_lint.out` | 657 | `e5195396efc7f3699c409e27443d4fb311e26130b6a9106d90e7043779833ffc` |
| `receipt_lint_followup.out` | 657 | `e5195396efc7f3699c409e27443d4fb311e26130b6a9106d90e7043779833ffc` |
| `unittest_focused.out` | 7764 | `b4d85b78f206d0c5ce26800f9b7824e03fe8a61332119e9170fa3556ee5b2c5b` |
| `unittest_followup.out` | 7764 | `b4d85b78f206d0c5ce26800f9b7824e03fe8a61332119e9170fa3556ee5b2c5b` |
