# XCII.578 — Unsupported-coverage census: emitted vs refused frontier

Diagnostic census of the 197 `coverage.csv` rows marked `unsupported` whose
operation family already has at least one accepted row. For each row: does the
current debug emitter produce an answer, or refuse, and with what named reason?
A bounded kernel sample of the emitting rows estimates the close rate. This is a
**diagnostic**, not a closure claim: no `src/` change, no new trust, no sealed
manifest edited.

- Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `1cd1d73`.
- Population: `/tmp/unsupported197.txt` — 197 rows (110 ARM, 87 x86), all
  `status=unsupported` in `research/axis-a/coverage.csv`.
- Emitters: `target/debug/emit`, `target/debug/emit_x86` (mtime 2026-12-13
  06:18, built from this HEAD; no rebuild performed).

## 0. Environment (recorded before any run)

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          34          79           0          12          91
Swap:           125          46          78

$ df -h .
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T   43G  97% /mnt/1tb_kingston
```

43 G free, above the 3 G floor. After the runs: 42 G free. The emitter batch ran
through `tools/cap.sh 8G`; every HOL capture ran through
`tools/cap.sh --timeout 600 3G`, one process at a time, sequentially.

## 1. Method — how query / object / guard flag were resolved

Resolution mirrors `tools/emission_census.py` (`resolve.py` in the scratch dir):

- **query**: `research/sealed/population2/queries/<task>.txt` if present, else
  `.bench/problems.json[task]["query"]` written to
  `.bench/xcii578/queries/<task>.txt`. Measured: 4 sealed, 193 problems, 0
  missing.
- **object**: `research/axis-a/artifact-bindings.csv` `object_path` if present,
  else `<arch>/**/<basename>.o` under `.bench/s2n-bignum/` (basename = middle
  dotted component). Measured: **0 of 197** are in the binding CSV; all 197
  resolve uniquely by the `find` fallback (0 missing, 0 multi-hit).
- **guard flag**: `--spent --spent-manifest <m>` only when an existing manifest
  lists the task; otherwise `--develop` for a held-out marker. Manifests
  consulted: `.bench/xcii39/spent-union.json` (lists 0 of 197) and
  `.bench/xcii558/spent-arm-demont.json` (lists 1: `arm.bignum_demont_p256k1`;
  its `decision` cites `research/receipts/xcii558-montgomery-family.md`). No
  task was added to any manifest. Measured flags: 119 no-flag, 77 `--develop`,
  1 `--spent`.

Note on `--develop`: the guard's develop mode is the emitter default
(`guard::policy_from_args_for_arch`, `src/tools/guard.rs:1873-1885`). It refuses
any task id or object path containing a default held-out marker
(`guard::DEFAULT_HELD_OUT = ["25519","secp256k1","p256k1","sm2"]`,
`src/tools/guard.rs:41-45`). Passing `--develop` therefore does **not** unlock
these rows; the refusal is recorded, not bypassed (per the brief: record the
refusal rather than adding a spent entry). Five `bignum_mod_n256k1` rows carry
no `p256k1` token in the id but their object lives under `arm|x86/secp256k1/`,
so the guard fires at `check_object`; they are counted as guard refusals too.

## 2. Emitter outcome (all 197)

Every row was emitted once with `--mode answer` (the census mode), the resolved
`--object`/`--query`, and the flag recorded above. Answers written to
`.bench/xcii578/answers/<task>.txt`; per-row rc / SHA-256 / bytes / verbatim last
line are in `research/experiments/xcii578/emission-census.csv`.

| outcome | rows | ARM | x86 |
|---|---:|---:|---:|
| **emitted** | **7** | 3 | 4 |
| **refused** | **190** | 107 | 83 |
| — of which guard (held-out, develop) | 82 | 36 | 46 |
| — of which structural (attempted) | 108 | 71 | 37 |
| **total** | **197** | 110 | 87 |

rc distribution: 7×`0` (emitted), 190×`1` (refusal). No rc`2`, no timeout.

## 3. Refusal reasons (verbatim last line)

Counts are from `raw.jsonl`; the token in `(...)` is the emitter's own
machine-readable reason where it prints one.

| # | reason (verbatim bucket) | rows | ops (n) |
|---:|---|---:|---|
| 1 | guard: `refused: held-out marker "<m>" in task "<id>"` | 82 | m25519/n25519/p25519 24 · sm2 31 · p256k1 22 · secp256k1(object path) 5 |
| 2 | `reason=montgomery-core-theorem-cheated` | 24 | montmul 12 · montsqr 12 |
| 3 | `unrecognised postcondition equality shape` | 22 | montsqr 14 · sqr 4 · mul 2 · word 2 |
| 4 | `class=non-schoolbook-instruction` (not schoolbook-shaped) | 14 | mul 8 · sqr 6 |
| 5 | `reason=mod-condsub-x86-chain-form` | 10 | mod 10 |
| 6 | `reason=montgomery-karatsuba-almost-unregistered` | 8 | montmul 8 |
| 7 | `disasm_steps: entry N is not an instruction boundary` | 8 | mod 8 (x86 `*_WINDOWS`) |
| 8 | `reason=mod-condsub-no-conditional-subtract` | 5 | mod 5 |
| 9 | `close: variable-length … no structural close is registered` | 4 | montsqr 2 · montmul 1 · copy 1 |
| 10 | `x86 mul/sqr: neither schoolbook nor mulx+dual-carry` | 4 | mul 2 · sqr 2 |
| 11 | `close: no constructor is registered` (Montgomery reduction recurrence) | 2 | demont 2 |
| 12 | `cannot find nonoverlapping shape in query` | 2 | word 2 |
| 13 | `x86 mont: not a recognised Montgomery shape` | 2 | montmul 2 |
| 14 | `reason=mod-condsub-x86-no-borrow-chain` | 1 | mod 1 |
| 15 | `no op route for task token` (`not a bignum add/…` task) | 1 | muladd10 1 |
| 16 | `mont: return offset != stated exit` | 1 | montmul 1 |
| | **total refused** | **190** | |

Verbatim exemplars (one per reason; full text in the CSV):

```
guard:            refused: held-out marker "25519" in task "arm.bignum_madd_n25519.BIGNUM_MADD_N25519_CORRECT"
core-cheated:     REFUSED by structure: "arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORE_CORRECT" (montmul) matches the non-`_alt` Karatsuba Montgomery route, whose only close cites a `<OP>_CORE_CORRECT` theorem that the benchmark `setup.ml` proves with CHEAT_TAC; an OK from it is not a proof, so no close is emitted (reason=montgomery-core-theorem-cheated)
unrecognised:     unrecognised postcondition equality shape
non-schoolbook:   REFUSED by structure: "arm.bignum_mul_8_16.BIGNUM_MUL_8_16_UNOPT_CORE_CORRECT" (mul) is not schoolbook-shaped (class=non-schoolbook-instruction). The column-sum route needs 64x64 mul/umulh partial products accumulated by adds/adcs/adc, with no 32x32 umull widening, no shifted-register accumulate (lsl #33), and no borrow/sign correction (SBCS/CSETM/EOR).  The two measured gaps are a 32x32 umull lift (a VAL_WORD analogue) and the signed Karatsuba middle term, which an unsigned additive convolution cannot express.
x86 chain-form:   REFUSED by structure: "x86.bignum_mod_n256.BIGNUM_MOD_N256_CORRECT" (mod) is not an x86 fixed-width reduction with a recognised mask restore (reason=mod-condsub-x86-chain-form)
karatsuba-almost: REFUSED by structure: "arm.bignum_montmul_p256.BIGNUM_AMONTMUL_P256_UNOPT_CORE_CORRECT" (montmul) is a Montgomery statement whose decoded plan has no sound close (reason=montgomery-karatsuba-almost-unregistered)
disasm boundary:  disasm_steps: entry 14 is not an instruction boundary (first kept instruction is at 17)
arm condsub:      REFUSED by structure: "arm.bignum_mod_n256.BIGNUM_MOD_N256_CORRECT" (mod) is not a conditional subtract of the declared modulus (reason=mod-condsub-no-conditional-subtract)
variable-length:  REFUSED at close: "arm.bignum_montmul.BIGNUM_MONTMUL_CORRECT" parses as variable-length modifier (phases=6 direction=up counter=X8 head=0x54 test=0xfc ret=0x14c); no structural close is registered [exit0@0x14c phase=5 source_loads=2 pad=false] - needs full long division of a k-limb value mod an odd n
x86 neither:      REFUSED by structure: "x86.bignum_mul_p521.BIGNUM_MUL_P521_CORRECT" (mul) is neither x86-schoolbook-shaped (class=widen-multiply) nor a recognised `mulx`+dual-carry slice (mulx recogniser: sign-extraction). …
mont recurrence:  REFUSED at close: "arm.bignum_demont.BIGNUM_DEMONT_CORRECT" parses as montgomery_reduction (operands: a modulo n (factor 2 EXP (64 * val k))); no constructor is registered - needs Montgomery reduction recurrence (z == R^-1 * n (mod M))
no nonoverlap:    cannot find nonoverlapping shape in query
x86 mont shape:   REFUSED by structure: "x86.bignum_montmul_p256.BIGNUM_AMONTMUL_P256_CORRECT" (montmul) is not a recognised x86 Montgomery shape (montgomery-x86-almost-unregistered); no close is registered
x86 no-borrow:    REFUSED by structure: "x86.bignum_mod_p521_9.BIGNUM_MOD_P521_9_CORRECT" (mod) is not an x86 fixed-width reduction with a recognised mask restore (reason=mod-condsub-x86-no-borrow-chain)
no op route:      not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT"
mont offset:      REFUSED by structure: "x86.bignum_montmul.BIGNUM_MONTMUL_CORRECT" returns at offset 0x177 but the postcondition names pc + 0x169 (stated exit 0x169 is not the epilogue entry: 0x169 is "add", not a pop)
```

## 4. Emitted rows (7)

| task | arch | op/family | guard flag | query | bytes | answer SHA-256 |
|---|---|---|---|---|---|---|
| `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` | arm | demont/p256k1 | `--spent` (xcii558) | sealed | 5849 | `ae2199495156e770…c10bed76` |
| `arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | arm | demont/p384 | none | problems | 1844 | `df592219cab3d174…47e193cdf` |
| `arm.bignum_mod_p384.BIGNUM_MOD_P384_CORRECT` | arm | mod/p384 | none | problems | 34450 | `ca3208767ca0a9cb…994cdf483` |
| `x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | x86 | demont/p256 | none | problems | 1970 | `1cf34f3be7fb804b…5149fdf3` |
| `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | x86 | demont/p384 | none | sealed | 3983 | `f244e12f89c2a2c2…39cb5a996` |
| `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` | x86 | demont/p384_alt | none | sealed | 3988 | `56af16273ad64a6f…feff04c2` |
| `x86.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT` | x86 | demont/p521 | none | problems | 1972 | `818ba8f5268140b7…bade8071` |

So the emitting ops are `demont` (6 rows across p256/p384/p384_alt/p521/p256k1)
and `mod` (1 row, p384). No `madd`, `montmul`, `montsqr`, `mul`, `sqr`,
`optneg`, `copy_row`, `word_*`, or `muladd10` row emits.

## 5. Kernel sample (the full emitted set, ≤ 12)

All 7 emitted rows were attempted once via `tools/sealed_capture.sh` with an
absolute `--workdir`, `--library-dir .bench/xcii34/gen`, the emitted answer as
`--answer`, the resolved object, and `--cap 3G --timeout 600` (outer wrapper
`tools/cap.sh --timeout 600 3G`). Constructor: `ARM_MK_EXEC_RULE` for arm;
`X86_MK_CORE_EXEC_RULE` first for x86 (retry with `X86_MK_EXEC_RULE` only on the
documented `can't find … bytes_loaded` signature — none occurred).

| task | arch | ctor | result | kernel window (measured) |
|---|---|---|---|---|
| arm.demont_p256k1 | arm | ARM_MK_EXEC_RULE | **residual; adjudicator MissingVerdict** (kernel rc 0, sealed rc 5) | peak 177832 KB; outer 31988 KB |
| arm.demont_p384 | arm | ARM_MK_EXEC_RULE | **refused at admission** rc 4 (no independent expected digest) | 22016 KB |
| arm.mod_p384 | arm | ARM_MK_EXEC_RULE | **refused at admission** rc 4 (no independent expected digest) | 21100 KB |
| x86.demont_p256 | x86 | X86_MK_CORE_EXEC_RULE | **refused at admission** rc 4 (no independent expected digest) | 21616 KB |
| x86.demont_p384 | x86 | X86_MK_CORE_EXEC_RULE | **residual; adjudicator MissingVerdict** (kernel rc 0, sealed rc 5) | peak 328284 KB; outer 39732 KB |
| x86.demont_p384_alt | x86 | X86_MK_CORE_EXEC_RULE | **residual; adjudicator MissingVerdict** (kernel rc 0, sealed rc 5) | peak 330336 KB; outer 39680 KB |
| x86.demont_p521 | x86 | X86_MK_CORE_EXEC_RULE | **refused at admission** rc 4 (no independent expected digest) | 21580 KB |

- **checked: 0 / 3 kernel-admitted. refused: 3 (residual) + 4 (admission) = 7.
  tactic exception: 0.**
- The 4 admission refusals are the sealed gate, not the kernel:
  `sealed: refused: no independently prepared expected statement digest for
  <task> in research/axis-a/expected-statements.csv and no derivable sealed
  manifest entry in research/sealed/population2/harness-manifest.json` (rc 4).
  Only `arm.bignum_demont_p256k1`, `x86.bignum_demont_p384` and
  `x86.bignum_demont_p384_alt` are in the sealed manifest / expected CSV; their
  query hashes match the frozen statement digests.
- The 3 kernel-admitted rows used the constructor without a retry
  (`retried=0`), so `X86_MK_CORE_EXEC_RULE` was the correct x86 constructor.

The 3 substantive transcripts each applied the tactic, raised **no** tactic
exception, printed `===RESIDUAL===` and `===END===`, never `===VERDICT===` or
`===CLOSED===`, and were rejected by the adjudicator:

```
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

Residual (final goal still open) head/tail, verbatim:

- `arm.bignum_demont_p256k1` — 118 residual lines; head
  ``1 subgoal (1 total) / 0 [`nonoverlapping_modulo (2 EXP 64) (pc,104) (val z,8 * 4)`] / 1 [`val x_0 + … = a`]``;
  tail
  ``2 EXP 256 * (val sum_s20 + 2 EXP 64 * val sum_s21 + 2 EXP 128 * val sum_s22 + 2 EXP 192 * val sum_s23) = a + p_256k1 * bignum_of_wordlist [mullo_s9; mullo_s12; mullo_s15; mullo_s18]``.
- `x86.bignum_demont_p384` — 272 residual lines; head
  ``1 subgoal (1 total) / 0 [`nonoverlapping_modulo (2 EXP 64) (pc,487) (val z,8 * 6)`] / 1 [`val x_0 + … = a`]``;
  tail
  ``a + p_384 * (val sum_s9 + 2 EXP 64 * (val sum_s27 + 2 EXP 64 * (val sum_s45 + 2 EXP 64 * (val sum_s63 + 2 EXP 64 * (val sum_s81 + 2 EXP 64 * (val sum_s99 + 2 EXP 64 * 0))))))``.
- `x86.bignum_demont_p384_alt` — 296 residual lines; head
  ``1 subgoal (1 total) / 0 [`nonoverlapping_modulo (2 EXP 64) (pc,511) (val z,8 * 6)`] / 1 [`val x_0 + … = a`]``;
  tail
  ``2 EXP 384 * (val sum_s114 + 2 EXP 64 * val sum_s115 + 2 EXP 128 * val sum_s116 + 2 EXP 192 * val sum_s117 + 2 EXP 256 * val sum_s118 + 2 EXP 320 * val sum_s120) = a + p_384 * bignum_of_wordlist [sum_s9; sum_s28; sum_s47; sum_s66; sum_s85; sum_s104]``.

Consequence for the close-rate estimate: among emitted rows that the sealed gate
admits, the measured close rate is **0 / 3** — the general-constructor demont
answers do **not** close these p256k1/p384 variants; the residual is the final
Montgomery-reduction equation. This is a bounded sample (3), not a rate over the
whole emitted set. It says nothing about the 82 guard-blocked rows or the 108
structural refusals.

## 6. Measured `cap.sh` peaks

| run | cap | measured peak | cap fired? |
|---|---|---:|---|
| 197-row emitter batch (`python3 run_batch.py`) | 8 G | `sampled_group_peak_rss_kb=206772`, `max_process_vmhwm_kb=186968` | no (`rc=0`) |
| kernel: arm.demont_p256k1 | 3 G | 177832 KB (kernel) / 31988 KB (outer wrapper) | no |
| kernel: x86.demont_p384 | 3 G | 328284 KB (kernel) / 39732 KB (outer) | no |
| kernel: x86.demont_p384_alt | 3 G | 330336 KB (kernel) / 39680 KB (outer) | no |

PEAK HOL memory was ~331 MB, well under 3 G; no OOM, no cap fired. One HOL
process at a time (`sequential`).

## 7. Ranked clusters a single constructor change would unlock

Ranked by rows. "Coherent" = one operation family + one structural gap. Counts
are from §3; ops are the `coverage.csv` op labels.

| rank | cluster (op / refusal reason) | rows | arch split | constructor change needed |
|---:|---|---:|---|---|
| 1 | `unrecognised postcondition equality shape` (montsqr 14, sqr 4, mul 2, word 2) | **22** | ARM 15 / x86 7 | type the equality shape and register the matching close (cross-op; may be per-op) |
| 2 | schoolbook/widening `mul`·`sqr`: `class=non-schoolbook-instruction` (14) + `neither schoolbook nor mulx` (4) | **18** | ARM 14 / x86 4 | add 32×32 `umull` lift + signed Karatsuba middle term (ARM); recognise `mulx`+dual-carry (x86) |
| 3 | `mod` conditional-subtract / borrow-chain: x86 chain-form 10 + ARM no-conditional-subtract 5 + x86 p521 no-borrow 1 | **16** | x86 11 / ARM 5 | recognise the modulus reduction as a conditional subtract / x86 borrow chain |
| 4 | `montmul` `montgomery-karatsuba-almost-unregistered` | **8** | ARM 8 | register the almost-Montgomery Karatsuba close |
| 5 | `variable-length, no structural close` (montsqr 2, montmul 1, copy 1) | **4** | ARM 2 / x86 2 | add the long-division close (3); row-copy needs a separate three-phase close (1) |

Large clusters that a **constructor change alone would not unlock** (reported so
they are not mistaken for construction gaps):

| cluster | rows | why not a constructor |
|---|---:|---|
| `reason=montgomery-core-theorem-cheated` (montmul 12, montsqr 12) | **24** | The route exists; its only close cites a `<OP>_CORE_CORRECT` theorem proved with `CHEAT_TAC`. A sound close needs a genuine lemma (proof asset), not a constructor. |
| `guard: held-out marker` (25519 24 · sm2 31 · p256k1 22 · secp256k1 5) | **82** | A scope decision (spent/sealed manifest), not code. The brief forbade adding these to a manifest; recorded as refusals. |
| `disasm: entry not an instruction boundary` (x86 `*_WINDOWS` mod) | **8** | A disassembly entry/slice fix (entry 14/18 vs kept 17/21), not a close constructor. |

Smaller residuals: `close: no constructor is registered` (Montgomery recurrence)
2; `cannot find nonoverlapping shape` 2; `x86 mont: not a recognised Montgomery
shape` 2; `no op route for task token` 1; `mont: return offset != stated exit` 1.

### One sentence

A single constructor change wins the **schoolbook/widening `mul`·`sqr` route
first — 18 rows (14 ARM `class=non-schoolbook-instruction`, 4 x86 `neither
schoolbook nor mulx`)**, the largest coherent construction gap that needs no new
proof asset and no scope decision; the strictly-largest reason bucket, the 22-row
`unrecognised postcondition equality shape`, is a parser/typing gate across four
ops rather than one arch constructor.

## 8. Limitations and honesty notes

- **Guard masks 82 rows (42%)**: `--develop` is the emitter default and refuses
  every held-out id/object before any structural work. Their structural frontier
  is *unmeasured*; only the guard refusal is a measured fact. We did not add them
  to a spent manifest.
- **4 of 7 emitted rows are not kernel-admissible** without an independently
  prepared expected statement digest. Deriving one here would be self-certifying
  and would violate the sealed protocol, so they are recorded as admission
  refusals, not kernel results.
- The kernel sample is **3 substantive runs, 0 closed**; this is a bounded
  estimate, not a rate over the emitted set and certainly not over the 197.
- No claim is made that any cluster *will* close after a constructor change; the
  ranking is the size of the blocked cluster, not a closure prediction.
- No `src/`, `tools/`, `research/axis-a/**`, `research/sealed/**`,
  `coverage.csv` or `TODO.md` file was modified. No human proof (`proofs/`,
  `.bench/s2n-bignum/**/proofs`, any `*.ml`) was read.

## 9. Artefacts

- Census table: `research/experiments/xcii578/emission-census.csv` (197 rows;
  rc, answer SHA-256, bytes, verbatim last line, reason bucket).
- Scratch (git-ignored): `.bench/xcii578/` — `manifest.json` (resolved
  query/object/flags), `raw.jsonl` (per-run records), `answers/` (7 emitted
  answers), `captures/` + `captures.json` (7 attempt logs + summary),
  `workdirs/` (kernel work dirs), `resolve.py`, `run_batch.py`,
  `capture_runner.py`, `analyze.py`.

## Appendix — exact commands

```sh
# resolution (no emitter run)
python3 .bench/xcii578/resolve.py

# emitter batch (all 197), capped
tools/cap.sh --timeout 1800 8G -- python3 .bench/xcii578/run_batch.py

# census CSV + pivots
python3 .bench/xcii578/analyze.py

# kernel sample (drives tools/sealed_capture.sh one target at a time, 3G/600s)
python3 .bench/xcii578/capture_runner.py

# a single admitted capture, verbatim shape
tools/cap.sh --timeout 600 3G -- tools/sealed_capture.sh \
  --task arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT --arch arm \
  --statement research/sealed/population2/queries/arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT.txt \
  --library-dir .bench/xcii34/gen \
  --answer .bench/xcii578/answers/arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT.txt \
  --object .bench/s2n-bignum/arm/secp256k1/bignum_demont_p256k1.o \
  --exec-ctor ARM_MK_EXEC_RULE --cap 3G --timeout 600 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii578/workdirs/arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT
```
