# TELOS.027 / CI P0 — provision pinned CaDiCaL 3.1.0 (identity + semantic probe)

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Defect (from review of GitHub Actions):** the `Tests + clippy` job failed with **8
  `tests/cegis.rs` failures** and the log `cadical not found: tried cadical; cannot execute
  "cadical": No such file or directory`. Clean CI never provisioned the solver that
  `src/tools/cegis.rs` resolves at runtime. This was an **environment/provisioning** defect, not
  eight logical ones.

## Fix

Added a step to **both** CI jobs that run `cargo test` (the `tests` job, and the `mutation` job —
`mutate_lifecycle` runs `cargo test`): clone pinned `arminbiere/cadical` tag **`rel-3.1.0`**, build,
install, then **verify identity** (`cadical --version == 3.1.0`) and run a **semantic probe**
(UNSAT → exit 20, SAT → exit 10) *before* any test runs. A missing/wrong solver fails the step; no
test is skipped. `freeze` and `selftest` do not load `cegis` (they run specific test targets), so
they are unchanged.

## Verification (orchestrator)

The exact provisioning commands were **rehearsed locally** (network available) — not merely written:

```
$ sh .bench/cadtest/build.sh      # clone rel-3.1.0, ./configure, make, verify, probe
version=3.1.0
unsat_rc=20 sat_rc=10
CADICAL_PROVISION_OK
```

Workflow YAML parses:

```
$ python3 -c "import yaml; yaml.safe_load(open('.github/workflows/ci.yml')); print('yaml_ok')"
yaml_ok
```

And the tests that were failing now pass with a solver present:

```
$ tools/cap.sh 12G -- cargo test --offline --test cegis
running 11 tests
test result: ok. 11 passed; 0 failed
```

Tag `rel-3.1.0` confirmed to exist upstream (release "3.1.0", commit `6b3d70b`).

## Honest limitation

This host cannot run GitHub Actions. The evidence above is: (a) a full local rehearsal of the exact
clone/build/verify/probe commands, (b) YAML validation, and (c) the failing test target passing with
the provisioned solver. **The definitive confirmation is the next CI run being green**, which must
be observed, not assumed (AGENTS §6/§8). Until then this is recorded as "provisioning fixed, CI run
pending observation", not "CI green".

## Why not skip the tests

A locally green laboratory and a failing clean environment are not equivalent (the review's point).
The correction provisions the tool; it does not weaken or skip `tests/cegis.rs`.
