# XCII.104 — Evidence-schema corrections: withholding independence, typed evidence keys, revision binding, set equality, split emission paths (T11.16.1–T11.16.6)

Date: 5 December 2026. Tree: `staging` at `a01996c9b8e2e21a494f57a0b1cf98cf5fbd18e4`
(the parent of this commit). No `src/**` change is part of this commit.

Every number below is copied from a command run recorded here or from a committed
file. Machine-readable intermediates are under `.bench/xcii104/` (git-ignored).

> **Pre-existing tree note.** The working tree at the start of this task carried an
> uncommitted, non-compiling mid-edit of `src/tools/verdict.rs` (a T11.3.2 change that
> is not mine; it is missing `object_sha256` in a `StructuredVerdict` initializer).
> It was left untouched and is **not** in this commit. To avoid that broken file, the
> emitter build, the live XCII.30 run, `cargo clippy` and the full `cargo test` were
> run in a clean copy of HEAD (`git archive HEAD` → `.bench/xcii104/head`, with
> `.bench` symlinked to the real one). The committed files under test were copied
> into that clean copy and byte-compared (`same` for all seven). The generator and
> harness ran in the real tree with the real `.bench`.

## 0. Environment and resource cap

Verbatim `free -g` immediately before the harness run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          34           2           1          87          91
Swap:            125           0         125
```

Cap = `min(12G, available/3) = min(12G, 91/3 GB = 30G) = 12G`. Every build, test and
re-emission ran through `tools/cap.sh 12G`, one build at a time, no network. Disk:
`169G` free on the project volume.

Observed peaks (the `cap.sh` stderr line):

```
build emit/emit_x86 : rc=0 sampled_group_peak_rss_kb=1090520 max_process_vmhwm_kb=1073268
XCII.30 live (4)    : rc=0 sampled_group_peak_rss_kb=2765276 max_process_vmhwm_kb=1377420
nonregress.py (253) : rc=1 sampled_group_peak_rss_kb=208964  max_process_vmhwm_kb=186804
```

`nonregress.py` exits `1` because its `--mode answer` serialisation is the **wrong path**
for the four p25519 rows; that is the recorded XCII.87 behaviour, not an emit failure
(`EMIT_FAILED=0`). See §4.

---

## 1. The new schema

### 1.1 `research/axis-a/evidence-dimensions.csv`

The two new leading columns are `evidence_key` and `evidence_key_reason`; the nine
dimensions and their reasons follow. Header:

```
task,evidence_key,evidence_key_reason,historically_accepted,valid_proof,currently_reproducible,dependency_closed,artifact_bound,independently_constructed,statement_bound,revoked,currently_admissible,historically_accepted_reason,valid_proof_reason,currently_reproducible_reason,dependency_closed_reason,artifact_bound_reason,independently_constructed_reason,statement_bound_reason,revoked_reason,currently_admissible_reason
```

### 1.2 `research/axis-a/evidence-keys.csv` (new)

Header:

```
task,artifact,statement,certificate,semantics,dependencies,evidence_key,evidence_key_reason
```

Each component is a 64-hex digest or the literal `unknown`; `evidence_key` is a 64-hex
digest or `unknown`.

### 1.3 `research/axis-a/current-emission.csv` (T11.16.4/T11.16.6)

Header:

```
task,emission_path,emitted_sha256,audit_sha256,matches,command,compiler_revision,emitter_sha256,emitter_bytes_sha256
```

- `emission_path` ∈ `{standard, inlined_answer}`.
- `compiler_revision` is the git revision the emitter was built from
  (`a01996c9b8e2e21a494f57a0b1cf98cf5fbd18e4`).
- `emitter_sha256` is the SHA-256 of the built emitter executable
  (`target/debug/emit` for ARM, `target/debug/emit_x86` for x86).
- `emitter_bytes_sha256` is the SHA-256 of its ELF `.text` bytes, taken through
  `objcopy -O binary --only-section=.text` (the same code-identity convention as
  `src/tools/dropin.rs`).

### 1.4 `research/protocols/withholding.json` (new)

Names the protocol (`target-proof-withholding`, v1), the withheld artifacts
(`human_target_proof`, `preproved_equivalent_theorem`), the required record fields,
the criterion, and an empty `records` map (no run exists).

---

## 2. T11.16.1 / T11.16.2 — independent construction is a withholding protocol

`independently_constructed` is now evaluated in this fail-closed order:

1. a coverage row whose `construction` starts `transplanted:` → **`no`** (the human
   target proof body was used, so it was not withheld — disclosed non-independent by
   definition);
2. an entry in `research/protocols/withholding.json` with `verified = true`, a
   non-empty `withheld` list and a `receipt` → **`yes`**;
3. otherwise → **`unknown`**.

`construction = generated` is **not read** for this cell, and an identical answer
SHA-256 is **not** evidence of independence (it is deterministic reproducibility).

### Counts before → after (a01996c → this commit)

| Column | Before | After |
|---|---|---|
| `historically_accepted` | yes=253 | yes=253 |
| `valid_proof` | yes=253 | yes=253 |
| `currently_reproducible` | yes=253 | yes=253 |
| `dependency_closed` | yes=253 | yes=253 |
| `artifact_bound` | yes=253 | yes=253 |
| **`independently_constructed`** | **unknown=253** | **yes=0, no=44, unknown=209** |
| `statement_bound` | unknown=253 | unknown=253 |
| `revoked` | no=253 | no=253 |
| **`currently_admissible`** | **unknown=253** | **unknown=253** |
| `evidence_key` | *(absent)* | available=0, unavailable=253 |

The 44 `no` rows are exactly the accepted tasks whose coverage construction is
`transplanted:*` (set equality checked: `no-set == transplanted set`, 44 rows). The
209 `generated:*` accepted rows are `unknown`, not `yes`.

### Exactly what would make `independently_constructed = yes` for the 209 generated rows

For each task, a record in `research/protocols/withholding.json`:

```json
{
  "task": "<task>",
  "protocol": "target-proof-withholding",
  "withheld": ["human_target_proof", "preproved_equivalent_theorem"],
  "receipt": "research/receipts/<run>.md",
  "receipt_sha256": "<64-hex>",
  "verified": true,
  "sealed_at": "<ISO-8601>"
}
```

plus a committed receipt proving, for that task, that (a) the human target proof and
any pre-proved equivalent theorem were withheld from the constructor for the whole
derivation, and (b) the constructor derived the answer from the executable/spec only,
with the result kernel-checked. Until such records exist the answer is `unknown`;
re-running one compiler to identical bytes does not change it.

---

## 3. T11.16.3 — typed evidence key and key-based admission

### Components

| Component | Populated (64-hex) only when | Source |
|---|---|---|
| `artifact` | `artifact_bound = yes` | `artifact-bindings.csv` `object_sha256` (live hash verified) |
| `statement` | `statement_bound = yes` | `expected-statements.csv` (absent today) |
| `certificate` | `currently_reproducible = yes` | audit `answer_sha256` (the emitted proof certificate) |
| `semantics` | the ISA model file exists | SHA-256 of `.bench/s2n-bignum/<arch>/proofs/base.ml` |
| `dependencies` | `dependency_closed = yes` | SHA-256 of `dependency-closure/v1` canonical JSON `{axiom_mask_ids,nhyps,nfrees}` |

### Key definition

```
material = "evidence-key/v1\n"
         + "artifact="     + <hex-or-None> + "\n"
         + "statement="    + <hex-or-None> + "\n"
         + "certificate="  + <hex-or-None> + "\n"
         + "semantics="    + <hex-or-None> + "\n"
         + "dependencies=" + <hex-or-None> + "\n"
