# Sealed target selection (XCII.218 / T11.42.3)

**Status: 12 targets are selected, hashed and frozen. The pilot has not been run.**
This document is the selection record for the sealed pilot defined by
`tekmerion-discovery-001/PROTOCOL.md`. It says how the targets were chosen, what
was excluded, and what the selection does *not* prove.

- Selector: `tools/select_sealed_targets.py`
- Manifest: `research/sealed/targets.json`
- **Manifest SHA-256: `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`**

The manifest is deterministic: a second run of the selector reproduces it byte
for byte. That hash is the freeze point (see §5).

## 1. The rule

A row of `research/axis-a/coverage.csv` is a **candidate** when all of the
following hold:

1. `status != "official_accepted"` (the 253 retrospective answers are excluded);
2. `op` is **not** in the receipt-derived touched set (§2);
3. an object for the task exists locally under
   `.bench/s2n-bignum/<arch>/**/<basename>.o`.

From the candidate pool the selector takes:

- exactly **6 ARM + 6 x86**;
- at least **6 distinct ops**;
- **no two rows sharing an `(op, family)` pair**;
- the first row of the first groups in priority order, where groups are ordered
  by `(group has no canonical task, receipt_mentions(op), op, family)` and a
  *canonical* task is one whose suffix does not start with `LOCAL_` and does not
  contain `_UNOPT_`;
- within a group and architecture, the first row by `(not canonical, task)`.

The emitted target list is sorted by task id. Objects are resolved
deterministically: if a basename exists in both a canonical and an `unopt/`
directory, the canonical copy is chosen. The upstream
`<arch>/proofs/<basename>.ml` is recorded and hashed when present; its content is
never inspected by the selector.

The preference for "*fewest receipts*" is the `receipt_mentions(op)` term: the
number of files under `research/receipts/` that contain the op token as an
alphanumeric token, case-insensitively (`_` is a boundary, so
`bignum_inv_p256` counts as a mention of `inv`). It is an ordering preference
only; it never admits or rejects a row.

Counts from this run: 898 ledger rows, 253 `official_accepted`, 643
`unsupported`, 2 `superseded`; 45 worked ops; 66 touched ops; 23 untouched ops;
**230 candidates (122 ARM, 108 x86)**; 12 selected (6 ARM, 6 x86), 11 distinct
ops, 12 distinct `(op, family)` pairs.

## 2. The touched-op set and how it was derived

The touched set is **derived from the repository, not hand-listed**. An op is
touched if any of the following holds:

1. some coverage row with that op has a non-empty `solver`, `provenance` or
   `construction` field — these are the 253 retrospective answers, spanning 45
   ops;
2. some coverage row with that op has its **exact task id** in a file under
   `research/receipts/`;
3. some coverage row with that op has its **object basename** appear in a receipt
   as a whole identifier token (`bignum_add` matches `bignum_add.ml` but not
   `bignum_add_p256`, because `_` is part of the identifier);
4. the **op token** appears as a whole identifier token in a receipt filename
   (for example `xcii18-official-eval-amontmul.csv` names `amontmul`).

The selection record itself (`research/receipts/xcii218-sealed-targets.md`) is
excluded from all four sources. It describes the sealed targets, so reading it
back as prior work would make the touched set self-referential and the manifest
irreproducible. It is a record of the selection, not evidence that anyone read
a human proof.

This yields **66 touched ops**:

```
add, amontifier, amontmul, bigendian, bitfield, bitsize,
cld, clz, cmul, coprime, copy, ctd,
ctz, curve25519, deamont, digit, digitsize, double,
emontredc, eq, even, fromlebytes, ge, gt,
half, invsqrt, iszero, le, littleendian, lt,
madd, mod, modadd, moddouble, modifier, modinv,
modoptneg, modsub, montmul, montsqr, mul, mux,
mux16, neg, nonzero, normalize, odd, of,
optadd, optneg, optsub, optsubadd, p256, p384,
p521, pow2, secp256k1, shl, shr, sm2,
sqr, sub, tolebytes, tomont, triple, word
```

