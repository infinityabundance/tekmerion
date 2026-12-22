# Shell script inline-Python replacement table (T11.131.8 part 1)

Before: `PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16` (16
allowlisted inline-Python lines in 7 scripts; see `gate_before.txt`).

After: `PYTHON_RUNTIME_GATE_OK files=65 lines=11877 exceptions=0` (see
`python_runtime_gate.txt`).

| Script | Before line(s) | What it did | Native replacement |
|---|---|---|---|
| `tools/barrier_selfcheck.sh` | 37, 47 | JSON log inspection (`exit_status`, sorted keys) | `script_support barrier-log inspect --log PATH [--keys]` |
| `tools/barrier_selfcheck.sh` | 115, 116, 127, 128 | Network-isolation probes using system Python `socket.connect(('1.1.1.1', 53))` and `gethostbyname('example.com')` inside the barrier view | `script_support net-probe connect --host 1.1.1.1 --port 53 --timeout 3` and `net-probe dns --host example.com`; the native `script_support` binary is staged at `/tmp/tekmerion-rb-net-probe` and allowed as a read-only single file in the same bwrap view. Real socket/DNS syscalls run inside the unshared network namespace; C1/C2 still fail and C3 positive control still succeeds. |
| `tools/check_kernel_library.sh` | 80 | Transcript vs `kernel-lemmas.json` section comparison | `script_support kernel-compare --json --log --section --ok-marker` (same OK/DRIFT lines, exit 0/1) |
| `tools/check_kernel_library.sh` | 146 | Re-derive `madd` library and compare recorded facts | `script_support kernel-generation-check --root ROOT` (exact recorded output `roots=26 selected=44 core=30 prelude=14 bytes=34999 sha256=a4441ade...`, exit 0) |
| `tools/provenance_figures.sh` | 13 | Provenance figure renderer | `script_support provenance-figures --json PATH [--task TASK]` via `tools/run_native.sh` |
| `tools/provenance_profiles.sh` | 21 | Generate/check `inference_profiles` block | `script_support provenance-profiles --audit PATH --measurements PATH --mode MODE` via `tools/run_native.sh`; `--check` against committed `.bench/xcii28/measurements.json` reports `OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)` |
| `tools/residual_capture.sh` | 77 | External `.bench/s2n-bignum-bench/retrieve-problem.py retrieve` | Native `script_support problem-query --problems "$BENCH/problems.json" --task "$task" --out "$wd/$task/query.txt"`; the directory is created first. This reads only the query metadata and writes `query.txt`; it does not materialize `setup.ml` and never opens an upstream proof path. |
| `tools/residual_capture.sh` | 88 | Retrospective prefix extraction from the upstream proof text | `script_support residual-prefix --proof --theorem --out` (same target-line count 3, unexpected-needs 4, multi-line modulus 5 diagnostics and kept-line bytes) |
| `tools/run_traces.sh` | 314 | External `.bench/hol-light/TacticTrace/remove-linenum-dirs.py` | `script_support remove-linenum-dirs --input --output` |
| `tools/sealed_jail_selftest.sh` | 48 | Sealed manifest target decode (arm/x86 paths) | `script_support sealed-jail-manifest-info --manifest PATH` |
| `tools/sealed_jail_selftest.sh` | 170 | Guard/population manifest decode (`freeze_tag`, arm target paths) | `script_support sealed-jail-guard-info --guard-manifest --population-manifest` |
| `tools/sealed_jail_selftest.sh` | 223 | Local attestation fallback when `guard --attest` refuses a dirty tree | `script_support sealed-jail-attest --repo --guard-manifest --population-manifest --freeze-tag --out`; output verified by `target/release/guard --verify-attestation` (`ATTESTATION_VERIFIED`, rc=0) |

The full bounded `tools/sealed_jail_selftest.sh` run passed under `tools/cap.sh`
(`SELFTEST_RESULT denied=all object=readable sealed_guard=list+unlisted+manifest+emitter rc=0`,
log `sealed_jail_selftest.txt`). `tools/barrier_selfcheck.sh` passed all
controls including C1/C2 real isolation and C3 positive control
(`barrier_selfcheck.txt`).
