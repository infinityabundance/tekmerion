# XCII.337 — read-only design of Pilot B: a clean, disjoint blind experiment

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `3da7e02` (`XCII.336: audit name/task-id dispatch and plan the structural replacement`).
- **Tickets:** T11.54.5.1 (freeze Pilot B), T11.54.5.2 (stratum gates), T11.54.5.3 (prospective timestamped test).
- **Scope:** **read-only design.** No `cargo`, no HOL, no `tools/cap.sh`, no capture, no
  engine run, no sealed probe. Tools used: `git`, `grep`, `sed`, `ls`, `wc`, `free`,
  `python3` on the committed files named below, and `llvm-objdump` (object text only) for
  stratum classification.
- **No-probe rule:** no file under `research/sealed/queries/` was opened, no sealed target's
  query or proof was read, and **no Pilot B candidate's upstream `.ml` was opened.** The
  object bytes were disassembled only to assign a structural stratum; the upstream proof text
  was never read.
- **Result in one line:** of the 230 candidates, 135 are disjoint at the op/family token level;
  68 of those are arithmetic or p-curve field siblings (family transfer, not blind), leaving
  **67** symmetric/PQC candidates, **65** after removing the `tomont` family; the blind pool is
  **S1 = 1, S2 = 10, S3 = 54, S4 = 0**. A 12-target Pilot B is proposed in §4. It **cannot run
  yet**: the §13 dry-run gate is open for S1, S2 and S3 (§8).

---

## 0. Resource state (verbatim at task start)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          78          36           0          10          47
Swap:            125          84          40
```

The brief stated ~14 GB available; the measured value is **47 GB available**, above the
AGENTS §7a gate of `3 × 12 GB = 36 GB`. This discrepancy is recorded rather than hidden. The
task is still read-only by instruction, so **no allocating command was run**:
`cargo test`, HOL, `tools/cap.sh` and every capture were skipped regardless of the headroom.

---

## 1. The candidate set (reconstructed from the frozen manifest)

`research/sealed/targets.json` is the frozen selector output. Its `candidate_count` is 230
(`arm` 122, `x86` 108) and it carries the full candidate set as `exclusions` (218) plus
`targets` (12). Reconstructed and checked:

```
candidates 230 {'arm': 122, 'x86': 108}
n exclusions 218   n targets 12
exclusion reasons: arch_quota_full 206, duplicate_op_family 12
combined 230 distinct tasks 230
```

The source ledger is `research/axis-a/coverage.csv` (898 rows: 255 `official_accepted`,
642 `unsupported`, 1 `superseded`). The frozen selection rule
(`research/sealed/targets.json` → `selection_rule`) excludes every accepted row, every
`touched_ops` member and every row without a local object; 898 − 230 = **668** rows are
filtered out before the census starts.

**Pilot A's ops** are the 11 distinct ops of the 12 sealed targets
(`research/sealed/endpoint.json` → `per_target`):
`amontredc, cdiv, cmnegadd, cmod, divmod10, kmul, ksqr, modexp, montifier, montredc,
muladd10` (`cdiv` appears twice, `arm` and `x86`).

**Development-analogue list (verified, not guessed).** The brief's list is grounded in three
committed sources, not inferred from prose:

- `research/axis-a/coverage.csv`: the accepted ops/families (the closed rows).
- `research/sealed/targets.json` → `touched_ops` (66 ops with construction or non-empty
  solver/provenance, derived by the selector).
- `research/sealed/freeze-epoch-evidence.json` → `op_mentions` (freeze-epoch receipt mention
  counts; used only to show scale, never as an exclusion by itself).

Every op the brief names is present as accepted work and/or in `touched_ops`. The
freeze-epoch `op_mentions` (committed before this task, XCII.218) shows the scale of the
developed routes against the disjoint primitives:

| dev analogue | freeze-epoch mentions | basis |
|---|---:|---|
| `add` / `sub` / `neg` / `double` / `triple` / `half` | 473 / 406 / 286 / 78 / 51 / 76 | accepted rows + `touched_ops` |
| `mul` / `sqr` / `montmul` / `montsqr` | 115 / 58 / 36 / 29 | accepted rows + `touched_ops` |
| `madd` / `muladd10` | 120 / 1 | accepted row (`madd`), Pilot A (`muladd10`), XCII.324/327 |
| `divmod10` / `cdiv` / `cdiv_exact` | 1 / 2 / absent | Pilot A and XCII.331 analogues |
| `amontredc` / `montredc` / `montifier` | 1 / 2 / 2 | Pilot A ops |
| `cmod` / `cmnegadd` / `kmul` / `ksqr` / `modexp` | 2 / 1 / 1 / 1 / 1 | Pilot A ops |
| `word` / `copy` / `eq,ge,gt,le,lt` | 271 / 97 / 135,27,14,61,98 | accepted families |
| **disjoint** `aes` / `sha3` / `mldsa` / `mlkem` | **5 / 3 / 6 / 6** | no accepted/touched behaviour; `ntt`, `intt`, `basemul`, … are absent |

The point is not a threshold: mention counts are an ordering signal, never an exclusion by
themselves. The exclusions are the accepted rows, `touched_ops` and the named dev ops.

The list is therefore **not** extended by guessing. Two operation families are added for a
conservative reason explained in §2: `tomont` (in `touched_ops`, 6 mentions) and the
arithmetic/p-curve siblings `amontsqr` (3), `cmadd` (4), `demont` (3), `negmodinv` (9),
`sqrt` (4), `edwards25519` (5).

---

## 2. Disjointness census

A candidate is **token-disjoint** when its `op` is not a Pilot A op, not a named development
op, and its `family` is not an accepted family. Applied mechanically to all 230 candidates:

```
candidates 230
token-disjoint 135  by arch {'arm': 75, 'x86': 60}
token-disjoint by stratum {'S1': 3, 'S2': 11, 'S3': 83, 'S4': 38}
```

The **95 removed** by the named rules break down as:

```
removed 95 {('accepted-family',): 66, ('pilotA-op',): 29}
pilotA-op candidates: amontredc 2, cdiv 4, cmnegadd 2, cmod 2, divmod10 2, kmul 6,
                      ksqr 3, modexp 2, montifier 2, montredc 2, muladd10 2