evidence_key = SHA-256(material)
```

Any non-64-hex (including `unknown`) component makes the key unavailable (`unknown`)
with a reason listing the missing components. Example: the control-1 `artifact=b…`
row hashes to
`6685a0ed1b4e6de3d0d4236a958233d3219f1332d8872a2e667d68e43b66149d`.

### Admission rule

A task is admitted only when **every** observation has an available key and all those
keys are identical. A shared task name with an unavailable key is a name-only match and
is refused; two observations with different keys are refused. Implemented in
`admission_result()` and exposed as `--check-admission PATH`.

Today `statement` is `unknown` for all 253 rows, so all 253 keys are unavailable and
`evidence_key_admitted = 0` — the fail-closed result, consistent with
`currently_admissible = unknown` for every row. The `certificate`, `artifact`,
`semantics` and `dependencies` components are populated (`semantics` 253/253), so the
key becomes available the moment a per-task statement digest exists.

---

## 4. T11.16.4 / T11.16.6 — revision-bound emission, split paths

### Harness output (standard path), verbatim

```
$ CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 3600 12G -- python3 .bench/xcii39/nonregress.py
accepted_rows=253
audit_entries_matching_rows=253
missing_from_audit=0 []
emitted_and_compared=253
MATCH=249
MISMATCH=4
  arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT
    want=6a111aeca4bd365d87da6e24ae904732f0ae1cb87f762ad0e64b77a3372f93f6
    got =990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1
  arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT
    want=3523564a9b84717cbf943dbe17e6ef58e46c8bfccf4dd10015f6d62a96339ff0
    got =e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b
  arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT
    want=c726f93a51aa49f073557b56a81dedf351c2918eaccf94d61a84a40feb4b9eb8
    got =b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae
  arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT
    want=04025ca8e3600a7a7deb42efa388b391af687cf2b42171a5ca8bf8980ed92926
    got =0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430
