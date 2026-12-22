# Native helper additions (T11.131.8 part 1)

No new binary target was added; all shell-facing helpers are subcommands of the
existing `script_support` binary (`src/bin/script_support.rs`).

## `src/tools/script_support.rs`

New subcommands:

- `barrier-log inspect --log PATH [--keys]` — report `exit_status` and, with
  `--keys`, the sorted top-level key list using Python `repr` for the list.
- `net-probe connect --host HOST --port PORT [--timeout SECS]` — real
  `TcpStream::connect_timeout`.
- `net-probe dns --host HOST` — real `ToSocketAddrs` lookup, prints the resolved
  IPv4 address on success and exits non-zero on failure.
- `residual-prefix --proof PATH --theorem THEOREM --out PATH`.
- `remove-linenum-dirs --input PATH --output PATH`.
- `sealed-jail-manifest-info --manifest PATH`.
- `sealed-jail-guard-info --guard-manifest PATH --population-manifest PATH`.
- `sealed-jail-attest --repo DIR --guard-manifest PATH --population-manifest PATH --freeze-tag TAG --out PATH`.
- `synthetic-compiler --arch ARCH --object PATH --statement PATH --out PATH`.
- Dispatch to `kernel-compare`, `kernel-generation-check`,
  `provenance-figures`, `provenance-profiles`.

## `src/tools/kernel_library_support.rs` (new)

- `compare_section`: exact parser for the HOL report line grammar, expected
  lemma lookup from `research/axis-a/kernel-lemmas.json`, `OK`/`DRIFT` output
  and summary formatting, exit 0/1.
- `check_generation`: reads `MADD_ROOTS` from
  `src/tools/arith_derive/madd_library.rs`, parses blocks from
  `tools/mul_forms_check.ml` and `tools/madd_prelude_check.ml`, expands the
  closure, validates core/prelude facts (`hyps=0`, `mask=[1,2,3]`) and prints
  the recorded `roots=26 selected=44 ... sha256=a4441ade...` line.

## `src/tools/provenance_script.rs` (new)

- `figures`: reads `research/receipts/xcii22-provenance-audit.json`, preserves
  the previous field order/spacing/ratio formatting and failure message.
- `profiles`: full native port of the XCII.28 `inference_profiles` generator
  and checker (`--print`, `--write`, `--check`), including duplicate-id
  refusal, measurement-answer identity check, primitive-rule totals,
  histogram-distance check, separation metrics, exploratory residual fit,
  deterministic sorted JSON (`indent=2` / compact canonical), and exact stale
  keys/measurement messages. Verified against the committed audit with the
  present `.bench/xcii28/measurements.json` (`--check` OK).

`src/tools/mod.rs` declares the two new modules. `src/tools/port_inventory.rs`
adds this task's receipt and measurement directory to its caller-scan exclusion
list. No external crate dependency was added; `net-probe` uses `std::net`, and
attestation digesting reuses `tekmerion::tools::guard::tools_tree_digest_at`.
