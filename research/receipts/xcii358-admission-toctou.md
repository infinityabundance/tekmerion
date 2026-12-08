# XCII.358 — historical mode is physically separated; the replay TOCTOU is closed

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `7d6be71` (work committed on top of it)
- **Tickets:** T11.57.1.1, T11.57.1.2 (the XCII.356 review's two admission weaknesses).
- **Scope:** `tools/current_evidence.py`, `tools/evidence_dimensions.py`. No build, no capture,
  no sealed target.

## 1. The defects

XCII.355 made canonical resolution the production default and bound the audit to the replay
ledger. Two defects remained (XCII.356 review):

1. **Historical mode was separated by comment, not enforcement.** `--historical-audit` skipped
   canonical validation but still wrote the production `evidence-dimensions.csv` /
   `evidence-keys.csv`. A historical analysis could therefore overwrite current assurance.
2. **The replay digest was a TOCTOU read.** `current_evidence.py` hashed the replay file in one
   operation and parsed it in another; `evidence_dimensions.py` re-hashed it a third time. The
   bytes hashed need not be the bytes parsed.

## 2. The fix

- **Physical separation.** `evidence_dimensions.py` refuses, with exit code 2, to write the
  production paths (`research/axis-a/evidence-dimensions.csv`, `research/axis-a/evidence-keys.csv`)
  when `--historical-audit` is set. Historical analysis must pass explicit `--out` and
  `--evidence-keys-out` to somewhere else.
- **Read-once digest.** `current_evidence.py::load_with_digest()` reads the replay bytes once,
  hashes that buffer, and parses the *same* buffer; the digest it records is therefore
  `SHA256(bytes actually parsed)`. `evidence_dimensions.py::load_json_with_digest()` does the same
  and passes the digest into the freshness check instead of re-hashing the file. The now-dead
  `file_sha256()` helper was removed.

## 3. Verbatim results

```console
$ python3 tools/current_evidence.py --self-test
self-test ok: 16 cases
rc=0

$ python3 tools/current_evidence.py --check
BASE_ROWS 256
EVENTS_APPLIED 142
REJECTIONS 0
ACCEPTED_TASKS 255
RESOLVED_IDENTITIES 255
MISSING 0
rc=0

$ python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json
rc=0
$ python3 -c "import json; d=json.load(open('research/receipts/xcii329-accepted-identity-audit.json')); print(d['replay_sha256'])"
149980ff92b0321126350ee4f6d35a9e7ecd8c3e67263542e7f7924c9d3a51e3

$ python3 tools/evidence_dimensions.py \
    --audit research/receipts/xcii329-accepted-identity-audit.json
valid_proof: yes=255 no=0 unknown=0
currently_reproducible: yes=211 no=37 unknown=7
dependency_closed: yes=255 no=0 unknown=0
artifact_bound: yes=255 no=0 unknown=0
statement_bound: yes=254 no=0 unknown=1
currently_admissible: yes=254 no=0 unknown=1
evidence_key: available=210 unavailable=45
evidence_key_admitted 210 refused 45
rc=0
```

Negative control — historical mode must not publish current assurance:

```console
$ python3 tools/evidence_dimensions.py \
    --audit research/receipts/xcii22-provenance-audit.json --historical-audit
refusing: historical mode cannot write the production evidence files; pass explicit --out and --evidence-keys-out
rc=2
```

The production files are byte-identical after the production run above (no diff in
`research/axis-a/`), confirming the digest binding and the fold are unchanged.

## 4. What is not claimed

- T11.57.1.3 (binding each verdict to statement, executable, artefact, kernel environment and
  transcript) remains open; this receipt closes `.1.1` and `.1.2` only.
- No build was run (the memory gate at 24 GB available vs 36 GB required; see T11.57.5.1).
- Coverage remains 255/898; this is an assurance revision, not a coverage increase.