`madd` is in this set on the strength of its exact task ids in receipts, even
though the two `madd` rows are `superseded` rather than `official_accepted`. It
is therefore not eligible, which is the intended outcome: `madd` is the known
contaminated development instance (`PROTOCOL.md` §7).

The remaining **23 untouched ops** are:

```
aes, amontredc, amontsqr, cdiv, cmadd, cmnegadd, cmod, demont,
divmod10, edwards25519, inv, kmul, ksqr, mldsa, mlkem, modexp,
montifier, montinv, montredc, muladd10, negmodinv, sha3, sqrt
```

## 3. The 12 selected targets

`family` is empty for the op-level routines.

| task | arch | op | family | object | object_sha256 | spec | spec_sha256 |
|---|---|---|---|---|---|---|---|
| `arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT` | arm | `amontredc` | — | `.bench/s2n-bignum/arm/generic/bignum_amontredc.o` | `604d08e18ead08fea12d78f810e958e6ca930e083160aca6b1c7078f1f0b59f4` | `.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml` | `b913e46b596a6fe324705a1d86570f8fecc0be192abffe0764b8d99229bc3578` |
| `arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT` | arm | `cdiv` | `exact` | `.bench/s2n-bignum/arm/generic/bignum_cdiv_exact.o` | `1e75ed1a72023cce85e7b904b698d25e90a103b69b459520996158e10614a969` | `.bench/s2n-bignum/arm/proofs/bignum_cdiv_exact.ml` | `e88425e4019a7b61fc7ece8d889e4000d751a4a226d1adc154acd7043759c38c` |
| `arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT` | arm | `divmod10` | — | `.bench/s2n-bignum/arm/generic/bignum_divmod10.o` | `ab008a0791d2dfdebaefeab86c35c2f9df03d2d361521373c879e96403c1fd74` | `.bench/s2n-bignum/arm/proofs/bignum_divmod10.ml` | `dab238426000884cd2f279b962af734b9b0f685de56a8e3a16d4597e8bb62cfc` |
| `arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT` | arm | `ksqr` | `16_32` | `.bench/s2n-bignum/arm/fastmul/bignum_ksqr_16_32.o` | `8fef09f411a60d31dc336f95e87bccc4db4d6e5bde823f34df6ab14294a26cec` | `.bench/s2n-bignum/arm/proofs/bignum_ksqr_16_32.ml` | `f5e5f587769439ac34a17424f5b473d28fe2b232ed5e305068af25ce73ce87c7` |
| `arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT` | arm | `montifier` | — | `.bench/s2n-bignum/arm/generic/bignum_montifier.o` | `3d1e23e02b8e9cc78f92eefe0c2a2b542104ca2cd84d7e5fa8731eb96a23fc62` | `.bench/s2n-bignum/arm/proofs/bignum_montifier.ml` | `bb693bdf16f9c382a4feca89a5ab971ab9088a8d362ee80389da0e3b96c8eba6` |
| `arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT` | arm | `muladd10` | — | `.bench/s2n-bignum/arm/generic/bignum_muladd10.o` | `79edccbc94dbd03d7383684e1cfe04fc415fe54c5d301c6616b3229ac15b5574` | `.bench/s2n-bignum/arm/proofs/bignum_muladd10.ml` | `b3642668fa46f29dc59148ca461a1ec6c5c9498cd19be09dfd0c6dfeb6a86ed0` |
| `x86.bignum_cdiv.BIGNUM_CDIV_CORRECT` | x86 | `cdiv` | — | `.bench/s2n-bignum/x86/generic/bignum_cdiv.o` | `3f7e7776b81dd924e347181f1ad0cf4fd7e1234c131d829104884226e4dfa413` | `.bench/s2n-bignum/x86/proofs/bignum_cdiv.ml` | `d8157e1079f1f1b32937cb34124e910e73a5564c95a9883df5fe10c3ca286d0e` |
| `x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT` | x86 | `cmnegadd` | — | `.bench/s2n-bignum/x86/generic/bignum_cmnegadd.o` | `5984230a08c7fe8494cb762f7412ffa359f5d3ce17d04be133a248d42b6eb896` | `.bench/s2n-bignum/x86/proofs/bignum_cmnegadd.ml` | `86ea654371b6472f1228e37521255108966f9aaef3a688462a3029d052514bb6` |
| `x86.bignum_cmod.BIGNUM_CMOD_CORRECT` | x86 | `cmod` | — | `.bench/s2n-bignum/x86/generic/bignum_cmod.o` | `f0b5188d1b8dcbe3ce6011fd3441b779fcf45d3e683f72f11102f842c2fc011b` | `.bench/s2n-bignum/x86/proofs/bignum_cmod.ml` | `f761423f440fd87c33ae08fbb9460bc8e443a442042a8fc134ce1748dcae28de` |
| `x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT` | x86 | `kmul` | `16_32` | `.bench/s2n-bignum/x86/fastmul/bignum_kmul_16_32.o` | `86027ae4181d642a06f41e45ea70d8dca834c03bc53422f83081c518acb5d25d` | `.bench/s2n-bignum/x86/proofs/bignum_kmul_16_32.ml` | `266ed1a02f1679f2b094d10c5dc09dcd47453691b0727a773fa95c5b3cf49f82` |
| `x86.bignum_modexp.BIGNUM_MODEXP_CORRECT` | x86 | `modexp` | — | `.bench/s2n-bignum/x86/generic/bignum_modexp.o` | `6707a28b0b0c48c99f0690e5729f8e128fc7d8d536860b9ac5702088db7104d3` | `.bench/s2n-bignum/x86/proofs/bignum_modexp.ml` | `af9151d5efd3fb8bef098681603d05528f3d1866b5780c853df5a4ee61a5a132` |
| `x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT` | x86 | `montredc` | — | `.bench/s2n-bignum/x86/generic/bignum_montredc.o` | `597617e2d7eb65c9022fe0a588120202e6541fa8173d8ec535b1d2ba80637506` | `.bench/s2n-bignum/x86/proofs/bignum_montredc.ml` | `aeff2d545e7cd4411a439bc6e56405758985129152f8b3e94f6de302eacfd682` |

