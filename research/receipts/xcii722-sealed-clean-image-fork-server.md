# XCII.722 — Sealed-clean kernel image and warm copy-on-write fork server

T11.116.3.  This receipt records the explicit allowlist and deterministic
sealed-clean HOL/kernel image for both architectures, the frozen dependency
closure and pre-evaluation freeze digests, the single-threaded warm fork server
with copy-on-write fresh children, the real-kernel replay/no-Marshal trust
boundary, the live isolation/adversarial selftest results, matched real
sealed-clean captures on ARM and x86, and the honest measured startup scope and
blockers versus the XCII.721 baseline.  No file under `src/`, no frozen emitter,
no kernel/prelude/definition byte, no coverage row, no reserve population and no
development preloaded image was changed or used.  No human proof file was read
or listed (`research/axis-a/proof-consultations.jsonl` is 0 lines).

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `7c3bdd00`
- Decision: `research/decisions/0011-sealed-clean-image-and-fork-server.md`
- supersedes: []
- superseded_by: null
- Task: T11.116.3 (P0), under decision 0010 (`16G` heavy cap)

Repository state line generated with `tools/receipt_state.sh` after the
implementation commit and before this receipt was added:

```text
base=7c3bdd005e50e1f45394f50337de07213e3371df branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

An explicit-allowlist sealed-clean image (Hol_lib/Hol_loader/Bignum +
`X25_prelude_<arch>` + `X25_defs` + definition-only `X25_bignum_defs`) builds
deterministically for arm and x86 (byte-identical manifests, metas, image files
and server binaries across independent builds; arm freeze digest
`b7fd5199ac185edc63b4f0427bf60ad827bd84a913bdf0cebac8028698dcc98d`, x86
`c6d97099e9c99096d4d9029a2c103874c7373800d3ec285bb166617efe56c7a0`), contains
no Mont_help/Dev_moduli/target proofs and no marshaled theorem values, is
accepted by the existing preloaded-image trust guard, and is served by a
single-threaded parent that forks a fresh isolated child per obligation
(live selftest: 25/25 checks passed; parent init 32.33155 s on arm;
warm trivial child 0.003120/0.003125 s; warm decode child 0.459166/0.458008 s;
parent HOL state and module sentinel unchanged; child definition/sentinel
mutation not visible in a later child).  Warm and cold single-obligation real
captures both return the checked `arm.bignum_add` verdict (warm 36.999 s vs
cold 36.044 s; honest null for N=1 because the parent pays initialization once),
while the second and later obligations in one warm session avoid the ~32 s arm
(or ~55 s x86) foundational initialization.  The XCII.721 development width-4
capture's 639.580 s includes ~600 s of target-family `Mont_help` replay that
sealed-clean mode must not load; that development path is refused by policy and
is not claimed to be accelerated.

## 2. Resource record

Host memory and guard before the final evidence runs (`available 71G >=
3 × 16G = 48G`):

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          53          28           0          43          71
Swap:            125           4         121
$ sh tools/mem_guard.sh build
mem_guard: available_gb=71 full_avg10=0.00 class=build class_cap_gb=16 recommended_gb=23 chosen_gb=16 verdict=allow reason=ok
```

Project-volume disk after the runs:

```text
$ df -h /mnt/1tb_kingston/Tekmerion | tail -1
/dev/nvme1n1p1  1.3T  1.2T  102G  92% /mnt/1tb_kingston
```

The final capped-session ledger (`.bench/t1111163/final_sessions.jsonl`) covers
double image builds, the live selftest, warm/cold captures, unit tests and the
Rust lint-gate test.  All heavy commands ran with cap `16G` through
`tools/cap.sh`; no cap fired.  `nonzero_rc=4` consists of (a) the first
cold-baseline attempt that passed a relative `--workdir` to `sealed_capture.sh`
and failed with nested rc=127/outer rc=5 before the corrected absolute-workdir
run (`36.044 s`, rc=0), and (b) the two full Python-suite runs rc=1 whose only
remaining failure is the pre-existing `test_xcii708_report` mismatch described
in §8.  One parallel cargo invocation was refused before launch by the
single-heavy-session lock (`rc=75`) and was re-run sequentially successfully in
this ledger.  Summary:

