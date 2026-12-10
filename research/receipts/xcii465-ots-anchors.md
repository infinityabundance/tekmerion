# XCII.465 — OpenTimestamps anchors for the published crate digests

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `6c78ac2` (work uncommitted at the time of writing).
- **Task:** T11.85.6(c) / T11.86.4 — anchor the published crate digests with
  OpenTimestamps. T11.85.6(a), tag signing, remains blocked.
- **Outcome:** both `tekmerion` crate digests now have committed `.ots` proofs.
  The proofs carried pending calendar attestations at stamp time; `ots verify`
  must be rerun after confirmation. No signature is claimed.

## 1. Tool

`ots` was absent from the system and the system Python is externally managed
(PEP 668). The client was installed into an isolated, git-ignored venv:

```sh
python3 -m venv .bench/ots-venv
.bench/ots-venv/bin/pip install opentimestamps-client
```

```text
Requirement already satisfied: opentimestamps-client in ./.bench/ots-venv/lib/python3.14/site-packages (0.8.0)
...
```

```sh
$ .bench/ots-venv/bin/ots --version
v0.8.0
```

The venv is under `.bench/` and is not committed.

## 2. Stamps

```sh
$ .bench/ots-venv/bin/ots stamp research/evidence/crates/tekmerion-0.5.1.sha256
Submitting to remote calendar https://a.pool.opentimestamps.org
Submitting to remote calendar https://b.pool.opentimestamps.org
Submitting to remote calendar https://a.pool.eternitywall.com
Submitting to remote calendar https://ots.btc.catallaxy.com

$ .bench/ots-venv/bin/ots stamp research/evidence/crates/tekmerion-0.5.0.sha256
Submitting to remote calendar https://a.pool.opentimestamps.org
Submitting to remote calendar https://b.pool.opentimestamps.org
Submitting to remote calendar https://a.pool.eternitywall.com
Submitting to remote calendar https://ots.btc.catallaxy.com
```

Resulting proofs:

```text
ea8370fe9811f539df1fd05990dcd2cedb311a40d8be0c9559b08e8ebe5ab14a  research/evidence/crates/tekmerion-0.5.0.sha256.ots  (840 B)
4721c6232e3a716cdcaf008e04c8b57480ec71faf075c2383027b97f200ef8f9  research/evidence/crates/tekmerion-0.5.1.sha256.ots  (875 B)
```

`ots info` on the 0.5.1 proof shows two remote pending attestations:

```text
verify PendingAttestation('https://btc.calendar.catallaxy.com')
verify PendingAttestation('https://finney.calendar.eternitywall.com')
```

The digest files themselves are unchanged:

```text
30a16ba9c8520651cc9651ad188ede0f581adb3f934c75478e1c18cd003bd609  tekmerion-0.5.0.crate
f6b5bb990a2ea2fc4a43ce707ff546b7d992b16d4e28e4c0fa15ecb7ac811410  tekmerion-0.5.1.crate
```

## 3. Manifest and README updates

- `research/evidence/crates/MANIFEST.json` — 0.5.0 `anchors.ots` is now
  `status: complete`, with proof path, proof sha256, tool and command.
- `research/evidence/crates/MANIFEST-0.5.1.json` — the same for 0.5.1.
- `research/evidence/crates/README.md` — lists both `.ots` files, the hashes,
  and the verify commands.

## 4. Tag signatures — still blocked

No secret key exists on this host:

```text
$ git config --get user.signingkey
(empty)
$ gpg --list-secret-keys --keyid-format long
(no output)
$ git tag -v v0.5.1
error: no signature found
$ git tag -v v0.5.0
error: no signature found
```

Both `v0.5.0` and `v0.5.1` are annotated but unsigned. Creating a signing key
would change the user's identity/configuration and was not done. This remains
an explicit blocker, not a completed anchor.

## 5. Scope

- No crate bytes, tag, commit or source file changed.
- No signature or timestamp is fabricated.
- The `.ots` proofs are committed; `ots verify` is network-dependent and was not
  run to a Bitcoin block at stamp time.
