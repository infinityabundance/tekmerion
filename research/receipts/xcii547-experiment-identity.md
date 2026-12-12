# XCII.547 — T11.93.2/.3/.4/.5: experiment identity, commit-tree tools digest, freeze tags, signing blocker

Date: 2026-12-12
Repository: `/mnt/1tb_kingston/Tekmerion`
Branch: `staging` (not switched, not committed, not pushed)
Host: `linux`. `free -g` immediately before the runs:

```
               total        used        free      shared  buff/cache   available
Mem:             125          16          98           0          11         108
Swap:            125          25          99
```

**Result in one line.** Both held-out sweeps now carry a full `experiment_id` that
hashes emitter + `pass_close.rs` + revision + generator + population + seeds +
HOL-kernel/library digests + declared `TEKMERION_*` configuration + budgets; a
change in any leaf refuses and names it. `guard --attest` now digests `tools/`
from the **freeze commit's tree** (not the working tree) and refuses a dirty
`tools/` or `src/`, closing the XCII.535 gap. The four freeze tags are on
`origin`; no signing key exists, so the freeze commit stays unsigned.

---

## 1. Experiment identity

`research/experiments/experiment_identity.py` is the shared implementation.
The identity is a JSON object and `experiment_id` is the sha256 of its canonical
encoding (`sort_keys=True`, `separators=(",", ":")`, ASCII):

```
experiment_id = sha256(canonical JSON of {
  emitter_sha256, pass_close_sha256, git_revision,
  generator_sha256, population_manifest_sha256, seeds,
  kernel: {hol_entry: {path: sha256}, library_digests: {path: sha256}},
  configuration: {TEKMERION_NAME: value-or-null},
  budgets: {cap, timeout}
})
```

`kernel.hol_entry` covers `.bench/hol-light-stamp3/hol.sh` and
`.bench/hol-light-stamp3/hol_lib.cmxa`; `kernel.library_digests` covers the four
approved-library inputs the sealed capture names
(`x25_prelude_x86.{cmx,ml}`, `x25_defs.{cmx,ml}`). `configuration` is the exact
`TEKMERION_*` set from `src/tools/config.rs::ALL_ENV_VARS`; a test asserts the
two lists agree. `generator_sha256` is read from the **frozen revision's tree**
(`git show <rev>:…`), not the working file, so the identity is reproducible from
the freeze commit.

The two historical freeze files were migrated with `--migrate`, which preserves
the recorded emitter / `pass_close` / revision / seeds (a binary is not in git)
and re-derives the rest. Recorded identities:

| experiment | `experiment_id` |
|---|---|
| XCII.533 | `58b6ed37b53aea3d2b2bf76f7bb584fbc89c7b78937ca0ac6c332ebfe524867b` |
| XCII.534 | `dfd81ec94d643143af40a91991ac3684413c1cccb9005137a0f124176daf5ee6` |

These are now in `research/experiments/xcii53{3,4}/sweep-freeze.json` and in
**every** per-variant row of `variant-manifest.json` (150 rows for XCII.533, 50
for XCII.534), plus the manifest top level and its embedded `freeze` block.
`run_sweep.py`'s manifest writer stamps the same id into future rows.

```
$ python3 research/experiments/xcii533/freeze_run.py --stamp-manifest \
    research/experiments/xcii533/variant-manifest.json
stamped manifest: research/experiments/xcii533/variant-manifest.json experiment_id= 58b6ed37b53aea3d2b2bf76f7bb584fbc89c7b78937ca0ac6c332ebfe524867b rows= 150

$ python3 research/experiments/xcii534/freeze_run.py --stamp-manifest \
    research/experiments/xcii534/variant-manifest.json
stamped manifest: research/experiments/xcii534/variant-manifest.json experiment_id= dfd81ec94d643143af40a91991ac3684413c1cccb9005137a0f124176daf5ee6 rows= 50
```

The sweep answers were not touched: comparing each new manifest row against
`git show HEAD:<manifest>` and ignoring the added `experiment_id`:

