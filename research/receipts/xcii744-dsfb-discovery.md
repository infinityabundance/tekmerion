# XCII.744 — T11.116.23 production DSFB (residual-directed discovery) obstruction-directed discovery

T11.116.23 (P1). This receipt records the standalone typed obstruction-directed
relationship discovery prototype added to `tools/incremental_dsfb.rs`
(`discover` subcommand), its exact semantic validation of candidate
relationships against a declared `tekmerion-dsfb-semantics/v1` machine-semantics
file, the committed synthetic restricted-typed fixture
`research/fixtures/dsfb-discovery/folded_correction.*`, the independent exact
native certificate replay, and the tests/checks. No `src/**` file changed
(no refreeze/source-identity protocol triggered); no human proof file or
`.bench` proof tree was read or listed
(`research/axis-a/proof-consultations.jsonl` remains 0 lines); no coverage,
reserve, admission, soundness or HOL/kernel speed claim is made.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit
  `9ee73908c0b2ba28e8e66bae2b9c377081b229bc`
- mark/derived-report commit `fbaa0cdca22011aaa1d1b60e8139d4f90f0b2b1d`
- supersedes: []
- superseded_by: null
- Task: T11.116.23 (P1), under decision 0010 (`16G` heavy cap)
- Related: `AGENTS.md` §4/§7a/§7b, `TODO.md` T11.116.23, XCII.734/735/741,
  `tools/incremental_dsfb.rs`, `tools/sparse_linear_cert.rs`,
  `tools/native_arith_check.rs`, `src/tools/arith_derive/relationship_discovery.rs`,
  `src/tools/arith_derive/relational_canonical.rs`.

Repository state line generated with `sh tools/receipt_state.sh` after the
implementation and mark commits and before this receipt was added:

