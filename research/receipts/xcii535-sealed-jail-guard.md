# XCII.535 — T11.91.3: the sealed jail carries the sealed guard

Date: 2026-12-12
Repository branch: `staging` (not switched, not committed, not pushed)
Repository: `/mnt/1tb_kingston/Tekmerion`
Host: `linux`; `free -g` before the runs: `available 103` GiB;
bubblewrap `0.13.1` at `/usr/bin/bwrap`.

**Result in one line.** The bubblewrap jail can now run the engine in
`sealed-eval` mode: a freeze attestation produced outside the jail is staged
read-only into `/repo/sealed/`, the emitter checks the sealed-manifest digest,
its own binary digest and the task membership, and skips the git/tag/cleanliness
checks that cannot run without `.git`. The 35-target population was rerun
through the jailed sealed path: **0 proved / 35 refused / 0 crashed**, with the
same stage distribution as the XCII.534 outside-jail run
(`close 1 / structure 21 / unknown 13`). `proved` means an answer was emitted,
not a checked theorem; **none was emitted**, and recognised is not constructed.

## 1. Design

`src/tools/guard.rs` gained a canonical freeze attestation
(`protocol = "tekmerion-freeze-attestation"`, `version = 1`). It records:

- `manifest_path` + `manifest_sha256` (the sealed guard manifest),
- `freeze_tag` + `freeze_commit`,
- `tools_digest` (deterministic `tools/` tree digest: sorted
  `relpath NUL sha256 NL`, symlinks as `relpath NUL link NUL target NL`),
- `population_manifest_path` + `population_manifest_sha256`,
- `emitters` (`arm`/`x86`, each `path` + `sha256`),
- `note`.

Two repository-side guard modes were added:

- `guard --attest --sealed-manifest M --freeze-tag T --population-manifest P
  --attestation-out A [--emitter arm=PATH] [--emitter x86=PATH]` verifies
  `git rev-parse T^{commit}` against the manifest's `freeze_commit` (and the
  manifest's `freeze_tag` against `T`), hashes the manifest, population
  manifest, `tools/` tree and emitters, and writes `A` canonically.
- `guard --verify-attestation A [--sealed-manifest M] [--population-manifest P]`
  recomputes every recorded value from the real repository and refuses on any
  mismatch.

`src/tools/emit.rs` now plumbs `--freeze-attestation PATH` (flag plumbing only).
With `--sealed-eval --sealed-manifest M --freeze-attestation A`, the emitter
checks (a) `sha256(M)` and task membership exactly as before, (b) its own
`current_exe()` digest against `A.emitters[arch].sha256`, and (c) the manifest's
tag/commit against the attestation; it invokes **no git**. Without an
attestation the default `sealed-eval` path is unchanged and still requires
`--freeze-tag` and a clean `tools/` tree equal to the freeze commit.

`tools/sealed_jail.sh` gained a sealed mode driven by
`TEKMERION_JAIL_SEALED_MANIFEST` and `TEKMERION_JAIL_FREEZE_ATTESTATION`: it
stages the manifest and attestation under `/repo/sealed/` (the stub is
read-only) and appends `--sealed-eval --sealed-manifest ...
--freeze-attestation ...` to the emitter argv. Setting exactly one variable is
a usage error. `tools/sealed_bench.py --jail` reads an optional
`sealed_guard` block from the harness manifest and passes those variables per
run. `tools/sealed_compiler.sh` also accepts
`TEKMERION_SEALED_FREEZE_ATTESTATION` for the non-jail dispatcher, without
changing the default vector.

## 2. Freeze identity

The population-2 freeze is `freeze-sealed-population2-xcii534`, a local,
unpushed tag.

```
$ git --no-pager rev-parse --verify 'freeze-sealed-population2-xcii534^{commit}'
88f4d745d63bf3d21ea28889c29237c160b8cdc1
```

The run manifest `research/sealed/population2/harness-manifest-jail2.json` is a
new file whose `tasks` list is byte-identical to
`harness-manifest.json`; the only added key is:

```json
"sealed_guard": {
  "manifest": "guard-manifest-xcii534.json",
  "freeze_tag": "freeze-sealed-population2-xcii534",
  "freeze_attestation": "freeze-attestation-jail2.json"
}
```

Verified: `tasks identical: True`, `added keys: ['sealed_guard']`.

## 3. Attestation written and verified outside the jail

