# XCII.656 — Canonical history, mirror provenance decisions, and erratum to XCII.631 §2

- **Date:** 2026-12-15
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, HEAD `c894bb0453af83f9f7546cb8ebca48c372d5432f`
- **supersedes:** `["xcii631-hf-sync"]` (corrects the §2 wording contradiction only; the rest of XCII.631 stands)
- **superseded_by:** `null`
- **State:** `base=c894bb0453af83f9f7546cb8ebca48c372d5432f branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty`
- **Task:** P0 — settle mirror/canonical-history provenance once, correct the XCII.631 §2 contradiction by erratum, publish the canonical → HF mirror map with an OpenTimestamps anchor, and record agent involvement in the construction records.

## 1. The XCII.631 §2 contradiction (quoted verbatim, unedited)

XCII.631 is a historical receipt and was not edited. Its §2 (lines 150–151) says:

> No history was force-deleted: HF `staging` fast-forwarded from `2dd642be` to `cc152860`, and HF `main` fast-forwarded from `bf333ba` to `ba227592`.

The later §2a in the same receipt (lines 172–181) says:

> Author correction: the first two HF `main` snapshot commits had inherited the machine-global `infinityabundance` identity because `git commit-tree` was run in the temporary mirror without an identity override. Those two commits were dropped by rebuilding HF `main` from `bf333ba` with the single author/committer identity `Riaan de Beer <rdebeer.infinityabundance@gmail.com>` (which HF maps to user `riaandebeer`), and force-updating `main` to `3f69d5c3`. Recent commits on both HF branches now report author `riaandebeer` (API check: `main recent authors: {'riaandebeer'}`, `staging recent authors: {'riaandebeer'}`); all commits reachable in the rebuilt mirror carry that single identity. Local git tags are unchanged; only the HF mirror's non-branch refs were removed.

### Accurate reading

The two statements are true of different moments, but §2's unqualified wording was misleading:

1. The initial HF `staging` push was a fast-forward (`2dd642be` → `cc152860`), and that push did not delete history. The HF `main` update described in §2 was also a fast-forward at that time (`bf333ba` → `ba227592`).
2. After that, in §2a, two HF `main` snapshot commits carrying the wrong identity were dropped by rebuilding HF `main` from `bf333ba`, and HF `main` was **force-updated** to `3f69d5c3`. That was a force-update on the Hugging Face mirror only.
3. The canonical history — the unrewritten commit graph in the local repository and the Gitea mirror `gitea.com/riaandebeer/tekmerion` — was never rewritten, and canonical refs were not touched.

So "No history was force-deleted" was true only of the initial fast-forward push; it did not describe §2a's later `main` force-update and should have named the scope and moment. This erratum supplies that scope and keeps XCII.631 intact.

## 2. The three decisions (also recorded in the decision record)

Full decision record:
`research/decisions/0001-canonical-history-and-mirror-provenance.md`.

### Decision 1 — One canonical history: the unrewritten local/Gitea graph

- The canonical history is the unrewritten commit graph present in the local repository `/mnt/1tb_kingston/Tekmerion` and in the Gitea mirror `gitea.com/riaandebeer/tekmerion` (`https://gitea.com/riaandebeer/tekmerion.git`), with identical commit hashes. Receipts and evidence cite canonical hashes.
- Hugging Face (`riaandebeer/tekmerion`, `https://huggingface.co/riaandebeer/tekmerion`) is the **primary public publishing surface** and is a deterministic rewritten mirror (excluded historical xz blob `research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz`, LFS pointers, normalised identity `Riaan de Beer <rdebeer.infinityabundance@gmail.com>`, stripped `Co-authored-by:` trailers). Its hashes differ and map back to canonical hashes through `research/hf-mirror-map.json` (with the `.ots` anchor `research/hf-mirror-map.json.ots`).
- Gitea and Bitbucket remain secondary mirrors preserving canonical hashes.
- **Publishing priority is unchanged:** per the user instruction, Hugging Face remains the primary place to push/publish; Gitea and Bitbucket are secondary. Choosing canonical hashes as the naming convention for receipts/evidence is an integrity convention, not a change in publish priority.
- Pointers: decision record §Decision 1; map `research/hf-mirror-map.json`; generator/verifier `tools/hf_mirror_map.py`.

### Decision 2 — Never rewrite the canonical history

- The canonical history is never rewritten. Any history rewrite is permitted only on the Hugging Face mirror, must be deterministic, recorded, mapped to canonical hashes, and (where a mirror ref was force-updated) accompanied by a correction/erratum; it never cascades to canonical refs.
- The XCII.631 §2a `main` force-update was mirror-only; the canonical history was not rewritten. XCII.631 §2's wording is corrected here in XCII.656, not by editing XCII.631.
- Pointers: decision record §Decision 2; `research/receipts/xcii631-hf-sync.md` (historical, unedited); this receipt.

### Decision 3 — Record agent involvement in construction records