The 11 distinct selected ops are `amontredc`, `cdiv` (two different families),
`cmnegadd`, `cmod`, `divmod10`, `kmul`, `ksqr`, `modexp`, `montifier`,
`montredc`, `muladd10`.

## 4. Exclusions and near misses

The manifest records all **218 candidate rows not selected**, each with an
`excluded_reason`:

- `duplicate_op_family` — the row shares an `(op, family)` pair with a selected
  target (for example the other architecture of the same routine);
- `arch_quota_full` — the row was eligible but its architecture's six slots were
  filled by higher-priority groups.

Twelve untouched ops were eligible but did not make the cut:

```
aes, amontsqr, cmadd, demont, edwards25519, inv,
mldsa, mlkem, montinv, negmodinv, sha3, sqrt
```

They were deprioritised by receipt mentions (for example `inv` is mentioned in
17 receipts, `negmodinv` in 9) or by the six-per-architecture quota, not by any
failure of the candidate rule. They remain untouched and can be used by a later
run only under a new manifest hash.

Three further near misses are worth naming:

- **`kmul`/`ksqr` family `32_64`.** Their only coverage tasks are `LOCAL_*`
  helper lemmas, so the canonical-task preference skipped those families in
  favour of the `16_32` families.
- **`madd`.** Excluded by the touched set, not by status: the two `madd` rows are
  `superseded`, and receipts name their task ids. See `PROTOCOL.md` §7.
- **The 253 retrospective answers.** Excluded by rule 1. They are *not* a
  near-miss: they are the visible track and cannot be sealed (§5).

## 5. What this selection does not prove

Local evidence cannot prove that **nobody has read** these twelve routines. The
touched set is derived from receipts, coverage rows and filenames; it cannot see
a proof a person read without writing anything down, a conversation, or a model
that absorbed the upstream tree elsewhere. Selection is necessary, not
sufficient.

Therefore:

1. **The operator must attest**, before the first sealed run, that no team
   member has read the human proof of any selected target (or of its
   `(op, family)` family) outside this selection record. `PROTOCOL.md` §3 defines
   this sealing rule; a single read contaminates the family exactly as `madd` is
   contaminated.
