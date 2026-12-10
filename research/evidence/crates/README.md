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
  `git tag -v` reports `no signature found`; the tags are annotated, not signed.
- **OpenTimestamps:** **blocked** — the `ots` binary is not installed. When available, run
  `ots stamp` on each `.sha256` and commit the resulting `.ots` file.

A blocked anchor is recorded as blocked. No signature or timestamp is fabricated.
