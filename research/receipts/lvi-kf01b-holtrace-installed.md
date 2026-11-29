# LVI — KF.01b: the checkers are installed; one independent result already stands

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `6962e7a`; tree clean. Installs under `.bench/kf01b/`; the pinned
  `.bench/hol-light-stamp2` and `.bench/s2n-bignum` are untouched.
- **Result:** **HOLTrace 20261122 is installed and its three readers are validated** on a published
  trace; **lrat-trim verified a Tekmerion LRAT certificate** (`s VERIFIED`). A `.50` trace of our own
  `BIGNUM_NEG_P25519_CORRECT` was **not** produced inside a 45-minute bound; the recording is
  library-bound and needs a different strategy or a longer budget.

## 1. Installs

| component | version | notes |
|---|---|---|
| HOLTrace | `20261122`, 136,301 B, sha256 `7e6cf89f…ea8c878` | no published checksum |
| HOLTrace C tools | `holtrace-verify`, `-prune`, `-2ml`, `-worker`, `-verify-simple`, `holtrace-save` | `holtrace-verify.c` needs `-std=gnu17` under GCC 16 (`bool` is a C23 keyword); `pt2holtrace` needs Boost (not built) |
| HOL Light (scratch clone) | `3.1.0-77-gd30e823`, OCaml 5.4.0, camlp5 8.04.00 | cloned from the pinned tree, patched by `install-fork.py install+hashtt` |
| package self-test | `testtraces` | passed (`cmp` clean) |
| lrat-trim | `0.2.1-rc3`, commit `4231949` | `make test` **69/69** |

Two portability defects found and fixed in the scratch clone (not in the repo): GCC 16 rejects the
stock `bool`, and HOLTrace's `hashtt` miscounts commas inside string literals, leaving `Const(",",_)`
at two arguments against a three-argument constructor (3 + 19 sites).

## 2. Reader validation (published trace, not ours)

`prime.50`, 2,398,513 B:

```
$ holtrace-verify < prime.50
verified 2398513 bytes, 359399 lines, 597 types, 176338 terms, 91068 infs, 91068 thms, 6 typedefs
$ python3 holtrace-verify-simple < prime.50     -> same counts, 2.432 s, 53.8 MB
$ holtrace_restore !theorems "prime.50"          -> inferences 91068; axioms 3 = matching 3;
                                                    constants 82 = matching 82; named thms 327 = matching 327
```

(The C reader takes the trace on **stdin**, not as an argument; a path argument is rejected with
`input does not start with HOLTrace 1`. That is an invocation detail, not a defect.) This validates the
installation, not our derivation.

## 3. The first independent check of a Tekmerion artefact

lrat-trim on the project's own certificate (`.bench/c62/work/31bc7c39….{cnf,lrat}`):

```
s VERIFIED
c checked 1149 clauses 368742 per second
c resolved 3765 clauses 3.28 per checked clause
c assigned 2615 literals 2.28 per checked clause
c maximum-resident-set-size of 6 MB
```

Exit 20 (lrat-trim's success code), CNF 29,595 clauses, 8,438 additions trimmed to 1,149. This is an
**independent implementation** accepting a certificate the CSAT route produced. It verifies UNSAT of
the CNF, i.e. the SAT step the bridge consumes — **not** the HOL proof. Scope that sentence carefully
in any claim.

## 4. The target trace: not produced (yet)

The script traced is the same tactic script the printed proof runs
(`.bench/p0a/work/arm_neg_p25519.matched.ml`), in both bytecode and native builds. At the 2,700 s cap:

```
cap.sh: TIMEOUT after 2700s … rc=124
last line: 91,200,000 inference records;  MATCHED_LIB_AFTER never printed
peak RSS: 6.9 GB (bytecode) / 6.2 GB (native);  partial trace ~350 MB (deleted)
```

The library load had not finished, so the theorem was never reached. The overhead is per-inference
tracing, not RAM or disk. A 433 s diagnostic produced a 167 MB trace but the session errored
(`Const expects 3 argument(s)`), so it is not a valid derivation.

Cause found: the traced session includes the whole HOL Light base load and our support library; the
untraced session already reports 67,646,907 inferences before the task. Tracing therefore records tens
of millions of library inferences before the 688,058-inference task begins.

Two remedies, in order of preference:
1. **Mid-session start**: load the library, enable tracing only around the task, and restore in a
   same-library session. This should cut the trace to the task's ~0.69 M inferences; the open question
   is whether `holtrace_restore` accepts a trace whose library definitions are already present in the
   session.
2. **Full-session trace** with a 2.5 h budget, if (1) is rejected by the reader.

## 5. Verification performed by the orchestrator

```
ls .bench/kf01b/prefix/bin/            -> all six tools + lrat-trim
holtrace-verify < .bench/kf01b/prime/prime.50 -> verified … 91068 infs …
tail .bench/kf01b/lrat/run.out         -> s VERIFIED; checked 1149 clauses
git status --short                     -> empty
```

## 6. Not established

- No HOLTrace acceptance of `BIGNUM_NEG_P25519_CORRECT`; therefore **no head-to-head checker result yet**.
- The lrat-trim result is a SAT-certificate check, not a HOL-proof check.
- Candle, Metamath, Nanoda, Dedukti and Lambdapi check other logics; installing them would not check a
  HOL derivation without a translation, so they were not installed for this measurement.

## 8. Correction appended 2026-11-29 (append-only; nothing above is edited)

§6 grouped Candle with Metamath, Nanoda, Dedukti and Lambdapi as checking "other logics". That is wrong
for Candle: **Candle is a formally verified implementation of HOL Light** — the same logic — and is
directly relevant to the assurance objective. It needs proof interoperability, not a change of
foundation. The other four do check different foundations. Candle is now mandatory in the install
programme (`TODO` §LVIII.2.10), together with Metamath Zero, Metamath, Nanoda, Dedukti and Lambdapi.
