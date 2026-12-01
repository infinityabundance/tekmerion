# XCII.2 — dual-carry (ADCX/ADOX) fix: four x86 non-alt triples → 70/898

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Defect:** the four x86 **non-alt** tripling routines use the independent
  `ADCX` (CF) and `ADOX` (OF) carry chains. The single-pass
  `X86_ACCSTEPS_TAC → BRIDGE_TRIPLE_REF_TAC` slice failed with
  `CSAT: cadical did not report UNSAT, exit 10` (SAT) because the **ADOX steps
  were never accumulated** — `derive::x86_semantics` registered `adcx` but had no
  `adox`, so each ADOX step fell through to `NO_SEMANTICS` (`form = None`) and was
  skipped by the accumulate algorithm. The OF-chain facts were missing, the output
  value was under-constrained, and the SAT slice was not entailed.

## Fix (reusable, one semantics-table entry)

`src/tools/derive.rs`, `x86_semantics`:

```
m.insert("adcx", always_link(writes_carry(reads_carry(acc2))));
m.insert("adox", always_link(writes_carry(reads_flags(acc2))));   // new
```

`ADOX` reads/writes OF (not CF), so it is modelled as a flag reader that is
**always accumulated** — the single-flag accumulator model must not silently drop
the second carry chain. On the p256 non-alt triple the derived accumulate list grew
from `[4,8,12,16,19,21,24,25,26,27,30,31,36,37,39,41,43]` to
`[4,5,8,9,12,13,16,17,19,20,21,24,25,26,27,30,31,36,37,39,41,43]` (the ADOX
steps 5,9,13,17,20 are now included). Existing answers are byte-identical
(`arm_answers_are_byte_identical`, `x86_answers_are_byte_identical` pass;
`tools_derive` 26/26) — only ADCX/ADOX routines change.

## Official verdicts (unmodified s2n-bench Pass@1 pipeline, 120 s budget, num_cores=1)

| Task | Verdict | PROFILE | eval |
|---|---|---:|---|
| x86.bignum_triple_p256 | **OK** | 75.2 s | `eval-20261201_210359` |
| x86.bignum_triple_p384 | **OK** | 86.9 s | `eval-20261201_210638` |
| x86.bignum_triple_p256k1 | **OK** | 72.7 s | `eval-20261201_210638` |
| x86.bignum_triple_sm2 | **OK** | 47.5 s | `eval-20261201_210638` |

The last two were held-out `FAIL`s in the earlier `xcii2-official-eval-heldout` run
(`CSAT exit 10`); with the ADOX chain captured they now pass. p256/p384 were
`FAIL` in `xcii2-official-eval-triple`; now `OK`. The earlier FAIL rows are kept in
those CSV receipts and are **superseded by the OK rows here** (the ledger test
enforces that a FAIL is either superseded-by-OK or `official_failure`, never
silently `unsupported`).

## Effect

Coverage 66 → **70/898**. **Tripling 12/15** (remaining 3: ARM/x86 p521 + x86
p521_alt — the sparse Mersenne case), **halving 10/10**, `official_failure 0`.

## Why it matters beyond two tasks

This is the reusable **dual-carry representation** the review prioritised: any
x86 ADCX/ADOX routine (multiplication, squaring, Montgomery reduction — the 162-task
block) now has both chains accumulated instead of only CF. The same one-entry fix
applies to those families when their emit routes land.
