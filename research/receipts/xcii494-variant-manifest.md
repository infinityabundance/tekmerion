# XCII.494 (T11.89.8) — frozen variant manifest for the XCII.464 population

## 0. Resource record

Offline, standard-library Python only. No HOL run, no cargo build, no network.
The tool reads `.bench` bytes and the checked kernel-verdict transcripts and writes
three files under `research/`. It never rewrites `research/experiments/xcii464/manifest.json`.

## 1. Deliverable and files

- `tools/variant_manifest.py` — the shipped generator (new).
- `research/experiments/xcii464/variant-manifest.json` — 150 per-variant identities (new).
- `research/experiments/xcii464/variant-manifest.md` — per-operator summary (new).
- `research/receipts/xcii494-variant-manifest.md` — this receipt (new).

The original `research/experiments/xcii464/manifest.json` is read and left unchanged;
its digest is recorded inside the generated manifest as `source_manifest_sha256`.

## 2. What the manifest binds

For each of the 3 operators × 50 variants, enumerated from the committed generator
manifest (`operators_order`, then `operators[op].variants[].index`) rather than a
hard-coded list, the tool records:

- `task`, `operator`, `index`;
- `object_path`, `object_sha256` — recomputed from the object bytes and refused if it
  disagrees with the committed manifest;
- `query_path`, `query_sha256` — recomputed from the query bytes and refused if it
  disagrees with the committed manifest;
- `answer_path`, `answer_sha256`, `answer_bytes` — recomputed from the answer bytes, or
  `null` when the answer is absent (`not-emitted`, never invented); where the answer is
  the committed manifest's own emitted answer, its recorded digest and size are enforced;
- `conclusion_sha256` — from the checked kernel verdict, else `null`;
- `kernel_status` — `checked`, `emitted-unchecked`, or `not-emitted`;
- `admission_class` — `admitted`, `ObjectMismatch`, `ConclusionMismatch`, or `not-checked`.

Kernel verdicts come from the checked register transcripts
(`.bench/xcii474/sealed_<NNN>/verdict.transcript`, XCII.474). The register verdict's
`object_sha256` is cross-checked against the recomputed object digest, so a verdict can
only bind the exact executable it was minted on. The frozen conclusion is derived, not
typed: it is the single agreed `conclusion_sha256` across the register variants whose
`generated_query_equals_frozen` is true (23 variants, all `00dd0e49…`).

The schedule checked baseline is the `ac6c4c0e…` answer group (27 variants): a schedule
variant is `checked` iff its emitted answer is byte-identical to the manifest's
`baseline_original.answer_sha256`, transferring the already-minted original verdict at
the answer-digest level (XCII.492 §6). Every other emitting schedule variant is
`emitted-unchecked`. The instruction-substitution operator has no checked verdict
(XCII.489/490/491), so every emitting variant is `emitted-unchecked`.

## 3. Exact commands and verbatim output

### 3.1 Generate the manifest

```
$ python3 tools/variant_manifest.py 2>&1 | tail -20
variant_manifest: 150 entries from research/experiments/xcii464/manifest.json
operator                  total emitted checked admitted ObjectMismatch ConclusionMismatch not-checked not-emitted
register_permutation         50      50      50        0             23                27           0          0
schedule_reordering          50      50      27        0             27                 0          23          0
instruction_substitution     50      50       0        0              0                 0          50          0
all                         150     150      77        0             50                27          73          0
wrote research/experiments/xcii464/variant-manifest.json
wrote research/experiments/xcii464/variant-manifest.md
```

### 3.2 Per-operator counts read from the manifest

```
$ python3 - <<'PY'
import json
d=json.load(open('research/experiments/xcii464/variant-manifest.json'))
order=d['operators_order']
cols=['total','emitted','checked','admitted','object_mismatch','conclusion_mismatch','not_checked','not_emitted']
print('operator'.ljust(24),*(c.rjust(18) for c in cols))
for op in order:
    c=d['counts'][op]
    print(op.ljust(24),*(str(c[k]).rjust(18) for k in cols))
tot={k:sum(d['counts'][o][k] for o in order) for k in cols}
print('all'.ljust(24),*(str(tot[k]).rjust(18) for k in cols))
PY
operator                              total            emitted            checked           admitted    object_mismatch conclusion_mismatch        not_checked        not_emitted
register_permutation                     50                 50                 50                  0                 23                 27                  0                  0
schedule_reordering                      50                 50                 27                  0                 27                  0                 23                  0
instruction_substitution                 50                 50                  0                  0                  0                  0                 50                  0
all                                     150                150                 77                  0                 50                 27                 73                  0
```

### 3.3 Deterministic output (second run byte-identical)

