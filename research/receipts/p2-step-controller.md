# Receipt — P2: a minimal HOL Light step-level proof controller

- **Date:** 2026-11-30
- **Files:** `tools/step_controller.ml` (controller), `tests/step_controller_driver.ml` (demo
  provider), `tests/step_controller_selftest.sh` (harness).
- **Engine:** pinned `.bench/hol-light-stamp2` (`hol.sh` → `ocaml-hol -init hol.ml`), cap 12 G.

## What it is

`step_controller provider goal` owns the goalstack. It sets `goal`, then repeatedly:

1. reads the current subgoal list from the pinned image's subgoal package (`p ()`);
2. asks the **provider** for `(name, tactic)` for the head goal — this is the creative part;
3. applies it with `e`, times it, and emits one JSON line with `step`, `tactic`,
   `goals_before`, `goals_after`, `hyps`, `concl_bytes`, `elapsed_cpu_s`;
4. stops when the subgoal list is empty and returns `top_thm ()`.

It does not catch exceptions: a failing tactic aborts, so the controller cannot silently skip a
step. It is a driver for already-chosen tactics, not a search, and it is the skeleton D1's
step-level arm needs (the model supplies the provider; the controller owns the stack).

The pinned image's state is `(meta, goal list, justification)` with
`goal = (string * thm) list * term`, so the controller uses `p ()`, `fst`/`snd` and `e`; the
stock `goals ()` and `concl : thm -> term` do not apply to this build.

## Measured run

```
$ tools/cap.sh --timeout 900 12G -- tests/step_controller_selftest.sh
OK: step_controller_selftest (steps=6)
cap.sh: group=2697587 rc=0 sampled_group_peak_rss_kb=115476 max_process_vmhwm_kb=103692
```

Raw per-step channel for the two demo goals (`!x y. x + y = y + x` and
`(1 + 1 = 2) /\\ (2 + 2 = 4)`):

```
STEP_JSON {"step":1,"tactic":"GEN_TAC","goals_before":1,"goals_after":1,"hyps":0,"concl_bytes":25,"elapsed_cpu_s":0.000041}
STEP_JSON {"step":2,"tactic":"GEN_TAC","goals_before":1,"goals_after":1,"hyps":0,"concl_bytes":23,"elapsed_cpu_s":0.000031}
STEP_JSON {"step":3,"tactic":"ARITH_TAC","goals_before":1,"goals_after":0,"hyps":0,"concl_bytes":13,"elapsed_cpu_s":0.001519}
STEP_JSON {"step":1,"tactic":"CONJ_TAC","goals_before":1,"goals_after":2,"hyps":0,"concl_bytes":22,"elapsed_cpu_s":0.000012}
STEP_JSON {"step":2,"tactic":"ARITH_TAC","goals_before":2,"goals_after":1,"hyps":0,"concl_bytes":9,"elapsed_cpu_s":0.000091}
STEP_JSON {"step":3,"tactic":"ARITH_TAC","goals_before":1,"goals_after":0,"hyps":0,"concl_bytes":9,"elapsed_cpu_s":0.000088}
STEP_CONTROLLER_OK
```

Both results are kernel-checked theorems whose conclusions are `aconv` to the requested goals;
the driver prints `STEP_CONTROLLER_OK` only after both checks. Step numbers restart per proof
because each `step_controller` call is one proof.

## Scope

- The provider here is structural (`GEN_TAC`, `CONJ_TAC`, `DISCH_TAC`, else `ARITH_TAC`). It shows
  the controller drives a real multi-step proof; it is **not** a model arm. D1's creative provider
  remains blocked on F4.
- `tests/step_controller_selftest.sh` skips cleanly when `.bench/hol-light-stamp2/hol.sh` is
  absent, so CI without the pinned tree passes rather than silently comparing nothing.
