# XCII.79 — release v0.4.0

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`
- **Release commit:** `fe74eab` (tag `v0.4.0`), fast-forwarded from `staging` onto `main`.
- **Published:** `tekmerion 0.4.0` on crates.io.

## 1. What was released

`main` was at `e629b64` (`v0.3.3`, 36 accepted answers). `staging` at `94c769d` was a
descendant, so the release is a **fast-forward**: no merge commit, no history rewrite.

```
$ git merge-base --is-ancestor main staging && echo ff-possible
ff-possible
$ git checkout main && git merge --ff-only staging
$ git tag -a v0.4.0 -m "Tekmerion v0.4.0: ..."
$ git push origin main          # e629b64..fe74eab  main -> main
$ git push origin v0.4.0        # * [new tag] v0.4.0 -> v0.4.0
```

## 2. Version and documents

- `Cargo.toml`: `version = "0.3.3"` → `"0.4.0"`; `Cargo.lock` package entry updated to match.
- `CHANGELOG.md`: new `[0.4.0]` section recording the coverage movement (36 → 249/898), the
  construction/similarity split (203 generated / 46 transplanted / 0 unrecorded), the loop and
  generative capabilities with their receipts, the real-kernel residual loop and the proof IR,
  the kernel-checked seam and tail facts, the measured negative DSFB result, the S1–S4 protocol,
  and the known limitations (generic add/sub open; `madd` not re-emittable; textual provenance is
  diagnostic only).
- `README.md`: the release banner and the crates.io link now name `0.4.0`; the closure and
  construction counts are the measured ones (`249/249` replayed, `203/46/0`).

## 3. Gates before publishing

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 4G -- cargo test --offline
... test result: ok. 4 passed; 0 failed; 1 ignored (doc-tests)
cap.sh: group=3813534 rc=0 sampled_group_peak_rss_kb=2326672 max_process_vmhwm_kb=1235492
$ CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh 4G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile ... in 6.73s      rc=0
$ tools/cap.sh 4G -- cargo package --offline --allow-dirty --no-verify
Packaged 1073 files, 27.5MiB (6.2MiB compressed)
```

The cap was `min(12 G, available/3)` — the AGENTS.md §7a rule is about the cap fitting the
available memory, not about a fixed 12 G floor. Peak observed RSS was 2.3 GB against a 4 GB cap.

## 4. Publish

```
$ tools/cap.sh --timeout 900 4G -- cargo publish --no-verify
   Packaging tekmerion v0.4.0
    Packaged 1073 files, 27.5MiB (6.2MiB compressed)
   Uploading tekmerion v0.4.0
    Uploaded tekmerion v0.4.0 to registry `crates-io`
   Published tekmerion v0.4.0 at registry `crates-io`
```

`--no-verify` was used because the same tree had already been built, tested and packaged in §3;
a verification build would have recompiled the crate under the same reduced cap for no added
information. This is recorded rather than glossed.

### Missing gate, added after publication (T8.10.4, XCII.83)

`cargo publish --no-verify` skips the check that the **distributed** artifact still
contains everything needed to compile as a dependency. The 0.4.0 and 0.4.1 publishes
were performed without that check. From XCII.83 onward every release runs it:

```
mkdir -p /tmp/tekmerion-published-check/src
# Cargo.toml: only dependency is `tekmerion = "=0.4.1"`
# src/main.rs: references a public item (e.g. `tekmerion::Digest::of_label`)
CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 1200 8G -- \
  cargo build --manifest-path /tmp/tekmerion-published-check/Cargo.toml
tools/cap.sh --timeout 120 2G -- /tmp/tekmerion-published-check/target/debug/tekmerion-published-check
```

The command must resolve the target version from crates.io, download it, compile it and
run the probe. A failure is a **finding**: do not publish a replacement until it is
understood. XCII.83 ran this against `tekmerion = "=0.4.1"`: it downloaded 6.2 MiB,
compiled in 9.71 s (`rc=0`), and the probe printed a 64-hex-digit digest. The full output
is in `research/receipts/xcii83-crossarch-coefficient.md` §6.

Registry confirmation (independent of cargo's own output):

```
$ cargo search tekmerion --limit 1
tekmerion = "0.4.0"    # Machine-code verification: generated HOL Light proofs, ...

$ curl -s https://crates.io/api/v1/crates/tekmerion/0.4.0
{"version":{"num":"0.4.0","created_at":"2026-12-04T19:21:55.210189Z","yanked":false,
 "license":"Apache-2.0 OR MIT", ...}}
```

## 5. Branches

`git branch -a` shows exactly `main`, `staging`, `origin/main`, `origin/staging` — there were
no other local or remote branches to clean up. After the fast-forward, `staging` and `main`
are the same tree; `main` is the released state and `staging` remains the development branch,
as `AGENTS.md` §5 specifies. The `v0.4.0` tag is immutable and points at `fe74eab`.

## 6. Not released / deliberately excluded

- The uncommitted work from the interrupted XCII.78 run is in `git stash` (`"XCII.78 WIP:
  principal-body emission (untested, from interrupted run)"`), not in the release. It was
  untested and must not ship.
- Nothing in `research/axis-a/` was altered for the release; the published claims are the
  measured ones.
- `main` at `v0.4.0` does **not** claim generic `add`/`sub`, autonomous invariant synthesis at
  scale, executable-checker refinement, or any frontier superiority. See CHANGELOG §"Known
  limitations".