```text
$ python3 tools/session_budget.py --ledger .bench/t1111163/final_sessions.jsonl
kernel_sessions=45 elapsed_s=422.705 max_session_s=97.416 nonzero_rc=4
```

Key outer cap lines (actual stderr):

```text
selftest:                 cap.sh: group=870554 rc=0 sampled_group_peak_rss_kb=471584 max_process_vmhwm_kb=203396 elapsed_s=97.416
arm warm capture:         cap.sh: group=877039 rc=0 sampled_group_peak_rss_kb=488696 max_process_vmhwm_kb=242092 elapsed_s=36.999
arm cold baseline:        cap.sh: group=878947 rc=0 sampled_group_peak_rss_kb=39928 max_process_vmhwm_kb=20796 elapsed_s=36.044
x86 warm capture:         cap.sh: group=881336 rc=0 sampled_group_peak_rss_kb=744132 max_process_vmhwm_kb=357452 elapsed_s=60.271
targeted Python tests:    cap.sh: group=902679 rc=0 sampled_group_peak_rss_kb=46416 max_process_vmhwm_kb=29216 elapsed_s=1.374
```

Inner cold-baseline kernel cap (`capture_add_cold/verdict.transcript`):
`cap.sh: group=879316 rc=0 sampled_group_peak_rss_kb=199240
max_process_vmhwm_kb=199240 elapsed_s=33.263`; sealed compile `2.369 s`.

## 3. Files added/changed (implementation commit `7c3bdd00`)

Digests are `sha256sum` outputs on the committed working tree:

| path | role | sha256 |
|---|---|---|
| `research/sealed/sealed-clean/allowlist.json` | explicit sealed-clean allowlist / deny policy | `8109a809b0cb18c00da267084f47fdf025ee99242f055e264df91819145de4ab` |
| `research/sealed/sealed-clean/manifest.arm.json` | frozen ARM closure/manifest | `7bcce76372680ea2f5344256dbba28c47912600d990d5dddb50985cf25265172` |
| `research/sealed/sealed-clean/manifest.x86.json` | frozen x86 closure/manifest | `05a746fa55f3069e24e14ba926d021a776708c0d69742c2ffefbd9481803862f` |
| `research/sealed/sealed-clean/meta.arm.ml` | generated ARM manifest/freeze pin module | `7e9e61e692cdf86951200e616b598b3936cb702b64e198890c65015647c680a2` |
| `research/sealed/sealed-clean/meta.x86.ml` | generated x86 manifest/freeze pin module | `fb9e020277556039ad7308aec49aa3791c15003490313ebcdbc837fd9793efb3` |
| `research/sealed/sealed-clean/README.md` | usage/trust/limits | `4837a65a59c766037d2823ab48603bf127c77c9ac64ba051180e2406778be197` |
| `research/decisions/0011-sealed-clean-image-and-fork-server.md` | decision record | `5bf9b8139eb892e2b7ecaee1e471d66f7c8855927fb2130d2b972a6780ff9d83` |
| `tools/sealed_clean_image.py` | deterministic allowlist image builder/auditor | `49013c067436ecd770a71703828708985f4300352c70577f10a8891b201baa0a` |
| `tools/build_sealed_clean_image.sh` | capped image/server build driver | `6351029ab97d33e85a1d91f7c436d4fa8436315df21e6c2a87b3320fb6c1c046` |
| `tools/sealed_clean_fork_server.ml` | warm single-threaded COW fork server | `8260cda34d27b275e129b43e2bea03beb3a984b481657804ffb7257fb57816ca` |
| `tools/sealed_clean_capture.py` | sealed-clean plugin/capture/adjudicator driver | `f31eb970667b0ac793948e8c50bc15eeb2f41a90d4f7c7de37e7625108c663ce` |
| `tools/sealed_clean_fork_selftest.py` | live isolation/adversarial selftest | `4c5d5e28637f54b18e94ba790a61cd98a8334e6a602cd81d5413a3d3c3ba5e43` |
| `tests/test_sealed_clean_image.py` | 7 deterministic unit tests (no HOL run) | `ea2eb1c250429a7b7647e09d42a7271db4e2611ea1807d14baba40d7f5c53ee7` |

