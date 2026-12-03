# XCII.29 — content-addressed proof-DAG overlap (Instrument 2)

- **Date:** 2026-12-03
- **Branch:** `staging`, HEAD `963d25b` at start, working tree clean.
- **This pass:** resumes the sequential sweep at the 16 ported tasks left
  `not run` below. Two completed (`x86.bignum_montsqr_p384`,
  `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT`); 14 remain
  (§6). One of the two is the first measured port that is not exactly 1.0, and
  its construct is identified in §3.1.
- **Purpose:** build a content-addressed proof-DAG exporter and run the
  generated-vs-human overlap for the 27 ported tasks and the two de-ported
  closes. Instrument 1 (XCII.27/28) counts primitive inferences and cannot
  distinguish a same-derivation paraphrase from an independent derivation.
- **No branch, commit or push.** `.bench/` is git-ignored.

## 1. Instrument

### 1.1 Recording (reused)

The raw stream is the one produced by the recording kernel
`.bench/hol-light-objects` (reused unchanged). Its `fusion.ml` appends, per
primitive inference, `rule(u8) | p0(u32) | p1(u32) | payload`; `IMPORT`
(rule 14) leaves carry the sequent of a theorem created before
`proof_record_begin ()`. `tools/export_proof_dag.sh` reuses XCII.28's
main-tactic scope: `proof_record_begin ()` is placed immediately before
`let <theorem> =`, and `proof_export` immediately after it. For the generated
side the emitted answer is hoisted into `let <base>_emitted_tactic = (<answer>);;`
*before* the begin mark, so its eager preamble is evaluated outside the DAG and
any theorem it creates is an IMPORT leaf; the theorem runs only the main tactic.

### 1.2 Node identity (new)

For node `n` with rule `r`, canonical payload `p`, parent identities `q0,q1`:

```
local(n) = SHA-256("HLNODE1\n" || r || p)
id(n)    = SHA-256("HLDAGN1\n" || local(n) || par(q0) || par(q1))
```

`par(q)` is `0x00` for an absent slot and `0x01 || tag(q)` otherwise, with
`tag(q)` the first 12 bytes of `id(q)`. `dag_digest` is SHA-256 over `id(n)` in
node-id order.

The identity covers the rule, the canonical parameters and the whole derivation
of each parent. Since every HOL Light primitive rule is a deterministic function
of its parameters and its parents' sequents, an identity determines the node's
sequent; including the sequent explicitly would not change the equivalence
classes.

### 1.3 Canonicalisation

- Bound term variables use de Bruijn indices (the scheme of
  `proof_object::canon_term`, reused).
- The `ABS` binder is encoded by its type only; its name is not observable.
- Type variables are renamed to their first-occurrence index in each payload.
- **Free term variables are renamed to their first-occurrence index in each
  payload** (`CanonMode::FreeRenamed`, the primary mode). This is a consistent
  alpha-renaming; free variables are implicitly universally quantified. §2.4
  shows why this matters: without it, two runs of the *same* tactic differ only
  by HOL's freshening counter and the DAGs diverge.
- `IMPORT` leaves are identified by their canonical sequent with the hypotheses
  sorted (a set), not by a theorem name.

### 1.4 Reused vs added

Reused: the recording kernel and raw format; the raw-stream framing and payload
encodings documented in `fusion.ml`; `proof_object`'s canonicalisation scheme for
bound variables; XCII.28's main-tactic scope and answer hoisting.
Added: `src/tools/proof_dag.rs` (content-addressing, sorted index files,
streaming overlap), `src/bin/proof_dag.rs` (`hash`/`merge`/`stats`),
`tools/proof_dag_build.py`, `tools/export_proof_dag.sh`.

Transport: the raw stream is consumed through a FIFO by `proof_dag hash` while
the proof runs, so the ~3 KB/node payload stream never reaches disk. A
file-backed mode exists for the determinism control.

## 2. Controls

### 2.1 Scope agrees with Instrument 1 and the two drivers differ

`PROOF_INF_BODY` in each driver is the same quantity XCII.28 reported. It agrees
exactly on every measured side (table in §2.5), so the DAG scope is the same
theorem body.

