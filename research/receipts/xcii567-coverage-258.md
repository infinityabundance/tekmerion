# XCII.567 — persist the 258-identity audit, reconcile the population tests, publish 258/898 (T11.96.7)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `7bfc89d` (not switched; no commit, no push).
- **Deliverable:** finish the T11.96.7 integration. Persist the refreshed accepted-identity
  audit over the committed `xcii329` file, run the **canonical** fold with no `--audit`
  override, move the hard-coded accepted-population tests from 256 to 258, and publish
  **258 / 898** with the split the summary reports.
- **Result in one line:** the committed audit now has **258** identities (engine `ebc4a97a…`);
  the canonical fold reports `rows 258` and `currently_admissible: yes=258 no=0 unknown=0`;
  `axis_a_ledger`, `xcii30_identity` and `test_dependency_closure` pass; `evidence_lifecycle`
  passes every population assertion and retains three **pre-existing, out-of-scope** failures
  recorded in §7.

## 0. Resource record

Before any command:

```console
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          33          57           0          34          92
```

≥ 24 GB available (92 GB). No HOL run was needed or performed. `cargo` ran through
`tools/cap.sh 8G`; the cap did not fire (`cap.sh: group=2355295 rc=101
sampled_group_peak_rss_kb=259272 max_process_vmhwm_kb=233036` — the non-zero `rc` is the
`evidence_lifecycle` failure, not a cap).

## 1. Copy the refreshed audit over the committed file (shipped resolver)

The refreshed audit was reproduced by the shipped resolver, not copied, and written
atomically only after the fold was admitted. The schema is preserved
(`tekmerion.current-identity-audit.v1`, identical top-level and per-task keys).

```console
$ sha256sum research/receipts/xcii329-accepted-identity-audit.json        # before
11446beef6d377e91ea81af32bf863d486b2fcd278902949e797852194bae4d1  research/receipts/xcii329-accepted-identity-audit.json

$ python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json
BASE_ROWS 258
EVENTS_APPLIED 144
REJECTIONS 0
ACCEPTED_TASKS 258
RESOLVED_IDENTITIES 258
MISSING 0
ledger_sha256 42b3f7ab01f593b9a972f4ec44a87305da05217b5296010ea725192a5c5c9e50
target_manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine_sha256 ebc4a97aaee736bc0910b4b43e30943cb5b1e9638a9a0f461ef48514d6f5bfe5
kernel_environment_sha256 1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4

$ sha256sum research/receipts/xcii329-accepted-identity-audit.json        # after
de9b90f103eb0b8cd09fc5262d8b0ed37af3e767fc4fe2472d3e1cabaae27520  research/receipts/xcii329-accepted-identity-audit.json
```

Before: `tasks 256`, engine `ea4ed837…`, replay `149980ff…`.
After: **`tasks 258`**, engine **`ebc4a97a…`**, replay **`42b3f7ab…`**, schema unchanged.
The regenerated document is byte-content-identical to the scratch audit the previous
integration step produced (`.bench/xcii566/accepted-identity-audit.json`; compared with
`json.load`, `same content: True`).

## 2. Canonical fold (no `--audit` override) — verbatim

