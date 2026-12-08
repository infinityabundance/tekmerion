# XCII.364 — evidence identity layering and strict admission

**Date:** 2026-12-08 (UTC)
**Base:** `staging` @ `7271e31` (working tree; **no commit** in this task)
**Tasks:** T11.60.1.1 – T11.60.1.7 (P0 evidence identity layering, strict admission,
collection binding, transcript bytes, dependency-completeness policy).

**Headline, measured:** the 184 `bound-observation/v1` records were recomputed
from their stored records and transcripts **without re-running any proof** under
the split keys. The real fold reports **`K_proof` 184 available / 71 unavailable,
`K_construction` 184 / 71, `K_observation` 184 / 71, `K_collection` unknown,
bound observations used 184 / 0 unavailable, consistency admission 184 admitted /
71 refused**. Strict byte admission of the same 184 records is **184 admitted /
0 refused**. This is **184/255**, not 255/255.

Two environment drifts were measured during this task and are reported below
rather than hidden. The `adjudicate` binary recorded in every bound observation
was rebuilt after capture; it is construction provenance (reported as
`engine_live_bytes`, not a `K_proof` input). The debug emitters had also been
rebuilt, so the old emission census no longer bound the live binaries; §9
records the re-registration: the emitters were rebuilt under the 8 G cap, a
fresh 255-task sweep was run, and `current-emission.csv` was regenerated at
HEAD `7271e31` (`arm` `991630eb…`, `x86` `8ed6338d…`). The fold now measures
`currently_reproducible yes=211 / no=37 / unknown=7` and `certificate` 211/255.

---

## 1. Layer split (T11.60.1.1)

The evidence identity is now four layers, with the **engine removed from
`K_proof`**:

```
K_proof        = H(artifact, statement, certificate, semantics,
                   dependencies, target_manifest, kernel)
K_construction = H(engine, configuration)
K_observation  = H(K_proof, K_construction, observation_sha256,
                   transcript_sha256, verdict)
K_collection   = H(domain, n, MerkleRoot(K_observation_1 .. K_observation_n))
```

* `K_proof` binds only what makes the proof valid. The domain tag is
  `evidence-proof-key/v2`.
* `K_construction` binds the engine identity **and** the recorded construction
  recipe (`configuration`): architecture, emission path, capture driver digest at
  capture time, and exec constructor. Domain tag
  `evidence-construction-key/v1`.
* `K_observation` includes `K_construction`; domain tag
  `evidence-observation-key/v2`.
* `K_collection` is the ordered-log identity; §3.

The configuration is derived from the record, not the live tree
(`tools/evidence_dimensions.py:configuration_identity`). A historical row that
records no engine/configuration leaves `K_construction` unavailable; the current
freeze/recipe is never back-filled.

**Tests (in `tools/evidence_dimensions.py --self-test`):**

```
self-test ok identical proof bytes under two engine versions share K_proof
self-test ok two engine versions differ in K_construction
self-test ok two engine versions differ in K_observation
self-test ok a kernel change changes K_proof
self-test ok a kernel change leaves K_construction fixed
self-test ok the engine is not a K_proof component
```

---

## 2. Strict admission vs consistency (T11.60.1.2, T11.60.1.4)

`check_consistency` (`--check-admission`) and `admit_strict` (`--admit-strict`)
are separate modes and the output names the mode:

* **consistency** — historical/partial schemas are allowed; it proves only that
  the `K_proof` components a table *does* carry recompute to one key per task. A
  partial identity is never a complete proof identity.
* **strict** — every mandatory component must be present (seven `K_proof`
  components, both `K_construction` inputs, `observation_sha256`,
  `transcript_sha256`, `verdict`); all three keys are recomputed and compared;
  and authenticity is verified from bytes. A transcript digest is never trusted
  because it appears in JSON: the captured bytes are gated (gzip-decoded where
  the record says so) and must hash to `transcript_sha256`. An empty table is
  refused in both modes.

Empty-table control:

