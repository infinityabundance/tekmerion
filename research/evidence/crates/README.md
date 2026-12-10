# Published crate evidence — `tekmerion 0.5.0`

This directory preserves the exact crate bytes published to crates.io.

| File | Meaning |
|---|---|
| `tekmerion-0.5.0.crate` | The published package (5,478,103 bytes). |
| `tekmerion-0.5.0.sha256` | `sha256sum` of the crate file. |
| `MANIFEST.json` | Version, release commit/tag, digest, and unresolved anchors. |

## Verify

```sh
cd research/evidence/crates
sha256sum -c tekmerion-0.5.0.sha256
```

Expected: `30a16ba9c8520651cc9651ad188ede0f581adb3f934c75478e1c18cd003bd609`.

## Provenance status

- **Crate digest:** recorded, from the crates.io download endpoint
  (`https://crates.io/api/v1/crates/tekmerion/0.5.0/download`), re-hashed locally.
- **Tag signature:** **blocked** — no GPG or SSH signing key is configured on this host.
  `git tag -v v0.5.0` reports `no signature found`. The tag is annotated, not signed.
- **OpenTimestamps:** **blocked** — the `ots` binary is not installed. When available, run
  `ots stamp research/evidence/crates/tekmerion-0.5.0.sha256` and commit the `.ots` file.

A blocked anchor is recorded as blocked. No signature or timestamp is fabricated.
