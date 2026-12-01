# Decision — the Lean checker is the trusted path

- **Status:** decided (not a plan)
- **Date:** 2026-12-01
- **Scope:** how a TNPS certificate is judged authoritative for this repository
- **Companions:** `07-ASSURANCE-FRONTIER.md` (dimensions 1, 2, 8),
  `receipts/rv50-51-bridge-and-enforcement.md` (the acceptance path this rests on),
  `receipts/rv21-sha256.md` (digests), `toolchains.lock.json` (pinned tools)

## Decision

If the Lean chain stays green, the **authoritative verdict** for a certificate is
the verdict of the **compiled Lean checker** (`Ale04.checkStr`, with
`checkStr_sound : checkStr s = some P → Valid P`). The Rust checker
(`src/native/check.rs`, `src/native/lrat.rs`, `src/native/bitblast.rs`) is a
**fast, untrusted pre-filter**: it may reject early to save work, but it never
confers authority.

A certificate **counts** — contributes to any claimed result — only when the
Lean checker accepts it. "The Rust checker accepted it" is not, by itself, a
result.

## Trust base

The verdict is trusted relative to, and only relative to:

1. **the Lean kernel** (the small type checker that admits the proofs
   `checkStr_sound` etc.);
2. **the Lean compiler** (`lean` → generate C → native), because the verdict is
   produced by *running* the compiled `checkStr`, and a faithful computation is
   assumed;
3. **the pinned toolchain** — Lean `4.29.1`, whose binary digest is recorded in
   `research/toolchains.lock.json`
   (`sha256 3e0d0d3d801675359f2d4cf9815bfdb417b20b92fdd9d48b3b14c95bbae28bbf`).

Two modelling facts bound what that verdict means:

- **SHA-256 is uninterpreted in the proofs.** `Sha256.lean` gives a real
  executable hash (`rv21`), and `G2More.digestBytes` is that function, but no
  theorem depends on SHA-256's cryptographic properties. Digests are an
  integrity/lookup convenience, not a proof premise.
- **Blob decoding is structural, after reading the file.** The checker reads the
  certificate text, decodes the CNF and LRAT blobs, and compares *clause lists*
  structurally against the production encoder's output (`encCnf`). It does not
  reason "the digest names these bytes, therefore …"; the equality is on the
  decoded structure.

This is deliberately the whole of the TCB. `rustc`, `cargo`, the Rust checker,
and the fixtures are **outside** it for the purpose of an authoritative verdict.

## What this does and does not buy

**Buys:** it removes **Rust refinement (G3 / ALE.09) from the trust-critical
path.** We no longer need "the Rust encoder equals the model" to trust an
accepted certificate; we need only that the *Lean* checker accepted it, and the
Lean chain is machine-checked. The two real fixtures are accepted by
`Ale04.checkStr` and return their propositions
(`add_comm_8` → `eq 8 (add x y) (add y x)`; `sub_add_64` →
`eq 64 (sub (add x y) y) x`), with the production encoder on the acceptance path
(RV.50/RV.51).

**Does not buy:** machine-code-level assurance comparable to **cake_lpr**.
cake_lpr is a verified checker whose correctness is carried down to the
executable (CakeML); here the guarantee stops at "the Lean compiler faithfully
executes a function we proved sound", not at a refinement to native machine
code. Compiler faithfulness and kernel soundness are *assumed*, not proved in
this repository. Nor does it buy any statement about the Rust binary's behaviour
that is not mediated by the Lean checker.

**Enforcement is not yet implemented, and this is the load-bearing gap.** The
decision says accepted verdicts *must* come from the Lean checker; that the
verdicts actually issued *do* come from it is a mechanism that must be built and
is not. Until it is, the decision is an authority rule that a human/process must
follow, not one the tooling enforces. (See prerequisites.)

## Prerequisites

| Prerequisite | State | Note |
|---|---|---|
| Compiled checker executable (takes a certificate path, prints a verdict) | **OPEN** | No standalone `main`/executable exists. Verdicts are currently produced by compiling a Lean module whose `#eval` prints `Ale04.checkStr`'s result; the RV.53 freeze does this for the two committed fixtures. A path-argument binary is not built. |
| Pinned toolchain digest in `research/toolchains.lock.json` | **DONE** | `lean` 4.29.1 recorded with `sha256 3e0d0d…a28bbf` and a compile probe over the chain. |
| CI target that produces the verdict | **DONE for the committed fixtures** (RV.53) | `.github/workflows/ci.yml` `freeze:` job runs `tests/freeze_milestone1.sh`, which rebuilds the chain from source, checks axiom/proof hygiene, and requires `Ale04.checkStr` to accept **both** fixtures (`RESULT PASS`/`FAIL`). General per-certificate verdicts in CI remain **OPEN**. |
| Stated compiler-trust assumption | **DONE** | Stated above (trust base, items 1–3). |

The two **OPEN** rows are exactly what stands between "an authority rule" and an
enforced one; neither is claimed done.

## Alternatives considered and rejected for now

1. **Finish G3 (Rust refinement) first.** Rejected: it puts `rustc`/the Rust
   binary in the TCB and delays any authoritative verdict on the existing
   fixtures. Refinement is still worth doing (ALE.09), but it is no longer on the
   critical path to *authority* — a certificate accepted by the Lean checker is
   already accounted for. Deferring G3 is the point of this decision, not an
   oversight.

2. **Dual-checking: require both checkers to agree, and treat agreement as the
   authority.** Rejected **as an authority rule** — it enlarges the TCB (a
   disagreement would have no principled resolution) and makes the Rust
   implementation a co-authority it has not earned. **Kept as a testing rule:**
   running both and *reporting* disagreement is valuable as a regression signal
   (it would expose exactly a G3/ALE.09 divergence), but a disagreement never
   downgrades a Lean acceptance; it only flags a Rust bug or a model drift to
   investigate.

## Consequences

- Any claim of the form "certificate X is valid" must cite `Ale04.checkStr`
  acceptance, not the Rust checker.
- Byte-equality with fixtures (`ProdEnc`'s `#eval`) remains *evidence about the
  model*, not authority; it is subordinate to the Lean verdict.
- The `07` dimension "Kernel soundness to executable" should be read as: kernel
  soundness is proved in Lean; the *executable* rung is higher than where
  Tekmerion stands, because a standalone verified/compiled checker executable is
  still OPEN.