No `src/**` or `research/sealed/frozen.json` file changed:

```text
$ git --no-pager diff --name-only 7c3bdd00^ 7c3bdd00 -- src research/sealed/frozen.json | wc -l
0
```

No new trusted theorem value is introduced: the generated server/probe/meta
sources contain no marshaled theorem data and no `new_axiom`; the allowlist
contains no `Mont_help`/`Dev_moduli`/target module and the existing trust guard
remains unchanged.

## 4. Sealed-clean image, closure and deterministic double build

Allowlist modules: `Hol_lib`, `Hol_loader`, `Bignum`, `X25_prelude_arm|x86`,
`X25_defs`, `X25_bignum_defs` (definitions only).  The manifest records 27
external input file digests/sizes, 16 image files (15 excluding the manifest
itself), the `ocamlobjinfo` dependency closure for every linked compiled unit
(`hol_lib.cmxa` 3 units, `hol_lib.cmx`/`bignum.cmx`/`hol_loader.cmx` 1 each,
`x25_prelude_<arch>.cmx`/`x25_defs.cmx`/`x25_bignum_defs.cmx` 1 each), and the
runtime external module allowlist (`Big_int_Z`, `Bignum`, `Q`, `Z` plus
stdlib/Camlinternal).  Library-source token scan found no prohibited token
(`TEKMERION_PRELOADED_IMAGE_MARKER_V1`, `Marshal.from_string`,
`mont_help.image`, `research/dev-corpus`, `new_axiom`, `CHEAT_TAC`), and the
exact image file set/closure check passed on both architectures.

Two independent builds of each architecture were run sequentially under the
16G cap into fresh directories `.bench/t1111163/det1` and `.bench/t1111163/det2`:

```text
MANIFEST_IDENTICAL_arm
META_IDENTICAL_arm
IMAGE_FILES_IDENTICAL_arm
448bec5b1d0c07b03e96215dc0d1a99da08dd38981e69a8efb818a2d67a4272f  det1/arm/bin/sealed_clean_server.exe
448bec5b1d0c07b03e96215dc0d1a99da08dd38981e69a8efb818a2d67a4272f  det2/arm/bin/sealed_clean_server.exe
448bec5b1d0c07b03e96215dc0d1a99da08dd38981e69a8efb818a2d67a4272f  .bench/sealed-clean/arm/bin/sealed_clean_server.exe
MANIFEST_MATCHES_CANONICAL_arm
META_MATCHES_CANONICAL_arm
MANIFEST_IDENTICAL_x86
META_IDENTICAL_x86
IMAGE_FILES_IDENTICAL_x86
0766461966a5e200d1ff4a5afd5eb41bd4cf313c3f36ed8d0c6e1cb29e5aaad3  det1/x86/bin/sealed_clean_server.exe
0766461966a5e200d1ff4a5afd5eb41bd4cf313c3f36ed8d0c6e1cb29e5aaad3  det2/x86/bin/sealed_clean_server.exe
0766461966a5e200d1ff4a5afd5eb41bd4cf313c3f36ed8d0c6e1cb29e5aaad3  .bench/sealed-clean/x86/bin/sealed_clean_server.exe
MANIFEST_MATCHES_CANONICAL_x86
META_MATCHES_CANONICAL_x86
```

Actual builder/audit lines (from `det1_arm.log` / `det1_x86.log`; det2
identical):

