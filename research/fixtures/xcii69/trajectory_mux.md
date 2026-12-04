# Residual closed-loop trajectory

- task: `arm.bignum_mux.BIGNUM_MUX_CORRECT`
- arch: `arm`
- invariant conjuncts: dest, counter, flag, high, low_else, low_then, frame_y, frame_x
- max iterations: 8

## Attempts

### Attempt 1

- enabled: `dest,counter,flag`
- outcome: `Failed`
- typed residual: `specification inconsistency=read (memory :> bytes (z,8 * k)) s1 = (if b = 0 then n else m) missing_precondition=(highdigits m 0 = 0) obligation=merge@0 deps=[("highdigits", "Unaccounted")] provenance=[] evidence=InterpretationEvidence { source: KernelGoalStack, detail: "selector-conditioned memory merge at the exit" }`
- refinement: enable conjunct 3 ("bignum_from_memory(word_add z (word(8 * dv)),k - dv) t = highdigits (if b = 0 then n else m) dv")

Residual (verbatim):

```
1 subgoal (1 total)

  0 [`b < 2 EXP 64`]
  1 [`val (word b) = b`]
  2 [`k < 2 EXP 64`]
  3 [`val (word k) = k`]
  4 [`nonoverlapping_modulo (2 EXP 64) (pc,36) (val z,8 * k)`]
  5 [`x = z \/ nonoverlapping_modulo (2 EXP 64) (val x,8 * k) (val z,8 * k)`]
  6 [`y = z \/ nonoverlapping_modulo (2 EXP 64) (val y,8 * k) (val z,8 * k)`]
  7 [`m < 2 EXP (64 * k)`]
  8 [`n < 2 EXP (64 * k)`]
  9 [`~(k = 0)`]
 10 [`36 + 8 * k <= 2 EXP 64`]
 11 [`aligned_bytes_loaded s1 (word pc) bignum_mux_mc`]
 12 [`read ZF s1 <=> b = 0`]
 13 [`read X1 s1 = word 0`]
 14 [`read X2 s1 = z`]
 15 [`(MAYCHANGE [PC] ,, MAYCHANGE [events]) s0 s1`]
 16 [`read PC s1 = word (pc + 32)`]

`read (memory :> bytes (z,8 * k)) s1 = (if b = 0 then n else m)`
```

### Attempt 2

- enabled: `dest,counter,flag,high`
- outcome: `Failed`
- typed residual: `control-flow uncovered=[] expression=exit postcondition obligation=exit deps=[] provenance=[] evidence=InterpretationEvidence { source: KernelGoalStack, detail: "exit postcondition" }`
- refinement: enable conjunct 4 ("bignum_from_memory(y,dv) t = lowdigits n dv")

Residual (verbatim):

```
1 subgoal (1 total)

`forall b k x y z m n pc.
     nonoverlapping (word pc,36) (z,8 * val k) /\
     (x = z \/ nonoverlapping (x,8 * val k) (z,8 * val k)) /\
     (y = z \/ nonoverlapping (y,8 * val k) (z,8 * val k))
     ==> ensures arm
         (\s.
              aligned_bytes_loaded s (word pc) bignum_mux_mc /\
              read PC s = word pc /\
              C_ARGUMENTS [b; k; z; x; y] s /\
              bignum_from_memory (x,val k) s = m /\
              bignum_from_memory (y,val k) s = n)
         (\s.
              read PC s = word (pc + 32) /\
              bignum_from_memory (z,val k) s =
              (if ~(b = word 0) then m else n))
         (MAYCHANGE [PC; X0; X1; X5] ,,
          MAYCHANGE SOME_FLAGS ,,
          MAYCHANGE [events] ,,
          MAYCHANGE [memory :> bignum (z,val k)])`
```

### Attempt 3

- enabled: `dest,counter,flag,high,low_else`
- outcome: `Failed`
- typed residual: `control-flow uncovered=[] expression=exit postcondition obligation=exit deps=[] provenance=[] evidence=InterpretationEvidence { source: KernelGoalStack, detail: "exit postcondition" }`
- refinement: enable conjunct 5 ("bignum_from_memory(x,dv) t = lowdigits m dv")

Residual (verbatim):

