# xcii501 — cmadd kernel: summed phase recurrences and terminal bridge

Task: T11.89.22 / T11.87.6 / T11.77.25 (P0). Advance the `cmadd` kernel proof by
kernel-checking the summation of each decoded phase recurrence over its bound and
the terminal stored-limb/accumulator bridge, then attempt the close with the
unmodified `PASS_CLOSE_TACTIC`.

**Result in one line:** the principal recurrence, the tail recurrence, the
combined two-phase fold over the full extent, and the terminal low/high-digit
bridge are all summed and kernel-checked (`hyps=0`, mask `[1;2;3]`). The emitter
is unchanged and **still REFUSES**; `PASS_CLOSE_TACTIC` was **not modified** and
was not reached. **No full `cmadd` answer, no verdict.**

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging` (not switched, not
committed, not pushed).

---

## 1. Reproduce first

### 1.0 Memory gate (required before any HOL run, ≥ 36 GiB available for 3×12G)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          39          73           0          13          85
Swap:            125          69          55
```

85 GiB available ≥ 36 GiB. Proceeded. (`free -g` before the run and `free -g`
after the run both reported ~85 GiB available.)

### 1.1 The refusal (verbatim, unchanged)

```
$ ./target/debug/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --query .bench/xcii449/cmadd.query --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --mode answer --out /tmp/cmadd.answer
ROUTE_REASON reason=deferred-op task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=down counter=RCX head=0x2d test=0x4e ret=0x7f
ROUTE_REASON reason=principal-loop principal=0 head=0x2d tail=0x4e test=0x4e counter=RCX direction=down carry=RDX:sub(["R11", "RBX", "RDX"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x2d tail=0x4e test=0x4e counter=RCX dir=down loads=2 base=Some(1)
ROUTE_REASON reason=phase-detail idx=1 head=0x6b tail=0x75 test=0x75 counter=RDI dir=down loads=0 base=Some(1)
ROUTE_REASON reason=multitail-exits form=madd stated=0x7e decoded=0x7f
ROUTE_REASON reason=x86-exit-epilogue exit=0x7e ret=0x7f len=0x1 steps=2
ROUTE_REASON reason=sequential-phase index=0 counter=RCX relation=2 EXP 64*rax@2 + 2 EXP 64^2*rdx@2 + 2 EXP 64^3*c2 + 2 EXP 64^2*c3 = 2 EXP 64*rax@0*r9@0 + 2 EXP 64*r11@0 + 2 EXP 64*qword ptr [rsi+r10*8] + 2 EXP 64*c0
ROUTE_REASON reason=sequential-phase index=1 counter=RDI relation=mem[rsi@0+r10@0*8]@1 + 2 EXP 64*c1 = mem[rsi@0+r10@0*8]@0 + r11@0 + c0
ROUTE_REASON reason=sequential-handoff from=0 to=1 bindings=[accumulator:r11->r11@0 (64 bits); carry:c3->c0 (64 bits); stored-limb:mem[rsi + r10*8]->mem[rsi + r10*8] (64 bits)]
ROUTE_REASON reason=sequential-assembly order=[0,1] handoffs=1
REFUSED at close: "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT" parses as variable-length madd (phases=2 direction=down counter=RCX head=0x2d test=0x4e ret=0x7f); the typed product channel is established (T11.21.6), but the composed mechanism still cannot express the whole routine: the principal body composes to `2 EXP 64*rax@2 + 2 EXP 64^2*rdx@2 + 2 EXP 64^3*c2 + 2 EXP 64^2*c3 = 2 EXP 64*rax@0*r9@0 + 2 EXP 64*r11@0 + 2 EXP 64*qword ptr [rsi+r10*8] + 2 EXP 64*c0`; the sequential phase (counter RDI) composes per iteration to `mem[rsi@0+r10@0*8]@1 + 2 EXP 64*c1 = mem[rsi@0+r10@0*8]@0 + r11@0 + c0`. the disjoint phases are ordered by the decoded control flow (`0 -> 1`), and every crossing quantity is checked and bound by name (`0 -> 1: accumulator r11 -> r11@0, carry c3 -> c0, stored-limb mem[rsi + r10*8] -> mem[rsi + r10*8]`); the sequential assembly path is therefore established and no longer requires the nested-loop gate. What remains is the kernel instantiation of each phase's recurrence over its own decoded bound and the terminal stored-limb/accumulator bridge, not the phase assembly itself. The 64x64->128 product is not the blocker. Target rows stay superseded (T11.7.1, T11.20.6).
exit status: 1
```