```
$ printf 'task,artifact\n' > /tmp/empty.csv
$ python3 tools/evidence_dimensions.py --check-admission /tmp/empty.csv
admission_mode consistency (partial/historical schemas allowed; not a strict proof identity)
observations 0
admitted 0
refused 1
  refuse (table): empty-table
# exit 1

$ python3 tools/evidence_dimensions.py --admit-strict /tmp/empty.csv
admission_mode strict (every mandatory component present, recomputed, bytes verified)
observations 0
admitted 0
refused 1
  refuse (table): empty-table
# exit 1
```

The strict table path authenticates `artifact`, `certificate`, `statement` (the
specification file named by the row) and `transcript`; a row that records only
digests is refused. Strict byte admission of the records uses the same
recomputation and additionally hashes every component named by the record.

Self-test controls:

```
self-test ok a partial component set passes consistency (historical/partial schemas allowed)
self-test ok a partial identity is refused in strict mode
self-test ok a complete, byte-verified observation is strictly admitted
self-test ok strict refuses a transcript digest its bytes do not match
self-test ok strict refuses a recorded transcript digest with no captured bytes
```

---

## 3. Collection binding (T11.60.1.3)

`K_collection = H(domain, n, MerkleRoot)`; the collection type is an **ordered
log** of observations in canonical task order (`domain=ordered-log`), so order
and multiplicity matter. It is not a set (a set would drop order and
multiplicity) and not an unordered multiset.

Odd-node duplication makes the bare Merkle root non-injective: `(A,B,C)` and
`(A,B,C,C)` produce the same root. Binding `n` separates them. Regression
(measured in the self-test):

```
self-test ok odd-node duplication makes the bare Merkle root collide
self-test ok (A,B,C) and (A,B,C,C) have different collection identities
self-test ok the collection is an ordered log, not a set
```

The production collection key remains `unknown` because 71 observation keys are
unavailable; a partial collection has no root. The fold prints
`collection_key: unknown reason=unavailable-observation-key n=255 type=ordered-log`.

---

## 4. Dependency-completeness policy (T11.60.1.5)

Validating every artifact listed in an inventory authenticates those artifacts;
it is **not** proof that the inventory is exhaustive. The policy is now explicit:

* `INVENTORY_POLICY = "relative-to-recorded-inventory"`;
* `--inventory-policy NAME` declares it;
* `--require-inventory-policy` refuses when it is undeclared.

Verbatim:

```
$ python3 tools/evidence_dimensions.py --verify-authenticity research/sealed/frozen.json \
    --inventory-policy relative-to-recorded-inventory --require-inventory-policy
frozen_authenticity yes=21 no=0 unknown=0 overall=yes
inventory_policy relative-to-recorded-inventory
inventory_scope validating every artifact in the recorded inventory authenticates those artifacts; it is not proof that every required artifact was listed. The result is relative to the recorded inventory, not exhaustive closure.
# exit 0

$ python3 tools/evidence_dimensions.py --verify-authenticity research/sealed/frozen.json \
    --require-inventory-policy
refusing: the dependency-inventory policy is undeclared; pass --inventory-policy relative-to-recorded-inventory to authenticate a recorded inventory (it is not exhaustive closure)
# exit 2
```

The 21 records are 2 engine binaries + 1 `Cargo.lock` + 11 HOL library entries +
6 kernel scripts + 1 HOL entry point. The `21/21` result is therefore
**relative to the recorded inventory**, not exhaustive closure.

---

## 5. The real fold (T11.60.1.7)