The generated driver is not the human file: it is the human file with the
measured theorem replaced by the hoisted emitted answer. For
`arm.bignum_sqr_p256k1_alt` the drivers are 12,086 bytes (human) and
358,600 bytes (generated, containing the emitted preamble and the
`emitted_tactic` binding), and the generated run evaluates that preamble. The
identical DAGs are therefore a result, not an artefact of running one file
twice.

### 2.2 Determinism

- `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` (human) was
  exported twice in separate processes: 7,724,720 nodes, digest
  `c236127fa0cd0f4d7f0c32606754ac446560d9260650587b1aa1339c44e2d1be` both times (second run retained at
  `.bench/xcii29/repeat/`).
- Under the primary free-renamed mode, the human and generated exports of
  `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` are two independent
  proof runs (different drivers, different processes) and gave the same digest
  `c236127fa0cd0f4d7f0c32606754ac446560d9260650587b1aa1339c44e2d1be`.
- The unit test `determinism_same_stream_same_digest` hashes the same raw stream
  twice and requires identical digests.
- Every port whose two sides are byte-verbatim **and evaluated in the same
  scope** reports identical human/generated digests in §3: 12 of the 13 ported
  tasks measured so far (§3.2). The thirteenth, `x86.bignum_montsqr_p384`, has
  the same tactic text but binds an inline helper inside the recorded body
  instead of importing it (§3.1); its digests differ.

### 2.3 Mutation controls

`src/tools/proof_dag.rs` unit tests build a synthetic raw stream and change one
component at a time; each asserts the digest (and the node tag) changes:

| control | mutation | test |
|---|---|---|
| rule | a `REFL` node becomes `ASSUME` with the same payload | `mutation_of_rule_changes_identity` |
| payload | `REFL x` becomes `REFL y` | `mutation_of_payload_changes_identity` |
| parent | a `MK_COMB` parent slot is repointed | `mutation_of_parent_changes_identity` |
| canonicalisation | binder names `x`/`y`; type variables `A`/`B` | `binder_names_are_not_observable`, `type_variable_names_are_not_observable` |
| free names | kept vs renamed | `free_variable_names_are_observable`, `free_variable_renaming_collapses_alpha_names` |

`mutation_of_parent_changes_identity` also shows the *slot* is observable: the
same parent set in a different slot changes the identity.

### 2.4 Why free-variable renaming is the primary mode

The same port (`arm.bignum_sqr_p256k1_alt`) measured under the two modes:

| mode | human distinct | generated distinct | shared | overlap | digests equal |
|---|---:|---:|---:|---:|---|
| names kept | 752,860 | 752,860 | 522,472 | 0.693982945 | no |
| free renamed | 587,826 | 587,826 | 587,826 | 1.000000000 | yes |

The input — the same tactic text and the same inference counts on both sides
(§2.5) — differs only in the names HOL's freshening counter gives to free
variables, and the names-kept DAG misreads that as a different derivation. The
free-renamed DAGs are identical. All measurements below use the free-renamed
mode.

### 2.5 Scope check against XCII.28

