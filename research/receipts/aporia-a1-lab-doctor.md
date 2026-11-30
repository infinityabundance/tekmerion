# Receipt — Aporia A.1: the laboratory doctor, and corrections to the blocker record

- **Date:** 2026-11-30
- **Branch:** `staging`
- **Host:** Linux 7.3.6-1-cachyos x86_64 (`uname -srm`, recorded in `research/toolchains.json`)
- **Artefacts:** `tools/lab_doctor.sh`, `tools/bootstrap_lab.sh`, `research/toolchains.json`

## 1. Why this exists

A previous session recorded `cadical` as absent, and the orchestrator repeated that claim in a
status report. It was false. `/usr/bin/cadical` has been installed since **2026-11-17 16:53:16 UTC**
(`stat -c '%n %y' /usr/bin/cadical`) and reports **version 3.1.0**. Six frontier comparators were
also present under `.bench/frontier` and `.bench/kf01b` from `lviii-frontier-installed.md`.

The lesson is the repository's own rule applied to infrastructure: **a claim that something is
blocked requires evidence.** `tools/lab_doctor.sh` now produces that evidence on demand, by
executing each tool, not by reading a document.

## 2. Measured inventory (verbatim doctor output)

`tools/lab_doctor.sh --json=research/toolchains.json`:

```
TIER      TOOL             STATE       DETAIL
core      cargo            ok          /home/one/.cargo/bin/cargo
core      rustc            ok          /home/one/.cargo/bin/rustc
core      lean             ok          /home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean
core      rocq             ok          /usr/bin/coqc
core      cadical          ok          /usr/bin/cadical
core      lrat-trim        ok          /mnt/1tb_kingston/Tekmerion/.bench/kf01b/lrat-trim-src/lrat-trim
core      hol-light        ok          /mnt/1tb_kingston/Tekmerion/.bench/hol-light
frontier  metamath         ok          /mnt/1tb_kingston/Tekmerion/.bench/frontier/prefix/bin/metamath
frontier  metamath-zero    ok          /mnt/1tb_kingston/Tekmerion/.bench/frontier/prefix/bin/mm0-c
frontier  nanoda           ok          /mnt/1tb_kingston/Tekmerion/.bench/frontier/src/nanoda_lib/target/release/nanoda_bin
frontier  candle-cake      ok          /mnt/1tb_kingston/Tekmerion/.bench/frontier/src/candle/candle/build/cake
frontier  dedukti          ok          /mnt/1tb_kingston/Tekmerion/.bench/frontier/opam/dedukti/_opam/bin/dk
frontier  lambdapi         ok          /mnt/1tb_kingston/Tekmerion/.bench/frontier/opam/lambdapi/_opam/bin/lambdapi
frontier  holtrace         ok          /mnt/1tb_kingston/Tekmerion/.bench/kf01b/holtrace-20261122/holtrace2pt-proofs
frontier  qemu-aarch64     ok          /usr/bin/qemu-aarch64
frontier  kani             ok          /home/one/.kani/kani-0.67.0/bin/kani-driver
frontier  verus            missing     not on PATH
frontier  z3               missing     not on PATH
frontier  cvc5             missing     not on PATH
frontier  isabelle         missing     not on PATH
frontier  cake_lpr         missing     not on PATH
frontier  sail             missing     not on PATH
lab_doctor: core laboratory functional
```

Functional probes, not presence checks:

- **cadical**: a 2-clause UNSAT DIMACS returns **rc=20** and writes a text LRAT
  (`--lrat --binary=false`).
- **lrat-trim**: that LRAT is independently verified — the tool prints `s VERIFIED`.
- **kani 0.67.0**, **Lean 4.29.1** (pinned) and 4.36.0, **Rocq** (`coqc`), **qemu-aarch64**,
  **HOL Light** tree, and the six frontier comparators all execute.

Network is also available: `cargo publish` uploaded `tekmerion 0.3.3` to crates.io in commit
`e629b64`. "No network" is therefore not a valid blanket blocker either.

## 3. Corrections applied to the record

These statements were obsolete and are corrected by appending `REVALIDATED` notes at the original
items (never by deleting the original obligation):

