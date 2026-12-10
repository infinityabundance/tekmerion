# xcii409 — whole-check verdict semantics and holdout re-declaration (T11.68.1b, T11.68.5)

- **Date:** 2026-12-10
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, base HEAD `a45c963827637d5052fd963669670c43f4769c4b`
- **Files changed:** `tools/go_addmulvvw_concrete_gate.ml`,
  `research/specs/go-holdouts-declaration-r2.md` (new) and its `.ots`,
  `TODO.md` (T11.68.1b, T11.68.5).
- **Files not touched:** the three statement files, `src/**`,
  `research/sealed/**`, `research/axis-a/**`, `research/CLAIMS.md`,
  `tools/montredc_check.ml`, any target `proofs/<base>.ml`, `.bench/goasm-*/`.

## 1. T11.68.1b — the whole-check verdict now follows the statement

Before, `report_whole` computed a boolean `ok` (`saw_refute_at_2_64` for a bare
conjunction, `saw_satisfy && not saw_refute` for an implication) and printed
`WHOLE_VERDICT … = OK/DEFECT`. For r2 that was `OK`, exit 0, with six
`concrete_refutes` rows in the table: the verdict described the detector firing,
not the statement's status.

Now `report_whole` returns `(verdict, exit_code)` and prints
`WHOLE_VERDICT <path> = <VERDICT> (exit <n>)`, with this precedence (the brief's):

| condition | verdict | exit |
|---|---|---|
| any instance `concrete_refutes` | `REFUTED` | 1 |
| else ≥1 `witness_satisfies` | `WITNESSED` | 0 |
| else all evaluable instances `vacuous_contract`, or a kernel-backed vacuity argument exists | `VACUOUS` | 1 |
| else no instance evaluable (all `unsupported`) | `UNSUPPORTED` | 2 |
| else (evaluable but only `witness_failed_unresolved`/inadmissible) | `UNRESOLVED` | 2 |

An instance is *evaluable* unless it is `unsupported`; an `input_inadmissible`
instance is evaluable and merely outside the contract's domain. The kernel-backed
vacuity condition is taken from `detect_vacuous`, whose justification string begins
`kernel: ARITH_RULE proved …` when `ARITH_RULE` closed the universal, and
`argument: …` otherwise; only the former sets the flag. `UNRESOLVED` is a
fail-closed fallback for a table the four brief cases do not cover: it is not a
witness and is never reported as one.

The per-instance table is unchanged. `WHOLE_TABLE`, `WHOLE`, `WHOLE_ALIAS` and
`WHOLE_FORM` lines are unchanged. `--whole-check` prints
`=== WHOLE-CHECK <path> = <VERDICT> (exit <n>) ===` and exits with that code.
`--freeze-check` now threads the verdict explicitly: it PASSes only when
`report_real` accepts **and** the whole verdict is `WITNESSED`, and its summary
line names the verdict:
`=== FREEZE-CHECK <path> = PASS|FAIL (whole=<VERDICT>) ===`.
`--selftest` treats the falsifier control as satisfied when the old statement's
whole verdict is a refusal (`REFUTED` or `VACUOUS`) and the new statement's is
`WITNESSED`; its headline line `=== SELFTEST old=… new=… falsifier=… … ===` and
its `CONCRETE_GATE_OK`/`CONCRETE_GATE_FAILED` exit are unchanged in meaning.

### 1.1 r2 — `REFUTED`, exit 1

Command (through `tools/cap.sh` with the runner's `12G` cap):

```
tools/run_go_addmulvvw_concrete_gate.sh --whole-check research/specs/go-addmulvvw-statement-r2.txt
```

Verbatim decisive lines:

```
WHOLE_FORM /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r2.txt = conj (bare universal conjunction)
WHOLE /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r2.txt V0_falsifier pc=2^64 => concrete_refutes :: premise (asserted conjunct): pc < 2 EXP 64
WHOLE_TABLE /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r2.txt witness_satisfies=18 concrete_refutes=6 input_inadmissible=0 vacuous_contract=0 witness_failed_unresolved=0 unsupported=0
WHOLE_VERDICT /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r2.txt = REFUTED (exit 1)
=== WHOLE-CHECK /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r2.txt = REFUTED (exit 1) ===
```

(`V0_falsifier` is quoted as the example; the same `pc=2^64` refutation occurs for
all six vectors, matching `concrete_refutes=6`.) Runner exit: `RUNNER_RC=1`;
`cap.sh` line: `cap.sh: group=420067 rc=1 sampled_group_peak_rss_kb=68780
max_process_vmhwm_kb=68780`.

### 1.2 r3 — `WITNESSED`, exit 0

```
tools/run_go_addmulvvw_concrete_gate.sh --whole-check research/specs/go-addmulvvw-statement-r3.txt
```

Verbatim decisive lines:

```
WHOLE_TABLE /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r3.txt witness_satisfies=18 concrete_refutes=0 input_inadmissible=6 vacuous_contract=0 witness_failed_unresolved=0 unsupported=0
WHOLE_VERDICT /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r3.txt = WITNESSED (exit 0)
=== WHOLE-CHECK /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r3.txt = WITNESSED (exit 0) ===
```

The six `input_inadmissible` rows are the `pc=2^64` instances, e.g.
`WHOLE … V5_beyond16 pc=2^64 => input_inadmissible :: premise: pc < 2 EXP 64`.
Runner exit: `RUNNER_RC=0`; `cap.sh` line: `cap.sh: group=420351 rc=0
sampled_group_peak_rss_kb=68696 max_process_vmhwm_kb=68696`.

### 1.3 Selftest unchanged — old REJECT, new ACCEPT

```
tools/run_go_addmulvvw_concrete_gate.sh
```

Verbatim decisive lines:

```
WHOLE_VERDICT /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r3.txt = WITNESSED (exit 0)
=== SELFTEST old=REJECT new=ACCEPT falsifier=V0_falsifier whole_old=REFUTED whole_new=WITNESSED ===
=== CONCRETE_GATE_OK ===
```

Runner exit: `SELFTEST_RC=0`.

### 1.4 Freeze-check unchanged — r3 PASS

```
tools/run_go_addmulvvw_concrete_gate.sh --freeze-check research/specs/go-addmulvvw-statement-r3.txt
```

```
WHOLE_VERDICT /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r3.txt = WITNESSED (exit 0)
=== FREEZE-CHECK /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r3.txt = PASS (whole=WITNESSED) ===
```

Runner exit: `FREEZE_RC=0`. The freeze hook
(`tools/go_addmulvvw_freeze_gate.py`) is unchanged in behaviour: it runs
`--freeze-check` and exits 0 iff that exits 0.

### 1.5 Statement digests unchanged (before and after)

```
bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  research/specs/go-addmulvvw-statement-r2.txt
32ba37264840e9664f0511c6c0a3276ea029ce0a1faad877ba05fbdc26435262  research/specs/go-addmulvvw-statement-r3.txt
```

The runner prints these `sha256sum` values before each run; the same two values
were computed before the work and after the last gate run.

## 2. T11.68.5 — the holdout declaration and the statement it names

### 2.1 Check: the earlier declaration does not pin a digest

`research/specs/go-holdouts-declaration.md` (2026-12-09T07:08Z, sha256
`11d4a31ff4f3e0c7d487dbde4bf2b0110f3d8308ce8daf3d7547fe7fbd435392`) names r2 by
path in two places and nowhere records a statement digest:

```
11:The amd64 `addMulVVW1024` target is **development-exposed**: its r2 specification
34:- **What exposure means here:** the r2 specification
35:  `research/specs/go-addmulvvw-statement-r2.txt` was written by studying the
```

`grep -rn "bd9cb0b7\|32ba3726"` over `research/specs/go-holdouts-declaration.md`
and the three statement files returned no statement digest in the declaration;
the only SHA-256 values in it are the two holdout **body** hashes. So: **the
declaration does not pin r2's digest** — this is the brief's "does not pin" case.

`ots info` on the old proof reports `File sha256 hash:
11d4a31ff4f3e0c7d487dbde4bf2b0110f3d8308ce8daf3d7547fe7fbd435392`, matching the
current file, and four `PendingAttestation` calendar entries (catallaxy, alice,
bob, finney) with **no** Bitcoin block attestation: calendar-only.

### 2.2 Re-declaration against r3

Because the path it names is now known false, the declaration of record is
re-anchored rather than merely noted. `research/specs/go-holdouts-declaration-r2.md`
(2026-12-10T00:40Z) records the check above, names r3
`32ba37264840e9664f0511c6c0a3276ea029ce0a1faad877ba05fbdc26435262` as the
statement of record, states that the earlier declaration referenced
`go-addmulvvw-statement-r2.txt` (`bd9cb0b7…`), which was superseded because it was
false as written (six `concrete_refutes` at `pc = 2^64`), and carries the holdout
targets and their hashes forward unchanged. The original `.md` and its `.ots` are
not modified.

### 2.3 New timestamp

```
.bench/ots-venv/bin/ots stamp research/specs/go-holdouts-declaration-r2.md
```

```
Submitting to remote calendar https://a.pool.opentimestamps.org
Submitting to remote calendar https://b.pool.opentimestamps.org
Submitting to remote calendar https://a.pool.eternitywall.com
Submitting to remote calendar https://ots.btc.catallaxy.com
```

`STAMP_RC=0`. `ots info` on the new proof:

```
File sha256 hash: b9bb7ec117f69aa3a96b252767bab54f30695edae25b4a2b5580a3f1f2f0138c
```

matching `sha256sum research/specs/go-holdouts-declaration-r2.md`
(`b9bb7ec117f69aa3a96b252767bab54f30695edae25b4a2b5580a3f1f2f0138c`), with four
`PendingAttestation` entries (bob, alice, catallaxy, finney) and **no**
`BitcoinBlockHeaderAttestation`. **Attestation level: calendar-only**, exactly as
the r2 proof; `ots upgrade` against a Bitcoin-verifying node was not run and no
Bitcoin attestation is claimed.

## 3. Limits

- The gate compiles the ML replay against the stamped HOL Light
  (`.bench/hol-light-stamp3`) under `tools/cap.sh 12G`; each run's `cap.sh` line
  is above. One process at a time; no two builds ran together.
- `free -g` before the runs: 58 GB available (125 GB total), above 3× the 12 G cap.
- No held-out body was read, disassembled, or analysed for this work. The holdout
  hashes in the re-declaration are copied from the earlier declaration.
- The `VACUOUS` and `UNSUPPORTED` branches were not exercised by r2/r3 (neither
  table reaches them); their behaviour is defined in the gate and documented in
  §1, but this receipt records no command output for them.