- Agent involvement is recorded in construction records and session/source receipts, not encoded only in `Co-authored-by:` git trailers. Stripped trailers on the mirror are not evidence of absence; the construction record must answer who and what made the choices.
- Records carry an optional `agent_involvement` object with `human_direction`, `subagent_or_agent_assistance`, `recorded_historically`, `not_recorded_historically`, and optional `session`/`model` (populated only when preserved; explicitly `not preserved` otherwise). Existing `hand_choices.chosen_by` remains the record of who chose the hand premises.
- Both existing records now carry `agent_involvement` and explicit `session: "not preserved"`, `model: "not preserved"`:
  - `research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json` — historical closure commit `a251ad7531a097599fc778e542cf19f3f9b4b928` (author `infinityabundance <255699974+infinityabundance@users.noreply.github.com>`, 2026-12-09T22:30:19Z per XCII.411 §1); human direction Riaan de Beer; no session/model preserved.
  - `research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json` — human direction Riaan de Beer; receipts XCII.621–636; no session/model preserved.
- Schema: `research/axis-a/construction-records/schema.json` documents and requires the four core `agent_involvement` fields when the optional object is present, plus optional `session`/`model`. Validation: `tools/evidence_dimensions.py` rejects a non-object, missing/malformed core fields, malformed lists, and malformed optional strings.
- Canonical staging history has exactly one `Co-authored-by:` trailer, on `f07e4c02406913391a29026f09516ff6ad38b82a` (XCII.140, `Co-authored-by: Zed <zed@users.noreply.github.com>`); the HF mirror rewrite stripped it (`8ac87cd7d1f41afd0d6271d62b9394b72b33ede1`). It is not on the x86 madd closure commit `a251ad7…`; no session/model is invented.
- Single git author `Riaan de Beer <rdebeer.infinityabundance@gmail.com>` (HF API user `riaandebeer`) remains the publishing identity per the user instruction.
- Pointers: decision record §Decision 3; `research/axis-a/construction-records/schema.json`; both construction records; `tools/evidence_dimensions.py`; XCII.631 lines 106–107.

## 3. Published HF mirror map

`research/hf-mirror-map.json` (195,950 bytes; sha256 `35297194d4ed53c2bb2ea2848bba753f5843643420b8fe50ca86c3c67e576dd9`)
maps all 1,470 canonical staging commits to HF staging commits one-to-one in
`git rev-list --reverse` order. Both histories had 1,470 commits at generation
time; the tool refuses a count mismatch rather than guessing. Current heads:

- canonical staging `c894bb0453af83f9f7546cb8ebca48c372d5432f` → HF staging
  `14303b7291edef3b5f2aee53e046db5491e1e000`;
- canonical release/main `63b139e1ba3cb55061f3380886135f22b8dac44c` ↔ HF main
  `311614bde397b411b02b4ecd71784a9017a17c90`. HF main is a snapshot commit
  outside the staging map; its tree
  (`26723be78412ae3f9812220c8e989bd7e226fd58`) equals the HF filtered tree of
  mirror staging commit `56d7b274f331ccf90d72d4cb15f695a4d03a7090` mapped from
  canonical main `63b139e1…` (mapping basis recorded honestly in the map's
  `current_heads.main.mapping_basis`).

Generation determinism and check (second run byte-identical):

```console
$ python3 tools/hf_mirror_map.py && cp research/hf-mirror-map.json /tmp/hf-map-run1.json && python3 tools/hf_mirror_map.py && cmp -s research/hf-mirror-map.json /tmp/hf-map-run1.json && echo deterministic-ok
hf_mirror_map: wrote research/hf-mirror-map.json pairs=1470 canonical_staging=c894bb0453af83f9f7546cb8ebca48c372d5432f hf_staging=14303b7291edef3b5f2aee53e046db5491e1e000 canonical_main=63b139e1ba3cb55061f3380886135f22b8dac44c hf_main=311614bde397b411b02b4ecd71784a9017a17c90 tree_equals=true
hf_mirror_map: wrote research/hf-mirror-map.json pairs=1470 canonical_staging=c894bb0453af83f9f7546cb8ebca48c372d5432f hf_staging=14303b7291edef3b5f2aee53e046db5491e1e000 canonical_main=63b139e1ba3cb55061f3380886135f22b8dac44c hf_main=311614bde397b411b02b4ecd71784a9017a17c90 tree_equals=true
deterministic-ok
$ python3 tools/hf_mirror_map.py --check research/hf-mirror-map.json
hf_mirror_map: OK pairs=1470 canonical_staging=c894bb0453af83f9f7546cb8ebca48c372d5432f hf_staging=14303b7291edef3b5f2aee53e046db5491e1e000 canonical_main=63b139e1ba3cb55061f3380886135f22b8dac44c hf_main=311614bde397b411b02b4ecd71784a9017a17c90 tree_equals=true
```

The verifier checks: equal commit counts; every canonical/mirror pair exists
and is one-to-one; every subject matches one-to-one; every parent chain
(including the one merge commit) aligns through the map; and HF main's tree
equals the mapped canonical tree. A unit test covers count mismatch, subject
mismatch, synthetic matching repos, corrupted-map refusal, determinism, and
map structure:

```console
$ python3 tools/test_hf_mirror_map.py
.......
----------------------------------------------------------------------
Ran 7 tests in 0.607s

OK
```

Map notes record that mirror commits have normalised author/message (with
`Co-authored-by:` trailers stripped, for example canonical
`f07e4c02406913391a29026f09516ff6ad38b82a` → mirror
`8ac87cd7d1f41afd0d6271d62b9394b72b33ede1`) and the excluded-blob/LFS filters.

## 4. OpenTimestamps anchor

The stamp succeeded using the git-ignored venv tool from XCII.465:

```console
$ timeout 90 .bench/ots-venv/bin/ots stamp research/hf-mirror-map.json
Submitting to remote calendar https://a.pool.opentimestamps.org
Submitting to remote calendar https://b.pool.opentimestamps.org
Submitting to remote calendar https://a.pool.eternitywall.com
Submitting to remote calendar https://ots.btc.catallaxy.com
ots-stamp-rc=0
```

Resulting proof: `research/hf-mirror-map.json.ots` (770 bytes; sha256
`733a781538a62588a06fdbf3fc1255848cb860a473b91459b69be259c370b1f6`).
`ots info` reports four **PendingAttestation** calendar commitments
(`btc.calendar.catallaxy.com`, `bob.btc.calendar.opentimestamps.org`,
`alice.btc.calendar.opentimestamps.org`, `finney.calendar.eternitywall.com`)
for map sha256 `35297194d4ed53c2bb2ea2848bba753f5843643420b8fe50ca86c3c67e576dd9`.
The proof is pending calendar attestation at stamp time; `ots verify` must be
rerun after Bitcoin confirmation. No blockchain anchor is claimed yet.

## 5. Construction-record validation (actual outputs)

```console
$ python3 tools/evidence_dimensions.py --check-construction-record research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
construction_record x86.bignum_madd.BIGNUM_MADD_CORRECT
  path research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
  sha256 5ab4af32855bb6578bacb79deb97e6218124d2c5273f4aa017b6de3232a290f8
  method hand-guided
  ...
  hand_choices_count 1
  hand_choices_items 18 derived=13 no_longer_needed=5 still_hand_supplied=0
  hand_authored_texts 7 routine_specific=1
  hand_premises 12
  hand_terminal_stitch_facts 6
admitted 1
rc=0
```

```console
$ python3 tools/evidence_dimensions.py --check-construction-record research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
construction_record x86.bignum_cmadd.BIGNUM_CMADD_CORRECT
  path research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
  sha256 d107f565cf9d0d8934c4731fcf86a8e52181a5f3ef2d78ae4d78e0fc46bbb5bc
  method templated
  ...
  hand_choices_count 4
  hand_choices_items 4 derived=4 no_longer_needed=0 still_hand_supplied=0
  hand_authored_texts 8 routine_specific=4
  hand_premises 3
  hand_terminal_stitch_facts 1
admitted 1
rc=0
```

```console
$ python3 tools/hand_choices.py
hand_choices: research/axis-a/construction-records
x86 cmadd: 4 routine-specific hand-authored texts + 0 still-hand-supplied historical items (4 derived, 0 no longer needed of 4)
...
x86 madd: 1 routine-specific hand-authored text + 0 still-hand-supplied historical items (13 derived, 5 no longer needed of 18)
...
TOTAL: 5 hand choice(s) across 2 record(s) (5 routine-specific hand-authored texts + 0 still hand-supplied historical items; 17 derived, 5 no longer needed; historical 15 premises + 7 terminal-stitch facts)
note: the count is routine-specific hand-authored emitter texts plus still-hand-supplied historical items, not proof size; a zero row is the level-3 claim only when no routine-specific hand-authored text is present.
rc=0
```

The record schema also validates both records with `jsonschema`, and the
validator rejects malformed `agent_involvement` values (non-object, missing
list, empty core string). `tools/test_hf_mirror_map.py` passes 7 tests.

## 6. Files changed

- New: `research/decisions/0001-canonical-history-and-mirror-provenance.md`
- New: `research/receipts/xcii656-provenance-decisions.md` (this receipt)
- New: `research/hf-mirror-map.json` (195,950 bytes < 8 MiB)
- New: `research/hf-mirror-map.json.ots` (770 bytes < 8 MiB; pending attestations)
- New: `tools/hf_mirror_map.py`
- New: `tools/test_hf_mirror_map.py`
- Modified: `research/axis-a/construction-records/schema.json`
- Modified: `research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json`
- Modified: `research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json`
- Modified: `tools/evidence_dimensions.py` (minimal `agent_involvement` validation + doc note)

Historical receipt `research/receipts/xcii631-hf-sync.md` was not edited.
`TODO.md`, `README.md`, `CHANGELOG.md`, coverage/evidence ledger cells,
canonical refs and `/tmp/hf-rebuild2` were not modified.