### 1.2 The decoded routine (from the object; `objdump -d`)

```
 0: endbr64 ; 4: push %rbx ; 5: cmp %rcx,%rdi ; 8: cmovb %rdi,%rcx ; c: sub %rcx,%rdi
 f: xor %r11,%r11 ; 12: test %rcx,%rcx ; 15: je 7f
17: mov %rdx,%r9 ; 1a: mov (%r8),%rax ; 1d: mul %r9 ; 20: add %rax,(%rsi) ; 23: mov %rdx,%r11
26: mov $1,%r10d ; 2c: dec %rcx ; 2f: je 54
31: Lloop: adc (%rsi,%r10,8),%r11 ; 35: sbb %rbx,%rbx ; 38: mov (%r8,%r10,8),%rax ; 3c: mul %r9
3f: sub %rbx,%rdx ; 42: add %r11,%rax ; 45: mov %rax,(%rsi,%r10,8) ; 49: mov %rdx,%r11
4c: inc %r10 ; 4f: dec %rcx ; 52: jne 31
54: hightail: adc $0,%r11
58: tail: test %rdi,%rdi ; 5b: je 7f ; 5d: add %r11,(%rsi,%r10,8) ; 61: mov $0,%r11d
67: inc %r10 ; 6a: dec %rdi ; 6d: je 7b
6f: tloop: adc %r11,(%rsi,%r10,8) ; 73: inc %r10 ; 76: dec %rdi ; 79: jne 6f
7b: highend: adc $0,%r11 ; 7f: mov %r11,%rax ; 82: pop %rbx ; 83: ret
```

With `p` = z-length (rdi), `n` = x-length (rcx), `c` = scalar (rdx/r9), the two
decoded loops share **one** carried recurrence:
- principal (counter RCX), `k = 0..n-1`: `z_k <- z_k + C_k + c*x_k`;
- tail (counter RDI), `k = n..p-1`: `z_k <- z_k + C_k` (i.e. `x_k = 0`).
Since `rcx + rdi = min(p,n) + max(0,p-n) = p`, the two phases partition the full
extent `[0,p)`; the tail is exactly the principal recurrence with `x_k = 0`.

---

## 2. Kernel script

New file: `tools/cmadd_principal_check.ml`. Self-contained — loads only the
standard `Library/words.ml` (for `nsum`, `DIGITSUM_*`, `DIVISION_SIMP`, `NUM_RING`)
and nothing from the project tree. Pattern follows `tools/muladd_check.ml`
(itself the constant-multiply-accumulate analogue of `ACC_FOLD_N`).

Reported theorems (`val ... : thm`, all `hyps=0`, `stamp=[1;2;3]`):

- `CMADD_DIVMOD` `|- !B x. x MOD B + B * (x DIV B) = x` — division identity (helper).
- `CMADD_STEP_ALG` — pure ring step for one carried limb (helper).
- `CMADD_FOLD_GENERAL`
  ```
  |- !B w s C C0 p.
       0 < B /\ C 0 = C0 /\
       (!k. k<p ==> C(k+1) = (w k + C k) DIV B) /\
       (!k. k<p ==> s k = (w k + C k) MOD B)
       ==> nsum {k|k<p} (\k. B EXP k * s k) + B EXP p * C p
           = nsum {k|k<p} (\k. B EXP k * w k) + C0
  ```
  The summed constant-multiply-accumulate recurrence over an arbitrary bound.
