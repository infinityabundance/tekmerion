# T11.126.7 — Compact evidence infrastructure (P1)

- **Task:** T11.126.7 (P1) — build a non-destructive, content-addressed,
  compressed, deduplicated evidence store prototype with streaming analysis,
  integrity verification, tests and measured size/lookup/memory results.
- **Starting point:** `staging` at `e6716b2f`; git operations and publishing are
  handled by the orchestrator.
- **Repository state at receipt write time** (`tools/receipt_state.sh`, verbatim):

```text
base=e6716b2fc6b4fdb01403cae26da6591edb3ae581 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

- **Constraints observed:** existing receipts, historical measurements, `.ots`
  anchors, frozen/sealed evidence, pinned values, generated ledgers and
  `TODO.md` were not modified. Protected paths
  (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`,
  `.bench/toplevel-thms/*.ml`, `research/axis-a/proof-consultations.jsonl`) and
  answer text were not read, listed or modified by the prototype; the tool
  refuses them as inputs and outputs. The out-of-band huge input is
  `.bench/t11_126_10/final_target3.json` (192,182,696 B), a measurement trace,
  not a protected path. Committed measurement files are all tiny (largest
  39,004 B, far below 8,388,608 B); large store outputs remain out-of-band
  under the git-ignored `.bench/t11_126_7/` and are referenced by path, size
  and SHA-256.
- **Evidence directory:** `research/receipts/t11_126_7-measurements/`.
- **Files changed (new only):**
  - `tools/evidence_store.py` — content-addressed chunk store, manifest, codecs,
    verify/get/stats/index/lookup, streaming JSON/JSONL summarizer, fail-closed
    path and size policy.
  - `tests/test_evidence_store.py` — 16 focused unit tests (16/16 pass).
  - `research/receipts/t11_126_7-compact-evidence-infrastructure.md` — this
    receipt.
  - `research/receipts/t11_126_7-measurements/` — compact verbatim outputs.

## 1. Design

### 1.1 Evidence object model

The store is a separate directory tree; it never moves, rewrites or deletes the
original receipts or measurements.

```text
<store>/
  manifest.json                         canonical deterministic manifest
  objects/sha256/<00>/<digest>.<codec>  compressed content-addressed chunks
  index.sqlite3                         optional derived lookup index
```

- **Content address / digest:** each chunk object is identified by the SHA-256
  of its *uncompressed* bytes. The object path is
  `objects/sha256/<digest[:2]>/<digest>.<codec>`. The path is the content
  address, so the object is immutable; an existing address is re-verified and
  reused, never overwritten with different bytes. This mirrors Git's
  content-addressable object model (a hash key for stored content, compressed
  on disk), with SHA-256, per-chunk compression and no Git history dependency.
- **Manifest:** `manifest.json` has schema `tekmerion.evidence-store/1`,
  store-wide `settings` (`codec`, `level`, and chunker bounds
  `algorithm=gear64-cdc`, `min_bytes`, `avg_bits`, `max_bytes`) and `entries`
  sorted by `id`. Each entry records:
  - `id` (unique stable key; default repository-relative source path),
  - `sha256` and `size` of the complete original file,
  - `media_type` (JSON, NDJSON, text, Markdown, guessed MIME),
  - optional `workload` and `kind` labels for lookup,
  - ordered `chunks` (list of chunk SHA-256 digests) and parallel
    `chunk_sizes` (uncompressed bytes), whose sum equals `size`,
  - `provenance`: `source_path`, `source_sha256`, `source_size`, and
    `references` (external receipt/link labels, e.g. `T11.126.7`).
- **Canonical/deterministic manifest:** sorted keys, compact separators, UTF-8
  and one trailing newline; no timestamps, hostnames, PIDs or absolute
  random-temp paths for repository files. Re-packing the same inputs with the
  same settings produces byte-identical manifest bytes (unit-tested).
- **Reference counting / links:** chunk digests in entries are the links from
  each entry to immutable objects; a chunk referenced by several entries is
  stored once. `stats` computes per-chunk reference counts, shared chunks and
  shared/total byte savings; `provenance.references` links entries to external
  receipts and is indexed for lookup.