accepted-family candidates: p25519 12, p256 14, p256_alt 1, p256k1 2, p384 14,
                            p384_alt 1, p521 8, sm2 14
```

(The accepted-family row catches `inv` (30), `montinv` (18), p-curve `demont` (12) and
p-curve `sqrt` (6): their families are already closed by accepted rows.)

### 2.1 Token-disjoint is not the same as blind

The 135 include operations whose *route* is a sibling of a developed analogue. They are
disjoint by spelling but not by exposure. They are removed and labelled:

| op | tasks | strata | why it is not blind | label |
|---|---:|---|---|---|
| `amontsqr` | 2 | S3 | same Montgomery-square route as the developed `montsqr`/`amontmul` | family transfer |
| `cmadd` | 2 | S3 | same multiple-loop conditional-add shape as `cmnegadd`; XCII.331 names `x86.bignum_cmadd` as the exposed `cmnegadd` analogue | family transfer |
| `demont` | 2 | S3 | de-Montgomery conversion; `deamont` and `tomont` are in `touched_ops` | family transfer |
| `negmodinv` | 2 | S3 | modular inverse variant of the developed `modinv` | family transfer |
| `sqrt` | 6 | S4 | modular square root on p25519; p25519 field add/mul/sqr are accepted | p-curve field transfer |
| `edwards25519` | 54 | S1 2, S3 20, S4 32 | curve point ops over the p25519 field whose arithmetic is accepted; freezes as `unsupported` but is not an independent operation family | p-curve field transfer |

```
sibling removals 68 {'S1': 2, 'S3': 28, 'S4': 38}
  amontsqr 2, cmadd 2, demont 2, negmodinv 2, sqrt 6, edwards25519 54
