# 0046 — Target-identity-only refreeze after sanctioned admission to 286/898 (T11.139.35)

- **Status:** Accepted for the T11.139.35 admission transaction (working tree; orchestrator
  review required before commit)
- **Date:** 2026-12-28
- **Author:** T11.139.35 orchestrator
- **Related:**
  - `TODO.md` T11.139.35 (P1 post-evaluation additional admission to 286/898)
  - `research/receipts/t11_139_admission35.md` and
    `research/receipts/t11_139_admission35_measurements/`
  - `research/sealed/frozen.json` (sealed-engine-freeze/v2)
  - Decision 0044 (freeze v2 binds loaded construction sources and
    configuration) and 0045 (quotient-error certificates and refreeze)
  - `research/receipts/t11_139_final_spend.md` (sealed T11.139.40 outcome,
    pinned to freeze `4d3458d8…`)

## Defect

The sanctioned admission transaction for `x86.bignum_tomont_p256_alt`,
`x86.bignum_cmul_p256` and `x86.bignum_cmul_p256_alt` (T11.139.35) appended the
three admitted rows to `research/axis-a/expected-statements.csv` and
`research/axis-a/artifact-bindings.csv`. Freeze v2 binds the complete contents
and SHA-256 digests of both target-identity tables. After the admission,
`freeze_sealed_engine --verify` therefore failed closed:

```text
freeze_sealed_engine: verify FAIL: target_identity.artifact_bindings.bytes: recorded=61861 current=62543
freeze_sealed_engine: verify FAIL: target_identity.artifact_bindings.sha256: recorded="b063d4a6304d3494e41c0be32c00754eb2da99ce812e55e632351afaf25fc24a" current="e5b028a1fa21e188d61eb1f97b1b46cc9384b370ae9c3adf7317a6fe937437c7"
freeze_sealed_engine: verify FAIL: target_identity.expected_statements.bytes: recorded=172700 current=174575
freeze_sealed_engine: verify FAIL: target_identity.expected_statements.sha256: recorded="385161c9a75d52b68821d9032587ccf23aa67ef941a2f6494abd1c294bf5ea74" current="14cea99b3c549219d8583266ded325d00c599d69ff71ef64bed7a23da0bd0db3"
freeze_sealed_engine: verify=fail manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json errors=4
```

The engine was not modified: the 19-source construction closure
`ff05e56c97cde5b89028b963a3fcb1373edcd14c64decfb8679a0e4f9d8c6bc8`, release
`emit` (`d703b3b4…`) and release `emit_x86` (`2a6a5706…`) are unchanged. The
sealed T11.139.40 attempt and its preregistration remain historically pinned to
freeze `4d3458d8…`; that evidence is preserved untouched.

## Decision

Regenerate `research/sealed/frozen.json` with the native
`target/debug/freeze_sealed_engine --out research/sealed/frozen.json` from the
committed freeze-v2 source (no Python), verify it, and propagate the
digest-only ripple:

- old frozen digest
  `4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea`;
- new frozen digest
  `1a38675426b564b6402170c0076e5907f5530026c50d450011a96ae87e3615f6`;
- changed fields: only `target_identity.{expected_statements,artifact_bindings}.{bytes,sha256}`.
  All construction sources, engine binaries, `Cargo.lock`, inference configuration,
  resource conditions and other target identities are unchanged;
- release `emit` (`d703b3b4…`) and `emit_x86` (`2a6a5706…`) are unchanged;

The live digest ripple is:

1. the seven admitted construction records whose evidence cites
   `research/sealed/frozen.json` are re-bound through the audited native
   `template_provenance --refresh-evidence research/sealed/frozen.json` mode;
2. `tests/fixtures/t11_131_7h/xcii703.json` and
   `tests/fixtures/t11_131_7h/cli_refusals.json` frozen-digest pins are updated
   to `1a386754…`;
3. `research/receipts/t11_118_18-entrypoint-rehearsal.json` `frozen_sha256`
   fields are updated after native `reserve_entrypoint_reachability rehearse`
   reruns for both private witnesses (all other fields unchanged);
4. `research/sealed/ots-snapshots/manifest.json` records the current active
   reserve digest `8f82dd710c9eb336d0a16c74410dfbf6b231239dbc11fcfacf6072c119bf5fa3`
   (31 active tasks; v6 archive `8341623d…`; the historical `.ots` anchors are
   unchanged, and the manifest still reports `current_target_matches_anchor=false`).

No other freeze or sealed artifact is changed. The historical sealed
preregistration and outcome evidence pinned to `4d3458d8…` remains valid and
untouched; this refreeze only rebinds the live target-identity snapshot after an
authorised admission.