| task | human `PROOF_INF_BODY` | XCII.28 human | gen `PROOF_INF_BODY` | XCII.28 gen | human DAG nodes | gen DAG nodes |
|---|---:|---:|---:|---:|---:|---:|
| `arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | 13,402,150 | 13,402,150 | 13,402,150 | 13,402,150 | 13,229,705 | 13,229,705 |
| `arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | 16,566,040 | 16,566,040 | 16,566,040 | 16,566,040 | 16,314,826 | 16,314,826 |
| `arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | 11,619,852 | 11,619,852 | 11,619,852 | 11,619,852 | 11,442,975 | 11,442,975 |
| `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | 38,660,010 | 38,660,010 | 38,660,010 | 38,660,010 | 38,095,530 | 38,095,530 |
| `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | 43,825,385 | 43,825,385 | 43,832,948 | 43,832,948 | 43,223,694 | 43,230,875 |
| `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | 46,622,086 | 46,622,086 | 46,622,086 | 46,622,086 | 46,082,204 | 46,082,204 |
| `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` | 11,690,668 | 11,690,668 | 11,690,668 | 11,690,668 | 11,530,998 | 11,530,998 |
| `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` | 7,837,971 | 7,837,971 | 7,837,971 | 7,837,971 | 7,724,720 | 7,724,720 |
| `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` | 17,204,170 | 17,204,170 | 17,204,170 | 17,204,170 | 16,955,060 | 16,955,060 |
| `x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | 18,690,532 | 18,690,532 | 18,690,532 | 18,690,532 | 18,401,456 | 18,401,456 |
| `x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | 26,067,489 | 26,067,489 | 26,067,489 | 26,067,489 | 25,569,825 | 25,569,825 |
| `x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT` | 13,408,099 | 13,408,099 | 13,408,099 | 13,408,099 | 13,217,392 | 13,217,392 |
| `x86.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | 19,210,959 | 19,210,959 | 19,210,959 | 19,210,959 | 18,825,509 | 18,825,509 |
| `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | 9,019,424 | 9,019,424 | 8,535,257 | 8,535,257 | 8,882,442 | 8,408,211 |
| `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | 6,047,715 | 6,047,715 | 15,098,836 | 15,098,836 | 5,943,759 | 14,997,336 |

The DAG node count is below the inference count by 0.67–2.01 % because the
recording kernel increments the inference counter *before* a rule validates its
arguments (`bump_inferences` precedes the `failwith` branches in `fusion.ml`),
so an attempted-but-refused rule application is counted by Instrument 1 and has
no node. The effect is present on both sides and does not enter the overlap; on
`x86.bignum_montsqr_p384` it absorbs 382 of the 7,563-inference delta (7,181
more generated nodes than human nodes).

## 3. Measurement

`overlap = |internal distinct(gen) ∩ internal distinct(human)| / |internal
distinct(gen)|` over content identities; `reverse` swaps the sides; `Jaccard` is
intersection over union; `multiset` is `Σ min(count_gen, count_human) /
Σ count_gen` (the fraction of generated *inference instances* that are the same
node). The columns `gen leaves` / `human leaves` / `leaves overlap` report the
`IMPORT` leaves — theorems created before the recording began, i.e. library and
header lemmas — separately. They match almost exactly between the two sides, as
predicted, and are excluded from the internal figures: the internal nodes are
the discriminator.

| task | provenance | gen nodes | human nodes | gen distinct | human distinct | shared distinct | overlap | reverse | Jaccard | multiset | gen leaves | human leaves | leaves overlap | XCII.28 ratio | XCII.28 TV |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | ported | 13,229,705 | 13,229,705 | 1,089,587 | 1,089,587 | 1,089,587 | 1.000000000 | 1.000000000 | 1.000000000 | 1.000000000 | 1,838 | 1,838 | 1.000000000 | 1.000000 | 0.000000 |
| `arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | ported | 16,314,826 | 16,314,826 | 1,144,061 | 1,144,061 | 1,144,061 | 1.000000000 | 1.000000000 | 1.000000000 | 1.000000000 | 1,157 | 1,157 | 1.000000000 | 1.000000 | 0.000000 |
| `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | ported | 46,082,204 | 46,082,204 | 3,631,746 | 3,631,746 | 3,631,746 | 1.000000000 | 1.000000000 | 1.000000000 | 1.000000000 | 2,718 | 2,718 | 1.000000000 | 1.000000000 | 0.000000 |
| `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | ported | — | — | — | — | — | not run | — | — | — | — | — | — | — | — |
| `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | ported | — | — | — | — | — | not run | — | — | — | — | — | — | — | — |
| `arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | ported | 11,442,975 | 11,442,975 | 853,348 | 853,348 | 853,348 | 1.000000000 | 1.000000000 | 1.000000000 | 1.000000000 | 1,107 | 1,107 | 1.000000000 | 1.000000 | 0.000000 |
| `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | ported | 38,095,530 | 38,095,530 | 2,755,936 | 2,755,936 | 2,755,936 | 1.000000000 | 1.000000000 | 1.000000000 | 1.000000000 | 1,425 | 1,425 | 1.000000000 | 1.000000 | 0.000000 |
| `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | ported | — | — | — | — | — | not run | — | — | — | — | — | — | — | — |
| `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | ported | — | — | — | — | — | not run | — | — | — | — | — | — | — | — |
| `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` | ported | 11,530,998 | 11,530,998 | 803,096 | 803,096 | 803,096 | 1.000000000 | 1.000000000 | 1.000000000 | 1.000000000 | 1,161 | 1,161 | 1.000000000 | 1.000000 | 0.000000 |
| `arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT` | ported | — | — | — | — | — | not run | — | — | — | — | — | — | — | — |
| `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` | ported | 7,724,720 | 7,724,720 | 587,826 | 587,826 | 587,826 | 1.000000000 | 1.000000000 | 1.000000000 | 1.000000000 | 1,113 | 1,113 | 1.000000000 | 1.000000 | 0.000000 |
| `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` | ported | — | — | — | — | — | not run | — | — | — | — | — | — | — | — |
| `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` | ported | 16,955,060 | 16,955,060 | 1,141,987 | 1,141,987 | 1,141,987 | 1.000000000 | 1.000000000 | 1.000000000 | 1.000000000 | 1,293 | 1,293 | 1.000000000 | 1.000000 | 0.000000 |
| `x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | ported | 18,401,456 | 18,401,456 | 1,279,088 | 1,279,088 | 1,279,088 | 1.000000000 | 1.000000000 | 1.000000000 | 1.000000000 | 2,059 | 2,059 | 1.000000000 | 1.000000 | 0.000000 |
| `x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | ported | 25,569,825 | 25,569,825 | 1,378,239 | 1,378,239 | 1,378,239 | 1.000000000 | 1.000000000 | 1.000000000 | 1.000000000 | 1,344 | 1,344 | 1.000000000 | 1.000000 | 0.000000 |
| `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | ported | — | — | — | — | — | not run | — | — | — | — | — | — | — | — |
| `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | ported | — | — | — | — | — | not run | — | — | — | — | — | — | — | — |
| `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | ported | — | — | — | — | — | not run | — | — | — | — | — | — | — | — |
| `x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT` | ported | — | — | — | — | — | not run | — | — | — | — | — | — | — | — |
| `x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | ported | — | — | — | — | — | not run | — | — | — | — | — | — | — | — |
| `x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT` | ported | 13,217,392 | 13,217,392 | 892,915 | 892,915 | 892,915 | 1.000000000 | 1.000000000 | 1.000000000 | 1.000000000 | 1,296 | 1,296 | 1.000000000 | 1.000000 | 0.000000 |
| `x86.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | ported | 18,825,509 | 18,825,509 | 961,844 | 961,844 | 961,844 | 1.000000000 | 1.000000000 | 1.000000000 | 1.000000000 | 1,321 | 1,321 | 1.000000000 | 1.000000 | 0.000000 |
| `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | ported | 43,230,875 | 43,223,694 | 2,437,272 | 2,434,267 | 2,023,934 | 0.830409573 | 0.831434678 | 0.710749560 | 0.990270374 | 1,567 | 1,562 | 0.996148909 | 1.000172571 | 0.000045705 |
| `x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | ported | — | — | — | — | — | not run | — | — | — | — | — | — | — | — |
| `x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT` | ported | — | — | — | — | — | not run | — | — | — | — | — | — | — | — |
| `x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | ported | — | — | — | — | — | not run | — | — | — | — | — | — | — | — |
| `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | mixed | 8,408,211 | 8,882,442 | 542,914 | 613,272 | 386,027 | 0.711027898 | 0.629454793 | 0.501230265 | 0.889218797 | 1,162 | 1,179 | 0.994818653 | 0.946320 | 0.030153 |
| `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | structural | 14,997,336 | 5,943,759 | 797,750 | 439,964 | 273,386 | 0.342696333 | 0.621382659 | 0.283498975 | 0.327630705 | 1,092 | 1,077 | 0.961432507 | 2.496618 | 0.129538 |

Summary over the ported population actually measured (13 of
27): set overlap min 0.830409573, median 1.000000, max 1.000000; multiset
overlap min 0.990270374, median 1.000000, max 1.000000. 12 reach exactly
1.000000000 and have identical human/generated DAG digests; the thirteenth is
§3.1.

### 3.1 The one non-1.0 port: `x86.bignum_montsqr_p384`

This is the only measured port that is not 1.0. The cause is the **scope of an
inline `prove` helper**, not a different derivation. XCII.28 classifies this
task in its class 1 ("inline `prove` helper inside the main tactic",
`NUMBER_RULE` / `MOD_DOWN_CONV`). XCII.28 records the count delta; the DAG
instrument shows where that delta lands:

- In the human file the helper is a top-level binding at line 380 of
  `.bench/xcii29/x86__bignum_montsqr_p384__BIGNUM_MONTSQR_P384_CORRECT__human.ml`,
  before `proof_record_begin` at line 398. It is therefore an **IMPORT leaf**,
  not part of the measured body.
- In the generated driver the emitted answer is a tactic closure: `fun g -> try
  (( let mmlemma = prove (…) in … ) g with …)` (line 7672 of the `__gen.ml`
  driver). A closure's body runs when the tactic is applied, so this helper is
  evaluated **inside** the recorded body and is a derived sub-DAG.
- The `prove` text is byte-identical on the two sides (868 bytes compared
directly), and it is the same binding the human file has at top level. The
emitted answer is therefore the human tactic with that binding moved inside
the closure: the difference is scope, not text.
- Instrument 1 agrees: generated `PROOF_INF_BODY` 43,832,948 vs human
  43,825,385, **+7,563**, exactly the class-1 delta XCII.28 records for this
  task (`total_ratio` 1.000172571).

The DAG consequence is that `mmlemma` has a different identity on each side:
an internal node in the generated DAG, an import leaf in the human DAG. The
human proof re-enters the lemma through `RULE_ASSUM_TAC(fun th -> try MATCH_MP
mmlemma th with Failure _ -> th)`, so every node whose derivation consumes it
also changes identity. The two fringes are thin:

| quantity | value |
|---|---:|
| generated / human distinct | 2,437,272 / 2,434,267 |
| shared distinct | 2,023,934 |
| generated-only distinct | 413,338 |
| human-only distinct | 410,333 |
| generated-only *instances* | 420,605 of 43,229,308 (0.973 %) |
| multiset overlap | 0.990270374 |

Of those 420,605 generated-only instances, 7,181 are the helper's own proof
nodes (7,563 attempted inferences; 382 were refused and produced no node,
§2.5); the remaining 413,424 are sub-derivations that consume the helper. So
99.027 % of generated inference instances are content-identical nodes of the
human proof, and the 0.830 set overlap measures the leaf-vs-derived
substitution rather than an independent derivation. `arm.bignum_sqr_4_8` (0.3427) is what independence
looks like; this is not that. The two proofs establish the same lemma by the
same steps; they differ in whether that lemma is a node or an import, and the
content-addressed identity correctly propagates that difference to every
consumer.

This is a leak of the emitted answer's **scope**, exactly the construct the
brief names. It is not a leak of an ambient-state configuration (XCII.28's
class 2; §4) and not free-variable renaming (§2.4).

### 3.2 DAG digests of the measured ports

`free-renamed` mode; each entry is a port pair and `=` is
`human_dag_digest == generated_dag_digest`.

```
arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT
  human 2448650aaaff3e14c71344a5f4f4527ada69cb5ef3715888c813379f272156c9
  gen   2448650aaaff3e14c71344a5f4f4527ada69cb5ef3715888c813379f272156c9  =
arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT
  human 1498f18ab8b316a9aec5ebe1a7d8c683c17ab09824c06d4c058b36d14724f0ed
  gen   1498f18ab8b316a9aec5ebe1a7d8c683c17ab09824c06d4c058b36d14724f0ed  =
arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT
  human 2493674030089c31e398208864f2a45af2eb8b0cf407c863466f1510d118b917
  gen   2493674030089c31e398208864f2a45af2eb8b0cf407c863466f1510d118b917  =
arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT
  human 626b3c7a3dea46bc95d5431ca97069faa46cff3af716baf77a790e652a14adc6
  gen   626b3c7a3dea46bc95d5431ca97069faa46cff3af716baf77a790e652a14adc6  =
arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT
  human a2544ce439dc1820e043efa9f418ae58bf61453c312b29321286942baaf8403e
  gen   a2544ce439dc1820e043efa9f418ae58bf61453c312b29321286942baaf8403e  =
arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT
  human 10d941450b334a00d29a768d9d70199b148d8b06c43572516c47bea960f384e7
  gen   10d941450b334a00d29a768d9d70199b148d8b06c43572516c47bea960f384e7  =
arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT
  human c236127fa0cd0f4d7f0c32606754ac446560d9260650587b1aa1339c44e2d1be
  gen   c236127fa0cd0f4d7f0c32606754ac446560d9260650587b1aa1339c44e2d1be  =
