# tekmerion-discovery-001

An inspectable record of the first development instance of **residual-directed
inverse telescoping** on the `madd` case, shipped so an external researcher can
check what was known, what failed, what was discovered, and what the kernel
actually accepted — without trusting prose.

## What this is

- A **discovery artefact**: the naive invariant `F = Z − S` fails
  (`D_T F = W*C − B*W*C'`), and the engine discovers
  `I = Z + W*C − S` on the `ResidualMonomial` branch (`discovery/`).
- A **soundness record**: the stamped kernel, axiom mask, zero-hypothesis replay,
  and the prelude with its provenance and hashes (`SOUNDNESS.md`).
- A **protocol** for a sealed pilot that has **not** been run (`PROTOCOL.md`).
- A **manifest** of every file here, with computed SHA-256 and byte counts, plus
  the sealed artifact and snapshot identities (`manifest.json`).

## How to check it

From the repository root:

```sh
# 1. Re-run the decisive Rust probes (default: no HOL, no HOL rebuild).
sh tekmerion-discovery-001/reproduce.sh --skip-hol

# 2. Rebuild and verify the manifest (the second pass recomputes every hash).
python3 tekmerion-discovery-001/build_manifest.py
python3 tekmerion-discovery-001/build_manifest.py --verify

# 3. Optional: also run the sealed capture (3 G cap, inner timeout 1800).
sh tekmerion-discovery-001/reproduce.sh --hol

# 4. Cross-check the headline values by hand.
cat tekmerion-discovery-001/results/capture.json
tail -n +2 research/axis-a/coverage.csv | cut -d, -f5 | sort | uniq -c
sha256sum .bench/xcii185/final/emitted.tactic
```

`reproduce.sh --skip-hol` runs, through `tools/cap.sh 12G` and
`tools/mem_guard.sh`, these five probe binaries:
`xcii183_solver_completeness`, `xcii184_representation`, `xcii187_ablation`,
`xcii179_monomials_w`, `xcii181_exit_transport`. It exits non-zero if any probe
fails.

## The headline, in one paragraph

The engine discovers `I = Z + W*C − S` on the real decoded ARM `bignum_madd`
chain, and the kernel accepts the **four** exit obligations (init, back edge,
exactness, exit conservation). But the target is **not proved**: the final sealed
capture is `Residual` at **5** inner-loop subgoals, snapshot `c2865cfa…`
(25975 B), artifact `45a33956…` (400537 B), `verified_close:false`. Coverage
stays **253/898** (2 `superseded`, 643 `unsupported`). The discovered `W*C`
equals Harrison's hand-written term at
`.bench/s2n-bignum-bench/s2n-bignum/arm/proofs/bignum_madd.ml:128`, so `madd` is
**engineering, not blind-discovery evidence**, and **no advantage over prior art
is established**.

## What it does NOT claim

- The `madd` theorem is not proved; there is no evaluator `OK`.
- Coverage does not move (253/898); both `madd` rows stay `superseded`.
- `madd` is not blind discovery (the answer is in the trusted corpus).
- No advantage over prior art, no independent synthesis, no unseen-code
  generalisation, no causal DSFB advantage.
- The static-symbolic baseline was **not run** (`baselines/static-symbolic.md`).
- The sealed pilot was **not run**; `PROTOCOL.md` is a protocol.
- The execution environment is open (`hashed=13 unhashed=3`); no exhaustive
  closure is claimed.

See `CLAIMS.md` for the explicit list with `file:line` pointers.

## Directory map

| path | contents |
|---|---|
| `PROTOCOL.md` | the sealed pilot (T11.40.9.2): freeze, withholding, audited access, egress off, sealing order |
| `CLAIMS.md` | what is and is not claimed, with pointers |
| `SOUNDNESS.md` | the trust boundary: kernel, axiom mask, zero hyps, prelude, no `mk_thm` |
| `manifest.json` | `{path, sha256, bytes}` for every artefact + sealed artifact/snapshot hashes |
| `inputs/inputs.json` | task id, arch, object/query paths and SHA-256 (binaries not copied) |
| `semantic-certificates/` | derivation record, domain partition, solver report (probe dumps) |
| `discovery/` | initial invariant, residual history, discovered refinement, final proof |
| `baselines/` | the 2×2 ablation (A0–A3) and the static-symbolic arm (`not run`) |
| `results/` | the last capture outcome and the coverage/scoreboard record |
| `reproduce.sh` | runs the Rust probes; `--hol` adds the sealed capture |
| `build_manifest.py` | builds and verifies `manifest.json` |
