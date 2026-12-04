# XCII.87 — evidence lifecycle: append-only supersession, the four p25519 identities, release boundary, and the six-dimension table

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `d4eb6d8`.
- **Scope:** T9.5.1–T9.5.6 and their T10.6.1–T10.6.6 audit links.
- **Resources:** no proof build, no HOL Light, no network. Emits and tests ran under
  `tools/cap.sh 12G --` one at a time with `CARGO_PROFILE_{TEST,DEV}_DEBUG=0`
  (`free -g` at start: available 109 GB; project volume 188 GB free).
- **Accounting:** the ledger is **248 accepted / 2 superseded / 648 unsupported**
  and is unchanged by this receipt.

---

## 1. Append-only evidence (T9.5.1 / T10.6.1)

The XCII.86 cycle deleted the two historical `bignum_madd` rows from
`research/receipts/xcii22-provenance-audit.json` and
`research/receipts/xcii25-dependency-closed-replay.json`. Both rows are restored
byte-for-byte (the exact row objects recorded before deletion; the surrounding
file was re-serialised with the same encoder, and removing the restored rows
reproduces the current blob exactly):

| document | restored row | row SHA-256 (serialised row bytes) |
|---|---|---|
| `xcii22-provenance-audit.json` | `arm.bignum_madd.BIGNUM_MADD_CORRECT` | `98667b2bad3360e0…` |
| `xcii22-provenance-audit.json` | `x86.bignum_madd.BIGNUM_MADD_CORRECT` | `ad4a516d0b35d6bc…` |
| `xcii25-dependency-closed-replay.json` | `arm.bignum_madd.BIGNUM_MADD_CORRECT` | `3ff85c372c041ea7…` |
| `xcii25-dependency-closed-replay.json` | `x86.bignum_madd.BIGNUM_MADD_CORRECT` | `28c90f5f93d92a89…` |

Supersession is now an **event**, not a rewrite. The new file
`research/receipts/supersession-events.json` records, for each task, the task id,
the historical status (`OK`), the superseded-on date (`4 December 2026`), the
reason (`the current tree cannot re-emit it`), and the commit that recorded the
event (`18126ff`, XCII.81, receipt `xcii81-superseded-madd.md`). Its header
states the derivation rule:

> Current ledger state is derived as `historical evidence + events`.

The guard `tests/axis_a_ledger.rs::accepted_rows_declare_provenance_from_the_xcii22_audit`
was updated (not weakened): it reads the event file, asserts the event tasks are
exactly the `superseded` rows, asserts they are disjoint from the
`official_accepted` rows, and asserts the audit's task set is exactly
`accepted ∪ events`. A superseded row therefore still cannot count as accepted.
`tests/xcii30_identity.rs` continues to require the audit and replay sets to be
equal (now 250 = 248 accepted + the two recorded historical rows).

## 2. The four p25519 identity rows (T9.5.2 / T10.6.2)

The documented mismatch is an **artefact-label** mismatch, not a drifted proof.
XCII.22's `answer_sha256` hashes `inlined_answer` (the full judged text).
`emit --mode answer` emits `inlined_answer_solver_free` for an algebraic route
(XCII.85 §7 measured `MATCH=243 MISMATCH=4`), so comparing the two hashes
compares a solver-free evaluator answer against the full inlined answer.