```text
SEALED_CLEAN_IMAGE_BUILT {"arch":"arm", ... "external_inputs":27,"freeze_digest":"b7fd5199ac185edc63b4f0427bf60ad827bd84a913bdf0cebac8028698dcc98d","image_files":16,"manifest_bytes":51367,"manifest_sha256":"7bcce76372680ea2f5344256dbba28c47912600d990d5dddb50985cf25265172", "modules":["Hol_lib","Hol_loader","Bignum","X25_prelude_arm","X25_defs","X25_bignum_defs"]}
sealed_clean_image: audit OK arch=arm freeze_digest=b7fd5199ac185edc63b4f0427bf60ad827bd84a913bdf0cebac8028698dcc98d manifest_sha256=7bcce76372680ea2f5344256dbba28c47912600d990d5dddb50985cf25265172 files=15 external=27 preloaded_guard=allow
SEALED_CLEAN_IMAGE_AUDIT_OK
server_bytes=27716080

SEALED_CLEAN_IMAGE_BUILT {"arch":"x86", ... "external_inputs":27,"freeze_digest":"c6d97099e9c99096d4d9029a2c103874c7373800d3ec285bb166617efe56c7a0","image_files":16,"manifest_bytes":51238,"manifest_sha256":"05a746fa55f3069e24e14ba926d021a776708c0d69742c2ffefbd9481803862f", "modules":["Hol_lib","Hol_loader","Bignum","X25_prelude_x86","X25_defs","X25_bignum_defs"]}
sealed_clean_image: audit OK arch=x86 freeze_digest=c6d97099e9c99096d4d9029a2c103874c7373800d3ec285bb166617efe56c7a0 manifest_sha256=05a746fa55f3069e24e14ba926d021a776708c0d69742c2ffefbd9481803862f files=15 external=27 preloaded_guard=allow
SEALED_CLEAN_IMAGE_AUDIT_OK
server_bytes=28363848
```

The committed frozen manifests/metas are the exact `det1`/`canonical` bytes
(unit test `test_deterministic_image_build_audit_and_closure` also compares a
fresh build against `manifest.arm.json`/`meta.arm.ml`).  `library_trust_guard.py`
returns `verdict=allow reason=no-preloaded-image-marker` for the image `lib/`
and `rc=3 reason=preloaded-image-forbidden` for a preloaded `Mont_help` fixture.

## 5. Warm fork server and live isolation/adversarial selftest

Live selftest command (under outer cap 16G, actual summary/err):

```text
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 600 16G -- \
    python3 tools/sealed_clean_fork_selftest.py \
      --image-dir .bench/sealed-clean/arm/image \
      --workdir .bench/t1111163/selftest --cap 16G --timeout 300
...
sealed_clean_fork_selftest: checks=25 failures=0 report=.../report.json
SEALED_CLEAN_FORK_SELFTEST_OK
cap.sh: preflight memory available_gb=72 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=870554 rc=0 sampled_group_peak_rss_kb=471584 max_process_vmhwm_kb=203396 elapsed_s=97.416
```

Selected actual check lines (full log `.bench/t1111163/selftest.out`):

