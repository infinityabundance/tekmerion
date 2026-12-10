# XCII.407 — the README, path and supersession inconsistencies are closed

**Status.** **Positive result (bookkeeping + portability).** Three measured
inconsistencies are closed, each at its root:

1. the README ledger tables now agree with `research/axis-a/coverage.csv`
   (**256 accepted**, x86 **136**, total **898**), citing XCII.403 for the
   256th row;
2. `tools/arm_montredc_pass.capture.ml` and `tools/x86_madd_exit.capture.ml`
   carry no host-absolute path: the object is resolved from `TEKMERION_ROOT`
   (set at invocation) or the repository-relative default `.bench/…`;
3. `research/receipts/supersession-events.json` records the XCII.81
   supersession of `x86.bignum_madd` as **reinstated** by the sealed acceptance
   of XCII.403, so `tools/evidence_dimensions.py` no longer refuses
   `a superseded task is also marked accepted`.

No proved statement, tactic, target proof, coverage file or ledger row was
changed. The only tool change is the five-line reinstatement derivation in §3.
The two harnesses re-run to the same markers (madd `0` goals, closed; montredc
the same fail-closed residual, `rc=2`).

**Date.** 9 December 2026. **Queue item.** T11.66.2c (P0). **Branch.**
`staging`.

## 1. README ledger tables → 256 / 187 of 256

`readme_ledger_counts_equal_coverage_csv` parses three things from the README:
the `| **Total** |` architecture row, the bolded number before ` accepted in
total`, and the bolded number before ` are unsupported`. Only the first two
were stale (the third, **642**, already equalled 642 unsupported rows).

Changed, and nothing else in the results tables:

| table | before | after |
|---|---|---|
| Functional-correctness row, `… accepted in total` | `**255**` | `**256**`, naming the sealed hand-guided x86 `bignum_madd` close and citing [`xcii403`](xcii403-madd-closure.md) |
| same row, construction census | `Ledger construction: **211 generated / 44 transplanted / 0 unrecorded**` | `Ledger construction over the prior 255 rows: …` (the census is the prior-255 measurement, as `tests/axis_a_ledger.rs` pins; the 256th is the hand-guided sealed row, not a census row) |
| architecture row `x86` accepted | `135` | `136` |
| architecture row `| **Total** |` | `**255** | **898**` | `**256** | **898**` |

Derivation, not hand-typing: `coverage.csv` has **256** `official_accepted`
rows, **120** ARM + **136** x86, **642** `unsupported`, **0** `superseded`.

Historical prose is left as prose. The paragraph beginning `That is 28.40%
corpus coverage (255/898) … **Solver split:** 186 of 255 …` describes the
255-row population and the **T11.65 update note immediately below it** already
states `256/898 (28.50%)`, `187 of 256` and `642`, explicitly leaving that
paragraph as written. It was not rewritten.

`cargo test --offline --test readme_release_identity`:
`2 passed; 0 failed` (both assertions unchanged).

## 2. No host-absolute path in the two capture harnesses

`portability_scan` reports a file that contains `/mnt/`, `/home/`, `C:\` or
`D:\`. Both harnesses read the object from the git-ignored `.bench` tree, which
is never committed; the committed bytes had pinned this host's path.

Replacement (identical in both files, before the `define_from_elf` call):

```ocaml
(* The executable object is read from the git-ignored `.bench` tree, which is
 * never committed, so its location is resolved at run time instead of being
 * pinned to this host: `TEKMERION_ROOT` names the repository root, and the
 * default is the repository-relative path below (run from the repository
 * root when the variable is unset). *)
let tekmerion_root =
  match Sys.getenv_opt "TEKMERION_ROOT" with
  | Some root when root <> "" -> root
  | _ -> ".";;
let bignum_montredc_object =
  Filename.concat tekmerion_root ".bench/s2n-bignum/arm/generic/bignum_montredc.o";;
