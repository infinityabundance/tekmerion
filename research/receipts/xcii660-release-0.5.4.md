# XCII.660 — Release 0.5.4: merge, tag, crates.io publication, HF primary sync and map anchor

- **Date:** 2026-12-15
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Release commit / tag:** `e8e44892f3f81e9c74feaa95d5186d4d91e743db` (`Prepare release 0.5.4: green suite, refreshed census, docs and refrozen engine`), annotated tag `v0.5.4`.
- **Scope:** publish the prepared 0.5.4 release (XCII.659) to the primary Hugging Face surface and secondary mirrors, publish the crate to crates.io, and update the canonical→HF map so it remains checkable after the release metadata commit. No proof, coverage, ledger, or evidence result changed beyond XCII.659's refreshed identity columns.

## 1. Verification before release

From XCII.659 and the orchestrator re-check:

```text
tools/cap.sh --timeout 3600 12G -- cargo test --offline --no-fail-fast
... Doc-tests tekmerion: 8 passed; 0 failed; 1 ignored
cap.sh: group=356677 rc=0 sampled_group_peak_rss_kb=602328 max_process_vmhwm_kb=544164 elapsed_s=31.313
```

All test targets passed; 9 documented ignores remain. The two previously stale `provenance_span`
failures were fixed through the sanctioned generator:
`tools/provenance_profiles.sh --write` wrote `29 measured, 244 unmeasured, 273 accepted`
and `--check` returned `OK: inference_profiles is fresh`; `cargo test --offline --test
provenance_span` passed **11/11**. Clippy was `rc=0` in XCII.659. The census refresh changed only
identity columns on all 274 rows (`matches` yes 228 / no 46), and the refrozen engine descriptors
and artifacts matched the 0.5.4 release build.

## 2. Merge and tag (canonical history)

```text
$ git checkout main && git merge --ff-only staging
Updating 63b139e..e8e4489
Fast-forward
...
$ git tag -a v0.5.4 -m "Tekmerion 0.5.4"
```

`main` fast-forwarded to the release commit; `v0.5.4` is an annotated tag authored by
`Riaan de Beer <rdebeer.infinityabundance@gmail.com>`. Canonical history was not rewritten.

## 3. crates.io publication

The crate was packaged and published from the clean `main` release commit with the configured
registry credential (no token printed or written):

```text
$ tools/cap.sh --timeout 900 12G -- cargo publish
    Packaging tekmerion v0.5.4 (/mnt/1tb_kingston/Tekmerion)
    Packaged 758 files, 24.7MiB (5.8MiB compressed)
   Verifying tekmerion v0.5.4 (/mnt/1tb_kingston/Tekmerion/target/package/tekmerion-0.5.4)
   Compiling ... sha2 v0.10.9
   Compiling tekmerion v0.5.4
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 24.49s
   Uploading tekmerion v0.5.4 (/mnt/1tb_kingston/Tekmerion)
    Uploaded tekmerion v0.5.4 to registry `crates-io`
   Published tekmerion v0.5.4 at registry `crates-io`
cap.sh: group=368439 rc=0 sampled_group_peak_rss_kb=7260064 max_process_vmhwm_kb=3307664 elapsed_s=30.662
```

## 4. Pushes and Hugging Face primary snapshot

Secondary mirrors (fast-forward, single author `Riaan de Beer`):

```text
$ git push gitea-ssh main:main           # 63b139e..e8e4489
$ git push gitea-ssh v0.5.4:refs/tags/v0.5.4   # [new tag] v0.5.4
$ git push bitbucket main:main           # 63b139e..e8e4489
$ git push bitbucket v0.5.4:refs/tags/v0.5.4   # [new tag] v0.5.4
```

Hugging Face (primary) had only `main` and `staging` before and after. The mirror staging branch
fast-forwarded through the release commit to HF staging `0ceff6b104fa07c704a93bd283b53dba37313540`.
HF `main` was advanced by a snapshot commit whose tree equals the filtered release tree:

```text
OLD=311614bde397b411b02b4ecd71784a9017a17c90
NEW=a386552a983d66bfc0f81d1ccb89c44b2dcc4d10   (title: Release 0.5.4)
$ git push hf a386552a...:refs/heads/main
To https://huggingface.co/riaandebeer/tekmerion
   311614bd..a386552a  a386552a983d66bfc0f81d1ccb89c44b2dcc4d10 -> main
```

No tags were pushed to Hugging Face (the mirror has exactly two branch refs, by design).

## 5. Mirror map anchor update

The canonical→HF map could not include its own commit hash without self-reference. The map tool
was minimally changed to store a `mapped_through` anchor and verify later commits structurally
(equal counts, one-to-one subjects and parent chains; HF main tree equality to the filtered
canonical main tree verified at check time). Tool changes are committed as
`2269f8c28efaaab2ce1ed98fec160f713662d468` (canonical) → HF staging
`f678fd5a76e35c254264789b02e37bd4d70a1588`.

The regenerated map maps **1475** canonical commits through the anchor and is anchored by a fresh
OpenTimestamps proof (pending calendar attestations; verify after confirmation):

```text
$ python3 tools/hf_mirror_map.py
hf_mirror_map: wrote research/hf-mirror-map.json pairs=1475 mapped_canonical=2269f8c... mapped_hf=f678fd5a... tree_equals=true
$ python3 tools/hf_mirror_map.py --check research/hf-mirror-map.json
hf_mirror_map: OK pairs=1475 mapped_canonical=2269f8c... mapped_hf=f678fd5a... tree_equals=true
$ sha256sum research/hf-mirror-map.json research/hf-mirror-map.json.ots
63dd72d49cf43e17d4c3d4c3e0e1c6c9ed92ce97722207966e22d72ae0ca39be  research/hf-mirror-map.json
0b0187c56a07a0fbe67f65cdb9f987fe8c06727ad8b51190683a1a815e38e795  research/hf-mirror-map.json.ots
$ python3 tools/test_hf_mirror_map.py
Ran 7 tests in 0.635s / OK
```

This receipt's commit (the metadata commit containing the updated map, OTS proof, generated docs
and TODO completion) is the single trailing commit after the anchor; `--check` verifies it
structurally against the mirror without storing its own hash. Any later commit advances the
canonical history without invalidating the anchor check, and a later release regenerates the map
at a new anchor.

## 6. Final state / honesty

- Published crate: **`tekmerion 0.5.4`** on crates.io, built from canonical release commit `e8e4489` / tag `v0.5.4`.
- Coverage remains **274 / 898 (30.51%)** (230 generated + 44 transplanted; ARM 128/463, x86 146/435; 273/274 official-evaluator `OK`); no new coverage row was added in 0.5.4.
- The release includes the three fixed Rust↔Lean language divergences (XCII.651) with refinement still **conditional on A1–A11 / G3**; the templated cmadd construction record and exposure finding (XCII.653); the held-out cmadd mutation result **2/18 kernel-checked** (weak signal, XCII.655); the committed shared Montgomery telescope library (XCII.657); the provenance decisions and OTS-anchored map (XCII.656); the session/wall harness (XCII.654); and the verified literature sweep (XCII.658).
- Hugging Face remains the primary publishing surface with exactly `main` and `staging`; secondary Gitea/Bitbucket mirrors preserve canonical hashes. The canonical history was never rewritten.