```
$ python3 - <<'PY'   # compare old rows (git show HEAD:<manifest>) to new, ignoring experiment_id
research/experiments/xcii533/variant-manifest.json: row-diffs=0 rows=150 all-rows-carry-id=True
research/experiments/xcii534/variant-manifest.json: row-diffs=0 rows=50 all-rows-carry-id=True
```

The standard madd answer
`ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` is still
present in the XCII.533 manifest.

### Validation is total

`check_freeze` does not spot-check. It (a) recomputes `experiment_id` from the
recorded identity and refuses a mismatch, (b) refuses a scalar mirror that
drifts from the identity, and (c) walks every leaf of the identity and names
each changed key. A fresh freeze written from the live tree then checked:

```
$ python3 research/experiments/xcii533/freeze_run.py --write --file /tmp/x533-fresh.json
wrote freeze: {"experiment_id": "0a62799173285216fea362eda5321febb51cfa7b77567883ff0888456790943d"}
$ python3 research/experiments/xcii533/freeze_run.py --check --file /tmp/x533-fresh.json
freeze matches experiment_id=0a62799173285216fea362eda5321febb51cfa7b77567883ff0888456790943d

$ python3 research/experiments/xcii534/freeze_run.py --write --file /tmp/x534-fresh.json
wrote freeze: {"experiment_id": "b4f23cb68c3e187024ce82e585883b112b3b4ad63217e5f11bff480ab06e32b3"}
$ python3 research/experiments/xcii534/freeze_run.py --check --file /tmp/x534-fresh.json
freeze matches experiment_id=b4f23cb68c3e187024ce82e585883b112b3b4ad63217e5f11bff480ab06e32b3
```

The **historical** freeze files, checked against today's tree, refuse — the
emitter was rebuilt and HEAD advanced past the frozen revision. That is the
binding working, not a failure of the record:

```
$ python3 research/experiments/xcii533/freeze_run.py --check
freeze check FAILED: freeze mismatch: emitter_sha256 frozen='a81d2bd182abd917c851c2bebcc41247481359a42b6c2cc783979cc10c790812' live='f48b8877e4e942a621dff89c6c3bdc9421f2a5f417e28e626d3c1fbb9ab18027'; generator_sha256 frozen='2cee02a36b07cd53fad030fb9a6ff4cf803831b7ac4d5d09d47b53aab472fad2' live='d669fb60bf9428cf07acecfa1b0153c61da48a85c1a015dfed4ee27e91577d27'; git_revision frozen='12db16a8a9d46ac81c4b783871befe2e67310c11' live='4af98c19f504ffa32a0093d2d90381c7e533e13e'
rc=1
```

## 2. New refusal tests

`research/experiments/test_experiment_identity.py` runs the same suite for both
experiments; `xcii53{3,4}/test_freeze_refusal.py` re-export it and add the
end-to-end `run_sweep.py` missing-freeze refusal. Each dimension is changed in a
**self-consistent** copy (its `experiment_id` and mirrors are recomputed), so the
refusal is the live tuple differing, not a stale id.

```
$ python3 research/experiments/xcii533/test_freeze_refusal.py
test_written_freeze_records_an_experiment_id (test_experiment_identity.Xcii533Identity.test_written_freeze_records_an_experiment_id) ... ok

----------------------------------------------------------------------
Ran 12 tests in 0.255s

OK
$ python3 research/experiments/xcii534/test_freeze_refusal.py
test_written_freeze_records_an_experiment_id (test_experiment_identity.Xcii534Identity.test_written_freeze_records_an_experiment_id) ... ok

----------------------------------------------------------------------
Ran 12 tests in 0.247s

OK
```

The shared suite (both experiments plus the config-list check) is 21 tests:

