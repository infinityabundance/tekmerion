# T11.94.12 / T11.94.11 / T11.94.10 — reproducible build, `src/` tree binding, real-repo attestation, reconstructed markers

**Date:** 2026-12-12
**Branch:** `staging` (no branch switch, no commit, no push)
**Receipt:** `research/receipts/xcii550-reproducible-build.md`
**Scope:** make the emitter build byte-reproducible; bind the **git tree hash of
`src/`** (not just `emit.rs`) into the experiment identity and freeze files;
exercise the attestation positive path on the real repository; mark the
reconstructed phase‑1 identity components.

Every number below is copied from a command output or file in this repository.
The command that produces each is named.

---

## 1. Resource check (before the builds)

`free -g` immediately before the reproducible build:

```
              total        used        free      shared  buff/cache   available
Mem:             125          24          98           0           3         101
Swap:            125          26          98
```

`df -h /mnt/1tb_kingston/Tekmerion` → `59G` available. Available RAM
(101 GiB) is ≥ 24 GiB and disk free is ≥ 5 GB. Each build ran under
`tools/cap.sh --timeout 1800 8G`, one build at a time, `-j` default, `--locked
--offline`.

---

## 2. Reproducible build (`tools/repro_build.sh`)

The same source had produced different emitter binaries (`a81d2bd1…` vs
`143b2799…`) because an ordinary incremental Cargo build is not
byte-reproducible (`research/receipts/xcii545-seed5334.md`, addendum). The new
script removes the drift and proves it:

* `CARGO_INCREMENTAL=0`
* `RUSTFLAGS=--remap-path-prefix=/mnt/1tb_kingston/Tekmerion=/tekmerion`
* `cargo build --locked --offline --profile release --bin emit --bin emit_x86`
* `[profile.dev] codegen-units = 1` and `[profile.release] codegen-units = 1`
  (added to `Cargo.toml`)
* two separate `CARGO_TARGET_DIR`s (`<repo>/.bench/repro-build/{a,b}`), built
  one after the other, then `cmp` on each binary.

Command:

```
tools/repro_build.sh
```

Verbatim result (from `.bench/repro-build.log`):

```
=== build 0 -> /mnt/1tb_kingston/Tekmerion/.bench/repro-build/a ===
    Finished `release` profile [optimized] target(s) in 1m 07s
cap.sh: group=1833645 rc=0 sampled_group_peak_rss_kb=2022736 max_process_vmhwm_kb=2050988
=== build 1 -> /mnt/1tb_kingston/Tekmerion/.bench/repro-build/b ===
    Finished `release` profile [optimized] target(s) in 1m 06s
cap.sh: group=1839502 rc=0 sampled_group_peak_rss_kb=2032340 max_process_vmhwm_kb=2058520
--- emit ---
  build_a sha256=4ff980f45cd75290d5e25a4b0d9a3f6c9ff48dc553b1d0266683deba2ee311e5 bytes=5757968 path=/mnt/1tb_kingston/Tekmerion/.bench/repro-build/a/release/emit
  build_b sha256=4ff980f45cd75290d5e25a4b0d9a3f6c9ff48dc553b1d0266683deba2ee311e5 bytes=5757968 path=/mnt/1tb_kingston/Tekmerion/.bench/repro-build/b/release/emit
  REPRODUCIBLE sha256=4ff980f45cd75290d5e25a4b0d9a3f6c9ff48dc553b1d0266683deba2ee311e5 bytes=5757968
--- emit_x86 ---
  build_a sha256=a35d301a1bfa18c774fda662e738bdce5d5f8962bea0597d9523b767313a4f47 bytes=5798520 path=/mnt/1tb_kingston/Tekmerion/.bench/repro-build/a/release/emit_x86
  build_b sha256=a35d301a1bfa18c774fda662e738bdce5d5f8962bea0597d9523b767313a4f47 bytes=5798520 path=/mnt/1tb_kingston/Tekmerion/.bench/repro-build/b/release/emit_x86
  REPRODUCIBLE sha256=a35d301a1bfa18c774fda662e738bdce5d5f8962bea0597d9523b767313a4f47 bytes=5798520
repro_build: RESULT REPRODUCIBLE (all emitters byte-identical)
```