```
$ sha256sum research/experiments/xcii464/variant-manifest.json research/experiments/xcii464/variant-manifest.md
f7c3a44dfb48f5679572e824fc03067237d9ed485aabdca7adcc4fe6f67c6a40  research/experiments/xcii464/variant-manifest.json
36207432d7c1b9cfad1d8adb117f849149731157fc18158d0bab44cdf79afa2a  research/experiments/xcii464/variant-manifest.md
$ python3 tools/variant_manifest.py > /dev/null && sha256sum research/experiments/xcii464/variant-manifest.json research/experiments/xcii464/variant-manifest.md
f7c3a44dfb48f5679572e824fc03067237d9ed485aabdca7adcc4fe6f67c6a40  research/experiments/xcii464/variant-manifest.json
36207432d7c1b9cfad1d8adb117f849149731157fc18158d0bab44cdf79afa2a  research/experiments/xcii464/variant-manifest.md
```

### 3.4 Receipt lint

```
$ python3 tools/receipt_lint.py
receipt_lint: 7 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
receipt_lint: 0 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

### 3.5 Working-tree state

```
$ git status --short
?? research/experiments/xcii464/variant-manifest.json
?? research/experiments/xcii464/variant-manifest.md
?? research/receipts/xcii494-variant-manifest.md
?? tools/variant_manifest.py
```

## 4. Per-operator table and identity classes

| operator | total | emitted | checked | admitted | ObjectMismatch | ConclusionMismatch | not-checked (emitted-unchecked) | not-emitted |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| register_permutation | 50 | 50 | 50 | 0 | 23 | 27 | 0 | 0 |
| schedule_reordering | 50 | 50 | 27 | 0 | 27 | 0 | 23 | 0 |
| instruction_substitution | 50 | 50 | 0 | 0 | 0 | 0 | 50 | 0 |
| **all** | 150 | 150 | 77 | 0 | 50 | 27 | 73 | 0 |

Identity refusal classes are read per variant:

- **register_permutation.** All 50 are kernel-checked (`status=checked`, `hyp=0`,
  `frees=0`, `axiom_mask=1,2,3`). 23 have the frozen conclusion `00dd0e49…` and differ
  from the pinned original object, so they are `ObjectMismatch`; 27 re-derive the
  code-span/exit numerals to `f24c04a5…` (23) or `dacc06d1…` (4), so they are
  `ConclusionMismatch`. No variant is `admitted` because no object equals the pinned
  original.
- **schedule_reordering.** The 27 `ac6c4c0e…` answers are byte-identical to the checked
  original answer and are the checked baseline; each still differs from the pinned
  original object, so admission refuses them by `ObjectMismatch`. The remaining 23 emit
  but carry no checked verdict: 14 in the `2e636a1e…` group (XCII.492 §5, never closed)
  and 9 in the `41effe8f…` (000, 016), `05524833…` (035–040) and `6b7efd07…` (041)
  groups (XCII.483). They are `emitted-unchecked` / `not-checked`.
- **instruction_substitution.** All 50 emit after the XCII.490/491 fixes; none has a
  checked verdict, so all 50 are `emitted-unchecked` / `not-checked`.

## 5. Answer provenance

The tool prefers the committed manifest's own emitted answer and fills only absent
answers from the receipted re-emission that binds the same frozen object+query:

- register: 50 answers from `.bench/xcii464/answer/register_permutation_*.generated.answer`;
- schedule: 50 answers from `.bench/xcii464/answer/schedule_reordering_*.generated.answer`
  (the nine formerly-refused indices 000, 016, 035–041 are byte-identical to
  `.bench/xcii483/answer/…`, which is the fallback when the XCII.464 file is absent);
- substitution: 12 answers from `.bench/xcii464/answer/instruction_substitution_*.generated.answer`
  and the other 38 from `.bench/xcii490/answer/<NNN>.answer` (XCII.490/491; the 12
  committed answers are byte-identical across the two revisions, per XCII.491 §4).

Each `answer_path` in the JSON names the exact corpus a variant's answer came from.

## 6. Boundary

- The manifest is a **frozen population identity**, not a new benchmark row. It adds no
  synthesis, no target, and no admitted variant.
- **Admission remains separate.** The strict-admission gate still binds the pinned
  original object (`2cd7c6ce…`), so every variant here is refused on identity. The
  manifest lets a later admission attempt bind each variant's own executable and
  statement; it does not itself admit anything (`admitted = 0` for every operator).
- **Coverage is unchanged.** The population is the same 3 × 50 variants; the register
  and schedule `checked` counts (50 and 27) restate already-recorded kernel verdicts,
  and the substitution operator has no new verdict.
- Emission is not checking. The 73 `not-checked` emitted variants remain unverified; the
  manifest records that explicitly rather than implying closure.

## 7. Determinism and lint

The JSON is emitted with fixed key order, entries sorted by `(operator, index)`, and
indent 2, so the second run reproduces §3.3 exactly. The tool refuses (non-zero exit,
no output written) on a missing object/query/register-verdict, or on any digest or size
that disagrees with the committed manifest; a missing answer is reported as
`not-emitted`, never invented.