```
$ python3 research/experiments/test_experiment_identity.py
test_declared_env_matches_config_rs (__main__.DeclaredConfiguration.test_declared_env_matches_config_rs) ... ok
test_a_changed_budget_is_refused (__main__.Xcii533Identity.test_a_changed_budget_is_refused) ... ok
test_a_changed_configuration_is_refused (__main__.Xcii533Identity.test_a_changed_configuration_is_refused) ... ok
test_a_changed_kernel_entry_is_refused (__main__.Xcii533Identity.test_a_changed_kernel_entry_is_refused) ... ok
test_a_changed_kernel_library_is_refused (__main__.Xcii533Identity.test_a_changed_kernel_library_is_refused) ... ok
test_a_changed_population_is_refused (__main__.Xcii533Identity.test_a_changed_population_is_refused) ... ok
test_a_changed_seed_is_refused (__main__.Xcii533Identity.test_a_changed_seed_is_refused) ... ok
test_a_matching_freeze_is_accepted (__main__.Xcii533Identity.test_a_matching_freeze_is_accepted) ... ok
test_a_missing_freeze_is_refused (__main__.Xcii533Identity.test_a_missing_freeze_is_refused) ... ok
test_an_experiment_id_that_does_not_hash_its_identity_is_refused (__main__.Xcii533Identity.test_an_experiment_id_that_does_not_hash_its_identity_is_refused) ... ok
test_written_freeze_records_an_experiment_id (__main__.Xcii533Identity.test_written_freeze_records_an_experiment_id) ... ok
test_a_changed_budget_is_refused (__main__.Xcii534Identity.test_a_changed_budget_is_refused) ... ok
test_a_changed_configuration_is_refused (__main__.Xcii534Identity.test_a_changed_configuration_is_refused) ... ok
test_a_changed_kernel_entry_is_refused (__main__.Xcii534Identity.test_a_changed_kernel_entry_is_refused) ... ok
test_a_changed_kernel_library_is_refused (__main__.Xcii534Identity.test_a_changed_kernel_library_is_refused) ... ok
test_a_changed_population_is_refused (__main__.Xcii534Identity.test_a_changed_population_is_refused) ... ok
test_a_changed_seed_is_refused (__main__.Xcii534Identity.test_a_changed_seed_is_refused) ... ok
test_a_matching_freeze_is_accepted (__main__.Xcii534Identity.test_a_matching_freeze_is_accepted) ... ok
test_a_missing_freeze_is_refused (__main__.Xcii534Identity.test_a_missing_freeze_is_refused) ... ok
test_an_experiment_id_that_does_not_hash_its_identity_is_refused (__main__.Xcii534Identity.test_an_experiment_id_that_does_not_hash_its_identity_is_refused) ... ok
test_written_freeze_records_an_experiment_id (__main__.Xcii534Identity.test_written_freeze_records_an_experiment_id) ... ok

----------------------------------------------------------------------
Ran 21 tests in 0.435s

OK
```

Each refusal is asserted to contain the changed key (`seeds.<name>`,
`population_manifest_sha256`, `kernel.hol_entry`,
`kernel.library_digests`, `configuration.<NAME>`, `budgets.cap` /
`budgets.timeout`) and one acceptance test asserts a matching freeze passes.

## 3. Commit-tree `tools/` digest (guard.rs)

`tools_tree_digest_at(repo, commit)` runs
`git ls-tree -r --full-tree <commit> -- tools` and hashes, sorted by path,
`path NUL blob-object-id NL` (non-blob entries as `path NUL kind:oid NL`). The
attestation schema is now **version 2** and records `source_commit` plus
`tools_tree_digest` instead of the working-tree `tools_digest`.
`attestation_from_repo` requires `tools/` **and** `src/` to be clean before it
writes; `verify_freeze_attestation` re-derives the digest at `source_commit` and
requires `source_commit == freeze_commit`. The in-jail path
(`check_attestation_pins`) is unchanged and still checks the sealed-manifest
digest and the emitter binary's own sha256 (no git).

Real-repo dirty refusal (the task forbids committing, so the tree is dirty here):

```
$ target/debug/guard --attest \
    --sealed-manifest research/sealed/population2/guard-manifest-xcii534.json \
    --freeze-tag freeze-sealed-population2-xcii534 \
    --population-manifest research/sealed/population2/harness-manifest-jail2.json \
    --attestation-out /tmp/xcii547-attestation.json \
    --emitter x86=target/debug/emit_x86
REFUSED: working tree is not clean under tools or src: M src/tools/guard.rs
rc=2
```