| binary | sha256 (both builds) | bytes |
|---|---|---:|
| `emit` | `4ff980f45cd75290d5e25a4b0d9a3f6c9ff48dc553b1d0266683deba2ee311e5` | 5,757,968 |
| `emit_x86` | `a35d301a1bfa18c774fda662e738bdce5d5f8962bea0597d9523b767313a4f47` | 5,798,520 |

Both binaries are byte-identical across the two target directories. If they had
not been, the script prints the lengths and the first differing bytes (`cmp`,
then a `cmp -l … | head` sample) and exits non-zero; it never claims
reproducibility it did not observe.

---

## 3. Non-regression: standard madd

The reproduced `emit_x86` emitted the audited standard answer:

```
tools/cap.sh --timeout 600 8G -- \
  .bench/repro-build/a/release/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .bench/repro-check/madd.answer
```

```
wrote .bench/repro-check/madd.answer mode=answer task=x86.bignum_madd.BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
cap.sh: group=1845148 rc=0 sampled_group_peak_rss_kb=30920 max_process_vmhwm_kb=37064

ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/repro-check/madd.answer
bytes=169177
```

`ac6c4c0e…`, 169,177 B — unchanged.

---

## 4. Identity binds the `src/` tree (`experiment_identity.py`)

The identity tuple gained two fields:

* `src_tree_sha256 = git rev-parse <git_revision>:src` — the git **tree**
  object id of the whole `src/` directory, not one file. It is read from the
  commit tree, so an uncommitted edit cannot move it.
* `src_clean` — whether the working tree's `src/` matches the committed tree
  when the identity is built.

`freeze_record` mirrors both at the top level, and every `check_freeze` now
calls `identity_lib.require_clean_src(repo)` before comparing, so a dirty
`src/` refuses with the first offending path named. `bind_src(identity, repo)`
upgrades a pre-binding historical identity from its own `git_revision`.

### Frozen tree hashes (derived, then cross-checked with `git rev-parse`)

| freeze | revision | `src_tree_sha256` | `git rev-parse <rev>:src` |
|---|---|---|---|
| HEAD (live) | `adc1fbe14f750f18e08393d106f93434d965a2a9` | — | `360174ced8c043f3b9fe51be8ea304a31ba1b589` |
| `xcii533` (both phases) | `12db16a8a9d46ac81c4b783871befe2e67310c11` | `dde1b307334e5f814a1bf763c1f3402d19824b3e` | `dde1b307334e5f814a1bf763c1f3402d19824b3e` |
| `xcii534` | `4d8de54a8ddd7436f72d3cce2c1682aee0695adc` | `dde1b307334e5f814a1bf763c1f3402d19824b3e` | `dde1b307334e5f814a1bf763c1f3402d19824b3e` |
| `xcii548` (copy, see §7) | `1ce08bc49c9fc2d8345cf08f3272b058809da6ce` | `360174ced8c043f3b9fe51be8ea304a31ba1b589` | `360174ced8c043f3b9fe51be8ea304a31ba1b589` |

Rewritten freeze `experiment_id`s (identity hash now includes the two fields):

| freeze | `experiment_id` |
|---|---|
| `xcii533` phase 1 | `554fd911a12cadcb2e4e9aa5ae26d2e6ed0cdec9377d885d0572fe6706841c62` |
| `xcii533` phase 2 | `b9b4fb15f7e375bcd13882e7cdb76679bbafdb1d474c7d2153291dadcc3fc20f` |
| `xcii534` | `2bfa20607716d876d24f6e2c0031d3c63b130dcfb4b2ced268a039957cf11a84` |
| `xcii548` (copy) | `ec2dcdd937d28debe703eb4c050756094a3fbc063388e105830255a2918a8ccf` |

Sample of the stored fields (`xcii534`):

```
rev= 4d8de54a8ddd7436f72d3cce2c1682aee0695adc src_tree= dde1b307334e5f814a1bf763c1f3402d19824b3e src_clean= True
mirror src_tree= dde1b307334e5f814a1bf763c1f3402d19824b3e mirror src_clean= True
```

### Validation (`--check`) and tests

`check_freeze` compares every leaf, so a changed `src_tree_sha256` or
`src_clean` refuses and names the key; a dirty `src/` refuses outright. New and
updated tests (all green):