- **Index:** `index` builds an optional SQLite database (stdlib `sqlite3`) with
  tables `metadata`, `entries`, `entry_refs`, `chunks`, and indexes on
  `entries.sha256`, `entries.workload`, `entries.source_path`,
  `entry_refs.ref`, `chunks.digest` (plus primary keys for `id`; SQLite
  `CREATE INDEX` documentation cited in §4). `metadata.manifest_sha256` binds
  the index to the manifest; `lookup` refuses a missing, corrupt or stale
  index.

### 1.2 Chunking and deduplication

- **Chunker:** streaming Gear-64 rolling hash over bytes, boundary when
  `(hash & ((1 << avg_bits) - 1)) == 0` after `min_bytes`, or at `max_bytes`
  (defaults: `min_bytes=16384`, `avg_bits=16` → expected spacing 65,536 B,
  `max_bytes=131072`). The 256-entry Gear table is deterministically derived
  from SHA-256 of byte values 0..255. This is FastCDC-style Gear chunking with
  minimum-chunk skipping; it is not a full FastCDC normalized-chunk
  implementation (the USENIX paper cited in §4 describes normalization and
  further speedups).
- **Why content-defined:** insertions/deletions at the start of a similar file
  resynchronise boundaries locally, so unchanged regions keep the same chunk
  digests. Fixed-size chunks would shift and lose those matches.
- **Lossless reconstruction:** concatenating the verified raw chunks in manifest
  order reproduces the original bytes; `sha256`/`size` of the concatenation are
  checked against the manifest.
- **Measured dedup:** packing the 32 large receipt files (≥100,000 B,
  50,524,301 B total) produced 510 chunk references and 495 unique chunks
  (`stats_receipts.json`). Three shared 131,072 B chunks each had 6 references,
  saving 1,966,080 raw bytes (3.89 % of input; full raw dedup accounting in
  `stats_receipts.json` and `shared_chunk_sizes.txt`, compressed-object savings
  39,035 B). The six references are the near-duplicate
  `dev_real_p384*.json` measurements returned by a single chunk-digest lookup
  (`lookup_by_chunk.json`).
- **Trace metadata / compact event encoding:** repeated object key schemas are
  compressed naturally by the codec within chunks; the streaming analyzer
  additionally deduplicates repeated trace metadata explicitly into one schema
  signature per object shape (for the 192 MB trace, 51,824 marker objects map to
  one schema signature with a single key-list definition; see
  `stream_summary_huge.json`). A columnar event rewrite was not adopted in the
  prototype because the byte-identical lossless round-trip requirement and
  generic arbitrary-JSON support are simpler with compressed raw chunks, which
  already reached 47.22× on the huge artifact. This is a deliberate scope
  choice, not a claim that columnar encoding cannot do better on a known
  schema.

### 1.3 Compression choice and benchmarks

The tool uses Python 3.14 stdlib `compression.zstd` (module version 1.6.0;
`zstd` CLI and `xz` are installed but not required by the tool). `xz` (stdlib
`lzma`), `gzip` (stdlib, `mtime=0` for determinism) and `none` are selectable
codecs; default is `zstd` level 15. Codec/level are recorded in the manifest
and settings changes on an existing store are refused (`settings-mismatch`).

Benchmark on `research/receipts/t11_126_3-measurements/dev_real_p384.json`
(2,111,907 B), verbatim from `codec_bench.txt`:

```text
python 3.14.10
zstd_module_version 1.6.0
file research/receipts/t11_126_3-measurements/dev_real_p384.json
file_bytes 2111907
zstd level=1 compressed_bytes=97549 ratio=21.65 elapsed_s=0.0010
zstd level=9 compressed_bytes=87588 ratio=24.11 elapsed_s=0.0069
zstd level=15 compressed_bytes=83384 ratio=25.33 elapsed_s=0.0410
zstd level=19 compressed_bytes=70393 ratio=30.00 elapsed_s=0.4710
gzip level=6 compressed_bytes=117017 ratio=18.05 elapsed_s=0.0053
xz preset=0 compressed_bytes=94444 ratio=22.36 elapsed_s=0.0132
xz preset=6 compressed_bytes=74008 ratio=28.54 elapsed_s=0.1926
xz preset=9 compressed_bytes=74008 ratio=28.54 elapsed_s=0.1938
```