```
$ target/release/guard --attest \
    --sealed-manifest research/sealed/population2/guard-manifest-xcii534.json \
    --freeze-tag freeze-sealed-population2-xcii534 \
    --population-manifest research/sealed/population2/harness-manifest-jail2.json \
    --attestation-out research/sealed/population2/freeze-attestation-jail2.json \
    --emitter arm=target/release/emit --emitter x86=target/release/emit_x86
ATTESTATION_WROTE path=research/sealed/population2/freeze-attestation-jail2.json manifest_sha256=3fd63cdbdfe9feb2f7f2ec1b355a5f092e446d19faad7d378425edf020d45728 freeze_tag=freeze-sealed-population2-xcii534 freeze_commit=88f4d745d63bf3d21ea28889c29237c160b8cdc1 tools_digest=ce77966dcff8f6b50acbc74d0dfdfe7ed7a2addb4d4e37874aa05e5682f2b7bf emitters=arm,x86
attest_rc=0

$ target/release/guard --verify-attestation research/sealed/population2/freeze-attestation-jail2.json
ATTESTATION_VERIFIED path=research/sealed/population2/freeze-attestation-jail2.json freeze_tag=freeze-sealed-population2-xcii534 tools_digest=ce77966dcff8f6b50acbc74d0dfdfe7ed7a2addb4d4e37874aa05e5682f2b7bf emitters=arm,x86
verify_rc=0
```

The attestation is the canonical compact JSON
(`e761bd02e1308bce2f6b02732c1df3456a23d3e93c40af8f241619c6f9628aaf`).

Honesty note on `tools_digest`: it is the digest of the **working tree** at
attestation time. The task forbids committing, so the working tree includes the
harness edits made here and therefore differs from the freeze commit's `tools/`
tree. The attestation binds the exact harness and emitter bytes that ran; the
default sealed-eval path refuses that dirtiness, which is the required
non-regression (below).

## 4. Default path still refuses dirty trees and wrong tags

```
$ target/release/guard --sealed-eval \
    --sealed-manifest research/sealed/population2/guard-manifest-xcii534.json \
    --freeze-tag freeze-sealed-population2-xcii534
warning: freeze manifest has no freeze_closure; the legacy scope (tools/) does not bind the Rust producer in src/tools, src/bin or target/release. See research/receipts/ix59-freeze-closure.md.
REFUSED: working tree has changes to tracked files under tools/: M tools/sealed_bench.py
default_rc=2

$ target/release/guard --sealed-eval \
    --sealed-manifest research/sealed/population2/guard-manifest-xcii534.json \
    --freeze-tag freeze-sealed-population2-v2
REFUSED: manifest freeze_tag "freeze-sealed-population2-xcii534" does not match --freeze-tag "freeze-sealed-population2-v2"
tag_mismatch_rc=2
```

## 5. Unit tests

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --lib tools::guard::tests
running 12 tests
test tools::guard::tests::a_manifest_tag_that_disagrees_with_the_attestation_is_refused ... ok
test tools::guard::tests::a_mismatched_manifest_digest_is_refused ... ok
test tools::guard::tests::a_mismatched_emitter_digest_is_refused ... ok
test tools::guard::tests::an_emitter_arch_absent_from_the_attestation_is_refused ... ok
test tools::guard::tests::develop_mode_still_refuses_held_out_markers ... ok
test tools::guard::tests::a_listed_proof_path_is_never_readable ... ok
test tools::guard::tests::an_attestation_with_unknown_keys_is_refused ... ok
test tools::guard::tests::the_old_grammar_remains_a_subset ... ok
test tools::guard::tests::malformed_ids_are_refused ... ok
test tools::guard::tests::an_attestation_round_trips_through_the_parser ... ok
test tools::guard::tests::a_valid_shape_is_still_not_authority ... ok
test tools::guard::tests::the_population_ids_parse_under_the_extended_grammar ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 925 filtered out; finished in 0.00s
```

## 6. Jail selftest (negative control)

`tools/sealed_jail_selftest.sh` now has section A (proof-tree denial, unchanged)
and section B (sealed guard). Verbatim tail:

```
$ tools/cap.sh --timeout 900 8G -- bash tools/sealed_jail_selftest.sh
...
SELFTEST_RESULT denied=all object=readable rc=0
ATTESTATION_WROTE path=/tmp/sealed-jail-selftest.u2WRs5/freeze-attestation.json manifest_sha256=3fd63cdbdfe9feb2f7f2ec1b355a5f092e446d19faad7d378425edf020d45728 ...
SEALED_GUARD ok listed-object accepted stage=construction rc=1
REFUSED by structure: "arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT" (amontsqr) is admitted by the operation registry but its postcondition has no ARM constructor: unrecognised postcondition equality shape
SEALED_GUARD ok unlisted-task refused rc=1
refused: held-out task id "arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT" is not in the sealed manifest
SEALED_GUARD ok tampered-manifest refused rc=1
refused: sealed manifest digest 3fd63cdbdfe9feb2f7f2ec1b355a5f092e446d19faad7d378425edf020d45728 does not match the freeze attestation (0000000000000000000000000000000000000000000000000000000000000000)
SEALED_GUARD ok tampered-emitter refused rc=1
refused: emitter digest 5ad96247a9f3bd4eb4f0b9180cd4de62d9f1f0b24764f240205dcea3d1010b0b does not match the freeze attestation (0000000000000000000000000000000000000000000000000000000000000000)
SELFTEST_RESULT denied=all object=readable sealed_guard=list+unlisted+manifest+emitter rc=0
selftest_rc=0
```

The listed ARM target reaches construction and then refuses **structurally**
(the guard allowed it). The proof-tree paths are still absent/denied inside the
jail; the deny set is unchanged.

## 7. The 35-target jailed sealed run

```
$ tools/cap.sh --timeout 1800 8G -- python3 tools/sealed_bench.py \
    --manifest research/sealed/population2/harness-manifest-jail2.json \
    --jail --out research/axis-a/sealed-results-population2-jail2.csv \
    --workdir /tmp/t11913-bench --cap 8G --timeout 900
