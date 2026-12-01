# POLY.2 — external `lrat-trim` federation on the two real native certificates

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Task:** POLY.2 (SAT-certificate federation, Wave 2). Independent checking of the actual DIMACS/LRAT
  payloads by an external checker, not Tekmerion's own reimplementation.
- **External checker:** `lrat-trim`, `.bench/kf01b/prefix/bin/lrat-trim`,
  sha256 `1259b92bb0bc222e7a1e1b118fc3ebb4a1a50e43b83a52d4e971baafa876d037`. This is an independent
  C implementation; it is distinct from `src/tools/lrat_trim.rs` (Tekmerion's Rust trimming code).
- **CakeLPR:** **ENVIRONMENT_FAILURE** — not provisioned (only the Candle `cake` HOL checker exists at
  `.bench/frontier/src/candle/candle/build/cake`, which is out of scope for LRAT checking).

## Payloads

Extracted from the text `.cert` fixtures: each `blob cnf` / `blob lrat` line is hex; decoded sizes equal
the declared lengths, and the DIMACS headers match the RV.50/51 receipt (121 vars/370 clauses; 1018
vars/3117 clauses).

| artifact | size | sha256 |
|---|---|---|
| `.bench/ix86/old-src/tests/fixtures/native/add_comm_8.cert` | 27,209 B | `5588fc0294cdb346fffb477b70c955518eee3cc1a9e5ada6c5ff2afa471ed2fe` |
| `.bench/ix86/old-src/tests/fixtures/native/sub_add_64.cert` | 231,932 B | `cd107618ddc32644c074f23ed7cfd1d0eba28ef2c348a45f63ca5519cad136c5` |
| `.bench/poly2/add_comm_8.cnf` | 4,247 B | `af929bb22462710ba2979b9e2ed827492316000b4ebe016be8bffae0866712f3` |
| `.bench/poly2/add_comm_8.lrat` | 9,146 B | `2ee291d5ecf9d3ec0c156a1a6c62729c5c93eb02a438e3aa0d3a11e9c2277dfa` |
| `.bench/poly2/sub_add_64.cnf` | 42,928 B | `81ec27114d517ebe1eebfa56fe66280c150cbb0684136b9ac58c0ea6f72bc476` |
| `.bench/poly2/sub_add_64.lrat` | 72,822 B | `8dcb08d567f1a71db639886555f17bec99ee08e49b27399eb20e168ec7c0bfee` |

## Positive result

```
$ lrat-trim .bench/poly2/add_comm_8.cnf .bench/poly2/add_comm_8.lrat
s VERIFIED                       (rc=20)
$ lrat-trim .bench/poly2/sub_add_64.cnf .bench/poly2/sub_add_64.lrat
s VERIFIED                       (rc=20)
```

Both real refutations are independently accepted by the external checker.

**Acceptance signal.** `lrat-trim` claims acceptance only by printing `s VERIFIED`; its exit status is
not the signal (`rc=20` on success, `rc=0` on some non-verifications). The controls below confirm this,
so the criterion used here is the literal `s VERIFIED` line.

## Adversarial controls (ten, on the real payloads)

| fixture | control | mutation | lrat-trim result |
|---|---|---|---|
| add_comm_8 | `no_empty` | delete the final empty-clause line | rc=0, **no** `s VERIFIED` |
| add_comm_8 | `trunc` | keep first 200 of 208 lines | rc=0, **no** `s VERIFIED` |
| add_comm_8 | `bad_hint` | last line hint `546` → `999999` | rc=1, `parse error … antecedent '999999' … exceeds clause` |
| add_comm_8 | `wrong_lit` | line 2 first literal `56` → `-56` | rc=1, `antecedent '371' does not produce unit while checking clause '372'` |
| add_comm_8 | `reused_id` | line 3 id `373` → `372` | rc=1, `line identifier '372' … does not increase` |
| sub_add_64 | `no_empty` | delete the final empty-clause line | rc=0, **no** `s VERIFIED` |
| sub_add_64 | `trunc` | keep first 1000 of 1251 lines | rc=0, **no** `s VERIFIED` |
| sub_add_64 | `bad_hint` | last line first hint → `9999999` | rc=1, `parse error … antecedent '9999999' … exceeds clause` |
| sub_add_64 | `wrong_lit` | line 2 first literal `128` → `-128` | rc=1, `antecedent '2659' does not produce unit while checking clause '3119'` |
| sub_add_64 | `header` | CNF header clause count `3117` → `3118` | rc=1, `parse error … clause missing` |

All ten are refused. Two of them (`no_empty`, `trunc`) are refused by *silence* (no `s VERIFIED`), which
is why the acceptance criterion is the literal `s VERIFIED` line rather than the exit code.

## Scope

- `lrat-trim` establishes that the CNF is unsatisfiable. It does **not** establish that the CNF encodes
  the intended proposition; that obligation belongs to the verified encoder semantics
  (`enc_complete`/`enc_valid`), separately checked. This receipt is Level I (evidence), not Level II
  (meta-theorem) or Level III (cross-foundational).
- The ten logical controls that Tekmerion's own parser/replay must also refuse live in
  `tests/checker_layers.rs`; this receipt exercises the *external* checker on the same real payloads.
- CakeLPR remains `ENVIRONMENT_FAILURE` until provisioned; it is recorded as not-run, never as success.

## Follow-up (append 2026-12-01)

CakeLPR is now provisioned and accepts both real certificates (`s VERIFIED UNSAT`) and refuses all ten
mutations: see `research/receipts/poly2-cakelpr-federation.md`. The `ENVIRONMENT_FAILURE` above is resolved.