| Item | Old claim | Measured fact |
|---|---|---|
| `V8.16` | CaDiCaL absent | `/usr/bin/cadical` 3.1.0, UNSAT probe rc=20, LRAT written and verified |
| `XI.G.5` | blocked on CaDiCaL | CaDiCaL present; the item's remaining gap is the HOL-statement → CNF re-derivation, not the solver |
| `ALE.05` | no verified HOL artefacts | Candle/Cake binary present at `.bench/frontier/src/candle/candle/build/cake`; using it is now work, not provisioning |
| `ALE.09` | no verifier toolchains | **Kani 0.67.0** is installed and can run a real spike; Aeneas/RefinedRust/Verus still absent |
| `ALE.14` | comparators not installed | Six installed and smoke-tested (see table); CakeLPR, Isabelle, Z3, cvc5 remain absent |
| `XXI.C3–C4`, `V7.12`, `V8.20`, `X1`, `X2` | no HOLTrace / no x86 route | HOLTrace tree and x86 emission receipts exist; reclosure requires re-running the original acceptance test |
| `N1`, `R7` | no elaborator | Lean 4.29.1 and 4.36.0 installed; Rocq 8.x installed |
| `IX.22`, `X.12` | no published assumption list / fault model | `research/assumptions.json`, `research/14-fault-model.md` exist and are tested |

Closing each of those items still requires its **original acceptance test**; this receipt only
removes the false diagnosis.

## 4. Still missing, with the exact prerequisite

- `z3`, `cvc5`: apt installable; `tools/bootstrap_lab.sh --apply` runs it. No URL/digest needed.
- `verus`, `isabelle`, `cake_lpr`, `sail`: release-tarball or opam artefacts. Provisioning requires
  a recorded URL + SHA-256 in `research/toolchains.lock.json` **before** `--apply` may fetch them;
  the script refuses silently to substitute a different tool.
- `nanoda` needs a configuration file for a real check (Lean `.olean` export); presence is proved,
  a semantic probe is not. That is ALE.14 work, and it is recorded as such.

## 5. Reproduction

```
tools/lab_doctor.sh                    # human table; exit 1 if a core probe fails
tools/lab_doctor.sh --json=research/toolchains.json
tools/lab_doctor.sh --strict           # missing frontier comparators also fail
tools/bootstrap_lab.sh                 # dry run: prints exact commands
tools/bootstrap_lab.sh --apply         # executes only what is missing
```

## 6. What this does NOT establish

- It does not show that any comparator is *applicable* to Tekmerion proofs; that requires an actual
  translation and an identical-theorem comparison (ALE.14).
- It does not make any blocked research item complete. It makes its stated reason either true and
  precise, or false.
- `research/toolchains.json` is a generated artefact: it records one host at one time. Re-run the
  doctor rather than trusting this file.

## 7. RV.5 hardening (2026-11-30, review round 2)

The reviewer inspected the scripts rather than the receipt and listed concrete weaknesses. Fixed:

- **Real semantic probes, not `-x`.** `lean` compiles a two-line `theorem : 1 = 1`; `coqc`
  compiles a `reflexivity` theorem; `cadical` must return `rc=20` and write a non-empty LRAT;
  `lrat-trim` must print `s VERIFIED` on that LRAT. Every row now carries a PROBE column
  (`semantic` / `usage` / `none`), so presence is never confused with applicability.
- **Fail-closed.** A missing, non-executable or probe-failing CORE tool exits 1. `missing` and
  `unconfigured` are failures for core; `--strict` makes a missing frontier comparator fatal too.
- **Platform-aware provisioning.** `bootstrap_lab.sh` reads `/etc/os-release` and selects
  `pacman` (Arch/CachyOS), `apt`, `dnf`, `zypper` or `brew`; this host is CachyOS/pacman.
- **Failures propagate.** Each install step's status is checked; failures are counted and the
  script exits non-zero. It no longer prints a failure and continues as if it succeeded.
- **Pinned acquisition only with a digest.** The `missing` array is parsed; an entry with a URL and
  no `sha256` is a hard FAIL, an entry with neither is `EXTERNAL_ACTION_REQUIRED` naming the exact
  artefact. Nothing is downloaded without a digest, and no tool is silently substituted.
- **Missing list may be empty.** A fully provisioned laboratory is the target, so the lock test no
  longer requires a non-empty `missing` array; it still requires a route and a blocked obligation
  for every entry that is present.
- **Count reconciled.** The lock has 16 executed tools (the TODO said 13); corrected in place.

Verified: `tools/lab_doctor.sh` exits 0 with the semantic probes above; `bootstrap_lab.sh` (dry
run) detects `CachyOS`/`pacman` and prints the correct `pacman` commands.

Still true: `cargo`/`rustc` entries name the rustup shims (their digests are identical by design).
Hashing the resolved toolchain binaries requires `rustup which --toolchain …`; that is recorded
here as the remaining defect rather than quietly ignored.