The positive path and the "commit tree, not working tree" property are covered by
a throw-away-repository test:

```
$ cargo test --offline --test tools_guard
...
test attestation_digests_the_freeze_commit_tree_and_refuses_a_dirty_tree ... ok
...
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
```

That test asserts an uncommitted `tools/` edit does **not** move the digest, a
committed `tools/` change does, and a dirty `tools/` **or** `src/` refuses to
write an attestation. It also round-trips the written v2 attestation through
`verify_freeze_attestation` against the commit tree and refuses a tampered
`tools_tree_digest`. The guard unit tests (attestation round-trip, pins) pass:

```
$ cargo test --offline --lib tools::guard
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 949 filtered out; finished in 0.00s
```

Commit-tree `tools/` digests of the four freeze commits, computed with the same
canonicalisation the Rust function implements:

```
$ python3 - <<'PY'   # git ls-tree -r --full-tree <tag>^{commit} -- tools, sha256(path NUL oid NL)
freeze-sealed-population2-v1 f7b0df282069c6c188238211d8b39a1ff54074ad tools_tree_digest=f2dcca627f734cd67beb7d8704db56fc29e13dc94c6e313c883ce20910ae8a8a entries=111
freeze-sealed-population2-v2 f59117ff5447360afb4364d095640008713ad641 tools_tree_digest=93cd36b7970533d56c0d25dbcc06008639c988a15529a3b0b4af3cf6896b4520 entries=111
freeze-sealed-population2-xcii534 88f4d745d63bf3d21ea28889c29237c160b8cdc1 tools_tree_digest=49a795398a496b36f67e82d0501f5d9877b6eafd691a01bb22370351b0600781 entries=113
freeze-sealed-population2-xcii546 916f340bdd0b322cd260c2998610251509614f29 tools_tree_digest=e7153c3c5d9e648e33200af28368fbcaf4b5f5bb124c0603fb1d09beefa4bb1e entries=115
```

