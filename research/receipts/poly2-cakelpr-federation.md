# POLY.2 — CakeLPR federation on the two real native certificates

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Purpose:** the `lrat-trim` federation (`poly2-lrat-trim-federation.md`) used an independent but
  *unverified* C checker. This records the same payloads through **CakeLPR**, a checker with a
  CakeML end-to-end correctness proof down to machine code (Tan, Heule, Myreen, *Verified Propagation
  Redundancy Checking in CakeML*). That changes the evidence from "two unverified checkers agree" to
  "a machine-code-verified checker accepts".
- **Supersedes the CakeLPR `ENVIRONMENT_FAILURE`** recorded in `poly2-lrat-trim-federation.md`.

## Provisioning (from scratch, network available)

```
git clone --depth 1 https://github.com/tanyongkiam/cake_lpr.git      # commit 033aad53d1733bd4b8ca41cf6f1b5fb5d84f8de2
cd cake_lpr
sha256sum -c cake_lpr.sha256        # Makefile, basis_ffi.c, cake_lpr.S, cake_lpr_arm8.S all OK
make                                # x86_64 host -> cc -O2 basis_ffi.c cake_lpr.S -o cake_lpr
```

The repo ships the CakeML-compiled assembly directly (`cake_lpr.S` for x64, `cake_lpr_arm8.S` for ARMv8);
no multi-hour CakeML bootstrap. `make` assembles it with the C runtime (`basis_ffi.c`).

- Upstream pins (README): HOL4 `9783a49979c94c401ff8c0e51b2eefae7ea95ae3`,
  CakeML `665f9b21712ad093e10a404ccc2f78e64a34aeef`.
- Artefact digests verified against the shipped `cake_lpr.sha256`:
  `cake_lpr.S` = `d20ceae0d8fe973a03a1ba8db623b2594161721ab9091305ae60cd581dcc78f7`,
  `basis_ffi.c` = `bd498883fdc0577d734a771fe8197c5ff571f2abdd769b8dc95d46818db5cbbc`.
- Built binary `.bench/poly2/cake_lpr/cake_lpr` sha256 = `dd487e554baa22f6cc5bc0975db21df2bf74cb8d36bb0c43e1faba9834e69719`
  (not committed: `.bench/` is git-ignored; rebuilt by the three commands above).

## Positive result — both real certificates accepted

```
$ cake_lpr .bench/poly2/add_comm_8.cnf .bench/poly2/add_comm_8.lrat
s VERIFIED UNSAT
$ cake_lpr .bench/poly2/sub_add_64.cnf .bench/poly2/sub_add_64.lrat
s VERIFIED UNSAT
```

Same payloads as the `lrat-trim` receipt (add_comm_8: 121 vars / 370 clauses; sub_add_64: 1018 / 3117,
DIMACS headers match RV.50/51).

## Negative controls — ten mutations, all refused

| fixture | control | CakeLPR output |
|---|---|---|
| add_comm_8 | no_empty | `c empty clause not derived at end of proof` |
| add_comm_8 | trunc | `c empty clause not derived at end of proof` |
| add_comm_8 | bad_hint | `c Checking failed at line: 207. Reason: clause index unavailable: 999999` |
| add_comm_8 | wrong_lit | `c Checking failed at line: 1. Reason: clause not empty or singleton after reduction` |
| add_comm_8 | reused_id | `c Checking failed at line: 3. Reason: clause not empty or singleton after reduction` |
| sub_add_64 | no_empty | `c empty clause not derived at end of proof` |
| sub_add_64 | trunc | `c empty clause not derived at end of proof` |
| sub_add_64 | bad_hint | `c Checking failed at line: 1250. Reason: clause index unavailable: 9999999` |
| sub_add_64 | wrong_lit | `c Checking failed at line: 1. Reason: clause not empty or singleton after reduction` |
| sub_add_64 | header | `c DIMACS parse failed at line: 0. Reason: incorrect number of clauses` |

None printed `s VERIFIED UNSAT`.

**Acceptance signal:** the literal `s VERIFIED UNSAT` line. CakeLPR's exit status is **not** the signal
(rc=0 in all of the above, including the refusals), the same caveat as `lrat-trim`; the positive runs and
the refusals are distinguished by the `s VERIFIED` / `c …` text, not the code.

## Consequence for POLY.2

POLY.2 now has **both** checkers on the same real payloads:

| checker | verified? | 2 real certs | 10 mutations |
|---|---|---|---|
| `lrat-trim` (C) | independent, **unverified** | `s VERIFIED` ×2 | refused ×10 |
| `CakeLPR` (CakeML) | **machine-code verified** | `s VERIFIED UNSAT` ×2 | refused ×10 |

The federation state moves from `lrat-trim` alone (one unverified checker) to agreement between an
unverified independent checker and a verified one. That is stronger evidence for the *UNSAT* claim; it is
still Level I (evidence), not Level II/III.

## Scope (unchanged)

- Establishes the two CNFs are unsatisfiable. It does **not** establish that each CNF encodes the intended
  proposition; that obligation is the verified encoder semantics (`enc_complete` / `enc_valid`), checked
  separately.
- Does not cover the whole functional-correctness corpus — these are the two native fixtures.
