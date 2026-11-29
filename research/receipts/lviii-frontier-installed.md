# LVIII — the frontier checkers are installed and smoke-tested

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `f08f823`; tree clean. Everything under `.bench/frontier/` (4.8 GB);
  the pinned `.bench/hol-light` opam switch was not touched.
- **Result:** **all six installed and working** — Metamath, Metamath Zero, Nanoda, Dedukti, Lambdapi and
  Candle. Total wall 18 min 15 s; 234 → 229 GB free. Every smoke test below was re-run by the
  orchestrator, not taken from the installer's report.

## 1. Installed, versioned, smoke-tested

| system | source / version | smoke test (orchestrator re-run) | wall |
|---|---|---|---|
| **Metamath** | `metamath-exe` @ `580b4bd`, `0.200.pre 17-Aug-2026` | `verify proof *` on `set.mm` (52,111,487 B): **all proofs verified in 2.46 s**; 48,492 `$p` theorems | 2.5 s |
| **Metamath Zero** | `digama0/mm0` @ `0d414c0`; `mm0-c` | `mm0-c examples/peano.mmb < examples/peano.mm0` → rc 0; `mm0-rs` tests 19/19 | 4 ms |
| **Nanoda** | `ammkrn/nanoda_lib` @ `90b9055`, `0.4.33` | live Lean 4.36 export: **Checked 59,980 declarations with no typechecker errors** | 4 s |
| **Dedukti** | `Deducteam/Dedukti` 2.7, separate switch | `dk check dedukti_smoke.dk` → `[SUCCESS]` | 0.001 s |
| **Lambdapi** | `Deducteam/lambdapi` 4.0.0, separate switch | `lambdapi check lambdapi_smoke.lp` → `End checking` | 0.015 s |
| **Candle** | `CakeML/candle` @ `a9aeaa1`, CakeML artefact `3682`, HOL Light `3.1.0` | booted `hol.ml`; `|- 1+1=2`, `|- 2+2=4`, `|- !n. n+0=n`; regression **12/12 PASS** | 33 s / 517 s |

Binaries: `.bench/frontier/prefix/bin/{metamath,mm0-c}`, `.bench/frontier/opam/{dedukti,lambdapi}/_opam/bin/`,
`.bench/frontier/src/nanoda_lib/target/release/nanoda_bin`,
`.bench/frontier/src/candle/candle/build/cake` (1.19 GB).

Candle needed **no** multi-hour CakeML bootstrap: its own `build-instructions.sh` fetches a 7.5 MB
prebuilt `cake-x64` artefact and patches it; the 4 s build is `cc -O2 cake.S basis_ffi.c`.

## 2. Failures met, and how they were resolved

1. **Metamath `./build.sh`** produced no `configure`: this host ships GNU-rejecting `automake`/`aclocal`
   shims. Resolved by compiling the same source list with `gcc -O2`, exactly what the Makefile does.
2. **Lambdapi first install** failed while building `why3` (`@byte` target could not find
   `dllzarith.so`). Resolved by exporting `CAML_LD_LIBRARY_PATH` into the new switch; both then installed.
3. **Metamath Zero suite** 94 ok / 1 failed: the optional **qemu-emulated** `spec-x86` oracle (illegal
   instruction under emulation). Native oracle, proofs, contract, manifest and OS suites pass.
4. **Nanoda `ProjFromProp`** exits 101 by design (`#[should_panic(expected = "infer_proj prop")]`).
5. **Dedukti `--version`** prints the packaging placeholder `%%VERSION%%`; the opam version is 2.7.

## 3. What each system can now check

- **Metamath** — every proof in the full `set.mm` database (48,492 proofs) in 2.46 s on this host.
- **Metamath Zero** — `mm0-rs` elaborates `.mm1` to `.mmb`; `mm0-c` independently re-verifies the binary
  against the `.mm0` specification, including the pass/fail/mutant corpus.
- **Nanoda** — an independent Lean 4 kernel consuming `lean4export` NDJSON, with an explicit axiom
  allow-list; re-checked 59,980 declarations.
- **Dedukti / Lambdapi** — λΠ-modulo-rewriting signatures and rewrite rules, with computation assertions.
- **Candle** — a **formally verified HOL Light** prover, i.e. the same logic as Tekmerion, checking in a
  kernel whose soundness reaches machine code.

## 4. What this changes for the frontier measurement

The six workloads are **not interchangeable**: `set.mm` (Metamath), a Lean export (Nanoda), a HOL proof
(Candle/HOLTrace) and our HOL objects measure different logics and different amounts of evidence. The
honest frontier table therefore has four separate rows, not one ranking:

| workload class | Tekmerion | independent counterpart |
|---|---|---|
| HOL Light derivation, same theorem | 218 ms / 5.4 MB / 20.1 MB (KF.00 neg) | HOLTrace C 4 s; kernel restore 860 s (LVII) |
| HOL Light proof checking | native replay | **Candle** — verified kernel; interoperability is the next engineering step |
| SAT certificate (CSAT route) | internal trimmer | **lrat-trim** — `s VERIFIED` (LVI) |
| library-scale checking | 3 small objects | Metamath 48,492 proofs / 2.46 s; Metamath Zero; Nanoda 59,980 decls |

Any number that mixes rows is not a comparison.

## 5. Environment changes to remember

Online builds populated `~/.cargo`, `~/.npm` and `~/.elan` (Lean 4.36.0-rc1, via `lean4export`).
Pinned toolchains must be named explicitly in future work. No tracked file was modified.

## 6. Verification performed by the orchestrator

```
metamath:  All proofs in the database were verified in 2.46 s.
mm0-c:     rc 0 (peano.mmb < peano.mm0)
nanoda:    Checked 59980 declarations with no typechecker errors
dedukti:   [SUCCESS] dedukti_smoke.dk was successfully checked.
lambdapi:  Start/End checking lambdapi_smoke.lp, rc 0
candle:    |- 1+1=2 ; |- 2+2=4 ; |- !n. n+0=n , rc 0
git status --short -> empty
```

## 7. Not established

- No cross-system performance ranking. These workloads differ in logic and evidence.
- Candle has not yet checked a Tekmerion-generated HOL proof; that needs an interoperability path.
- The frontier numbers in §4 are pointers to receipts, not a new measurement.
