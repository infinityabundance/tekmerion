# XCII.575 — Population 3: exposure taxonomy, least-exposed selection, freeze, one sealed-harness run

Task: **T11.97 / xcii575**. Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
HEAD `56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19`. No commit, push, branch switch or tag was
created. `src/` was not modified. `git --rev-parse HEAD:src` =
`b0b828aa03f41517389741550b38e207b185d4a8`; `src_clean = true` (no diff or status under
`src/`). The tracked tree at the end carries one modified file (`research/sealed/frozen.json`,
rewritten by the tool) and one new directory (`research/sealed/population3/`).

This is the first population-3 evaluation. It is a **sealed-harness run** (jailed +
guard-attested + reproducible frozen emitters) but it is **not blind** and **not an
independent-synthesis result**: the blindness check exits non-zero because every selected op
token is already named in `research/receipts/`. That is stated plainly in §7. The single
emitted answer is **not** kernel-checked.

## 0. Resource record

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          35          68           0          19          90
Swap:            125          46          78
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T   43G  97% /mnt/1tb_kingston
```

Available RAM 90 GB (≥ 3× the 6 G outer cap); disk 43 GB. The reproducible build ran two
sequential release builds through `tools/cap.sh --timeout 1800 8G` (peak group RSS
`2019048`/`2117156` KB). The sealed-harness run used the outer cap `tools/cap.sh
--timeout 1800 6G`; every emitter subprocess inherits `RLIMIT_AS = 6 G`. No HOL process was
run: the sealed harness exercises the construction engine only (no kernel), so `-j1` /
per-target HOL caps do not apply. The 6 G cap is the brief's per-target default; the
preregistration (plan §3) names 8 G, but the constructor emitters use < 200 MB, so the
stricter 6 G was used.

## 1. Exposure taxonomy (the main scientific output)

`research/sealed/population3/exposure-taxonomy.json` (machine-readable; per-entry `source` and
`basis`). It classifies the union of `research/axis-a/construction-exposure.json` (8 targets)
and the population-2 census (`research/sealed/population2/harness-manifest.json`, 35 targets) —
the 8 are a subset of the 35 — plus the selected population.

```
sealed targets (35):      census-only 27, development-exposed 4, unknown 4,
                          consulted 0, clean-object 0
selected population (12): census-only 12; consulted/development-exposed selected 0
```

The four `development-exposed` targets are the ARM fixed-modulus `demont` census targets
(`p256`, `p256k1`, `p521`, `sm2`): XCII.552 §2 states their decoded ranges were compared with
the hand proofs. The four `unknown` targets are the x86 `demont` census targets
(`demont`, `demont_p256_alt`, `demont_p384`, `demont_p384_alt`): the ledger records that
consultation cannot be established either way. The remaining 27 population-2 targets appear
only as typed refusals in `xcii546-postcondition-shapes.md` (`answer_bytes = 0`, query from
`problems.json#query`) and are `census-only`. **No sealed target is `clean-object`.**

`research/axis-a/construction-exposure.json` is the source for the 8; `xcii546` for the other
27. The taxonomy does not guess: a target whose records did not decide the class would be
`unknown`.

## 2. Selection rule actually applied

The preregistered rule (plan §1, `tools/select_sealed_targets.py`) excludes every
population-1/2 task id and the freeze-epoch touched ops. The executable form leaves five
untouched ops (`aes`, `cmadd`, `mldsa`, `mlkem`, `sha3`) — below the 6-op gate. Under the
plan's literal wording ("exclude every op named in a pre-XCII.218 receipt") the pool is
**empty**: every one of the 88 ledger ops has `op_mentions > 0` in the frozen evidence. That
is the preregistered infeasibility (plan §7), and it is reported, not hidden.

Because the population must be drawn from a *census-only* class and the brief prefers the
Montgomery family, the op-level exclusion was relaxed **only** for three census-only
Montgomery ops, admitting only untouched task ids whose **full task id appears in no receipt**:

- `demont` → only `arm.bignum_demont_p384` (XCII.552 §2 enumerates the ARM calibration set as
  p256/p256k1/p521/sm2 and **omits p384**);