```

(`bignum_madd_object` = `…/x86/generic/bignum_madd.o` in the x86 harness.) The
`define_from_elf` form, the object, the statements and every tactic are
unchanged; only the path expression moved into a runtime binding.

`cargo test --offline --test portability_scan`:
`2 passed; 0 failed` (scanner and firing control unchanged).

## 3. The reinstatement of `x86.bignum_madd`

**File.** The brief names `research/axis-a/supersession-events.json`; the file
the tool and the tests read is **`research/receipts/supersession-events.json`**
(`tools/evidence_dimensions.py:280`, `tests/axis_a_ledger.rs:645`). That is the
file changed.

**Why a reinstatement array and a derivation in the tool.** `tools/evidence_dimensions.py`
builds `event_tasks` from the top-level `events` array and refuses when
`event_tasks & accepted_tasks` is non-empty. `events` is append-only historical
evidence: two committed tests read it as the historical superseded set
(`tests/provenance_span.rs:652` — its `unmeasured = audited − events` equality —
and `tests/axis_a_ledger.rs:645`, which derives `events − reinstated`), so the
XCII.81 entry must stay where it is. The file's schema already establishes the
pattern of a second top-level array for a second kind of event
(`identity_events`, added at schema `/2` by XCII.89). XCII.407 therefore:

* keeps the XCII.81 `superseded` entry in `events` unchanged, so the historical
  255-row population and the profile/audit consumers are untouched;
* adds a top-level `reinstatement_events` array with one `reinstated` record for
  the same task (date, reason, both receipts, retained historical rows);
* bumps the schema `tekmerion.supersession-events/2` → **`/3`** and extends the
  note;
* makes the tool derive current status as **`events` minus
  `reinstatement_events`** (the derivation the brief names):

```python
events_doc = load_json(EVENTS)
events = events_doc.get("events", [])
reinstated = {
    event["task"]
    for event in (events_doc.get("reinstatement_events") or [])
    if event.get("event") == "reinstated"
}
…
event_tasks = {event["task"] for event in events} - reinstated
```

The refusal itself is untouched: an event task with **no** recorded
reinstatement still refuses, so the guard is not weakened and no inconsistent
ledger is admitted. The change is backward-compatible with `/2` files
(`get(…) or []`). `tools/evidence_dimensions.py` is not in the brief's
MUST NOT TOUCH list, but it is outside the enumerated write set; the only edit
is the five-line derivation above, and it is required to honour the
reinstatement without deleting historical evidence.

The record (the XCII.81 fields are carried verbatim; `reinstated_*` fields are
new):

```json
{
 "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT",
 "event": "reinstated",
 "historical_status": "OK",
 "superseded_on": "4 December 2026",
 "superseded_reason": "the current tree cannot re-emit it",
 "superseded_recorded_commit": "18126ff",
 "superseded_receipt": "research/receipts/xcii81-superseded-madd.md",
 "historical_rows_retained": ["…/xcii22-provenance-audit.json", "…/xcii25-dependency-closed-replay.json"],
 "historical_verdict": "research/receipts/xcii58-official-eval-madd-shifts.csv",
 "reinstated_on": "9 December 2026",
 "recorded_commit": "cd9c0ec",
 "receipt": "research/receipts/xcii403-madd-closure.md",
 "ledger_receipt": "research/receipts/xcii406-ledger-256.md"
}
```

With that, the tool prints `revoked: yes=0 no=256` (matching
`evidence-dimensions.csv`), and `tests/axis_a_ledger.rs` derives
`current_superseded = events − reinstated = {}`, equal to the empty `superseded`
set in `coverage.csv`. The XCII.22 audit (256 historical rows) still equals
`accepted ∪ events`, and `tests/provenance_span.rs` still sees one event task.
Both files are unchanged and pass.

## 4. Test results (exact, capped)

`free -g` before the runs: `available 59` GB (≥ 3 × 12G). All runs through
`tools/cap.sh 12G`; no cap fired.

```
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline \
    --test readme_release_identity --test portability_scan \
    --test axis_a_ledger --test xcii218_sealed_targets \
    --test provenance_span --test xcii30_identity
     Running tests/axis_a_ledger.rs
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/portability_scan.rs
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/provenance_span.rs
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
     Running tests/readme_release_identity.rs
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/xcii218_sealed_targets.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.18s
     Running tests/xcii30_identity.rs
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap.sh: group=401432 rc=0 sampled_group_peak_rss_kb=116080 max_process_vmhwm_kb=83860
```

`provenance_span` and `xcii30_identity` are the two other committed readers of
`supersession-events.json`; they are run here because §3 changes that file, and
they pin the historical-event semantics that ruled out emptying `events`.

## 5. The two harnesses, re-run after the path change

Runner (scratch, git-ignored `.bench/xcii407/run.sh`): byte-for-byte the
committed build recipe of `.bench/xcii394/build_run.sh` /
`.bench/xcii364/s1probe/build_run_dir.sh`, plus
`export TEKMERION_ROOT="$ROOT"`. Baseline = `git show HEAD:tools/…` (the
absolute-path bytes), new = the working-tree bytes. One HOL process at a time,
every allocating step under `tools/cap.sh 12G`, `RUNTO=2400`.

### 5.1 `tools/arm_montredc_pass.capture.ml` (fail-closed by design)

```
MONTREDC_PROLOGUE_SIM hyps=0 stamp=[1; 2; 3]
MONT_ENTRY_DIV hyps=0 stamp=[1; 2; 3]
===MONTREDC_PASS_FIRST_HALF_OK===
MONTREDC_REMAINING=the arithmetic one-limb recurrence is proved as MONT_BODY_STEP (conservation_check.ml, hyps=0); still open on the machine: (i) instantiate its three DIVISION decompositions from the decoded 0xa4..0xc0 val/bitval outputs (s_k=(z_k+c_k+h_k), low/high of q*m_k, s_k/c2 of s1+low); (ii) the store/index/branch 0xc0..0xd0 and the induction over k=1..n-1; (iii) c_n < B, the outer source add R*a_j at 0xec in 0xd4..0xf8, and the final conditional reduction 0x108..0x14c.
Fatal error: exception Failure("MONTREDC_PASS_INCOMPLETE: prologue + entry + the arithmetic inner-loop recurrence are kernel-checked; the machine instantiation of the recurrence and the rest of the body are the remaining conjuncts")
=== run exit rc=2 ===
cap.sh: group=394819 rc=2 sampled_group_peak_rss_kb=200352 max_process_vmhwm_kb=200352
```

`diff` of the four marker/stamp lines and the fail-closed text between the
baseline and new runs: **IDENTICAL**. `rc=2` is the intended fail-closed exit.

**Default (no environment variable).** The same new binary, run from the
repository root with `TEKMERION_ROOT` unset (`env -u TEKMERION_ROOT`),
prints the same four lines and exits `2`
(`cap.sh: group=400097 rc=2 sampled_group_peak_rss_kb=219440 max_process_vmhwm_kb=219440`).
The repository-relative default thus resolves.

### 5.2 `tools/x86_madd_exit.capture.ml` (closed)

```
PNEZERO_REMAINING=0
===HARNESS_CLOSED===
=== run exit rc=0 ===
cap.sh: group=398020 rc=0 sampled_group_peak_rss_kb=495748 max_process_vmhwm_kb=495876
```

Baseline run: `PNEZERO_REMAINING=0`, `===HARNESS_CLOSED===`, `rc=0`
(`cap.sh: group=395580 rc=0 sampled_group_peak_rss_kb=438028 max_process_vmhwm_kb=438028`).
`diff` of the marker lines: **IDENTICAL**. Goal count `0`; no cap fired (peak
≈ 496 MB).

## 6. Admission and bound observations

### 6.1 `--admit-strict`

```
$ python3 tools/evidence_dimensions.py --admit-strict research/axis-a/observations
admission_mode strict (every mandatory component present, recomputed, bytes verified)
observations 222
admitted 222
…
refused 0
engine_live_bytes mismatch=222 unknown=0 (construction pin retained; not a K_proof input)
```

### 6.2 `--bound-observations`, historical analysis mode (the supersession gate)

This is the mode in which XCII.406 §5 recorded the refusal
`refusing: a superseded task is also marked accepted` (exit 1). After the
reinstatement it completes:

```
$ python3 tools/evidence_dimensions.py --historical-audit \
    --out /tmp/xcii407-dim.csv --evidence-keys-out /tmp/xcii407-keys.csv \
    --bound-observations research/axis-a/observations
