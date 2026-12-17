# XCII.702 — sealed engine refreeze at current HEAD (T11.112.5 prerequisite)

- **Date:** 2026-12-17
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`
- **Base commit:** `679e584c6d2adf4eafde52746af5815fe412afe5` (short `679e584c`)
- **Deliverable:** rebuild and deterministically refreeze the sealed engine at current HEAD without changing source or coverage; refresh identity-only derived records; store and verify content-addressed artifacts; re-confirm baseline and 30/30 regression identity; update the T11.112.5 queue note (item remains open).
- **Result in one line:** release engine rebuilt at `679e584c` (`emit` `60ded2b7…` 6,116,888 B; `emit_x86` `9a07c3db…` 6,253,368 B; `Cargo.lock` unchanged `1df1d98a…`), two freeze runs byte-identical (`frozen.json` `fdc95cc1…`), both new `.xz` artifacts stored/verified (1,764,476 B and 1,789,352 B), cmadd baseline `316f7887…`/249,701 B and 30/30 regression `diff=0` unchanged, 279-row census identity-only (matches 233/46, only `compiler_revision` changed on 279 rows), all checks green, receipt committed and pushed to both secondary remotes.

No source, tests, coverage/ledger cells, proof files or unrelated frozen files were changed. No HOL/kernel/proof run, no human proof read, no HF push. Scratch under `.bench/xcii702/**` is git-ignored.

## 1. Resource record and limits

Before the heavy runs:

```text
$ git rev-parse HEAD
679e584c6d2adf4eafde52746af5815fe412afe5
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          46          59           1          17          78
Swap:            125           8         117
$ df -h .
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T  113G  92% /mnt/1tb_kingston
$ tools/mem_guard.sh --cap 6G
mem_guard: available_gb=78 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=26 chosen_gb=6 verdict=allow reason=ok
```

Final resource check:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          49          55           1          18          75
Swap:            125           8         117
$ tools/mem_guard.sh --cap 6G
mem_guard: available_gb=75 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=25 chosen_gb=6 verdict=allow reason=ok
```

Every heavy command ran through `tools/cap.sh` with
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii702/sessions.jsonl`
and a 6G cap, one at a time; every preflight printed `verdict=allow`, no cap
fired, and every capped command returned `rc=0`. The proof tree was never
opened or chmod-ed; `research/axis-a/proof-consultations.jsonl` stayed 0 lines.
Disk had 113G available (`df -h .`) and all new committed blobs are under 8 MiB.

## 2. Before/after identity and release build

Before rebuild (stale XCII.692 engine):

```console
$ sha256sum target/release/emit target/release/emit_x86 Cargo.lock
65b56bafbbcac3acdd3e5c2cc4d3b185d85db22e15ea082ffe17684bf5789fc0  target/release/emit
74c8c699cbb15f24f59e1f4fd2edab1b3fca53bcfc86cdca456fc66b826a023e  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
```

Release build (capped 6G, `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`):

```console
$ ... CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    tools/cap.sh --timeout 3600 6G -- cargo build --release --offline
cap.sh: preflight memory available_gb=78 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
   Compiling tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 1m 13s
cap.sh: group=327310 rc=0 sampled_group_peak_rss_kb=2917424 max_process_vmhwm_kb=2272960 elapsed_s=73.585
```

After rebuild:

```console
$ sha256sum target/release/emit target/release/emit_x86 Cargo.lock
60ded2b70794835c41578c5559131b7d37a3c9e57b0019dda09d57c6b3e00461  target/release/emit
9a07c3dba736a93f78ed9b7b0909831d4fcc11ae68568e0dd9043d93114ef3c5  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
$ stat -c '%s %n' target/release/emit target/release/emit_x86 Cargo.lock
6116888 target/release/emit
6253368 target/release/emit_x86
2392 Cargo.lock
```

## 3. Deterministic refreeze and artifact store

```console
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii702/frozen_run1.json
cap.sh: preflight memory available_gb=78 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: wrote .bench/xcii702/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=330377 rc=0 sampled_group_peak_rss_kb=29432 max_process_vmhwm_kb=37188 elapsed_s=0.068
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii702/frozen_run2.json
cap.sh: preflight memory available_gb=78 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: wrote .bench/xcii702/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=330439 rc=0 sampled_group_peak_rss_kb=29420 max_process_vmhwm_kb=37176 elapsed_s=0.067
$ cmp .bench/xcii702/frozen_run1.json .bench/xcii702/frozen_run2.json && echo byte_identical=yes
byte_identical=yes
$ sha256sum .bench/xcii702/frozen_run1.json .bench/xcii702/frozen_run2.json research/sealed/frozen.json
fdc95cc17c65d3bfbc2aaefe7c5de1051a96981c4017456f80a154a03467b649  .bench/xcii702/frozen_run1.json
fdc95cc17c65d3bfbc2aaefe7c5de1051a96981c4017456f80a154a03467b649  .bench/xcii702/frozen_run2.json
fdc95cc17c65d3bfbc2aaefe7c5de1051a96981c4017456f80a154a03467b649  research/sealed/frozen.json
```

The `frozen.json` diff touches only the two `engine_binaries` `bytes`/`sha256`
entries; `Cargo.lock`, dependency closure, kernel library and HOL fields are
unchanged.

Artifact store/verify (additive: old XCII.692 blobs remain; store now 26 `.xz`
files):

```console
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
cap.sh: preflight memory available_gb=78 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
store: emit digest=60ded2b70794835c41578c5559131b7d37a3c9e57b0019dda09d57c6b3e00461 uncompressed=6116888 stored=1764476 path=research/sealed/artifacts/sha256/60ded2b70794835c41578c5559131b7d37a3c9e57b0019dda09d57c6b3e00461.xz
store: emit_x86 digest=9a07c3dba736a93f78ed9b7b0909831d4fcc11ae68568e0dd9043d93114ef3c5 uncompressed=6253368 stored=1789352 path=research/sealed/artifacts/sha256/9a07c3dba736a93f78ed9b7b0909831d4fcc11ae68568e0dd9043d93114ef3c5.xz
store=ok stored=2 total_store_bytes=45190680 budget_bytes=20971520
cap.sh: group=330510 rc=0 sampled_group_peak_rss_kb=144712 max_process_vmhwm_kb=161960 elapsed_s=2.035
$ chmod 644 research/sealed/artifacts/sha256/*.xz
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
cap.sh: preflight memory available_gb=78 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
verify: emit ok digest=60ded2b70794835c41578c5559131b7d37a3c9e57b0019dda09d57c6b3e00461 bytes=6116888 stored=1764476 path=research/sealed/artifacts/sha256/60ded2b70794835c41578c5559131b7d37a3c9e57b0019dda09d57c6b3e00461.xz
verify: emit_x86 ok digest=9a07c3dba736a93f78ed9b7b0909831d4fcc11ae68568e0dd9043d93114ef3c5 bytes=6253368 stored=1789352 path=research/sealed/artifacts/sha256/9a07c3dba736a93f78ed9b7b0909831d4fcc11ae68568e0dd9043d93114ef3c5.xz
verify=ok artifacts=2 store=research/sealed/artifacts
cap.sh: group=330637 rc=0 sampled_group_peak_rss_kb=45628 max_process_vmhwm_kb=65048 elapsed_s=1.200
$ ls -l research/sealed/artifacts/sha256/60ded2b70794835c41578c5559131b7d37a3c9e57b0019dda09d57c6b3e00461.xz \
         research/sealed/artifacts/sha256/9a07c3dba736a93f78ed9b7b0909831d4fcc11ae68568e0dd9043d93114ef3c5.xz
-rw-r--r-- 1 one one 1764476 Dec 17 02:38 research/sealed/artifacts/sha256/60ded2b70794835c41578c5559131b7d37a3c9e57b0019dda09d57c6b3e00461.xz
-rw-r--r-- 1 one one 1789352 Dec 17 02:38 research/sealed/artifacts/sha256/9a07c3dba736a93f78ed9b7b0909831d4fcc11ae68568e0dd9043d93114ef3c5.xz
```

Both new blobs are well under 8,388,608 bytes (mode 644).

## 4. Baseline and regression identity

```console
$ target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --query .bench/xcii522/cmadd.statement.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --mode answer --out .bench/xcii702/baseline_original.answer
wrote .bench/xcii702/baseline_original.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
$ sha256sum .bench/xcii702/baseline_original.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii702/baseline_original.answer
$ stat -c '%s %n' .bench/xcii702/baseline_original.answer
249701 .bench/xcii702/baseline_original.answer
```

30-case regression (`.bench/xcii690/nonreg.py`, final debug emitters
`51a2ffba…`/`c0d51b72…`):

```console
$ ... tools/cap.sh --timeout 900 6G -- python3 .bench/xcii690/nonreg.py
cap.sh: preflight memory available_gb=75 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
name rc sha bytes MATCH
x86_madd                     rc=0 ac6c4c0ed89f6988 169177 want=ac6c4c0ed89f6988 MATCH
arm_demont_p256              rc=0 f9e95c242bebbfd6   1681 want=f9e95c242bebbfd6 MATCH
arm_demont_p256k1            rc=0 0dd3a8169b99fd28   5686 want=0dd3a8169b99fd28 MATCH
arm_demont_sm2               rc=0 43e574f701658515   1680 want=43e574f701658515 MATCH
arm_demont_p521              rc=0 eb8d0c4e6abca7f4   6614 want=eb8d0c4e6abca7f4 MATCH
x86_p256_alt                 rc=0 bd4904baaff7ae9d   2054 want=bd4904baaff7ae9d MATCH
arm_corpus_demont_n4         rc=0 0f873a8de4078e6a   8391 want=0f873a8de4078e6a MATCH
arm_corpus_demont_n5         rc=0 e958d3065c03a230   8959 want=e958d3065c03a230 MATCH
arm_corpus_demont_n6         rc=0 8a7820afc58b5680   9512 want=8a7820afc58b5680 MATCH
arm_corpus_demont_n7         rc=0 0cdda523537122f1  10070 want=0cdda523537122f1 MATCH
arm_corpus_demont_n8         rc=0 afab3a12a03112fc  10633 want=afab3a12a03112fc MATCH
arm_corpus_demont_n9         rc=0 5246160e9df83073  11191 want=5246160e9df83073 MATCH
x86_corpus_lg_n4             rc=0 1ed90f192fd86d71   2091 want=1ed90f192fd86d71 MATCH
x86_corpus_adx_n4            rc=0 c4f22d0660bce57e   2012 want=c4f22d0660bce57e MATCH
x86_corpus_sf_n4             rc=0 450fe53203317522   4077 want=450fe53203317522 MATCH
x86_corpus_lg_n5             rc=0 d270ca8c878e178c   2091 want=d270ca8c878e178c MATCH
x86_corpus_adx_n5            rc=0 c6c3322330baeb40   2012 want=c6c3322330baeb40 MATCH
x86_corpus_sf_n5             rc=0 fc4ab5ae4aad3ebf   4091 want=fc4ab5ae4aad3ebf MATCH
x86_corpus_lg_n6             rc=0 49c3f7e9f5f99df9   2091 want=49c3f7e9f5f99df9 MATCH
x86_corpus_adx_n6            rc=0 68c536dbc0f110e4   2012 want=68c536dbc0f110e4 MATCH
x86_corpus_sf_n6             rc=0 8426154ce5113281   4107 want=8426154ce5113281 MATCH
x86_corpus_lg_n7             rc=0 5aa5ecddf0391008   2091 want=5aa5ecddf0391008 MATCH
x86_corpus_adx_n7            rc=0 b86f3257fe8daf40   2012 want=b86f3257fe8daf40 MATCH
x86_corpus_sf_n7             rc=0 6fb07c202ff415b6   4124 want=6fb07c202ff415b6 MATCH
x86_corpus_lg_n8             rc=0 b2efd8e298b8b5dd   2091 want=b2efd8e298b8b5dd MATCH
x86_corpus_adx_n8            rc=0 583534da5ab248ee   2014 want=583534da5ab248ee MATCH
x86_corpus_sf_n8             rc=0 616961f3a1556c38   4139 want=616961f3a1556c38 MATCH
x86_corpus_lg_n9             rc=0 7310beca1acba622   2091 want=7310beca1acba622 MATCH
x86_corpus_adx_n9            rc=0 c960cedb3992e5df   2014 want=c960cedb3992e5df MATCH
x86_corpus_sf_n9             rc=0 20eb7a592667c13b   4154 want=20eb7a592667c13b MATCH
total=30 diff=0
cap.sh: group=350458 rc=0 sampled_group_peak_rss_kb=196800 max_process_vmhwm_kb=177972 elapsed_s=5.884
```

Madd baseline remains `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` (169,177 B).

## 5. Census identity-only refresh

Debug emitters rebuilt (capped 6G):

```console
$ ... CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    tools/cap.sh --timeout 1800 6G -- cargo build --offline --bin emit --bin emit_x86
cap.sh: preflight memory available_gb=78 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
    Finished `dev` profile [unoptimized] target(s) in 0.00s
cap.sh: group=331049 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027
$ sha256sum target/debug/emit target/debug/emit_x86
51a2ffba850d68aed5592dfd8f22636c0af937311aa73c8802998901fa771771  target/debug/emit
c0d51b729bc61cf7a04f6341d83636fc4c65784a76ff3e7855eedbeaac05a0ed  target/debug/emit_x86
$ stat -c '%s %n' target/debug/emit target/debug/emit_x86
18697656 target/debug/emit
19069120 target/debug/emit_x86
```

279-row census (`.bench/xcii700/tasks.txt` = 279 rows, before copy
`.bench/xcii702/emission-before.csv`):

```console
$ ... tools/cap.sh --timeout 3600 6G -- \
    python3 tools/emission_census.py --tasks-file .bench/xcii700/tasks.txt \
      --spent-manifest .bench/xcii558/spent-arm-demont.json \
      --spent-manifest research/axis-a/disclosed-development-allowlist.json \
      --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=279
compiler_revision 679e584c6d2adf4eafde52746af5815fe412afe5
emitter_source_sha256 f3c47d7f640748dea3debde41a1d476cb1857ec56dc91d18c5793c90c7c9dbc3
cap.sh: group=331106 rc=0 sampled_group_peak_rss_kb=335788 max_process_vmhwm_kb=190376 elapsed_s=246.044
```

Before/after comparison:

```text
before_rows 279
after_rows 279
task_order_identical True
task changed=0
emission_path changed=0
emitted_sha256 changed=0
audit_sha256 changed=0
matches changed=0
command changed=0
compiler_revision changed=279
emitter_sha256 changed=0
emitter_bytes_sha256 changed=0
emitter_source_sha256 changed=0
before_matches {'yes': 233, 'no': 46}
after_matches {'yes': 233, 'no': 46}
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT emitted=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 audit=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 matches=yes
x86.bignum_madd.BIGNUM_MADD_CORRECT emitted=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 audit=1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278 matches=no
```

Only `compiler_revision` changed (279 rows, `bbb32ff9…` → `679e584c…`).
`emitter_sha256`/`emitter_source_sha256` were already current from XCII.700
(debug emitters unchanged and rebuilt clean), so their change counts are 0.

## 6. Derived identity and checks

```console
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 f3c47d7f640748dea3debde41a1d476cb1857ec56dc91d18c5793c90c7c9dbc3
cap.sh: group=341445 rc=0 sampled_group_peak_rss_kb=34596 max_process_vmhwm_kb=35660 elapsed_s=0.098
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279
dimensions_checked 2511
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
cap.sh: group=341497 rc=0 sampled_group_peak_rss_kb=34868 max_process_vmhwm_kb=35788 elapsed_s=0.062
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
cap.sh: group=341548 rc=0 sampled_group_peak_rss_kb=25532 max_process_vmhwm_kb=0 elapsed_s=0.042
$ ... tools/cap.sh --timeout 600 6G -- sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)
cap.sh: group=341647 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027
$ ... tools/cap.sh --timeout 600 6G -- python3 .bench/xcii700/refresh_construction_record_hashes.py
updated_records 0
regenerated hand-choices.csv
cap.sh: group=341689 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.034
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (24472 bytes), research/dashboard.json (41774 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
cap.sh: group=341872 rc=0 sampled_group_peak_rss_kb=25296 max_process_vmhwm_kb=34752 elapsed_s=0.263
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
cap.sh: group=341923 rc=0 sampled_group_peak_rss_kb=25408 max_process_vmhwm_kb=35120 elapsed_s=0.260
```

Construction-record evidence already carried the current source hashes
(`src/tools/arith_derive/cmadd.rs` `459a53a8…`, `src/tools/emit.rs`
`d2fe0861…`); refresh updated 0 records and `hand-choices.csv` regenerated
with no diff, so no construction-record prose/decision/count changed.
`evidence-dimensions.csv` likewise refreshed with 0 row changes and no diff.

## 7. Validation

```console
$ ... tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 132 tests in 16.524s
OK
cap.sh: group=342174 rc=0 sampled_group_peak_rss_kb=258440 max_process_vmhwm_kb=234748 elapsed_s=16.582
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=33 measured_kernel_sessions=2195 measured_elapsed_s=93690.011 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Post-receipt `python3 tools/marginal_cost.py` printed the same counts
(`measured_receipts=33`) and rewrote byte-identical outputs, so no derived
output changed; `--check` remained `check=ok`. `git diff --check` reported only
trailing-whitespace on the 279 `current-emission.csv` diff lines because that
file uses CRLF line endings in both the old and new versions (Python `csv`
writer output, unchanged). The staged blob size check
(`git ls-files -s -- <paths> | awk ... | git cat-file --batch-check ...`) is
recorded below before commit:

```text
1884752 TODO.md
1789352 research/sealed/artifacts/sha256/9a07c3dba736a93f78ed9b7b0909831d4fcc11ae68568e0dd9043d93114ef3c5.xz
1764476 research/sealed/artifacts/sha256/60ded2b70794835c41578c5559131b7d37a3c9e57b0019dda09d57c6b3e00461.xz
208404 research/axis-a/current-emission.csv
53567 research/CLAIMS.md
41774 research/dashboard.json
24472 research/DASHBOARD.md
21377 research/receipts/xcii702-engine-refreeze-current-head.md
5663 research/sealed/frozen.json
```

All staged blobs are below 8,388,608 bytes (`TODO.md` was already 1.88 MB
before the 5-line note).

## 8. Changed files

Modified: `research/sealed/frozen.json`, `research/axis-a/current-emission.csv`,
`research/DASHBOARD.md`, `research/dashboard.json`, `research/CLAIMS.md`,
`TODO.md` (T11.112.5 prerequisite note only); new content-addressed blobs
`research/sealed/artifacts/sha256/60ded2b70794835c41578c5559131b7d37a3c9e57b0019dda09d57c6b3e00461.xz`
(1,764,476 B) and
`research/sealed/artifacts/sha256/9a07c3dba736a93f78ed9b7b0909831d4fcc11ae68568e0dd9043d93114ef3c5.xz`
(1,789,352 B), both mode 644; and this receipt. No other tracked file was
modified; no source, tests, coverage, ledger counts, proof tree or unrelated
frozen files were touched.

## 9. Honesty and limits

- This is a build + deterministic refreeze + identity refresh only. No
  HOL/kernel proof was run, no human proof was read, no coverage or synthesis
  claim is made, and T11.112.5 remains open for the fresh seed 6923 rerun and
  the substitution gap.
- The artifact store total (`total_store_bytes=45190680`) is above the tool's
  display `budget_bytes=20971520`, as it already was before this refreeze
  (additive store); this run added the two new blobs and did not delete old
  ones. Each committed blob is under 8 MiB.
- The debug-emitter sha checker initially read `1f8f9800…`/`fd4cb8d5…` before
  the capped debug build; the build reported `Finished … in 0.00s` and the
  resulting binaries hash to `51a2ffba…`/`c0d51b72…` (matching XCII.700). The
  30/30 regression was rerun and the census was run under
  `51a2ffba…`/`c0d51b72…`.
- `marginal_cost` counts may change when this receipt is committed; derived
  outputs are refreshed and committed separately after the receipt commit per
  the brief.
- No HF sync was attempted; pushes are to `gitea-ssh` and `bitbucket` only.

```console
$ sh tools/receipt_state.sh
base=679e584c6d2adf4eafde52746af5815fe412afe5 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```