x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT
  human 8c0b15e6c642b64e4f7d68e2b84de72158d7375dc6de686c4d4e2f33a7a69a70
  gen   8c0b15e6c642b64e4f7d68e2b84de72158d7375dc6de686c4d4e2f33a7a69a70  =
x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT
  human 7cb198be828b8623932c72f66facd9f55204054ca03c46be585568907fd51251
  gen   7cb198be828b8623932c72f66facd9f55204054ca03c46be585568907fd51251  =
x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT
  human 20ac4db50fa2c928139fba71bd1ebb5b750ee53ece6f5c3d6c152d53c4a3ab42
  gen   20ac4db50fa2c928139fba71bd1ebb5b750ee53ece6f5c3d6c152d53c4a3ab42  =
x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT
  human 2452a4c8bbf0d6f97632007b8d088342d6776b3e167e4fc3e41c2d9722006270
  gen   2452a4c8bbf0d6f97632007b8d088342d6776b3e167e4fc3e41c2d9722006270  =
x86.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT
  human d5163325b3d3417d2e2841d79662347e822dedcf4156c8e693a1b8d48891986d
  gen   d5163325b3d3417d2e2841d79662347e822dedcf4156c8e693a1b8d48891986d  =
x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT
  human 4de365509e635a630b31e317e366c2e55eb5343c466bfbc897f86c40be9e1d03
  gen   c40a8eeb493693fb871842c79d3be84e3f680647d238aa519565943e26000437  !=