- `CMADD_PRINCIPAL` — the fold at the **principal** phase (`w k = z k + c*x k`),
  over the decoded bound `n`:
  ```
  |- !B c n z x s C C0.
       0 < B /\ C 0 = C0 /\
       (!k. k<n ==> C(k+1) = ((z k + c*x k) + C k) DIV B) /\
       (!k. k<n ==> s k = ((z k + c*x k) + C k) MOD B)
       ==> nsum {k|k<n} (\k. B EXP k * s k) + B EXP n * C n
           = nsum {k|k<n} (\k. B EXP k * (z k + c*x k)) + C0
  ```
- `CMADD_TAIL` — the fold at the **tail** phase (`w k = z k`, carry-only), bound `m`:
  ```
  |- !B m z s C C0.
       0 < B /\ C 0 = C0 /\
       (!k. k<m ==> C(k+1) = (z k + C k) DIV B) /\
       (!k. k<m ==> s k = (z k + C k) MOD B)
       ==> nsum {k|k<m} (\k. B EXP k * s k) + B EXP m * C m
           = nsum {k|k<m} (\k. B EXP k * z k) + C0
  ```
- `CMADD_MASKED_SUM` — the zero-extended product sum equals the n-limb product sum:
  ```
  |- !B x n p. n <= p
       ==> nsum {k|k<p} (\k. B EXP k * (if k<n then x k else 0))
           = nsum {k|k<n} (\k. B EXP k * x k)
  ```
- `CMADD_RHS_SPLIT` — the weighted `z + c*x` sum splits into stored sum + scalar·product sum.
- `CMADD_TOTAL_FOLD` — the two phases as **one** recurrence over the full extent `p`
  (principal `k<n`, tail `k>=n`), i.e. the terminal accumulator bridge in value form:
  ```
  |- !B c n p z x s C C0.
       0 < B /\ n <= p /\ C 0 = C0 /\
       (!k. k<p ==> C(k+1) = ((z k + c*(if k<n then x k else 0)) + C k) DIV B) /\
       (!k. k<p ==> s k = ((z k + c*(if k<n then x k else 0)) + C k) MOD B)
       ==> nsum {k|k<p} (\k. B EXP k * s k) + B EXP p * C p
           = (nsum {k|k<p} (\k. B EXP k * z k)
              + c * nsum {k|k<n} (\k. B EXP k * x k)) + C0
  ```
- `CMADD_TERMINAL` — the stored-limb/accumulator bridge with `B = 2 EXP 64`, zero
  initial carry: stored limbs are the low `p` digits, terminal carry is the high
  digits of `d + c*a` (`DIGITSUM_BOUND` + `DIVMOD_UNIQ`):
  ```
  |- !B c n p z x s C.
       B = 2 EXP 64 /\ n <= p /\ C 0 = 0 /\
       (!k. ... recurrence ...) /\ (!k. ... digit ...)
       ==> nsum {k|k<p} (\k. B EXP k * s k)
             = (nsum {k|k<p} (\k. B EXP k * z k)
                + c * nsum {k|k<n} (\k. B EXP k * x k)) MOD (B EXP p) /\
           C p = (nsum {k|k<p} (\k. B EXP k * z k)
                  + c * nsum {k|k<n} (\k. B EXP k * x k)) DIV (B EXP p)
  ```
  With `B EXP p = 2 EXP (64*p)`, this is exactly `lowdigits`/`highdigits`.

The theorem statements condition on the per-iteration recurrence and digit split
(the decoded facts the typed lift already establishes); the kernel content is the
**summation of the recurrence over the decoded bound** and the terminal division.

---

## 3. Kernel run (verbatim)

Every HOL run went through `tools/cap.sh` with the default 12G cap, one process at
a time. Command and decisive output:

```
$ tools/cap.sh --timeout 2400 12G -- sh -c \
    'cat tools/cmadd_principal_check.ml | .bench/hol-light-stamp3/hol.sh'
...
CMADD_DIVMOD hyps=0 stamp=[1; 2; 3]
CMADD_STEP_ALG hyps=0 stamp=[1; 2; 3]
CMADD_FOLD_GENERAL hyps=0 stamp=[1; 2; 3]
CMADD_PRINCIPAL hyps=0 stamp=[1; 2; 3]
CMADD_TAIL hyps=0 stamp=[1; 2; 3]
CMADD_MASKED_SUM hyps=0 stamp=[1; 2; 3]
CMADD_RHS_SPLIT hyps=0 stamp=[1; 2; 3]
CMADD_TOTAL_FOLD hyps=0 stamp=[1; 2; 3]
CMADD_TERMINAL hyps=0 stamp=[1; 2; 3]
===CMADD_KERNEL_OK===
cap.sh: group=4148202 rc=0 sampled_group_peak_rss_kb=247344 max_process_vmhwm_kb=229016
```