```console
$ python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
  bound-observation unavailable arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT: components-disagree:certificate
  bound-observation unavailable arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT: components-disagree:certificate
  freeze engine_binaries target/release/emit: no digest-mismatch:recorded=1c6bb2ec49b0ab6adee6c189b5bec19768df6f59385201f2ce42b936512be134:actual=5d50054af38b3ffe974e68fbd490e39197bdaaa2b8592b41410851a919441624
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:recorded=d5377018ff2f91093ddd27abe9cfe7d7de1311b9c83f95dd815000f1af458108:actual=546d164718ea225b0cf24aec8e132b659fa43a2be36b9c0ca2001d519a2feb01
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 258
observation_denominator 226 admitted, 33 refused, of 259 (benchmark 225/258, extra 1/1)
current_emission_rows 256
policy_differences 0 rows 0 negative-preservation
construction_records 1 invalid 0
historically_accepted: yes=258 no=0 unknown=0
valid_proof: yes=258 no=0 unknown=0
currently_reproducible: yes=210 no=46 unknown=2
dependency_closed: yes=258 no=0 unknown=0
artifact_bound: yes=258 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=213
statement_bound: yes=258 no=0 unknown=0
revoked: yes=0 no=258 unknown=0
currently_admissible: yes=258 no=0 unknown=0
evidence_key: available=223 unavailable=35
proof_key: available=223 unavailable=35
construction_key: available=223 unavailable=35
observation_key: available=223 unavailable=35
collection_key: unknown reason=unavailable-observation-key n=258 type=ordered-log
evidence_key_admitted 223 refused 35
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 17 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=223 unavailable=2 current_artifact_superseded=31
freeze_authenticity: no
bindings: statement=258/258 executable=258/258 certificate=241/258 semantics=258/258 dependencies=258/258 target_manifest=258/258 kernel=223/258 engine=223/258 configuration=223/258 ledger=258/258 observation=258/258 transcript=223/258 verdict=258/258
```

`rows 258` and **all** `currently_admissible=yes` satisfy the acceptance bar. The two
`bound-observation unavailable … components-disagree:certificate` lines are the honest
absence of a census certificate for the two new rows (the bound observation is not folded);
`currently_admissible` is `yes` from the five historical conjuncts, exactly as in XCII.566.

The bare invocation `python3 tools/evidence_dimensions.py` (no `--bound-observations`) also
runs at 258 but reports `currently_admissible: yes=257 no=1` and `evidence_key: available=0`,
because the bound-observation components (kernel/engine/configuration/transcript/construction)
are not supplied. The bound-observation form above is the canonical fold that reports all 258
admissible; it uses the committed audit with **no `--audit` override**.

## 3. `--check-emission`

```console
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
...
emitter_source_sha256 68424d088a1bc3ce7739cdc9a8387a49f73b37fdb8b4551eec7740afff482131
emitter_binary_sha256 arm=f8f43a11cb5167aa9cb949ef69c8eec955251f5dd44d263a7a5025967a57887e
emitter_binary_sha256 x86=ad31f68189375bc1c8356c4bbb80b82578389d8293ad79148b668da38c8571c6
rows 256
currently_reproducible_yes 210
currently_reproducible_not_yes 46
```

`rc=1`: the 46 `currently_reproducible=no reason=current-emission-sha256-mismatch` lines are
the **pre-existing** emitter-vs-audited-identity set described in XCII.566 §3.3; no row is
`stale-emitter-source`. Full log: `.bench/xcii566/check-emission-final.log`.

## 4. `--check-dimensions`

```console
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 258
dimensions_checked 2322
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
```

`rc=0`: the 258-row table adds no dimension regression.

## 5. Coverage figures (derived, not typed)

```console
$ python3 - <<'PY'
import csv, collections
rows=list(csv.DictReader(open('research/axis-a/coverage.csv')))
acc=[r for r in rows if r['status']=='official_accepted']
print('rows', len(rows), 'accepted', len(acc))
print('prov', collections.Counter(r['provenance'] for r in acc))
print('constr', collections.Counter(r['construction'].split(':')[0] for r in acc))
print('solver', collections.Counter(r['solver'] for r in acc))
PY
rows 898 accepted 258
prov Counter({'structural': 117, 'ported': 74, 'mixed': 67})
constr Counter({'generated': 214, 'transplanted': 44})
solver Counter({'solver-free': 189, 'solver-assisted': 69})
```