SEALED_GUARD manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/population2/guard-manifest-xcii534.json attestation=/mnt/1tb_kingston/Tekmerion/research/sealed/population2/freeze-attestation-jail2.json
SEALED_SUMMARY synthetic=false tasks=35
SEALED_CATEGORY synthetic=false status=valid expected=proved observed=refused count=35
SEALED_OBSERVED synthetic=false status=valid proved=0 refused=35 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_binary proved=0 refused=0 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_spec proved=0 refused=0 crashed=0
SEALED_CORRECT synthetic=false status=valid correct=0 incorrect=35
SEALED_CORRECT synthetic=false status=invalid_binary correct=0 incorrect=0
SEALED_CORRECT synthetic=false status=invalid_spec correct=0 incorrect=0
SEALED_CSV research/axis-a/sealed-results-population2-jail2.csv
cap.sh: group=3954414 rc=0 sampled_group_peak_rss_kb=170216 max_process_vmhwm_kb=25592
bench_rc=0
```

CSV: 35 rows plus header. **0 emitted (recognised ≠ constructed).**

## 8. Census (through the same jailed sealed path)

The census compiler is `tools/sealed_jail.sh` itself; the census's own
`cap.sh 8G` wrapper is the outer cap, and the two jail variables are exported
so each engine call runs in the jail with the attestation.

```
$ TEKMERION_JAIL_SEALED_MANIFEST=…/guard-manifest-xcii534.json \
  TEKMERION_JAIL_FREEZE_ATTESTATION=…/freeze-attestation-jail2.json \
  tools/cap.sh --timeout 1800 8G -- python3 tools/sealed_refusal_census.py \
    --manifest research/sealed/population2/harness-manifest-jail2.json \
    --compiler tools/sealed_jail.sh \
    --out-json research/sealed/population2/sealed-refusals-jail2.json \
    --out-md research/sealed/population2/sealed-refusals-jail2.md --cap 8G
CENSUS_STAGE stage=emit count=0
CENSUS_STAGE stage=close count=1
CENSUS_STAGE stage=structure count=21
CENSUS_STAGE stage=parse count=0
CENSUS_STAGE stage=registry count=0
CENSUS_STAGE stage=unknown count=13
CENSUS_WROTE json=research/sealed/population2/sealed-refusals-jail2.json md=research/sealed/population2/sealed-refusals-jail2.md tasks=35
cap.sh: group=3957729 rc=0 sampled_group_peak_rss_kb=52756 max_process_vmhwm_kb=24304
census_rc=0
```

Stage distribution:

| stage | XCII.534 (outside jail) | XCII.535 (jail + guard) |
| --- | ---: | ---: |
| emit | 0 | 0 |
| close | 1 | 1 |
| structure | 21 | 21 |
| parse | 0 | 0 |
| registry | 0 | 0 |
| unknown | 13 | 13 |
| total | 35 | 35 |

The distribution is unchanged: the jail + guard admits the listed targets and
does not alter the construction outcome. Every row is a controlled refusal
(exit 1) with an empty answer.

## 9. Non-regression

Standard x86 `madd`:

```
$ tools/cap.sh --timeout 900 8G -- ./target/release/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --query .bench/xcii339/x86madd/query.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --mode answer --out /tmp/t11913-madd.answer
wrote /tmp/t11913-madd.answer mode=answer task=x86.bignum_madd.BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
madd_rc=0
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  /tmp/t11913-madd.answer
169177 /tmp/t11913-madd.answer
```

100-variant sweep against `.bench/xcii521/sweep.json`:

```
$ tools/cap.sh --timeout 1200 8G -- python3 .bench/xcii503/sweep.py \
    /mnt/1tb_kingston/Tekmerion/target/release/emit_x86 /tmp/t11913-sweep.json
