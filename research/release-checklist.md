# Release checklist

Apply this checklist to **every** release. It is the packaged-artefact gate: it
proves that the `.crate` that would be published can, offline, emit an answer
and adjudicate it — not merely compile. The automated form is
`tools/package_gate.sh`; this file is the human checklist it implements.

A release is not ready until every box is ticked with a recorded command and its
actual output (stored under `research/receipts/`).

## 0. Preconditions

- [ ] Working tree reviewed; intended files staged (`git add`) so `cargo package`
      includes them. `git status --short` read and understood.
- [ ] `free -g` recorded. Cap is `min(16G, available/3)`; available must be
      `>= 6G`. All builds run through `tools/cap.sh`, one at a time.
- [ ] Offline: `CARGO_NET_OFFLINE=true`, `cargo ... --offline`. No network.
- [ ] `.bench/` is present (it is git-ignored and **not** in the crate). The
      emitter needs `.bench/problems.json`, the `s2n-bignum` objects, and
      `.bench/hol-light/Cadical/*.ml`; the gate needs the genuine sealed
      transcripts under `.bench/sealed_capture/<task>/verdict.transcript`.

## 1. Package

- [ ] `rm -rf target/package`
- [ ] `tools/cap.sh 16G -- cargo package --offline --allow-dirty`
- [ ] Record the archive: `sha256sum target/package/tekmerion-<version>.crate`
      and `stat -c '%s' ...`. The receipt quotes both.

## 2. Build the distributed binaries from the unpacked crate

- [ ] Unpack the `.crate` into a scratch dir (`tar -xzf ... --strip-components=1`).
- [ ] `tools/cap.sh 16G -- cargo build --offline --manifest-path <unpacked>/Cargo.toml --bin emit --bin emit_x86 --bin adjudicate`
- [ ] Record the three installed binary paths and their SHA-256s.

## 3. Explicit asset root

- [ ] The installed binaries locate the support tree by walking up from the
      current directory to a directory holding `tools/` and `Cargo.toml`. They
      do **not** reach `.bench` from inside the crate. Build an explicit root:
      copy the crate's `tools/` and `Cargo.toml`, and symlink `.bench` to the
      source checkout.
- [ ] Run the installed binaries with cwd = that root. If `.bench` is absent,
      fail loudly — never fall back to a `--help` smoke test.

## 4. Emit (one ARM, one x86)

- [ ] `emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out <a>`
- [ ] `emit_x86 --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out <b>`
- [ ] Emitted SHA-256 equals the committed `audit_sha256` in
      `research/axis-a/current-emission.csv` (ARM `8daa5155…` 29473 B, x86
      `2b098f22…` 25663 B). Record size and SHA.

## 5. Adjudicate

- [ ] Read `expected_statement_sha256` from `research/axis-a/expected-statements.csv`
      and the object path/digest from `research/axis-a/artifact-bindings.csv`
      (both shipped inside the crate).
- [ ] Confirm the object on disk hashes to the committed binding.
- [ ] `adjudicate --theorem <last segment> --conclusion-sha256 <stmt> \
      --object-sha256 <object> --answer <emitted> \
      --transcript <genuine sealed transcript> --exit-code 0 \
      --answer-digest <audit>`
- [ ] It prints a `CheckedVerdict` with `mask=[1, 2, 3]`, `hyp=0`, `frees=0`
      and exits `0`. Any `Rejection` fails the gate (non-zero).

## 6. Refusal control

- [ ] Append one byte to a copy of each answer and re-run `adjudicate` with the
      original `--answer-digest`. It must exit non-zero with
      `AnswerDigestMismatch`. The gate is not a rubber stamp.

## 7. Non-regression

- [ ] `cargo test --offline` green; `cargo clippy --offline --all-targets -- -D warnings` clean.
- [ ] Six anchor emissions byte-identical
      (`8daa5155…` 29473, `0d2d1251…` 29988, `2b098f22…` 25663,
      `9233c5e3…` 29796, `ef7adfbd…` 26521, `f98efcd3…` 30550).
- [ ] `research/axis-a/coverage.csv` still `279 official_accepted` (ARM 128, x86 151), and
      `research/axis-a/coverage-summary.json` agrees; no ledger or aggregate file touched.
- [ ] Adversarial corpus gate green: `target/debug/adversarial_path_matrix --release-gate`
      (required checks recorded in `research/protocols/adversarial-corpus-release-gate.json`;
      every catalogued path exercised and every case refused on every path).

## 7b. Fixture refresh process (T11.136.7)

- [ ] Never edit a recorded fixture silently. Record the target, a committed
      deterministic `source` (or inline `content`) and a non-empty written
      `reason` in `research/fixture-refresh-manifest.json` (or a task-specific
      manifest with schema `tekmerion.fixture-refresh-manifest/1`).
- [ ] Run `./target/debug/fixture_refresh --root . --check` (read-only drift
      check), then `./target/debug/fixture_refresh --root . --apply` only after
      the reasons are recorded. The tool refuses missing/empty reasons,
      missing or ambiguous source/content, protected paths (`.bench/**`, answer
      texts, proof-consultations) and `.py` paths, and plans every entry before
      the first write. Without `--apply` or `--check` it refuses and writes
      nothing.

## 8. Release mechanics

- [ ] Version bumped in `Cargo.toml`; `CHANGELOG.md` `[Unreleased]` promoted to the new version.
- [ ] Commit on `staging`, push; then `git checkout main && git merge --ff-only staging`.
- [ ] Tag, `cargo publish`, push tags. Publish only after §1–§7 pass.

## What this gate does **not** cover

- It does not re-run the kernel. The verdict comes from a genuine sealed
  transcript produced earlier; the gate re-checks admission of the freshly
  emitted (and byte-identical) answer, not proof validity.
- It does not establish semantic equivalence between the ELF object and the
  specification; the object binding is a committed byte identity.
- It exercises two arithmetic targets, not every emitted task.
- `cargo package` resolves dependencies from the local cache; a machine without
  that cache fails before compiling `tekmerion`, not inside it.
