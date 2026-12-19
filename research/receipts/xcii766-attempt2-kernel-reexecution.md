# XCII.766 — T11.119.3 attempt-2 kernel re-execution after resource fault (capped at 6G cgroup RSS cap)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.119.3 (P0)
- Related: `research/sealed/reserve3/attempt2/run-result.json`,
  `research/receipts/xcii765-attempt2-reexecution-preparation.md`,
  `research/receipts/xcii750-void-attempt1-attempt2-cold-spend.md`,
  decision 0024 (`research/decisions/0024-rss-cgroup-cap-for-attempt2-reexecution.md`)

Repository state recorded with `sh tools/receipt_state.sh` before this receipt
was added:

```text
base=55f9c96e820dfa7215c8f504fb687a21c4d7b505 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Summary

- **Naming.** This is a **kernel re-execution after resource fault for attempt
  2; first attempt was voided at routing; second attempt's one permitted kernel
  replay was capped at 2G RLIMIT_AS before any verdict; this is not a new
  attempt**. Attempt 2 remains the second attempt and its target remains spent.
- **Preregistered and OTS-anchored before execution.** Deterministic
  `research/sealed/reserve3/attempt2/reexecution/preregistration.json` (14,459 B,
  sha256 `b490354e46a01bea81e4bef678e13c8713f65925bb851e3cf1097e0709a607d4`)
  was stamped with OpenTimestamps before any kernel run
  (`preregistration.json.ots`, 980 B, sha256
  `a66085f9bbda85918b99ae4bf75d7e924e37d206040134f4b413fb7b1f1e01ee`).
  `ots info` reports `File sha256 hash: b490354e...` and pending remote
  calendar attestations (four calendars submitted; no confirmed Bitcoin
  timestamp claimed). The preregistration bytes were not edited after
  stamping.
- **Preflight (hash-only).** All pinned input, image, helper-library,
  manifest, query, object, answer and historical engine/adjudicator hashes
  verified (`all_pinned_matches: true`, `mismatches: []`). Live 0.5.7 files
  that differ from the historical attempt-2 pins (`frozen.json`, live
  emitters/guard/adjudicator, live capture driver) were documented and not
  modified; none of those differing live binaries was executed. The historical
  attempt-2 adjudicator `ffe7906c...` was copied from
  `target/release/deps/adjudicate-4a82fac2cdd31dcc` to
  `.bench/t111119/reexecution/adjudicate-ffe7906c`. The historical capture
  driver `bce37433...` was materialized byte-identically from commit
  `2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1` (the live driver changed after
  attempt 2 in `c9223338` and `9f82dfbc`).
- **Pre-kernel launch refusal (recorded honestly).** The first invocation of
  the exact preregistered command returned rc=4 in 0.070 s with
  `sealed_clean_capture: refused: no expected statement digest`: the
  historical driver copy's `ROOT = Path(__file__).resolve().parent.parent`
  resolved to `.bench/` when the script sat under
  `.bench/reexec-historical-tools/`. No workdir, plugin, cold binary, kernel
  process or adjudicator ran (`kernel_replays_started: 0`). The byte-identical
  historical driver was placed at `.bench/sealed_clean_capture_bce374.py` and
  the preregistered path `.bench/reexec-historical-tools/sealed_clean_capture.py`
  was made a symlink to it, so its resolved `parent.parent` is the repository
  root; preregistration and `.ots` bytes were unchanged. The exact
  preregistered command was then executed once as the one and only kernel
  re-execution.
- **Single kernel re-execution outcome: `capped` (cgroup v2 RSS cap fired).**
  The kernel re-execution started one cold kernel under
  `tools/cap.sh --timeout 1200 16G -- tools/cap_rss.sh 6G -- ... --cap 16G --timeout 900`.
  It hit the 6G cgroup `memory.max`: `memory.peak_bytes=6442450944`
  (`memory.peak_kb=6291456`) equals `memory.max=6442450944`,
  `memory.events.max=5158`, `oom=3`, `oom_kill=2`. The cold kernel process
  group was SIGKILLed (rc=137) after 54.980 s; the capture parent was also
  OOM-killed before it could write the capture manifest, invoke the
  adjudicator, or print its summary (outer rc=137, 64.063 s wall). No kernel
  verdict, `CheckedVerdict`, `conclusion_sha256`, residual term or adjudicator
  result was produced. Recorded as **capped**; no retry, no second target, no
  constructor/verifier/answer change.
- **Artifact identities.** `cold_bin` matched the historical expected digest
  `57b5711e3e78985af8c8f1433992ef03e793ef6b55369d83bf37be394cf56bd2` exactly.
  The generated plugin digest was `05ad2c52965d2a726c49bf8b280712b37e0bfe4922b128946c8df2effab0dd3c`
  (1,892,256 B), **not** the historical attempt-2 plugin digest
  `19104fb9165d36a38cfd1e591ffa6dec2b477ebe360be63a4692a7e69104aec9`
  (1,892,248 B); this is recorded as a mismatch (see §5). The plugin source
  (which contains the answer) was never read or printed; only sizes and
  digests were compared.
- **Limits.** No coverage, admission, reserve or theorem-status claim is made;
  the target remains spent; no reserve/coverage/evidence ledger was changed;
  no evaluator was run; no human proof or proof source was read (proof
  exposure log 0 lines); the answer was handled hash/size only and its text
  was never read or printed.

## 2. Files created (bytes + actual SHA-256)

| File | Bytes | SHA-256 |
|---|---:|---|
| `research/sealed/reserve3/attempt2/reexecution/preflight-verification.json` | 20,400 | `a13ca6e031eb137b9d5b619e3c6f5972fb4a39e7e7a9cb026669b32b94c329ae` |
| `research/sealed/reserve3/attempt2/reexecution/preregistration.json` | 14,459 | `b490354e46a01bea81e4bef678e13c8713f65925bb851e3cf1097e0709a607d4` |
| `research/sealed/reserve3/attempt2/reexecution/preregistration.json.ots` | 980 | `a66085f9bbda85918b99ae4bf75d7e924e37d206040134f4b413fb7b1f1e01ee` |
| `research/sealed/reserve3/attempt2/reexecution/run-result.json` | 22,895 | `7b75fd13e0a8b6883eeeecbd3e35044f99f0d7dca354e421063908aed14e3167` |
| `research/experiments/xcii766/prerun-resources.txt` | 562 | `5219218178e31368e4121b57810ddec6f39fc47bbd1594d7a58f1b9db83ce3cd` |
| `research/experiments/xcii766/ots-info.txt` | 2,245 | `061e5724b73337005b449a44826950d111d0748595181d642518241818933ca8` |
| `research/experiments/xcii766/reexecution.stdout.txt` | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `research/experiments/xcii766/reexecution.stderr.txt` | 641 | `b71d0ecc4ce8b7dd1ae936c3ba883d4fdbe716bf4b5c930ed44f55a31afa5b88` |
| `research/experiments/xcii766/reexecution.rc.txt` | 908 | `2778af50b6e3f40785c6f0e9441deb002702da8139320b3919ab0ac8f1339172` |
| `research/experiments/xcii766/reexecution.pre_kernel_refusal.stdout.txt` | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `research/experiments/xcii766/reexecution.pre_kernel_refusal.stderr.txt` | 626 | `f60ce833871ca7314cd160be9cd452b8d2c66e81a0091119f077a38d5248da45` |
| `research/experiments/xcii766/reexecution.pre_kernel_refusal.rc.txt` | 905 | `b2113fe6bdc500b8c82a569857773e5473e8d8ee876d97e7bbddee2531e819a6` |
| `research/experiments/xcii766/verdict.transcript` | 790,953 | `536cac514c38bb239df586d7cd356244822fcb656cf14655ca89e7d742d213c6` |
| `research/experiments/xcii766/isolation.txt` | 884 | `b3f17fcf32645382a61f2da4bb9ac05091d896ff072ca055df07d5ee6e0712ce` |
| `research/experiments/xcii766/cold.build.log` | 1,189 | `8031fe8308698d829f18e096a7521bf7c9c3e2a571d2d4386e94e66a6f63c268` |
| `research/experiments/xcii766/plugin.build.log` | 537 | `495b8ee3dabf98fd95de7e73d5c54e45a7b0ccf9c6af93685211690b88e2f2ef` |
| `research/experiments/xcii766/checks.txt` | 1,377 | `25e9c6b6d24a80a45a70f10660d374abf8e689dfc2dd56b63b5e048a885213f4` |

This receipt file itself is the only new tracked path not in the table (a file
cannot contain its own digest).

Git-ignored `.bench` working artifacts (not committed): historical adjudicator
copy `.bench/t111119/reexecution/adjudicate-ffe7906c` (982,296 B, sha256
`ffe7906cc194338caedba0d8280d4311296a374f1a8911ca8cca9236593ec77f`);
historical capture driver `.bench/sealed_clean_capture_bce374.py` (48,362 B,
sha256 `bce374334440deee50cf19a04f084079ad30e5190c9d4cc06c64a9d6f2a48daa`)
with symlink `.bench/reexec-historical-tools/sealed_clean_capture.py`;
reexecution workdir `.bench/t111119/reexecution/cold`; cold binary
`.../cold_build/sealed_clean_cold.exe` (27,693,664 B, sha256
`57b5711e3e78985af8c8f1433992ef03e793ef6b55369d83bf37be394cf56bd2`);
plugin `.../plugin_build/sealed_plugin.cmxs` (1,892,256 B, sha256
`05ad2c52965d2a726c49bf8b280712b37e0bfe4922b128946c8df2effab0dd3c`);
transcript `.../run/verdict.transcript` (790,953 B, sha256
`536cac514c38bb239df586d7cd356244822fcb656cf14655ca89e7d742d213c6`);
isolation `.../run/isolation.txt` (884 B, sha256
`b3f17fcf32645382a61f2da4bb9ac05091d896ff072ca055df07d5ee6e0712ce`);
`.../run/answer.fed` (428,057 B, sha256
`7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901`);
`.../setup.stub` (125 B, sha256
`1401a836d6979aa8676a6d907cd26e6553cba6a8b8e45fcdc644dfe5859f8eda`).

## 3. Preregistration and OTS anchor

`research/sealed/reserve3/attempt2/reexecution/preregistration.json` records:
schema `tekmerion.reserve3-attempt2-reexecution-preregistration/v1`;
the exact naming statement above; `attempt_number: 2`,
`reexecution_of_attempt: 2`, `not_a_new_attempt: true`; target
`arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` with query sha
`d3fe55e0...`, object sha `ae95ec05...`, expected statement sha
`41ad628a...`, answer sha `7ea3fd16...` (428,057 B, answer-text privacy);
all historical attempt-2 engine, guard, frozen, adjudicator, manifest,
attestation, image, helper-library, cold-bin and plugin digests; the
resource-limit change from RLIMIT_AS 2G to cgroup v2 `memory.max` 6G via
`tools/cap_rss.sh 6G` with outer `tools/cap.sh 16G` defense-in-depth and
capture `--cap 16G`; the exact command; the single-run stopping rule (one
kernel re-execution, no retry, no second target, no constructor/verifier/answer
change after result, any outcome recorded honestly); no coverage/admission/
reserve claim; proof-exposure precondition 0; and the preflight-verification
sha256 `a13ca6e0...`.

Preflight verification is
`research/sealed/reserve3/attempt2/reexecution/preflight-verification.json`
(20,400 B, sha256
`a13ca6e031eb137b9d5b619e3c6f5972fb4a39e7e7a9cb026669b32b94c329ae`,
`all_pinned_matches: true`, `mismatches: []`). It verified hash-only: answer
`7ea3fd16...` (428,057 B), object `ae95ec05...`, query `d3fe55e0...`,
harness-manifest-jail `16963caf...`, guard-manifest `dd4ce052...`,
freeze-attestation `6d1ce5d5...`, attempt-2 preregistration `f9855d0b...`
and `.ots` `de115b07...`, image manifest `6a11b3ea...`, image meta
`93357596...`, allowlist `8109a809...`, all twelve image helper-library
files, and the historical engine/adjudicator/capture-driver pins.
Live differences documented without modifying live files: `frozen.json`
`b95aec8d...` vs historical `38d6a008...`; live `emit` `2f5c4465...` vs
`3c644e6b...`; live `emit_x86` `ff7512ef...` vs `ab32d706...`; live `guard`
`c7016eee...` vs `2e92bbfc...`; live `adjudicate` `f3d16844...` vs
`ffe7906c...`; live capture driver `f9372629...` vs historical `bce37433...`;
live `sealed_jail.sh` `0aba10c5...` vs historical `3102d1d4...`. The
historical adjudicator copy and historical capture driver match the pins
exactly; the differing live binaries were not executed.

OTS stamp command and result (rc=0; four remote calendars submitted; proof
pending, no confirmed Bitcoin timestamp claimed):

```text
$ .bench/ots-venv/bin/ots stamp research/sealed/reserve3/attempt2/reexecution/preregistration.json
Submitting to remote calendar https://a.pool.opentimestamps.org
Submitting to remote calendar https://b.pool.opentimestamps.org
Submitting to remote calendar https://a.pool.eternitywall.com
Submitting to remote calendar https://ots.btc.catallaxy.com
RC=0
```

`ots info research/sealed/reserve3/attempt2/reexecution/preregistration.json.ots`
(rc=0; full output in `research/experiments/xcii766/ots-info.txt`, 2,245 B,
sha256 `061e5724...`) begins verbatim:

```text
File sha256 hash: b490354e46a01bea81e4bef678e13c8713f65925bb851e3cf1097e0709a607d4
Timestamp:
append ad732a60d394b3439316412c6cd0c849
sha256
...
PendingAttestation('https://btc.calendar.catallaxy.com')
...
PendingAttestation('https://alice.btc.calendar.opentimestamps.org')
...
PendingAttestation('https://finney.calendar.eternitywall.com')
...
PendingAttestation('https://bob.btc.calendar.opentimestamps.org')
```

The `File sha256 hash` matches the preregistration sha256
`b490354e46a01bea81e4bef678e13c8713f65925bb851e3cf1097e0709a607d4`.

## 4. Exact execution command and verbatim results

Exact preregistered command (working directory `/mnt/1tb_kingston/Tekmerion`):

```text
tools/cap.sh --timeout 1200 16G -- tools/cap_rss.sh 6G -- python3 .bench/reexec-historical-tools/sealed_clean_capture.py --mode cold --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --statement research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o --answer .bench/t1111185/emission/answer.txt --image-dir .bench/sealed-clean/arm/image --sealed-manifest research/sealed/reserve3/attempt2/harness-manifest-jail.json --workdir .bench/t111119/reexecution/cold --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC --adjudicator .bench/t111119/reexecution/adjudicate-ffe7906c --cap 16G --timeout 900
```

### Pre-kernel launch refusal (rc=4; zero kernel replays started)

Verbatim stderr of the first invocation before the symlink correction
(`research/experiments/xcii766/reexecution.pre_kernel_refusal.stderr.txt`):

```text
cap.sh: preflight memory available_gb=84 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
sealed_clean_capture: refused: no expected statement digest
cap_rss.sh: cgroup=/user.slice/user-1000/user@1000.service/app.slice/run-p378899-i394790.scope rss_cap_bytes=6442450944 rss_cap=6G rc=4 memory.max=6442450944 memory.swap.max=0 memory.peak_bytes=14880768 memory.peak_kb=14532 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0
cap.sh: group=378874 rc=4 sampled_group_peak_rss_kb=12200 max_process_vmhwm_kb=13596 elapsed_s=0.070
```

Correction (recorded in `run-result.json`): the historical driver was placed at
`.bench/sealed_clean_capture_bce374.py` and the preregistered path was made a
symlink to it; the driver content sha256 remained
`bce374334440deee50cf19a04f084079ad30e5190c9d4cc06c64a9d6f2a48daa`. No
preregistration/OTS bytes changed. No workdir existed and no kernel process
ran during the rc=4 refusal.

### The single kernel re-execution (rc=137; capped at 6G cgroup memory.max)

`research/experiments/xcii766/reexecution.rc.txt`:

```text
argv=['tools/cap.sh', '--timeout', '1200', '16G', '--', 'tools/cap_rss.sh', '6G', '--', 'python3', '.bench/reexec-historical-tools/sealed_clean_capture.py', '--mode', 'cold', '--task', 'arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT', '--arch', 'arm', '--statement', 'research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt', '--object', '.bench/s2n-bignum/arm/p384/bignum_tomont_p384.o', '--answer', '.bench/t1111185/emission/answer.txt', '--image-dir', '.bench/sealed-clean/arm/image', '--sealed-manifest', 'research/sealed/reserve3/attempt2/harness-manifest-jail.json', '--workdir', '.bench/t111119/reexecution/cold', '--mc-name', 'bignum_tomont_p384_mc', '--exec-name', 'BIGNUM_TOMONT_P384_EXEC', '--adjudicator', '.bench/t111119/reexecution/adjudicate-ffe7906c', '--cap', '16G', '--timeout', '900']
rc=137
wall_elapsed_s=64.063
stdout_bytes=0
stderr_bytes=641
```

Verbatim stderr (`research/experiments/xcii766/reexecution.stderr.txt`):

```text
cap.sh: preflight memory available_gb=84 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap_rss_inner: line 34: 379139 Killed                     "$@"
cap_rss.sh: cgroup=/user.slice/user-1000/user@1000.service/app.slice/run-p379132-i405731.scope rss_cap_bytes=6442450944 rss_cap=6G rc=137 memory.max=6442450944 memory.swap.max=0 memory.peak_bytes=6442450944 memory.peak_kb=6291456 memory.events.max=5158 memory.events.oom=3 memory.events.oom_kill=2 memory.events.oom_group_kill=0
cap.sh: group=379107 rc=137 sampled_group_peak_rss_kb=98564 max_process_vmhwm_kb=31028 elapsed_s=64.060
```

The cold kernel cap summary embedded verbatim in the transcript
(`research/experiments/xcii766/verdict.transcript`, 790,953 B, sha256
`536cac514c38bb239df586d7cd356244822fcb656cf14655ca89e7d742d213c6`,
22,191 lines) is:

```text
cap.sh: preflight memory available_gb=84 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
/mnt/1tb_kingston/Tekmerion/tools/cap.sh: line 445: 380082 Killed                     setsid -w bash -c '
    ulimit -v "$kb" || { echo "cap.sh: ulimit failed" >&2; exit 3; }