The current tree reproduces the audited `inlined_answer` exactly. Live emission
(`TEKMERION_XCII30_LIVE=1`, the test's own `inlined_answer` path) was run on the
four tasks only and passed:

```
$ TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=/tmp/p25519_tasks.txt \
    TEKMERION_XCII30_DUMP=/tmp/xcii87_dump CARGO_PROFILE_TEST_DEBUG=0 \
    CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 1500 12G -- \
    cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --nocapture
running 1 test
test live_answers_match_the_audit_identities ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out
cap.sh: group=12015 rc=0 sampled_group_peak_rss_kb=219164 max_process_vmhwm_kb=191648

$ sha256sum /tmp/xcii87_dump/*.txt
6a111aeca4bd365d87da6e24ae904732f0ae1cb87f762ad0e64b77a3372f93f6  arm_bignum_add_p25519_…txt
3523564a9b84717cbf943dbe17e6ef58e46c8bfccf4dd10015f6d62a96339ff0  arm_bignum_double_p25519_…txt
c726f93a51aa49f073557b56a81dedf351c2918eaccf94d61a84a40feb4b9eb8  arm_bignum_neg_p25519_…txt
04025ca8e3600a7a7deb42efa388b391af687cf2b42171a5ca8bf8980ed92926  arm_bignum_sub_p25519_…txt
```

The evaluator artefact was emitted with the CLI and the disclosed spent union
(the same permit `tests/xcii30_identity.rs::union_spent_manifest` builds: the 60
ids from the `spent` objects under `research/`, with the decision citing
`research/receipts/xcii30-identity-rebinding.md`). The four commands actually run,
verbatim:

```
$ CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 900 12G -- \
    ./target/debug/emit --task arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT --mode answer \
    --spent --spent-manifest /tmp/spent-union-xcii87.json --out /tmp/emit_add_p25519.txt
wrote /tmp/emit_add_p25519.txt mode=answer task=arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT accumulate=[3, 4, 7, 8, 10, 11, 12, 13] bytes=178827
cap.sh: group=9342 rc=0 sampled_group_peak_rss_kb=142964 max_process_vmhwm_kb=143944
$ sha256sum /tmp/emit_add_p25519.txt
990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1  /tmp/emit_add_p25519.txt

$ CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 900 12G -- \
    ./target/debug/emit --task arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT --mode answer \
    --spent --spent-manifest /tmp/spent-union-xcii87.json --out /tmp/emit_double_p25519.txt
wrote /tmp/emit_double_p25519.txt mode=answer task=arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT accumulate=[2, 3, 5, 6, 8, 9, 10, 11] bytes=178765
cap.sh: group=12079 rc=0 sampled_group_peak_rss_kb=61932 max_process_vmhwm_kb=65388
$ sha256sum /tmp/emit_double_p25519.txt
e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b  /tmp/emit_double_p25519.txt

$ CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 900 12G -- \
    ./target/debug/emit --task arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT --mode answer \
    --spent --spent-manifest /tmp/spent-union-xcii87.json --out /tmp/emit_neg_p25519.txt
wrote /tmp/emit_neg_p25519.txt mode=answer task=arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT accumulate=[4, 6, 9, 12] bytes=157460
cap.sh: group=12110 rc=0 sampled_group_peak_rss_kb=62016 max_process_vmhwm_kb=65456
$ sha256sum /tmp/emit_neg_p25519.txt
b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae  /tmp/emit_neg_p25519.txt

$ CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 900 12G -- \
    ./target/debug/emit --task arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT --mode answer \
    --spent --spent-manifest /tmp/spent-union-xcii87.json --out /tmp/emit_sub_p25519.txt
wrote /tmp/emit_sub_p25519.txt mode=answer task=arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT accumulate=[3, 4, 7, 8, 11, 12, 13, 14] bytes=181554
cap.sh: group=12141 rc=0 sampled_group_peak_rss_kb=61680 max_process_vmhwm_kb=65124
$ sha256sum /tmp/emit_sub_p25519.txt
0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430  /tmp/emit_sub_p25519.txt
```

| task | audited SHA-256 (`inlined_answer`, XCII.22) | emitted solver-free SHA-256 (`--mode answer`) | live `inlined_answer` SHA-256 | result |
|---|---|---|---|---|
| `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | `6a111aeca4bd365d87da6e24ae904732f0ae1cb87f762ad0e64b77a3372f93f6` | `990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1` | `6a111aec…f93f6` | audited = `inlined_answer`; solver-free = XCII.30 previous |
| `arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | `3523564a9b84717cbf943dbe17e6ef58e46c8bfccf4dd10015f6d62a96339ff0` | `e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b` | `3523564a…39ff0` | audited = `inlined_answer`; solver-free = XCII.30 previous |
| `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | `c726f93a51aa49f073557b56a81dedf351c2918eaccf94d61a84a40feb4b9eb8` | `b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae` | `c726f93a…b9eb8` | audited = `inlined_answer`; solver-free = XCII.30 previous |
| `arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | `04025ca8e3600a7a7deb42efa388b391af687cf2b42171a5ca8bf8980ed92926` | `0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430` | `04025ca8…d92926` | audited = `inlined_answer`; solver-free = XCII.30 previous |

**Corrected statement.** Every current emission of the audited artefact
(`inlined_answer`) matches its audited SHA-256 for all four rows. The
solver-free `--mode answer` bytes are a distinct serialisation of the same
tactic (the solver-free bridge keeps only the reachable algebraic support and
renames the inert measurement gate); their hashes are exactly the `previous`
column recorded in XCII.30. There is no exception left once the artefact is
named: `inlined_answer` is reproduced, and the solver-free evaluator answer is
reproduced.

## 3. Release boundary and README (T9.5.3 / T9.5.4 / T10.6.4)

- `CHANGELOG.md`: a new `[Unreleased]` section now carries the XCII.85 generic
  `add` close, the XCII.84 transition theorems, and the XCII.86 ledger
  reconciliation to 248. `[0.4.1]` is restored to its post-publish state (the
  247-row ledger and the corrections that were present at the 0.4.1 publish);
  no post-publish item remains under `[0.4.1]`.
- `README.md`: the phrase "autonomous headline" is removed from both places
  (the results table and the machine-code synthesis section). The text now says
  the 114 is a **textual classification** and that **construction provenance is
  the authoritative record** of origin. No number changed.

## 4. README release identity (T10.6.5)

`README.md` now names the published release as `0.4.1` and links
`https://crates.io/crates/tekmerion/0.4.1`. `tests/readme_release_identity.rs`
is hermetic (two committed files, no network): it parses `Cargo.toml`'s
`[package] version` and asserts the README's published-release line, the
crates.io URL version, and the tag all name it.

Verified failing in each direction, then restored:

- stale README release line (`0.4.0`): `FAILED. 0 passed; 1 failed`,
  `left: "0.4.0" right: "0.4.1"`;
- stale crates.io URL (`/0.4.0`): `FAILED. 0 passed; 1 failed`,
  `left: "0.4.0" right: "0.4.1"`;
- `Cargo.toml` bumped to `0.4.2` with the README unchanged: `FAILED. 0 passed;
  1 failed`, `left: "0.4.1" right: "0.4.2"`;
- restored: `test result: ok. 1 passed; 0 failed`.

## 5. XCII.83 correction (T9.5.5 / T10.6.6)

`research/receipts/xcii83-crossarch-coefficient.md` §7 now carries a dated
correction (4 December 2026, XCII.87): the original sentence conflated the
object-file path `generic/bignum_add` with the benchmark task id. It quotes the
ledger row verbatim from `research/axis-a/coverage.csv`:

```
"arm.bignum_add.BIGNUM_ADD_CORRECT","arm","add","","official_accepted","solver-free","structural","generated:research/receipts/xcii85-add-close.md"
```

## 6. T8.10.5 reopened (T9.5.6)

`TODO.md` T8.10.5 is `[~]`: the XCII.78 stash is neither finished nor discarded.

## 7. Six evidence dimensions (T10.6.3)

`tools/evidence_dimensions.py` (Python 3, stdlib only) reads `coverage.csv`,
the XCII.22 audit, the XCII.25 replay, the supersession events and the frozen
official-eval verdict receipts, and writes
`research/axis-a/evidence-dimensions.csv`. It has one identifying `task` column
plus the six required dimension columns, and one row per accepted task:

```
$ python3 tools/evidence_dimensions.py
rows 248
historically_accepted: yes=248 no=0 unknown=0
currently_reproducible: yes=248 no=0 unknown=0
dependency_closed: yes=248 no=0 unknown=0
artifact_bound: yes=0 no=0 unknown=248
independently_constructed: yes=204 no=44 unknown=0
currently_admissible: yes=248 no=0 unknown=0
```

Derivation of each column:

- **`historically_accepted`** — `yes` iff the task has an `OK` row in a frozen
  official-eval CSV (the 35 receipts the ledger guard scans). All 248 accepted
  rows are `yes`.
- **`currently_reproducible`** — `yes` iff the task is in the XCII.22 audit and
  the XCII.25 replay with the same `answer_sha256`, and the replay row's
  `identity` is one of `reused-byte-identical`, `re-run`, `rerun-current`
  (XCII.30 re-bound the identity). The current tree is confirmed directly: the
  XCII.85 non-regression run re-emitted the then-247 accepted answers and found
  exactly the four documented p25519 mismatches (the solver-free artefact vs the
  `inlined_answer` audit hash), and XCII.86 confirmed the `add` close matches its
  audit entry. §2 confirms all four p25519 rows on the current tree (the audited
  `inlined_answer` is reproduced). All 248 are `yes`.
- **`dependency_closed`** — `yes` iff the XCII.25 row is `PASS` with
  `axiom_mask_standard = true`, `nhyps = 0`, `session_registry_size = 3`,
  `session_axioms_count = 3`. All 248 are `yes`.
- **`artifact_bound`** — `unknown` for every row. The committed evidence binds
  the **answer text** (`answer_sha256`) and the genuine-session replay, but no
  committed per-task compiled-object/binary SHA-256 binds the proof to the
  exact executable artefact. This is the absence of a committed artefact hash,
  not a guess; it is the reason every `unknown` in the table is `unknown`.
- **`independently_constructed`** — `yes` iff `coverage.csv` records
  `construction = generated:research/receipts/<file>`; `no` iff
  `transplanted:research/receipts/<file>`. Construction provenance is the
  authoritative record (204 `yes`, 44 `no`).
- **`currently_admissible`** — `yes` iff the current ledger counts the row as
  `official_accepted`, it is not a superseded task, it carries a solver label,
  a provenance class and a construction record, and it is dependency-closed.
  All 248 are `yes`.

No accepted task is missing the audit or replay input, so no dimension other
than `artifact_bound` produces an `unknown`. The rule that would produce one
(missing audit/replay/label) is the same as above.