```

### 2.2 The blind pool

After the sibling removals the token-disjoint set collapses to the symmetric and PQ
primitives:

```
blind core (aes/sha3/mldsa/mlkem) 67  {'S1': 1, 'S2': 11, 'S3': 55}
```

One family is then removed because it names an operation already in `touched_ops`:
`mlkem`/`tomont` (2 tasks: S2 1, S3 1), since the `tomont` operation is developed and excluded
from the candidate pool for that reason.

```
blind pool after tomont 65  {'S1': 1, 'S2': 10, 'S3': 54, 'S4': 0}
  aes   {'S3': 13}
  mldsa {'S2': 6, 'S3': 16}
  mlkem {'S1': 1, 'S2': 4, 'S3': 15}
  sha3  {'S3': 10}
```

A final adjacency flag (kept in the pool but marked) covers 7 candidates whose family is
serialization/modular-reduction-adjacent to accepted work (`reduce` 3, `tobytes` 2,
`frombytes` 1, `unpack` 1): they are **mechanically disjoint** (no `reduce/tobytes/frombytes/
unpack` row is accepted or in `touched_ops`) but should be treated as lower-confidence if a
reviewer wants zero adjacency.

```
adjacency-flagged 7  {'S2': 2, 'S3': 5}
strict-clean      58  {'S1': 1, 'S2': 8, 'S3': 49}
```

**Strata are thin at the ends.** The blind pool has **S1 = 1** (x86 `mlkem_mulcache_compute`,
61 straight-line instructions) and **S4 = 0**; S2 = 10 and S3 = 54 carry it. This is the
honest shape of a clean Pilot B: the only operations untouched by the arithmetic development
are PQC and symmetric primitives, which the structural classifier places overwhelmingly in
S3, with no call-heavy (S4) candidate. A construction-negative result is therefore a likely
outcome and must be reported as such (§7).

**If a stratum needs a fallback.** Where the blind pool is too thin (S1, S4), the least-
contaminated alternative is the arithmetic sibling set — `amontsqr`, `cmadd`, `demont` (S3)
and `sqrt`/`edwards25519` (S1/S4) — used **only** as a labelled *family-transfer* probe, never
as a blind claim. The label is mandatory in every table: "family transfer, not blind."

---

## 3. Per-stratum disjoint-candidate counts (requested form)

| stratum | token-disjoint (135) | − sibling/field (68) | − `tomont` (2) | blind pool (65) | strict-clean (58) |
|---|---:|---:|---:|---:|---:|
| S1 | 3 | 2 | 0 | **1** | 1 |
| S2 | 11 | 0 | 1 | **10** | 8 |
| S3 | 83 | 28 | 1 | **54** | 49 |
| S4 | 38 | 38 | 0 | **0** | 0 |
| total | 135 | 68 | 2 | **65** | 58 |

The counts are reproduced by the script in §9. Stratum assignment uses the repository's own
classifier (`tools/classify_sealed_targets.py`: `disassemble → parse_disassembly →
candidate_loops → nesting → classify_shape → assign_stratum`), applied to the local
git-ignored objects under `.bench/s2n-bignum/`. It is a structural heuristic, not a proof.
The objects are **not committed**, so the classification reproduces only where the bench is
present; the candidate identities and all token-level disjointness counts reproduce from the
committed manifest and ledger alone.

---

## 4. Proposed Pilot B target set (12)

Twelve targets, six per architecture, drawn only from the blind pool. No target's op or
family appears in Pilot A, in the accepted rows, in the development-analogue list, or in
`touched_ops`. All twelve are in the strict-clean (58) subset; none is adjacency-flagged.

| # | stratum | arch | op | family | task | object (local) | disjoint because |
|---:|---|---|---|---|---|---|---|
| 1 | S1 | x86 | `mlkem` | `mulcache_compute` | `x86.mlkem_mulcache_compute.MLKEM_MULCACHE_COMPUTE_CORRECT` | `.bench/s2n-bignum/x86/mlkem/mlkem_mulcache_compute.o` | ML-KEM mulcache; op/family absent from Pilot A/accepted/dev |
| 2 | S2 | arm | `mldsa` | `pointwise` | `arm.mldsa_pointwise.MLDSA_POINTWISE_CORRECT` | `.bench/s2n-bignum/arm/mldsa/mldsa_pointwise.o` | ML-DSA pointwise; disjoint |
| 3 | S2 | x86 | `mldsa` | `pointwise_acc_l4` | `x86.mldsa_pointwise_acc_l4.MLDSA_POINTWISE_ACC_L4_CORRECT` | `.bench/s2n-bignum/x86/mldsa/mldsa_pointwise_acc_l4.o` | ML-DSA pointwise-accumulate l=4; disjoint |
| 4 | S2 | arm | `mldsa` | `poly_use_hint_32` | `arm.mldsa_poly_use_hint_32.MLDSA_USE_HINT_32_CORRECT` | `.bench/s2n-bignum/arm/mldsa/mldsa_poly_use_hint_32.o` | ML-DSA hint; disjoint |
| 5 | S2 | arm | `mldsa` | `poly_use_hint_88` | `arm.mldsa_poly_use_hint_88.MLDSA_USE_HINT_88_CORRECT` | `.bench/s2n-bignum/arm/mldsa/mldsa_poly_use_hint_88.o` | ML-DSA hint; disjoint |
| 6 | S2 | x86 | `mlkem` | `rej_uniform_VARIABLE_TIME` | `x86.mlkem_rej_uniform_VARIABLE_TIME.MLKEM_REJ_UNIFORM_CORRECT` | `.bench/s2n-bignum/x86/mlkem/mlkem_rej_uniform_VARIABLE_TIME.o` | ML-KEM rejection sampling; disjoint |
| 7 | S3 | arm | `aes` | `xts_decrypt` | `arm.aes_xts_decrypt.AES_XTS_DECRYPT_CORRECT` | `.bench/s2n-bignum/arm/aes-xts/aes_xts_decrypt.o` | AES-XTS; symmetric cipher, no arithmetic route |
| 8 | S3 | x86 | `sha3` | `keccak_f1600` | `x86.sha3_keccak_f1600.SHA3_KECCAK_F1600_CORRECT` | `.bench/s2n-bignum/x86/sha3/sha3_keccak_f1600.o` | Keccak permutation; disjoint |
| 9 | S3 | arm | `mldsa` | `ntt` | `arm.mldsa_ntt.MLDSA_NTT_CORRECT` | `.bench/s2n-bignum/arm/mldsa/mldsa_ntt.o` | ML-DSA NTT; disjoint |
| 10 | S3 | x86 | `mldsa` | `intt` | `x86.mldsa_intt.MLDSA_INTT_CORRECT` | `.bench/s2n-bignum/x86/mldsa/mldsa_intt.o` | ML-DSA inverse NTT; disjoint |
| 11 | S3 | x86 | `mlkem` | `basemul_k3` | `x86.mlkem_basemul_k3.MLKEM_BASEMUL_K3_CORRECT` | `.bench/s2n-bignum/x86/mlkem/mlkem_basemul_k3.o` | ML-KEM base multiply; disjoint |
| 12 | S3 | arm | `mldsa` | `pointwise_acc_l5` | `arm.mldsa_pointwise_acc_l5.MLDSA_POINTWISE_ACC_L5_CORRECT` | `.bench/s2n-bignum/arm/mldsa/mldsa_pointwise_acc_l5.o` | ML-DSA pointwise-accumulate l=5; disjoint |

- **Size:** 12 (6 arm / 6 x86; S1 1, S2 5, S3 6). This is not "the largest possible" (65
  exist); it is a 12-target set mirroring Pilot A's size, with both architectures and the
  available strata. If the reviewer prefers maximum independence, the set can be reduced to
  one target per semantic family (e.g. drop #3 and #12, which share the pointwise-multiply
  shape with #2) — the exact size is a design choice, not a claim.
- **Why no S4:** the blind pool has zero S4 targets. Calling a PQC routine "call-heavy" would
  require the composition rule that does not exist; none of the 65 is classified call-heavy.
- **Canonical tasks:** for object-sharing theorem variants (`aes_xts_decrypt` has seven
  `…_CORRECT` variants on one object) the canonical/main theorem is listed; the freeze may
  use any one variant, but each target occupies one line.

---

## 5. Manifest and freeze plan

### 5.1 File and schema

The frozen manifest is `research/sealed/pilot-b-targets.json`. It must be consumable by
`tools/sealed_bench.py`, so its `tasks` conform to the §4 schema of
`research/protocols/tekmerion-sealed.md` (`load_manifest` validates these fields and tolerates
extra keys):

```json
{
  "protocol": "tekmerion-sealed",
  "version": 1,
  "synthetic": false,
  "kind": "pilot-b",
  "candidate_count": 65,
  "selector": "tools/select_pilot_b_targets.py",
  "selection_rule": {
    "candidate_source": "research/sealed/targets.json (exclusions + targets)",
    "accept_op_in": ["aes", "sha3", "mldsa", "mlkem"],
    "reject_family": ["tomont"],
    "reject_if_touched": "op in touched_ops or op/family in coverage official_accepted",
    "unique_family": true,
    "per_arch_cap": 6
  },
  "exclusions": [
    {"task": "…", "arch": "…", "op": "…", "family": "…",
     "excluded_reason": "pilot_a_op | accepted_family | dev_analogue_sibling | touched_op",
     "label": "not blind | family transfer | p-curve field transfer"}
  ],
  "tasks": [
    {
      "task": "<arch>.<routine>.<THEOREM>",
      "arch": "arm | x86",
      "op": "…", "family": "…", "stratum": "S1|S2|S3|S4",
      "object_path": "…", "object_sha256": "<64 hex>",
      "statement_path": "…", "statement_sha256": "<64 hex>",
      "status": "valid | invalid_binary | invalid_spec",
      "validation_proof_path": "… or null",
      "disjointness": {"pilot_a": false, "accepted": false, "dev_analogue": false}
    }
  ]
}
```

`synthetic` must be `false`; no task id is `synthetic.*`. `validation_proof_path` names the
withheld upstream proof; it is hashed into the manifest but never copied into the construction
path (protocol §5–6). The `object_sha256`/`statement_sha256` are recomputed by the harness
before any engine starts; a mismatch aborts the whole run.

### 5.2 Freeze order (the freeze itself is build-gated; this is only the plan)

1. **Freeze the engine first.** Build/capture is gated by AGENTS §7a and is **not** performed
   here. The freeze records the digests of the engine binaries, the HOL Light library and the
   entry point, plus a commit and a timestamp — the pattern already used by
   `tools/freeze_sealed_engine.py` and `research/sealed/frozen.json` (current frozen engine:
   `emit` `91c72a2b…`, `emit_x86` `0b867ff4…`, generated by `tools/freeze_sealed_engine.py`).
   This is the prospective-test idea (T11.54.5.3): the engine is tagged, hashed and
   timestamped **before** any Pilot B construction.
2. **Then select and commit the manifest.** Run `tools/select_pilot_b_targets.py` (to be
   written at freeze time) over the frozen candidate set and commit
   `research/sealed/pilot-b-targets.json`. The selector must be deterministic and sorted.
3. **Compute the manifest digest from the committed file** (not from an in-memory object):
   `sha256sum research/sealed/pilot-b-targets.json`.
4. **Write `research/sealed/pilot-b-endpoint.json`** with, at minimum:
   `manifest_path`, `manifest_sha256` (step 3), `engine` (binary/HOL digests and tag),
   `freeze_commit`, `freeze_timestamp`, the per-stratum counts, and the pre-registered
   target list. The manifest digest is thus bound to the endpoint exactly as
   `research/sealed/endpoint.json` binds `4437f90f…` to `targets.json`.
5. **Commit and verify:** re-read the committed manifest, recompute the digest, and abort if
   it differs from step 3. Then, and only then, run the registered experiment.

No manifest is created, no digest is computed and no engine is frozen by this receipt.

---

## 6. Binding protocol for Pilot B

1. **No construction attempt before the registered run.** No engine invocation may be pointed
   at a Pilot B target (or its object/specification) before the registered run. "Construction
   attempt" includes using a refusal diagnostic to choose development work (protocol §13).
2. **No reading beyond the approved specification.** The target's query, upstream proof and
   any pre-proved equivalent stay withheld. Only the object bytes and the approved
   specification reach the engine. §13's probe-exposure disclosure applies from Pilot B's
   first commit; the XCII.273/274/278/279 probes touched only the 12 sealed (Pilot A)
   objects/specifications, never a Pilot B op.
3. **Frozen engine, tagged and timestamped.** The engine and library hashes are recorded and
   time-stamped before the run (the prospective-test idea, §5.2/T11.54.5.3). Per-target edits
   are forbidden; an edit invalidates the run.
4. **Every task is reported, including refusals.** No target is dropped after seeing an
   outcome. `proved`/`refused`/`crashed` are kept distinct (protocol §7); a `crashed` outcome
   is not a counterexample.
5. **Construction level is reported per obligation** as one of
   `discovered` / `certified-template` / `templated` (XCII.332 `by_construction`).
6. **Endpoint.** The endpoint is the XCII.332 construction-split output. The primary causal
   column is **`discovered`**; `certified-template` and `templated` are reported but do not
   count as engine discovery. The pre-registered `strict_certified_invariant_count`
   (`research/sealed/endpoint.json`) is unchanged; Pilot B adds the split, it does not
   redefine the metric.
7. **No retries and no tuning.** A cap that fires is a result (`capped`), not a retry
   (AGENTS §7a). One registered pass; every failed attempt counted.

---

## 7. What Pilot B can and cannot claim

**Can claim (if executed under the frozen engine with no target-specific edits):**

- A **blind Pass@1** result on 12 targets whose op/family has no accepted row, is absent from
  `touched_ops` and the development-analogue list, and is under the no-probe rule from Pilot
  B's first commit — the L2 condition protocol §14 says Pilot A fails for `muladd10`.
- A per-obligation construction split with `discovered` as the causal column, including a
  truthful **zero** if no invariant is discovered.
- Refusals, crashes and capped runs as first-class outcomes. A 0/12 result is a valid,
  reportable blind result, not a failure to be re-framed.

**Cannot claim:**

- **Frontier superiority.** That needs a matched baseline, at equal budget. Name the arms and
  the budget:
  - **`TEKMERION_DSFB_BASELINE`** — the same frozen capture with the certificate/discovery
    path withheld (`research/sealed/endpoint.json` → `baseline_arm`,
    `budget_equals_primary: true`). This is the primary matched baseline.
  - **A0** (one attempt, no feedback) and **A1** (five attempts with checker feedback) from
    `research/02-EXPERIMENTS.md` are the published-class reproduction arms; **A2**
    (certificate tactics) and **A4/A5** (step-level) are the isolation arms. These require
    model credentials and are **F4-blocked** (`research/protocols/fc-pivot-preregistration.md`
    §F4); they cannot be run here and must not be simulated.
  - **Budget:** the primary endpoint is kernel-accepted/certified invariants per **fixed
    compute budget** — same kernel-call and wall-clock budget across arms, every failed
    attempt included, one pass per target, `tools/cap.sh` capped at 12 G per invocation,
    one target at a time. No arm may be compared at a different budget or attempt count.
- **Independent-synthesis superiority over Pilot A.** Pilot B is the clean experiment; Pilot A
  remains "exposure-disclosed" (protocol §14). They are reported side by side, never merged
  (T11.54.5.4).
- **Generality from 12 targets.** The claim is scoped to this manifest, engine version and
  budget.

---

## 8. The dry-run prerequisite (Pilot B is currently blocked)

Protocol §13: the pilot may run only when, **for each targeted stratum**, an exposed analogue
has an observed `strict-closed` certificate in a certificate ledger **and** its noop control
has a `strict-failed` record (`tools/strict_endpoint.py` control rule; exit 3 otherwise).
Pilot B targets S1, S2 and S3, so all three gates must pass.

| stratum | exposed analogue + observed strict ledger | control fires | gate |
|---|---|---|---|
| S1 | none committed. XCII.263 demonstrates strict on `arm.bignum_add` (a variable-length add loop, hence an S2-shaped obligation, not S1), and `research/sealed/dryrun/` contains no S1 ledger | not recorded as a ledger | **OPEN** |
| S2 | `x86.bignum_muladd10` only (`research/sealed/dryrun/x86.bignum_muladd10.{strict,noop}.observed.json`, 6/6 records, XCII.323) | yes | **OPEN** — XCII.333/§14: the same-op `muladd10` form pass does **not** satisfy the S2 gate for a sealed op; S2 must be re-passed on a **different op** (T11.54.1.3) |
| S3 | none committed (`xcii331` recommends `arm.bignum_montredc`; not run) | — | **OPEN** |
| S4 | not targeted (blind pool has 0 S4) | — | n/a |

**Consequence:** Pilot B may be *designed and frozen* now (§4–§5), but it **may not run** until
S1, S2 and S3 each have an exposed analogue with an observed strict ledger and a firing
control. A run before that gate is a guaranteed zero by construction and must not be reported
as a result. Note also that the analogue gate demonstrates *endpoint reachability per stratum*;
it does not demonstrate a route for the PQC/symmetric operations, so a blind construction on
those ops remains genuinely open.

---

## 9. Reproduction

All commands are read-only and run from `/mnt/1tb_kingston/Tekmerion`. The census script (the
one that produced §2–§4) is:

```python
import json, csv, glob, importlib.util
from collections import Counter
spec = importlib.util.spec_from_file_location("cl", "tools/classify_sealed_targets.py")
m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)

