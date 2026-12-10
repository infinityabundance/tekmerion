# XCII.443 — documentation and release-preparation audit (three passes)

base=b5595d0a961a0e08dac500f86a6aacbcd4bcfa3e branch=staging remote=b5595d0a961a0e08dac500f86a6aacbcd4bcfa3e worktree=dirty

## 1. Scope and environment

- Repository: `/mnt/1tb_kingston/Tekmerion`; branch `staging`; base `b5595d0`.
- Date: 2026-12-10.
- No network; no HOL invocation. This is a documentation and release-preparation
  task, not proof work.
- Allowed writes: `README.md`, `CHANGELOG.md`, `SOUNDNESS.md`, `research/CLAIMS.md`,
  `research/release-checklist.md`; `Cargo.toml` and `Cargo.lock` for the version
  bump only; this receipt. `src/**`, the kernel, `TODO.md`, `tools/*.ml`, existing
  receipts and `research/axis-a/**` were not edited.
- The only test command that allocates was run under `tools/cap.sh 8G`.
- Memory before the long run (from `free -g`): `total 125`, `used 53`,
  `free 2`, `buff/cache 67`, `available 71`. Available 71 GB ≥ 3 × 8 GB.

## 2. Pass 1 — factual staleness

Files scanned in full: `README.md` (all 366 lines before the edit), then
`SOUNDNESS.md`, `research/CLAIMS.md`, `research/release-checklist.md` and
`CHANGELOG.md`.

| File | Line(s) | Change |
| --- | --- | --- |
| `README.md` | 13 | `0.4.1` / "as of 4 December 2026" → `0.5.0` / "as of 10 December 2026". |
| `README.md` | 27–68 | Added the `## Current milestone` section and `### Reproduce the x86 madd result` (Pass 3). |
| `README.md` | 75 | Results row: `115/898` generated text-structural / 255-row denominator / `211 generated` → `117/898` structural-token / 256 accepted / `212 generated`; the 256th cites `xcii438`/`xcii440`, not the old hand-guided `xcii403` framing. |
| `README.md` | 116 | Machine-code opening: `115 generated text-structural`, 255 in total, `211 generated` → `117 structural-token`, 256 in total, `212 generated`; the x86 `madd` row is now the 256th emitter-reproduced row, not a superseded port. |
| `README.md` | 126 | Coverage `28.40% (255/898)` → `28.50% (256/898)`; solver split `186 of 255` → `187 of 256`; added the emitter-only x86 `madd` close. |
| `README.md` | 128 | Replaced the old T11.65 update with the XCII.438/XCII.440 `CheckedVerdict`, `checked` not strictly admitted, and the preserved 255-row receipts. |
| `README.md` | 130 | Scoped the four-axis `255/255` figures to the prior 255-row population and added the 256th `CheckedVerdict` note. |
| `README.md` | 134 | Scoped the token-detector figures to the prior 255 and stated that the 256th is templated, not independent synthesis. |
| `README.md` | 154 | "What is not claimed": 255 → 256 accepted; 256th is `independently_constructed: false` and `checked`, not strictly admitted. |
| `README.md` | 247 | Quickstart `v0.4.1` / `0.4.1` → `v0.5.0` / `0.5.0`. |
| `README.md` | 327 | Ledger provenance `116 structural / 72 / 67`, construction `211/44` → `117 / 72 / 67`, `212/44`. |
| `README.md` | 336–340 | Removed "two remaining XCII.58 `madd` closes remain disclosed ports"; the x86 row is now emitter-reproduced and `checked`, but templated. |
| `README.md` | 362–363 | Four-axes item 4 scoped to the prior 255-row set; the 256th is noted separately as checked/templated. |
| `README.md` | 366–367 | Same scoping note at the end of item 4. |
| `research/CLAIMS.md` | 27 | Summary row iii notes the 256th is `independently_constructed: false`. |
| `research/CLAIMS.md` | 63–70 | `official_accepted: 255` → `256`; x86 `135 of 435` → `136 of 435`; README coverage note updated to 28.50% (256/898). |
| `research/CLAIMS.md` | 193–199 | Clarified the 255-row replay population and that the 256th is a separate `CheckedVerdict`, checked not admitted. |
| `research/CLAIMS.md` | 251–255 | Current ledger origin split `212 generated / 44 transplanted` (211/44 over the prior 255); 256th is templated/false. |
| `research/CLAIMS.md` | 267–268 | "211 generated rows" scoped to the prior 255 plus the 256th. |
| `research/CLAIMS.md` | 387–390 | Standing non-claims: current coverage 256/898; 255/255 scoped to the prior set; the 256th checked, not in the replay. |
| `research/CLAIMS.md` | 462–474 | Appended the T11.72.7 hand-choice correction: 1 routine-specific hand-authored text + 0 still-hand-supplied historical items (13 derived, 5 no longer needed of 18). |
| `research/release-checklist.md` | 79–80 | `253 official_accepted` → `256` (ARM 120, x86 136), with the summary ledger agreeing. |
| `research/release-checklist.md` | 84 | Version bump named as `0.5.0`; `[Unreleased]` promoted to `[0.5.0]`. |
| `CHANGELOG.md` | 8–20 | `## [Unreleased]` promoted to `## [0.5.0] — 2026-12-10` with the verified-facts summary and honest limits. |
| `Cargo.toml` | 3 | `0.4.1` → `0.5.0`. |
| `Cargo.lock` | 78 | `version = "0.4.1"` → `version = "0.5.0"` for the `tekmerion` package. |