EMIT_FAILED=0
cap.sh: group=616720 rc=1 sampled_group_peak_rss_kb=208964 max_process_vmhwm_kb=186804
```

### Live `inlined_answer` path (the four p25519 rows), verbatim

```
$ TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii102/p25519-4.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii102/live-p25519 \
  cargo test --offline --test xcii30_identity \
  live_answers_match_the_audit_identities -- --nocapture
running 1 test
ROUTE class=D1 correction=add-constant-top-bit selector=per-limb-csel operands=equal limbs=4
test live_answers_match_the_audit_identities ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 1.01s
cap.sh: group=613832 rc=0 sampled_group_peak_rss_kb=2765276 max_process_vmhwm_kb=1377420
```

### Emitter digests (from the built binaries)

```
revision a01996c9b8e2e21a494f57a0b1cf98cf5fbd18e4
emitter_sha256        arm b4fc6989946086af028f473876e8c4acdb86fcb3ca613f3ef1aeeb7072baa653
emitter_bytes_sha256  arm fc3dde585fa27d6355ed6fc1ee5b38adb31be6fbde5c279cece83faae74ea03a
emitter_sha256        x86 9c23ce3716f11ce6d23ba1423aad6eb20776b78feddb24b5399be5db8fe28116
emitter_bytes_sha256  x86 3fc6b1d04191b4e17adb08e6db3dd8363b90795b51d864996878f1d4eb4af4cb
```

### Path split

```
rows 253
emission_path standard: rows=249 matches=yes=249
emission_path inlined_answer: rows=4 matches=yes=4
matches yes=253
```

**Reproducibility of one path never establishes the other.** The 249 `standard` rows are
byte-identical under `--mode answer`; the 4 `inlined_answer` rows are *not* the same
serialisation (the harness's four MISMATCH lines above are that difference), and are
established only by the live `inlined_answer` path. Both were actually run.

### Positive control: committed emission re-checked against the built emitters

```
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
rows 253
currently_reproducible_yes 253
currently_reproducible_not_yes 0
exit=0
```

The recorded `emitter_sha256` equals the current binary digest for both arches
(`match True` for ARM and x86), and `compiler_revision` is
`a01996c9b8e2e21a494f57a0b1cf98cf5fbd18e4` on every row.

### Stale-emitter negative control

```
$ python3 tools/evidence_dimensions.py --check-emission .bench/xcii104/ctrl-emission-stale.csv
  arm.example.TASK_CORRECT: currently_reproducible=unknown reason=stale-emitter-digest:recorded=0000000000000000000000000000000000000000000000000000000000000000:current=b4fc6989946086af028f473876e8c4acdb86fcb3ca613f3ef1aeeb7072baa653
rows 1
currently_reproducible_yes 0
currently_reproducible_not_yes 1
exit=1
```

`tests/evidence_key.rs::a_stale_emitter_digest_is_not_currently_reproducible` asserts
both directions: the built digest is reproducible (exit 0) and a flipped digest is not
(exit 1, reason `stale-emitter-digest`).

---

## 5. T11.16.5 — exact set equality, not cardinality

`tests/admissibility_guard.rs` now parses each row into a task key, **rejects duplicate
task keys**, and requires the evidence task set to **equal** the `official_accepted`
coverage set. It also fails if an accepted `transplanted:*` row is not
`independently_constructed = no` (T11.16.2). The conjunction check is unchanged.

### Negative control: one duplicate + one omission, same cardinality

Three evidence rows `a, b, b`; three accepted tasks `a, b, c`:

```
negative control refusal: duplicate task b (2 rows); missing accepted task c
test exact_task_set_equality_not_cardinality ... ok
```

The cardinality test (`rows == accepted`) would have passed 3 == 3; the set-equality
check fails, naming both the duplicate and the omission.

---

## 6. Negative controls (all run, output verbatim)

### Control 1 — two rows for one task, different artifact digests

```
$ python3 tools/evidence_dimensions.py --check-admission .bench/xcii104/ctrl-admission-different-artifact.csv
observations 2
admitted 0
refused 1
  refuse arm.example.TASK_CORRECT: conflicting-evidence-keys:4eab1fe2f8c9c6a56fb9340d98f312caab3d1b2b7843735826881d282eb4b504,6685a0ed1b4e6de3d0d4236a958233d3219f1332d8872a2e667d68e43b66149d
