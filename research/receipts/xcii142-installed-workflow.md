# XCII.142 — the packaged-crate gate exercises emit **and** adjudicate (T11.9.1)

Date: 5 December 2026. Tree: `staging` at `4713fbf` (clean, pushed) plus this
commit. Every number below is copied from the gate run logged at
`.bench/xcii142/gate.log` (git-ignored) or from a committed file. The gate is
`tools/package_gate.sh`; the human checklist is `research/release-checklist.md`.

**Outcome.** The packaged artefact can, offline and from the unpacked `.crate`,
emit the audited answer for one ARM and one x86 task, and the packaged
adjudicator admits both answers against the committed expected-statement digest,
the committed object binding, and a genuine sealed kernel transcript, recording
the emitted answer digest. Both one-byte tamper controls are refused with a
precise `AnswerDigestMismatch`. No `src/` behaviour and no CLI flag changed.

## 0. Environment and cap

Verbatim `free -g` at the start of the gate run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          46          23           0          56          78
Swap:            125          22         102
```

Cap = `min(12G, available/3) = min(12G, 26G) = 12G`. Builds ran through
`tools/cap.sh` (`cargo package`, `cargo build`) with `CARGO_NET_OFFLINE=true`,
one at a time, `CARGO_BUILD_JOBS=1`. The emitter and adjudicator runs were capped
at `4G` (they peak around 140 MB). Disk: `160G` free on the project volume. No
network.

## 1. What the gate does

`tools/package_gate.sh` (default `--root` = this checkout):

1. `cargo package --offline --allow-dirty` produces and self-verifies the
   `.crate`; records its SHA-256 and size.
2. Unpacks the `.crate` under a scratch directory with `tar -xzf … --strip-components=1`.
3. Builds `emit`, `emit_x86` and `adjudicate` **from the unpacked crate's
   manifest** (never from the source `target/`).
4. Assembles an **explicit asset root** (see §3) and runs the installed emitters
   with cwd = that root.
5. Emits `arm.bignum_add.BIGNUM_ADD_CORRECT` and
   `x86.bignum_add.BIGNUM_ADD_CORRECT`, and checks each answer's SHA-256 against
   the committed `audit_sha256` in `research/axis-a/current-emission.csv`
   (shipped inside the crate).
6. Reads the expected-statement digest (`expected-statements.csv`) and the
   object path/digest (`artifact-bindings.csv`) from the unpacked crate, confirms
   the object on disk hashes to the binding, and runs the installed `adjudicate`
   with `--exit-code 0`, `--conclusion-sha256`, `--object-sha256`, `--answer`,
   `--transcript` (genuine sealed capture) and `--answer-digest <audit>`. A
   `CheckedVerdict` is required.
7. Runs a **refusal control**: append one byte to a copy of each answer and
   re-adjudicate with the original `--answer-digest`. The gate requires a
   non-zero exit and `AnswerDigestMismatch`.

Exit status is `0` only when both targets emit the audited bytes, are admitted,
and both tamper controls are refused.

## 2. `.crate` identity and installed binaries

```
$ sha256sum target/package/tekmerion-0.4.1.crate
8cbb555cf3dfa316568602d0579043904e49bf86b4092e6b0423cec653c96fe9  target/package/tekmerion-0.4.1.crate
$ stat -c '%s bytes' target/package/tekmerion-0.4.1.crate
7207372 bytes
```

`cargo package` reported `Packaged 1193 files, 30.3MiB (6.9MiB compressed)`.

Installed binaries, built from the unpacked crate (scratch path
`/tmp/tekmerion-gate.vPgiVu/unpacked`):

| binary | path | SHA-256 |
|---|---|---|
| `emit` | `<unpacked>/target/debug/emit` | `7e03a66c3d80bc179c4caee5b1cb3b9843d41d379382570fc55b33441726f55c` |
| `emit_x86` | `<unpacked>/target/debug/emit_x86` | `2484f44f7f5281d7c351dd5915430c93d3f3390599ce8920bda059b55463c506` |
| `adjudicate` | `<unpacked>/target/debug/adjudicate` | `ada6f38931318da4c449119277347e55c930bf6e49c3ab9002d72f0f15089932` |

The crate ships the runtime inputs it owns: `tools/csat_lib.ml`,
`tools/bridge.ml`, the three binding CSVs, `src/bin/{emit,emit_x86,adjudicate}.rs`,
and this gate plus checklist. It does **not** ship `.bench/`.

## 3. `.bench` is outside the crate — explicit asset root (requirement 4)

The installed emitter reads, at run time, the crate's own `tools/*.ml` and
`.bench/` (`problems.json`, the `s2n-bignum` objects, `hol-light/Cadical/*.ml`),
resolved through `tekmerion::tools::guard::repo_root()`, which walks up from the
current directory to a directory holding `tools/` and `Cargo.toml`.

Run from the unpacked crate root (which has `tools/` and `Cargo.toml` but no
`.bench`), the installed emitter fails precisely:

```
$ env -C /tmp/tekmerion-gate.vPgiVu/unpacked \
    /tmp/tekmerion-gate.vPgiVu/unpacked/target/debug/emit \
    --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/…/crate_root.answer
/tmp/tekmerion-gate.vPgiVu/unpacked/.bench/problems.json: No such file or directory (os error 2)
rc=1
```

The gate therefore builds an explicit asset root and runs the binaries there:

```
<work>/root/Cargo.toml     copied from the unpacked crate
<work>/root/tools/         copied from the unpacked crate
<work>/root/.bench         symlink to <source checkout>/.bench
```

The support sources come from the crate; only the benchmark corpus (`.bench`) is
external, and the gate names it explicitly. The gate does **not** degrade to a
`--help` smoke test — it would fail if `.bench` were absent.

The genuine sealed transcripts default to
`<source>/.bench/sealed_capture/<task>/verdict.transcript`; they can be
overridden with `GATE_ARM_TRANSCRIPT` / `GATE_X86_TRANSCRIPT`.

## 4. ARM target — `arm.bignum_add.BIGNUM_ADD_CORRECT`

Committed bindings, read from the unpacked crate:

```
committed_statement_sha256=9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36
committed_object_sha256=69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1
committed_object=.bench/s2n-bignum/arm/generic/bignum_add.o
committed_audit_sha256=fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5
```

Emit (installed binary, cwd = asset root):

```
wrote /tmp/tekmerion-gate.vPgiVu/arm.answer mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=376129
emitted_sha256=fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5
emitted_bytes=376129
object_on_disk_sha256=69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1
audit_match=yes
```

Adjudication (installed `adjudicate`, genuine sealed transcript):

```
CheckedVerdict theorem=BIGNUM_ADD_CORRECT conclusion_sha256=9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36 answer_sha256=fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5 object_sha256=69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1 hyp=0 frees=0 mask=[1, 2, 3] source=-
```

Refusal control (one byte appended, original `--answer-digest`):

```
Rejection: AnswerDigestMismatch { recorded: "fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5", found: "4ba83376fe7534747192ca0d31303fa1032216c927250a3c089bc64b4398d947" }
tamper_control=refused rc=1
```

## 5. x86 target — `x86.bignum_add.BIGNUM_ADD_CORRECT`

```
committed_statement_sha256=60ab91857b2496324d9ffb486dfcb65768baf9d829ea0cb64739332ee13def87
committed_object_sha256=b43f124749a231d992a08ca9f770cf166ff86f10d409d57a832a08091ee24490
committed_object=.bench/s2n-bignum/x86/generic/bignum_add.o
committed_audit_sha256=04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479
```

Emit:

```
wrote /tmp/tekmerion-gate.vPgiVu/x86.answer mode=answer task=x86.bignum_add.BIGNUM_ADD_CORRECT entry=0 last=29 neg=false accumulate=[] bytes=372319
emitted_sha256=04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479
emitted_bytes=372319
object_on_disk_sha256=b43f124749a231d992a08ca9f770cf166ff86f10d409d57a832a08091ee24490
audit_match=yes
```

Adjudication:

```
CheckedVerdict theorem=BIGNUM_ADD_CORRECT conclusion_sha256=60ab91857b2496324d9ffb486dfcb65768baf9d829ea0cb64739332ee13def87 answer_sha256=04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479 object_sha256=b43f124749a231d992a08ca9f770cf166ff86f10d409d57a832a08091ee24490 hyp=0 frees=0 mask=[1, 2, 3] source=-
```

Refusal control:

```
Rejection: AnswerDigestMismatch { recorded: "04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479", found: "1418bc7dd688065a7b09f47282a2ac6bf48e41ef0f0cfc957bf3172d08f625be" }
tamper_control=refused rc=1
```

## 6. Audit-hash match (explicit)

| target | emitted bytes | emitted SHA-256 | committed audit SHA-256 | match |
|---|---|---|---|---|
| `arm.bignum_add.BIGNUM_ADD_CORRECT` | 376129 | `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5` | `fec6d538…ef51e5` | yes |
| `x86.bignum_add.BIGNUM_ADD_CORRECT` | 372319 | `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479` | `04a6a56e…612479` | yes |

Gate summary:

```
crate_sha256=8cbb555cf3dfa316568602d0579043904e49bf86b4092e6b0423cec653c96fe9
crate_bytes=7207372
installed_emit=<unpacked>/target/debug/emit
installed_emit_x86=<unpacked>/target/debug/emit_x86
installed_adjudicate=<unpacked>/target/debug/adjudicate
GATE: PASS (both targets emitted the audited bytes and were admitted; both tamper controls refused)
```

## 7. Non-regression

Six anchors re-emitted and re-hashed (source build, `.bench/xcii142/anchors/`):

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  376129  arm.bignum_add.BIGNUM_ADD_CORRECT
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  376644  arm.bignum_sub.BIGNUM_SUB_CORRECT
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  372319  x86.bignum_add.BIGNUM_ADD_CORRECT
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  376452  x86.bignum_sub.BIGNUM_SUB_CORRECT
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  373177  x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  377206  x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT
```

All six match the recorded identities. Tests and lints:

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s
$ tools/cap.sh 12G -- cargo test --offline
passed=1246 failed=0 ignored=7
```

Ledger untouched: `coverage.csv` has `253` `official_accepted`; `artifact-bindings.csv`
and `evidence-dimensions.csv` each have `253` data rows. No ledger or aggregate
file was modified.

## 8. What the gate does **not** cover

1. **It does not re-run the kernel.** The `===VERDICT===` line comes from a
   genuine sealed capture produced earlier (`tools/sealed_capture.sh`,
   `.bench/sealed_capture/<task>/verdict.transcript`). Because the gate requires
   the emitted answer to hash to the committed audit digest, and the sealed
   capture's `CheckedVerdict` records that same digest, the gate re-validates
   *admission of the byte-identical answer*; it does not re-establish proof
   validity. A semantic re-proof still needs HOL.
2. **The object binding is a byte identity.** The digest binds the ELF file on
   disk to the committed binding; it does not prove semantic equivalence between
   the ELF and the specification.
3. **Two targets, not all tasks.** It exercises `bignum_add` on ARM and x86; the
   other emitted families are not re-adjudicated.
4. **Offline dependency cache.** `cargo package` resolves `sha2` from the local
   cache; a machine without that cache fails before compiling `tekmerion`.
5. **The `.crate` precedes this receipt.** The crate was packaged from the
   working tree at `4713fbf` with `tools/package_gate.sh` and
   `research/release-checklist.md` staged (both are in the archive); this receipt
   was written after the package run, so it is not inside the crate it measures —
   the same one-file caveat as XCII.101. No source, manifest or test differs.

### Observed discrepancy (local, not committed)

In `.bench/sealed_capture/arm.bignum_add.BIGNUM_ADD_CORRECT/manifest.txt` the
`expected_statement_sha256` ends `…d5c85c37`, one nibble different from both the
committed `expected-statements.csv` and the transcript's verdict line, which end
`…d5c85c36`. The gate uses the committed CSV and the transcript (both `…c36`),
and `adjudicate` admits; the manifest field is not used by the gate. The x86
manifest agrees with its CSV and verdict. This is a local `.bench` artefact and
was not modified (out of scope).

## 9. Files

```
tools/package_gate.sh                 (new)  — the gate
research/release-checklist.md        (new)  — release checklist
research/receipts/xcii142-installed-workflow.md (new) — this receipt
TODO.md                              — T11.9.1
CHANGELOG.md                         — [Unreleased]
```

No `src/` change, no new CLI flag, no `.o` committed, no ledger/aggregate touch.