`SOUNDNESS.md` was checked and **left unchanged**. It is scoped to the trust base
and the four-axis split; it does not state the 255/256 coverage denominator, and
its `255/255 current-identity` line is the dependency-closed replay population,
which the 256th is explicitly not part of (the new x86 `madd` is `checked`, not
strictly admitted). Its trust-boundary statements and disclosures remain accurate.

The historical `CHANGELOG.md` entries that say `ledger 253` and the historical
receipts and claims that say 255 are **not rewritten**: they are scoped to their
commits, as the changelog's own preamble states. `main` was not touched.

## 3. Pass 2 — claims versus evidence

- **"Admitted" for the new artifact removed.** The README says the x86 `madd`
  result is **checked**, not admitted. The sealed run printed `status=checked`,
  `hyp=0`, `frees=0`, `axiom_mask=[1,2,3]`; the observation path was refused with
  `no-audited-answer-identity`, and strict admission has not run.
- **"Zero hand choices" removed.** `tools/hand_choices.py` now reports **1
  routine-specific hand-authored text** (`PASS_CLOSE_TACTIC`, 712 lines, keyed on
  `VarArith::Madd`) plus **0 still-hand-supplied historical items**. The 18
  historical items are 13 derived and 5 no longer needed. The row is **templated**,
  not discovered, and `independently_constructed` is **false**.
- **`emitter_reproduces: true` is not independent construction.** The README now
  says the emitted answer is re-derived from decoded facts plus a compiled-in
  closing; it does not claim independent synthesis.
- **Coverage numbers are ledger numbers only.** The current statements use
  `research/axis-a/coverage-summary.json`: 256 accepted / 898 (ARM 120 / 463;
  x86 136 / 435), 0 failures, 642 unsupported; provenance 117 structural / 72
  ported / 67 mixed; construction 212 generated / 44 transplanted; solver 187
  solver-free / 69 solver-assisted. Prior-255 figures remain explicitly scoped.
- **Verified/unverified split made explicit:** kernel verdict vs template; checked
  vs strict admission; emitter reproduction vs independent synthesis.
- **Two hashes explained.** `00dd0e49…` is the term/conclusion digest; the full
  `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` is the
  sha256 of the statement file `query.txt`. They are different objects and neither
  substitutes for the other.
- **Historical 255-row receipts and claims were not altered.**

## 4. Pass 3 — presentation

- Added `## Current milestone` immediately after the three design principles and
  before `## Results`. It contains the emitter-only x86 `madd` `checked` result
  (digests, 169177 B, `hyp=0`, mask `[1,2,3]`), the portable evidence bundle, the
  honest template count, the coverage ledger, the architecture sentence, and the
  next experiments (sibling transfer before the blind holdout, Montgomery, strict
  admission).
- Added `### Reproduce the x86 madd result` with the emitter command, the
  evidence-bundle path, the manifest re-hash and
  `--check-construction-record`.
- Promoted `CHANGELOG.md` to `0.5.0` with a summary mirroring the verified facts
  and the honest limits; bumped `Cargo.toml`/`Cargo.lock` to `0.5.0`.

The README milestone section, verbatim:

````markdown
## Current milestone

The best current result is one **checked** machine-code theorem, not a claim of independent synthesis. Keep the splits explicit: the HOL Light kernel is the authority; the emitter is an untrusted constructor; and **checked** means a sealed kernel verdict, while **strict admission has not run** for the new artifact.