```

### 3.3 Run conditions and commands

Host check before the run: `free -g` → 125 G total, 82 G free, 93 G available;
`df -h .` → 171 G free on the project volume (floor 3 G). One side at a time,
`-j1`; every heavy step goes through `tools/cap.sh --timeout … 12G` inside
`tools/export_proof_dag.sh`. No cap fired: every `cap.sh` line reports `rc=0`
and no `capped` result is recorded.

```
free -g; df -h .
python3 .bench/xcii29/sweep_rest.py 180   # 11:21:41–13:01:33 UTC
python3 .bench/xcii29/sweep_rest.py 124   # 13:05:36–14:24:46 UTC
python3 .bench/xcii29/merge_all.py
```

Defaults were used: `PROOF_DAG_MODE=fifo`, `PROOF_DAG_CANON=free`.

| side | wall s | nodes | peak RSS (KB) |
|---|---:|---:|---:|
| `x86.bignum_montsqr_p384` human | 2,943.2 | 43,223,694 | 1,019,164 |
| `x86.bignum_montsqr_p384` gen | 3,048.2 | 43,230,875 | 1,017,800 |
| `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` human | 2,373.8 | 46,082,204 | 1,147,044 |
| `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` gen | 2,376.3 | 46,082,204 | 1,120,908 |

`wall s` is the `secs` in `sweep_events.jsonl`; `peak RSS` is `cap.sh`'s
`max_process_vmhwm_kb`. Wall total 179 min of sweep (3 h 03 m including setup).
Peak anywhere in the pass: 1,147,044 KB = 1.09 GiB, 9.1 % of the 12 G cap.

## 4. Verdict

The ported population is the calibrating control. Of the 13 ported tasks
measured so far, **12** reach exactly 1.000000000 on set, reverse, Jaccard and
multiset overlap, with identical human/generated DAG digests. The instrument
therefore does what Instrument 1 could not: for those 12 it certifies *same
derivation*, not merely the same number of inferences.

The prediction "verbatim ports are exactly 1.0" is confirmed for every port
whose emitted answer is byte-verbatim **and evaluated in the same scope**, and
refuted only where the answer changes that scope. Exactly two constructs do so
in the ported population, and XCII.28 already names both:

1. **Inline goal-independent `prove` helper inside the tactic closure** (the
   `x86` families; XCII.28 class 1). Measured here on
   `x86.bignum_montsqr_p384`: set overlap 0.830409573, multiset 0.990270374,
   digests differ (§3.1). XCII.28 records the same construct on the other eight
   `x86` ports (+7,557/+7,563 on p384; +713,674…+721,340 on p521), so they are
   expected to be non-1.0 as well; none of those eight is measured here.
2. **Preamble ambient perturbation** (the ARM p521 family; XCII.28 class 2):
   count deltas of −4,472…+13,181 from evaluating the emitted preamble. That is
   a difference in the body text, so the DAGs should differ too. This is a
   prediction from XCII.28, not a measurement.

No third construct is observed. In particular, free-variable freshening alone
does not move the DAG (§2.4): the 11 ports measured in the previous pass and
the ARM p384 task measured here are exactly 1.0.

The instrument is therefore calibrated across the *same-scope verbatim* part of
the ported population (12 of 12 measured), and it is **not** calibrated across
all 27: the inline-helper and ambient-preamble ports legitimately read below
1.0. Because the same two constructs are recorded for the 14 still-unmeasured
ports, finishing the sweep is expected to add at most two more exact rows
(`arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` and
`arm.bignum_mul_6_12`, both Instrument-1 delta +0) and twelve non-1.0 rows.

This is a claim about the measured subset only: the 14 ported tasks listed as
not run in §6 are not claimed, and no de-ported close is affected.

`arm.bignum_sqr_4_8` lands at set overlap 0.342696333,
multiset 0.327630705 — independent of the human
derivation.

`arm.bignum_mul_4_8` lands at set overlap 0.711027898
(386,027 of 542,914
distinct generated nodes), reverse 0.629454793,
Jaccard 0.501230265, multiset
0.889218797. It is **not** an independent
derivation: 0.889218797 of its inference instances
are content-identical nodes of the human proof, and its import leaves are
0.994818653 the human's. It is also **not** a verbatim port:
its DAG digest differs and 0.288972102 of its distinct
internal nodes do not occur in the human proof. The description that fits both
facts is **(a) a same-derivation paraphrase with added/removed material** — the
shared core is the human derivation, with additional steps around it. The
evidence is decisive against (b) *independent* (an independent derivation looks
like `sqr_4_8`, an order of magnitude lower on the forward measures) and
decisive that the proof is not verbatim. Its `provenance` therefore stays
`mixed`; no evidence justifies moving it to `ported` (verbatim) or `structural`
(independent). No row of `research/axis-a/coverage.csv` is changed.

## 5. Tests

- `cargo test --offline`: all suites pass (the run output is kept at
  `.bench/xcii29/` next to the measurement logs).
- `cargo clippy --offline --all-targets -- -D warnings`: clean.
- `cargo test --offline --lib tools::proof_dag`: 17 tests, including the
  determinism and mutation controls of §2.2–2.3; the output is
  `.bench/xcii29/unit_tests.log` and `.bench/xcii29/clippy.log`.

## 6. Limits, stated plainly

- **Import leaves have no name.** The kernel stores `thm` values without
  theorem names, so a leaf is identified by its statement (hyps as a set plus
  conclusion), not by "name + statement". A human proof and a generated proof
  that use different library theorems with the same statement are
  indistinguishable at that leaf. This is a deviation from the brief's leaf
  identity and is not repairable without changing the kernel's theorem
  representation.
- **Free-variable renaming is an alpha-equivalence.** It is semantically
  faithful for statements but does identify two nodes that differ only by a
  consistent renaming of free variables. That is intended (and necessary to
  compare two runs of the same tactic), but it is a choice, not a theorem.
- **The sequent is not hashed explicitly.** The identity is
  `H(rule, canonical params, parent identities)`; it determines the sequent only
  because the kernel's primitive rules are pure functions of their arguments.
  If a rule consulted ambient state, two different sequents could share a step
  identity. The recording kernel's rules do not.
- **Parent identities are 96-bit tags.** Composition uses the first 12 bytes of
  the 256-bit identity (a Merkle tag), which bounds the parent vector to 12 bytes
  per node; a birthday collision at 96 bits is negligible at the measured node
  counts but is not zero. `dag_digest` itself uses the full 32-byte identities.
- **Leaf type-variable order.** A leaf's hypotheses are sorted as canonical
  byte strings, but type-variable indices are assigned in the original traversal
  order across the payload, so a hypothesis reordering that changes which
  hypothesis first mentions a type variable could in principle change a leaf's
  identity. It did not occur here for same-scope ports: all 12 report leaf
  overlap 1.000000000. The one exception, `x86.bignum_montsqr_p384`, reports
  0.996148909 because the helper is an import leaf on the human side and an
  internal node on the generated side (§3.1).
- **Attempts vs successes.** Instrument 1 counts attempted primitive
  applications; the DAG contains successful ones (§2.5). The two counts are not
  interchangeable.
- **The recording kernel is not the counting kernel.** `.bench/hol-light-objects`
  and `.bench/hol-light-hist` share `hol.ml`; only `fusion.ml` instrumentation
  differs. Both sides of every comparison ran under the recording kernel, so the
  overlap is internally consistent, but a node count here is not a replacement
  for XCII.28's `STAMP_INF_BODY`.
- **Not run.** The sweep is CPU-bound in the proof itself, not in the hashing:
  measured throughput this pass was 51.5–70.5 s per million DAG nodes on the
  p384 ports (p256 earlier: 20.6–55.6 s/M). A ~3 h window therefore covers two
  p384 ports. This pass measured `x86.bignum_montsqr_p384` and
  `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT`. The 14 tasks
  still not run total 2,819,575,235 XCII.28 inference instances ≈ 40–55 h of
  sequential proof time at the measured rates, so completing them is a
  multi-session job, not a ~3 h one. Their expected DAG behaviour is predicted
  by XCII.28's class (column 4 is XCII.28's §4 class):

  | task | XCII.28 nodes | Δ inferences | XCII.28 class | est h @60 s/M |
  |---|---:|---:|---|---:|
  | `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | 109,944,972 | +0 | exact | 1.8 |
  | `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | 116,489,331 | +7,563 | 1 inline helper | 1.9 |
  | `x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | 120,815,645 | +7,557 | 1 inline helper | 2.0 |
  | `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` | 121,286,806 | −3,562 | 2 ambient preamble | 2.0 |
  | `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | 122,927,283 | +7,557 | 1 inline helper | 2.0 |
  | `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | 134,766,926 | +3,096 | 2 ambient preamble | 2.2 |
  | `x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT` | 137,066,200 | +715,592 | 1 inline helper | 2.3 |
  | `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | 156,285,689 | +7,557 | 1 inline helper | 2.6 |
  | `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | 161,560,950 | +0 | exact | 2.7 |
  | `x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT` | 248,649,154 | +713,674 | 1 inline helper | 4.1 |
  | `x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | 263,187,826 | +721,340 | 1 inline helper | 4.4 |
  | `arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT` | 273,516,193 | +13,181 | 2 ambient preamble | 4.6 |
  | `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | 281,421,744 | −4,472 | 2 ambient preamble | 4.7 |
  | `x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | 571,656,516 | +716,768 | 1 inline helper | 9.5 |

  The sweep is resumable: `.bench/xcii29/run.py <tid>` and
  `.bench/xcii29/sweep_rest.py <minutes>` skip completed sides. No side was
  capped in this pass; no `capped` result is recorded.
- One export per side (the determinism control in §2.2 is the exception: one
  task was exported twice, and one derivation was exported independently as its
  human and generated sides).

## 7. Files

- `src/tools/proof_dag.rs`, `src/bin/proof_dag.rs` — new exporter and CLI.
- `tools/proof_dag_build.py`, `tools/export_proof_dag.sh` — driver.
- `src/tools/mod.rs` — module registration.
- `.bench/xcii29/` (git-ignored): `run.py`, `sweep_rest.py` (this pass's
  deadline-bounded resumer), `merge_all.py`, `sweep_events.jsonl`,
  `sweep{,2}.log`, per-side `.hash.json`, `.internal.idx`, `.leaves.idx`, `.ml`
  drivers, run logs and `overlap.json` / `overlap.tsv`.
- `research/receipts/xcii29-proof-dag.md` (this file).

Nothing under `src/episteme/**`, `src/native/**`, `Cargo.*`, `TODO.md`,
`README.md`, the evaluator, the held-out manifests or the corpus was changed.