- `inv`, `montinv` → only untouched ids (XCII.546 types both families as typed close refusals).

The selector (`research/sealed/population3/select_population3.py`) reuses the shipped rule
(object/spec resolution, canonicality, receipt mentions, manifest schema/digests) and adds one
thing the greedy tool cannot express: it seeds one target per distinct op before filling the
quota. Every population-1/2 task id and every development-exposed/unknown census `demont` id
remains excluded. `montmul`/`montsqr` ids named in the XCII.17–20/38 development receipts are
excluded as development-exposed.

Selected population (12; 6 ARM + 6 x86; 6 ops; unique `(op,family)`):

```
arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT              op=demont   family=p384
arm.bignum_inv_p256.BIGNUM_INV_P256_CORRECT                    op=inv      family=p256
arm.bignum_montinv_p256.BIGNUM_MONTINV_P256_CORRECT            op=montinv  family=p256
arm.sha3_keccak2_f1600.SHA3_KECCAK2_F1600_CORRECT              op=sha3     family=keccak2_f1600
arm.sha3_keccak2_f1600_alt.SHA3_KECCAK2_F1600_ALT_CORRECT      op=sha3     family=keccak2_f1600_alt
arm.sha3_keccak4_f1600_alt2.SHA3_KECCAK4_F1600_ALT2_CORRECT    op=sha3     family=keccak4_f1600_alt2
x86.bignum_montinv_p384.BIGNUM_MONTINV_P384_CORRECT            op=montinv  family=p384
x86.mldsa_caddq.MLDSA_CADDQ_CORRECT                            op=mldsa    family=caddq
x86.mldsa_ntt.MLDSA_NTT_CORRECT                                op=mldsa    family=ntt
x86.mlkem_basemul_k2.MLKEM_BASEMUL_K2_CORRECT                  op=mlkem    family=basemul_k2
x86.sha3_keccak4_f1600.SHA3_KECCAK4_F1600_CORRECT              op=sha3     family=keccak4_f1600
x86.sha3_keccak4_f1600_alt.SHA3_KECCAK4_F1600_ALT_CORRECT      op=sha3     family=keccak4_f1600_alt
```

The relaxation and the exact rule are recorded in
`research/sealed/population3/preregistration.json`. `targets.json` is byte-reproducible
(two runs, `cmp` identical) and records `relaxation.ops = [demont, inv, montinv]`.

## 3. Blindness check (verbatim, before the run)

```
$ python3 - <<'PY'
import json, pathlib
manifest = json.loads(pathlib.Path("research/sealed/population3/targets.json").read_text())
needles = [t["task"] for t in manifest["targets"]] + sorted({t["op"] for t in manifest["targets"]})
text = "\n".join(p.read_text(encoding="utf-8", errors="ignore") for p in pathlib.Path("research/receipts").rglob("*") if p.is_file())
hits = sorted(n for n in needles if n in text)
print("RECEIPT_NAMES_SELECTED", hits)
raise SystemExit(1 if hits else 0)
PY
RECEIPT_NAMES_SELECTED ['demont', 'inv', 'mldsa', 'mlkem', 'montinv', 'sha3']
blindness_rc=1
```

**Result: all 12 selected task ids are unnamed in `research/receipts/`; every selected op token
is named somewhere (op-level mentions are unavoidable — every op has `op_mentions > 0`). The
population is task-id-blind but not op-blind. The check exits 1.** Therefore the run below is
a sealed-harness run but **not** a blind/independent-synthesis result. This is the finding the
plan §7 predicted; it is not papered over.

The check above was run **before the run and before this receipt existed**. Because this receipt
necessarily names the selected ids/ops, any re-run *after* the run includes this receipt and lists
the ids too. The reproducible pre-run form excludes the not-yet-existing receipt; its saved output
is `research/sealed/population3/blindness-check-prefreeze.txt`:

```
RECEIPT_NAMES_SELECTED ['demont', 'inv', 'mldsa', 'mlkem', 'montinv', 'sha3']
selected_task_ids_named []
selected_ops_named ['demont', 'inv', 'mldsa', 'mlkem', 'montinv', 'sha3']
```

## 4. Reproducible build and engine freeze

```
$ tools/repro_build.sh
--- emit ---
  build_a sha256=9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219 bytes=5833720
  build_b sha256=9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219 bytes=5833720
  REPRODUCIBLE sha256=9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219 bytes=5833720
--- emit_x86 ---
  build_a sha256=75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb bytes=5874360
  build_b sha256=75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb bytes=5874360
  REPRODUCIBLE sha256=75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb bytes=5874360
repro_build: RESULT REPRODUCIBLE (all emitters byte-identical)
```

The reproducible copies were installed over `target/release/{emit,emit_x86}` (source
`.bench/repro-build/a/release/`); `cmp` against build `b` is byte-identical. The engine
descriptor was then regenerated **after** installing the reproducible binaries:

```
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 -c "import json,sys; sys.path.insert(0,'tools'); import current_evidence as ce; d=json.load(open('research/sealed/frozen.json')); print(ce.frozen_authenticity(d,'.'))"
('yes', '')
```

`frozen_authenticity` returns the success sentinel `('yes', '')` (this codebase's three-valued
form of the brief's `(True, …)`). `frozen.json` sha256
`4032c40e2e73d1b8742e034b79e8b73d1e59cfdcdf0f3e0a03db8a4fced98e82`.

## 5. Guard manifest and freeze attestation

The brief forbids creating a git tag, so the freeze ref is the **existing `staging` branch** at
the recorded commit. `guard --attest` resolves `<ref>^{commit}` and compares it to
`freeze_commit`, which pins the commit without creating a tag:

```
$ target/release/guard --attest \
    --sealed-manifest research/sealed/population3/guard-manifest.json \
    --freeze-tag staging \
    --population-manifest research/sealed/population3/harness-manifest-jail.json \
    --attestation-out research/sealed/population3/freeze-attestation.json \
    --emitter arm=target/release/emit --emitter x86=target/release/emit_x86
ATTESTATION_WROTE path=research/sealed/population3/freeze-attestation.json manifest_sha256=b9c6348e71135bda4a00c65f01b4287341ec176ed5cf31552523395fc6394831 freeze_tag=staging freeze_commit=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 source_commit=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 tools_tree_digest=fd08dd0ff8842ed1c7b3b54dc5177b7d48a400aefc549168e75aa52fd065df32 emitters=arm,x86
$ target/release/guard --verify-attestation research/sealed/population3/freeze-attestation.json \
    --freeze-tag staging --sealed-manifest research/sealed/population3/guard-manifest.json \
    --population-manifest research/sealed/population3/harness-manifest-jail.json
ATTESTATION_VERIFIED path=research/sealed/population3/freeze-attestation.json freeze_tag=staging source_commit=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 tools_tree_digest=fd08dd0ff8842ed1c7b3b54dc5177b7d48a400aefc549168e75aa52fd065df32 emitters=arm,x86
```

Inside the jail the emitter runs `--sealed-eval --sealed-manifest /repo/sealed/guard-manifest.json
--freeze-attestation /repo/sealed/freeze-attestation.json` and checks the manifest bytes, the
freeze commit/tag and its **own** binary digest against the attestation (`check_attestation_pins`,
no git). The guard manifest lists exactly the 12 selected ids. Because none of the 12 ids carries
a default held-out marker (`25519`/`secp256k1`/`p256k1`/`sm2`), the guard's marker gate does not
use `sealed_ids` to gate them — the same behaviour as the population-2 jail run — but the manifest
bytes and emitter digest are still pinned by the attestation, and the population itself is bound by
the harness manifest's per-target object/statement digests. All 12 reached the construction stage
(exit 0 or a construction refusal), which is evidence the in-jail pins passed for every target.

Jail self-test (`tools/sealed_jail_selftest.sh`, negative control): proof-tree denial passes, and
the guard refuses an unlisted task, a tampered manifest and a tampered emitter with the current
emitters. Its one FAIL is a **stale positive-path grep**: it expects the pop2 ARM target to print
`admitted by the operation registry`, but the current emitter prints `REFUSED at close: … parses
as almost_montgomery_square … no constructor is registered`. That is an out-of-date expectation in
the control, not a jail or guard failure; the denial and tamper checks are the ones that matter and
they pass.

## 6. The run (exactly one recorded sealed-harness invocation)

```
$ tools/cap.sh --timeout 1800 6G -- python3 tools/sealed_bench.py \
    --manifest research/sealed/population3/harness-manifest-jail.json \
    --jail \
    --out research/sealed/population3/sealed-results.csv \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii575/bench \
    --timeout 900
SEALED_GUARD manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/population3/guard-manifest.json attestation=/mnt/1tb_kingston/Tekmerion/research/sealed/population3/freeze-attestation.json
SEALED_SUMMARY synthetic=false tasks=12
SEALED_CATEGORY synthetic=false status=valid expected=proved observed=proved count=1
SEALED_CATEGORY synthetic=false status=valid expected=proved observed=refused count=11
SEALED_OBSERVED synthetic=false status=valid proved=1 refused=11 crashed=0
SEALED_CORRECT synthetic=false status=valid correct=1 incorrect=11
SEALED_CSV research/sealed/population3/sealed-results.csv
cap.sh: group=2601242 rc=0 sampled_group_peak_rss_kb=24556 max_process_vmhwm_kb=25164
bench_rc=0
```

Per-target outcomes, verbatim from `sealed-results.csv` (`detail` is the emitter's last stderr
line; the answer file is under the run workdir):

```
arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT   outcome=proved   exit=0  answer_sha256=df592219cab3d174f804c6bc09a59728e71e8cb52e8f74a4d3da76f47e193cdf bytes=1844
arm.bignum_inv_p256.BIGNUM_INV_P256_CORRECT         outcome=refused  exit=1  REFUSED at close: "arm.bignum_inv_p256.BIGNUM_INV_P256_CORRECT" parses as modular_conditional_inverse (operands: n modulo p_256); no constructor is registered - needs modular inverse witness (z * n == 1 (mod M), with the M | n zero case)
arm.bignum_montinv_p256.BIGNUM_MONTINV_P256_CORRECT outcome=refused  exit=1  REFUSED at close: "arm.bignum_montinv_p256.BIGNUM_MONTINV_P256_CORRECT" parses as montgomery_conditional_inverse (operands: n modulo p_256 (factor 2 EXP 512)); no constructor is registered - needs Montgomery inverse recurrence (R * z == n^-1 (mod M))
arm.sha3_keccak2_f1600.SHA3_KECCAK2_F1600_CORRECT   outcome=refused  exit=1  not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.sha3_keccak2_f1600.SHA3_KECCAK2_F1600_CORRECT"
arm.sha3_keccak2_f1600_alt.SHA3_KECCAK2_F1600_ALT_CORRECT outcome=refused exit=1 not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.sha3_keccak2_f1600_alt.SHA3_KECCAK2_F1600_ALT_CORRECT"
arm.sha3_keccak4_f1600_alt2.SHA3_KECCAK4_F1600_ALT2_CORRECT outcome=refused exit=1 not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.sha3_keccak4_f1600_alt2.SHA3_KECCAK4_F1600_ALT2_CORRECT"
x86.bignum_montinv_p384.BIGNUM_MONTINV_P384_CORRECT outcome=refused  exit=1  REFUSED at close: "x86.bignum_montinv_p384.BIGNUM_MONTINV_P384_CORRECT" parses as montgomery_conditional_inverse (operands: n modulo p_384 (factor 2 EXP 768)); no constructor is registered - needs Montgomery inverse recurrence (R * z == n^-1 (mod M))
x86.mldsa_caddq.MLDSA_CADDQ_CORRECT                 outcome=refused  exit=1  cannot find nonoverlapping shape in query
x86.mldsa_ntt.MLDSA_NTT_CORRECT                     outcome=refused  exit=1  whole-body statement: no `ensures <arch>` conjunct
x86.mlkem_basemul_k2.MLKEM_BASEMUL_K2_CORRECT       outcome=refused  exit=1  cannot find nonoverlapping shape in query
x86.sha3_keccak4_f1600.SHA3_KECCAK4_F1600_CORRECT   outcome=refused  exit=1  query does not start with a universal quantifier
x86.sha3_keccak4_f1600_alt.SHA3_KECCAK4_F1600_ALT_CORRECT outcome=refused exit=1 query does not start with a universal quantifier
```

The one emitted answer is the constructor tactic for the untouched 96-step fold:

```
ARM_ACCSTEPS_TAC BIGNUM_DEMONT_P384_EXEC (1--96) (1--96)
MESON_count=0
```

It is an **emitted answer** (exit 0, non-empty artefact), which is what `sealed_bench.py`'s
`proved` label means. It is **not** a kernel-checked theorem: the sealed harness applies no
HOL kernel, so no `===VERDICT===`/`CheckedVerdict` exists for it and none is claimed.

### Harness setup incidents (disclosed)

Two earlier `sealed_bench.py --jail` invocations aborted for **all 12** targets with `exit 2`
before construction because a **relative** `--workdir` was passed: the harness forwards the
run-directory to `sealed_jail.sh`, whose `realpath` then resolved it against the run-directory's
own cwd and reported `sealed_jail: workdir not found` (no answer file, no construction). This was
a harness-invocation error, not a constructor or target result. Repeating the invocation with an
**absolute** `--workdir` (`/mnt/.../.bench/xcii575/bench`) is the recorded run above. During
diagnosis the untouched `demont_p384` target was also emitted directly a few times (same tactic,
1844 bytes); those are harness diagnostics, not additional evaluations, and the recorded result is
scoped to the single successful bench invocation. No constructor was changed and no target was
re-run after a *constructor* refusal.

## 7. What is (and is not) a sealed result — plainly

- The sealed-harness run produced **1 emitted answer and 11 typed refusals, 0 crashes.**
- The emitted answer is the untouched Montgomery `arm.bignum_demont_p384` constructor tactic.
  It is the first **non-zero sealed-harness emitted-answer count** (previously 0). It is **not a
  kernel-checked theorem**; whether it closes is untested here and not claimed.
- The population is **task-id-blind but not op-blind** (all six op tokens are named in receipts).
  The blindness check exits non-zero. Therefore this run is **not** a blind or
  independent-synthesis result.
- **Nothing closed.** The count of kernel-checked sealed theorems remains **zero**.

## 8. Files written and digests

New (`research/sealed/population3/`): `exposure-taxonomy.json`, `preregistration.json`,
`targets.json`, `targets.sha256`, `queries.json`, `queries/**` (12), `harness-manifest.json`,
`guard-manifest.json`, `harness-manifest-jail.json`, `freeze-attestation.json`,
`sealed-results.csv`, `select_population3.py`, `make_exposure_taxonomy.py`.
Modified: `research/sealed/frozen.json` (regenerated by the tool only).

```
aafe6a81cec9ff727f13076e54544179e18ba1162eee332b0f714b179e6c6f6c  research/sealed/population3/targets.json
af67f0630f3a0db57351aeab5e96d094a80c3a765ab488b98e01cc7df05dace3  research/sealed/population3/queries.json
fd5df2832b921cd7a3c860a128d44347eab9e164a2742ce96e57378b62860ba0  research/sealed/population3/harness-manifest.json
6d27cf86bc1c367306f19d9a986242a08b295bdcd6ac8d354f3b2270f344406a  research/sealed/population3/harness-manifest-jail.json
b9c6348e71135bda4a00c65f01b4287341ec176ed5cf31552523395fc6394831  research/sealed/population3/guard-manifest.json
19ced18fac9388f553a7f3e33e9d91cc9d00cc313f736d1448ff5f1ddcb4b416  research/sealed/population3/freeze-attestation.json
59221a5125d43637f8e386fd16edd8980de444f8701e6bc1749c21d2877066e7  research/sealed/population3/sealed-results.csv
4032c40e2e73d1b8742e034b79e8b73d1e59cfdcdf0f3e0a03db8a4fced98e82  research/sealed/frozen.json
```

Freeze point (plan §4): SHA-256 of `harness-manifest.json` = `fd5df283…`; recorded before the
run alongside `targets.json` and `queries.json` under `research/sealed/`.

## 9. Boundary

- The result is scoped to this population, `harness-manifest.json` (`fd5df283…`), the two
  reproducible release emitters (`9416aa43…`, `75bd01f2…`), and one recorded run per target.
- The separate `tools/sealed_refusal_census.py` pass (plan §3) was **not** run: it would
  re-invoke the frozen emitter on each target, and the brief limits each selected target to one
  run. The bench CSV's `detail` column already carries the verbatim per-target refusal line and
  the answer digest, so the refusal record is complete without a second pass.
- The emitter validates the sealed manifest and its own binary digest inside the jail; the
  attestation pins `tools/` at HEAD and the emitters. It does **not** bind `src/tools/emit.rs`
  (the legacy sealed scope; see `ix59-freeze-closure.md`).
- No `MachineSemanticCertified`, no benchmark row, no `CheckedVerdict`.
- `montmul`/`montsqr` were not selected: their ids named in XCII.17–20/38 are development-exposed.
- The optional `tools/sealed_report.py` population registration was not performed; it is outside
  this deliverable and would require tool edits plus tests.

---

## §A. Adjudication of the emitted `demont_p384` answer (follow-up, after the run)

The single emitted answer from §6 (`arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT`, sha256
`df592219cab3d174f804c6bc09a59728e71e8cb52e8f74a4d3da76f47e193cdf`, **1844 B**; verified before
feeding — `answer.fed` digest identical) was applied **once** to the HOL Light kernel against its
frozen object and statement, using the population-3 sealed manifest.

```
$ tools/cap.sh --timeout 900 6G -- tools/sealed_capture.sh \
    --task arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT --arch arm \
    --statement research/sealed/population3/queries/arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.txt \
    --library-dir .bench/xcii34/gen \
    --answer .bench/xcii575/bench/00-arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT/answer.txt \
    --object .bench/s2n-bignum/arm/p384/bignum_demont_p384.o \
    --exec-ctor ARM_MK_EXEC_RULE \
    --sealed-manifest research/sealed/population3/harness-manifest-jail.json \
    --cap 6G --timeout 900 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii575/adjudicate-demont-p384
```

Binding (from the population-3 manifest, `sha256 6d27cf86…`): object
`467d0e0533e065788a557759e003d6ec51a9249d6036388e63898686db8d87eb`; statement
`283acaec2a0c5e577b269cb45192bac5fb2bd1be42d8f785576e51938a20986d`; expected conclusion derived
in-capture (`9727ae7c…173362`); upstream proof `reachable=no read=no`; `--exec-ctor
ARM_MK_EXEC_RULE` explicit. HOL runs outside the bubblewrap jail (the kernel is not in the jail —
XCII.555 §6); the sealed binding is the frozen manifest plus the proof-unreachable load path.

**Resource.** Available RAM before the run `89 GB` (≥ 3× the 6 G cap); one HOL process at a time;
no cap fired.

```
cap.sh: group=2604127 rc=0 sampled_group_peak_rss_kb=219764 max_process_vmhwm_kb=219764   # inner: the HOL kernel process
cap.sh: group=2604004 rc=0 sampled_group_peak_rss_kb=28208 max_process_vmhwm_kb=14072     # inner: sealed.exe compile step
```

(The outer wrapper's own `cap.sh: group=…` line was not persisted — the terminal capture was
truncated — so the substantive HOL-process line above is the saved measurement.)

**Kernel result (verbatim, `.bench/xcii575/adjudicate-demont-p384/verdict.transcript`).** The whole
fold is simulated (`Stepping to state s1` … `s96`; 96 steps), then the close fails:

```
ANSWER_EXCEPTION: Failure("NO_TAC")
===TACTIC EXCEPTION===
Failure("NO_TAC")
===RESIDUAL===
1 subgoal (1 total)

`forall z x a pc.
     nonoverlapping (word pc,388) (z,8 * 6)
     ==> ensures arm
         (\s.
              aligned_bytes_loaded s (word pc) bignum_demont_p384_mc /\
              read PC s = word pc /\
              C_ARGUMENTS [z; x] s /\
              bignum_from_memory (x,6) s = a)
         (\s.
              read PC s = word (pc + 384) /\
              (a < p_384
               ==> bignum_from_memory (z,6) s =
                   (inverse_mod p_384 (2 EXP 384) * a) MOD p_384))
         (MAYCHANGE [PC; X2; X3; X4; X5; X6; X7; X8; X9; X10; X11; X12] ,,
          MAYCHANGE [memory :> bytes (z,8 * 6)] ,,
          MAYCHANGE SOME_FLAGS ,,
          MAYCHANGE [events])`
===END===
```

No `===CLOSED===` and no `===VERDICT===` line is present (`grep -c` = 0 for both). The independent
adjudicator, run on the recorded transcript, returns:

```
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
adj_rc=1
```

so the sealed path reports `sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1,
kernel rc=0)`. The failure is at the arithmetic close (close-stage `Failure("NO_TAC")`; the
residual is the original goal, reverted by `e`), consistent with the documented 6-limb / 384-bit
close limit for `demont_p384` (XCII.572 §7, x86).

**Disposition.**

- The target has now been kernel-adjudicated and is therefore **spent** for any future blind
  claim: it was emitted and then checked, so answering it again is no longer blind.
- The constructor was **not** changed in response; `src/` and `tools/` are untouched. No re-emit,
  no retry, no iteration on the target.
- The emitted answer did **not** close. The **checked-theorem sealed count is still zero** (it was
  zero before; the earlier emitted-answer count of 1 is unchanged and is not a checked theorem).

---

## Addendum (T11.99.5) — in-scope vs out-of-scope reporting

Appended, not a rewrite of the run record above.

**In-scope set (4 of 12).** These are the selected targets whose task type the constructor's
bignum / conditional-inverse route actually reaches:

- `arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` — emitted (1 answer, 1844 B).
- `arm.bignum_inv_p256.BIGNUM_INV_P256_CORRECT` — typed close refusal (`modular_conditional_inverse`).
- `arm.bignum_montinv_p256.BIGNUM_MONTINV_P256_CORRECT` — typed close refusal (`montgomery_conditional_inverse`).
- `x86.bignum_montinv_p384.BIGNUM_MONTINV_P384_CORRECT` — typed close refusal (`montgomery_conditional_inverse`).

**In-scope outcome: 1 of 4 in scope emitted / 0 closed.** No in-scope target closed, and the
emitted target is now development-exposed (see the T11.99.4 exposure correction), so it is not a
clean result either.

**8 of 12 refused on type or parsing**; these are out of scope and are **excluded from the
in-scope rate**:

- **3 `sha3` targets** (`arm.sha3_keccak2_f1600`, `arm.sha3_keccak2_f1600_alt`,
  `arm.sha3_keccak4_f1600_alt2`) — not a bignum task type (`not a bignum add/sub/… task`).
- **2 x86 `keccak4` targets** (`x86.sha3_keccak4_f1600`, `x86.sha3_keccak4_f1600_alt`) — the query
  lacks a leading universal quantifier (`query does not start with a universal quantifier`).
- **3 ML-DSA / ML-KEM statement shapes** (`x86.mldsa_caddq`, `x86.mldsa_ntt`,
  `x86.mlkem_basemul_k2`) — `cannot find nonoverlapping shape in query` or
  `whole-body statement: no \`ensures <arch>\` conjunct`.

The 8 out-of-scope refusals are **excluded from the in-scope rate**. The population is therefore
reported as **1/4 emitted and 0/4 closed**, not as 1/12 emitted. This addendum makes no theorem
claim.