d = json.load(open("research/sealed/targets.json"))
cands = d["exclusions"] + d["targets"]
rows = list(csv.DictReader(open("research/axis-a/coverage.csv")))
acc = [r for r in rows if r["status"] == "official_accepted"]
acc_fams = {r["family"] for r in acc if r["family"]}
pilotA = {c["op"] for c in d["targets"]}
dev = set("add sub neg double triple half mul sqr montmul montsqr madd muladd10 "
          "divmod10 cdiv cdiv_exact amontredc montredc montifier cmod cmnegadd "
          "kmul ksqr modexp word copy eq ge gt le lt".split())

def bd(subset):
    return dict(sorted(Counter(cls(c["arch"], c["task"].split(".")[1]) for c in subset).items()))
cache = {}
def cls(arch, routine):
    k = (arch, routine)
    if k in cache: return cache[k]
    p = glob.glob(f".bench/s2n-bignum/{arch}/**/{routine}.o", recursive=True)[0]
    ins, _ = m.parse_disassembly(m.disassemble(p, "llvm-objdump", arch), arch)
    loops = m.candidate_loops(ins, arch); nested, _ = m.nesting(loops)
    calls = sum(1 for i in ins if m.is_call(i.mnemonic, arch))
    shape = m.classify_shape(len(ins), len(loops), nested, calls)
    large = len(ins) >= m.LARGE_INSTRUCTION_THRESHOLD
    cache[k] = m.assign_stratum(shape, large)
    return cache[k]

