# XCII.775 — T11.121.1/T11.121.2 cgroup-only enforcement, outcome label erratum, and resource-corrected continuation preregistration (continuation NOT executed: hardware/credential blocker)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`; base commit
  `6f7a35a8a54f04353af505764085efce02c1669d`; no commit/push performed
  (orchestrator publishes).
- supersedes: []
- superseded_by: null

## 1. Summary

- **T11.121.2 cgroup-only enforcement.** `tools/cap_rss.sh` standalone now
  re-execs through `tools/cap.sh --no-rlimit <RSS_MEM> -- ...`, so the
  single-heavy-session lock, 3x availability preflight (against the RSS cap),
  timeout/group kill and fail-closed checks remain, but **no**
  `ulimit -v`/`RLIMIT_AS` is applied. Inside the verified cgroup scope it
  exports the documented inherited contract
  `TEKMERION_CAP_CGROUP_ONLY=1`, `TEKMERION_CAP_CGROUP_REPO`,
  `TEKMERION_CAP_CGROUP_OWNER_PID` (inner shell PID, validated as an ancestor).
  Nested `tools/cap.sh` calls inside the captured command (for example the
  historical sealed capture driver's builds and cold kernel) honor that
  contract, skip `ulimit -v`, and report `rlimit_as=disabled`. Normal
  `tools/cap.sh` calls without `--no-rlimit` and without a valid inherited
  contract keep `RLIMIT_AS` exactly as before (`tests/test_cap_rss.py` proves
  both directions). `--as-cap` remains accepted/validated for backwards
  compatibility but no longer applies `RLIMIT_AS`. Decision 0026 adds an
  explicit `authorized-hard-max-gb` line (default hard ceiling stays 28G;
  decision 0025 behavior unchanged) so the continuation's 200G cap is allowed
  only with `--decision` and refused above it/malformed.
- **Canonical outcome label.** The XCII.773 final run-result
  `outcome.outcome_class` is now `no_verdict_resource` (status remains
  `no verdict: resource limit`), with an `outcome_label_erratum` preserving the
  original value `failed` and the original run-result SHA-256
  `fb04b896...`. Original logs/transcripts and the OTS-anchored final
  preregistration are untouched; historical XCII.773 receipt is untouched.
- **T11.121.1 environment/credential audit (exact blocker).** Host total RAM is
  **125 GiB** (`MemTotal: 131564140 kB` = `134,721,679,360` B = `125.47` GiB;
  `free -g` total `125`, available `65` at audit), disk `89G` free, 16 CPUs
  (AMD Ryzen 7 9800X3D). No cloud/rental CLI (`aws`, `gcloud`, `az`, `hcloud`,
  `doctl`, `vultr`, `linode-cli`, `oci`, `terraform`, `pulumi`, `flyctl`,
  `heroku` all absent) and no provider credential/token/key/secret
  environment-variable names (only `ICEAUTHORITY`, `XAUTHORITY` matched the
  audit pattern; values never printed). Network is reachable (`http=200`) but
  there are no authorized provider credentials/tooling and no purchase
  authorization. **No >=128 GiB host is available; a 128 GiB host cannot hold a
  200G cap in any case; nothing was purchased or rented.** The continuation and
  the private witness were **not executed**.
- **T11.121.1 continuation preregistration (OTS-anchored, not executed).**
  Created `research/sealed/reserve3/attempt2/reexecution/continuation/preregistration.json`
  (31,631 B, sha256
  `16252b044092d905740b911d79a6bbc65d741a575fb3ab95d4494b3ca4ee6279`)
  and `.ots` (980 B, sha256
  `af4347cbe6681a3ae0af9b490e81c63aaadd441f4fc64c0210bf30c4c92864a8`);
  `ots info` reports the same file hash. It freezes the answer
  `7ea3fd16…` (hash/size only; answer text never read), exact frozen historical
  capture driver `bce37433…` and adjudicator `ffe7906c…`, statement/artifact/
  admissible dependencies/sealed knowledge restrictions, **cgroup v2 only**
  enforcement (200G `memory.max`, `memory.swap.max=0`, no nested `cap.sh`
  RLIMIT), host gate (unchanged 3x preflight requires `MemAvailable >= 600G`
  for 200G; `~256 GiB` host requires a separately recorded owner headroom
  decision and OTS re-anchor; 128 GiB host cannot host 200G), several-hour wall
  time (capture 21,600 s / outer 21,900 s), 1 s RSS/PSS/virtual/cgroup/GC/
  allocation-rate measurement, per-phase markers (simulation /
  bridge_arithmetic / final_justification), GC defaults first (optional lower
  `OCAMLRUNPARAM o` run separately preregistered), private p384 witness run
  first on the same machine, outcome classes including `no_verdict_resource`,
  and termination/measurement protocol. If resources still exhaust, T11.121.3
  is the linked diagnosis/remediation task.

## 2. Files changed / created (bytes + SHA-256)

| File | Bytes | SHA-256 |
|---|---:|---|
| `tools/cap.sh` (modified) | 21,308 | `562e6c33ffd54c496a6fc89915f670986b0b1b1ab2050c0dd5254b84a9c678a5` |
| `tools/cap_rss.sh` (modified) | 19,837 | `73a593b5fe66adab2a1fca5f4dc7e58e3308a771e4533203cf98c264d73ba9ea` |
| `tools/rss_sampler.py` (unchanged; pinned) | 8,772 | `b414ea0c37a3eaf8041eb6016827b29094fe1f218d53274ded690e82e5363cc8` |
| `tests/test_cap_rss.py` (modified) | 26,127 | `de25ecec6ea9026d66ec3cd194645cfdc1701e46957f89ceed407e29158d7017` |
| `tests/test_t111121_outcome_labels.py` (new) | 9,833 | `86abf867974d75e404365f7f80942bd66ce28e13afd42c222392f4915ea03667` |
| `research/decisions/0026-cgroup-only-memory-enforcement-and-continuation.md` (new) | 9,803 | `bc03ab2d1a953d8f6d101a02e43a1e272fe3c6e1c1d081e688af52ed1c2ff8df` |
| `research/sealed/reserve3/attempt2/reexecution/final/run-result.json` (outcome-label erratum only) | 22,292 | `efa0f81f0e6c422a221e1bb17eb32777e247217b132de6a6caac961e1f113013` |
| `research/sealed/reserve3/attempt2/reexecution/continuation/preregistration.json` (new) | 31,631 | `16252b044092d905740b911d79a6bbc65d741a575fb3ab95d4494b3ca4ee6279` |
| `research/sealed/reserve3/attempt2/reexecution/continuation/preregistration.json.ots` (new) | 980 | `af4347cbe6681a3ae0af9b490e81c63aaadd441f4fc64c0210bf30c4c92864a8` |
| `research/experiments/xcii775/env-audit.txt` | 2,717 | `2905b6c05dcaeda3cb69b3dfc70f026691c994d0e0dacc734bd9fd90642a8ac6` |
| `research/experiments/xcii775/continuation-ots-stamp.txt` | 250 | `e77211ce2eea184720e8a2974e44cabf1184a4c1367ad2000d2214af0143c4f2` |
| `research/experiments/xcii775/continuation-ots-info.txt` | 2,245 | `fe8081e03ea7c12f1f80bc8a3bdaa2c44363063216f929c561d7e0edaf8ac96b` |
| `research/experiments/xcii775/mem_guard.txt` | 603 | `b410e018ddca06119889c1f06c521d247ab8d4ede669412f6c599be6477c5e53` |
| `research/experiments/xcii775/cap_preflight.txt` | 635 | `cda016380439eff20ddcbe7a00a2aad9ed32d0eee09252caaa57bfe1fc8f8af2` |
| `research/experiments/xcii775/cap_defaults.txt` | 1,838 | `7a76ed9c16129426bd942697dc9578ad7e9ea3c38ad6473f8aa2314986a49206` |
| `research/experiments/xcii775/cap_heavy_lock.txt` | 492 | `3223a249ac5abf21e7e6d7708959637e1232ac3ab2256f3050b7ba233a1d917a` |
| `research/experiments/xcii775/cap_group_kill.txt` | 628 | `9a9fb60a74a00b4430ee1435a0474e2dc150d89cb6f71960796416b528e125ce` |
| `research/experiments/xcii775/proof-access-status.json` | 1,070 | `e76963b3aec31a04eb9c31383b87e3b8a281d92559aac4abfa5af6e039ad07f0` |
| `research/experiments/xcii775/proof-exposure-lines.txt` | 44 | `07d12db887ba9198fffd93c213d06345fe2f87c7088bea939d1aa87476aee1fb` |
| `research/experiments/xcii775/tests.txt` | 4,686 | `266e80d707115c3964972796394f0c671c1eb26f8b389300f17b99deeefe81d3` |

This receipt is the only added path not in the table (a file cannot contain its
own digest). All new/changed files are below 8,388,608 bytes.

## 3. Outcome-label erratum (T11.121.2)

`research/sealed/reserve3/attempt2/reexecution/final/run-result.json` changed
only `outcome.outcome_class` from `failed` to `no_verdict_resource` and added
`outcome_label_erratum`:

```json
"outcome_label_erratum": {
  "applies_to": "outcome.outcome_class",
  "canonical_value": "no_verdict_resource",
  "original_outcome_class": "failed",
  "original_run_result_sha256": "fb04b896ce0542f95e7ad34a344a06d56e23ea2cef0a3b13f72d05697fbae173",
  "task": "T11.121.2",
  "receipt": "research/receipts/xcii775-resource-corrected-continuation-prereg.md"
}
```

`outcome.status` remains `no verdict: resource limit`; `outcome.kernel_verdict`
remains the literal process-termination value `failed`; `not_refused`,
`not_a_failure_of_the_target`, `target_remains_spent` and `new_attempt_claimed:
false` are unchanged. The OTS-anchored final preregistration
(`8fd6ef6c...`) and original XCII.773 logs/transcripts/receipt were not
modified.

## 4. Environment / credential audit (verbatim highlights)

Full output is `research/experiments/xcii775/env-audit.txt`
(`utc=2026-12-19T11:33:32Z`):

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          59          38           1          24          65
Swap:            125           0         125

$ grep -E "MemTotal|MemAvailable|SwapTotal|SwapFree" /proc/meminfo
MemTotal:       131564140 kB
MemAvailable:   69159120 kB
SwapTotal:      131563516 kB
SwapFree:       131560676 kB

$ df -h .
/dev/nvme0n1p1  1.3T  1.2T   89G  93% /mnt/1tb_kingston

$ nproc
16
Model name: AMD Ryzen 7 9800X3D 8-Core Processor

$ command -v provider CLI audit
aws: absent
gcloud: absent
az: absent
azure: absent
hcloud: absent
doctl: absent
digitalocean: absent
vultr: absent
linode-cli: absent
OCI: absent
oci: absent
terraform: absent
pulumi: absent
flyctl: absent
heroku: absent

$ env | cut -d= -f1 | grep -iE "aws|azure|gcp|google|cloud|token|key|secret|hcloud|hetzner|digitalocean|vultr|linode|oci|oracle|api|cred|auth|hf|hugging" | sort   # names only, no values
ICEAUTHORITY
XAUTHORITY

$ timeout 5 curl -sS -o /dev/null -w 'http=%{http_code}\n' https://example.com
http=200
```

Exact blocker: host total **125.47 GiB** (`64.7e9` B used, available **65 GiB**)
is below the 128 GiB review floor and far below a 200G-capable host; no cloud
provider CLI/credentials or purchase authorization exist; therefore no
>=128 GiB (preferably 256+ GiB) host can be provisioned and neither the private
witness nor the continuation was run. Nothing was purchased or rented.

## 5. Continuation preregistration, OTS anchor and host gate

`research/sealed/reserve3/attempt2/reexecution/continuation/preregistration.json`
(31,631 B, sha256
`16252b044092d905740b911d79a6bbc65d741a575fb3ab95d4494b3ca4ee6279`) freezes:

- answer `7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901`
  (428,057 B; repin identical; `answer_text_read: false`; hash/size only);
- target `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`, query
  `d3fe55e0…`, object `ae95ec05…`, statement
  `41ad628a…`, historical capture driver `bce37433…` and adjudicator
  `ffe7906c…`, attempt-2/reexecution/final/continuation pins and original
  XCII.773 evidence pins;
- **cgroup v2 only** memory enforcement: 200G `memory.max`
  (`214,748,364,800` B), `memory.swap.max=0`, `OOMPolicy=continue`, no nested
  `tools/cap.sh` `RLIMIT_AS` (cgroup-only contract; `rlimit_as=disabled`);
  standalone invocation
  `tools/cap_rss.sh --decision research/decisions/0026-... 200G -- ...`;
- host gate: 128 GiB review floor is insufficient for a 200G cap; unchanged 3x
  preflight requires `MemAvailable >= 600G`; a ~256+ GiB host requires a
  separately recorded owner headroom decision and OTS re-anchor; no host that
  fails 3x/headroom may be used; exact hardware/credential blocker recorded;
- wall time: capture `--timeout 21600` (6 h), outer cap_rss timeout `21900`
  (6 h 5 m, 300 s backstop);
- measurement: 1 s cgroup + process-tree RSS/PSS/VmSize/VmPeak sampling,
  GC/allocation-rate protocol (defaults first; optional separately
  preregistered lower `OCAMLRUNPARAM o` run), per-phase markers
  `start/simulation/bridge_arithmetic/final_justification/end` via a
  non-invasive sidecar observer (never modifying proof/constructor/assumptions/
  answer), termination causes and report fields;
- private ARM p384 witness run first on the same machine under the same
  cgroup-only stack (6G cap, pins recorded; historical reference XCII.765
  checked, memory.peak 397,033,472 B), recorded before the pinned run; witness
  not run in this task;
- outcome classes `checked`, `no_verdict_resource`, `refused`, `failed`;
  resource-limited runs are `no_verdict_resource` / `no verdict: resource
  limit`, never failed/refused; one primary run, no retry/second cap/second
  target, no constructor/verifier/answer change, no coverage/admission/reserve/
  new-attempt claim; original XCII.773 result preserved separately;
- remediation link to T11.121.3 if resources still exhaust.

OTS stamp (`STAMP_RC=0`, pending attestations; no confirmed Bitcoin timestamp
claimed):

```text
Submitting to remote calendar https://a.pool.opentimestamps.org
Submitting to remote calendar https://b.pool.opentimestamps.org
Submitting to remote calendar https://a.pool.eternitywall.com
Submitting to remote calendar https://ots.btc.catallaxy.com
```

`ots info` (`INFO_RC=0`; `research/experiments/xcii775/continuation-ots-info.txt`)
begins:

```text
File sha256 hash: 16252b044092d905740b911d79a6bbc65d741a575fb3ab95d4494b3ca4ee6279
```

The hash matches the preregistration SHA-256; the preregistration bytes were
unchanged after stamping.

## 6. Verification outputs

### 6.1 Cap / RSS / outcome / prereg tests

Command:
`python3 -m unittest tests.test_cap_rss tests.test_rss_sampler tests.test_t111120_final_prereg tests.test_t111121_outcome_labels -v`
(full output in `research/experiments/xcii775/tests.txt`). Tail:

```text
test_allocation_over_cap_is_oom_killed ... ok
test_arguments_and_exit_status_passthrough ... ok
test_at_most_one_heavy_session ... ok
test_decision_0026_authorizes_200g_cgroup_only ... ok
test_decision_authorizes_17g_up_to_28g ... ok
test_decision_validation_fail_closed ... ok
test_default_cap_is_6g ... ok
test_invalid_limit_or_missing_command_refused ... ok
test_legacy_as_cap_is_not_applied_as_rlimit_as ... ok
test_nested_cap_sh_under_cap_rss_has_no_rlimit_as ... ok
test_nested_cap_sh_under_cap_rss_still_enforces_cgroup_oom ... ok
test_normal_cap_sh_ignores_invalid_inherited_contract ... ok
test_normal_cap_sh_still_applies_rlimit_as ... ok
test_refuses_above_16g_without_decision_and_above_28g_always ... ok
test_refuses_limit_above_16g ... ok
test_rss_log_samples_once_per_second_and_reports_peak ... ok
test_rss_log_unwritable_refuses_before_command ... ok
test_small_allocation_succeeds_under_128m ... ok
test_standalone_cap_rss_keeps_3x_preflight_fail_closed ... ok
test_unavailable_enforcement_refuses_without_running ... ok
test_missing_cgroup_refused_without_output ... ok
test_samples_cgroup_and_summarizes_curve ... ok
test_summarize_rejects_empty_or_malformed ... ok
test_decision_authorization_and_hash ... ok
test_preregistration_anchored_to_ots_and_preflight ... ok
test_preregistration_frozen_fields ... ok
test_referenced_evidence_paths_exist_and_answer_not_copied ... ok
test_run_result_honest_no_verdict_and_no_retry ... ok
test_continuation_preregistration_frozen_fields ... ok
test_continuation_preregistration_ots_anchor ... ok
test_decision_0026_authorization_lines_and_hash ... ok
test_receipt_exists ... ok
test_resource_limited_outcome_class_is_canonical ... ok

----------------------------------------------------------------------
Ran 33 tests in 6.265s

OK
```

Key new permanent tests:

- `test_nested_cap_sh_under_cap_rss_has_no_rlimit_as`: nested `tools/cap.sh`
  64M inside `tools/cap_rss.sh 128M` sees the inherited RLIMIT_AS
  (`(-1, -1)` on this host) and `ulimit -v` `unlimited`, not 64M; cap.sh
  reports `cgroup-only mode: RLIMIT_AS is NOT applied` and `rlimit_as=disabled`.
- `test_nested_cap_sh_under_cap_rss_still_enforces_cgroup_oom`: a 300 MB
  allocation in the same nested setup is OOM-killed by the 128M cgroup
  (`rc=137`, `memory.events.oom_kill>=1`), proving the cgroup is still the
  enforcing limit.
- `test_normal_cap_sh_still_applies_rlimit_as`: normal `tools/cap.sh 256M`
  gives `(268435456, 268435456)`, no cgroup-only message.
- `test_normal_cap_sh_ignores_invalid_inherited_contract`: wrong repo/PID
  contract is ignored and RLIMIT_AS applies.
- `test_standalone_cap_rss_keeps_3x_preflight_fail_closed`: 16G at 47G available
  refuses (exit 3) before running.
- `test_decision_0026_authorizes_200g_cgroup_only`: 200G allowed with decision
  0026 (cgroup-only, `memory.max=214748364800`), 201G refused, malformed and
  above-absolute (600G > 512G) hard lines refused.
- `tests/test_t111121_outcome_labels.py`: `no_verdict_resource` canonical class,
  erratum preserving `failed` and original SHA-256, untouched OTS-anchored
  final prereg, decision 0026 lines/hash, continuation frozen fields and OTS
  hash.

### 6.2 Existing cap controls

```text
bash tests/mem_guard.sh          -> 9 passed, 0 failed; ALL PASS (rc=0)
bash tests/cap_preflight.sh      -> 9 passed, 0 failed; ALL PASS (rc=0)
bash tests/cap_defaults.sh       -> 39 passed, 0 failed; ALL PASS (rc=0)
bash tests/cap_heavy_lock.sh     -> 7 passed, 0 failed; ALL PASS (rc=0)
bash tests/cap_group_kill.sh     -> CONTROL PASS (rc=0)
bash -n tools/cap.sh tools/cap_rss.sh; py_compile rss_sampler/tests -> SYNTAX_ALL_OK
```

### 6.3 Proof exposure and blob sizes

```text
python3 tools/proof_access.py status
  content_read=false, locked=true, exposure_log=research/axis-a/proof-consultations.jsonl
wc -l research/axis-a/proof-consultations.jsonl
  0 research/axis-a/proof-consultations.jsonl
```

No answer text was read or printed; all pinned files were hashed/sized only
where needed. All new/changed files are well below 8,388,608 bytes (largest new
file is continuation `preregistration.json` at 31,631 B).

## 7. Honest limits

- The continuation and private witness were **not run**: host total is 125 GiB,
  no >=128 GiB host, no cloud/rental credentials/tooling or purchase
  authorization. No high-memory process was started.
- For the frozen 200G cap, the unchanged 3x availability preflight requires
  `MemAvailable >= 600G`; a ~256 GiB host cannot satisfy 3x and would require a
  separately recorded owner headroom decision plus an OTS re-anchor. A 128 GiB
  host cannot host a 200G cgroup cap at all.
- The OTS proof carries pending calendar attestations; no confirmed Bitcoin
  timestamp is claimed.
- `tools/cap_rss.sh`'s `--as-cap` is now legacy/validated but not applied;
  if a caller nests `cap_rss.sh` under a normal `cap.sh`, that inherited hard
  `RLIMIT_AS` cannot be removed and cap_rss.sh warns; use standalone
  `cap_rss.sh` (or `cap.sh --no-rlimit`).
- Historical XCII.773 evidence, logs/transcripts, OTS-anchored preregistrations,
  `research/sealed/frozen.json`, `TODO.md`, `src/**`, `Cargo.*`, ledgers and
  proof paths were not modified.