wrote /tmp/xcii407-dim.csv
wrote /tmp/xcii407-keys.csv
rows 256
current_emission_rows 255
historically_accepted: yes=256 no=0 unknown=0
valid_proof: yes=256 no=0 unknown=0
currently_reproducible: yes=0 no=44 unknown=212
dependency_closed: yes=256 no=0 unknown=0
artifact_bound: yes=256 no=0 unknown=0
independently_constructed: yes=0 no=44 unknown=212
statement_bound: yes=256 no=0 unknown=0
revoked: yes=0 no=256 unknown=0
currently_admissible: yes=256 no=0 unknown=0
evidence_key: available=222 unavailable=34
proof_key: available=222 unavailable=34
construction_key: available=222 unavailable=34
observation_key: available=222 unavailable=34
collection_key: unknown reason=unavailable-observation-key n=256 type=ordered-log
evidence_key_admitted 222 refused 34
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 16 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=222 unavailable=0 current_artifact_superseded=29
freeze_authenticity: yes
bindings: statement=256/256 executable=256/256 certificate=240/256 semantics=256/256 dependencies=256/256 target_manifest=256/256 kernel=222/256 engine=222/256 configuration=222/256 ledger=256/256 observation=256/256 transcript=222/256 verdict=256/256
exit 0
```

The denominator is **222 admitted bound observations**. Nothing is relabelled:
the observation directory still holds 222 `observation.json` plus 34
`refusal.json` (33 prior accepted tasks + `x86__bignum_madd__BIGNUM_MADD_CORRECT`,
which has only a refusal, `no-audited-answer-identity`). The tool now lists all
**256** ledger rows, marks the 256th unavailable, and `revoked: yes=0 no=256`
agrees with `evidence-dimensions.csv`.

### 6.3 The plain production invocation, and why it still stops earlier

```
$ python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
refusing: engine binding is not fresh: audit engine_sha256=72dd940b069133a657270f35c9032e3395e9845c756581e38a46efba5bb31cb3 is stale (current ea4ed837217270a882985ccc0f6dcab099562499794b9e5fcbe11eb0503b2180)
exit 2
```

This is the pre-existing drift already recorded in XCII.406 §5, not the
supersession guard: `xcii329-accepted-identity-audit.json` is bound to the
freeze whose engine identity is `72dd94…`
(`research/sealed/frozen-superseded-8b6ffa5.json`, which matches all three of
the audit's freeze identities), while the current `research/sealed/frozen.json`
pins `ea4ed8…`. With `--frozen research/sealed/frozen-superseded-8b6ffa5.json`
the freshness gate passes and the run stops at the next pre-existing 256th-row
gap:

```
refusing: audit identity for x86.bignum_madd.BIGNUM_MADD_CORRECT does not match the resolver (audit=None, resolver=1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278)
exit 2
```

`xcii329-accepted-identity-audit.json` has 255 task rows; the resolver now has
an identity for the 256th. Re-minting that audit against the current freeze is
the recorded follow-up (it needs a fresh replay); it is outside this brief and
no evidence file was rewritten. The supersession refusal itself is gone, as
§6.2 shows.

## 7. Files changed

* `README.md` — the two ledger tables (§1); no prose rewrite.
* `tools/arm_montredc_pass.capture.ml`, `tools/x86_madd_exit.capture.ml` —
  the object path only (§2).
* `research/receipts/supersession-events.json` — schema `/3`,
  `reinstatement_events`, `events` retained (§3).
* `tools/evidence_dimensions.py` — the five-line `events − reinstatement_events`
  derivation only; the refusal is unchanged (§3).
* `research/receipts/xcii407-consistency.md` — this receipt.
* `TODO.md` — T11.66.2c marked done.

Commit `T11.66.2c: close the README, path and supersession inconsistencies`,
pushed to `origin/staging`.

## 8. What is claimed, and what is not

**Claimed.** The README's machine-checked counts equal `coverage.csv`
(256 accepted, 898 total, 642 unsupported). Both capture harnesses contain no
host-absolute path and still run to their recorded markers. The ledger records
`x86.bignum_madd`'s supersession as reinstated, and
`tools/evidence_dimensions.py --bound-observations` completes in its historical
mode with 222 admitted observations and 0 revocations.

**Not claimed.** This receipt does not re-mint `xcii329-accepted-identity-audit.json`,
does not rebuild the freeze, does not add an observation record for the 256th
row (the denominator stays 222 over the 255-row observation population), and
does not change any proved statement or ledger row. The supersession derivation
in `tools/evidence_dimensions.py` is the only tool change; the refusal for an
unreinstated event task is unchanged. The production `--bound-observations`
still stops on the two named pre-existing bindings.