```text
SELFTEST_CHECK name=server_ready_and_inherited_fd_closed ok=yes {"parent_init_wall_s": 32.33155, "ready_line": "SEALED_CLEAN_SERVER_READY pid=871150 arch=arm manifest_sha256=7bcce76372680ea2f5344256dbba28c47912600d990d5dddb50985cf25265172 freeze_digest=b7fd5199ac185edc63b4f0427bf60ad827bd84a913bdf0cebac8028698dcc98d module_init_end=1797606020.735834 main_start=1797606020.963761 inherited_fds_closed=1 socket=.../fork.sock", "server_pid": "871150"}
SELFTEST_CHECK name=child1_decode_ok ok=yes {"child_wall_s": "0.459166", "response": {"constants_after": "1108", "constants_before": "1108", "child_pid": "873076", "definitions_after": "1050", "definitions_before": "1050", "axioms_after": "3", "axioms_before": "3", "parent_unchanged": "yes", "rc": "0", "scratch_purged": "yes", "sentinel_after": "0", "sentinel_before": "0"}}
SELFTEST_CHECK name=child1_isolation_fds_and_group ok=yes {"isolation": {"isolation_open_fds_after_close": "0,1,2", "isolation_open_fds_at_work": "0,1,2", "isolation_ppid": "871150", "isolation_pid": "873076", "isolation_pgid": "870554", "isolation_sid": "870554", ...}, "server_pid": "871150"}
SELFTEST_CHECK name=child2_second_obligation_ok ok=yes {"child1_pid": "873076", "child2_pid": "873110", "child2_wall_s": "0.458008", "parent_init_wall_s": 32.33155}
SELFTEST_CHECK name=child3_mutation_in_child_only ok=yes {"response": {"parent_unchanged": "yes", "rc": "0", "scratch_purged": "yes", "sentinel_after": "0", "sentinel_before": "0", ...}, "transcript_tail": "PLUGIN_MUTATE present=true sentinel=12345\n===FORK_CHILD_DONE===\n"}
SELFTEST_CHECK name=child4_no_cross_task_state ok=yes {"child3_pid": "873158", "child4_pid": "873159", "transcript": "PLUGIN_CLEAN present=false sentinel=0\n===FORK_CHILD_DONE==="}
SELFTEST_CHECK name=trivial_child1_ok ok=yes {"child_wall_s": "0.003120"}
SELFTEST_CHECK name=trivial_child2_ok ok=yes {"child_wall_s": "0.003125"}
```

All 25 checks passed, covering: warm child startup and distinct PIDs; open FDs
only `0,1,2` in the child (injected inherited fd closed at server startup:
`inherited_fds_closed=1`); child stays in the server/cap process group and
session (`pgid=sid=870554`, no `setsid`); COW isolation (child 3 defines
`sealed_clean_child_probe` and sets the cross-module sentinel to 12345; child 4
sees `present=false sentinel=0`; parent always sees unchanged constants
1108→1108, axioms 3→3, definitions 1050→1050, sentinel 0→0); scratch directory
purged after child exit; plugin SHA mismatch refused
(`plugin-sha256-mismatch`), prohibited plugin token refused
(`prohibited-plugin-token:Marshal.from_string`), non-fresh workdir refused
(`workdir-not-fresh`), non-0700 workdir refused (`workdir-not-0700`), path
inside frozen image refused (`path-inside-frozen-image`), wrong arch refused
(`arch-mismatch`); image audit clean/refuses tampered manifest
(`freeze-digest-mismatch`) and extra `lib/mont_help.ml`
(`image-file-set-mismatch`); preloaded `Mont_help` library refused by
`library_trust_guard.py` (`rc=3`), sealed-clean library accepted (`rc=0`);
`sealed_clean_capture.py` refuses `--extra-module mont_help` and a library dir
with a preloaded marker (`rc=3`); existing `tools/sealed_capture.sh --plan-only`
still refuses the preloaded library (`rc=3`); real server refuses prohibited
environment (`rc=3 reason=prohibited-env:LD_PRELOAD`) and tampered manifest
(`rc=3 reason=manifest-sha256-mismatch`).

## 6. Real sealed-clean captures and measured startup comparison

Common inputs: accepted `arm.bignum_add.BIGNUM_ADD_CORRECT` and
`x86.bignum_add.BIGNUM_ADD_CORRECT` observations
(`statement.txt`, `emitted.answer` under `research/axis-a/observations/...`),
committed objects under `.bench/s2n-bignum/<arch>/generic/bignum_add.o`,
expected statement/object rows in `research/axis-a/*.csv`, no extra module.
Warm captures use `tools/sealed_clean_capture.py` against the sealed-clean
image; the cold baseline uses unmodified `tools/sealed_capture.sh` with the
approved `.bench/xcii34/gen` library.