Record migration (rewrites only each record's `keys` block; transcripts untouched):

```
$ python3 tools/evidence_dimensions.py --recompute-records research/axis-a/observations
records 184
recomputed 184
failed 0
# exit 0
```

Production regeneration:

```
$ python3 tools/evidence_dimensions.py \
    --bound-observations research/axis-a/observations \
    --inventory-policy relative-to-recorded-inventory
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 255
current_emission_rows 248
historically_accepted: yes=255 no=0 unknown=0
valid_proof: yes=255 no=0 unknown=0
currently_reproducible: yes=211 no=37 unknown=7
dependency_closed: yes=255 no=0 unknown=0
artifact_bound: yes=255 no=0 unknown=0
independently_constructed: yes=0 no=44 unknown=211
statement_bound: yes=254 no=0 unknown=1
revoked: yes=0 no=255 unknown=0
currently_admissible: yes=254 no=0 unknown=1
evidence_key: available=184 unavailable=71
proof_key: available=184 unavailable=71
construction_key: available=184 unavailable=71
observation_key: available=184 unavailable=71
collection_key: unknown reason=unavailable-observation-key n=255 type=ordered-log
evidence_key_admitted 184 refused 71
inventory_policy relative-to-recorded-inventory
statement_unknown 1: x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT
certificate_unavailable 44 transplanted 44 sets_equal=True
bound_observations: used=184 unavailable=0
freeze_authenticity: yes
bindings: statement=254/255 executable=255/255 certificate=211/255 semantics=255/255 dependencies=255/255 target_manifest=255/255 kernel=184/255 engine=184/255 configuration=184/255 ledger=255/255 observation=255/255 transcript=184/255 verdict=255/255
# exit 0
```

Consistency admission of the committed table:

```
$ python3 tools/evidence_dimensions.py --check-admission research/axis-a/evidence-keys.csv
admission_mode consistency (partial/historical schemas allowed; not a strict proof identity)
observations 255
admitted 184
...
refused 71
# exit 1 (71 refusals are the 71 tasks with no admitted capture)
```

The evidence-keys table now carries (in order) the seven `K_proof` components,
`engine`, `configuration`, `ledger`, `observation_sha256`, `transcript_sha256`,
`verdict`, then `proof_key`, `construction_key`, `observation_key`,
`collection_key`, `evidence_key`, and the reasons. The same fold command
without `--inventory-policy` prints `inventory_policy undeclared` and writes
byte-identical tables.

---

## 6. The named unknowns and the certificate gap (T11.60.1.6)

The single `statement_bound`/`currently_admissible` **unknown** is
`x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT`, printed by the fold as:

```
statement_unknown 1: x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT
```

Exact reason: it is `official_accepted` and present in the dependency-closed
replay, but it has **no row in `research/axis-a/expected-statements.csv`**, so
there is no specification-derived expected conclusion digest to bind
(`statement_bound = unknown`). It is the one refusal in the 184/255 batch whose
cause is `no-expected-statement-digest`; it has no admitted capture either. It
is not `yes` and is not coerced to `yes`. Resolving it requires deriving its
expected conclusion from the benchmark `query` in the sealed environment and
committing that row — a separate task, not a relaxation of the standard.

`certificate = 211/255` is not an unexplained gap. The 44 rows without a
certificate are **exactly** the 44 coverage rows whose `construction` is
`transplanted:*`:

```
$ # fold output
certificate_unavailable 44 transplanted 44 sets_equal=True
```

The certificate component is now evidenced by the **recorded** emission census
(a `matches = yes` row whose emitted digest equals both the recorded audit
digest and the audit's `answer_sha256`), not by the live emitter binary. That is
why the 211/44 split survives the emitter rebuild in §9 while
`currently_reproducible` (the live, revision-bound dimension) does not.

---

## 7. Strict admission of the 184 records

```
$ python3 tools/evidence_dimensions.py --admit-strict research/axis-a/observations
admission_mode strict (every mandatory component present, recomputed, bytes verified)
observations 184
admitted 184
...
refused 0
engine_live_bytes mismatch=184 unknown=0 (construction pin retained; not a K_proof input)
# exit 0
```

One record, verbatim:

```
$ python3 tools/evidence_dimensions.py --admit-observation \
    research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/observation.json
bound_observation arm.bignum_add.BIGNUM_ADD_CORRECT
  K_proof 30402f47b38222fee706a5043fc82788173f01435b77d8081f766e51b77855bd
  K_construction 282439f5de9c5e173f62e1f1f556896145e3ba08d8dffaaac5923feb7001d27f
  K_observation d6e0bb7c5589e8153ac7628aabf153b496d543a0488083a01d465e99afeeaec1
  engine_live_bytes engine.binaries[0]=no,engine.binaries[1]=yes,engine.binaries[2]=yes,engine.binaries[3]=yes,engine.binaries[4]=yes,engine.binaries[5]=yes
admitted 1
# exit 0
```

The strict **table** path refuses the projection (it records digests, not
bytes):

```
$ python3 tools/evidence_dimensions.py --admit-strict research/axis-a/evidence-keys.csv
admission_mode strict (every mandatory component present, recomputed, bytes verified)
observations 255
admitted 0
refused 255
  refuse arm.bignum_add.BIGNUM_ADD_CORRECT: authenticity-unavailable:artifact:no-byte-path
...
# exit 1
```

This is the intended distinction: 184 records admit from bytes; 71 historical
rows without a capture stay unavailable; the 184-row CSV projection cannot be
strictly admitted because it names no bytes.

The record migration changed **only** the `keys` block. One diff:

```diff
  "keys": {
-  "K_observation": "c192343e200940cf27ac3b6559dbc0b5dddcc29d2c35d0919493a4259d1d98f7",
-  "K_proof": "af67f43f07500940ee6f18075b9efde63a5e7a93ed707fe39035aa7bfef4e7f8"
+  "K_construction": "282439f5de9c5e173f62e1f1f556896145e3ba08d8dffaaac5923feb7001d27f",
+  "K_observation": "d6e0bb7c5589e8153ac7628aabf153b496d543a0488083a01d465e99afeeaec1",
+  "K_proof": "30402f47b38222fee706a5043fc82788173f01435b77d8081f766e51b77855bd"
  },
```

`research/axis-a/observations/index.json` is the capture-time run log (it carries
verbatim admission stdout and peak memory) and was **not** rewritten; the
canonical recomputed keys are in each `observation.json` and in the committed
tables.

---

## 8. Self-tests and the Rust checker tests

```
$ python3 tools/current_evidence.py --self-test
self-test ok: 75 cases                     # exit 0

$ python3 tools/evidence_dimensions.py --self-test
self-test ok: 60 cases                     # exit 0  (was 42)

$ python3 tools/current_evidence.py
BASE_ROWS 256
EVENTS_APPLIED 142
REJECTIONS 0
ACCEPTED_TASKS 255
RESOLVED_IDENTITIES 255
MISSING 0                                  # exit 0

$ target/debug/deps/evidence_key-d4b27ea0f69d6c54
test result: ok. 4 passed; 0 failed

$ target/debug/deps/withholding_protocol-72280ec49b82935f
test result: ok. 3 passed; 0 failed
```

(The Rust test binaries were run directly so no cargo rebuild could relink the
recorded emitter binaries.)

---

## 9. Measured environment drift (reported, not hidden)

**(a) The recorded `adjudicate` binary is gone.** All 184 records pin
`engine.binaries[0] = target/debug/adjudicate` at `15976e51…` (120,954,024 bytes).
The binary on disk is `e62b696f…` (121,652,512 bytes), rebuilt at 14:51 after
capture (the captured bytes are not in `target/debug/deps/` either). Re-hashing
the recorded engine binaries therefore yields `mismatch = 184`, one per record
(the other five engine entries in each record still match: 920 `yes`). Because
the engine is construction provenance, this does **not** move `K_proof`; it is
reported as `engine_live_bytes`, and the record's construction identity remains
the pinned `15976e…` that actually adjudicated the proof.

**(b) The emission census was re-registered at HEAD.** The committed
`current-emission.csv` had been written at `415799d` (`f226…`/`f8b4…`); the
debug emitters were later rebuilt, so T11.16.4 correctly made the cell
`unknown`. To restore the binding, the emitters were rebuilt under the 8 G cap
(`tools/cap.sh 8G -- cargo build --offline --bin emit --bin emit_x86`; peak
group RSS about 1.9 GB), a fresh 255-task sweep was run capped
(`tools/cap.sh --timeout 1800 8G -- python3 .bench/xcii349/sweep.py`;
248 emitted / 7 no route), and `current-emission.csv` was regenerated from the
measured binaries and HEAD by `python3 .bench/xcii349/make_census.py`:
`compiler_revision = 7271e3118bae6f0b1bd0f8579fd9880457d59f8b`, emitter
digests `991630eb…` (arm) / `8ed6338d…` (x86), `matches` **211 yes / 37 no**.
The fold now measures `currently_reproducible: yes=211 no=37 unknown=7` and
`certificate` 211/255. The answer identities did not change: all **248**
`emitted_sha256` values in the fresh sweep are byte-identical to the previous
census, so only the emitter/revision binding moved. The binding now describes
the current build (`compiler_revision = 7271e31…`).

**(c) Freeze authenticity is still `yes`.** All 21 recorded frozen-descriptor
artifacts match their bytes on disk (`frozen_authenticity yes=21 no=0
unknown=0`), relative to the recorded inventory (§4).

---

## 10. Files and diff

Changed: `tools/evidence_dimensions.py` (layer split, collection identity,
strict/consistency modes, transcript-byte gate, inventory policy, record
migration), `research/axis-a/observations/**/observation.json` (184 records,
`keys` only), `research/axis-a/evidence-keys.csv`,
`research/axis-a/evidence-dimensions.csv`, `research/axis-a/current-emission.csv`
(re-registered at HEAD), `research/CLAIMS.md`, `README.md`, this receipt. Not
touched: `TODO.md`, `src/**`, sealed targets, any captured transcript.

```
$ git --no-pager diff --stat
... (184 observation.json files, 5 changed lines each)
 README.md                                          |   29 +-
 TODO.md                                            |  117 ++   (pre-existing; not edited here)
 research/CLAIMS.md                                 |   22 +-
 research/axis-a/current-emission.csv               |  496 ++++-----
 research/axis-a/evidence-dimensions.csv            |  510 ++++-----
 research/axis-a/evidence-keys.csv                  |  512 ++++-----
 tools/evidence_dimensions.py                       | 1171 ++++++++++++++++++--
 191 files changed, 2518 insertions(+), 1259 deletions(-)
```

(This is the tracked working-tree diff. It includes the **pre-existing**
`TODO.md` change, which this task did not make; excluding it, this task changes
190 tracked files. The new receipt is untracked and therefore not in the count.)

---

## 11. What is established, and what is not

**Established**

* the engine is out of `K_proof`; identical proof bytes under two engine
  versions share `K_proof` and differ in `K_construction` / `K_observation`,
  while a kernel change moves `K_proof`;
* 184 records recompute under the split keys from their stored records and
  transcripts, with no proof re-run; `K_proof`, `K_construction` and
  `K_observation` are each 184 available / 71 unavailable;
* strict admission is 184 admitted / 0 refused over the records, with every
  component and the captured transcript re-hashed; the 184-row CSV projection
  is 0/255 because it names no bytes;
* the collection is an ordered log and `(A,B,C)` and `(A,B,C,C)` cannot share an
  identity; the production collection key is `unknown` because 71 keys are
  missing;
* the dependency-inventory policy is explicit and an undeclared policy is
  refused; 21/21 means relative to the recorded inventory;
* the one `statement_bound` unknown is named, and `certificate = 211/255` is
  exactly the 44 transplanted rows;
* the emission census is re-registered at HEAD `7271e31` and the fold measures
  `currently_reproducible` **211 yes / 37 no / 7 unknown**.

**Not established**

* 255/255 bound observations (71 have no admitted capture);
* a complete `K_collection` root (71 observation keys missing);
* that the rebuilt `adjudicate` is byte-identical to the captured one (it is
  not, and that is recorded as construction drift, not a proof change);
* any claim about a task beyond its recorded budget and version.
