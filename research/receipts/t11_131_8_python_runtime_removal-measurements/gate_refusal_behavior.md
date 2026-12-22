# `python_runtime_gate` behavior after T11.131.8 part 1

- `LEGACY_EXCEPTIONS` is now empty (`pub const LEGACY_EXCEPTIONS: &[LegacyException] = &[]`).
  The documented exception mechanism (`LegacyException`, `check_with_exceptions`)
  remains intact for unit tests and reviewed future decisions; the repository
  allowlist is empty and `python_runtime_gate --root . --list-exceptions` reports
  `PYTHON_RUNTIME_GATE_OK files=65 lines=11877 exceptions=0`.
- Invocation refusal is unchanged:
  - `python-invocation-native-available` for a `.py` tool with a native
    `src/bin/<stem>.rs` or built binary;
  - `python-test-invocation` for `-m unittest`, `pytest`, `tests/...` or
    `test_*.py` references;
  - `python-runtime-invocation` for any other non-comment Python invocation in
    active hooks/scripts/CI/README/Makefile surfaces.
- New `.py` file refusal (fail-closed): `check_with_exceptions` now also scans
  repository `.py` files with `fsutil::scan_files_sorted` (default excludes
  `.git`, `.bench`, `target`, `__pycache__`, symlinks skipped) and refuses every
  `.py` not listed in `research/rust-oracle-manifest.json` (`oracles[].path`) or
  `research/rust-port-inventory.json` (`files[].path`) with
  `python-file-unexpected <path>:1`. A missing or malformed manifest/inventory
  yields an empty allowlist, so files are refused rather than allowed.
  Existing inventoried migration files remain allowed until the retirement
  deletion step; the 12 frozen oracle paths are always allowed when listed.
- Tests updated:
  - `tests/t11_131_8a_python_runtime_gate.rs`: repository assertion `exceptions=0`;
    native-available fixture now also asserts `python-file-unexpected`; new test
    refuses an unlisted `tools/new_tool.py`, allows it when named by an oracle
    manifest, and allows it when named by the inventory ledger; added helper
    tests for `barrier-log inspect`, `residual-prefix`,
    `remove-linenum-dirs`, `kernel-compare`, and `kernel-generation-check`.
  - `tests/t11_132_5_python_independence.rs`: fixture now asserts
    `python-file-unexpected`, `exceptions=0`, no `PYTHON_RUNTIME_GATE_EXCEPTION`
    output, and that `sealed_jail_selftest.sh` is refused rather than exempt.
  - `tests/t11_132_4_port_acceptance.rs`: blockers must now contain no
    Python-spawning Rust tests and no inline Python exception lines; the
    `python_runtime_gate.exception_lines` field is asserted to be 0.
  - `tests/xcii232_lint_gate.rs`: the annotated residual-capture handler line is
    updated from 162 to 132 after the inline prefix extractor removal, and the
    pre-existing stale `sealed_capture.sh` pin is corrected from 553 to 538
    (T11.131.8a had already removed 15 lines above it).