ARM warm (outer cap 36.999 s; server ready 31.729803 s; child wall 2.701792 s;
plugin compile 2.365 s; manifest `fork_parent_unchanged=yes`,
`fork_scratch_purged=yes`, image manifest/freeze pinned):

```text
===VERDICT=== status=checked theorem=BIGNUM_ADD_CORRECT conclusion_sha256=9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1
CheckedVerdict theorem=BIGNUM_ADD_CORRECT conclusion_sha256=9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36 answer_sha256=8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14 object_sha256=69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_add.BIGNUM_ADD_CORRECT
sealed_clean_capture: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=877039 rc=0 sampled_group_peak_rss_kb=488696 max_process_vmhwm_kb=242092 elapsed_s=36.999
```

ARM cold baseline (outer cap 36.044 s; inner kernel cap 33.263 s; nested
compile 2.369 s; same checked verdict/conclusion/object/answer digests):

```text
CheckedVerdict theorem=BIGNUM_ADD_CORRECT conclusion_sha256=9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36 answer_sha256=8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14 object_sha256=69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_add.BIGNUM_ADD_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=878947 rc=0 sampled_group_peak_rss_kb=39928 max_process_vmhwm_kb=20796 elapsed_s=36.044
```

x86 warm (outer cap 60.271 s; server ready 54.754115 s; child wall 3.267960 s;
manifest parent unchanged/scratch purged; checked verdict matches the x86
observation):

```text
===VERDICT=== status=checked theorem=BIGNUM_ADD_CORRECT conclusion_sha256=60ab91857b2496324d9ffb486dfcb65768baf9d829ea0cb64739332ee13def87 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b43f124749a231d992a08ca9f770cf166ff86f10d409d57a832a08091ee24490
CheckedVerdict theorem=BIGNUM_ADD_CORRECT conclusion_sha256=60ab91857b2496324d9ffb486dfcb65768baf9d829ea0cb64739332ee13def87 answer_sha256=2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d object_sha256=b43f124749a231d992a08ca9f770cf166ff86f10d409d57a832a08091ee24490 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_add.BIGNUM_ADD_CORRECT
sealed_clean_capture: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=881336 rc=0 sampled_group_peak_rss_kb=744132 max_process_vmhwm_kb=357452 elapsed_s=60.271
```

Isolation witness files (both captures) record `isolation_open_fds_after_close=0,1,2`,
`isolation_open_fds_at_work=0,1,2`, `isolation_prohibited_env=none`,
`isolation_sentinel_seen=0`, `isolation_parent_sentinel_read=0`, and child
pids distinct from parent pids (ARM child 878366 / server 877276; x86 child
883257 / server 881598).

Measured startup comparison (all values from the commands above and XCII.721,
not guessed):

| measurement | value | interpretation |
|---|---:|---|
| XCII.721 environment startup/helper loading (dev width-4, includes `Mont_help`) | 639.580 s | 97.73% of its 654.413 s kernel cap; ~600 s is development `Mont_help` helper replay |
| sealed-clean arm parent init (cold once) | 32.33155 s (selftest) / 31.729803 s ready wall (capture) | approved kernel + `X25_prelude_arm` + `X25_defs` initialization, paid once per server session |
| sealed-clean x86 parent init (cold once) | 54.754115 s ready wall | x86 prelude initialization, paid once per server session |
| warm trivial child (arm) | 0.003120 s / 0.003125 s | fork + FD close + chdir + Dynlink load + exit (no obligation work) |
| warm decode child (arm) | 0.459166 s / 0.458008 s | same parent, two distinct obligations; includes `define_from_elf` + `ARM_MK_EXEC_RULE` |
| warm real obligation child (arm.bignum_add) | 2.701792 s | proof/decode time only; no repeated environment init |
| single-obligation real capture, warm vs cold | 36.999 s vs 36.044 s | **honest null for N=1** (~0.955 s slower: fork server/plugin path; parent init still paid once) |
| second obligation in same warm server | avoids ~32 s (arm) / ~55 s (x86) cold init | startup acceleration is amortized across obligations served by one warm parent; second decode child wall 0.458008 s vs cold env init 32.33155 s |