**Migration note.** Version-1 attestations (the committed
`research/sealed/population2/freeze-attestation-jail2.json`, `version: 1`,
`tools_digest:`) no longer parse under the v2 schema. It is a historical record
of a working-tree digest and is left untouched (regenerating it is outside this
task's allowed writes); any new attestation must be written under v2.

## 4. Pushed freeze tags

```
$ git push origin freeze-sealed-population2-v1 freeze-sealed-population2-v2 \
    freeze-sealed-population2-xcii534 freeze-sealed-population2-xcii546
Total 0 (delta 0), reused 0 (delta 0), pack-reused 0 (from 0)
To https://github.com/infinityabundance/tekmerion.git
 * [new tag]         freeze-sealed-population2-v1 -> freeze-sealed-population2-v1
 * [new tag]         freeze-sealed-population2-v2 -> freeze-sealed-population2-v2
 * [new tag]         freeze-sealed-population2-xcii534 -> freeze-sealed-population2-xcii534
 * [new tag]         freeze-sealed-population2-xcii546 -> freeze-sealed-population2-xcii546

$ git --no-pager ls-remote --tags origin 'freeze-sealed-population2*'
f7b0df282069c6c188238211d8b39a1ff54074ad	refs/tags/freeze-sealed-population2-v1
f59117ff5447360afb4364d095640008713ad641	refs/tags/freeze-sealed-population2-v2
88f4d745d63bf3d21ea28889c29237c160b8cdc1	refs/tags/freeze-sealed-population2-xcii534
916f340bdd0b322cd260c2998610251509614f29	refs/tags/freeze-sealed-population2-xcii546
```

Each remote SHA equals the local `rev-parse`:
`f7b0df28…` (v1), `f59117ff…` (v2), `88f4d745…` (xcii534), `916f340b…` (xcii546).

## 5. Signing blocker

No signing key exists on this host, so the freeze commit remains **unsigned**.
Exact commands and output:

```
$ git config --get user.signingkey
exit=1
$ git config --get commit.gpgsign
exit=1
$ git config --get gpg.format
exit=1
$ gpg --list-secret-keys
exit=0
$ ls -l ~/.ssh/id_ed25519*
ls: cannot access '/home/one/.ssh/id_ed25519*': No such file or directory
exit=2
$ ls ~/.ssh
known_hosts
```

`user.signingkey`, `commit.gpgsign` and `gpg.format` are all empty; the GPG
secret-keyring is empty; there is no `~/.ssh/id_ed25519*` (only `known_hosts`).
The freeze commit carries no signature:

```
$ git cat-file -p 88f4d745d63bf3d21ea28889c29237c160b8cdc1 | grep -c '^gpgsig'
0
$ git --no-pager log --show-signature -1 freeze-sealed-population2-xcii534
commit 88f4d745d63bf3d21ea28889c29237c160b8cdc1
Author: infinityabundance <255699974+infinityabundance@users.noreply.github.com>
Date:   Sat Dec 12 08:17:44 2026 +0000

    T11.91.1: run a held-out mutation seed and record per-variant kernel verdicts
```

No signature line is printed by `--show-signature`. Creating a key and
re-signing/rewriting the tagged commits was **not** done: it would change the
commit SHAs and is not a decision this task may take.

## 6. Non-regression

```
$ cargo test --offline --lib arith
test result: ok. 342 passed; 0 failed; 0 ignored; 0 measured; 619 filtered out; finished in 0.20s

$ cargo clippy --offline --lib --test tools_guard -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.42s
```

The 100/150 sweep answers are unchanged (row-diffs 0, above); the madd answer
digest is unchanged. Cargo commands ran through
`tools/cap.sh --timeout 1200 8G`.

## 7. Changed files and git state

Modified:
`src/tools/guard.rs`, `tests/tools_guard.rs`,
`research/experiments/xcii533/{freeze_run.py,run_sweep.py,test_freeze_refusal.py,sweep-freeze.json,variant-manifest.json}`,
`research/experiments/xcii534/{freeze_run.py,run_sweep.py,sweep-freeze.json,variant-manifest.json}`.
New: `research/experiments/experiment_identity.py`,
`research/experiments/test_experiment_identity.py`,
`research/experiments/xcii534/test_freeze_refusal.py`.
The two `run_sweep.py` edits stamp `experiment_id` into the manifest top level
and each written row; without them a re-run would drop the row binding.

```
$ git --no-pager status --short
 M research/experiments/xcii533/freeze_run.py
 M research/experiments/xcii533/run_sweep.py
 M research/experiments/xcii533/sweep-freeze.json
 M research/experiments/xcii533/test_freeze_refusal.py
 M research/experiments/xcii533/variant-manifest.json
 M research/experiments/xcii534/freeze_run.py
 M research/experiments/xcii534/run_sweep.py
 M research/experiments/xcii534/sweep-freeze.json
 M research/experiments/xcii534/variant-manifest.json
 M src/tools/guard.rs
 M tests/tools_guard.rs
?? research/experiments/experiment_identity.py
?? research/experiments/test_experiment_identity.py
?? research/experiments/xcii534/test_freeze_refusal.py
?? research/receipts/xcii547-experiment-identity.md
```

The branch is not committed and not pushed; only the four tags were pushed.

## 8. Boundary

- The historical freeze files record the experiment **as it ran** (emitter,
  `pass_close`, revision, seeds). They therefore refuse against today's tree
  because the emitter was rebuilt and HEAD advanced. Re-freezing to today's tree
  would silently rebind historical answers to a different emitter; that was not
  done.
- `guard --attest` now requires clean `tools/` and `src/`. On this working tree
  it refuses (`M src/tools/guard.rs`) until the changes are committed, which
  this task forbids. The positive path is proven only in a throw-away clean
  repository by the integration test.
- No attestation was written against the real repository, so no v2 attestation
  is committed here; the v1 historical attestation is retained unmodified and
  does not parse under v2.
- No signing key exists, so nothing was signed.
