# Frozen artifact store (T11.65.15)

This directory keeps the freeze-critical runtime artifacts whose SHA-256 is
recorded in `../frozen.json`, so a rebuild cannot destroy the bytes a sealed run
used.

## Layout

```
research/sealed/artifacts/
  README.md                 this file
  sha256/<sha256>.xz        XZ-compressed original artifact, named by the
                            digest of its *uncompressed* bytes
```

Decompressing a file under `sha256/` and hashing the result must return the file
name. That is the store's own integrity check, independent of the descriptor.

The descriptor (`../frozen.json`) is the authority on which artifacts a run
needs; the store supplies the bytes. `frozen.json` is never written by the store
tooling and the freeze is not re-minted.

## Scope

- Stored: the engine executables the descriptor names (`emit`, `emit_x86`),
  about 3.0 MB compressed.
- Not stored: the HOL image. It is multi-gigabyte and is reconstructed from the
  stamped tree at `.bench/hol-light-stamp3`; it is out of the store's scope.
- A new engine freeze is a new construction freeze. It does not widen the
  trusted logical base, which is HOL Light's kernel and axioms.

See `../SELECTION.md` §7 for the construction-freeze / trusted-base separation.

## Commands

```
python3 tools/frozen_artifact.py verify  --manifest research/sealed/frozen.json
python3 tools/frozen_artifact.py list    --manifest research/sealed/frozen.json
python3 tools/frozen_artifact.py restore --manifest research/sealed/frozen.json \
                                         --name emit_x86 --to /tmp/emit_x86
```

`verify` fails on a missing or mismatched artifact; `restore` materialises the
exact frozen bytes and re-checks the digest.