```text
base=fbaa0cdca22011aaa1d1b60e8139d4f90f0b2b1d branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

`tools/incremental_dsfb.rs discover` now consumes a base relation system,
a declared exact linear machine-semantics file with supplied nonnegativity
witnesses, and typed relationship candidates; it independently certifies each
candidate by exact rational span membership against the semantics facts before
selection, rejects irrelevant (`r^T v = 0`) and unsound/refused candidates,
discovers the required relationships one at a time through exact obstruction
witnesses, proves each retained relationship is necessary by removal
witness, and emits a `tekmerion-native-arith-cert/v1` certificate that
`tools/native_arith_check.rs` independently verifies.  On the committed
synthetic restricted-typed instance `folded_correction` (`2x11` base, exact
obstruction witness `v = c=1/1 ; e^T v = 1/1`) it discovers the five required
relationships `c7,c8,c9,c10,c11` (carry bound, conditional correction,
zero-borrow, modular cancellation congruence, quotient bound), refuses
relevant-but-false `c0` (`c = 0`, dot `1/1`) and the other nine non-accepted
candidates (10 of the 15 typed candidates are non-accepted: 1 false-but-relevant,
1 not-entailed, 2 certified-irrelevant, 6 typed class/invalid refusals), and
emits certificate digest
`821b42b3516b35e6c0751b932dcd9aceb74fe90257bc96081fe90c11629f32dd`.

## 2. Files added/changed

Digests are `sha256sum` on the committed implementation tree:

| path | role | size (B) | sha256 |
|---|---|---:|---|
| `tools/incremental_dsfb.rs` | standalone incremental DSFB engine + new `discover` subcommand: strict `tekmerion-dsfb-semantics/v1` and `tekmerion-dsfb-relationships/v1` parsers, exact span/refutation validation with `lambda`/`mu` evidence, typed obstruction-directed selection, minimality/removal-witness check, exact final certificate and strict JSON output | 188,978 | `1d5e2c53be9cf56d4257a3295b7e87baf69560bbb2c0e9edf6eadfd77f8dca31` |
| `tests/test_dsfb_discovery.py` | 4 stdlib-only Python tests: independent exact witness/semantic-evidence/certificate replay in `fractions.Fraction`, native check and tamper rejection, determinism/schedules, unsound-relevant obstruction refusal, malformed/adversarial inputs | 25,717 | `759be276f0e785cf9ff3b3c8f3494818f895a1e5aefb7a4e5e82e481d9b4d8c7` |
| `research/fixtures/dsfb-discovery/folded_correction.system` | synthetic base relation system (`2x11`), genuinely obstructed | 217 | `91c92cd3d5f2fb312b36b068b34bf1e5288f5f395753736ccf31d2cd9f912d78` |
| `research/fixtures/dsfb-discovery/folded_correction.semantics` | declared exact machine-semantics facts `s0..s12` + nonnegativity witnesses `cr >= 0`, `qr >= 0` | 561 | `2868ce20eb48c7ecc0c6a60009888b3dd1405a65c6e8034f587f96b56521f7d7` |
| `research/fixtures/dsfb-discovery/folded_correction.relationships` | 15 typed candidates: 5 required valid relations, 1 false-but-relevant, 1 not-entailed, 2 certified-irrelevant, 6 typed class/invalid refusals | 1,571 | `c412858aad3a246b186a6378f0821f5f8eae154ed366b2f577e72a13f56c12cb` |
| `research/fixtures/dsfb-discovery/README.md` | fixture provenance and expected dispositions | 2,675 | `649d992602087ad934e7eff40ce17b6fc4962689f77eba09f8cfc9dd55249065` |
| `research/receipts/xcii744-dsfb-discovery-evidence.json` | deterministic full discovery output (evidence report, 17,862 B) | 17,862 | `59c4d3374a62e3af2147bddb084636636ee2332006bcb062de9fdee3bec11e00` |

Mark/derived-report commit `fbaa0cdc` changed `TODO.md`, `research/DASHBOARD.md`,
`research/dashboard.json`, `research/axis-a/lifecycle-perf-receipt.{json,md}`,
`research/axis-a/performance-ambitions.{json,md}` and
`research/receipts/xcii739-lifecycle-perf-capture.json` (recaptured because the
probe includes `tools/incremental_dsfb.rs` read-only).  `research/axis-a/marginal-cost.{json,md}`
and `research/axis-a/coverage-frontier.{json,md}` were regenerated and
`--check` passed byte-current (no byte diff remained).

No `src/**`, frozen sealed-clean manifest/meta, or `research/sealed/frozen.json`
file changed relative to base `94d02708`:

```text
$ git --no-pager diff --name-only 94d02708 HEAD -- src research/sealed/frozen.json research/sealed/sealed-clean | wc -l
0
```

## 3. Discovery mechanism and validation boundary

- **Declared semantics inputs.**  `parse_semantics` strictly parses
  `tekmerion-dsfb-semantics/v1`: `source=<token>`, `facts=<n>`, canonical exact
  linear forms `fact=s0 ...`, `nonneg=<m>`, and explicit
  `nonneg=n0 atom=<atom> lower=<rational> source=<token>` witnesses.  Duplicate
  witness atoms, noncanonical rationals, CRLF, blank lines, bad IDs/tokens and
  counts are refused as malformed.  Semantics facts are checked for
  inconsistency (`facts` deriving `1 = 0` is refused).  `parse_typed_relationships`
  strictly parses `tekmerion-dsfb-relationships/v1` with fixed field order for
  `unit`, `equality`, `affine`, `congruence` (explicit quotient or `quotient=none`
  refusal), `carry_bound`, `bounds`, `product`, `recurrence`,
  `opaque_recurrence` and `correction`.
- **Independent truth validation.**  Before any selection, every candidate is
  translated to its exact rational linear relation when faithful and checked
  by exact rational RREF elimination against the semantics facts: `r` is
  certified only when `r` lies in the rational span, producing denominator-
  cleared `lambda`/`mu` evidence independently replayed by
  `verify_forms_identity` and `verify_matrix_residual`.  A relation outside the
  span is distinguished as `false_under_facts` when semantics facts plus `r`
  derive `1 = 0`, otherwise `not_entailed`; both are refused.  Non-faithful or
  unsupported candidates return typed refusals (`needs_nonnegativity_witness`,
  `nonlinear_term`, `needs_quotient_witness`, `uncertified_recurrence`,
  `invalid_candidate`) and are never selected even when their diagnostic
  relation has nonzero `r^T v`.
- **Obstruction-directed selection.**  The base system is kept in the
  incremental exact RREF/nullspace/residual state.  At each step the exact
  witness `v` (`A v = 0`, `e^T v = 1`) is rechecked against the current original
  rows, every remaining candidate is scored by exact sparse `r^T v`, certified
  candidates with `r^T v = 0` are recorded `irrelevant`, only certified
  candidates with `r^T v != 0` enter deterministic scheduling
  (`input`/`cost`/`effect`/`ratio`), and the selected relation is added one at
  a time.  If no certified relevant candidate remains, the run returns a typed
  `obstructed` refusal with the exact witness and no certificate.
- **Minimality/necessity and final exact verification.**  After closure a
  deterministic deletion pass removes any redundant accepted relation.  For
  every retained relationship, deleting it leaves a fresh system obstructed
  and records the exact removal witness (`required_each = true`).  The final
  certificate is extracted from the final RREF basis over `base facts +
  retained relationship forms`, re-verified as an exact scaled form identity
  and sparse matrix residual, sealed with a canonical SHA-256 payload digest,
  and independently replayed by `tools/native_arith_check.rs`.
- **Named scope/integration boundary.**  This is a standalone prototype for a
  restricted typed linear semantics + declared candidate library.  It does not
  automatically extract semantics facts or candidate relationships from raw
  decoded assembly, and it is not wired into
  `src/tools/arith_derive/relationship_discovery.rs`, `defect.rs`, the
  relational canonical emission path or the kernel verdict path.  That
  automatic extraction/integration is the exact remaining blocker; no
  discovery is faked from syntax alone.

## 4. Checked discovery instance (actual output)

Command and native verification:

```text
$ /tmp/incremental_dsfb_check discover research/fixtures/dsfb-discovery/folded_correction.system \
    --semantics research/fixtures/dsfb-discovery/folded_correction.semantics \
    --relationships research/fixtures/dsfb-discovery/folded_correction.relationships \
    --schedule cost --out /tmp/folded_correction.cert --json \
    > research/receipts/xcii744-dsfb-discovery-evidence.json
$ /tmp/native_arith_check verify /tmp/folded_correction.cert
VERIFIED kind=scaled-linear-identity facts=7 nonzero_coeffs=5 atoms=12 scale=1 payload_bytes=453 digest=821b42b3516b35e6c0751b932dcd9aceb74fe90257bc96081fe90c11629f32dd
```

Selected evidence from the committed JSON (all exact):

```text
success=true initial_in_span=false initial_rank=2 initial_nullspace_dim=9
initial_obstruction: v = c=1/1 ; e^T v = 1/1  (witness_lead=0, exact=true)
semantics: source=synthetic-limb-fold-v1 facts=13 nonnegativity_witnesses=2
accepted=[c7,c8,c9,c10,c11] removed_by_minimisation=[] required_each=true
steps:
  1 lead=0 selected=c7 carry_bound dot=1/1 rank=3 inspan=false
  2 lead=1 selected=c8 conditional_correction dot=1/1 rank=4 inspan=false
  3 lead=3 selected=c9 unit dot=1/11 rank=5 inspan=false
  4 lead=9 selected=c10 congruence dot=1/1 rank=6 inspan=false
  5 lead=11 selected=c11 carry_bound dot=1/11 rank=7 inspan=true
relationships (all validated=true; identities and matrix residuals verified):
  c7  carry_bound            c + cr = 15
  c8  conditional_correction raw - corr - 11*d = 0
  c9  unit                   d = 0
  c10 congruence             mod_in - mod_out - 11*q = 0
  c11 carry_bound            q + qr = 1
candidate refusals/relevance:
  c0  unit c=0         refused false_under_facts       first_dot=1/1 (relevant!)
  c1  zero affine      irrelevant validated=true       first_dot=0/1
  c2  unit ghost=0     irrelevant validated=true       first_dot=0/1
  c3  bounds           refused needs_nonnegativity_witness
  c4  product          refused nonlinear_term
  c5  congruence       refused needs_quotient_witness
  c6  opaque recurrence refused uncertified_recurrence
  c12 carry_bound      refused needs_nonnegativity_witness first_dot=1/1
  c13 carry_bound      refused invalid_candidate (negative upper)
  c14 unit mod_out=0   refused not_entailed first_dot=0/1
final certificate: scale=1 nonzero_coeffs=5 fact_count=7 residual_rows=15
  forms_terms_checked=22 digest=821b42b3516b35e6c0751b932dcd9aceb74fe90257bc96081fe90c11629f32dd
```

The five removal witnesses are exact obstructions of the base system plus the
other four retained relationships (`reported in final.removal_witnesses`), so
every discovered relationship is required.  The tests independently parse the
semantics facts, candidate relation forms, `scale`/`lambda`/`mu` evidence and
emitted certificate and check them with Python exact `Fraction` arithmetic, so
the validation does not rely only on the tool's own boolean fields.

## 5. Tests (actual outputs)

Capped 16G, sequential, one heavy process at a time, with the session ledger
`.bench/t11_116_23/sessions.jsonl`:

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t11_116_23/sessions.jsonl \
  tools/cap.sh --timeout 600 16G -- python3 -m unittest tests.test_dsfb_discovery -v
test_adversarial_malformed_inputs_are_refused ... ok
test_discovery_instance_obstruction_validation_and_native_verification ... ok
test_discovery_output_and_certificate_are_deterministic ... ok
test_unsound_candidate_with_nonzero_relevance_is_refused_and_obstructed ... ok
----------------------------------------------------------------------
Ran 4 tests in 2.376s
OK
cap.sh: group=2409716 rc=0 sampled_group_peak_rss_kb=327800 max_process_vmhwm_kb=358316 elapsed_s=2.419

$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 600 16G -- python3 -m unittest tests.test_incremental_dsfb -v
... 12 tests ...
Ran 12 tests in 3.784s
OK
cap.sh: group=2409985 rc=0 sampled_group_peak_rss_kb=377256 max_process_vmhwm_kb=351860 elapsed_s=3.825

$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 1200 16G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 412 tests in 57.005s
OK (skipped=1)
cap.sh: group=2410352 rc=0 sampled_group_peak_rss_kb=554584 max_process_vmhwm_kb=519836 elapsed_s=57.085

$ python3 tools/session_budget.py --ledger .bench/t11_116_23/sessions.jsonl
kernel_sessions=7 elapsed_s=63.916 max_session_s=57.085 nonzero_rc=0
```

Test coverage includes: exact initial obstruction `A v = 0, e^T v = 1`;
independent exact semantic span evidence replay for every discovered relation;
relevance rejection (`c1`, `c2`) and dynamic zero/nonzero relevance; refusal of
unsound/refused candidates despite nonzero relevance (`c0`, `c12`, and a
terminal system with only `c0`/`c1` returning `obstructed` with witness and no
certificate); final certificate digest, exact Python identity replay, native
`native_arith_check.rs` verification and re-sealed tampered certificate
rejection; deterministic byte-identical repeated output/certificate and all
four schedules; removal witnesses for every retained relationship; 29 malformed
semantics/relationship variants plus inconsistent semantics, missing files,
missing flags, unknown schedule and `--max-steps` exhaustion.

## 6. Resource record, checks and blob sizes

Host resources before the heavy runs (`free -g`, `df -h .`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          71          28           0          24          53
Swap:            125          54          71

Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T  101G  93% /mnt/1tb_kingston
```

Every compilation/test run ran through `tools/cap.sh` with a 16G cap (or its
internal 4G probe build cap), sequentially, no cap fired.  No HOL process was
run and no proof tree was touched.  Proof access status and exposure log:

```text
$ python3 tools/proof_access.py status
locked=true content_read=false (roots mode 0000)
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Checks (verbatim summaries):

```text
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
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
BASE_ROWS 279 / EVENTS_APPLIED 165 / REJECTIONS 0 / ACCEPTED_TASKS 279 / RESOLVED_IDENTITIES 279 / MISSING 0
$ python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=1fd7e73575cfbdff0cbf7cd9a3733de888e7119245b672ebe361bd1852f10324 bytes=6175352 stored=1779272
verify: emit_x86 ok digest=465e7133b2d25b6da4bce33cacd380934af4e7538b1484d0b7982a35ad5866c7 bytes=6321848 stored=1807152
verify=ok artifacts=2 store=research/sealed/artifacts
```

Blob-size check over committed new/changed paths (all below the 8,388,608-byte
limit):

```text
$ git ls-files -s -- tools/incremental_dsfb.rs tests/test_dsfb_discovery.py \
    research/fixtures/dsfb-discovery research/receipts/xcii744-dsfb-discovery-evidence.json \
    research/receipts/xcii739-lifecycle-perf-capture.json \
  | awk '{print $2}' | git cat-file --batch-check='%(objectsize) %(rest)' | sort -rn
188978 tools/incremental_dsfb.rs
45765 research/receipts/xcii739-lifecycle-perf-capture.json
25717 tests/test_dsfb_discovery.py
17862 research/receipts/xcii744-dsfb-discovery-evidence.json
2675 research/fixtures/dsfb-discovery/README.md
1571 research/fixtures/dsfb-discovery/folded_correction.relationships
561 research/fixtures/dsfb-discovery/folded_correction.semantics
217 research/fixtures/dsfb-discovery/folded_correction.system
```

## 7. Honest limits and scope

- **Synthetic restricted semantics, not a real routine proof.**  The fixture
  is a deliberately small declared exact linear model of fold/carry/quotient/
  conditional-correction semantics.  It demonstrates genuine obstruction,
  exact semantic validation, directed discovery and independent exact final
  verification; it does not claim a proof of any hardware routine or any new
  benchmark coverage.
- **Exact integration blocker.**  Automatic derivation of machine-semantics
  facts and candidate relationship libraries from raw decoded instruction
  semantics, and wiring into `src/tools/arith_derive/relationship_discovery.rs`,
  `defect.rs`, relational canonical emission or the kernel verdict path, is not
  implemented here.  The tool consumes explicitly declared semantics and typed
  candidates; discovery is never inferred from syntax alone.
- **Standalone prototype, not a proved checker.**  Exact rational replay and
  `native_arith_check.rs` are independent of the solver, but the parsers,
  elimination code and reused `exact_int.rs` are not mechanically verified; no
  G3/soundness claim is made.  The semantics fragment is linear equalities plus
  explicitly supplied nonnegativity witnesses; inequalities are not inferred.
- **No coverage/reserve/HOL speed claim.**  No coverage cell, admission,
  reserve population, trusted base, frozen manifest or kernel semantics
  changed; proof exposure log remains 0 lines; no HOL process or human proof
  file was accessed.