```
Ran 27 tests in 0.455s   OK      # research.experiments.test_experiment_identity
Ran 24 tests in 0.269s   OK      # xcii533/test_freeze_refusal.py
Ran 14 tests in 0.230s   OK      # xcii534/test_freeze_refusal.py
```

New tests include `SrcBinding.test_live_identity_binds_the_head_src_tree`
(asserts the live identity equals `git rev-parse HEAD:src`),
`SrcBinding.test_a_dirty_src_is_refused` (a **temporary** git repo, so the real
`src/` is never written), and, per sweep,
`test_a_changed_src_tree_is_refused` / `test_a_changed_src_clean_flag_is_refused`.

`xcii534 --check` now names the `src/` binding in its historical diff (the
frozen revision is not the live HEAD, as before):

```
freeze check FAILED: freeze mismatch: emitter_sha256 …; git_revision frozen='4d8de54a…' live='adc1fbe1…'; src_tree_sha256 frozen='dde1b307…' live='360174ce…'
```

---

## 5. Real-repository attestation positive path

`tools/repro_build.sh` leaves the tree dirty (`tools/repro_build.sh` is a new
untracked file), and `guard --attest` refuses a dirty `tools/`/`src/`:

```
$ ./target/release/guard --attest … --attestation-out /tmp/should-not-write.json …
REFUSED: working tree is not clean under tools or src: ?? tools/repro_build.sh
MAIN_ATTEST_RC=2
```

So the positive path was exercised in a **real git worktree** of the current
commit — not a hand-built temp dir:

```
git worktree add --detach .bench/attest-wt HEAD     # HEAD adc1fbe
cp .bench/repro-build/a/release/emit{,_x86} .bench/attest-wt/target/release/
```

`guard` was rebuilt from the current source (`cargo build --release --bin
guard`, under `tools/cap.sh`), then run with cwd = the worktree:

```
$ /mnt/1tb_kingston/Tekmerion/target/release/guard --attest \
    --sealed-manifest research/sealed/population2/guard-manifest-xcii546.json \
    --freeze-tag freeze-sealed-population2-xcii546 \
    --population-manifest research/sealed/population2/harness-manifest-jail2.json \
    --attestation-out attestation.json \
    --emitter arm=target/release/emit \
    --emitter x86=target/release/emit_x86
ATTESTATION_WROTE path=attestation.json manifest_sha256=f405bad34abf2d7575bc12f13a6a3a08f8f3eeddc4b711e9c35d8f53a879db51 freeze_tag=freeze-sealed-population2-xcii546 freeze_commit=916f340bdd0b322cd260c2998610251509614f29 source_commit=916f340bdd0b322cd260c2998610251509614f29 tools_tree_digest=e7153c3c5d9e648e33200af28368fbcaf4b5f5bb124c0603fb1d09beefa4bb1e emitters=arm,x86
ATTEST_RC=0

$ … guard --verify-attestation attestation.json
ATTESTATION_VERIFIED path=attestation.json freeze_tag=freeze-sealed-population2-xcii546 source_commit=916f340bdd0b322cd260c2998610251509614f29 tools_tree_digest=e7153c3c5d9e648e33200af28368fbcaf4b5f5bb124c0603fb1d09beefa4bb1e emitters=arm,x86
VERIFY_RC=0
```

The attestation bound the **reproducible** emitter digests
(`arm=4ff980f4…`, `x86=a35d301a…`), the populated sealed manifest
`f405bad3…`, and `tools/`-tree digest `e7153c3c…` at the freeze commit
`916f340`. The worktree was removed afterwards (`git worktree remove --force`
+ `git worktree prune`); a copy of the attestation is at
`.bench/repro-check/freeze-attestation-xcii546.json` (git-ignored).

---

## 6. Reconstructed phase‑1 identity components (`xcii533/phases.json`)

Phase 1 predates the freeze. Its `emitter_sha256` and `pass_close_sha256` were
captured contemporaneously (they differ from phase 2); **every other component
was inherited from phase 2 and is reconstructed**. `phases.json` now carries a
`reconstructed` map on phase 1 (a sibling of `identity`, so the identity tuple
and its hash are unchanged by the marker):

```
"reconstructed": {
  "git_revision": true,
  "src_tree_sha256": true,
  "src_clean": true,
  "generator_sha256": true,
  "population_manifest_sha256": true,
  "seeds": true,
  "kernel": true,
  "configuration": true,
  "budgets": true
}
```