`check_axioms ()` passed (no axioms beyond the standard `[1;2;3]` =
`ETA_AX`, `SELECT_AX`, `INFINITY_AX`). `hyp th = []` for all nine. No cap fired
(rc=0; peak ~0.24 GiB group RSS, ~0.23 GiB max process `VmHWM`, far under 12G).

---

## 4. `PASS_CLOSE_TACTIC`: unmodified, and not reached

`src/tools/arith_derive/pass_close.rs` was **not edited** (used unmodified; the
file is untouched — see `git status`). It was **not invoked** for cmadd, because:

1. The emitter refuses *before* it constructs any answer goal, so there is no goal
   for `PASS_CLOSE_TACTIC` to act on. This kernel work lives in `tools/` and is not
   consumed by the emitter's answer path.
2. `PASS_CLOSE_TACTIC` is a *shape selector* for the `madd` pass-carries terminal
   goal `S4 + B*S5 + B2*S6 + B3*cs6 = B*h0 + l0 + P` (it extracts its facts by
   `dest_eq`/`adds`/`findshape` on shape `carry_s4`, `carry_s5`, `carry_s6`,
   `prod_id`, `conserv_s1`, `c4_pref`, …). The cmadd terminal goal proven here is
   a weighted-digit sum
   `nsum {k<p} B^k*s_k + B^p*C_p = (nsum B^k*z_k + c*nsum B^k*x_k) + C0`,
   which is **not** that shape. Applied unmodified to this goal it would fail at
   the shape extraction (`TOTAL_GOAL_NOT_TERMINAL` / `PI_FAILED`), not close it.

So the close was attempted only in the sense of "is the unmodified tactic
applicable to the checked terminal?" — it is not, by shape. This is recorded as
the residual, not worked around by editing the tactic.

---

## 5. Exact remaining residual

- The phase recurrences **are** summed over their decoded bounds and the terminal
  stored-limb/accumulator bridge **is** kernel-checked (`CMADD_PRINCIPAL`,
  `CMADD_TAIL`, `CMADD_TOTAL_FOLD`, `CMADD_TERMINAL`). This closes the arithmetic
  residual named in the task.
- The **emitter still refuses** (identical output to §1.1). Wiring these checked
  summations into the emitter's cmadd answer path — so that the per-phase relations
  `2 EXP 64*rax@2 + ... = ...` become an emitted `===CLOSED===` proof — was not
  done: it is an answer-generation change in `src/tools/emit.rs` /
  `src/tools/arith_derive/*.rs`, outside the sanctioned "small typed handoff fix",
  and the emitter is left unchanged.
- Even once wired to a terminal goal, the **unmodified** `PASS_CLOSE_TACTIC` matches
  the `madd` pass-carries goal shape, not the cmadd weighted-digit-sum shape; a
  close for cmadd therefore needs either a cmadd-shaped closer or a proof that the
  terminal weighted-digit sum can be recast into the pass-carries shape. That is
  the precise, named outstanding fact.
- **No** `===CLOSED===` and **no** `status=checked` was printed. **No verdict is
  claimed. No full `cmadd` answer was emitted.**

---

## 6. Files and git state

New files (allowed):
- `tools/cmadd_principal_check.ml` — the kernel script above.
- `research/receipts/xcii501-cmadd-kernel.md` — this receipt.

Forbidden files (README/CHANGELOG/TODO, evidence/frozen tables, `pass_close.rs`)
were not touched. No proof content, `.bench/ml_files/**` or holdouts were read. All
HOL runs were capped at 12G and strictly sequential (one process).

```
$ git --no-optional-locks status --short
?? research/receipts/xcii501-cmadd-kernel.md
?? tools/cmadd_principal_check.ml
```