```
1 subgoal (1 total)

`forall b k x y z m n pc.
     nonoverlapping (word pc,36) (z,8 * val k) /\
     (x = z \/ nonoverlapping (x,8 * val k) (z,8 * val k)) /\
     (y = z \/ nonoverlapping (y,8 * val k) (z,8 * val k))
     ==> ensures arm
         (\s.
              aligned_bytes_loaded s (word pc) bignum_mux_mc /\
              read PC s = word pc /\
              C_ARGUMENTS [b; k; z; x; y] s /\
              bignum_from_memory (x,val k) s = m /\
              bignum_from_memory (y,val k) s = n)
         (\s.
              read PC s = word (pc + 32) /\
              bignum_from_memory (z,val k) s =
              (if ~(b = word 0) then m else n))
         (MAYCHANGE [PC; X0; X1; X5] ,,
          MAYCHANGE SOME_FLAGS ,,
          MAYCHANGE [events] ,,
          MAYCHANGE [memory :> bignum (z,val k)])`
```

### Attempt 4

- enabled: `dest,counter,flag,high,low_else,low_then`
- outcome: `Failed`
- typed residual: `control-flow uncovered=[] expression=exit postcondition obligation=exit deps=[] provenance=[] evidence=InterpretationEvidence { source: KernelGoalStack, detail: "exit postcondition" }`
- refinement: enable conjunct 6 ("read X4 t = y")

Residual (verbatim):

```
1 subgoal (1 total)

`forall b k x y z m n pc.
     nonoverlapping (word pc,36) (z,8 * val k) /\
     (x = z \/ nonoverlapping (x,8 * val k) (z,8 * val k)) /\
     (y = z \/ nonoverlapping (y,8 * val k) (z,8 * val k))
     ==> ensures arm
         (\s.
              aligned_bytes_loaded s (word pc) bignum_mux_mc /\
              read PC s = word pc /\
              C_ARGUMENTS [b; k; z; x; y] s /\
              bignum_from_memory (x,val k) s = m /\
              bignum_from_memory (y,val k) s = n)
         (\s.
              read PC s = word (pc + 32) /\
              bignum_from_memory (z,val k) s =
              (if ~(b = word 0) then m else n))
         (MAYCHANGE [PC; X0; X1; X5] ,,
          MAYCHANGE SOME_FLAGS ,,
          MAYCHANGE [events] ,,
          MAYCHANGE [memory :> bignum (z,val k)])`
```

### Attempt 5

- enabled: `dest,counter,flag,high,low_else,low_then,frame_y`
- outcome: `Failed`
- typed residual: `control-flow uncovered=[] expression=exit postcondition obligation=exit deps=[] provenance=[] evidence=InterpretationEvidence { source: KernelGoalStack, detail: "exit postcondition" }`
- refinement: enable conjunct 7 ("read X3 t = x")

Residual (verbatim):

```
1 subgoal (1 total)

`forall b k x y z m n pc.
     nonoverlapping (word pc,36) (z,8 * val k) /\
     (x = z \/ nonoverlapping (x,8 * val k) (z,8 * val k)) /\
     (y = z \/ nonoverlapping (y,8 * val k) (z,8 * val k))
     ==> ensures arm
         (\s.
              aligned_bytes_loaded s (word pc) bignum_mux_mc /\
              read PC s = word pc /\
              C_ARGUMENTS [b; k; z; x; y] s /\
              bignum_from_memory (x,val k) s = m /\
              bignum_from_memory (y,val k) s = n)
         (\s.
              read PC s = word (pc + 32) /\
              bignum_from_memory (z,val k) s =
              (if ~(b = word 0) then m else n))
         (MAYCHANGE [PC; X0; X1; X5] ,,
          MAYCHANGE SOME_FLAGS ,,
          MAYCHANGE [events] ,,
          MAYCHANGE [memory :> bignum (z,val k)])`
```

### Attempt 6

- enabled: `dest,counter,flag,high,low_else,low_then,frame_y,frame_x`
- outcome: `Closed`

Final: candidate `dest,counter,flag,high,low_else,low_then,frame_y,frame_x`, closed=true, residual_driven=true

## Trajectory channels

| t | r_t | d_t | s_t |
|---:|---:|---:|---:|
| 1 | 5 | - | - |
| 2 | 4 | -1 | - |
| 3 | 3 | -1 | 0 |
| 4 | 2 | -1 | 0 |
| 5 | 1 | -1 | 0 |
| 6 | 0 | -1 | 0 |

Shuffled-residual control: aligned trajectory has 5 descending drift(s), shuffled has 4; alignment carries information

## Trust (budget only)

- mechanism `conjunct-selection`: observations=5, forecast_total=5, observed_total=5, budget=8
- trust cannot authorise acceptance: the kernel verdict is `Prover::attempt` alone.
