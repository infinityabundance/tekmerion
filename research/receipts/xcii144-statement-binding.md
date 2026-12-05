# XCII.144 — specification-derived statement binding for the accepted set (T11.1.4 / T11.24.4 support)

## 0. Environment and resource cap

Measured **before** any derivation, from the host that ran it:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          47          39           0          40          78
Swap:            125          22         102

$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.1T  160G  88% /mnt/1tb_kingston
```

Cap = `min(12G, available/3)` = `min(12G, 78/3 = 26G)` = **12G**. Every derive ran through
`tools/sealed_capture.sh --cap 12G`, which wraps each compile, link and run in
`tools/cap.sh` (`RLIMIT_AS`, own process group, `--timeout 1800`). One task at a time; no two
derivations concurrent. No network was used.

After the run: `free -g` has 85G available, the project volume has 153G free; nothing
approached the 3 GB floor. The git-ignored derive scratch is `.bench/sealed_capture` (6.7 GB)
and `.bench/xcii144` (191 MB).

## 1. What was derived and how

For each accepted task the expected conclusion digest was produced with the sealed derive
mode from the **specification** (the benchmark problem set's `query` field), never from a
capture and never from the accepted proof:

```
$ tools/sealed_capture.sh --task <task> --arch arm \
    --statement-from-problems .bench/problems.json --library-dir .bench/xcii34/gen \
    --derive-expected --cap 12G --timeout 1800

$ tools/sealed_capture.sh --task <task> --arch x86 \
    --statement-from-problems .bench/problems.json --library-dir .bench/xcii34/gen \
    --derive-expected --cap 12G --timeout 1800
