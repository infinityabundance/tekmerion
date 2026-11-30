# Receipt — XI.G.5 (measurable part): independent acceptance of the committed native certificates

- **Date:** 2026-11-30
- **Branch:** `staging` (HEAD `0426a547d283dacdf40715e9dca24947b180df2d`, no commits made)
- **Host:** Linux 7.3.6-1-cachyos x86_64 (`uname -srm`)
- **Artefacts:** `examples/native_fixtures.rs`, `tests/native_crosscheck.sh`
- **Fixtures:** `tests/fixtures/native/{add_comm_8,sub_add_64}.{cert,cnf,lrat}`

## 1. Scope

`TODO.md` XI.G.5 asks that the native checker "re-derive its CNF from the HOL statement
itself, not read the file CaDiCaL was given; then check a sealed task's certificate natively
and in HOL Light."

This receipt covers **only the executable part**: the committed certificate bytes are judged
by two independent routes and must agree, with a negative control.

1. **Tekmerion native checker** — `examples/native_fixtures ... check <cert>`.
2. **CaDiCaL + lrat-trim** — `cadical -q <cnf>` must return `20` (UNSAT) and
   `lrat-trim <cnf> <lrat>` must print `s VERIFIED` on the bytes extracted from the same
   certificate.

The CNF is **not** re-derived from the HOL statement here. That half of XI.G.5 remains open
(see §6b).

## 2. Environment (from `tools/lab_doctor.sh`, receipt `aporia-a1-lab-doctor.md`)

```
core      cadical          ok          /usr/bin/cadical
core      lrat-trim        ok          /mnt/1tb_kingston/Tekmerion/.bench/kf01b/lrat-trim-src/lrat-trim
```

- `cadical --version` → `3.1.0`
- `lrat-trim` banner → `LRAT-TRIM Version 0.2.1-rc3`, `Copyright (c) 2023-2026 A. Biere, F. Pollitt, Univ. Freiburg`
- `rustc 1.98.0 (88d9e12ae 2026-08-18)`, `cargo 1.98.0 (797e8a9bc 2026-08-05)`

Fixture identities (`sha256sum`):

```
5588fc0294cdb346fffb477b70c955518eee3cc1a9e5ada6c5ff2afa471ed2fe  tests/fixtures/native/add_comm_8.cert
cd107618ddc32644c074f23ed7cfd1d0eba28ef2c348a45f63ca5519cad136c5  tests/fixtures/native/sub_add_64.cert
af929bb22462710ba2979b9e2ed827492316000b4ebe016be8bffae0866712f3  tests/fixtures/native/add_comm_8.cnf
81ec27114d517ebe1eebfa56fe66280c150cbb0684136b9ac58c0ea6f72bc476  tests/fixtures/native/sub_add_64.cnf
2ee291d5ecf9d3ec0c156a1a6c62729c5c93eb02a438e3aa0d3a11e9c2277dfa  tests/fixtures/native/add_comm_8.lrat
8dcb08d567f1a71db639886555f17bec99ee08e49b27399eb20e168ec7c0bfee  tests/fixtures/native/sub_add_64.lrat
```

`extract` reproduces the `.cnf` and `.lrat` fixtures byte-for-byte (`cmp` exits 0 for both),
so route 2 and route 1 are reading identical bytes.

## 3. The `extract` route

`examples/native_fixtures.rs` gained an `extract <cert> <cnf-out> <lrat-out>` subcommand. It
parses the certificate with the public API (`Certificate::parse`), finds the `bitblast` step
(`step.rule()`), resolves the referenced blobs (`cert.blob(digest, BlobKind::{Cnf,Lrat})`), and
writes their bytes verbatim. The existing `cnf`/`cert`/`check` behaviour is unchanged and the
"proposes / not part of the checker path" doc comment is retained.

A `perturb <cert-in> <cert-out>` subcommand exists solely for the negative control. It changes
the first antecedent of the empty-clause derivation to CNF clause id `1` (still a syntactically
valid positive hint, pointing at an existing clause), then re-hexes the LRAT blob with
`Blob::new`, rewires the `bitblast` step with `Step::bitblast`, and rebuilds with
`Certificate::new`/`render`. Only public API is used, so the native route reads the perturbed
bytes through the ordinary `Certificate::parse` + `check` path — no special test-only entry
point was needed.

## 4. Positive acceptance, verbatim

Build: `tools/cap.sh 12G -- cargo build --offline --example native_fixtures` → `Finished dev`.

### add_comm_8

```
$ target/debug/examples/native_fixtures extract tests/fixtures/native/add_comm_8.cert …/add_comm_8.cnf …/add_comm_8.lrat
cnf 6ce66dc51f9ac345e1cbdb15fef3acca33a039af2b7c608a45a7b09d9208980e 4247 bytes
lrat d0d808b2bcc9faff5c493fdcf526f3173ef26d4bbc5ae08299d287969b372ce6 9146 bytes

$ .bench/kf01b/lrat-trim-src/lrat-trim …/add_comm_8.cnf …/add_comm_8.lrat
lrat-trim rc=20
c parsed original proof with 183 added and 29 deleted clauses
c trimmed 370 original clauses in CNF to 313 clauses 85%
c trimmed 183 added clauses in original proof to 162 clauses 89%
c backward checking proof took 0.00 seconds
s VERIFIED

$ cadical -q …/add_comm_8.cnf
cadical rc=20
s UNSATISFIABLE

$ target/debug/examples/native_fixtures check tests/fixtures/native/add_comm_8.cert
native check rc=0
proposition: (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))
digest: 41f6be858771cacfc227a079c45c28fff5cb273c1211bc087e123323f39f89fb
```

### sub_add_64

