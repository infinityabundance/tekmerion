# XCII.697 — relational / constant-time development-corpus check (`bignum_demont_dev_n4`)

Tracked companion for T11.108.6. The typed obligation layer lives in
`src/tools/arith_derive/relational_ct.rs` with integration tests in
`tests/relational_ct.rs`. The HOL Light development-corpus instance is
`ct_n4.ml` (do not edit in place; keep the source deterministic).

## What it proves

`ct_n4.ml` defines `bignum_demont_dev_n4_mc` from the committed object
`research/dev-corpus/mont/bignum_demont_dev_n4.o` and proves:

- `full_spec` — the safety specification with explicit event trace and
  `memaccess_inbounds` (zero hypotheses, `stamp=[1; 2; 3]`);
- `CT_N4_TWO_RUN` — the two-run relational/constant-time statement: two runs
  with shared public `pc`, `z`, `x` and events `e`, independent inputs `a1`/`a2`,
  produce the same final event trace and PC, with in-bounds accesses and the
  same `MAYCHANGE` frame (`hyps=0`, `stamp=[1; 2; 3]`).

This is a development-corpus straight-line component (`bignum_demont_dev_n4`),
not a benchmark coverage row or independent synthesis result.

## Reproduce

Requires the existing stamped HOL Light image at `.bench/hol-light-stamp3` and
the approved prelude build `.bench/xcii34/gen/x25_prelude_arm.{cmx,cmi}` and
`x25_defs.{cmx,cmi}` (same environment as the other ARM development captures).
The script runs each step through `tools/cap.sh` with a 3G cap, one process at
a time:

```sh
research/experiments/xcii697/run_ct_n4.sh /mnt/1tb_kingston/Tekmerion/.bench/xcii697-orch/gen
```

Expected tail:

```text
CT_N4_SAFETY hyps=0 stamp=[1; 2; 3]
CT_N4_TWO_RUN hyps=0 stamp=[1; 2; 3]
CT_N4_SAFETY_OK
```

Digests:

- `ct_n4.ml`: `12f2d7c3080d7c87795b277f09de03a6f328f38678b730c62c877c6c204a8ceb`
- `src/tools/arith_derive/relational_ct.rs`: `229fd26c1e7a96b4c0df21ee23bce15cdde69f4d5c8ea01d3c7d97c3454c55aa`
- `tests/relational_ct.rs`: `0e40ad8a653bdb02f86e42957fd0df60f6a577980b01b064d69d7d48f5509bc9`
