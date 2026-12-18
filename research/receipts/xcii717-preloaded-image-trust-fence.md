# XCII.717 — preloaded `Mont_help` image trust fence

T11.114.3.  This receipt records the enforceable marker and default-deny guard
separating the development-only preloaded `Mont_help` image from the trusted
kernel-replay helper path, the committed development-corpus manifest, the
periodic full-replay firing control, and the actual test/check outputs.  No
kernel, axiom, proof source, committed image byte, semantic table, coverage,
reserve population, or emitter source was changed.  No benchmark proof file was
read or listed (`research/axis-a/proof-consultations.jsonl` is 0 lines).

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `5ef8def1` (this receipt follows it)
- supersedes: []
- superseded_by: null
- Decision: `research/decisions/0009-preloaded-image-trust-fence.md`

Repository state line generated with `tools/receipt_state.sh` before this
receipt was added:

```text
base=5ef8def1b5710617d3e7fa0c3c03c3aaf41f2b03 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Resource record

Before the full-replay firing control (memory guard cap 6G; available 87G > 3×6G):

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          38          50           0          37          87
Swap:           125          66          59

$ sh tools/mem_guard.sh build --cap 6G
mem_guard: available_gb=87 full_avg10=0.00 class=build class_cap_gb=6 recommended_gb=29 chosen_gb=6 verdict=allow reason=ok
```

The firing control's capped session ledger
(`.bench/t111143/sessions.jsonl`) records every capped compile/link/kernel
session, including the generator and the later full Python/cargo test runs
(one heavy process at a time; no cap fired; nonzero_rc=0):

```text
$ python3 tools/session_budget.py --ledger .bench/t111143/sessions.jsonl
kernel_sessions=15 elapsed_s=711.311 max_session_s=622.771 nonzero_rc=0
```

Peak observed generator session: `group=2381250 rc=0
sampled_group_peak_rss_kb=358020 max_process_vmhwm_kb=358020 elapsed_s=622.771`
(capped 6G; `available_gb=87` at preflight).

## 2. Files changed / new (implementation commit `5ef8def1`)

Digests from `sha256sum` on the committed working tree before the receipt
commit:

| path | change | sha256 |
|---|---|---|
| `tools/library_trust_guard.py` | new; default-deny helper library guard | `8bd6e8c990236b9efb099ecec703dfe793959c4a4df0e4d9dc6d5dfa79545230` |
| `tools/sealed_capture.sh` | guard invocation before compile/kernel; opt-in flag | `8394df4afe4a97bfa72a341c2a74ecac75d534123681eed038a7342ed1686193` |
| `research/dev-corpus/mont/gen_mont_help_image.py` | generated loader marker constant/comment | `5877830e1d5a75166bc5a78dbe954bc15332db3c7401b75de1e8cfcd31847cf3` |
| `research/dev-corpus/mont/build_mont_help_image.sh` | marker file in preloaded lib; real_lib marker checks | `c441bed1c3dc41650f691b43a322ba18b3124156b03f73143c4a8843622632ef` |
| `research/dev-corpus/mont/build_mont_help.sh` | kernel-replay build rejects marker/`Marshal.from_string` | `a46b9d09f82c979b56a918e09c8530fa76ba2c17de436d476ff69b3a183afdf0` |
| `research/dev-corpus/mont/check_mont_help_image_replay.sh` | new; full-replay firing control + `--compare-only` | `0282be1f1b5eff84b3909ce07b8923a7dad42ca50c61b0212664e493f382fc2b` |
| `research/dev-corpus/mont/sealed-manifest.json` | new; committed dev manifest for montmul n4..n9 | `3a5948a01f0fcc1965acb129cf86d8a8a0ac8f06b364da93b00071dc117010cc` |
| `research/dev-corpus/mont/mont_help_image.digest` | updated emitter input hash only | `9b9ae96904d621fa0a49cfd4fea5a7ac309160a2c995822fd8322ff0ae25f8b2` |
| `research/decisions/0009-preloaded-image-trust-fence.md` | new decision record | `f77a95511990a06038836a01c40008f7dd55be43832ad34d7fc3e21ea9ce0d18` |
| `tests/test_mont_help_preloaded_image.py` | 11 deterministic tests (marker, guard, opt-in, replay control) | `feefae94afcdf85bc2e05ab12d223d93cd5a79765d8121aa467ac01bd66b876f` |
| `tests/xcii232_lint_gate.rs` | allowed fail-open line moved 507 → 537 by guard insertion | `a4f31cf8cb3ff3b7e0a14ee638cce34d85f909aa0812fa7dd30eb0f7e4599206` |
| `research/dev-corpus/mont/README.md` | exact development-image vs kernel-replay commands and trust note | — |

