# XCII.448 — 0.5.0 release provenance: crate digest recorded; signature and OTS blocked

**Status.** The published `tekmerion 0.5.0` crate bytes are preserved and hashed. The **tag is not
signed** and the digest is **not OTS-anchored**: this host has no signing key and no `ots` binary.
Both are recorded as blocked, not faked.

## 1. Published crate bytes

The crate was downloaded from the crates.io download endpoint and re-hashed locally:

```console
$ python3 - <<'PY'
import urllib.request, hashlib, pathlib
url='https://crates.io/api/v1/crates/tekmerion/0.5.0/download'
out=pathlib.Path('/tmp/tekmerion-0.5.0.crate')
urllib.request.urlretrieve(url, out)
data=out.read_bytes()
print('bytes', len(data))
print('sha256', hashlib.sha256(data).hexdigest())
PY
bytes 5478103
sha256 30a16ba9c8520651cc9651ad188ede0f581adb3f934c75478e1c18cd003bd609
```

Committed evidence: `research/evidence/crates/tekmerion-0.5.0.crate`,
`tekmerion-0.5.0.sha256`, `MANIFEST.json`, `README.md`.

Release commit and tag:

```console
$ git --no-pager log -1 --format='%H %s' v0.5.0
349dac95f55b00c9a7cdf3945bdfc6c3f970fc50 T11.85: anchor the crates.io package inputs to the 0.5.0 sources
```

## 2. Tag signature — blocked

```console
$ git tag -v v0.5.0 2>&1 | tail -2
error: no signature found

$ git config --get user.signingkey
none

$ gpg --list-secret-keys --keyid-format=long
(no output)
```

No GPG or SSH signing key is configured. The tag is annotated, not signed. Signing requires a key
that this host does not have; no substitute is claimed.

## 3. OpenTimestamps — blocked

```console
$ which ots
which: no ots in (...)
```

`ots` is not installed. The manifest records the exact command to run when it is available:

```sh
ots stamp research/evidence/crates/tekmerion-0.5.0.sha256
```

The resulting `.ots` file must be committed; until then the digest is unanchored.

## 4. What this does and does not claim

- **Claimed:** the published crate bytes are identifiable by the recorded sha256, size, release
  commit and tag; a clean checkout can re-check the digest.
- **Not claimed:** a signed tag, an OTS anchor, or independent registry verification beyond the
  download-and-hash above.

## 5. Commands to verify

```console
$ cd research/evidence/crates
$ sha256sum -c tekmerion-0.5.0.sha256
tekmerion-0.5.0.crate: OK
```