**x86 `bignum_madd` — emitter-only, sealed `checked`.** `emit_x86` now emits the whole answer itself, with no spliced text. The emitted answer is `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, **169177 B**. Its sealed `CheckedVerdict` has `hyp=0`, `frees=0` and `axiom_mask=[1,2,3]`, with term/conclusion digest `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` and object `2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80`; kernel `rc=0`, adjudicator `rc=0` (XCII.438, independently re-run in XCII.440). It is **checked**, not *admitted*: the observation path was refused with `no-audited-answer-identity`, and strict admission has not run.

**Two hashes, different objects.** `00dd0e49…` is the **term/conclusion digest** the adjudicator checks against the frozen statement. `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` is the **sha256 of the statement file** `query.txt` (raw bytes on disk). They are not interchangeable, and both are recorded.

**Portable evidence.** The committed bundle [`research/evidence/x86.bignum_madd/`](research/evidence/x86.bignum_madd/) holds the answer, verdict, object, statement, compressed transcript, `MANIFEST.json` and README, so a clean checkout can re-check the bytes without `.bench/`. The transcript is **30672 B** compressed from **792705 B**.

**Honest template count.** `tools/hand_choices.py` reports **1 routine-specific hand-authored text** (`PASS_CLOSE_TACTIC`, 712 lines, keyed on `VarArith::Madd`) and **0 still-hand-supplied historical items**; the 18 historical items underneath are 13 derived and 5 no longer needed. The row is **templated**, not discovered, and `independently_constructed` is **false**. This is not "zero hand choices".

**Coverage ledger** (`research/axis-a/coverage-summary.json`): **256 accepted / 898** (ARM 120 / 463; x86 136 / 435), **0 failures**, **642 unsupported**; provenance **117 structural / 72 ported / 67 mixed**; construction **212 generated / 44 transplanted**; solver **187 solver-free / 69 solver-assisted**.

**Architecture in one line:** structure before search, evidence before authority, identity before admission.

**Next experiments, in order:** sibling transfer before the blind holdout; Montgomery completion; strict admission of the new artifact (currently refused, `no-audited-answer-identity`).

### Reproduce the x86 madd result

```sh
# 1. Re-emit the exact answer (169177 B).
./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
  --out /tmp/x86.madd.answer

# 2. Re-hash every file in the committed bundle against its manifest.
python3 - <<'PY'
import hashlib, json, pathlib
root = pathlib.Path("research/evidence/x86.bignum_madd")
manifest = json.loads((root / "MANIFEST.json").read_text())
for item in manifest["files"]:
    data = (root / item["name"]).read_bytes()
    assert len(data) == item["bytes"], item["name"]
    assert hashlib.sha256(data).hexdigest() == item["sha256"], item["name"]
print("manifest ok:", len(manifest["files"]), "files")
PY

# 3. Validate the construction record against the bundle.
python3 tools/evidence_dimensions.py --check-construction-record \
  research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
```
````

## 5. Checks — commands and output

### 5.1 Hand-choice tool (verbatim)

```
$ python3 tools/hand_choices.py
hand_choices: research/axis-a/construction-records
x86 madd: 1 routine-specific hand-authored text + 0 still-hand-supplied historical items (13 derived, 5 no longer needed of 18)
  hand-authored: PASS_CLOSE_TACTIC (src/tools/arith_derive/pass_close.rs, 712 lines, keyed on VarArith::Madd, routine-specific; evidence src/tools/arith_derive/pass_close.rs, src/tools/emit.rs:34360-34367 (Conclusion::VariableArith { form: VarArith::Madd, .. }))
  historical: 12 premises + 6 terminal-stitch facts retained as input (18 items; 13 derived + 5 no longer needed + 0 still hand-supplied)
TOTAL: 1 hand choice(s) across 1 record(s) (1 routine-specific hand-authored text + 0 still hand-supplied historical items; 13 derived, 5 no longer needed; historical 12 premises + 6 terminal-stitch facts)
note: the count is routine-specific hand-authored emitter texts plus still-hand-supplied historical items, not proof size; a zero row is the level-3 claim only when no routine-specific hand-authored text is present.
```

### 5.2 Evidence bundle and construction record (verbatim)

```
$ python3 - <<'PY'
... manifest re-hash from the README ...
PY
manifest ok: 6 files