2. **The hash commit is the freeze point.** Once
   `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605` is
   committed, no hand work on a sealed target is permitted. A hand edit, a
   hand-supplied witness, or a target-specific special case voids the run; the
   void is published, not hidden.
3. **The 253 retrospective answers cannot be sealed.** They were built with the
   human proofs visible, so the engine could reconstruct an answer from an
   answer. Only routines *outside* those 253 — as selected here — can supply an
   independent-synthesis or unseen-code result. Selection rule 1 enforces this.

## 6. Reproduction

```
python3 tools/select_sealed_targets.py
sha256sum research/sealed/targets.json
# 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
```

The selector reads `research/axis-a/coverage.csv`, `research/receipts/` (text
only, for the touched set) and `.bench/s2n-bignum/`. It has no network access and
does not build or run a proof. Running it again must produce the same bytes; if
it does not, the difference is a new manifest and a new run, not an edit to this
one.

## 7. Preserving the frozen engine (T11.65.15)

### Construction freeze versus trusted logical base

These are two different things and must not be conflated.

- The **construction freeze** pins the *untrusted engine* for one experiment:
  the exact `emit`/`emit_x86` bytes, the kernel library scripts and the stamped
  HOL image that a run is allowed to use. It is recorded by
  `research/sealed/frozen.json` and by the content-addressed store described
  below. It answers "with what did this run construct its answer?"
- The **trusted logical base** is HOL Light's kernel and its axioms. It is the
  small, audited core that checks every theorem; it is not the engine, and it
  does not grow when the engine changes. A new engine freeze — a different
  `emit` build, a different dependency closure, a re-minted `frozen.json` —
  does **not** widen the trusted base. The engine is untrusted by design; its
  output is admitted only if the kernel accepts it.

So re-freezing the engine is a statement about reproducibility of a construction,
not a claim that more of the system is trusted. The trusted base is the kernel
and axioms; it changes only by a decision record, never as a side effect of a
new engine build.

### The content-addressed store

`frozen.json` records a SHA-256 and a byte length for each engine binary, but a
hash does not keep the executable: a routine `cargo build --release` replaces
`target/release/emit` and `target/release/emit_x86`, and the recorded bytes are
gone. The store fixes that.

- Location: `research/sealed/artifacts/sha256/<sha256>.xz`.
- Each file is the XZ-compressed original artifact; its name is the SHA-256 of
  the *uncompressed* bytes. Decompressing a file and hashing the result must
  return the file name — that is the store's own integrity check.
- The store holds the freeze-critical executables the descriptor names
  (`emit` and `emit_x86`). `frozen.json` is the authority on which artifacts a
  run needs; the store supplies the bytes. The descriptor is read, never
  written, by these commands, and the freeze is not re-minted.
- The HOL image is **out of scope**: it is multi-gigabyte and is reconstructed
  from the stamped tree at `.bench/hol-light-stamp3`, not stored here.
- Budget: the two engine binaries compress to about 3.0 MB (the repository grew
  by under 3 MB), inside the 20 MB hard budget. If they had not fit, only the
  run-critical `emit_x86` would have been stored and the omission recorded.

The store is additive: the semantics of `frozen.json` are unchanged.

### Verify and restore

```
# check every stored artifact against the descriptor (offline)
python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json

# list what the descriptor names and what the store holds
python3 tools/frozen_artifact.py list --manifest research/sealed/frozen.json

# materialise the exact frozen bytes and verify the digest
python3 tools/frozen_artifact.py restore \
    --manifest research/sealed/frozen.json --name emit_x86 --to /tmp/emit_x86
```

`verify` fails when a descriptor artifact is missing from the store, when the
stored bytes hash to something other than the descriptor's digest, or when a
store file's content does not hash to its own name. It is wired into
`tests/xcii228_sealed_freeze.rs` (`the_frozen_artifacts_are_preserved_by_content_id`)
and runs without network access.

`restore` writes the stored bytes to the requested path, re-hashes them and
compares the result with the descriptor, so an experiment can be re-run against
the exact bytes the freeze pinned rather than against whatever the last build
left in `target/release/`.
