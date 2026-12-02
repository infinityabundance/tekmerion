# Structure-dispatch fixtures

Committed provisioning for `tests/structure_dispatch.rs`. A clean checkout (CI)
has no `.bench/`, so every assertion the tests make about real objects is driven
by these text fixtures instead. A missing file or a SHA-256 mismatch is a
**test failure**, never a skip: the fixture is mandatory provisioning.

No object file is committed here. AGENTS.md rule 7 forbids committing benchmark
artefacts or object files; the emit tests therefore reconstruct a minimal ELF
object at test time from the recorded instruction encodings.

## Provenance

Every fixture was recorded from the pinned objects under `.bench/s2n-bignum/`
at repository HEAD `200b103`, using the production decoder
`tekmerion::tools::disasm::disassemble` (the same function `build_arm` /
`build_x86` use) and the same disassembler binary. The recorder is an ignored
test in `tests/structure_dispatch.rs`:

```sh
TEKMERION_BENCH_ROOT=.bench \
  cargo test --offline --test structure_dispatch -- --ignored record_fixtures
```

It writes the decoded slices, the corpus excerpt and the manifest. It is a
deliberate act, normally done only when the pinned objects or the corpus change;
the receipt for such a change must cite the new hashes.

## Layout

```
manifest.json                       every fixture, object hash, decoded hash, text hash
problems.json                       excerpt of the pinned corpus (query + theorem_name)
decoded/<arch>/<dir>/<base>.txt     decoded instruction slice and its encodings
```

The decoded slice is line-oriented and human-diffable:

```
# source: .bench/s2n-bignum/arm/fastmul/bignum_sqr_4_8_alt.o
# object_sha256: <64 hex digits>
# arch: arm
# encoding: instruction bytes in memory order, lowercase hex
# steps: 50
1	ldp	220c40a9	x2	x3	[x1]
2	mul	497c039b	x9	x2	x3
```

`index<TAB>mnemonic<TAB>encoding<TAB>operand...` per instruction. Tabs cannot
occur inside an operand; the operands are already split, lower-cased and
bracket-aware exactly as `disasm::split_operands` produces them. `encoding` is
the instruction's bytes in memory order (for an AArch64 word that is the
little-endian byte sequence, not the word value). The hermetic emit tests
concatenate these bytes — restoring the four-byte `ENDBR64` prefix for x86 — into
a minimal ELF64 `.text` in a temporary directory. ELF metadata is not
recorded because the emitter reads only the decoded instruction stream.

## Manifest

Each entry records:

- `arch`, `dir`, `base` — the object identity;
- `source` — the live path the fixture came from (`.bench/s2n-bignum/...`);
- `object_sha256` — provenance: the hash of the pinned source object. It is
  **not** verified against a committed binary, because none is committed; the
  opt-in cross-check verifies it against the live object;
- `decoded`, `decoded_sha256` — the decoded slice and its hash;
- `steps` — the exact instruction count;
- `text_sha256`, `text_bytes` — the hash and length of the `.text` reconstructed
  from the encodings (including the x86 `ENDBR64` prefix), so tampering with an
  encoding is caught even when the mnemonics are unchanged;
- `disassembler` — the executable name, version and binary hash used to record.

`corpus` records the excerpt path and hash, the source `problems.json` path and
hash, and the number of tasks.

The tests verify the decoded and reconstructed-text hashes on **every** load.
Editing a fixture without re-recording the manifest fails the suite.

## Bench override and cross-check

`TEKMERION_BENCH_ROOT` overrides the live bench root (default `.bench`). The
hermetic tests never read it, so pointing it at an empty directory does not
affect them; this is how the CI fix is demonstrated without deleting `.bench`.

`TEKMERION_REAL_OBJECTS=1` enables one extra test,
`pinned_fixtures_agree_with_live_bench_objects`, which asserts that every live
object still has the pinned SHA-256, that its decoded slice equals the committed
one step for step, and that the corpus excerpt matches the live corpus
semantically. Unset, that test is a no-op; CI does not set it.
