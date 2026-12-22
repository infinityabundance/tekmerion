# XCII.710 — constant-time beyond straight-line (T11.113.2)

This directory holds development records for the review asks: loop + secret
selection support, an explicit named fixed-latency assumption/defeater, an
upstream event-trace baseline count, and an automatic two-run event-trace
theorem generator prototype.

## Files

- `experiment_xcii710_upstream_baseline` (native; Python prototype
  `upstream_baseline.py` retired in `research/rust-port-deletions.json`) /
  `upstream-baseline.json` — reproducible counts over public `problems.json`
  query/category/metadata fields only (no proof file is opened). See the
  receipt `research/receipts/xcii710-constant-time-loop-select.md` for the
  method and the caveat that public query metadata does not expose routine
  two-run CT theorems.
- `experiment_xcii710_gen_event_trace` (native; Python prototype
  `gen_event_trace.py` retired in `research/rust-port-deletions.json`) —
  deterministic generator: from a JSON instance
  description it emits an OCaml/HOL Light file that proves the `ensures` safety
  specification (with `f_events` / `read events`) and derives a generic two-run
  event-trace theorem from that safety theorem with the `prove_run` helper.
- `instance_loop_select.json` — new private loop+select dev-corpus instance
  (`research/dev-corpus/ct-loop/bignum_loop_select_dev_n4.o`).
- `instance_demont_n4.json` — the existing XCII.697 straight-line instance,
  regenerated to cross-check the generator's verdict/hyps/stamp against
  `research/experiments/xcii697/ct_n4.ml`.
- `loop_select_ct.ml` — deterministic generated ML for the loop+select instance.
- `run_event_trace.sh` — generates, compiles and runs one instance under
  `tools/cap.sh --timeout 900 6G` (one process at a time).

## Reproduce

```sh
target/debug/experiment_xcii710_upstream_baseline --check
target/debug/experiment_xcii710_gen_event_trace \
  --instance research/experiments/xcii710/instance_loop_select.json \
  --out research/experiments/xcii710/loop_select_ct.ml --check
research/experiments/xcii710/run_event_trace.sh \
  research/experiments/xcii710/instance_loop_select.json \
  /mnt/1tb_kingston/Tekmerion/.bench/xcii710/run_loop_select
research/experiments/xcii710/run_event_trace.sh \
  research/experiments/xcii710/instance_demont_n4.json \
  /mnt/1tb_kingston/Tekmerion/.bench/xcii710/run_demont_n4
```

## Limits

No coverage, benchmark admission, synthesis claim, or hardware constant-time
claim is made. The fixed-latency assumption for `mul`/`umulh` and selection
instructions is an explicit caller-supplied model assumption (defeater), not a
proved fact about the hardware. The generated theorem covers the event trace/PC
of the private development instance and of the existing XCII.697 instance; it
does not establish formal CT proofs for upstream routines that lack one.