```
$ target/debug/examples/native_fixtures extract tests/fixtures/native/sub_add_64.cert …/sub_add_64.cnf …/sub_add_64.lrat
cnf 16e801a06bed58daa5c56cb1c650757b3ca2beb096483fbafbdef6b89af46917 42928 bytes
lrat 533cf103beca2d46919412a24bb54ab7271c62aa85f06c7c5205f9b1e04bd881 72822 bytes

$ .bench/kf01b/lrat-trim-src/lrat-trim …/sub_add_64.cnf …/sub_add_64.lrat
lrat-trim rc=20
c parsed original proof with 1055 added and 196 deleted clauses
c trimmed 3117 original clauses in CNF to 2712 clauses 87%
c trimmed 1055 added clauses in original proof to 1030 clauses 98%
c backward checking proof took 0.00 seconds
s VERIFIED

$ cadical -q …/sub_add_64.cnf
cadical rc=20
s UNSATISFIABLE

$ target/debug/examples/native_fixtures check tests/fixtures/native/sub_add_64.cert
native check rc=0
proposition: (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
digest: 7c4653d3e3b63525644ca8d1e01688058c63f338b982769fb1a67ff297113854
```

Both routes accept both certificates. `lrat-trim` exits `20` on success (its convention), so the
decisive signal in the script is the literal `s VERIFIED` line, not the exit status.

## 5. Negative control, verbatim

One hint id on the empty-clause line is replaced by `1`, the blob is re-hashed, and the
perturbed certificate is re-extracted so both routes see the same perturbed bytes. The CNF is
unchanged byte-for-byte.

### add_comm_8

```
original last line:   553 0 546 551 536 90 0
perturbed last line:  553 0 1 551 536 90 0

$ lrat-trim …/add_comm_8.perturbed.cnf …/add_comm_8.perturbed.lrat
lrat-trim perturbed rc=1
lrat-trim: antecedent '1' does not produce unit while checking clause '553' (run with '-t' to track line information and '-v' to print the actual clause)

$ target/debug/examples/native_fixtures check …/add_comm_8.perturbed.cert
native perturbed rc=101
certificate checks: Lrat(BadHint { line: 208, id: 1, detail: "is not unit" })
```

### sub_add_64

```
original last line:   4172 0 4167 4166 2628 0
perturbed last line:  4172 0 1 4166 2628 0

$ lrat-trim …/sub_add_64.perturbed.cnf …/sub_add_64.perturbed.lrat
lrat-trim perturbed rc=1
lrat-trim: antecedent '1' does not produce unit while checking clause '4172' (run with '-t' to track line information and '-v' to print the actual clause)

$ target/debug/examples/native_fixtures check …/sub_add_64.perturbed.cert
native perturbed rc=101
certificate checks: Lrat(BadHint { line: 1251, id: 1, detail: "is not unit" })
```

Both routes refuse the perturbed bytes, and both name the same wrong antecedent. Neither prints
`s VERIFIED`.

## 6. Validation commands, verbatim

```
$ tools/cap.sh 12G -- cargo test --offline --test native
test result: ok. 71 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap.sh: group=3457524 rc=0 sampled_group_peak_rss_kb=280372 max_process_vmhwm_kb=287320

$ tools/cap.sh 12G -- cargo test --offline --test native_bounded
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap.sh: group=3457742 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0

$ cargo fmt --check
(no output, rc=0)

$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.32s
cap.sh: group=3457850 rc=0 sampled_group_peak_rss_kb=2464624 max_process_vmhwm_kb=496644

$ tests/native_crosscheck.sh
building examples/native_fixtures
PASS extract add_comm_8
PASS lrat-trim add_comm_8
PASS cadical-unsat add_comm_8
PASS native-check add_comm_8
PASS perturb add_comm_8
PASS extract-perturbed add_comm_8
PASS perturbed-cnf-unchanged add_comm_8
PASS lrat-trim-refuses-perturbed add_comm_8
PASS native-refuses-perturbed add_comm_8
PASS extract sub_add_64
PASS lrat-trim sub_add_64
PASS cadical-unsat sub_add_64
PASS native-check sub_add_64
PASS perturb sub_add_64
PASS extract-perturbed sub_add_64
PASS perturbed-cnf-unchanged sub_add_64
PASS lrat-trim-refuses-perturbed sub_add_64
PASS native-refuses-perturbed sub_add_64
RESULT PASS
```

`tests/native_crosscheck.sh` performs a real `command -v cadical` check and locates
`lrat-trim` at the doctor-recorded repo path (falling back to `PATH`); if either is absent it
prints `SKIP …` and exits `0`. In this run neither was absent.

## 7. What this does NOT establish

**(a) This is differential evidence, not a soundness proof.** `lrat-trim` is independent
software from the Tekmerion native checker, but it is **not verified**. Agreement of two
independent implementations is evidence against a shared implementation error; it does not
establish that either checker is sound. A common specification mistake would survive.

**(b) The CNF is still the certificate's own claim.** Both routes read the CNF blob stored in
the certificate. Nothing here re-derives that CNF from the HOL statement, so a certificate whose
CNF were the wrong encoding of the proposition could still agree between the two routes. This is
exactly the open half of XI.G.5 ("re-derive its CNF from the HOL statement itself, not read the
file CaDiCaL was given"). The native checker does compare the attached CNF against its own
`bitblast(conclusion)` (`Error::CnfMismatch`), but that is the checker's own bit-blaster, not an
HOL derivation.

**(c) No sealed s2n-bignum task was involved.** The fixtures are the eight-bit addition
commutativity identity (`add_comm_8`) and the 64-bit `(x + y) - y = x` identity (`sub_add_64`).
No sealed s2n-bignum certificate, and no HOL Light run, was part of this cross-check.
