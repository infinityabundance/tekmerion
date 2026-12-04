# Residual closed-loop trajectory

- task: `arm.bignum_iszero.BIGNUM_ISZERO_CORRECT`
- arch: `arm`
- invariant conjuncts: memory, frame, counter, highdigits
- max iterations: 4

## Attempts

### Attempt 1

- enabled: `memory,counter`
- outcome: `Failed`
- typed residual: `algebraic difference=((x = 0) <=> (value = 0)) relations=1 obligations=captured@0 deps=[("highdigits x", "Unaccounted"), ("value", "Boundary"), ("x", "Frame")] provenance=[(None, Some("X1"), Some(0)), (None, Some("X3"), Some(0))] evidence=InterpretationEvidence { source: KernelGoalStack, detail: "conditional exit equality; hypotheses 13" }`
- refinement: enable conjunct 3 ("read X3 s = word 0 <=> highdigits x j = 0")

Residual (verbatim):

```
1 subgoal (1 total)

  0 [`k < 2 EXP 64`]
  1 [`val (word k) = k`]
  2 [`x < 2 EXP (64 * k)`]
  3 [`~(k = 0)`]
  4 [`aligned_bytes_loaded s3 (word pc) bignum_iszero_mc`]
  5 [`read NF s3 <=> ival (word_sub dv (word 0)) < &0`]
  6 [`read ZF s3 <=> val (word_sub dv (word 0)) = 0`]
  7 [`read CF s3 <=> 0 <= val dv`]
  8 [`read VF s3 <=> ~(ival dv - &0 = ival (word_sub dv (word 0)))`]
  9 [`read X3 s3 = dv`]
 10 [`read (memory :> bytes (a,8 * 0)) s3 = lowdigits x 0`]
 11 [`(MAYCHANGE [PC] ,,
       MAYCHANGE [events] ,,
       MAYCHANGE [NF] ,,
       MAYCHANGE [ZF] ,,
       MAYCHANGE [CF] ,,
       MAYCHANGE [VF] ,,
       MAYCHANGE [X0])
      s0
      s3`]
 12 [`read X0 s3 =
      (if ~(val (word_sub dv (word 0)) = 0) then word 0 else word 1)`]
 13 [`read PC s3 = word (pc + 32)`]

`(if dv = word 0 then word 1 else word 0) =
 (if x = 0 then word 1 else word 0)`
```

### Attempt 2

- enabled: `memory,counter,highdigits`
- outcome: `Failed`
- typed residual: `inductive invariant=(highdigits x 1 = bigdigit x 0) transition=(highdigits x 1 = bigdigit x 0) obligation=body@1 deps=[("highdigits", "Boundary"), ("read X1", "Unaccounted")] provenance=[(None, Some("X1"), Some(1)), (None, Some("X3"), Some(1))] evidence=InterpretationEvidence { source: KernelGoalStack, detail: "successor-weight body goal" }`
- refinement: enable conjunct 1 ("read X1 s = a")

Residual (verbatim):

```
1 subgoal (1 total)

  0 [`k < 2 EXP 64`]
  1 [`val (word k) = k`]
  2 [`x < 2 EXP (64 * k)`]
  3 [`~(k = 0)`]
  4 [`j < k`]
  5 [`~(j = k)`]
  6 [`0 < k`]
  7 [`val (word j) = j`]
  8 [`word_sub (word (j + 1)) (word 1) = word j`]
  9 [`dv = word 0 <=> highdigits x (j + 1) = 0`]
 10 [`aligned_bytes_loaded s3 (word pc) bignum_iszero_mc`]
 11 [`read (memory :> bytes (a,8 * j)) s3 = lowdigits x j`]
 12 [`read (memory :> bytes64 (word_add a (word (8 * j)))) s3 =
      word (bigdigit x j)`]
 13 [`read X0 s3 = word j`]
 14 [`(MAYCHANGE [PC] ,,
       MAYCHANGE [X0] ,,
       MAYCHANGE [X2] ,,
       MAYCHANGE [events] ,,
       MAYCHANGE [X3])
      s0
      s3`]
 15 [`read PC s3 = word (pc + 20)`]

`val (read X3 s3) = 0 <=> bigdigit x j = 0 /\ highdigits x (j + 1) = 0`
```

### Attempt 3

- enabled: `memory,frame,counter,highdigits`
- outcome: `Closed`

Final: candidate `memory,frame,counter,highdigits`, closed=true, residual_driven=true

## Trajectory channels

| t | r_t | d_t | s_t |
|---:|---:|---:|---:|
| 1 | 2 | - | - |
| 2 | 1 | -1 | - |
| 3 | 0 | -1 | 0 |

Shuffled-residual control: aligned trajectory has 2 descending drift(s), shuffled has 1; alignment carries information

## Trust (budget only)

- mechanism `conjunct-selection`: observations=2, forecast_total=2, observed_total=2, budget=8
- trust cannot authorise acceptance: the kernel verdict is `Prover::attempt` alone.