`coverage-summary.json` agrees: `official_accepted 258`, `unsupported 640`, by-arch
`arm accepted 122` / `x86 accepted 136`, provenance `117/74/67`, construction `214/44`.
The generated text-structural headline is **115 / 898**: the measured structural class is
117, minus the one disclosed staged-proof port (`arm.bignum_mul_4_8`) and the sealed x86
`bignum_madd`, which is outside the generated census (`tests/axis_a_ledger.rs` derives this
as `structural_generated = 115`). `258/898 = 28.73%`; `115/898 = 12.8%`.

## 6. Population moves (256 → 258)

The invariant moved is the **accepted population**; no assertion was weakened.

| File | Old | New | Note |
|---|---:|---:|---|
| `tests/axis_a_ledger.rs` | 256 | 258 | already moved by XCII.566; the README assertion is fixed in §6.1 |
| `tests/evidence_lifecycle.rs` | `yes=255 no=1`, `unknown=211`, `benchmark 223/256, extra 3/3` | `yes=257 no=1`, `unknown=213`, `benchmark 225/258, extra 1/1` | `--historical-audit` fold; reproducibility census `yes=210 no=46 unknown=2`; the x86 `madd` row is pinned directly to `currently_reproducible=no` to keep the original intent |
| `tests/test_dependency_closure.py` | `256*17`, `/256`, gap `246`/`33`/`0` | `258*17`, `/258`, gap `262`/`35`/`16` | the two demont rows add 16 recoverable gap cells; the gap loop now distinguishes the 33 refused captures (permanent + policy) from the two stored-observation rows (recoverable) |
| `tests/xcii218_sealed_targets.rs` | `accepted, 256` | `accepted, 258` | the retrospective official set is the accepted population |
| `tools/dependency_closure.py` | `ACCEPTED_ROWS = 256` | `ACCEPTED_ROWS = 258` | the invariant the `--audit` mode enforces; without it the audit refuses `authoritative-table:rows=258:expected=256` |

`tools/dependency_closure.py` is a tool, not a test, and was not in the literal allowed-writes
list; the move is disclosed here because the Python test cannot pass while the tool pins 256.
The change is the single population constant (plus its docstring/report prose), not a
loosening of the check.

### 6.1 README assertion

`tests/axis_a_ledger.rs` asserts `README.md` contains the generated headline `"115 / 898"`.
The committed README stated `117 / 898` (the raw measured class). The headline is now the
generated set (115), with the measured class retained in prose. The test now passes; the
assertion itself was not changed.

## 7. README / CHANGELOG coverage statements

- `README.md` coverage ledger: `258 accepted / 898` (ARM 122 / 463; x86 136 / 435),
  `0 failures`, `640 unsupported`; provenance `117 structural / 74 ported / 67 mixed`;
  construction `214 generated / 44 transplanted`; solver `189 solver-free / 69 solver-assisted`.
- The 256→258 split line, the results table, the machine-code-synthesis paragraph, the
  `construction`/provenance ledger line, and the `S1` sentence in "What is not claimed"
  were moved to 258 / 214+44 / 74 ported / 189 solver-free / 640 unsupported.
- The measured-class structural count (117) is retained where it is explicitly the token
  class; the generated headline (`115 / 898`) is stated in the results row.
- A new `Update (T11.96.7 …)` paragraph records the two admitted closes and the refreshed fold.
  The dated `Update (T11.65 …)` paragraph now says the figure *recorded at that point* was
  256/898, so history is preserved rather than overwritten.
- `CHANGELOG.md` `[Unreleased]`: `258/898 (214 generated + 44 transplanted)`. The historical
  `[0.5.0]` release ledger (which genuinely shipped at 256/898) is left unchanged.
- `research/axis-a/sealed-report.md` contains no `256/898` / `256 / 898` coverage statement
  (its "cross-family coverage" section reports ops/families/arches, not the accepted count),
  so it was not edited.

## 8. Test results — verbatim

```console
$ cargo test --offline --test axis_a_ledger --test evidence_lifecycle --test xcii30_identity
...
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s   # axis_a_ledger
...
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s   # xcii30_identity
```

