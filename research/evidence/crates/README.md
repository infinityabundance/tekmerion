# Published crate evidence — `tekmerion 0.5.0` and `0.5.1`

This directory preserves the exact crate bytes published to crates.io.

| File | Meaning |
|---|---|
| `tekmerion-0.5.0.crate` | The 0.5.0 package (5,478,103 bytes); its README predates the label fix. |
| `tekmerion-0.5.0.sha256` | `sha256sum` of the 0.5.0 crate file. |
| `MANIFEST.json` | 0.5.0 version, release commit/tag, digest, unresolved anchors. |
| `tekmerion-0.5.1.crate` | The 0.5.1 README-only package (5,480,289 bytes). |
| `tekmerion-0.5.1.sha256` | `sha256sum` of the 0.5.1 crate file. |
| `MANIFEST-0.5.1.json` | 0.5.1 version, release commit/tag, digest, README verification, anchors. |
| `tekmerion-0.5.0.sha256.ots` | OpenTimestamps proof for the 0.5.0 digest (`ea8370fe…`). |
| `tekmerion-0.5.1.sha256.ots` | OpenTimestamps proof for the 0.5.1 digest (`4721c623…`). |

## Verify

```sh
cd research/evidence/crates
sha256sum -c tekmerion-0.5.0.sha256
sha256sum -c tekmerion-0.5.1.sha256
```

Expected:
- `0.5.0`: `30a16ba9c8520651cc9651ad188ede0f581adb3f934c75478e1c18cd003bd609`
- `0.5.1`: `f6b5bb990a2ea2fc4a43ce707ff546b7d992b16d4e28e4c0fa15ecb7ac811410`

## Provenance status

- **Crate digests:** recorded, from the crates.io download endpoint, re-hashed locally.
- **0.5.1 README:** verified to contain "accepted in development mode" and no `Pass@1` label.
- **Tag signatures:** **blocked** — no GPG or SSH signing key is configured on this host.
  `git tag -v` reports `no signature found`; the tags are annotated, not signed. No key was
  fabricated.
- **OpenTimestamps:** **complete for both crate digests.** `opentimestamps-client 0.8.0`
  (installed in the git-ignored `.bench/ots-venv`) stamped each `.sha256` on 2026-12-10. The
  committed proofs are `tekmerion-0.5.0.sha256.ots` (`ea8370fe…`) and
  `tekmerion-0.5.1.sha256.ots` (`4721c623…`). At stamp time the attestations are pending calendar
  confirmations; `ots verify` should be rerun after confirmation and the result recorded.

```sh
# Inspect the proof chain (no network).
.bench/ots-venv/bin/ots info tekmerion-0.5.1.sha256.ots
# Verify once the calendar attestations are confirmed.
.bench/ots-venv/bin/ots verify tekmerion-0.5.0.sha256.ots
.bench/ots-venv/bin/ots verify tekmerion-0.5.1.sha256.ots
```

A blocked anchor is recorded as blocked. No signature or timestamp is fabricated.