cap.sh: group=3961158 rc=0 sampled_group_peak_rss_kb=30924 max_process_vmhwm_kb=22208
sweep_rc=0

$ python3 -c '… compare /tmp/t11913-sweep.json with .bench/xcii521/sweep.json …'
variants: 100
DIFFS: 0
rc_nonzero: 0
```

Library tests and clippy:

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --lib
test result: ok. 937 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.31s
libtest_rc=0

$ tools/cap.sh --timeout 1200 8G -- cargo clippy --offline --all-targets -- -D warnings
Checking tekmerion v0.5.1 (/mnt/1tb_kingston/Tekmerion)
Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.42s
clippy_rc=0
```

## 10. Artefact digests

```
e761bd02e1308bce2f6b02732c1df3456a23d3e93c40af8f241619c6f9628aaf  research/sealed/population2/freeze-attestation-jail2.json
cb9b74845e2eacad0ce2b645a4b06d79125e689837276dc05c9a4398f6a87bb0  research/sealed/population2/harness-manifest-jail2.json
e433ff8f5eb344a0bdd3cd0e92b3185eed470c77714481619416966021e6b8eb  research/axis-a/sealed-results-population2-jail2.csv
e6250d0c9ef6e49a56acba010afef27102ff6b079a28f1eeb995d26e54a6f5ac  research/sealed/population2/sealed-refusals-jail2.json
0438e11944a6f74138bd8643105100a8b7484391d988030842c127e14a050dbe  research/sealed/population2/sealed-refusals-jail2.md
3fd63cdbdfe9feb2f7f2ec1b355a5f092e446d19faad7d378425edf020d45728  research/sealed/population2/guard-manifest-xcii534.json
```

Emitter digests recorded in the attestation:

```
arm  target/release/emit      5ad96247a9f3bd4eb4f0b9180cd4de62d9f1f0b24764f240205dcea3d1010b0b
x86  target/release/emit_x86  bfe5ccb8fbcdcc49e6cf9ae3b0944b458514627bd5f22a9067d62e5d4e80dc35
```

## 11. Changed files and git state

Changed:

- `src/tools/guard.rs` — attestation type/parser, repository verify/write,
  in-jail checks, `--attest` / `--verify-attestation`, flag plumbing, tests.
- `src/tools/emit.rs` — `--freeze-attestation` plumbing and arch-aware policy
  construction only.
- `tools/sealed_jail.sh` — sealed staging mode.
- `tools/sealed_bench.py` — `sealed_guard` declaration and per-run env.
- `tools/sealed_compiler.sh` — opt-in attestation flag plumbing.
- `tools/sealed_jail_selftest.sh` — listed/unlisted/tampered controls.

New:

- `research/sealed/population2/harness-manifest-jail2.json`
- `research/sealed/population2/freeze-attestation-jail2.json`
- `research/sealed/population2/sealed-refusals-jail2.json`
- `research/sealed/population2/sealed-refusals-jail2.md`
- `research/axis-a/sealed-results-population2-jail2.csv`
- `research/receipts/xcii535-sealed-jail-guard.md` (this file)

No `TODO.md`, `Cargo.*`, frozen pilot manifest/query/target, `proofs/**`,
`.bench/s2n-bignum/**/proofs/**` or `.bench/ml_files/**` was written. Nothing
was committed or pushed; the branch stayed `staging`.

```
$ git --no-optional-locks status --short
 M src/tools/emit.rs
 M src/tools/guard.rs
 M tools/sealed_bench.py
 M tools/sealed_compiler.sh
 M tools/sealed_jail.sh
 M tools/sealed_jail_selftest.sh
?? research/axis-a/sealed-results-population2-jail2.csv
?? research/sealed/population2/freeze-attestation-jail2.json
?? research/sealed/population2/harness-manifest-jail2.json
?? research/sealed/population2/sealed-refusals-jail2.json
?? research/sealed/population2/sealed-refusals-jail2.md
```

(The receipt is the twelfth path once written.)

## 12. Boundary

- The attestation proves *what ran*, not that the frozen engine is
  mathematically sound. `proved` still means "an answer was emitted"; none was.
- The `tools_digest` is the working tree, not the freeze commit's `tools/` tree,
  because the task forbids committing. The default sealed-eval path refuses that
  working tree, and that refusal was demonstrated. The attestation's
  manifest/emitter/population digests are checked again by
  `--verify-attestation` and, inside the jail, by the emitter.
- The freeze tag is local and unpushed. The inside-jail check deliberately
  does not consult git; it checks the attestation's tag/commit against the
  manifest's recorded values.
- The proof-tree deny set is unchanged and remains selftested.
