# XCII.101 — Hermetic packaged-crate gate (T10.9.1)

This receipt records a **network-free** validation that the *distributed artifact*
— the `.crate` produced by `cargo package` — contains what it needs to compile and
run. It was performed on the current tree, `staging` at commit
`612c127` (the XCII.101 code/docs commit), with the network disabled
(`CARGO_NET_OFFLINE=true`, `--offline`).

**Relationship to the crates.io gate.** The crates.io install gate for the
*already-published* `0.4.1` was done in **XCII.83** (`cargo install --version
=0.4.1 tekmerion` from the registry, then CLI runs). This receipt is the
**hermetic equivalent for the current tree**: it needs no registry and no
network, so it can be run on every close rather than only at publish time.
**Nothing was published in this run.**

## 1. `cargo package --offline`

Run on a clean tree (no uncommitted tracked changes; the working tree was clean
at commit `612c127` before this receipt was written).

```
$ rm -rf target/package
$ CARGO_NET_OFFLINE=true tools/cap.sh --timeout 900 12G -- cargo package --offline
   Packaging tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Packaged 1109 files, 28.2MiB (6.4MiB compressed)
   Verifying tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
   Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion/target/package/tekmerion-0.4.1)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.48s
cap.sh: group=577270 rc=0 sampled_group_peak_rss_kb=5036588 max_process_vmhwm_kb=1642036
```

`cargo package`'s own verification step compiles the unpacked crate; it
succeeded. The only dependency is `sha2 0.10`, resolved from the local cargo
cache — no network fetch occurred (the run is `--offline`).

### Tarball identity

```
$ TAR=target/package/tekmerion-0.4.1.crate
$ sha256sum "$TAR"
9d1fce955ebb38f775b9670815a541156a7e9a93175be28346b1446c50de3076  target/package/tekmerion-0.4.1.crate
$ stat -c '%s bytes' "$TAR"
6707885 bytes
```

- **SHA-256:** `9d1fce955ebb38f775b9670815a541156a7e9a93175be28346b1446c50de3076`
- **Size:** `6,707,885` bytes (6.4 MiB compressed; 1109 files, 28.2 MiB unpacked)
- **Manifest:** `tekmerion` 0.4.1, edition 2021, rust-version 1.70.

The archive includes the library (`src/lib.rs`), all `src/bin/*` targets, the
`tests/` tree, `README.md`, `TODO.md`, `CHANGELOG.md` and `research/`
(so the documentation a consumer needs is present).

## 2. Throwaway crate outside the repo

The tarball was unpacked under `/tmp` and consumed by path, so the build cannot
see the repository's `target/` cache or its `.bench/`:

```
$ mkdir -p /tmp/xcii101-consumer/vendor /tmp/xcii101-consumer/src
$ tar -xzf /mnt/1tb_kingston/Tekmerion/target/package/tekmerion-0.4.1.crate \
    -C /tmp/xcii101-consumer/vendor
$ cat /tmp/xcii101-consumer/Cargo.toml
[package]
name = "xcii101-consumer"
version = "0.0.0"
edition = "2021"

[dependencies]
tekmerion = { path = "vendor/tekmerion-0.4.1" }
```

`/tmp/xcii101-consumer/src/lib.rs` exercises the packaged public API
(`tekmerion::Digest` round-trip, determinism, label sensitivity).

### 2.1 Build

```
$ CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=1 \
    /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 12G -- cargo build --offline
     Locking 11 packages to latest compatible versions
   Compiling version_check v0.9.5
   Compiling generic-array v0.14.7
   Compiling typenum v1.20.1
   Compiling block-buffer v0.10.4
   Compiling crypto-common v0.1.7
   Compiling digest v0.10.7
   Compiling cfg-if v1.0.5
   Compiling cpufeatures v0.2.17
   Compiling sha2 v0.10.9
   Compiling tekmerion v0.4.1 (/tmp/xcii101-consumer/vendor/tekmerion-0.4.1)
   Compiling xcii101-consumer v0.0.0 (/tmp/xcii101-consumer)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 11.64s
cap.sh: group=580419 rc=0 sampled_group_peak_rss_kb=1188484 max_process_vmhwm_kb=1337296
```

### 2.2 Library tests

```
$ CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=1 \
    /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 12G -- cargo test --offline
   Compiling xcii101-consumer v0.0.0 (/tmp/xcii101-consumer)
    Finished `test` profile [optimized] target(s) in 0.10s
     Running unittests src/lib.rs (target/debug/deps/xcii101_consumer-f6abca5376da8a25)

running 2 tests
test tests::packaged_digest_round_trips ... ok
test tests::packaged_digest_is_deterministic_and_label_sensitive ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests xcii101_consumer

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=581275 rc=0 sampled_group_peak_rss_kb=192108 max_process_vmhwm_kb=174792
```

## 3. One CLI invocation from the packaged artifact

The distributed `obligations` binary was built from the unpacked tarball and run:

```
$ CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=1 \
    /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 12G -- \
    cargo build --offline --manifest-path vendor/tekmerion-0.4.1/Cargo.toml --bin obligations
   Compiling block-buffer v0.10.4
   Compiling digest v0.10.7
   Compiling cfg-if v1.0.5
   Compiling cpufeatures v0.2.17
   Compiling sha2 v0.10.9
   Compiling tekmerion v0.4.1 (/tmp/xcii101-consumer/vendor/tekmerion-0.4.1)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 11.84s
cap.sh: group=581369 rc=0 sampled_group_peak_rss_kb=1192928 max_process_vmhwm_kb=1339136

$ ./vendor/tekmerion-0.4.1/target/debug/obligations --help
usage: obligations [--registry <path>] [--json] [--verify [--root <dir>]] [--dashboard [--blockers <path>]] [--check [--strict] [--blockers <path>] [--dispositions <path>] [--root <dir>]] [--import-inventory <path> [--out <path>]] [--accept <id> [--accept-timeout <secs>] [--receipt-out <path>] [--revision <str>]]
RC=0
```

## 4. Verdict

**The hermetic packaged-crate gate passed.** Every step ran offline:

1. `cargo package --offline` produced and self-verified the `.crate`;
2. the archive was unpacked under `/tmp` and consumed by path, built, and its
   library tests passed;
3. the distributed CLI binary built from the same unpacked archive and ran.

No step was impossible offline, so no exemption is claimed. The one dependency
(`sha2`) was served from the local cache, which is a precondition of an offline
build; a machine without that cache would fail before compiling tekmerion, not
inside it.

## 5. Scope and honesty notes

1. **The tarball precedes this receipt by one file.** The `.crate` was built from
   the clean tree at `612c127`, which already contained
   `research/receipts/xcii101-scalability-metric.md`. This packaging receipt was
   written *after* the package run (its own hash cannot be inside the archive it
   measures), so the archive differs from the amended commit by this one
   documentation file. No source, manifest or test differs.
2. **This is not a crates.io install.** It does not exercise registry
   resolution; XCII.83 did that for the published `0.4.1`. This is the hermetic,
   repeatable equivalent for the current tree.
3. **Nothing was published** and no tag was created.