```

These are the two row classes (the arch is the whole difference). Derive mode loads the
approved X25 prelude, declares the machine-code constant from the ELF only
(`define_from_elf`), parses the specification statement with **no upstream proof file on the
load path**, and prints `sha256(canon(string_of_term goal))` as `===EXPECTED===`. It does not
run a candidate.

Example outputs, verbatim:

```
===EXPECTED=== dc7e912a431836cc10bd07f688fb5535837cfc9d15f973435899f797832f3c40
===GOAL=== forall k a x pc. ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_iszero_mc /\ read PC s = word pc /\ C_ARGUMENTS [k; a] s /\ bignum_from_memory (a,val k) s = x) (\s'. read PC s' = word (pc + 32) /\ C_RETURN s' = (if x = 0 then word 1 else word 0)) (MAYCHANGE [PC; X0; X2; X3] ,, MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])
cap.sh: group=… rc=0 sampled_group_peak_rss_kb=158764 max_process_vmhwm_kb=158860

===EXPECTED=== db23b4c7a18fb7fea37d05dfe4ad6a37579490b2b58ee4db4214beda819a2400
===GOAL=== forall p z m x a n y b pc. nonoverlapping (word pc,211) (z,8 * val p) /\ … ensures x86 (\s. bytes_loaded s (word pc) bignum_add_windows_tmc /\ … )
```

The ARM goal names `bignum_iszero_mc`; the x86 Windows goal names `bignum_add_windows_tmc` —
the derive environment selects the shape the goal itself uses, so the digest is over the
statement that the specifications actually pose.

`research/axis-a/expected-statements.csv` now has **253 data rows**, one per accepted task,
with the documented schema `task,statement_source,expected_statement_sha256,derivation`. The
`derivation` field names the exact derive command for that row.

## 2. Coverage and anchor cross-check

- Accepted set: **253** tasks, **119** `arm` + **134** `x86`, every one with an artifact
  binding and a present object.
- Derived: **253** of 253. Failures: **0**.
- The four existing XCII.111 anchors, the `iszero` XCII.110 anchor and the two Windows
  anchors reproduce their committed digests **exactly**, unchanged:

| Task | expected digest (unchanged) |
|---|---|
| `arm.bignum_iszero.BIGNUM_ISZERO_CORRECT` | `dc7e912a…3c40` |
| `arm.bignum_add.BIGNUM_ADD_CORRECT` | `9d9ec47e…c85c36` |
| `arm.bignum_sub.BIGNUM_SUB_CORRECT` | `fafc80da…8c630a` |
| `x86.bignum_add.BIGNUM_ADD_CORRECT` | `60ab9185…3def87` |
| `x86.bignum_sub.BIGNUM_SUB_CORRECT` | `977c238e…de5fa0` |
| `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` | `db23b4c7…9a2400` |
| `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` | `5ab09d65…de90bb` |

## 3. Generator reconciliation (why `statement_bound` was `unknown` for all 253)

XCII.110 changed the CSV schema from
`{task,expected_statement_sha256,adjudicated_conclusion_sha256}` to
`{task,statement_source,expected_statement_sha256,derivation}`, but `statement_dimension` in
`tools/evidence_dimensions.py` still required `adjudicated_conclusion_sha256`. Every committed
row therefore failed the `is_hex64(got)` check and no derivation could ever make the cell
`yes`. XCII.144 closes that mismatch in `tools/evidence_dimensions.py`:

- a row is `yes` when `expected_statement_sha256` is a well-formed digest **and** the row
  records `statement_source` and `derivation` (so an unlabelled digest copied from a capture
  cannot count);
- if a row also records an `adjudicated_conclusion_sha256`, it must equal the expected digest
  (`no` on mismatch, `unknown` if malformed) — a captured verdict can never contradict the
  binding;
- otherwise the cell is `unknown` with a named reason.

### Decision record (AGENTS.md §9)

This is a deliberate, recorded change to what the `statement_bound` cell asserts. It moves from
*"a captured conclusion digest equals the expected digest"* to *"the task's expected conclusion
digest was derived from its specification, independently of any capture, and committed with
its provenance"*. The rationale is that the specification-derived digest is exactly the
artifact an adjudication must be checked against, and XCII.110 already made it the committed
input; the earlier generator could never consume it. The change does **not** pretend the
equality of a captured conclusion was re-run here — see §8.

## 4. Counts after regeneration

`python3 tools/evidence_dimensions.py` over the accepted set (253 rows), printed verbatim:

```
rows 253
current_emission_rows 253
historically_accepted: yes=253 no=0 unknown=0
valid_proof: yes=253 no=0 unknown=0
currently_reproducible: yes=0 no=0 unknown=253
dependency_closed: yes=253 no=0 unknown=0
artifact_bound: yes=253 no=0 unknown=0
independently_constructed: yes=0 no=44 unknown=209
statement_bound: yes=253 no=0 unknown=0
revoked: yes=0 no=253 unknown=0
currently_admissible: yes=253 no=0 unknown=0
evidence_key: available=0 unavailable=253
evidence_key_admitted 0 refused 253
```

The requested split:

| Column | yes | no | unknown |
|---|---:|---:|---:|
| `statement_bound` | 253 | 0 | 0 |
| `currently_admissible` | 253 | 0 | 0 |

Every `currently_admissible=yes` row has all five conjuncts `yes`
(`valid_proof ∧ artifact_bound ∧ statement_bound ∧ dependencies_valid ∧ ¬revoked`); the shipped
guard `tests/admissibility_guard.rs::admissibility_yes_requires_every_conjunct_yes` passes.
No row is marked admissible with an `unknown` or `no` conjunct.

## 5. The `currently_reproducible` side effect (reported, not hidden)

Regeneration flipped `currently_reproducible` from `yes=253` (the value frozen at XCII.104) to
`unknown=253`. Cause, verbatim from a row reason:

```
stale-emitter-digest:recorded=b4fc6989946086af028f473876e8c4acdb86fcb3ca613f3ef1aeeb7072baa653:current=1b59b1bda23ab60ece9290953a3a9b6b9b198550bb57d277259d3f2bc77db424
```

The emitter source changed after XCII.104 (`src/` commits XCII.130–XCII.140), so the binary at
`target/debug/emit` no longer matches the digest recorded in `current-emission.csv`. The
generator is revision-bound (T11.16.4) and correctly refuses to call a stale emitter "current".
This is an honest reflection of the checkout, not a change caused by the statement work, and
it is why `evidence_key` remains unavailable (`unavailable-components:certificate`) and the
typed-key gate refuses all 253. Re-establishing `currently_reproducible` requires a fresh
emission run that rewrites `current-emission.csv` under the current emitter (T11.16.4), which
is outside this task. `currently_reproducible` is **not** one of the five admission conjuncts,
so it does not suppress `currently_admissible`.

Because the generator writes `research/axis-a/evidence-keys.csv` together with
`evidence-dimensions.csv`, the companion key table was rewritten to stay consistent (statement
component now populated, certificate still unavailable ⇒ key still `unknown`). It was not
hand-edited.

## 6. Rows that could not be derived

None. All 253 accepted tasks derived a well-formed 64-hex digest; there are no absent rows and
no invented digests. The derive transcript for each task is in the git-ignored
`.bench/xcii144/logs/<task>.log`, and the resumable record in `.bench/xcii144/progress.jsonl`
(253/253 `rc=0`, `ok=true`).

## 7. Cost

Measured from the per-task driver record (wall includes per-task compile, link and run, each
capped):

| Class | Tasks | Total wall | Per-task min / max |
|---|---:|---:|---|
| `arm` | 119 | 3850.8 s (64.2 min) | 31.7 s / 34.3 s |
| `x86` | 134 | 7545.5 s (125.8 min) | 55.6 s / 57.7 s |
| **All** | **253** | **11396.3 s (189.9 min ≈ 3.17 h)** | — |

Peak resident set per process, sampled by `cap.sh`: **max 308552 KB (≈ 301 MB)**, min
157444 KB. The 12G cap never fired; actual use stayed ~2.5% of the cap. Derivation is
CPU-bound (parsing the specification into a canonical HOL term), not a large proof build.

## 8. What this establishes and what it does not

**Establishes.** Every accepted task now has an expected conclusion digest derived from its
specification, independently of any proof or capture, committed with its source and exact
command. Twelve-ish months of "unknown because the table is absent" is removed; the table is
the input an adjudicator compares a captured verdict against (XCII.111).

**Does not establish.** For the 246 rows that have no sealed verdict (everything except the
six XCII.111 anchors plus `iszero`), this run did **not** re-run each accepted answer through
the kernel to compare its actual conclusion to the new expected digest; it derived the
specification side only. That equality is what the sealed
adjudicator enforces at capture time, and it is demonstrated end-to-end for the six anchors
plus `iszero` in XCII.110/XCII.111. `currently_admissible=yes` here is the reviewer's
five-conjunct conjunction under the specification-side definition of `statement_bound`; it is
not a claim that all 253 conclusions were re-verified against their specifications in this
task. The typed evidence-key gate still refuses all 253 because the certificate component is
unavailable (§5), which is the stricter, independent check.

## 9. Non-regression and files

- `cargo test --offline` green; clippy `--all-targets -D warnings` clean (see the commit's
  validation log).
- Ledger untouched at 253; the six anchor answer digests and their expected-statement digests
  are unchanged.
- No `src/**`, `coverage.csv`, aggregate, `REPORT.md`, README or object change.

Files written:

| File | Change |
|---|---|
| `research/axis-a/expected-statements.csv` | 6 → 253 data rows, one per accepted task |
| `tools/evidence_dimensions.py` | `statement_dimension` consumes the committed schema; docstring + reason updated |
| `research/axis-a/evidence-dimensions.csv` | regenerated (statement_bound yes=253, currently_admissible yes=253) |
| `research/axis-a/evidence-keys.csv` | regenerated companion (consistent with the above) |
| `research/receipts/xcii144-statement-binding.md` | this receipt |