Unchanged pins verified after the commit:

```text
research/dev-corpus/mont/mont_help.image
  34b5c7adf78fb81188cee35c28043869bac075a83f0a5a9bafd47ddb6def1096
research/dev-corpus/mont/mont_help_image.semantics.txt
  5fe7db983ddf325beb4d333775091f7b945edba7cc4dd9751887fdaa48e31a67
```

`mont_help_image.digest` carries the same image/semantics pins plus the updated
emitter input hash `5877830e…` for `gen_mont_help_image.py`; the other five
input hashes are unchanged.

## 3. Marker and guard behavior

- The generated preloaded module contains the explicit OCaml binding
  `let tekmerion_preloaded_image_marker = "TEKMERION_PRELOADED_IMAGE_MARKER_V1";;`
  and the marker token in its header; it still contains
  `Marshal.from_string` for the image load.
- `build_mont_help_image.sh` writes
  `preloaded_lib/TEKMERION_PRELOADED_IMAGE_MARKER` (`format=tekmerion-preloaded-image-marker/v1`,
  `marker=TEKMERION_PRELOADED_IMAGE_MARKER_V1`, `kernel_replay=no`,
  `image_sha256=<pin>`, `theorem_count=118`) and prints the marker lines in
  `summary.txt`.  The committed `build_mont_help.sh` and the full-build
  `real_lib/` contain neither the marker token nor `Marshal.from_string`; both
  builds fail closed if either appears there.
- `tools/sealed_capture.sh` calls `tools/library_trust_guard.py` immediately
  after resolving the object and before `refuse_if_reachable`, expected-digest
  resolution, `--plan-only`, compile, or kernel execution.  The guard refuses
  with exit status 3 for:
  - a marker file `TEKMERION_PRELOADED_IMAGE_MARKER` (or marker-named file) in
    `--library-dir`;
  - the token `TEKMERION_PRELOADED_IMAGE_MARKER_V1` in a top-level or
    extra-module `.ml`/`.cmx`/`.cmi`/`.marker`/`.txt`; or
  - `Marshal.from_string` in any top-level or extra-module `.ml` loader.
- Default refusal message (actual behavior exercised by the focused tests):
  `sealed: refused: preloaded-image helper library/module detected; marshaled
  theorem values bypass kernel replay and are forbidden for
  sealed/admitted/official-evaluator/reserve captures. ...` with
  `library_trust_guard: ... reason=preloaded-image-forbidden`.
- The only opt-in is `--allow-preloaded-image-dev-corpus`.  It is accepted only
  when the object and statement real paths are under `research/dev-corpus/`,
  the supplied manifest is under `research/dev-corpus/` and lists the task with
  matching object/statement paths under `research/dev-corpus/`, the task is not
  any benchmark id (`research/axis-a/coverage.csv`, sealed targets/harness
  manifests) or reserve id (`reserve-populations*.json`), and those id sources
  parse.  Otherwise it refuses (exit 3, `reason=dev-opt-in-rejected` or a
  fail-closed unverifiable reason) before compile/kernel.  A marked library on
  a development task is still refused without the explicit flag.
- The marker/guard does not weaken the sealed-manifest, proof-reachability,
  expected-statement digest, object digest, answer-feed digest, or adjudicator
  gates; the guard runs before them.

## 4. Periodic full-replay firing control

Script: `research/dev-corpus/mont/check_mont_help_image_replay.sh`.
Default mode runs `build_mont_help_image.sh <workdir>` **without** `--use-image`;
every heavy OCaml compile/link/load and the real-kernel generator run through
`tools/cap.sh` inside that build script, one process at a time, with
`--generate-timeout 1200` and the 6G cap.  It compares the regenerated image
bytes, the regenerated real-kernel semantic table, and the digest pins against
the committed files, and fails closed on any mismatch/missing file/marker drift.
`--compare-only <image> <semantics>` runs the same comparison without a kernel
run for unit tests.

Actual command and result (tc=0, bounded by `timeout 1500`; full log retained
under git-ignored `.bench/t111143/replay_check.out`):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t111143/sessions.jsonl \
  timeout 1500 research/dev-corpus/mont/check_mont_help_image_replay.sh \
    --workdir .bench/t111143/replay_check --cap 6G --generate-timeout 1200
