# 0001 — Canonical history, mirror provenance, and agent involvement

- **Status:** Accepted; amended in part by 0003 (`research/decisions/0003-hf-direct-canonical-sync.md`) — the rewritten-mirror/map clauses (Decision 1 mirror description and Decision 2 mirror rewrite/map allowance) are superseded prospectively for future HF sync; the canonical-history definition, never-rewrite-canonical rule, publishing priority and Decision 3 remain in force
- **Date:** 2026-12-15
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (record drafted with agent assistance on 2026-12-15; no session identifier or model name is recorded in the repository for that drafting session)
- **Decision record:** `research/decisions/0001-canonical-history-and-mirror-provenance.md`
- **Related receipts:** `research/receipts/xcii631-hf-sync.md` (historical, unedited), `research/receipts/xcii656-provenance-decisions.md` (erratum and decision record), `research/receipts/xcii465-ots-anchors.md` (OpenTimestamps workflow)
- **Related artifacts:** `research/hf-mirror-map.json`, `tools/hf_mirror_map.py`, `research/axis-a/construction-records/schema.json`, `research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json`, `research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json`

## Context

The Hugging Face mirror was rebuilt from local `staging` in `/tmp/hf-rebuild2`
with deterministic filters (`research/receipts/xcii631-hf-sync.md` §2). The
mirror's commit hashes differ from the local/Gitea hashes because it excludes
the historical blob
`research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz`, uses
Git LFS pointers for binary artefacts, normalises the author/committer
identity to `Riaan de Beer <rdebeer.infinityabundance@gmail.com>` (HF API user
`riaandebeer`), and strips `Co-authored-by:` trailers. The historical receipt
XCII.631 §2 said "No history was force-deleted" while §2a recorded that two
HF `main` snapshot commits were dropped and `main` was force-updated to
`3f69d5c3`. XCII.656 corrects that wording without editing XCII.631.

The user instruction is that Hugging Face is the **primary** publishing
surface, with Gitea and Bitbucket secondary. These decisions reconcile that
publishing priority with provenance integrity: Hugging Face remains the
primary place to push and publish; naming canonical hashes in receipts and
evidence is an integrity convention, not a change in publish priority.

## Decision 1 — One canonical history: the unrewritten local/Gitea graph

The canonical history is the unrewritten commit graph present in the local
repository `/mnt/1tb_kingston/Tekmerion` and in the Gitea mirror
`gitea.com/riaandebeer/tekmerion` (`https://gitea.com/riaandebeer/tekmerion.git`).
Those two share identical commit hashes. Receipts and evidence cite canonical
hashes.

Hugging Face (`riaandebeer/tekmerion`, `https://huggingface.co/riaandebeer/tekmerion`)
is the **primary public publishing surface** and is a deterministic rewritten
mirror: excluded historical xz blob, LFS pointers, normalised identity, and
stripped `Co-authored-by:` trailers. Its hashes differ from canonical hashes.
They map back to canonical hashes through the published map
`research/hf-mirror-map.json` (generated and checked by
`tools/hf_mirror_map.py`), anchored by the OpenTimestamps proof
`research/hf-mirror-map.json.ots` (stamp obtained 2026-12-15; the proof carries
pending calendar attestations at stamp time and requires `ots verify` after
Bitcoin confirmation — see XCII.656).

Current head pairs recorded in the map:

- canonical staging `c894bb0453af83f9f7546cb8ebca48c372d5432f` ↔ HF staging
  `14303b7291edef3b5f2aee53e046db5491e1e000` (one-to-one by position in
  `git rev-list --reverse refs/heads/staging`, both histories 1470 commits at
  generation time);
- canonical release/main `63b139e1ba3cb55061f3380886135f22b8dac44c` ↔ HF main
  `311614bde397b411b02b4ecd71784a9017a17c90` — HF main is a snapshot commit
  outside the staging map; its tree equals the HF filtered tree of mirror
  staging commit `56d7b274f331ccf90d72d4cb15f695a4d03a7090` mapped from
  canonical main (verified by tree hash equality:
  `26723be78412ae3f9812220c8e989bd7e226fd58`).

Gitea and Bitbucket remain secondary mirrors preserving canonical hashes.

**Publishing priority is unchanged:** per the user instruction, Hugging Face
remains the primary place to push and publish; Gitea and Bitbucket remain
secondary. Choosing canonical hashes as the naming convention for receipts and
evidence is an integrity convention about which hashes are stable, not a
demotion of Hugging Face as the primary public surface.

## Decision 2 — Never rewrite the canonical history

The canonical history is never rewritten. Any history rewrite is permitted
only on the Hugging Face mirror, and must be:

1. **deterministic** (reproducible from canonical history with disclosed
   filters);
2. **recorded** in a receipt or decision record;
3. **mapped back** to canonical hashes through `research/hf-mirror-map.json`
   (and an `.ots` anchor where obtainable);
4. **accompanied by a correction/erratum** where a mirror ref was
   force-updated; and
5. **non-cascading**: it never changes canonical refs, canonical hashes, or
   receipts that cite canonical hashes.