Choice rationale: level 15 gives 25.33× at 0.041 s on the 2.1 MB file, 11.5×
faster than level 19 (30.00× at 0.471 s) and 4.7× faster than xz-6 (28.54× at
0.1926 s), with ratio close enough that throughput and memory predictability
dominate. Independent chunk compression loses some cross-chunk ratio; the full
32-file store still measured 23.76× object compression (21.01× including
manifest and index), and the 192 MB trace measured 47.22× object compression
(45.94× including manifest).

### 1.4 Streaming analysis

`analyze` (alias `stream-summary`) accepts a file path or `--store/--id` and
never materialises the whole document:

- **JSON:** a chunked byte tokenizer (regex over bounded buffer; handles
  tokens crossing read-block boundaries, including split strings, numbers,
  `-Infinity`/`Infinity`/`NaN` emitted by Python's `json`) feeds an iterative
  parser stack, avoiding recursion and full JSON object construction.
- **JSONL:** buffered line splitting with one `json.loads` per line and the
  same bounded accumulator; a line-size limit is fail-closed.
- **Bounded summary:** top-level keys; counts of objects, arrays, strings,
  numbers, booleans, nulls, non-finite numbers and max depth; per-path array
  statistics (`arrays`, `total_elements`, `max_length`); object key-schema
  signatures per path with deduplicated key lists; per-numeric-path
  `count/min/max/last/non_finite` (finite min/max only); and a `peak_metrics`
  selection for keys matching peak/max/rss/hwm/memory/pss/vm. Numeric-field,
  schema-definition, key-set and per-path-schema caps mark `truncated` rather
  than growing without bound.
- **Store streaming:** for `--store/--id`, decompressed chunks are verified
  (digest and declared raw size) as they are fed to the parser; the final
  stream hash/size must equal the manifest entry, otherwise analysis fails
  closed. No extraction to disk is required.
- **Measured memory tradeoff (honest):** on the 2.1 MB JSON, streaming is not a
  memory win: self `ru_maxrss` 24,288 KB vs naive `json.load` 20,052 KB, and
  0.17 s vs 0.0072 s, because fixed parser overhead exceeds the 2.1 MB document.
  On the 192,182,696 B trace, streaming peak was 31,344 KB vs naive 435,408 KB
  (`ru_maxrss`) / 436,088 KB (cap sampler), about 13.9× lower memory, at
  15.215 s vs 0.561 s (pure-Python tokenizer CPU cost). Streaming from the
  packed store gave 33,088 KB and 15.801 s with all summary fields equal to
  path analysis (`streaming_bench.txt`, `stream_summary_huge_from_store.json`).
  For small files direct `json.load` is cheaper; bounded streaming is for large
  or out-of-band traces.

### 1.5 Integrity verification and fail-closed rules

- `verify` validates manifest schema/types, unique ids, chunk-size sums, and
  for every selected entry: object existence, per-file object size limit,
  decompression, chunk SHA-256, declared raw chunk size, concatenated size and
  whole-file SHA-256. Missing, truncated, corrupt, swapped or tampered objects
  and tampered manifests return nonzero with an explicit error code.
- `get` writes to a temporary file in the destination directory, verifies both
  per-chunk and whole-file digests before `os.replace`, refuses an existing
  destination without `--force`, removes the temporary file on failure, and
  refuses an output over the size limit unless `--allow-large-output` is given.
- `pack` preflights all inputs before reading; checksums are recomputed on read;
  `fstat` before/after detects an input changing mid-read. It writes objects
  atomically, re-verifies any pre-existing content address, and rolls back only
  objects created by a failed batch; an existing manifest is never replaced on
  failure. Duplicate id with different content or metadata is refused
  (`id-conflict`), not updated in place.
- **Policy guards:**
  - Reads/writes of protected paths (`.bench/s2n-bignum/*/proofs`,
    `.bench/ml_files`, `.bench/toplevel-thms/*.ml`,
    `research/axis-a/proof-consultations.jsonl`) are refused (`forbidden-path`);
    writes under `.git`, `research/axis-a`, `research/sealed` or to `*.ots` are
    refused (`protected-path`). Symlink inputs are refused (`symlink-refused`).
  - Every file the tool writes is checked against `--max-store-file-bytes`,
    default `8,388,608` B (`MAX_COMMITTED_BLOB_BYTES`); an object, manifest or
    index over the limit is refused. This encodes AGENTS.md §7b at the point of
    writing, not only in review.
  - Inputs over `--max-input-bytes` (default 64 MiB) are refused before
    reading (`oversized-input`); the 192 MB measurement was explicitly opted in
    with `--max-input-bytes 200000000`. Restores over the output limit are
    refused unless `--allow-large-output`.
  - Corrupt/missing/stale/missing indexes are refused (`bad-index`,
    `stale-index`, `missing-index`); JSON syntax errors fail with
    `json-stream-error` and no partial summary is printed.

### 1.6 Immutability, history preservation and migration plan

- Existing receipts and measurements remain canonical and untouched; the store
  is additive. No existing receipt, measurement, `.ots` anchor, sealed file or
  pinned answer was moved, rewritten, compressed in place or deleted.
- **Non-destructive migration plan (future, opt-in):**
  1. Pack selected immutable inputs into a store outside the canonical tree
     (for example `.bench/evidence-store/`), or a new directory referenced by a
     new receipt; record store manifest SHA-256 and size in the new receipt.
  2. Run `verify` and a byte-identical `get` comparison against the original
     before claiming anything; keep the original files as canonical history.
  3. Only if a future decision record explicitly approves committing a tiny
     store/manifest, keep every committed blob and the total store well under
     8,388,608 B and never commit the full large store; reference out-of-band
     objects by path/size/SHA-256 as in this receipt. A legacy receipt was not
     replaced by a pointer here; historical receipts remain readable as-is.
  4. Deletion/GC of objects is deliberately not implemented; orphans are
     reported by `verify`/`stats` only. A future GC would require an explicit
     decision and refcount proof.
- **Failure modes and guarantees:** content-addressed addresses make silent
  overwrite impossible; a tampered object fails digest check; a changed
  original is detected on re-pack only by comparing `sha256` (the manifest
  records it); a crashed `pack` leaves at most unreferenced objects, reported
  by `stats`/`verify --strict-orphans`, never a misleading manifest entry.

### 1.7 Limitations and open items

- Chunk compression is independent per chunk, so compression ratio is slightly
  below whole-file zstd on small files; larger chunks trade dedup granularity
  for ratio. Defaults are a measured compromise (23.76× on real large receipts,
  47.22× on the 192 MB trace).
- The streaming JSON parser is pure Python and slower than C `json.load` on
  small files; its benefit is bounded memory on large/huge files. It handles
  Python's non-finite literals but rejects malformed JSON rather than guessing.
- `lookup` index latency at the current 32-entry real store is not faster than
  an in-memory manifest scan (honest measured result in §3.5); the manifest is
  only 53,432 B. The index is an indexed, freshness-checked query structure
  that scales with entry count and supports chunk-digest/ref queries, not a
  claimed speed win at 32 entries.
- No network is required by the tool or tests; external references in §4 were
  fetched for design context only. Store outputs under `.bench/` are not
  committed; a future commit of a tiny manifest/index is optional and not
  included here.

## 2. Tool and tests

New files: `tools/evidence_store.py`, `tests/test_evidence_store.py`.
Tests cover byte-identical pack/get (empty, small, multi-chunk, JSON), dedup
stats, object corruption/truncation/missing/manifest tamper, overwrite and
oversized-output refusal, forbidden/protected paths and symlink refusal,
oversized-input/object/manifest limits with rollback, deterministic manifests,
id/settings conflicts, index lookup by all keys and stale-index refusal,
streaming JSON/JSONL summary correctness (including 1-byte block boundaries,
non-finite literals and malformed JSON rejection), analyze from store and
corrupt-store refusal.

Verbatim test run (`python3 -m unittest tests.test_evidence_store -v`, saved in
`unittest.out`):

```text
----------------------------------------------------------------------
Ran 16 tests in 0.059s

OK
```

Existing-test check (same command plus `tests.test_evidence_source_identity`,
saved in `unittest_with_existing.out`):

```text
----------------------------------------------------------------------
Ran 23 tests in 0.092s

OK
```

Receipt lint (`python3 tools/receipt_lint.py`, exit 0; full output in
`receipt_lint.out`):

```text
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Measurement-file size check (all files in the measurements directory; saved in
`measurement_sizes.txt`): largest file is `stream_summary_dev.json` at 39,004 B,
far below the 8,388,608 B limit; the directory total is recorded at the end of
that listing. The large stores remain out-of-band under `.bench/t11_126_7/` and
are referenced in §3.6.

## 3. Measurements (real existing evidence, read-only)

All commands below are actual runs; outputs are stored in
`research/receipts/t11_126_7-measurements/`. Originals were read only.

### 3.1 System state before measurements

`free -g` and `df -h /mnt/1tb_kingston/Tekmerion` (`free_df_before.txt`):

```text
total        used        free      shared  buff/cache   available
Mem:             125          84          33           0           8          41
Swap:            125          50          74
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T   78G  94% /mnt/1tb_kingston
```

### 3.2 Real receipts store (32 files ≥100,000 B)

Commands:

```sh
find research/receipts -type f -size +100000c -print0 | sort -z | \
  xargs -0 python3 tools/evidence_store.py pack .bench/t11_126_7/store_receipts \
  --workload receipts-large --kind measurement --ref T11.126.7
python3 tools/evidence_store.py verify .bench/t11_126_7/store_receipts
python3 tools/evidence_store.py stats .bench/t11_126_7/store_receipts
python3 tools/evidence_store.py index .bench/t11_126_7/store_receipts
```

Packing, verification, indexing and stats outputs (`pack_receipts.out`,
`verify_receipts.out`, `index_receipts.out`, `stats_receipts.json`):

```text
manifest_sha256=e1829d16883d1765b6e043d34dd4d7c3ff79d1115c5ac8370efb568da12be401 manifest_bytes=53432 entries=32 changed=True
verify ok=True entries=32 objects=495 bytes=50524301 orphans=0 errors=0 manifest_sha256=e1829d16883d1765b6e043d34dd4d7c3ff79d1115c5ac8370efb568da12be401
index path=.bench/t11_126_7/store_receipts/index.sqlite3 bytes=225280 entries=32 manifest_sha256=e1829d16883d1765b6e043d34dd4d7c3ff79d1115c5ac8370efb568da12be401
```

| metric (from `stats_receipts.json`) | value |
|---|---:|
| input files | 32 |
| input bytes | 50,524,301 |
| stored object bytes | 2,126,312 |
| manifest bytes | 53,432 |
| index bytes | 225,280 |
| stored total bytes (objects + manifest + index) | 2,405,024 |
| object compression ratio (input / object bytes) | 23.76× |
| overall ratio (input / stored total) | 21.01× |
| chunk references / unique chunks | 510 / 495 |
| unique raw chunk bytes | 48,558,221 |
| dedup saved raw bytes | 1,966,080 (3.89 %) |
| shared chunks / shared saved raw bytes | 3 / 1,966,080 |
| largest stored file bytes / within 8,388,608 limit | 225,280 / true |
| orphan objects / orphan bytes | 0 / 0 |

The six `dev_real_p384*.json` near-duplicates share three 131,072 B chunks
(6 references each; `shared_chunk_sizes.txt` shows 2,805 / 2,491 / 2,511
compressed object bytes and 39,035 compressed bytes saved in total).

**Byte-identical round-trip:** every one of the 32 entries was restored with
`get_entry` to `.bench/t11_126_7/restore/...` and compared byte-for-byte plus
SHA-256 against the original (`roundtrip_receipts.out`):

```text
roundtrip entries=32 matched=32 mismatched=0 exact_byte_compare=all
```

**Corruption detection on a copied store** (`corruption_test.out`,
`corruption_verify.err`, `corruption_get.err`): flipping one byte in a copied
compressed object made `verify` exit 1 and `get` exit 1 with no output file;
the original store still verified clean:

```text
verify ok=False entries=32 objects=437 bytes=43750858 orphans=0 errors=1 manifest_sha256=e1829d16883d1765b6e043d34dd4d7c3ff79d1115c5ac8370efb568da12be401
ERROR object-corrupt: object ad19341ef8f2199555d99a404b9e6fe9329b7f84396edf6bae3c25075517c033 decompressed digest 8ca2ba8ee1bf139008f9e6bea59d4c1d50f4720306ab7901e44e11295e0f0b81
evidence_store: object-corrupt: entry research/receipts/bridge/add_ref_dev.log: object ad19341ef8f2199555d99a404b9e6fe9329b7f84396edf6bae3c25075517c033 failed content digest
verify ok=True entries=32 objects=495 bytes=50524301 orphans=0 errors=0 manifest_sha256=e1829d16883d1765b6e043d34dd4d7c3ff79d1115c5ac8370efb568da12be401
```

### 3.3 Huge out-of-band artifact (`.bench/t11_126_10/final_target3.json`, 192,182,696 B)

Packed with explicit input-size opt-in under `tools/cap.sh --timeout 600 2G`
(`pack_huge.out`, `cap_pack_huge.err`, `stats_huge.json`, `verify_huge.out`,
`cap_verify_huge.err`):

```text
packed .bench/t11_126_10/final_target3.json bytes=192182696 chunks=1517 sha256=d75687d24f798daa99063d024cc48b6fdcd8b23d72261f794076255fd975a978
manifest_sha256=10604a638389a4c4a7bee3a5e72be792f8acebffdd4b42d341bb4890e1188922 manifest_bytes=112800 entries=1 changed=True
verify ok=True entries=1 objects=1517 bytes=192182696 orphans=0 errors=0 manifest_sha256=10604a638389a4c4a7bee3a5e72be792f8acebffdd4b42d341bb4890e1188922
cap.sh: group=3210044 rc=0 sampled_group_peak_rss_kb=39152 max_process_vmhwm_kb=39152 elapsed_s=27.861
cap.sh: group=3210769 rc=0 sampled_group_peak_rss_kb=29436 max_process_vmhwm_kb=29884 elapsed_s=0.252
```

| metric (from `stats_huge.json`) | value |
|---|---:|
| input bytes | 192,182,696 |
| chunks | 1,517 |
| stored object bytes | 4,070,270 |
| manifest bytes | 112,800 |
| stored total bytes | 4,183,070 |
| object compression ratio | 47.22× |
| overall ratio | 45.94× |
| largest stored file bytes | 112,800 (below 8,388,608) |
| orphan objects | 0 |

### 3.4 Streaming analysis vs naive load

Commands were run one heavy process at a time through `tools/cap.sh`; actual
output lines are in `streaming_bench.txt`.

| source | method | bytes | elapsed (s) | peak memory (KB) | notes |
|---|---|---:|---:|---:|---|
| `t11_126_3-measurements/dev_real_p384.json` | streaming `analyze` | 2,111,907 | 0.17 | 24,288 (`ru_maxrss`) | markers 320, objects 2,500; no memory win on 2 MB |
| same 2 MB file | naive `json.load` | 2,111,907 | 0.0072 | 20,052 (`ru_maxrss`) | C parser is fast on a small file |
| `.bench/t11_126_10/final_target3.json` | streaming `analyze` | 192,182,696 | 15.215 | 31,344 (cap peak) | 51,824 markers, 1 schema signature; 13.9× lower peak than naive |
| same 192 MB file | naive `json.load` | 192,182,696 | 0.561 | 435,408 (`ru_maxrss`) | C parser uses 436,088 KB cap peak; 27× faster than streaming |
| packed `store_huge` entry | streaming `analyze --store --id` | 192,182,696 | 15.801 | 33,088 (cap peak) | all summary fields equal to path analysis; chunks verified while streaming |

Huge summary key values from `stream_summary_huge.json`:
`counts` objects=51,872, arrays=6, numbers=5,597,081, strings=311,075,
booleans=7, nulls=5, non_finite_numbers=2, max_depth=6;
`array_stats["parsed.markers"]` = 1 array / 51,824 elements / max 51,824;
markers schema variants = 1 with 51,824 objects; top peak
`parsed.markers[].cg_peak_bytes` max 1,233,027,072 (min 351,072,256,
count 51,824) and `parsed.rss_summary.max_peak_bytes` max 1,233,027,072.
`stream_summary_huge_from_store.json` matches every checked summary field.

### 3.5 Index and lookup latency

`lookup_bench.txt` (1,000 in-process iterations per query on the 32-entry real
store; `index_bytes=225280`, `manifest_bytes=53432`):

```text
index_lookup_id loops=1000 min_us=91.2 median_us=95.2 p95_us=99.9 last_results=1
index_lookup_sha256 loops=1000 min_us=94.0 median_us=97.4 p95_us=101.1 last_results=1
index_lookup_workload loops=1000 min_us=339.7 median_us=346.5 p95_us=377.4 last_results=32
index_lookup_chunk_digest loops=1000 min_us=144.6 median_us=148.7 p95_us=162.1 last_results=6
manifest_linear_scan_workload loops=1000 min_us=0.9 median_us=0.9 p95_us=0.9 last_results=32
manifest_linear_scan_id loops=1000 min_us=0.8 median_us=0.9 p95_us=0.9 last_results=1
index_bytes 225280
manifest_bytes 53432
entries 32
```

Honest reading: at 32 entries the loaded manifest is 53 KB and a Python list
scan is ~0.9 µs, faster than SQLite lookup (~95–347 µs here, including
per-call connection/query overhead). The index is therefore a query/freshness
mechanism (indexed columns for id, SHA-256, path, workload, ref and chunk
digest; stale-index refusal), not a measured speed win at this small scale.
Lookup examples work as specified: `lookup_by_id.json` returns the 2,111,907 B
entry with 19 chunks; `lookup_by_workload.json` returns 32 entries; and
`lookup_by_chunk.json` returns the six near-duplicate `dev_real_p384*.json`
entries sharing the selected chunk digest.

### 3.6 Out-of-band store references

`out_of_band_stores.txt` (kept under git-ignored `.bench/t11_126_7/`, not
committed):

```text
store=.bench/t11_126_7/store_receipts
manifest_path=.bench/t11_126_7/store_receipts/manifest.json bytes=53432 sha256=e1829d16883d1765b6e043d34dd4d7c3ff79d1115c5ac8370efb568da12be401
index_path=.bench/t11_126_7/store_receipts/index.sqlite3 bytes=225280 sha256=369aef4d106a5bc1cfc88dd87775a9c5aa0ea0284c8a25cebe65072887c24ce1
object_files=495 object_bytes=2126312 listing_sha256=4a58700fb9c73c6850e898fb459de909fb656f0b32816a7c1d52374be28051f0
store_total_file_bytes_including_index=2405024
entries=32 referenced_chunks=495
store=.bench/t11_126_7/store_huge
manifest_path=.bench/t11_126_7/store_huge/manifest.json bytes=112800 sha256=10604a638389a4c4a7bee3a5e72be792f8acebffdd4b42d341bb4890e1188922
index_path=(absent)
object_files=1517 object_bytes=4070270 listing_sha256=09b0a847c436229b95ae22e883c9a61961a27d4d8ed99b0b0cf5bd3de3f97355
store_total_file_bytes=4183070
entries=1 referenced_chunks=1517
```

## 4. Sources

- Git Internals — Git Objects (fetched 2026-12-20):
  <https://git-scm.com/book/en/v2/Git-Internals-Git-Objects> — content-addressable
  object database, hash-named objects, zlib compression of stored objects.
- FastCDC: A Fast and Efficient Content-Defined Chunking Approach for Data
  Deduplication, USENIX ATC 2016 abstract (fetched 2026-12-20):
  <https://www.usenix.org/conference/atc16/technical-sessions/presentation/xia>
  — Gear-based CDC, minimum-chunk cut-point skipping and chunk-size
  normalization. This prototype implements deterministic Gear CDC with
  min/avg/max bounds; full normalization was not implemented.
- SQLite `CREATE INDEX` documentation (fetched 2026-12-20):
  <https://www.sqlite.org/lang_createindex.html> — indexed columns used by
  `tools/evidence_store.py`.
- Local toolchain measured in `codec_bench.txt`: Python 3.14.10, stdlib
  `compression.zstd` module version 1.6.0; `xz` 5.8.5 and `zstd` CLI 1.6.0 were
  present on the host (`which`/`--version` checked before implementation) but
  the tool uses only Python stdlib codecs.

## 5. Reproduction notes

- The measurement stores are under `.bench/t11_126_7/` (git-ignored); copy
  `manifest.json`/`index.sqlite3` paths and hashes from
  `out_of_band_stores.txt` to verify. Re-packing the same inputs with the same
  flags yields the same manifest bytes (unit-tested determinism).
- `python3 tools/evidence_store.py --help` lists commands: `pack`, `get`,
  `verify`, `stats`, `index`, `lookup`, `analyze` (`stream-summary`).
- The only tracked changes are new files listed at the top; existing receipts,
  measurements, `.ots` anchors, pinned/frozen evidence, ledgers and `TODO.md`
  were not modified. The orchestrator handles git and publishing.