Relative to XCII.721's 639.580 s environment startup, the sealed-clean arm
foundational parent initialization is 32.33155 s (≈5.05%, ~19.8× smaller),
but the comparison is component-wise, not like-for-like: the ~600 s
`Mont_help` replay is target-family development helper data and is deliberately
excluded from the sealed-clean image.  For the XCII.721 width-4 development
capture itself, sealed-clean mode is an honest blocker/refusal: it refuses
`--extra-module mont_help`/`dev_moduli` and never loads the preloaded
`Mont_help` image, so that development helper replay cannot be moved into the
sealed image without weakening sealed isolation and violating decision 0009 /
requirement 1.  The measured acceleration is on the allowlisted foundational
environment startup and is realized once the same warm parent serves multiple
obligations; a single real obligation shows no total-wall gain.

## 7. Files/digests for the real capture (ARM warm)

```text
image_dir=.bench/sealed-clean/arm/image
image_manifest_sha256=7bcce76372680ea2f5344256dbba28c47912600d990d5dddb50985cf25265172
image_freeze_digest=b7fd5199ac185edc63b4f0427bf60ad827bd84a913bdf0cebac8028698dcc98d
server_sha256=448bec5b1d0c07b03e96215dc0d1a99da08dd38981e69a8efb818a2d67a4272f
object=.bench/s2n-bignum/arm/generic/bignum_add.o sha256=69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1
statement=research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/statement.txt sha256=96992821f3b15a8578cacf2aaefeab5ebb3083d191f998a08f6d0a3003fa339a
answer=research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/emitted.answer sha256=8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14
plugin_sha256=b97bd84d97e19fe57bc4a524863d9ed3c95cbf4845900929ac886854de477ead
expected_statement_sha256=9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36
expected_object_sha256=69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1
fork_parent_pid=877276
fork_child_pid=878366
fork_parent_unchanged=yes
fork_scratch_purged=yes
```

The x86 manifest records image manifest `05a746fa55f3069e24e14ba926d021a776708c0d69742c2ffefbd9481803862f`,
freeze `c6d97099e9c99096d4d9029a2c103874c7373800d3ec285bb166617efe56c7a0`,
server `0766461966a5e200d1ff4a5afd5eb41bd4cf313c3f36ed8d0c6e1cb29e5aaad3`,
plugin `cfb39602d96ce37f105e64a3ea0cce7fc38fca85c5b4961d403c163c8a8b10cb`,
child `883257`, parent `881598`, parent unchanged/scratch purged.

## 8. Check outputs

Deterministic unit tests (`tests/test_sealed_clean_image.py`, 7 tests, no HOL
run; also included in the full suite):

```text
Ran 7 tests in 0.629s
OK
```

Targeted tests under cap 16G (sealed-clean + existing preloaded trust fence +
verdict wording):

```text
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 120 16G -- \
    python3 -m unittest tests.test_sealed_clean_image tests.test_mont_help_preloaded_image tests.test_sealed_verdict_wording -v
Ran 22 tests in 1.326s
OK
cap.sh: group=902679 rc=0 sampled_group_peak_rss_kb=46416 max_process_vmhwm_kb=29216 elapsed_s=1.374
```

Full Python suite under cap 16G:

```text
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 900 16G -- \
    python3 -m unittest discover -s tests -p 'test_*.py'
Ran 229 tests in 24.142s
FAILED (failures=1, skipped=1)
cap.sh: group=891354 rc=1 sampled_group_peak_rss_kb=239628 max_process_vmhwm_kb=239028 elapsed_s=24.202
```