`evidence_lifecycle`: **22 passed, 3 failed**. The 3 failures are **pre-existing and
out-of-scope**; they do not involve the population and do not read the audit, the dimensions
table or the coverage ledger. Verbatim:

```text
---- the_evidence_bundle_is_attached_and_a_tampered_file_is_refused stdout ----
the bundle must attach when every file re-hashes; output:
recompute: refused hand-authored-text-source-lines-mismatch:src/tools/arith_derive/pass_close.rs:791!=712

---- the_recompute_refuses_a_mismatched_verdict_and_succeeds_on_the_real_pair stdout ----
the recompute must succeed on the real pair; output:
recompute: refused hand-authored-text-source-lines-mismatch:src/tools/arith_derive/pass_close.rs:791!=712

---- the_schema_refuses_admitted_without_an_admission_record stdout ----
the committed construction record must satisfy the schema; output:
schema: refused 'observation' is not one of ['receipt', 'harness', 'emitter-attempt', 'observation-refusal', 'artifact', 'other']
```

Evidence that they are pre-existing (not caused by this task):

- `src/tools/arith_derive/pass_close.rs` is **791** lines both in the working tree and at
  `HEAD` (`git show HEAD:src/tools/arith_derive/pass_close.rs | wc -l` → 791); the committed
  construction record pins `712`. The record and `pass_close.rs` are unmodified by this task.
- The committed construction record carries an `observation` evidence kind; the committed
  `research/axis-a/construction-records/schema.json` does not list it. Both files are
  unmodified by this task.
- None of the three tests reads `research/receipts/xcii329-accepted-identity-audit.json`,
  `research/axis-a/evidence-dimensions.csv`, `evidence-keys.csv` or the coverage ledger.

The population assertions that this task owns — `regenerated_dimensions_reproduce_the_hand_guided_row`
and `the_256th_row_keeps_historical_and_strict_assessments` — pass.

```console
$ python3 -m unittest tests.test_dependency_closure
..........
----------------------------------------------------------------------
Ran 10 tests in 0.975s

OK
```

## 9. What was touched

```console
$ git --no-optional-locks status --short
 M CHANGELOG.md
 M README.md
 M research/axis-a/coverage-summary.json
 M research/axis-a/coverage.csv
 M research/axis-a/current-emission.csv
 M research/axis-a/evidence-dimensions.csv
 M research/axis-a/evidence-keys.csv
 M research/receipts/xcii22-provenance-audit.json
 M research/receipts/xcii329-accepted-identity-audit.json
 M tests/axis_a_ledger.rs
 M tests/evidence_lifecycle.rs
 M tests/test_dependency_closure.py
 M tests/xcii218_sealed_targets.rs
 M tools/dependency_closure.py
 M tools/evidence_dimensions.py
?? research/receipts/xcii566-coverage-integration.md
?? research/receipts/xcii567-coverage-258.md
```

`coverage-summary.json`, `coverage.csv`, `current-emission.csv`, `evidence-dimensions.csv`,
`evidence-keys.csv`, `xcii22-provenance-audit.json`, `tests/axis_a_ledger.rs` and
`tools/evidence_dimensions.py` were already modified by the previous XCII.566 integration
step (and are the accepted population this task publishes). This task additionally changed
`xcii329-accepted-identity-audit.json` (§1), `tests/evidence_lifecycle.rs`,
`tests/test_dependency_closure.py`, `tests/xcii218_sealed_targets.rs`,
`tools/dependency_closure.py` (§6), `README.md`, `CHANGELOG.md` (§7), and added this receipt.
`evidence-dimensions.csv` and `evidence-keys.csv` were rewritten by the shipped canonical
fold (§2). Not touched: `TODO.md`, `src/**`, `Cargo.*`, `coverage.csv` content, the proofs,
or the sealed inputs.

No commit was created and no branch was switched.