Not marked reconstructed (contemporaneously captured): `emitter_sha256`,
`pass_close_sha256`. `write_blended` copies the marker into the freeze record;
`_validate_phases` refuses a marker naming an unknown component or a non-`true`
value. `test_phase1_marks_reconstructed_components` asserts that the marked set
is exactly `identity − overrides`.

---

## 7. Active XCII.548 sweep — the live freeze was deliberately not rewritten

A seed‑5335 sweep was **already running** when this task began
(`python3 research/experiments/xcii548/run_sweep.py --deadline-epoch 1797109155
--timebox 150min`, PID 1477676). It re-reads
`research/experiments/xcii548/sweep-freeze.json` on **every** manifest write and
re-validates it with the *already-imported* (pre-change) code at the end of the
run. Rewriting that file mid-run would make the run's final check fail
(“FREEZE CHANGED DURING RUN”) for a reason unrelated to the experiment.

The file was briefly rewritten during this task and then **restored to its
committed content** (`git checkout -- research/experiments/xcii548/sweep-freeze.json`);
the sweep's manifest then self-healed to the frozen id:

```
manifest experiment_id: 03ce66dc32bc6921e68e44591a9c9022c03ebba3f40b8fb5a9cf69a0063166a1
freeze identity has src_tree: False
```

The XCII.548 **script** is updated (`build_identity` binds `src/`, `--migrate`
added, `check_freeze` refuses a dirty `src/`). A migration of a **copy** proves
the binding without touching the live file:

```
$ python3 research/experiments/xcii548/freeze_run.py \
    --migrate research/experiments/xcii548/sweep-freeze.json \
    --file .bench/repro-check/x548-freeze-src-bound.json
migrated freeze: {"experiment_id": "ec2dcdd937d28debe703eb4c050756094a3fbc063388e105830255a2918a8ccf"}
# copy: rev=1ce08bc… src_tree=360174ce… src_clean=True  (mirror matches)
# live: experiment_id still 03ce66dc…  (untouched)
```

**Follow-up (after the sweep exits):**

```
python3 research/experiments/xcii548/freeze_run.py \
  --migrate research/experiments/xcii548/sweep-freeze.json
```

This is the one freeze file that does not yet carry the on-disk binding, and the
reason is a live run, not an omission in the identity or the script.

> Separately observed (not caused by this task): the sweep started at
> ~18:30 with HEAD = `1ce08bc` (its frozen revision), but `adc1fbe` was
> committed at 20:06 while it ran. Its own final `check_freeze` compares the
> frozen `git_revision` against live HEAD, so it may report a revision change
> for that independent reason. Restoring the freeze removed this task's edits,
> but could not undo a commit made by another process.

> Note: `research/experiments/xcii548/variant-manifest.json` is shown modified
> in `git status` below **because the live sweep is writing it after every
> variant**. That change is the sweep's progress, not this task's.

---

## 8. Repository state (not committed, not pushed)

```
$ git status --short
 M Cargo.toml
 M research/experiments/experiment_identity.py
 M research/experiments/test_experiment_identity.py
 M research/experiments/xcii533/freeze_run.py
 M research/experiments/xcii533/phases.json
 M research/experiments/xcii533/sweep-freeze.json
 M research/experiments/xcii533/test_freeze_refusal.py
 M research/experiments/xcii533/variant-manifest.json
 M research/experiments/xcii534/freeze_run.py
 M research/experiments/xcii534/sweep-freeze.json
 M research/experiments/xcii548/freeze_run.py
 M research/experiments/xcii548/variant-manifest.json      # live sweep, see §7
?? research/receipts/xcii550-reproducible-build.md
?? tools/repro_build.sh
```

`xcii533/variant-manifest.json` was re-stamped so its 150 rows carry the new
per-phase `experiment_id`s (the blended record's ids moved when the identity
gained the `src/` binding). The Rust guard unit tests still pass:

```
running 12 tests ... test result: ok. 12 passed; 0 failed; … (guard::tests)
```

No `src/**`, `TODO.md`, dependency, `.bench/s2n-bignum/**/proofs/**`,
`.bench/ml_files/**` or `proofs/**` file was changed. No commit, no push, no
branch switch.