The sole failure is the pre-existing `test_report_reproduces_deterministically`
(`research/experiments/xcii708/report.json`/`report.md` stale relative to the
committed `src/tools/emit.rs`: report expects emit 2,035,782 B / 44,823 lines;
committed emit is 2,036,693 B / 44,844 lines from `1cf8a206` T11.115.3).  It is
unrelated to this task, no `src/**` file changed in `7c3bdd00`, and no
unrelated report was regenerated.  The first full-suite run also showed 4
errors in the new unit tests caused by `test_reserve_populations`'s process-wide
`sys.addaudithook` blocking `.ml` opens in the same Python process; the tests
were changed to perform `.ml` reads/writes through subprocesses, and the rerun
above has zero new-test failures.

Rust lint gate (`tests/xcii232_lint_gate.rs`, includes the pinned
`tools/sealed_capture.sh` fail-open inventory) under cap 16G:

```text
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 600 16G -- \
    cargo test --offline --test xcii232_lint_gate
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=898710 rc=0 sampled_group_peak_rss_kb=5354608 max_process_vmhwm_kb=5369396 elapsed_s=93.073
```

Proof access / exposure log / disk:

```text
$ python3 tools/proof_access.py status
{"content_read": false, "counts": {"dirs": 7, "files": 1393}, "exposure_log": "research/axis-a/proof-consultations.jsonl", "locked": true, ...}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Receipt lint, dashboard and marginal-cost checks (actual outputs after the
session footer was appended):

```text
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
rc=0
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
rc=0
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=44 measured_kernel_sessions=2473 measured_elapsed_s=103733.609 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
rc=0
```

## 9. Honest limits and blockers

- **Single-obligation null.** A warm server starts from a cold parent; for one
  obligation the parent initialization is still paid once, so the measured
  total is 36.999 s warm vs 36.044 s cold for `arm.bignum_add` (slightly slower
  due to the fork-server/plugin path).  The measured win is amortization across
  obligations in one server session (the selftest's second decode child
  completes in 0.458 s with no repeated 32.33 s arm init; x86 init is 54.75 s).
- **XCII.721 dev capture not accelerated.** The XCII.721 639.580 s environment
  startup includes ~600 s of development `Mont_help` helper replay.  `Mont_help`
  and `Dev_moduli` are target-family proofs/relationships/search hints and are
  excluded by the allowlist and refused by `sealed_clean_capture.py`; loading
  the development `Mont_help` image remains forbidden.  No claim is made that
  sealed-clean mode accelerates that development path.
- **Parent initialization is not split per module.** The 32.33155 s arm /
  54.754115 s x86 parent-init figure is the wall from server spawn to the
  `SEALED_CLEAN_SERVER_READY` marker after all linked module initializers; no
  per-module HOL timing is claimed.
- **Per-process cap, sequential children.** `tools/cap.sh` limits one process
  via RLIMIT_AS and kills the process group on timeout; children stay in the
  parent's process group (no `setsid`), and requests are strictly sequential
  (single-threaded parent, one child at a time).  Aggregate tree memory is not
  capped (AGENTS §7a).
- **Dynamic plugins are candidate answer code.** Native `Dynlink` loads the
  per-obligation `.cmxs` only in the forked child; its SHA-256 and prohibited
  tokens are checked by parent and child, and the child runs the real kernel.
  The parent never loads a plugin.  This is the same trust boundary as the
  existing sealed unit's candidate tactic: the candidate is untrusted input,
  the kernel/adjudicator decide the verdict.
- **Binary not committed.** The frozen manifests/metas/image files are
  committed and deterministic; the built server binary and `.bench` images are
  git-ignored per AGENTS §7.  Any change to the server source, allowlist or
  approved library requires a rebuilt image, new freeze digest, audit and
  receipt.
- **Pre-existing full-suite failure.** `test_xcii708_report` remains failing
  because the committed XCII.708 report is stale against committed
  `src/tools/emit.rs` from an earlier T11.115.3 commit; not fixed here (no
  unrelated work).

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=45 elapsed_s=422.705 max_session_s=97.416 nonzero_rc=4
<!-- END TEKMERION_HARNESS_SESSIONS -->