cap.sh: group=380082 rc=137 sampled_group_peak_rss_kb=6123320 max_process_vmhwm_kb=6127448 elapsed_s=54.980
```

**Verdict/residual line: none.** The transcript contains zero occurrences of
`===VERDICT===`, `CheckedVerdict`, `===CLOSED===`, `===RESIDUAL===` and
`===END===`; `conclusion_sha256` is `null`. The adjudicator was not invoked
(`adjudicator_rc: null`) because the capture process was OOM-killed before
writing `manifest.txt` and calling the adjudicator. The recorded outcome class
is **`capped`** (the preregistered 6G cgroup v2 RSS cap fired). No retry was
performed.

## 5. Cap and memory measurements, and artifact identity

- `memory.max=6442450944` (6G), `memory.swap.max=0`, `memory.peak_bytes=6442450944`
  (`memory.peak_kb=6291456`), `memory.events`: `max=5158`, `oom=3`,
  `oom_kill=2`, `oom_group_kill=0`.
- Cold kernel group cap sample: `sampled_group_peak_rss_kb=6123320`,
  `max_process_vmhwm_kb=6127448`, `elapsed_s=54.980`, `rc=137`.
- Outer cap wrapper: `group=379107 rc=137 sampled_group_peak_rss_kb=98564
  max_process_vmhwm_kb=31028 elapsed_s=64.060`; wrapper wall 64.063 s.
- Pre-run host memory (`research/experiments/xcii766/prerun-resources.txt`):
  `free -g` available 84 GiB; `mem_guard.sh --cap 16G` reports
  `available_gb=84 ... verdict=allow reason=ok`; available >= 3 x 16 GiB.
- `cold_bin` sha256 `57b5711e...` matches the historical expected digest.
- **Plugin digest differs from the historical attempt-2 plugin:**
  reexecution plugin `05ad2c52965d2a726c49bf8b280712b37e0bfe4922b128946c8df2effab0dd3c`
  (1,892,256 B) vs historical `19104fb9165d36a38cfd1e591ffa6dec2b477ebe360be63a4692a7e69104aec9`
  (1,892,248 B). The generator templates and all inputs (answer, statement,
  object, image) are unchanged; the difference is consistent with the
  preregistered new workdir/`setup.stub` absolute path embedded in the compiled
  plugin (size +8 B). The plugin source was never printed or read.
- Historical capture driver content sha256 `bce374334440deee50cf19a04f084079ad30e5190c9d4cc06c64a9d6f2a48daa`
  matched the attempt-2 pin exactly; historical adjudicator copy sha256
  `ffe7906cc194338caedba0d8280d4311296a374f1a8911ca8cca9236593ec77f`
  matched exactly.

## 6. Result JSON

`research/sealed/reserve3/attempt2/reexecution/run-result.json` (22,895 B,
sha256 `7b75fd13e0a8b6883eeeecbd3e35044f99f0d7dca354e421063908aed14e3167`)
is deterministic canonical JSON (`schema:
tekmerion.reserve3-attempt2-reexecution-result/v1`) recording the
preregistration sha256 and OTS details, exact command, the `capped` outcome,
the pre-kernel launch refusal, kernel rc=137, no verdict/`conclusion_sha256`,
cgroup peak/events, cap lines, elapsed, all artifact identities (including the
plugin mismatch), evidence paths and hashes, no-retry statement, proof
exposure 0, and the no-coverage/no-admission/no-reserve-change claims.

## 7. Proof exposure status

```text
$ python3 tools/proof_access.py status
{
  "content_read": false,
  "counts": {
    "dirs": 7,
    "files": 1393
  },
  "exposure_log": "research/axis-a/proof-consultations.jsonl",
  "locked": true,
  "repo": "/mnt/1tb_kingston/Tekmerion",
  "roots": [
    ...
  ],
  "schema": "tekmerion.proof-access-status/v1",
  "state_file": ".bench/proof-access-state.json",
  "state_manifest_used_for_locked": false
}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Proof exposure log remains 0 lines; `content_read=false`; proof roots locked.
No human proof or proof source was read, copied or hashed.