exit=1
```

### Control 2 — a name-only match

```
$ python3 tools/evidence_dimensions.py --check-admission .bench/xcii104/ctrl-admission-name-only.csv
observations 2
admitted 0
refused 1
  refuse arm.example.TASK_CORRECT: name-only-match:evidence-key-unavailable
exit=1
```

### Control 3 — a stale emitter digest

Shown in §4 above (`currently_reproducible=unknown`, exit 1).

### Positive control — identical available keys are admitted

The sibling test `identical_available_keys_are_admissible` writes two observations with
the same five components and asserts `--check-admission` exits 0 with `admitted 1`, so
the checker is not vacuous.

---

## 7. Validation

Targeted (clean HEAD copy, exact files later committed):

```
$ cargo test --offline --test admissibility_guard --test evidence_key
running 2 tests
test exact_task_set_equality_not_cardinality ... ok
test admissibility_yes_requires_every_conjunct_yes ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

running 4 tests
test two_rows_for_one_task_with_different_artifact_digests_are_not_admissible ... ok
test a_name_only_match_is_not_admissible ... ok
test identical_available_keys_are_admissible ... ok
test a_stale_emitter_digest_is_not_currently_reproducible ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Full suite (clean HEAD copy):

```
$ TEKMERION_PROFILE_MEASUREMENTS=/mnt/1tb_kingston/Tekmerion/.bench/xcii28/measurements.json \
  tools/cap.sh --timeout 3500 12G -- cargo test --offline
RC=0
test binaries: 95   passed: 1080   failed: 0   ignored: 6
```

Honest note: the first full-suite run failed **only**
`tests/provenance_span.rs::profile_block_matches_fresh_generation_when_measurements_are_present`,
because that test embeds the measurement-file path and the clean copy is at a different
path from the committed block. It is unrelated to this work: running the same test with
`TEKMERION_PROFILE_MEASUREMENTS` pointing at the committed measurement file passes
(11 passed), and the full rerun above is `RC=0`. The main tree cannot run the suite at
all until the pre-existing broken `src/tools/verdict.rs` mid-edit is resolved.

Clippy (clean HEAD copy):

```
$ cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized] target(s) in 5.09s
cap.sh: group=629419 rc=0 sampled_group_peak_rss_kb=2910564 max_process_vmhwm_kb=856696
```

Ledger unchanged (not touched):

```
$ python3 -c 'import csv,collections; print(collections.Counter(r["status"] for r in csv.DictReader(open("research/axis-a/coverage.csv"))))'
Counter({'unsupported': 643, 'official_accepted': 253, 'superseded': 2})
$ git --no-pager diff --stat -- research/axis-a/coverage.csv
(no output)
```

No artifact hash or emission byte was changed: `current-emission.csv` records the same
audited `answer_sha256` values for all 253 accepted tasks (`matches=yes` 253/253);
`artifact-bindings.csv` is untouched.

---

## 8. Files and what was not done

Files changed/added by this work:

- `tools/evidence_dimensions.py` — withholding-based independence, typed
  `evidence_key`, revision-bound `current_emission_dimension`, split-path schema,
  `--check-admission` / `--check-emission`.
- `research/axis-a/evidence-dimensions.csv` — regenerated; new `evidence_key` columns.
- `research/axis-a/evidence-keys.csv` — new: five typed components + key per task.
- `research/axis-a/current-emission.csv` — regenerated with `emission_path`,
  `compiler_revision`, `emitter_sha256`, `emitter_bytes_sha256`.
- `research/protocols/withholding.json` — new protocol definition, zero records.
- `tests/admissibility_guard.rs` — exact set equality, duplicate rejection, transplant
  check, set-equality negative control.
- `tests/evidence_key.rs` — new: key admission and revision-binding tests.
- `research/receipts/xcii104-evidence-key.md` — this receipt.
- `TODO.md`, `CHANGELOG.md` — status and entry.

Honest limits / not done:

- `independently_constructed` is `unknown` for the 209 generated rows: no withholding
  protocol has been run. The required record is specified in §2.
- `statement_bound` remains `unknown` for all 253, so the typed evidence key is
  unavailable for all 253 and no task is admitted by key. That is the fail-closed
  result; the key becomes usable when `research/axis-a/expected-statements.csv` exists.
- The pre-existing broken `src/tools/verdict.rs` mid-edit was not fixed and not
  committed; builds/tests were run against a clean copy of HEAD as described at the top.
- No `src/**`, `coverage.csv`, aggregates, `REPORT.md` counts,
  `.bench/s2n-bignum-bench/**`, evaluator/setup/objects, README or tags were touched.