$ python3 tools/evidence_dimensions.py --check-construction-record research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
construction_record x86.bignum_madd.BIGNUM_MADD_CORRECT
  path research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
  sha256 dc6b2684f6f88e8199454eb84338062672d57752c7660fdb8c23101c785a1c25
  method hand-guided
  object_sha256 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
  statement_frozen_sha256 2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18
  expected_conclusion_sha256 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
  answer_sha256 ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  conclusion_sha256 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
  answer_binding differs=true binds=sealed_verdict_answer_sha256
  emitter_reproduces yes
  evidence_bundle research/evidence/x86.bignum_madd/MANIFEST.json sha256=c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3 files=6
  independently_constructed no construction-record:...:method=hand-guided:not-independently-constructed
  currently_reproducible no construction-record:...:emitter_reproduces=true:emitted=ac6c4c0e...:audited=1e78c583...:exact-audited-answer-not-re-emitted
  hand_choices_count 1
  hand_choices_items 18 derived=13 no_longer_needed=5 still_hand_supplied=0
  hand_authored_texts 6 routine_specific=1
    hand_authored_text PASS_CLOSE_TACTIC kind=text source=src/tools/arith_derive/pass_close.rs lines=712 keyed_on=VarArith::Madd routine_specific=true
    hand_authored_text PASS_CLOSE_SHAPE_SELECTORS kind=decision source=src/tools/arith_derive/pass_close.rs lines=54 keyed_on=VarArith::Madd routine_specific=true
    hand_authored_text PASS_CLOSE_WORD_P64 kind=decision source=src/tools/arith_derive/pass_close.rs lines=7 keyed_on=VarArith::Madd routine_specific=true
    hand_authored_text PASS_CLOSE_LHAND_RAND kind=decision source=src/tools/arith_derive/pass_close.rs lines=6 keyed_on=VarArith::Madd routine_specific=true
    hand_authored_text PASS_CLOSE_W_TO_BW_RENAME kind=decision source=src/tools/arith_derive/pass_close.rs lines=2 keyed_on=VarArith::Madd routine_specific=true
    hand_authored_text PASS_CLOSE_NSUM_BRIDGE kind=decision source=src/tools/arith_derive/pass_close.rs lines=10 keyed_on=VarArith::Madd routine_specific=true
  hand_premises 12
  hand_terminal_stitch_facts 6
admitted 1
rc=0
```

The trailing `admitted 1` is the construction-record **validation counter** (the
record was accepted for checking), not the sealed strict-admission status of the
artifact. The artifact remains `checked`. Note also
`currently_reproducible no ... exact-audited-answer-not-re-emitted`: the record
binds the emitter-only answer `ac6c4c0e…`, while the historical audited observation
answer is `1e78c583…`; that difference is why the observation path refuses with
`no-audited-answer-identity`.

### 5.3 Library tests (verbatim tail)

```
$ tools/cap.sh 8G -- cargo test --offline --lib
...
test result: ok. 867 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s

cap.sh: group=2079670 rc=0 sampled_group_peak_rss_kb=3050704 max_process_vmhwm_kb=3046572
```

### 5.4 Auxiliary suites

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_derive
test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 8G -- cargo test --offline --test commit_subject
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`evidence_lifecycle` is **21 passed / 1 failed** after the version bump:

```
thread 'a_genuine_promotion_with_a_bound_observation_passes' panicked at
tests/evidence_lifecycle.rs:532:
  refuse x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT:
  currently_admissible:no->yes:uncited-promotion:observation-record-not-admitted:
  engine.cargo_lock:sha256-mismatch:
  recorded=d363bbf70e8b50a8dab7ed1ef72337e9420deaf09cf9c417572d7d1409c9e05a:
  actual=342dac9038fddb871cb9c07815ba4a5e94fc0f079d428d987fbc1982d58b03a1
test result: FAILED. 21 passed; 1 failed
```

This is a **fixture**, not a proof regression: the recorded `Cargo.lock` digest in
`research/axis-a/observations/**` still names the `0.4.1` lock, and the required
`0.5.0` bump changes that file's hash. `research/axis-a/**` is excluded from this
task's allowed writes, so the fixture is left for a follow-up. The last full run
before the bump recorded 22 `evidence_lifecycle` tests passing.

### 5.5 Receipt lint (verbatim)

```
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

### 5.6 Tree state at write time

```
$ git --no-optional-locks status --short
 M CHANGELOG.md
 M Cargo.lock
 M Cargo.toml
 M README.md
 M research/CLAIMS.md
 M research/release-checklist.md

$ git --no-pager diff --stat
 CHANGELOG.md                  | 14 +++++++++++-
 Cargo.lock                    |  2 +-
 Cargo.toml                    |  2 +-
 README.md                     | 77 ++++++++++++++++++++++++++++++++++++++++++++++++++-------------
 research/CLAIMS.md            | 53 ++++++++++++++++++++++++++++++++-----------
 research/release-checklist.md |  6 ++---
 6 files changed, 119 insertions(+), 35 deletions(-)
```

This receipt is added by the same working-tree change. The audit does not commit
or push; the changes remain in the working tree for review.

## 6. Honest limits and follow-ups

1. **Strict admission has not run** for the new x86 `madd` artifact; the
   observation was refused (`no-audited-answer-identity`). The correct status is
   `checked`.
2. **The row is templated, not discovered.** One routine-specific hand-authored
   text remains; `independently_constructed` is `false`. "Zero hand choices" is
   not a correct summary.
3. **The `evidence_lifecycle` fixture** names the `0.4.1` `Cargo.lock` digest; the
   `0.5.0` bump changes it. The fixture is under protected
   `research/axis-a/observations/**` and is a follow-up, not a proof failure.
4. **Coverage is retrospective (S1)**; no sealed evaluation or independent
   synthesis is claimed. The next experiments are sibling transfer before the
   blind holdout, Montgomery completion, and strict admission.