...
build_mont_help_image: running real Mont_help generator (slow, once)
cap.sh: preflight memory available_gb=87 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
cap.sh: group=2381250 rc=0 sampled_group_peak_rss_kb=358020 max_process_vmhwm_kb=358020 elapsed_s=622.771
L_GEN_CONV_OK
MONT_HELP_IMAGE_WRITTEN
build_mont_help_image: image bytes=2239181 sha256=34b5c7adf78fb81188cee35c28043869bac075a83f0a5a9bafd47ddb6def1096
build_mont_help_image: real semantics sha256=5fe7db983ddf325beb4d333775091f7b945edba7cc4dd9751887fdaa48e31a67
build_mont_help_image: committed digest pin verified
...
build_mont_help_image: SEMANTICS_IDENTICAL
MONT_HELP_LOAD_TEST_OK
format=tekmerion-mont-help-image/v1
mode=generated-from-sources
theorems=118
image_bytes=2239181
image_sha256=34b5c7adf78fb81188cee35c28043869bac075a83f0a5a9bafd47ddb6def1096
semantics_sha256=5fe7db983ddf325beb4d333775091f7b945edba7cc4dd9751887fdaa48e31a67
preloaded_loader_sha256=34826a27a176a4136767f496a878edeec0541ab724cb4c7ec05fef8c422681f4
preloaded_image_marker=TEKMERION_PRELOADED_IMAGE_MARKER_V1
preloaded_marker_file=TEKMERION_PRELOADED_IMAGE_MARKER
...
build_mont_help_image: OK /mnt/1tb_kingston/Tekmerion/.bench/t111143/replay_check
check_mont_help_image_replay: image_sha256=34b5c7adf78fb81188cee35c28043869bac075a83f0a5a9bafd47ddb6def1096 semantics_sha256=5fe7db983ddf325beb4d333775091f7b945edba7cc4dd9751887fdaa48e31a67
MONT_HELP_REPLAY_CHECK_OK
MONT_HELP_REPLAY_CONTROL_RAN workdir=.bench/t111143/replay_check
replay_check_rc=0
```

Direct byte/digest comparison of regenerated versus committed artifacts and
real/preloaded source marker check:

```text
$ sha256sum .bench/t111143/replay_check/images/mont_help.image \
    research/dev-corpus/mont/mont_help.image \
    .bench/t111143/replay_check/build/semantics.real.txt \
    research/dev-corpus/mont/mont_help_image.semantics.txt \
    .bench/t111143/replay_check/preloaded_lib/mont_help.ml \
    .bench/t111143/replay_check/real_lib/mont_help.ml
34b5c7adf78fb81188cee35c28043869bac075a83f0a5a9bafd47ddb6def1096  .bench/t111143/replay_check/images/mont_help.image
34b5c7adf78fb81188cee35c28043869bac075a83f0a5a9bafd47ddb6def1096  research/dev-corpus/mont/mont_help.image
5fe7db983ddf325beb4d333775091f7b945edba7cc4dd9751887fdaa48e31a67  .bench/t111143/replay_check/build/semantics.real.txt
5fe7db983ddf325beb4d333775091f7b945edba7cc4dd9751887fdaa48e31a67  research/dev-corpus/mont/mont_help_image.semantics.txt
34826a27a176a4136767f496a878edeec0541ab724cb4c7ec05fef8c422681f4  .bench/t111143/replay_check/preloaded_lib/mont_help.ml
de2d8fb8ca92a2f0bd7b275ef9b9d97a9b4ef0d2c90fe63973a24d8c57ddfbda  .bench/t111143/replay_check/real_lib/mont_help.ml
```

The regenerated safe/real helper library source `de2d8fb8…` is the unchanged
committed proof concatenation and has no preloaded marker; the preloaded loader
is `34826a27…` and carries the marker.  The marker file content:

```text
format=tekmerion-preloaded-image-marker/v1
marker=TEKMERION_PRELOADED_IMAGE_MARKER_V1
module=mont_help
kernel_replay=no
image_sha256=34b5c7adf78fb81188cee35c28043869bac075a83f0a5a9bafd47ddb6def1096
theorem_count=118
```

## 5. Tests and checks (actual outputs, counts, rc)

Focused preloaded-image/guard tests (capped 4G, 11 tests, OK):

```text
$ tools/cap.sh --timeout 120 4G -- python3 -m unittest tests.test_mont_help_preloaded_image -v
test_build_script_syntax_and_caps ... ok
test_committed_image_and_semantics_pinned ... ok
test_committed_sources_introduce_no_axioms ... ok
test_dev_corpus_manifest_matches_committed_files ... ok
test_emitter_is_deterministic_and_matches_committed_inputs ... ok
test_guard_accepts_kernel_replay_library ... ok
test_guard_dev_opt_in_is_narrow_and_fails_closed ... ok
test_guard_refuses_preloaded_library_by_default ... ok
test_replay_control_compare_only_accepts_and_fails_closed ... ok
test_sealed_capture_refuses_preloaded_image_and_honours_dev_opt_in ... ok
test_semantics_table_covers_all_bindings_and_basic_axioms_only ... ok
----------------------------------------------------------------------
Ran 11 tests in 0.711s