print("candidates", len(cands), dict(Counter(c["arch"] for c in cands)))
strict = [c for c in cands if c["op"] not in pilotA and c["op"] not in dev
          and (not c["family"] or c["family"] not in acc_fams)]
print("token-disjoint", len(strict), bd(strict))
sib = {"amontsqr", "cmadd", "demont", "negmodinv", "sqrt", "edwards25519"}
sibs = [c for c in strict if c["op"] in sib]
print("sibling removals", len(sibs), bd(sibs), dict(sorted(Counter(c["op"] for c in sibs).items())))
core = [c for c in strict if c["op"] in {"aes", "sha3", "mldsa", "mlkem"}]
print("blind core (aes/sha3/mldsa/mlkem)", len(core), bd(core))
tom = [c for c in core if c["family"] == "tomont"]
print("tomont removal", len(tom), bd(tom))
pool = [c for c in core if c["family"] != "tomont"]
print("blind pool after tomont", len(pool), bd(pool))
adj = {"reduce", "tobytes", "frombytes", "unpack"}
flagged = [c for c in pool if c["family"] in adj]
print("adjacency-flagged", len(flagged), bd(flagged))
clean = [c for c in pool if c["family"] not in adj]
print("strict-clean", len(clean), bd(clean))
```

Verbatim decisive output (actual run):

```
candidates 230 {'arm': 122, 'x86': 108}
token-disjoint 135 {'S1': 3, 'S2': 11, 'S3': 83, 'S4': 38}
sibling removals 68 {'S1': 2, 'S3': 28, 'S4': 38} {'amontsqr': 2, 'cmadd': 2, 'demont': 2, 'edwards25519': 54, 'negmodinv': 2, 'sqrt': 6}
blind core (aes/sha3/mldsa/mlkem) 67 {'S1': 1, 'S2': 11, 'S3': 55}
tomont removal 2 {'S2': 1, 'S3': 1}
blind pool after tomont 65 {'S1': 1, 'S2': 10, 'S3': 54}
adjacency-flagged 7 {'S2': 2, 'S3': 5}
strict-clean 58 {'S1': 1, 'S2': 8, 'S3': 49}
```

Other inputs, unmodified: `research/sealed/endpoint.json` (12 target ids and strata),
`research/protocols/tekmerion-sealed.md` §13–§14, `research/receipts/xcii331-stratum-route-plan.md`
(exposed analogues), `research/receipts/xcii336-structural-dispatch-audit.md` (dispatch is by
name; Pilot B must be reachable from object+spec — the structural replacement is T11.54.3),
`research/receipts/xcii332-endpoint-by-construction.md` (the construction split),
`research/receipts/xcii323-strict-dryrun.md` and `research/receipts/xcii326-strict-ledger-honest.md`
(the only committed dry-run ledgers), `research/sealed/freeze-epoch-evidence.json`
(`touched_ops`/`op_mentions` provenance).

---

## 10. What this receipt does not do / does not claim

- It does **not** freeze, build, select, hash or run anything. No `pilot-b-targets.json` and
  no `pilot-b-endpoint.json` exists after this receipt.
- It does **not** edit `src/`, `tools/bridge.ml`, `BIGNUM_OPS`, any ledger CSV, any query or
  any proof.
- It does **not** read a sealed query/proof or any candidate's upstream `.ml`.
- It does **not** claim Pilot B is runnable: the §13 gate is open for S1, S2 and S3.
- It does **not** claim the PQC/symmetric operations are constructible by the frozen engine;
  the opposite is plausible, and a 0/12 blind result must be reported as such.
- Strata are structural (decoded instruction counts, candidate loops, calls), not proofs; the
  counts in §3 depend on the local `.bench` objects and will be recomputed at freeze from the
  committed selector output.
- The `amontsqr`/`cmadd`/`demont`/`negmodinv`/`sqrt`/`edwards25519` set is labelled
  **family transfer, not blind**; it is a fallback, not part of the blind claim.