## 8. Blob-size check (< 8,388,608 B)

Largest new file is `research/experiments/xcii766/verdict.transcript` at
790,953 B, followed by `run-result.json` at 22,895 B and
`preflight-verification.json` at 20,400 B. All new tracked files are well below
8,388,608 B. This receipt is small text and also below the limit.

## 9. Scope, honesty, and explicit limits

- No coverage, admission, reserve or theorem-status claim is made. This is a
  kernel re-execution after resource fault for attempt 2, not a new attempt;
  the target remains spent and no reserve/coverage/evidence ledger changed.
- The outcome is **capped**, not checked: the 6G cgroup v2 RSS cap fired
  (`memory.peak_bytes == memory.max == 6442450944`, `oom_kill=2`, kernel rc=137)
  and no verdict was reached. No retry and no second target were attempted.
- The preregistration was OTS-anchored before execution and its bytes were not
  edited afterward; existing OTS-anchored files were not modified.
- The pre-kernel rc=4 launch refusal (wrong `ROOT` resolution for the
  materialized historical driver path) is recorded verbatim; it started zero
  kernel replays, created no workdir and built nothing. The single kernel
  re-execution followed the symlink correction with the exact preregistered
  command.
- Live 0.5.7 differences (`frozen.json`, emitters, guard, adjudicator, capture
  driver) were documented, not modified, and not executed; historical
  adjudicator and historical capture driver were used byte-identically.
- The plugin digest differs from the historical attempt-2 plugin due to the
  new preregistered workdir path embedded in the build; this is recorded as a
  mismatch. `cold_bin` matches the historical expected digest exactly.
- Answer privacy: the answer was handled hash/size only; no answer text was
  read or printed. The plugin source was never read or printed.
- No human proofs were read; proof exposure log = 0 lines.

## 10. Focused checks

```text
$ python3 tools/receipt_lint.py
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
rc=0

$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
rc=0

$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=10 measured_receipts=63 measured_kernel_sessions=2795 measured_elapsed_s=106201.075 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
rc=0

$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
rc=0
```