OK
cap.sh: group=2378521 rc=0 sampled_group_peak_rss_kb=46640 max_process_vmhwm_kb=28876 elapsed_s=0.753
```

The tests cover: loader marker constant and `Marshal.from_string` presence;
default refusal of marker-file and loader-source preloaded libraries; dev-only
opt-in acceptance; refusal of benchmark/reserve tasks, non-manifest tasks,
objects/statements/manifests outside `research/dev-corpus/`, missing manifest,
and unverifiable benchmark/reserve lists; acceptance of a kernel-replay library;
integrated `sealed_capture.sh --plan-only` refusal and dev opt-in (no compile or
kernel); replay control accepting committed artifacts and failing closed on
tampered synthetic semantics/image/missing files; committed dev manifest pins.

Existing sealed-capture suites:

```text
$ bash tests/sealed_capture_binding_test.sh
...
sealed_capture_binding_test: failures=0
$ python3 -m unittest tests.test_sealed_verdict_wording -v
Ran 4 tests in 0.002s
OK
```

Full Python suite capped 6G with the ledger:

```text
$ tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
...
Ran 213 tests in 22.814s

OK (skipped=1)
cap.sh: group=2402857 rc=0 sampled_group_peak_rss_kb=237448 max_process_vmhwm_kb=238188 elapsed_s=22.874
```

Targeted Rust fail-open lint gate (the sealed_capture fail-open line moved
507 → 537; updated with comment):

```text
$ tools/cap_cargo.sh --timeout 1200 6G -- cargo test --offline --test xcii232_lint_gate
running 6 tests
...
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=2410257 rc=0 sampled_group_peak_rss_kb=201240 max_process_vmhwm_kb=217540 elapsed_s=0.675
```

Constructor tests (no HOL run):

```text
$ python3 research/dev-corpus/mont/test_constructor.py -v
Ran 7 tests in 0.112s
OK
```

No `src/**` changed (`git diff --name-only -- src` empty; 0 files).  Frozen
emitter digests/manifest unchanged:

```text
$ tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=c4dee837b1164968441e13f8c0ab5a63cc4a2bd68a5e72b444563845932e0f9f bytes=6167128 stored=1776332 path=research/sealed/artifacts/sha256/c4dee837b1164968441e13f8c0ab5a63cc4a2bd68a5e72b444563845932e0f9f.xz
verify: emit_x86 ok digest=aab601d1d655d1de8d79fb8b566df4305a8d7488a27a5f8a8f7bdabf345030bd bytes=6312592 stored=1804424 path=research/sealed/artifacts/sha256/aab601d1d655d1de8d79fb8b566df4305a8d7488a27a5f8a8f7bdabf345030bd.xz
verify=ok artifacts=2 store=research/sealed/artifacts
$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
```

Pre-receipt dashboard/marginal/arith checks (derived evidence refreshed in a
follow-up commit after this receipt is committed, as in prior intake commits):

```text
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=42 measured_kernel_sessions=2453 measured_elapsed_s=101709.774 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
$ python3 tools/arith_boundary.py --check
arith_boundary: check=ok
```

Receipt lint, proof-access status and staged blob-size check (all staged blobs
well under the 8,388,608 B limit; largest staged implementation blob 32,120 B):

```text
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ python3 tools/proof_access.py status
{"content_read": false, "counts": {"dirs": 7, "files": 1393}, "exposure_log": "research/axis-a/proof-consultations.jsonl", "locked": true, ...}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

## 6. Honest limits

- The guard is a lexical/marker fence on the in-repo capture path.  It detects
  the emitted marker, marker file, token in helper artifacts, and
  `Marshal.from_string` in helper `.ml`; it cannot prove that an unmarked
  hand-built binary contains no `Marshal` use.  The capture manifest hashes and
  the explicit marker/loader checks are the enforceable controls, not a formal
  proof of loader provenance.
- The official evaluator is external (`.bench/s2n-bignum-bench`) and takes only
  emitted answers, not `--library-dir`/`--extra-module`.  The in-repo official
  evaluator/admission capture route (`tools/sealed_capture.sh` and callers such
  as `tools/re_adjudicate.py`) is fenced; the external evaluator itself cannot
  be modified by this repository.
- The full-replay control is a deterministic mismatch/firing control showing
  that the pinned image and semantic table still equal a fresh real-kernel
  elaboration of the committed proof sources.  It is not a soundness proof of
  the marshaled ADT values and not a per-capture check (~623 s kernel replay).
- No `new_axiom`, kernel change, proof-source change, image change, semantic
  table change, reserve spend, coverage change or synthesis/generalisation claim
  is made.  The 13.6× speed-up remains development-corpus-only.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=15 elapsed_s=711.311 max_session_s=622.771 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
