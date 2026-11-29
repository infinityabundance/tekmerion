# LIV — KF.01: no head-to-head yet; the blocker is exact, and the local baseline is labelled

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `776905c`; tree clean. Work under `.bench/kf01/`; `.bench/kf00/` and
  `.bench/ix87/` untouched.
- **Result:** **no independent checker is installed**, and none of the available ones can check a HOL
  derivation without a translation. The precise missing piece is the **HOLTrace `.50` writer and a
  trace**, not just the reader. The local comparison that is possible is between **different work**, and
  is reported as such.

## 1. Inventory (verbatim)

```
command -v holtrace holtrace-check candle cake-lpr lrat-trim metamath nanoda dedukti lambdapi -> (none)
find / -maxdepth 6 -iname '*holtrace*'                                                    -> (none)
/home/one/.cargo/.../candle-core-0.11.0.crate, candle-nn-0.11.0.crate                     -> Hugging Face Candle, not CakeML
```

`coqc` (Rocq/Coq 9.3.0) and `lean` exist, but neither checks a HOL derivation without a translation and
neither was used. **Network egress works** (`curl https://example.com` → `200`), so the blocker is
installation, not reachability: the IX.87 receipt already recorded `holtrace.cr.yp.to` serving 200 from
this machine. This receipt therefore does **not** claim HOLTrace is unavailable in principle.

## 2. What a same-derivation comparison requires (quoted)

- `format.html`: a `.50` file is *“a sequence of HOL Light proofs and theorems”*, first line
  `HOLTrace 1`, each subsequent line tagged; *“Ten of the inference tags are HOL Light's ten primitive
  inference rules.”* The unit is a **fully elaborated primitive derivation**, not a tactic script.
- `verify.html`: *“The recommended tools for verifying HOLTrace files are holtrace_restore and its
  variants”*; the readers are `holtrace-verify` (C, *“not necessarily safe to run on untrusted
  input”*), `holtrace-verify-simple`, and HolLean (`lake exe holtrace <file>.50`).
- `download.html`: a tarball from `holtrace.cr.yp.to` (saved release **20261122**) providing
  `holtrace_save` and the readers.
- **There is no `.50` exporter here.** `TacticTrace` records per-tactic JSON
  (`<tac>.json`), not a primitive-inference stream, and Tekmerion's `HLPROOF1` object is not HOLTrace v1.

So the missing set is: the tarball, a `holtrace_save`-instrumented HOL Light session at the pinned
kernel, and either a recorded `.50` for one of these derivations or a validated
`.hlpo → .50` converter plus its translation cost. A reader alone is insufficient.

## 3. The strongest legitimate local comparison — **different work**

**Label: HOL Light executes the tactic script (constructing the derivation); Tekmerion replays a
recorded derivation. The ratios below are not a checker-vs-checker result.**

| op | Tek replay ms | Tek RSS KB | Tek live nodes | object bytes | HOL `Running time` | HOL group RSS KB | HOL peak VmHWM KB | answer bytes |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| add | 1,064 | 64,204 | 3,049 | 33,757,584 | 27 s | 1,732,196 | 1,644,136 | 161,914 |
| sub | 257 | 22,520 | 2,221 | 6,540,309 | 24 s | 1,850,692 | 1,662,236 | 181,554 |
| neg | 218 | 20,148 | 1,645 | 5,401,044 | 24 s | 1,739,848 | 1,641,376 | 157,460 |

Ratios: time **25.38× / 93.39× / 110.09×**; group RSS **26.98× / 82.18× / 86.35×**; input bytes
**208.49× / 36.02× / 34.30×**. Translation cost: **not applicable** — there is no converter.

Statement identity that *was* checked:

- the theorem name is the same in the KF.00 JSON, the `.hlpo` header and
  `val BIGNUM_…_CORRECT : thm`;
- the source goal text is byte-identical after whitespace normalisation;
- both runs end at the same inference counter (add 70,689,913; sub 68,571,639; neg 68,375,525), and
  KF.00's `inference_delta` equals the p0a `MATCHED_L7 + MATCHED_TASK` exactly;
- the HOL side prints `STATEMENT_OK … aconv=1 hyps=0 axioms=3`.

Not checked, and not claimed: digest-level agreement between the KF.00 `statement_digest` and the HOL
statement — they are different kinds of object.

## 4. Trust assumptions

- **HOL Light**: its kernel is the trusted base; OCaml, the compiler and the runtime are unverified.
- **Tekmerion native**: **not proved sound** (`XVII.B5`, `G1–G3` open). It is an independent
  implementation, not a verified one.
- Neither side is a verified checker, so even a head-to-head would not be an assurance comparison.

## 5. Verdict and the exact next step

KF.01 as specified (same derivation, two checkers) is **not done**. The smallest next step is
`KF.01b`: fetch the `holtrace-20261122` tarball, install `holtrace_save` into a scratch HOL Light at the
pinned kernel, record a `.50` trace for one of the three derivations, and run both readers twice.
That is a separate, approved network-and-build task; it was out of this brief's scope.

## 6. Disclosure of an unintended side effect

`lean --version` caused `elan` to download and install **Lean 4.36.0** into
`/home/one/.elan/toolchains/`. It produced no measurement and is not used. Recorded here because the
environment changed.

## 7. Not established

- No independent comparison, no translation cost, no assurance comparison.
- The 25–110× ratios are between different work and must never be quoted as checker superiority.