The HF `main` force-update recorded in XCII.631 §2a occurred only on the HF
mirror after two snapshot commits with the wrong identity were dropped; the
canonical history was not rewritten then and is not rewritten now. The
wording contradiction in XCII.631 §2 is corrected by the appended erratum
`research/receipts/xcii656-provenance-decisions.md`, without editing the
historical receipt.

## Decision 3 — Record agent involvement in construction records

Agent involvement is recorded in construction records and session/source
receipts, not encoded only in `Co-authored-by:` git trailers. Stripped
trailers on the mirror are not evidence of absence; the construction record
must answer who and what made the choices.

Construction records carry an optional `agent_involvement` object (documented
and validated in `research/axis-a/construction-records/schema.json`) with:

- `human_direction` — the human direction as recorded;
- `subagent_or_agent_assistance` — agent/subagent assistance as recorded,
  explicitly stating when history does not preserve it;
- `recorded_historically` — what the historical receipts/git metadata record;
- `not_recorded_historically` — what is not preserved (for example session
  identifier or model name);
- optional `session` and `model` fields, populated only when historically
  preserved, and explicitly "not preserved" / "not recorded" otherwise.

The existing `hand_choices.chosen_by` block (`as_recorded`, `commit`,
`author`, `date`, `session`) remains the record of who chose the hand
premises; it likewise states "not recorded" / "not preserved" when a session
identifier is absent. No session identifier or model name is invented.

Both committed construction records carry this information:

- `research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json`
  — historical closure commit `a251ad7531a097599fc778e542cf19f3f9b4b928`
  (recorded author identity `infinityabundance`, 2026-12-09T22:30:19Z per
  XCII.411 §1), receipts XCII.401/403/411/438/442, no session or model
  preserved;
- `research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json`
  — human direction by Riaan de Beer, receipts XCII.621–636, no session or
  model preserved.

The only `Co-authored-by:` trailer in the canonical staging history is on
commit `f07e4c02406913391a29026f09516ff6ad38b82a` (XCII.140,
`Co-authored-by: Zed <zed@users.noreply.github.com>`); the deterministic
mirror rewrite stripped it (mirror counterpart
`8ac87cd7d1f41afd0d6271d62b9394b72b33ede1`). That trailer is recorded
historically in canonical git, but it is not on the x86 madd closure commit
`a251ad7531a097599fc778e542cf19f3f9b4b928`; the x86 madd record states this
rather than attributing an agent session to the closure.

The single git author `Riaan de Beer <rdebeer.infinityabundance@gmail.com>`
(HF API user `riaandebeer`) remains the publishing identity per the user
instruction. Recording agent involvement does not add extra git authors or
trailers; it makes the assistance explicit in the construction record.

## Consequences

- Receipts and evidence cite canonical hashes; any citation of a Hugging Face
  hash must name the canonical hash it maps from (or the map entry) so a
  reader can translate between the two.
- `research/hf-mirror-map.json` is regenerated with
  `python3 tools/hf_mirror_map.py` and verified with
  `python3 tools/hf_mirror_map.py --check research/hf-mirror-map.json`; the
  tool refuses unequal commit counts, subject mismatches, parent-chain
  mismatches, and a HF main tree mismatch rather than guessing a mapping.
- A future mirror rebuild or force-update on the mirror requires a new
  receipt/erratum and an updated map; it never rewrites canonical refs.
- Construction records for other tasks should include `agent_involvement`
  when agent assistance occurred, and must state plainly what historical
  session/model information is not preserved. The validation in
  `tools/evidence_dimensions.py` enforces the field shape when present.
- The XCII.631 historical receipt stays unedited; XCII.656 carries the
  correction and lineage.

## Evidence and receipts

- `research/receipts/xcii631-hf-sync.md` — historical mirror sync (§2 lines
  93–151, §2a lines 153–181); filters at lines 99–108; unedited.
- `research/receipts/xcii656-provenance-decisions.md` — erratum quoting the
  contradictory sentences, the accurate reading, and these three decisions.
- `research/hf-mirror-map.json` — canonical → HF staging map for all 1470
  commits, plus current head pairs and main tree-equality basis.
- `research/hf-mirror-map.json.ots` — OpenTimestamps proof (stamp obtained
  2026-12-15; pending calendar attestations at stamp time, see XCII.656).
- `tools/hf_mirror_map.py` and `tools/test_hf_mirror_map.py` — generator,
  verifier and tests.
- `research/axis-a/construction-records/schema.json`, both construction
  record JSON files, and `tools/evidence_dimensions.py` — `agent_involvement`
  schema and validation.
- `research/receipts/xcii411-hand-guided-record.md` — x86 madd historical
  commit/author and absence of a session identifier.
- `research/receipts/xcii653-cmadd-construction-record.md` — cmadd
  `agent_involvement` and exposure record.
- Canonical commit `f07e4c02406913391a29026f09516ff6ad38b82a` vs mirror commit
  `8ac87cd7d1f41afd0d6271d62b9394b72b33ede1` — evidence that the mirror
  stripped the `Co-authored-by:` trailer.
