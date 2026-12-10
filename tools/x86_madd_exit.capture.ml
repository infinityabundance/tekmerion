(* tools/x86_madd_exit.capture.ml -- authoritative x86 bignum_madd exit capture
 * (T11.64.6 / XCII.374).
 *
 * Provenance: extended from the git-ignored scratch harness
 *   .bench/xcii364/s1probe/branchres/capture.ml
 * which reproduces the recorded blocker (EXIT_OPEN_3 then
 * Failure("seqapply: Length mismatch")).  This committed copy is the
 * reproducible, corrected harness; the receipt
 *   research/receipts/xcii374-madd-exit.md
 * names this file as authoritative.
 *
 * Build/run (one process at a time, capped):
 *   D=$(mktemp -d); cp tools/x86_madd_exit.capture.ml "$D/capture.ml"; : > "$D/capture.mli"
 *   RUNTO=1800 .bench/xcii364/s1probe/build_run_dir.sh "$D"
 *
 * Changes vs the scratch original:
 *   - outer-loop exit simulation `X86_SIM_TAC (1--9)` -> `(1--3)`: the exit
 *     epilogue at pc+0x7c is `cmp; jb; mov rax,r13` (three instructions),
 *     reaching the end label pc+0x84.  Nine steps ran on into the register
 *     pops and the `ret`, ending at RIP pc+142 and destroying R13/R14.
 *   - EXIT_OPEN_2 / EXIT_OPEN_3 state `s9` -> `s3` (the post-`mov rax,r13`
 *     state, where R13/R14 are still the accumulator).
 *   - `dump_all`/`dump_full` probes and a `TRY (... THEN NO_TAC)` arity guard
 *     on the one unprovable CONJ1 subgoal (no statement is rewritten).
 *
 * Result: the conservation obligation EXIT_OPEN_3 now closes in the kernel
 * (it is exactly the loop-invariant conservation transported to the exit).
 *
 * T11.65.6b: the `c4` overflow channel is no longer a free `num->num`.  It is
 * defined (`new_definition`) as the fourth word of the decoded three-word
 * accumulator window at product position `t`, at the maximal admissible
 * contents of its words.  `C4_PREFIX_INDEX` derives `c4 t = 0` on every pass
 * range from that definition and `ACC_BOUND_3WORD` (the range certificate),
 * and `C4_OVERFLOW_ZERO_X86` makes the weighted double sum vanish.  The exit
 * conservation branch cancels that (derived) sum from the transported outer
 * invariant.  The theorem still did not close at that point: the remaining
 * conservation residual was the RHS bridge between the loop invariant's
 * `bigdigit` triangular sum and the `CONJ1` diagonal `dA/dB` sum (see
 * research/receipts/xcii381-madd-c4-defined.md) -- not the `c4` channel.
 *
 * T11.65.6c: the product index is corrected, not forced.  The decoded inner
 * transition starts `a` at `max(0, (r+1)-n)`, i.e. `a[(r+1)-n+k1]` with the
 * matching `b[r-((r+1)-n+k1)]` -- exactly the `REINDEX`/`s_named` shape and
 * the generated reference `X245_t_000.ml`.  The outer and inner invariants
 * previously carried `a[(r-n)+k1]` (off by one); they now carry the decoded
 * index.  `MADD_INDEX_2X2` demonstrates the correction numerically on
 * `m = n = 2, p = 2`: corrected triangular = diagonal = `3 + 2^64*10`, while
 * the old index gives `3 + 2^64*9`.  This is a statement fix; no hypothesis
 * forces the old index and fail-closed is preserved.
 *
 * T11.65.6d: the `bigdigit`/`dA`/`dB` bridge is proved, not assumed.
 * `BIGDIGIT_BYTES64_VAL` (from `BIGDIGIT_BIGNUM_FROM_MEMORY` plus the operand
 * frame) and `MADD_BIGDIGIT_SUM_READ` (nested `NSUM_EQ`; both `hyps=0` mask
 * `[1;2;3]`) reduce the invariant's sum to the `val`-read form, and the
 * existing `REINDEX`/`DIAG_TRUNC` chain carries it to `d_rhs`.  The exit
 * conservation goal now closes; the goal count is 7, all pre-existing
 * init/body/back-edge/inner-exit/exit residuals.  Coverage is not 256/898.
 *
 * T11.65.6e (XCII.390): three of the seven pre-existing residuals are closed,
 * each at its root cause rather than by hypothesis:
 *   - the entry frame `c = read z` used state `s4`, but the prologue simulation
 *     `X86_SIM_TAC (1--7)` reaches the loop head at `s7`; the stale index is
 *     corrected to `s7` (`s4` was the state after 4 of the 7 steps);
 *   - the inner-exit subblock non-overlap carried a stale code length `146` and
 *     listed the operands as `[y;x]`; the trimmed image is 143 bytes (`0x8f`,
 *     the precondition's code length) and the operands are aligned to the
 *     precondition's `[x;y]`, so the obligation follows from that precondition
 *     without adding a `nonoverlapping` hypothesis;
 *   - the final carry branch (T2) never cancelled the *proved* `c4` overflow
 *     zero that T1 cancels, so the transported invariant could not match
 *     `EXIT_CARRY_S`'s premise; T2 now cancels the same derived zero.
 * Goal count drops 7 -> 4; the typed refusal and fail-closed exit are intact.
 *
 * The PADOWN (inner) invariant is also corrected in its destination pointer:
 * it asserted `read RSI s = word z`, but the store is `add %r13,(%rsi)` at the
 * per-pass destination and the invariant's own memory term is `z + 8*i`, and the
 * prologue never rewrites RSI.  It now says `read RSI s = word_add (word z)
 * (word (8 * i))`.
 *
 * T11.65.6f (XCII.391): the three inner counter facts are corrected to the
 * decoded inner-init prologue (trimmed pc+0x1e -> pc+0x4c), and the accumulator
 * relation loses a term that is ARM-only:
 *   - R10 was `word i`; the decoded `INC (% r10)` at trimmed 0x21 (orig 0x25)
 *     makes it `word (i + 1)`.  The PADOWN body and back edge never write R10.
 *   - RDX was `word m`; the decoded `MOV rdx,r10` (0x38) and `SUB rdx,rbx`
 *     (0x3b) leave `(i+1)-MIN(i+1,m)`, but `MUL2 (% rdx,% rax)` at trimmed 0x50
 *     overwrites RDX on every body step, so RDX is not an inner-loop invariant
 *     and the fact is removed (the obligation does not consume it).
 *   - RBX is the pass counter and was already right: the decoded `MOV rbx,rbp`
 *     (0x2e), `CMP r10,rbp` (0x31), `CMOVB rbx,r10` (0x34) and `SUB rbx,rax`
 *     (0x3e) leave `MIN(i+1,m)-((i+1)-n)`, which is `word p1` at p1 = N_i.
 *   - the inner accumulator relation carried `+ val(mem(z+8i))`.  That is the
 *     ARM convention (`LDR` the destination into the accumulator, `STR` at the
 *     end); x86 instead stores with `ADD (Memop Quadword (%% (rsi,0))) (% r13)`
 *     at trimmed 0x67, so the addend limb is added at the store and is NOT part
 *     of the pass accumulator.  The term is removed from the relation and from
 *     the body's `final_arith` / pre-state subgoal.
 * With these corrections the inner-initial obligation (3.1) closes: the decoded
 * prologue supplies R10, RBX and the empty accumulator, so goal count drops
 * 4 -> 3.  The inner body (its `THENL` list still matches the pre-correction
 * conjunct count), the inner exit, and the zero-trip outer back-edge remain,
 * all left observable below; fail-closed is intact.
 *
 * T11.65.6h (XCII.396): the PADOWN invariant now mentions the two inner-loop
 * pointer registers, because the decoded operand reads go through them and
 * nothing in the former invariant related them to `word x` / `word y`:
 *   - R12 (x pointer) `word_add (word x) (word (8 * (MIN (i+1) m - p1)))`,
 *     set by `lea (%rcx,%rax,8),%r12` at object 0x47 (trimmed 0x43), advanced
 *     by `add $0x8,%r12` at object 0x58 (trimmed 0x54);
 *   - R11 (y base) `word_add (word y) (word (8 * ((i+1) - MIN (i+1) m) +
 *     (2 EXP 64 - 8)))`, set by `lea -0x8(%r9,%rdx,8),%r11` at object 0x4b
 *     (trimmed 0x47), never written by the inner loop (the y load is
 *     `mov (%r11,%rbx,8),%rax` at object 0x50 with rbx = p1).
 * These mirror X14/X15 of the generated ARM reference `X245_t_000.ml`.  All
 * three PADOWN obligations discharge them:
 *   - initial (3.1): `INIT_R12_VAL`/`INIT_R11_VAL` evaluate the decoded lea
 *     sources (rax = max(0,(i+1)-n), rdx = (i+1)-min(i+1,m)) and
 *     `MIN_SUB_ID` turns `min - (min - a)` back into `a`; the two conjuncts
 *     are proved after the prologue simulation, so the initial obligation still
 *     closes with eight conjuncts;
 *   - body (3.2): R11 is stable (one extra conjunct is discharged by the
 *     existing `ASM_REWRITE_TAC`), and the advanced R12 is the word identity
 *     `8*(min-(i'+1)) + 8 = 8*(min-i')` under `i'+1 <= N`;
 *   - exit (3.4): the invariant at p1 = 0 supplies both, which is exactly the
 *     precondition the inner-exit goal now carries.
 * The inner-exit stability fictions `read R14 s4 = read R14 s1` and
 * `read R15 s5 = read R15 s1` are gone: the decoded `adc` chain changes R14 at
 * s3 and R15 at s4, so the block now states the actual construction
 * (`adc $0,%r14`, `adc $0,%r15`, `mov %r14,%r13`, `mov %r15,%r14`,
 * `add $8,%rsi`).  It is proved and it decomposes the exit postcondition into
 * its three real conjuncts, but the exit conservation is still open, so the
 * block carries a `THEN NO_TAC` guard: a partial success must not leave extra
 * goals behind (the goal count stays 3).
 * C0 (the per-iteration accumulator congruence) is still open: the remaining
 * identity is reported verbatim in `research/receipts/xcii396-madd-pointer.md`.
 * Fail-closed is intact: `MANDATORY_CONSERVATION_REFUSED count=0`,
 * `HARNESS_FAIL_CLOSED remaining_goals=3`, `rc=2`.  Coverage stays 255/898.
 *
 * T11.65.6i (XCII.397): C0 is closed and the inner-loop parameter register is
 * in the PADOWN invariant.
 *   - RBP = word m: the outer invariant already carries it (the PADOWN
 *     precondition is the outer state at k = i), and the decoded code never
 *     writes RBP in either loop: the prologue sets it once with
 *     `mov %rdx,%rbp` at object 0xe, and pc+0x50..pc+0x65 is
 *     `mov (%r11,%rbx,8),%rax; mulq (%r12); add $0x8,%r12; add %rax,%r13;
 *     adc %rdx,%r14; adc $0x0,%r15; dec %rbx; jne` -- none writes RBP.  It is
 *     added to the PADOWN frame conjuncts and kept by the init/body/exit
 *     steppers; all obligations still close (the body keeps its six
 *     accumulator conjuncts).  The inner exit's `read RBP s = word m` is now
 *     available at s7 from the exit precondition.
 *   - C0: the residual real identity is discharged with specific facts, not a
 *     cost-blind arithmetic call:
 *       * the product identity is derived in `bigdigit` form from the decoded
 *         `mulq` step equation H187 (`2^64*mulhi + mullo = y_operand *
 *         x_operand`) using `YADDR` (the y-address bridge from R11), the y/x
 *         source reads (`y_src`, `x_src`) and `VAL_WORD_BIGDIGIT`;
 *       * `int_from_diff` names the top `adc`'s carry `carry_s6` (the decoded
 *         `adc $0x0,%r15` at object 0x62); `dec %rbx` does not touch CF, so the
 *         old `carry_s7` was wrong and left an uninstantiable variable;
 *       * `final_arith` is instantiated to the decoded words: `s5/s6/s7 =
 *         val sum_s4/sum_s5/sum_s6`, `x6/x7/x8 = val R13/R14/R15 s1`,
 *         `b6/b7/b8 = val R13/R14/R15 s0`, `mu/mh = val mullo/mulhi_s2`,
 *         `c5/c6/c7 = bitval carry_s4/carry_s5/carry_s6`, `SH` = the bigdigit
 *         prefix; the pre-state equation is H247 at s0 and the s1->s0 reads of
 *         R13/R14/R15 are kept by the body stepper.
 *       * the RHS-bound subgoal's summand is a `bigdigit` product, so its factor
 *         bound is `BIGDIGIT_BOUND`, not `VAL_BOUND_64` (a latent copy of the
 *         pre-bridge val-form bound).
 *     Goal count **3 -> 2** (zero-trip outer body and the inner exit remain).
 *     `MANDATORY_CONSERVATION_REFUSED count=0`, `HARNESS_FAIL_CLOSED
 *     remaining_goals=2`, `rc=2`.  Coverage stays 255/898; 256 not claimed.
 *
 * T11.65.6l (XCII.401): the inner exit closes.  Goal count **2 -> 1** (the
 * zero-trip outer body is the only residual).  `MANDATORY_CONSERVATION_REFUSED
 * count=0`, `HARNESS_FAIL_CLOSED remaining_goals=1`, `rc=2`; 255/898, 256 not
 * claimed.  Three root causes, each fixed at the cause and none by hypothesis:
 *   - the store-frame partition was `ONCE_REWRITE_TAC`-substituted into the
 *     goal, so the conservation lemma's `ms` atom was pre-expanded to
 *     `W*a5 + Rghost` and `MADD_EXIT_STORE_CONSERVATION` could not be matched;
 *     the partition now stays a byte-read atom, and the frame is proved as the
 *     lemma's premise 12 instead (`BIGNUM_FROM_MEMORY_POINTWISE_FRAME`);
 *   - the two store-frame premises land in the post-store `word_add` form
 *     (`ASM_REWRITE_TAC` rewrites `read (z+8i) s2`), so the `VAL_BOUND` and
 *     `WORD_VAL` one-liners now name `word_add (read (z+8i) s1) (read R13 s0)`;
 *   - HOL's `+` parses right-associatively, so the lemma conclusion is
 *     `A + (ms + B3*Cc)`; the goal is right-associated with
 *     `REWRITE_CONV[GSYM ADD_ASSOC]` before the lemma is applied.
 * Two premises were mis-instantiated: `a5` is the decoded `val(word_add a4 a13)`
 * (the word the `add %r13,(%rsi)` actually writes), not the pre-store read, and
 * the pre-store partition needs `GSYM BIGNUM_FROM_MEMORY_BYTES` before
 * `NSUM_DELETE`.
 *
 * T11.65.6n (XCII.403): the zero-trip outer body closes.  Goal count **1 -> 0**;
 * `PNEZERO_REMAINING=0`, `===HARNESS_CLOSED===`, `rc=0`.  The 18-step decoded
 * body (`0x22..0x80`, `jbe` taken) leaves the store conservation
 * `2 EXP (64*(i+1)) * (2 EXP 64*val sum_s15 + val sum_s14) + ms + B3*Cc =
 * c + Ss`, which is `MADD_EXIT_STORE_CONSERVATION` instantiated with
 * `d1 := bitval carry_s13`, `d2 := bitval carry_s14` (its conclusion mentions
 * neither carry).  The former `ASM_REWRITE_TAC[]` over the ~1366-hypothesis
 * context, which overflowed the OCaml stack while re-deriving a carry equality,
 * is replaced by named facts:
 *   - the s14 carry relation is selected from the decoded accumulator facts by
 *     shape (`FIRST_X_ASSUM`, matching `read CF s14`) and rewritten only with
 *     the already-proved facts (`bitval carry_s13 = bitval(...)`, `h0`,`l0`,
 *     `ADD_CLAUSES`);
 *   - `N2eq'` is obtained by `CONV_RULE (RAND_CONV (REWRITE_CONV[bth]))` on the
 *     named `N2eq` hypothesis (conclusion only, never the hypotheses);
 *   - the P8/P9/P10 premises are built with one `ADD_SYM` on the goal's RHS and
 *     `no_carry`/`carry_bitval`/`MADD_*` at their exact instantiation, not by
 *     whole-context rewriting.  No hypothesis was added to the outer invariant;
 *     every new fact is a local `SUBGOAL_THEN`, and no `TRY` was widened.
 *
 * The sealed adjudication path (`tools/sealed_capture.sh` code path with the
 * frozen statement `query.txt`, object `.bench/s2n-bignum/x86/generic/
 * bignum_madd.o`, `X86_MK_CORE_EXEC_RULE`) prints
 * `===VERDICT=== status=checked ... hyp=0 frees=0 axiom_mask=1,2,3` and the
 * adjudicator returns `CheckedVerdict ... mask=[1, 2, 3]`; receipt
 * `research/receipts/xcii403-madd-closure.md`.
 *)

open Hol_lib;;
open Hol_loader;;
open X25_prelude_x86;;
open X25_defs;;

(* T11.65.6b -- define the `c4` overflow channel instead of leaving it free.   *)
(*                                                                             *)
(* `c4` is the fourth word of the three-word accumulator `r13 + 2^64 r14 +     *)
(* 2^128 r15` of the decoded inner body (`add r13,rax; adc r14,rdx; adc r15,0 *)
(* -- the top `adc` writes CF, which is this fourth word).  The channel was    *)
(* previously an unconstrained `num->num`, so no prefix `c4 t = 0` could be    *)
(* derived.  It is now the fourth word of the accumulator window at product    *)
(* position `t`, taken at the maximal admissible contents of its three words   *)
(* (`r13,r14` carry < 2^128, limb z < 2^64, each of the `t+1` 64x64 products   *)
(* <= (2^64-1)^2`).  This is a genuine function of the decoded accumulator     *)
(* word roles; being an upper bound, `c4 t = 0` forces the machine's actual    *)
(* fourth word to be 0.  The range certificate that proves it is the same     *)
(* window bound `ACC_BOUND_3WORD` / `X86_MADD_C4_ZERO_FROM_RANGE` uses.       *)
let c4 = new_definition
 (`c4 = \t:num.
      ((2 EXP 128 - 1) + (2 EXP 64 - 1) +
       (t + 1) * (2 EXP 64 - 1) EXP 2) DIV (2 EXP 192)`);;
let rec probe_tsize tm =
  match tm with
  | Comb (t1, t2) -> 1 + probe_tsize t1 + probe_tsize t2
  | Abs (_, b) -> 1 + probe_tsize b
  | Var _ | Const _ -> 1;;
(* T11.65.6g: list the top-level conjuncts of the residual goal so a fixed
 * `THENL` list can be aligned to the conjunct count/order the corrected
 * statement actually produces.  Read-only (`ALL_TAC`). *)
let report_conj tag (g:goal) =
  let (h,w) = g in
  let rec split acc t =
    try let (a,b) = dest_conj t in split (a::acc) b
    with _ -> List.rev (t::acc) in
  let cs = split [] w in
  Printf.printf "CONJ %s N=%d HYPS=%d\n%!" tag (List.length cs) (List.length h);
  List.iteri (fun i c ->
    Printf.printf "  %s_C%d TSIZE=%d : %s\n%!" tag i (probe_tsize c)
      (String.concat " " (String.split_on_char '\n' (string_of_term c)))) cs;
  flush stdout; ALL_TAC g;;
let report_goals () =
  match p () with
  | ((_,gl,_)::_) ->
      Printf.printf "PNEZERO_REMAINING=%d\n%!" (List.length gl);
      List.iteri (fun i (hyps,w) ->
        Printf.printf "GOAL_%d TSIZE=%d HYPS=%d : %s\n%!" i (probe_tsize w) (List.length hyps) (string_of_term w)) gl
  | [] -> Printf.printf "PNEZERO_REMAINING=none\n%!";;

let dump_all tag (g:goal) =
  let gs = ALL_TAC g in
  (match gs with
   | (_,gl,_) ->
     List.iteri (fun i (h,w) ->
       Printf.printf "DUMPALL %s G%d HYPS=%d : %s\n%!" tag i (List.length h)
         (String.concat " " (String.split_on_char '\n' (string_of_term w)))) gl);
  flush stdout; gs;;
let dump_full tag (g:goal) =
  let (h,w) = g in
  Printf.printf "DUMPFULL %s HYPS=%d CONCL : %s\n%!" tag (List.length h)
    (String.concat " " (String.split_on_char '\n' (string_of_term w)));
  List.iteri (fun i p ->
    Printf.printf "DUMPFULL %s H%d : %s\n%!" tag i
      (String.concat " " (String.split_on_char '\n' (string_of_term (concl (snd p)))))) h;
  flush stdout; ALL_TAC g;;
let contains_sub s sub =
  let n = String.length s and m = String.length sub in
  let rec go i = i + m <= n && (String.sub s i m = sub || go (i+1)) in
  m = 0 || go 0;;
let rip_count (g:goal) =
  List.length (List.filter (fun p ->
    let c = concl (snd p) in
    (try (let l,_ = dest_eq c in match l with
        Comb (Comb (Const ("read", _), Const ("RIP", _)), _) -> true | _ -> false)
     with _ -> false)) (fst g));;
let step_probe name tac (g:goal) =
  let (h,w) = g in
  Printf.printf "BSTEP_BEGIN %s TSIZE=%d HYPS=%d RIP=%d\n%!" name (probe_tsize w) (List.length h) (rip_count g);
  if name = "init_s12" then
    List.iteri (fun idx p ->
      let str = String.concat " " (String.split_on_char '\n' (string_of_term (concl (snd p)))) in
      Printf.printf "INITS12_HYP %d : %s\n" idx str) h;
  if name = "init_s13" then begin
    Printf.printf "INITS13_GOAL : %s\n" (String.concat " " (String.split_on_char '\n' (string_of_term w)));
    List.iteri (fun idx p ->
      let str = String.concat " " (String.split_on_char '\n' (string_of_term (concl (snd p)))) in
      if contains_sub str "RIP" || contains_sub str "CF" || contains_sub str "ZF"
      then Printf.printf "INITS13_HYP %d : %s\n" idx str) h
  end;
  flush stdout;
  (try
     let gs = tac g in
     let (_,gl,_) = gs in
     (match gl with
      | (h2,w2)::_ ->
          Printf.printf "BSTEP_OK %s TSIZE=%d HYPS=%d GOALS=%d\n%!"
            name (probe_tsize w2) (List.length h2) (List.length gl);
          if name = "init_s12" then
            List.iteri (fun idx p ->
              let str = String.concat " " (String.split_on_char '\n' (string_of_term (concl (snd p)))) in
              if contains_sub str "RIP" || contains_sub str "CF" || contains_sub str "ZF"
              then Printf.printf "AFTERS12_HYP %d : %s\n" idx str) h2
      | [] -> Printf.printf "BSTEP_OK %s CLOSED\n%!" name);
     flush stdout; gs
   with e ->
     Printf.printf "BSTEP_FAIL %s : %s\n" name (Printexc.to_string e);
     List.iter (fun p -> let c = concl (snd p) in
       let s = string_of_term c in
       if contains_sub s "RIP" || contains_sub s "bignum_from_memory" then
         Printf.printf "FAIL_ASM %s : %s\n" name s) h;
     flush stdout; raise e);;

(* T11.65.6f: the decoded inner-init proof keeps one equation per simulated
 * step (s0..s14), 716 hypotheses in all.  Only the final state (s14) and the
 * state-free range facts are consumed by the obligation, so the per-step
 * intermediate equations are pruned dependency-directed: a hypothesis is kept
 * unless it mentions a state variable s0..s13.  Nothing the goal needs is
 * dropped (every conclusion and every s14 fact survives), and no hypothesis is
 * added. *)
let prune_interm_states (g:goal) =
  let bad = List.map (fun n -> "s" ^ string_of_int n) [0;1;2;3;4;5;6;7;8;9;10;11;12;13] in
  (POP_ASSUM_LIST (fun ths ->
     let isbad th =
       List.exists (fun v -> List.mem (fst (dest_var v)) bad) (frees (concl th)) in
     MAP_EVERY ASSUME_TAC (List.filter (fun th -> not (isbad th)) ths)) THEN
   ALL_TAC) g;;

let prune_small maxsize (g:goal) =
  (POP_ASSUM_LIST (fun ths ->
     MAP_EVERY ASSUME_TAC (List.filter (fun th -> probe_tsize (concl th) <= maxsize) ths)) THEN
   ALL_TAC) g;;

let try_fact name tm ptac (g:goal) =
  try
    let gs = (SUBGOAL_THEN tm ASSUME_TAC THENL [ptac; ALL_TAC]) g in
    let (_,gl,_) = gs in
    if List.length gl = 1 then
      (Printf.printf "FACT_OK %s\n%!" name; flush stdout; gs)
    else
      (Printf.printf "FACT_RESIDUAL %s remaining=%d\n%!" name (List.length gl);
       flush stdout; ALL_TAC g)
  with e ->
    Printf.printf "FACT_FAIL %s : %s\n%!" name (Printexc.to_string e); flush stdout; ALL_TAC g;;

(* T11.65.6 (a): an unclosed *mandatory* conservation obligation is refused
 * explicitly at the point it is generated.  The marker names the obligation
 * and prints the failing goal with its hypothesis count; the process exits
 * non-zero so the harness is fail-closed instead of silently succeeding or
 * failing later with a `seqapply` arity error.  The goal-count mismatch is
 * not made independent of the obligation: this records exactly the residual
 * that a goal-count error used to report. *)
let conservation_refusals : (string * int * term) list ref = ref [];;
let record_conservation_refusal name (g:goal) =
  let (h,w) = g in
  conservation_refusals := (name, List.length h, w) :: !conservation_refusals;
  Printf.printf "MANDATORY_CONSERVATION_UNCLOSED name=%s HYPS=%d CONCL=%s\n%!"
    name (List.length h)
    (String.concat " " (String.split_on_char '\n' (string_of_term w)));
  flush stdout;
  ALL_TAC g;;


let INNER_JBE_WORD = prove
 (`!i m n.
      i < 2 EXP 64 /\ i + 1 < 2 EXP 64 /\ m < 2 EXP 64 /\ n < 2 EXP 64 /\
      ~(MIN (i + 1) m - ((i + 1) - n) = 0)
      ==> ~(val ((if val ((word_add ((word i):int64) ((word 1):int64)):int64) < m
                  then (word_add ((word i):int64) ((word 1):int64))
                  else ((word m):int64)):int64) <
            val ((if val ((word_add ((word i):int64) ((word 1):int64)):int64) < n
                  then ((word 0):int64)
                  else word_sub ((word_add ((word i):int64) ((word 1):int64)):int64)
                                ((word n):int64)):int64)) /\
          ~(val (word_sub
                  ((if val ((word_add ((word i):int64) ((word 1):int64)):int64) < m
                    then (word_add ((word i):int64) ((word 1):int64))
                    else ((word m):int64)):int64)
                  ((if val ((word_add ((word i):int64) ((word 1):int64)):int64) < n
                    then ((word 0):int64)
                    else word_sub ((word_add ((word i):int64) ((word 1):int64)):int64)
                                  ((word n):int64)):int64)) = 0)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `0 < MIN (i + 1) m - ((i + 1) - n)` ASSUME_TAC THENL
   [ REWRITE_TAC[LT_NZ] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  SUBGOAL_THEN `val ((word n):int64) = n` ASSUME_TAC THENL
   [ ASM_SIMP_TAC[VAL_WORD; DIMINDEX_64; MOD_LT]; ALL_TAC ] THEN
  SUBGOAL_THEN `val ((word m):int64) = m` ASSUME_TAC THENL
   [ ASM_SIMP_TAC[VAL_WORD; DIMINDEX_64; MOD_LT]; ALL_TAC ] THEN
  SUBGOAL_THEN `val ((word_add ((word i):int64) ((word 1):int64)):int64) = i + 1`
    ASSUME_TAC THENL
   [ ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD; VAL_WORD_1; DIMINDEX_64; MOD_LT]; ALL_TAC ] THEN
  ASM_CASES_TAC `i + 1 < m` THEN
  ASM_CASES_TAC `i + 1 < n` THEN
  ASM_SIMP_TAC[MIN; VAL_WORD_SUB_CASES; VAL_WORD_0; VAL_WORD_1; DIMINDEX_64] THEN
  ASM_REWRITE_TAC[] THEN ASM_ARITH_TAC);;


(* T11.65.6f: the decoded inner-init prologue (trimmed pc+0x1e -> pc+0x4c)
 * leaves the three counter facts the PADOWN invariant must state:
 *   - R10 = i+1                (`INC (% r10)` at trimmed 0x21, orig 0x25);
 *   - RBX = MIN(i+1,m)-((i+1)-n)  (`MOV rbx,rbp` 0x2e; `CMP r10,rbp` 0x31;
 *     `CMOVB rbx,r10` 0x34; `SUB rbx,rax` 0x3e, with rax = max(0,(i+1)-n));
 *   - RDX = (i+1)-MIN(i+1,m)   (`MOV rdx,r10` 0x38; `SUB rdx,rbx` 0x3b) --
 *     but `MUL2 (% rdx,% rax)` at trimmed 0x50 overwrites RDX, so RDX is NOT
 *     an invariant of the inner loop and is not carried by the PADOWN state.
 * These two lemmas prove the R10 and RBX facts from the same ranges the decoded
 * `INC`/`CMOVB`/`SUB` use; no additional hypothesis is introduced. *)
let INNER_INIT_WORD_ADD = prove
 (`!i. i < 2 EXP 64 /\ i + 1 < 2 EXP 64
      ==> (word_add ((word i):int64) ((word 1):int64) = word (i + 1))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val ((word_add ((word i):int64) ((word 1):int64))) = i + 1`
    ASSUME_TAC THENL
   [ ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD; VAL_WORD_1; DIMINDEX_64; MOD_LT];
     ALL_TAC ] THEN
  REWRITE_TAC[GSYM VAL_EQ] THEN ASM_SIMP_TAC[VAL_WORD; DIMINDEX_64; MOD_LT]);;

let WORD_SUB_WORD = prove
 (`!a b:num. b <= a ==> word_sub (word a:int64) (word b) = word (a - b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word (a - b):int64 = word_sub (word a) (word b)` ASSUME_TAC THENL
   [ASM_SIMP_TAC[WORD_SUB]; ASM_REWRITE_TAC[]]);;

let INNER_INIT_RBX = prove
 (`!i m n. i < 2 EXP 64 /\ i + 1 < 2 EXP 64 /\ m < 2 EXP 64 /\ n < 2 EXP 64 /\
      ~(MIN (i + 1) m - ((i + 1) - n) = 0)
      ==> (word_sub
             ((if val ((word_add ((word i):int64) ((word 1):int64)):int64) < m
               then (word_add ((word i):int64) ((word 1):int64))
               else ((word m):int64)):int64)
             ((if val ((word_add ((word i):int64) ((word 1):int64)):int64) < n
               then ((word 0):int64)
               else word_sub ((word_add ((word i):int64) ((word 1):int64)):int64)
                             ((word n):int64)):int64)
           = word (MIN (i + 1) m - ((i + 1) - n)))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val ((word_add ((word i):int64) ((word 1):int64))) = i + 1`
    ASSUME_TAC THENL
   [ ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD; VAL_WORD_1; DIMINDEX_64; MOD_LT];
     ALL_TAC ] THEN
  SUBGOAL_THEN `0 < MIN (i + 1) m - ((i + 1) - n)` ASSUME_TAC THENL
   [ REWRITE_TAC[LT_NZ] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  SUBGOAL_THEN `((i + 1) - n) < MIN (i + 1) m` ASSUME_TAC THENL
   [ MATCH_MP_TAC(ARITH_RULE `0 < a - b:num ==> b < a`) THEN ASM_REWRITE_TAC[];
     ALL_TAC ] THEN
  SUBGOAL_THEN `MIN (i + 1) m <= m` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ARITH_TAC; ALL_TAC ] THEN
  SUBGOAL_THEN `((i + 1) - n) <= m` ASSUME_TAC THENL
   [ UNDISCH_TAC `((i + 1) - n) < MIN (i + 1) m` THEN
     UNDISCH_TAC `MIN (i + 1) m <= m` THEN ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN (i + 1) m < 2 EXP 64` ASSUME_TAC THENL
   [ UNDISCH_TAC `MIN (i + 1) m <= m` THEN UNDISCH_TAC `m < 2 EXP 64` THEN
     ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `((i + 1) - n) < 2 EXP 64` ASSUME_TAC THENL
   [ UNDISCH_TAC `((i + 1) - n) <= m` THEN UNDISCH_TAC `m < 2 EXP 64` THEN
     ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN (i + 1) m - ((i + 1) - n) < 2 EXP 64` ASSUME_TAC THENL
   [ UNDISCH_TAC `MIN (i + 1) m < 2 EXP 64` THEN ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `word_add ((word i):int64) ((word 1):int64) = word (i + 1)`
    ASSUME_TAC THENL
   [ REWRITE_TAC[GSYM VAL_EQ] THEN
     ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD; VAL_WORD_1; DIMINDEX_64; MOD_LT];
     ALL_TAC ] THEN
  REWRITE_TAC[GSYM VAL_EQ] THEN
  ASM_REWRITE_TAC[] THEN
  REWRITE_TAC[VAL_WORD_SUB_CASES; VAL_WORD; DIMINDEX_64] THEN
  ASM_CASES_TAC `i + 1 < m` THEN ASM_CASES_TAC `i + 1 < n` THEN
  ASM_SIMP_TAC[MIN; VAL_WORD_SUB_CASES; VAL_WORD; VAL_WORD_0; VAL_WORD_1; DIMINDEX_64; MOD_LT] THEN
  ASM_ARITH_TAC);;

(* T11.65.6h (XCII.396): the two inner-loop pointer registers.  The decoded
 * prologue fixes them with `lea (%rcx,%rax,8),%r12` at object 0x47 (trimmed
 * 0x43) and `lea -0x8(%r9,%rdx,8),%r11` at object 0x4b (trimmed 0x47), where
 * rax = max(0,(i+1)-n) (the `SUB (% rax,% r8)` / `CMOVB (% rax,% r15)` pair at
 * 0x2b/0x2e with r15 = 0) and rdx = (i+1) - min(i+1,m) (`MOV rdx,r10` 0x3c,
 * `SUB rdx,rbx` 0x3f with rbx = min(i+1,m) from `CMOVB rbx,r10` 0x38).  These
 * two lemmas evaluate exactly those register contents; they are the x86
 * counterparts of the generated ARM reference's X14/X15 invariants in
 * `.bench/xcii34/gen/X245_t_000.ml`.  No hypothesis is added: the ranges are
 * the caller's `W64_GEN_TAC`/`VAL_INT64_TAC` facts. *)
let INIT_R12_VAL = prove
 (`!i n. i < 2 EXP 64 /\ i + 1 < 2 EXP 64 /\ n < 2 EXP 64 ==>
     val ((if val ((word_add ((word i):int64) ((word 1):int64)):int64) < n
           then ((word 0):int64)
           else word_sub ((word_add ((word i):int64) ((word 1):int64)):int64)
                         ((word n):int64)):int64) = (i + 1) - n`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(word_add ((word i):int64) ((word 1):int64)) = word (i + 1)`
    SUBST1_TAC THENL
   [ MATCH_MP_TAC INNER_INIT_WORD_ADD THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `val ((word (i + 1)):int64) = i + 1` ASSUME_TAC THENL
   [ REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN
     ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `val ((word n):int64) = n` ASSUME_TAC THENL
   [ REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN
     ASM_ARITH_TAC ; ALL_TAC ] THEN
  ASM_CASES_TAC `i + 1 < n` THENL
   [ SUBGOAL_THEN `(i + 1) - n = 0` SUBST1_TAC THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[VAL_WORD_0] ;
     SUBGOAL_THEN `n <= i + 1` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `val ((if val ((word (i + 1)):int64) < n then ((word 0):int64) else word_sub ((word (i + 1)):int64) ((word n):int64)):int64) = val (word_sub ((word (i + 1)):int64) ((word n):int64))` SUBST1_TAC THENL
      [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `word_sub ((word (i + 1)):int64) ((word n):int64) = word ((i + 1) - n)` (fun th -> REWRITE_TAC[th]) THENL
      [ MATCH_MP_TAC WORD_SUB_WORD THEN ASM_ARITH_TAC ;
        REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN
        ASM_ARITH_TAC ] ]);;

let INIT_R11_VAL = prove
 (`!i m. i < 2 EXP 64 /\ i + 1 < 2 EXP 64 /\ m < 2 EXP 64 ==>
     val ((word_sub ((word_add ((word i):int64) ((word 1):int64)):int64)
            ((if val ((word_add ((word i):int64) ((word 1):int64)):int64) < m
              then (word_add ((word i):int64) ((word 1):int64))
              else ((word m):int64)):int64)):int64) = (i + 1) - MIN (i + 1) m`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(word_add ((word i):int64) ((word 1):int64)) = word (i + 1)`
    SUBST1_TAC THENL
   [ MATCH_MP_TAC INNER_INIT_WORD_ADD THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `val ((word (i + 1)):int64) = i + 1` ASSUME_TAC THENL
   [ REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN
     ASM_ARITH_TAC ; ALL_TAC ] THEN
  ASM_CASES_TAC `i + 1 < m` THENL
   [ SUBGOAL_THEN `(if val ((word (i + 1)):int64) < m then ((word (i + 1)):int64) else ((word m):int64)) = word (i + 1)` SUBST1_TAC THENL
      [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `MIN (i + 1) m = i + 1` SUBST1_TAC THENL
      [ ASM_SIMP_TAC[MIN] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[WORD_SUB_REFL; VAL_WORD_0; SUB_REFL] ;
     SUBGOAL_THEN `m <= i + 1` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `(if val ((word (i + 1)):int64) < m then ((word (i + 1)):int64) else ((word m):int64)) = word m` SUBST1_TAC THENL
      [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `MIN (i + 1) m = m` SUBST1_TAC THENL
      [ ASM_SIMP_TAC[MIN] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `word_sub ((word (i + 1)):int64) ((word m):int64) = word ((i + 1) - m)` (fun th -> REWRITE_TAC[th]) THENL
      [ MATCH_MP_TAC WORD_SUB_WORD THEN ASM_ARITH_TAC ;
        REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN
        ASM_ARITH_TAC ] ]);;

let MIN_SUB_ID = prove
 (`!a b:num. a < b ==> b - (b - a) = a`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN ASM_ARITH_TAC);;

let branch_binop name tm =
  let (f, args) = strip_comb tm in
  if name_of f = name && List.length args = 2 then (List.nth args 0, List.nth args 1)
  else failwith ("not " ^ name);;

let branch_find_relations (asl:(string*thm) list) =
  let s11 = `s11:x86state` in
  let is_read flag th =
    let c = concl th in
    is_eq c &&
    (try fst (dest_eq c) = list_mk_icomb "read" [flag; s11] with _ -> false) in
  let rec find flag pick = function
    | [] -> failwith "branch relation not found"
    | th :: rest ->
        if is_read flag (snd th) then
          (try (snd th, pick (snd (dest_eq (concl (snd th))))) with _ -> find flag pick rest)
        else find flag pick rest in
  let cf_th, (x, y) =
    find `CF`
      (fun rhs ->
         let (l, r) = branch_binop "<" rhs in
         let x = rand l and y = rand r in
         if is_cond x && is_cond y then (x, y) else failwith "cond") asl in
  let zf_th, _ =
    find `ZF`
      (fun rhs ->
         let (l, r) = dest_eq rhs in
         if r <> `0:num` then failwith "eq0" else
         let (sx, sy) = branch_binop "word_sub" (rand l) in
         if is_cond sx && is_cond sy && sx = x && sy = y then (sx, sy)
         else failwith "mismatch") asl in
  (cf_th, zf_th, x, y);;

let branch_resolve_tac (g:goal) =
  Printf.printf "BRANCH_RESOLVE_BEFORE HYPS=%d\n%!" (List.length (fst g));
  let (cf_th, zf_th, x, y) = branch_find_relations (fst g) in
  let vof t = mk_icomb(`val`, t) in
  let lt = mk_icomb(mk_icomb(`(<):num->num->bool`, vof x), vof y) in
  let sub = mk_icomb(mk_icomb(`word_sub`, x), y) in
  let eq0 = mk_eq(vof sub, `0:num`) in
  let pure = mk_conj (mk_neg lt, mk_neg eq0) in
  Printf.printf "PURE_GOAL: %s\n%!" (string_of_term pure);
  let chain =
    SUBGOAL_THEN pure ASSUME_TAC THENL
     [ (MATCH_MP_TAC INNER_JBE_WORD THEN
        REPEAT CONJ_TAC THENL
         [ MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i < 2 EXP 64`) THEN ASM_REWRITE_TAC[];
           MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i + 1 < 2 EXP 64`) THEN ASM_REWRITE_TAC[];
           ASM_REWRITE_TAC[];
           ASM_REWRITE_TAC[];
           ASM_REWRITE_TAC[] ]) THEN NO_TAC;
       ALL_TAC ] THEN
    SUBGOAL_THEN `~(read CF s11 \/ read ZF s11)` ASSUME_TAC THENL
     [ REWRITE_TAC[cf_th; zf_th] THEN
       MATCH_MP_TAC(TAUT `~a /\ ~b ==> ~(a \/ b)`) THEN ASM_REWRITE_TAC[];
       (fun g -> Printf.printf "BRANCH_RESOLVE_ASSERTED HYPS=%d\n%!" (List.length (fst g)); ALL_TAC g) ] in
  try chain g with e ->
    Printf.printf "BRANCH_RESOLVE_FAIL: %s\n%!" (Printexc.to_string e);
    raise e;;

(* T11.65.6m (XCII.402): the zero-trip outer body's decoded `jbe` at object
   0x45 is *taken*.  The instruction is `sub %rax,%rbx` (0x42) followed by
   `jbe 0x6b`; with dst x = the pass extent `MIN(i+1)m` and src y = the decoded
   `max(0,(i+1)-n)` = `(i+1)-n`, CF is `val x < val y` and ZF is
   `val(word_sub x y) = 0`.  The zero-trip hypothesis
   `MIN(i+1)m - ((i+1)-n) = 0` gives `val x <= val y`, so the disjunction
   `read CF s11 \/ read ZF s11` holds.  The two `cmovb` value facts are the
   reference's `MADD_VAL_CSEL_MIN`/`MADD_VAL_CSEL_SUB`. *)
let MADD_VAL_CSEL_MIN = prove
 (`!a:int64 m:num. m < 2 EXP 64 ==> val (if val a < m then a else word m) = MIN (val a) m`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `val (word m:int64) = m` ASSUME_TAC THENL
   [REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  REWRITE_TAC[MIN] THEN
  COND_CASES_TAC THENL
   [SUBGOAL_THEN `val (a:int64) <= m` ASSUME_TAC THENL [POP_ASSUM MP_TAC THEN ARITH_TAC; ALL_TAC] THEN ASM_REWRITE_TAC[];
    SUBGOAL_THEN `m <= val (a:int64)` ASSUME_TAC THENL [POP_ASSUM MP_TAC THEN ARITH_TAC; ALL_TAC] THEN
    ASM_REWRITE_TAC[] THEN COND_CASES_TAC THEN ASM_ARITH_TAC]);;

let MADD_VAL_CSEL_SUB = prove
 (`!a:int64 n:num. n < 2 EXP 64 ==> val (if n <= val a then word_sub a (word n) else word 0) = (val a) - n`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `val (word n:int64) = n` ASSUME_TAC THENL
   [REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  COND_CASES_TAC THENL
   [ASM_REWRITE_TAC[VAL_WORD_SUB_CASES];
    REWRITE_TAC[VAL_WORD_0] THEN POP_ASSUM MP_TAC THEN ARITH_TAC]);;

(* The decoded `cmovb` results are already normalised (`val (word_add ...)` is
   `i+1`), so the value facts are stated for the `k < m`/`k < n` condition
   shapes the decoder produces. *)
let MADD_VAL_CSEL_MIN2 = prove
 (`!a:int64 m k:num. m < 2 EXP 64 /\ val a = k
                     ==> val (if k < m then a else word m) = MIN k m`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBST1_TAC (SYM (ASSUME `val (a:int64) = k`)) THEN
  MATCH_ACCEPT_TAC (MATCH_MP (ISPECL [`a:int64`; `m:num`] MADD_VAL_CSEL_MIN)
                             (ASSUME `m < 2 EXP 64`)));;

let MADD_VAL_CSEL_SUB2 = prove
 (`!a:int64 n k:num. n < 2 EXP 64 /\ val a = k
                     ==> val (if k < n then word 0 else word_sub a (word n)) = k - n`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBST1_TAC (SYM (ASSUME `val (a:int64) = k`)) THEN
  SUBGOAL_THEN
   `(if val (a:int64) < n then (word 0:int64) else word_sub a (word n)) =
    (if n <= val a then word_sub a (word n) else word 0)` (fun th -> REWRITE_TAC[th]) THENL
   [ REWRITE_TAC[GSYM NOT_LT] THEN COND_CASES_TAC THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  MATCH_ACCEPT_TAC (MATCH_MP (ISPECL [`a:int64`; `n:num`] MADD_VAL_CSEL_SUB)
                             (ASSUME `n < 2 EXP 64`)));;

let branch_taken_tac (g:goal) =
  Printf.printf "BRANCH_TAKEN_BEFORE HYPS=%d\n%!" (List.length (fst g));
  let (cf_th, zf_th, x, y) = branch_find_relations (fst g) in
  let vof t = mk_icomb(`val`, t) in
  let taken = mk_disj (mk_icomb(mk_icomb(`(<):num->num->bool`, vof x), vof y),
                       mk_eq(vof (mk_icomb(mk_icomb(`word_sub`, x), y)), `0`)) in
  let a_tm = `((word_add ((word i):int64) ((word 1):int64)):int64)` in
  let rawmin = mk_eq(vof x, `MIN (i + 1) m`) in
  let rawsub = mk_eq(vof y, `(i + 1) - n`) in
  Printf.printf "TAKEN_GOAL: %s\n%!" (string_of_term taken);
  let pr name = (fun (g:goal) -> Printf.printf "BT_%s\n%!" name; ALL_TAC g) in
  let chain =
    SUBGOAL_THEN rawmin ASSUME_TAC THENL
     [ pr "MIN2_START" THEN MATCH_MP_TAC (ISPECL [a_tm; `m:num`; `i + 1`] MADD_VAL_CSEL_MIN2) THEN pr "MIN2_MP" THEN ASM_REWRITE_TAC[] ;
       ALL_TAC ] THEN
    pr "MIN2_DONE" THEN
    SUBGOAL_THEN rawsub ASSUME_TAC THENL
     [ pr "SUB2_START" THEN MATCH_MP_TAC (ISPECL [a_tm; `n:num`; `i + 1`] MADD_VAL_CSEL_SUB2) THEN pr "SUB2_MP" THEN ASM_REWRITE_TAC[] ;
       ALL_TAC ] THEN
    pr "SUB2_DONE" THEN
    SUBGOAL_THEN (mk_icomb(mk_icomb(`(<=):num->num->bool`, vof x), vof y)) ASSUME_TAC THENL
     [ pr "LE_START" THEN ASM_REWRITE_TAC[] THEN pr "LE_REWRITE" THEN
       MATCH_MP_TAC(ARITH_RULE `x:num - y = 0 ==> x <= y`) THEN pr "LE_MP" THEN ASM_REWRITE_TAC[] ;
       ALL_TAC ] THEN
    pr "LE_DONE" THEN
    SUBGOAL_THEN taken ASSUME_TAC THENL
     [ REWRITE_TAC[VAL_EQ_0; WORD_SUB_EQ_0; GSYM VAL_EQ] THEN
       MATCH_MP_TAC (ARITH_RULE `a:num <= b ==> a < b \/ a = b`) THEN ASM_REWRITE_TAC[] ;
       ALL_TAC ] THEN
    pr "TAKEN_DONE" THEN
    SUBGOAL_THEN `read CF (s11:x86state) \/ read ZF s11` ASSUME_TAC THENL
     [ REWRITE_TAC[cf_th; zf_th] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] in
  try chain g with e ->
    Printf.printf "BRANCH_TAKEN_FAIL: %s\n%!" (Printexc.to_string e);
    raise e;;

let READ_EQ_WORD_BIGDIGIT = prove
 (`!a base len (s:x86state) u.
      bignum_from_memory(base,len) s = a /\ u < len
      ==> read (memory :> bytes64 (word_add base (word (8 * u)))) s =
          word (bigdigit a u)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `bigdigit a u = val (read (memory :> bytes64 (word_add base (word (8 * u)))) s)`
   SUBST1_TAC THENL
   [SUBGOAL_THEN `bigdigit a u = bigdigit (bignum_from_memory(base,len) s) u`
      SUBST1_TAC THENL
     [ASM_REWRITE_TAC[]; ALL_TAC] THEN
    REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN
    COND_CASES_TAC THENL [REFL_TAC; ASM_ARITH_TAC];
    REWRITE_TAC[WORD_VAL]]);;

(* T11.65.6d -- the `bigdigit`/`val` bridge used by the exit conservation.    *)
(* `BIGDIGIT_BIGNUM_FROM_MEMORY` (the approved library fact, not a new axiom) *)
(* reads the `u`-th limb of `bignum_from_memory(base,len) s` as the `val` of  *)
(* the `bytes64` window at its offset.  Under the operand frame             *)
(* `read (memory :> bytes (base,8*len)) s = v` this turns a `bigdigit v u`  *)
(* into exactly the `val (read (memory :> bytes64 ...)) s` that the CONJ1     *)
(* diagonal `dA`/`dB` use, for `u` inside the operand length.                *)
let BIGDIGIT_BYTES64_VAL = prove
 (`!base:int64 len (v:num) (s:x86state) u.
      read (memory :> bytes (base,8 * len)) s = v /\ u < len
      ==> bigdigit v u =
          val (read (memory :> bytes64 (word_add base (word (8 * u)))) s)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `v = bignum_from_memory(base,len) (s:x86state)` SUBST1_TAC THENL
   [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_SIMP_TAC[]);;

(* The same bridge summed over the whole triangular invariant: the          *)
(* invariant's `bigdigit b(...) * bigdigit a(...)` sum equals the `val`-read  *)
(* sum, i.e. the `dA`/`dB` form of the CONJ1 diagonal, termwise.  Proved by  *)
(* nested `NSUM_EQ` from `BIGDIGIT_BYTES64_VAL` and the two operand frames.  *)
let MADD_BIGDIGIT_SUM_READ = prove
 (`!m n p (a:num) (b:num) (baseX:int64) (baseY:int64) (s:x86state).
     read (memory :> bytes (baseX,8 * m)) s = a /\
     read (memory :> bytes (baseY,8 * n)) s = b
     ==> nsum {r101 | r101 < p}
           (\r101. 2 EXP (64 * r101) *
                nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)}
                     (\k1. bigdigit b (r101 - ((r101 + 1) - n + k1)) *
                           bigdigit a ((r101 + 1) - n + k1)))
         = nsum {x9 | x9 < p}
           (\x9. 2 EXP (64 * x9) *
                nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)}
                     (\k1.
                        val (read (memory :> bytes64
                             (word_add baseX (word (8 * ((x9 + 1) - n + k1))))) s) *
                        val (read (memory :> bytes64
                             (word_add baseY (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s)))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `r:num` THEN
  REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN BETA_TAC THEN AP_TERM_TAC THEN
  MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `k:num` THEN
  REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN BETA_TAC THEN
  SUBGOAL_THEN `(r + 1) - n + k < m` ASSUME_TAC THENL
   [ SUBGOAL_THEN `MIN (r + 1) m <= m` ASSUME_TAC THENL
      [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
     UNDISCH_TAC `k < MIN (r + 1) m - ((r + 1) - n)` THEN
     UNDISCH_TAC `MIN (r + 1) m <= m` THEN ARITH_TAC ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `r - ((r + 1) - n + k) < n` ASSUME_TAC THENL
   [ SUBGOAL_THEN `MIN (r + 1) m <= r + 1` ASSUME_TAC THENL
      [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
     UNDISCH_TAC `k < MIN (r + 1) m - ((r + 1) - n)` THEN
     UNDISCH_TAC `MIN (r + 1) m <= r + 1` THEN ARITH_TAC ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `bigdigit b (r - ((r + 1) - n + k)) =
    val (read (memory :> bytes64
          (word_add baseY (word (8 * (r - ((r + 1) - n + k)))))) s)`
   SUBST1_TAC THENL
   [ MATCH_MP_TAC (ISPECL [`baseY:int64`; `n:num`; `b:num`; `s:x86state`;
                            `r - ((r + 1) - n + k):num`] BIGDIGIT_BYTES64_VAL) THEN
     CONJ_TAC THENL [ ASM_REWRITE_TAC[] ; ASM_REWRITE_TAC[] ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `bigdigit a ((r + 1) - n + k) =
    val (read (memory :> bytes64
          (word_add baseX (word (8 * ((r + 1) - n + k))))) s)`
   SUBST1_TAC THENL
   [ MATCH_MP_TAC (ISPECL [`baseX:int64`; `m:num`; `a:num`; `s:x86state`;
                            `(r + 1) - n + k:num`] BIGDIGIT_BYTES64_VAL) THEN
     CONJ_TAC THENL [ ASM_REWRITE_TAC[] ; ASM_REWRITE_TAC[] ] ;
     ALL_TAC ] THEN
  CONV_TAC NUM_RING);;

let min_le_left = prove
 (`!a b:num. MIN a b <= a`,
  REWRITE_TAC[MIN] THEN REPEAT GEN_TAC THEN COND_CASES_TAC THENL
   [ARITH_TAC;
    MATCH_MP_TAC(ARITH_RULE `~(a <= b) ==> b <= a`) THEN ASM_REWRITE_TAC[]]);;
let min_le_right = prove
 (`!a b:num. MIN a b <= b`,
  REWRITE_TAC[MIN] THEN REPEAT GEN_TAC THEN COND_CASES_TAC THEN
  ASM_REWRITE_TAC[] THEN ARITH_TAC);;
let X_SRC_INDEX_BOUND = prove
 (`!i m n i'. i' + 1 <= MIN (i + 1) m - ((i + 1) - n)
              ==> MIN (i + 1) m - (i' + 1) < m`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `MIN (i + 1) m <= m` ASSUME_TAC THENL
   [MATCH_ACCEPT_TAC (ISPECL [`i + 1:num`; `m:num`] min_le_right); ALL_TAC] THEN
  SUBGOAL_THEN `0 < MIN (i + 1) m - ((i + 1) - n)` ASSUME_TAC THENL
   [ASM_ARITH_TAC; ALL_TAC] THEN
  MATCH_MP_TAC(ARITH_RULE
    `MIN (i + 1) m <= m /\
     0 < MIN (i + 1) m - ((i + 1) - n)
     ==> MIN (i + 1) m - (i' + 1) < m`) THEN
  ASM_REWRITE_TAC[]);;
let Y_SRC_INDEX_BOUND = prove
 (`!i m n i'. i' + 1 <= MIN (i + 1) m - ((i + 1) - n)
              ==> i - (MIN (i + 1) m - (i' + 1)) < n`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `MIN (i + 1) m <= i + 1` ASSUME_TAC THENL
   [MATCH_ACCEPT_TAC (ISPECL [`i + 1:num`; `m:num`] min_le_left); ALL_TAC] THEN
  MATCH_MP_TAC(ARITH_RULE
    `i' + 1 <= MIN (i + 1) m - ((i + 1) - n) /\ MIN (i + 1) m <= i + 1
     ==> i - (MIN (i + 1) m - (i' + 1)) < n`) THEN
  ASM_REWRITE_TAC[]);;
(* The executable object is read from the git-ignored `.bench` tree, which is
 * never committed, so its location is resolved at run time instead of being
 * pinned to this host: `TEKMERION_ROOT` names the repository root, and the
 * default is the repository-relative path below (run from the repository
 * root when the variable is unset). *)
let tekmerion_root =
  match Sys.getenv_opt "TEKMERION_ROOT" with
  | Some root when root <> "" -> root
  | _ -> ".";;
let bignum_madd_object =
  Filename.concat tekmerion_root ".bench/s2n-bignum/x86/generic/bignum_madd.o";;
let bignum_madd_mc = define_from_elf "bignum_madd_mc" bignum_madd_object;;
let bignum_madd_tmc = define_trimmed "bignum_madd_tmc" bignum_madd_mc;;
let BIGNUM_MADD_EXEC = X86_MK_EXEC_RULE bignum_madd_tmc;;
let capture_goal : term =
`!p m n z x y a b c pc.
     ALL (nonoverlapping (z,8 * val p))
         [(word pc,0x8f); (x,8 * val m); (y,8 * val n)]
     ==> ensures x86
          (\s. bytes_loaded s (word pc) (BUTLAST bignum_madd_tmc) /\
               read RIP s = word(pc + 0xa) /\
               C_ARGUMENTS [p; z; m; x; n; y] s /\
               bignum_from_memory(x,val m) s = a /\
               bignum_from_memory(y,val n) s = b /\
               bignum_from_memory(z,val p) s = c)
          (\s. read RIP s = word (pc + 0x84) /\
               bignum_from_memory(z,val p) s = lowdigits (a * b + c) (val p) /\
               (val m + val n <= val p
                ==> 2 EXP (64 * val p) * val(C_RETURN s) +
                    bignum_from_memory(z,val p) s = a * b + c))
          (MAYCHANGE [RIP; R10; R11; R12; R13; R14; R15;
                      RAX; RBP; RBX; RDI; RDX; RSI] ,,
           MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events] ,,
           MAYCHANGE [memory :> bignum(z,val p)])`;;
(* T11.65.6c -- numeric demonstration of the corrected product index.          *)
(* m = n = 2, p = 2 with limbs a = (1,2), b = (3,4): the corrected triangular *)
(* sum and the diagonal both give 3 + 2^64*10; the old `a[(r-n)+k1]` index     *)
(* gives 3 + 2^64*9.  This is a kernel check, not an assertion.               *)
let MADD_INDEX_2X2 = prove
 (`(nsum {r:num | r < 2}
        (\r. 2 EXP (64 * r) *
             nsum {k1 | k1 < MIN (r + 1) 2 - ((r + 1) - 2)}
                  (\k1. bigdigit (3 + 2 EXP 64 * 4) (r - (((r + 1) - 2) + k1)) *
                        bigdigit (1 + 2 EXP 64 * 2) (((r + 1) - 2) + k1)))
    = 3 + 2 EXP 64 * 10) /\
   (nsum {r:num | r < 2}
        (\r. 2 EXP (64 * r) *
             nsum {k1 | k1 < MIN (r + 1) 2 - ((r + 1) - 2)}
                  (\k1. bigdigit (3 + 2 EXP 64 * 4) ((r - 1) - ((r - 2) + k1)) *
                        bigdigit (1 + 2 EXP 64 * 2) ((r - 2) + k1)))
    = 3 + 2 EXP 64 * 9) /\
   (nsum {k:num | k < 2}
        (\k. 2 EXP (64 * k) *
             nsum {i,j | i < 2 /\ j < 2 /\ i + j = k}
                  (\(i,j). bigdigit (1 + 2 EXP 64 * 2) i *
                           bigdigit (3 + 2 EXP 64 * 4) j))
    = 3 + 2 EXP 64 * 10)`,
  let NSUM_2 = prove
   (`!f:num->num. nsum {k | k < 2} f = f 0 + f 1`,
    GEN_TAC THEN
    REWRITE_TAC[ARITH_RULE `!k:num. k < 2 <=> k < SUC 1`;
                ARITH_RULE `!k:num. k < 1 <=> k < SUC 0`;
                NSUM_CLAUSES_NUMSEG_LT] THEN
    REWRITE_TAC[ADD_CLAUSES]) in
  let TRITAC =
    REWRITE_TAC[NSUM_2] THEN
    REWRITE_TAC[ARITH_RULE `MIN (0 + 1) 2 - ((0 + 1) - 2) = 1`;
                ARITH_RULE `MIN (1 + 1) 2 - ((1 + 1) - 2) = 2`;
                ARITH_RULE `!k1:num. k1 < 1 <=> k1 < SUC 0`;
                ARITH_RULE `!k1:num. k1 < 2 <=> k1 < SUC 1`;
                NSUM_CLAUSES_NUMSEG_LT] THEN
    REWRITE_TAC[bigdigit] THEN CONV_TAC NUM_REDUCE_CONV in
  CONJ_TAC THENL
   [ TRITAC ;
     CONJ_TAC THENL
      [ TRITAC ;
        REWRITE_TAC[NSUM_2] THEN
        SUBGOAL_THEN `{i,j | i < 2 /\ j < 2 /\ i + j = 0} = {(0,0):num#num}`
          (fun th -> REWRITE_TAC[th]) THENL
         [ REWRITE_TAC[EXTENSION; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM;
                       IN_INSERT; NOT_IN_EMPTY; PAIR_EQ] THEN ARITH_TAC ; ALL_TAC ] THEN
        SUBGOAL_THEN `{i,j | i < 2 /\ j < 2 /\ i + j = 1} = {(0,1):num#num, (1,0)}`
          (fun th -> REWRITE_TAC[th]) THENL
         [ REWRITE_TAC[EXTENSION; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM;
                       IN_INSERT; NOT_IN_EMPTY; PAIR_EQ] THEN ARITH_TAC ; ALL_TAC ] THEN
        SIMP_TAC[NSUM_SING; NSUM_CLAUSES; FINITE_INSERT; FINITE_EMPTY;
                 IN_INSERT; NOT_IN_EMPTY; ADD_CLAUSES; MULT_CLAUSES; PAIR_EQ;
                 ARITH_RULE `(0:num) = 1 <=> F`; ARITH_RULE `(1:num) = 0 <=> F`] THEN
        REWRITE_TAC[bigdigit] THEN CONV_TAC NUM_REDUCE_CONV ] ] ) ;;
Printf.printf "LM_C_OK\n%!";;
Printf.printf "===MADD_INDEX_2X2_OK corrected=3+2^64*10 old=3+2^64*9 diag=3+2^64*10===\n%!";;
g capture_goal;;
(try e (
(
let bridge_notes_enabled = ref false
in
let LEVELF = prove
 (`!m n s (X:num->num) (Y:num->num).
     nsum {k1 | k1 < (MIN (s + 1) m) - ((s + 1) - n)}
          (\k1. 2 EXP (64 * s) * (X ((s + 1) - n + k1) *
                                  Y (s - ((s + 1) - n + k1))))
     = nsum {i,j | i < m /\ j < n /\ i + j = s}
            (\(i,j). 2 EXP (64 * (i + j)) * (X i * Y j))`,
  REPEAT GEN_TAC THEN
  MATCH_MP_TAC NSUM_EQ_GENERAL_INVERSES THEN
  MAP_EVERY EXISTS_TAC
   [`\k1:num. ((s + 1) - n + k1, s - ((s + 1) - n + k1)):num#num`;
    `\(i:num,j:num). i - ((s + 1) - n)`] THEN
  REWRITE_TAC[FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM; PAIR_EQ] THEN
  CONJ_TAC THENL
   [REPEAT STRIP_TAC THEN ASM_ARITH_TAC;
    X_GEN_TAC `x:num` THEN STRIP_TAC THEN
    REPEAT CONJ_TAC THENL
     [MAP_EVERY EXISTS_TAC [`(s + 1) - n + x`; `s - ((s + 1) - n + x)`] THEN
      ASM_ARITH_TAC;
      ASM_ARITH_TAC;
      SUBGOAL_THEN `((s + 1) - n + x) + s - ((s + 1) - n + x) = s`
       (fun th -> REWRITE_TAC[th]) THEN ASM_ARITH_TAC]])
in
let LEVEL2G = prove
 (`!m n p g.
     nsum {s | s < p}
       (\s. nsum {i,j | i < m /\ j < n /\ i + j = s} (g:num#num->num))
     = nsum {i,j | i < m /\ j < n /\ i + j < p} g`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN
   `nsum {s | s < p}
      (\s. nsum {x | x IN {i,j | i < m /\ j < n /\ i + j < p} /\
                      FST x + SND x = s} g)
    = nsum {i,j | i < m /\ j < n /\ i + j < p} g`
   (fun th -> REWRITE_TAC[GSYM th]) THENL
   [MATCH_MP_TAC NSUM_GROUP THEN CONJ_TAC THENL
     [MATCH_MP_TAC FINITE_SUBSET THEN
      EXISTS_TAC `{i:num | i < m} CROSS {j:num | j < n}` THEN
      REWRITE_TAC[FINITE_CROSS_EQ; FINITE_NUMSEG_LT] THEN
      REWRITE_TAC[SUBSET; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM;
                  IN_CROSS] THEN
      ARITH_TAC;
      REWRITE_TAC[SUBSET; FORALL_IN_IMAGE; FORALL_PAIR_THM;
                  IN_ELIM_PAIR_THM; IN_ELIM_THM] THEN
      REPEAT STRIP_TAC THEN EXISTS_TAC `i + j:num` THEN ASM_ARITH_TAC];
    MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `s:num` THEN
    REWRITE_TAC[IN_ELIM_THM] THEN STRIP_TAC THEN
    SUBGOAL_THEN
     `{i,j | i < m /\ j < n /\ i + j = s} =
      {x | x IN {i,j | i < m /\ j < n /\ i + j < p} /\ FST x + SND x = s}`
     (fun th -> REWRITE_TAC[th]) THENL
     [REWRITE_TAC[EXTENSION; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM]
      THEN ASM_ARITH_TAC;
      REWRITE_TAC[IN_ELIM_THM]]])
in
let REINDEX = prove
 (`!m n p (X:num->num) (Y:num->num).
     nsum {x9 | x9 < p}
       (\x9. 2 EXP (64 * x9) *
             nsum {k1 | k1 < (MIN (x9 + 1) m) - ((x9 + 1) - n)}
                  (\k1. X ((x9 + 1) - n + k1) * Y (x9 - ((x9 + 1) - n + k1))))
     = nsum {i,j | i < m /\ j < n /\ i + j < p}
            (\(i,j). 2 EXP (64 * (i + j)) * (X i * Y j))`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM NSUM_LMUL] THEN
  REWRITE_TAC[LEVELF] THEN
  REWRITE_TAC[LEVEL2G])
in
let PROD2 = prove
 (`!m n (g:num->num->num).
     nsum {i | i < m} (\i. nsum {j | j < n} (\j. g i j)) =
     nsum {i,j | i < m /\ j < n} (\p. g (FST p) (SND p))`,
  REPEAT GEN_TAC THEN
  MP_TAC (ISPECL [`{i:num | i < m}`; `\i:num. {j:num | j < n}`;
                  `g:num->num->num`] NSUM_NSUM_PRODUCT) THEN
  REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM] THEN DISCH_TAC THEN
  ASM_SIMP_TAC[ETA_AX] THEN
  MATCH_MP_TAC NSUM_EQ THEN SIMP_TAC[FORALL_PAIR_THM; FST; SND])
in
let BIGPROD = prove
 (`!m n a b (dA:num->num) (dB:num->num).
     a = nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) /\
     b = nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j)
     ==> a * b =
         nsum {i,j | i < m /\ j < n}
              (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_REWRITE_TAC[] THEN
  REWRITE_TAC[GSYM NSUM_RMUL] THEN REWRITE_TAC[GSYM NSUM_LMUL] THEN
  ABBREV_TAC `g = \i:num j:num.
     (2 EXP (64 * i) * dA i) * (2 EXP (64 * j) * dB j)` THEN
  REWRITE_TAC[PROD2] THEN EXPAND_TAC "g" THEN
  MATCH_MP_TAC NSUM_EQ THEN
  REWRITE_TAC[FORALL_PAIR_THM; IN_ELIM_PAIR_THM; FST; SND] THEN
  MAP_EVERY X_GEN_TAC [`i:num`; `j:num`] THEN REPEAT STRIP_TAC THEN
  REWRITE_TAC[ARITH_RULE `64 * (i + j) = 64 * i + 64 * j`; EXP_ADD] THEN
  ARITH_TAC)
in
let TRUNCEQ = prove
 (`!m n p (dA:num->num) (dB:num->num). m + n <= p ==>
    nsum {i,j | i < m /\ j < n /\ i + j < p}
         (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j)) =
    nsum {i,j | i < m /\ j < n}
         (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
   `{i,j | i < m /\ j < n /\ i + j < p} = {i,j | i < m /\ j < n}`
   (fun th -> REWRITE_TAC[th]) THEN
  REWRITE_TAC[EXTENSION; FORALL_PAIR_THM; IN_ELIM_PAIR_THM] THEN
  ASM_ARITH_TAC)
in
let MOD_NSUM_MOD_PAIR = prove
 (`!s (ff:num#num->num) n.
     FINITE s ==>
     (nsum s ff) MOD n = nsum s (\x. ff x MOD n) MOD n`,
  REPEAT GEN_TAC THEN MATCH_ACCEPT_TAC (SPEC_ALL MOD_NSUM_MOD))
in
let TRUNC_TERM_ZERO = prove
 (`!i j p v. p <= i + j ==>
    (2 EXP (64 * (i + j)) * v) MOD (2 EXP (64 * p)) = 0`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  FIRST_X_ASSUM (MP_TAC o REWRITE_RULE[LE_EXISTS]) THEN
  DISCH_THEN (X_CHOOSE_TAC `q:num`) THEN
  POP_ASSUM SUBST1_TAC THEN
  SUBGOAL_THEN `64 * (p + q) = 64 * p + 64 * q`
   (fun th -> REWRITE_TAC[th]) THENL
   [REWRITE_TAC[LEFT_ADD_DISTRIB];
    REWRITE_TAC[EXP_ADD; GSYM MULT_ASSOC; MOD_MULT]])
in
let TRUNC_SPLIT = prove
 (`!m n p (ff:num#num->num).
     (!i j. i < m /\ j < n /\ ~(i + j < p) ==>
            ff (i,j) MOD (2 EXP (64 * p)) = 0)
     ==> (nsum {i,j | i < m /\ j < n} ff) MOD (2 EXP (64 * p)) =
         (nsum {i,j | i < m /\ j < n /\ i + j < p} ff) MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
   `(nsum {i,j | i < m /\ j < n} ff) MOD (2 EXP (64 * p)) =
    nsum {i,j | i < m /\ j < n} (\x. ff x MOD (2 EXP (64 * p)))
    MOD (2 EXP (64 * p))`
   (fun th -> REWRITE_TAC[th]) THENL
   [MATCH_MP_TAC MOD_NSUM_MOD_PAIR THEN
    MATCH_MP_TAC FINITE_SUBSET THEN
    EXISTS_TAC `{i:num | i < m} CROSS {j:num | j < n}` THEN
    REWRITE_TAC[FINITE_CROSS_EQ; FINITE_NUMSEG_LT] THEN
    REWRITE_TAC[SUBSET; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM;
                IN_CROSS] THEN ARITH_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN
   `(nsum {i,j | i < m /\ j < n /\ i + j < p} ff) MOD (2 EXP (64 * p)) =
    nsum {i,j | i < m /\ j < n /\ i + j < p}
         (\x. ff x MOD (2 EXP (64 * p))) MOD (2 EXP (64 * p))`
   (fun th -> REWRITE_TAC[th]) THENL
   [MATCH_MP_TAC MOD_NSUM_MOD_PAIR THEN
    MATCH_MP_TAC FINITE_SUBSET THEN
    EXISTS_TAC `{i:num | i < m} CROSS {j:num | j < n}` THEN
    REWRITE_TAC[FINITE_CROSS_EQ; FINITE_NUMSEG_LT] THEN
    REWRITE_TAC[SUBSET; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM;
                IN_CROSS] THEN ARITH_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {i,j | i < m /\ j < n} (\x. ff x MOD (2 EXP (64 * p))) =
    nsum {i,j | i < m /\ j < n /\ i + j < p}
         (\x. ff x MOD (2 EXP (64 * p)))`
   (fun th -> REWRITE_TAC[th]) THEN
  MATCH_MP_TAC NSUM_SUPERSET THEN
  REWRITE_TAC[SUBSET; FORALL_PAIR_THM; IN_ELIM_PAIR_THM] THEN
  ONCE_REWRITE_TAC[IMP_CONJ] THEN SIMP_TAC[] THEN
  MAP_EVERY X_GEN_TAC [`i:num`; `j:num`] THEN
  REWRITE_TAC[NOT_LT] THEN REPEAT STRIP_TAC THEN
  FIRST_X_ASSUM (fun th -> MATCH_MP_TAC (SPECL [`i:num`; `j:num`] th)) THEN
  ASM_REWRITE_TAC[NOT_LT])
in
let TRUNCCONG = prove
 (`!m n p (dA:num->num) (dB:num->num).
     nsum {i,j | i < m /\ j < n}
          (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))
     MOD (2 EXP (64 * p)) =
     nsum {i,j | i < m /\ j < n /\ i + j < p}
          (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))
     MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN
  MATCH_MP_TAC (SPEC_ALL TRUNC_SPLIT) THEN
  MAP_EVERY X_GEN_TAC [`i:num`; `j:num`] THEN
  REWRITE_TAC[NOT_LT] THEN REPEAT STRIP_TAC THEN
  MATCH_MP_TAC (SPECL [`i:num`; `j:num`; `p:num`; `(dA i) * (dB j)`]
                 TRUNC_TERM_ZERO) THEN
  ASM_REWRITE_TAC[])
in
let CARRY = prove
 (`!N a b c mem H.
     0 < N /\ a * b < N /\ c < N /\
     N * H + mem = c + a * b /\ mem = (a * b + c) MOD N
     ==> H = (a * b + c) DIV N /\ H < 2`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `mem < N` ASSUME_TAC THENL
   [UNDISCH_TAC `mem = (a * b + c) MOD N` THEN DISCH_THEN SUBST1_TAC THEN
    REWRITE_TAC[MOD_LT_EQ_LT] THEN ASM_ARITH_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN `a * b + c = H * N + mem` ASSUME_TAC THENL
   [UNDISCH_TAC `N * H + mem = c + a * b` THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `(a * b + c) DIV N = H` ASSUME_TAC THENL
   [MP_TAC (ISPECL [`a * b + c`; `N:num`; `H:num`; `mem:num`] DIV_UNIQ) THEN
    ANTS_TAC THENL
     [CONJ_TAC THENL [ASM_METIS_TAC[]; ASM_METIS_TAC[]];
      DISCH_THEN ACCEPT_TAC];
    ALL_TAC] THEN
  CONJ_TAC THENL
   [ASM_METIS_TAC[];
    SUBGOAL_THEN `H * N < 2 * N` ASSUME_TAC THENL
     [UNDISCH_TAC `a * b + c = H * N + mem` THEN
      UNDISCH_TAC `a * b < N` THEN UNDISCH_TAC `c < N` THEN
      UNDISCH_TAC `mem < N` THEN ARITH_TAC;
      ASM_METIS_TAC[LT_MULT_RCANCEL]]])
in
let CARRY_LAST = prove
 (`!N a b c mem h l:num.
     h = 0 /\ N * (2 EXP 64 * h + l) + mem = c + a * b
     ==> N * l + mem = a * b + c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  UNDISCH_TAC `N * (2 EXP 64 * h + l) + mem = c + a * b` THEN
  UNDISCH_TAC `h = 0` THEN DISCH_THEN SUBST1_TAC THEN
  SIMP_TAC[MULT_CLAUSES; ADD_CLAUSES; ARITH_RULE `c + a * b:num = a * b + c`])
in
let EXIT_CARRY = prove
 (`!p a b c mem h l:num.
     0 < p /\ a * b < 2 EXP (64 * p) /\ c < 2 EXP (64 * p) /\
     mem = (a * b + c) MOD (2 EXP (64 * p)) /\
     2 EXP (64 * p) * (2 EXP 64 * h + l) + mem = c + a * b
     ==> h = 0 /\
         l = (a * b + c) DIV (2 EXP (64 * p)) /\
         2 EXP (64 * p) * l + mem = a * b + c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `0 < 2 EXP (64 * p)` ASSUME_TAC THENL
   [REWRITE_TAC[EXP_LT_0] THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `2 EXP 64 * h + l = (a * b + c) DIV (2 EXP (64 * p)) /\
                2 EXP 64 * h + l < 2` ASSUME_TAC THENL
   [MATCH_MP_TAC (ISPECL [`2 EXP (64 * p):num`; `a:num`; `b:num`; `c:num`;
                          `mem:num`; `2 EXP 64 * h + l:num`] CARRY) THEN
    ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN `2 EXP 64 * h + l < 2` ASSUME_TAC THENL
   [FIRST_ASSUM (ACCEPT_TAC o CONJUNCT2); ALL_TAC] THEN
  SUBGOAL_THEN `2 EXP 64 * h + l = (a * b + c) DIV (2 EXP (64 * p))`
    ASSUME_TAC THENL
   [FIRST_ASSUM (ACCEPT_TAC o CONJUNCT1); ALL_TAC] THEN
  SUBGOAL_THEN `h = 0` ASSUME_TAC THENL
   [MP_TAC (ARITH_RULE `2 EXP 64 * h + l < 2 ==> h = 0`) THEN
    DISCH_THEN MATCH_MP_TAC THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN `l = (a * b + c) DIV (2 EXP (64 * p))` ASSUME_TAC THENL
   [UNDISCH_TAC `2 EXP 64 * h + l = (a * b + c) DIV (2 EXP (64 * p))` THEN
    UNDISCH_TAC `h = 0` THEN ARITH_TAC;
    ALL_TAC] THEN
  CONJ_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN
  CONJ_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN
  MATCH_MP_TAC (ISPECL [`2 EXP (64 * p):num`; `a:num`; `b:num`; `c:num`;
                        `mem:num`; `h:num`; `l:num`] CARRY_LAST) THEN
  CONJ_TAC THENL [ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]])
in
let ACC_BOUND_3WORD = prove
 (`!C z N.
     C <= 2 EXP 128 - 1 /\
     z <= 2 EXP 64 - 1 /\
     N <= 2 EXP 64 - 1
     ==> C + z + N * (2 EXP 64 - 1) EXP 2
           <= 2 EXP 192 - 2 * 2 EXP 128 + 4 * 2 EXP 64 - 3 /\
         C + z + N * (2 EXP 64 - 1) EXP 2 < 2 EXP 192`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `N * (2 EXP 64 - 1) EXP 2 <= (2 EXP 64 - 1) * (2 EXP 64 - 1) EXP 2`
   ASSUME_TAC THENL
   [REWRITE_TAC[LE_MULT_RCANCEL] THEN DISJ1_TAC THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN
   `C + z + N * (2 EXP 64 - 1) EXP 2
    <= (2 EXP 128 - 1) + (2 EXP 64 - 1) +
       (2 EXP 64 - 1) * (2 EXP 64 - 1) EXP 2`
   ASSUME_TAC THENL
   [MATCH_MP_TAC LE_ADD2 THEN CONJ_TAC THENL
     [ASM_REWRITE_TAC[];
      MATCH_MP_TAC LE_ADD2 THEN CONJ_TAC THENL
       [ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]]];
    ALL_TAC] THEN
  CONJ_TAC THENL
   [MATCH_MP_TAC LE_TRANS THEN
    EXISTS_TAC `(2 EXP 128 - 1) + (2 EXP 64 - 1) +
                (2 EXP 64 - 1) * (2 EXP 64 - 1) EXP 2` THEN
    CONJ_TAC THENL [ASM_REWRITE_TAC[]; CONV_TAC NUM_REDUCE_CONV];
    MATCH_MP_TAC LET_TRANS THEN
    EXISTS_TAC `(2 EXP 128 - 1) + (2 EXP 64 - 1) +
                (2 EXP 64 - 1) * (2 EXP 64 - 1) EXP 2` THEN
    CONJ_TAC THENL [ASM_REWRITE_TAC[]; CONV_TAC NUM_REDUCE_CONV]])
in
let DIAG_TRUNC = prove
 (`!m n p (dA:num->num) (dB:num->num).
     nsum {k | k < p}
          (\k. 2 EXP (64 * k) *
               nsum {i,j | i < m /\ j < n /\ i + j = k}
                    (\(i,j). dA i * dB j))
     = nsum {i,j | i < m /\ j < n /\ i + j < p}
            (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN
   `!k. 2 EXP (64 * k) *
        nsum {i,j | i < m /\ j < n /\ i + j = k}
             (\(i,j). dA i * dB j)
        = nsum {i,j | i < m /\ j < n /\ i + j = k}
               (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`
   (fun th -> REWRITE_TAC[th]) THENL
   [GEN_TAC THEN
    GEN_REWRITE_TAC LAND_CONV [GSYM NSUM_LMUL] THEN
    MATCH_MP_TAC NSUM_EQ THEN
    REWRITE_TAC[FORALL_PAIR_THM; IN_ELIM_PAIR_THM; BETA_THM] THEN
    MAP_EVERY X_GEN_TAC [`i:num`; `j:num`] THEN
    REWRITE_TAC[IN_ELIM_THM] THEN STRIP_TAC THEN
    SUBGOAL_THEN `64 * k = 64 * (i + j)` (fun th -> REWRITE_TAC[th]) THEN
    ASM_ARITH_TAC;
    MATCH_ACCEPT_TAC (SPEC_ALL LEVEL2G)])
in
let CONV_TRUNC = prove
 (`!m n p (dA:num->num) (dB:num->num).
     nsum {k | k < p}
          (\k. 2 EXP (64 * k) *
               nsum {i,j | i < m /\ j < n /\ i + j = k}
                    (\(i,j). dA i * dB j))
     MOD (2 EXP (64 * p)) =
     (nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) *
      nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j))
     MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN
   `nsum {k | k < p}
          (\k. 2 EXP (64 * k) *
               nsum {i,j | i < m /\ j < n /\ i + j = k}
                    (\(i,j). dA i * dB j))
    = nsum {i,j | i < m /\ j < n /\ i + j < p}
           (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`
   SUBST1_TAC THENL
   [MATCH_ACCEPT_TAC (SPEC_ALL DIAG_TRUNC); ALL_TAC] THEN
  SUBGOAL_THEN
   `(nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i)) *
    (nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j))
    = nsum {i,j | i < m /\ j < n}
           (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`
   ASSUME_TAC THENL
   [MATCH_MP_TAC (SPEC_ALL BIGPROD) THEN REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {i,j | i < m /\ j < n}
         (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))
    MOD (2 EXP (64 * p)) =
    nsum {i,j | i < m /\ j < n /\ i + j < p}
         (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))
    MOD (2 EXP (64 * p))`
   ASSUME_TAC THENL
   [MATCH_ACCEPT_TAC (SPEC_ALL TRUNCCONG); ALL_TAC] THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC
   `nsum {i,j | i < m /\ j < n}
         (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))
    MOD (2 EXP (64 * p))` THEN
  CONJ_TAC THENL [ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]])
in
let CONV_TRUNC_ADD = prove
 (`!m n p Z (dA:num->num) (dB:num->num).
     (nsum {k | k < p}
           (\k. 2 EXP (64 * k) *
                nsum {i,j | i < m /\ j < n /\ i + j = k}
                     (\(i,j). dA i * dB j)) + Z)
     MOD (2 EXP (64 * p)) =
     ((nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) *
       nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j)) + Z)
     MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN
  ONCE_REWRITE_TAC[GSYM MOD_ADD_MOD] THEN
  REWRITE_TAC[CONV_TRUNC])
in
let CARRY_TERM = prove
 (`!S a b Z p.
     S = a * b /\
     Z + S < 2 * 2 EXP (64 * p)
     ==>
     (Z + S) DIV (2 EXP (64 * p)) < 2 /\
     ((Z + S) DIV (2 EXP (64 * p))) DIV (2 EXP 64) = 0 /\
     ((Z + S) DIV (2 EXP (64 * p))) MOD (2 EXP 64) =
       (Z + S) DIV (2 EXP (64 * p)) /\
     Z + S =
       ((Z + S) DIV (2 EXP (64 * p))) * (2 EXP (64 * p)) +
       ((Z + S) MOD (2 EXP (64 * p))) /\
     lowdigits (Z + S) p = (Z + S) MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `~(2 EXP (64 * p) = 0)` ASSUME_TAC THENL
   [REWRITE_TAC[EXP_EQ_0] THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `(Z + S) DIV (2 EXP (64 * p)) < 2` ASSUME_TAC THENL
   [MP_TAC (ISPECL [`2 EXP (64 * p)`; `Z + S`; `2`] RDIV_LT_EQ) THEN
    ANTS_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN
    DISCH_THEN (fun th -> REWRITE_TAC[th]) THEN
    ONCE_REWRITE_TAC[MULT_SYM] THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN `(Z + S) DIV (2 EXP (64 * p)) < 2 EXP 64` ASSUME_TAC THENL
   [MATCH_MP_TAC LTE_TRANS THEN EXISTS_TAC `2` THEN
    CONJ_TAC THENL [ASM_REWRITE_TAC[]; CONV_TAC NUM_REDUCE_CONV];
    ALL_TAC] THEN
  REPEAT CONJ_TAC THENL
   [ASM_REWRITE_TAC[];
    MATCH_MP_TAC DIV_LT THEN ASM_REWRITE_TAC[];
    MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[];
    MP_TAC (ISPECL [`Z + S`; `2 EXP (64 * p)`] DIVISION) THEN
    ASM_REWRITE_TAC[] THEN DISCH_THEN (ACCEPT_TAC o CONJUNCT1);
    REWRITE_TAC[lowdigits] THEN REFL_TAC])
in
let BRIDGE_POS = prove
 (`!m n p c (dA:num->num) (dB:num->num).
     (nsum {k | k < p}
           (\k. 2 EXP (64 * k) *
                nsum {i,j | i < m /\ j < n /\ i + j = k}
                     (\(i,j). dA i * dB j)) + c)
     MOD (2 EXP (64 * p)) =
     lowdigits
       ((nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) *
         nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j)) + c) p`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[lowdigits] THEN
  MATCH_ACCEPT_TAC (SPEC_ALL CONV_TRUNC_ADD))
in
let EXP2_LE = prove
 (`!A B:num. A <= B ==> 2 EXP A <= 2 EXP B`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[LE_EXP] THEN
  COND_CASES_TAC THENL
   [POP_ASSUM MP_TAC THEN ARITH_TAC;
    DISJ2_TAC THEN ASM_REWRITE_TAC[]])
in
let PROD_BOUND = prove
 (`!a b m n p:num.
     a < 2 EXP (64*m) /\ b < 2 EXP (64*n) /\ m + n <= p
     ==> a * b < 2 EXP (64*p)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC LTE_TRANS THEN
  EXISTS_TAC `2 EXP (64*m) * 2 EXP (64*n)` THEN CONJ_TAC THENL
   [MATCH_MP_TAC LT_MULT2 THEN ASM_REWRITE_TAC[];
    REWRITE_TAC[GSYM EXP_ADD] THEN
    MATCH_MP_TAC EXP2_LE THEN
    UNDISCH_TAC `m + n <= p` THEN ARITH_TAC])
in
let EXIT_CARRY_S = prove
 (`!p a b c S mem h l:num.
     0 < p /\ a*b < 2 EXP(64*p) /\ c < 2 EXP(64*p) /\ S = a*b /\
     mem = (a*b+c) MOD 2 EXP(64*p) /\
     2 EXP(64*p)*(2 EXP 64*h + l) + mem = c + S
     ==> 2 EXP(64*p) * l + mem = a*b + c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBST_ALL_TAC (ASSUME `S = a*b:num`) THEN
  MP_TAC (ISPECL [`p:num`;`a:num`;`b:num`;`c:num`;`mem:num`;`h:num`;`l:num`] EXIT_CARRY) THEN
  ASM_REWRITE_TAC[] THEN
  DISCH_THEN (REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  ASM_REWRITE_TAC[])
in
let CONJ1 = prove
 (`!N c S V mem:num.
     mem < N /\ N * V + mem = c + S
     ==> mem = (S + c) MOD N`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(S + c) MOD N = (N * V + mem) MOD N` SUBST1_TAC THENL
   [ASM_REWRITE_TAC[ADD_SYM]; ALL_TAC] THEN
  ONCE_REWRITE_TAC[MULT_SYM] THEN
  REWRITE_TAC[MOD_MULT_ADD] THEN
  CONV_TAC SYM_CONV THEN
  MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[])
in
let COND_SUB_BRANCH = prove
 (`!U L:num.
     ((U - L = 0) <=> U <= L) /\
     (U <= L ==> U - L = 0) /\
     (L < U ==> 0 < U - L)`,
  REPEAT GEN_TAC THEN ARITH_TAC)
in
let COND_SUB_MINMAX = prove
 (`!k m n:num.
     (((MIN (k + 1) m) - ((k + 1) - n) = 0) <=>
      (MIN (k + 1) m) <= ((k + 1) - n)) /\
     ((MIN (k + 1) m) <= ((k + 1) - n) ==>
      (MIN (k + 1) m) - ((k + 1) - n) = 0) /\
     (((k + 1) - n) < (MIN (k + 1) m) ==>
      0 < (MIN (k + 1) m) - ((k + 1) - n))`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (ISPECL [`MIN (k + 1) m:num`; `(k + 1) - n:num`] COND_SUB_BRANCH))
in
let NSUM_APPEND_ONE = prove
 (`!f:num->num n. nsum {k | k < SUC n} f = nsum {k | k < n} f + f n`,
  REPEAT GEN_TAC THEN REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT])
in
let CONSERV_STORE_FACTOR = prove
 (`!B C C' Zi znew rest D i:num.
     B*C' + znew = C + Zi + D
     ==> B EXP i * (B*C') + (B EXP i*znew + rest) = B EXP i*(C+Zi+D)+rest`,
  REPEAT GEN_TAC THEN DISCH_THEN(fun h ->
    REWRITE_TAC[ADD_ASSOC] THEN REWRITE_TAC[GSYM LEFT_ADD_DISTRIB] THEN
    REWRITE_TAC[h] THEN REWRITE_TAC[ADD_ASSOC]))
in
let CONSERV_CARRY_EXPAND = prove
 (`!B C Zi rest D c S i:num.
     B EXP i*C + (B EXP i*Zi + rest) = c + S
     ==> B EXP i*(C+Zi+D)+rest = c+(S+B EXP i*D)`,
  REPEAT GEN_TAC THEN DISCH_THEN(fun h ->
    REWRITE_TAC[ADD_ASSOC] THEN SUBST1_TAC (GSYM h) THEN
    REWRITE_TAC[LEFT_ADD_DISTRIB; ADD_ASSOC] THEN
    ABBREV_TAC `x = B EXP i * C` THEN ABBREV_TAC `y = B EXP i * Zi` THEN
    ABBREV_TAC `z = B EXP i * D` THEN ARITH_TAC))
in
let NESTED_CONSERVATION = prove
 (`!A B C C' c S D Zi znew rest i:num.
     A = C + Zi + D /\ A = B * C' + znew /\
     B EXP i * C + (B EXP i * Zi + rest) = c + S
     ==> B EXP (i + 1) * C' + (B EXP i * znew + rest) =
         c + (S + B EXP i * D)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `B * C' + znew = C + Zi + D` ASSUME_TAC THENL
   [ASM_MESON_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN `B EXP (i + 1) = B EXP i * B` SUBST1_TAC THENL
   [REWRITE_TAC[EXP_ADD; EXP_1]; ALL_TAC] THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC `B EXP i * (C + Zi + D) + rest` THEN CONJ_TAC THENL
   [REWRITE_TAC[GSYM MULT_ASSOC] THEN
    MATCH_MP_TAC CONSERV_STORE_FACTOR THEN ASM_MESON_TAC[];
    MATCH_MP_TAC CONSERV_CARRY_EXPAND THEN ASM_MESON_TAC[]])
in
let CONSERV_ZERO = prove
 (`!A B C C' c S Zi znew rest i:num.
     A = C + Zi /\ A = B * C' + znew /\
     B EXP i * C + (B EXP i * Zi + rest) = c + S
     ==> B EXP (i + 1) * C' + (B EXP i * znew + rest) = c + S`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC `c + (S + B EXP i * (0:num))` THEN CONJ_TAC THENL
   [MATCH_MP_TAC (ISPECL
      [`A:num`; `B:num`; `C:num`; `C':num`; `c:num`; `S:num`; `0:num`;
       `Zi:num`; `znew:num`; `rest:num`; `i:num`] NESTED_CONSERVATION) THEN
    ASM_MESON_TAC[ADD_CLAUSES; MULT_CLAUSES];
    REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES]])
in
(* T11.65.6j (XCII.398): the terminating store/carry conservation.           *)
(*                                                                           *)
(* The inner-exit residual (C1, TSIZE 661 pre-rewrite / TSIZE 805 after the   *)
(* store-frame rewrite) is exactly this linear identity, once the c4 lane is  *)
(* zero (`Cq = 0`), the accumulator at the exit satisfies the pass relation   *)
(* (a13 + B*a14 + B2*a15 + B3*Cq = B*h0 + l0 + P), the stored limb obeys the *)
(* decode carry (a4 + a13 = a5 + B*d1), the two `adc` shifts obey their       *)
(* carries (a14 + d1 = a13b + B*d2, a15 + d2 = a14b, the last being the      *)
(* no-top-overflow form), the destination partitions before/after the store   *)
(* (mp = W*a4 + Rr, ms = W*a5 + Rr), the outer invariant at i holds          *)
(* (W*(B*h0+l0) + mp + B3*Cc = cc + Si) and the partial sums extend          *)
(* (Ss = Si + W*P).  With B = 2^64, B2 = B^2, B3 = B^3, W = B^i, this is the *)
(* closed form of `NESTED_CONSERVATION` for the x86 exit.                     *)
(*                                                                           *)
(* Termination: `NUM_RING` is a finite polynomial normaliser over the        *)
(* natural semiring (grobner.ml `RING_AND_IDEAL_CONV`).  It rewrites the goal *)
(* once to a normal form and never consults the hypothesis list as a rewrite  *)
(* set, so there is no rewrite/recursion cycle (the failure mode of the old   *)
(* `NESTED_CONSERVATION` carrier path, which applies `ASM_REWRITE_TAC`/        *)
(* `REPEAT CONJ_TAC` to the full 305-hypothesis context).  The variables are  *)
(* opaque atoms; `W` absorbs `B^i` so no symbolic exponent is normalised.     *)
let MADD_EXIT_STORE_CONSERVATION = prove
 (`!B B2 B3 W Cq P h0 l0 a13 a14 a15 d1 d2 a13b a14b a4 a5 Rr mp ms
     Cc Si Ss cc:num.
     B = 2 EXP 64 /\ B2 = B*B /\ B3 = B2*B /\
     a13 + B*a14 + B2*a15 + B3*Cq = B*h0 + l0 + P /\
     Cq = 0 /\
     W*(B*h0 + l0) + mp + B3*Cc = cc + Si /\
     Ss = Si + W*P /\
     a4 + a13 = a5 + B*d1 /\
     a14 + d1 = a13b + B*d2 /\
     a15 + d2 = a14b /\
     mp = W*a4 + Rr /\
     ms = W*a5 + Rr
     ==> (W*B)*(B*a14b + a13b) + ms + B3*Cc = cc + Ss`,
  REPEAT GEN_TAC THEN MATCH_ACCEPT_TAC (NUM_RING
   `(B:num) = 2 EXP 64 /\ B2 = B*B /\ B3 = B2*B /\
     a13 + B*a14 + B2*a15 + B3*Cq = B*h0 + l0 + P /\
     Cq = 0 /\
     W*(B*h0 + l0) + mp + B3*Cc = cc + Si /\
     Ss = Si + W*P /\
     a4 + a13 = a5 + B*d1 /\
     a14 + d1 = a13b + B*d2 /\
     a15 + d2 = a14b /\
     mp = W*a4 + Rr /\
     ms = W*a5 + Rr
     ==> (W*B)*(B*a14b + a13b) + ms + B3*Cc = cc + Ss`))
in
(* The no-top-overflow side condition.  With the c4 lane zero, the pass      *)
(* relation pins the exit's top accumulator word:  P <= (B-1)^3 (because the  *)
(* pass has at most `m < B` terms, each a `bigdigit` product < B^2) and       *)
(* `B*h0 + l0 <= B^2 - 1`, so `B^2*a15 <= B^3 - 2B^2 + 3B - 2 < B^2*(B-1)`,   *)
(* i.e. `a15 <= B-2`.  This is the `a15 + d2 = a14b` (no `B^3` carry) form    *)
(* the conservation lemma consumes; it is exactly the c4 fourth-word zero at  *)
(* the shift (`carry3 = 0`).                                                  *)
let MADD_EXIT_TOP_BOUND = prove
 (`!a13 a14 a15 h0 l0 P:num.
     a13 + 18446744073709551616*a14 +
     18446744073709551616*18446744073709551616*a15
       = 18446744073709551616*h0 + l0 + P /\
     h0 < 18446744073709551616 /\ l0 < 18446744073709551616 /\
     P <= (18446744073709551616 - 1) EXP 3
     ==> a15 + 1 < 18446744073709551616`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(18446744073709551616 - 1) EXP 3 =
                6277101735386680762814942322444851025767571854389858533375`
   SUBST1_TAC THENL [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
  ASM_ARITH_TAC)
in
let SUM_RECOVER = prove
 (`!ptr (d:num->num) k v (s:x86state).
     (\u:num. val (read (memory :> bytes64 (word_add ptr (word (8 * u)))) s)) = d /\
     read (memory :> bytes (ptr,8 * k)) s = v
     ==> nsum {i | i < k} (\i. 2 EXP (64 * i) * d i) = v`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 (SUBST1_TAC o SYM) (SUBST1_TAC o SYM)) THEN
  REWRITE_TAC[BETA_THM] THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGNUM_FROM_MEMORY; BETA_THM])
in
let SUBBLOCK_CONTAINED = prove
 (`!z:num p i:num.
     i < p
     ==> contained (word_add (word z) (word (8 * i)),8) (word z,8 * p)`,
  REWRITE_TAC[CONTAINED] THEN REPEAT GEN_TAC THEN DISCH_TAC THEN
  X_GEN_TAC `q:num` THEN DISCH_TAC THEN
  EXISTS_TAC `8 * i + q` THEN CONJ_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  REWRITE_TAC[GSYM WORD_ADD; WORD_ADD_ASSOC] THEN AP_TERM_TAC THEN ARITH_TAC)
in
let REGION_SUBBLOCK_CONTAINED = prove
 (`!base:num p k:num.
     k < p
     ==> contained (word_add (word base) (word (8 * k)),8) (word base,8 * p)`,
  REWRITE_TAC[CONTAINED] THEN REPEAT GEN_TAC THEN DISCH_TAC THEN
  X_GEN_TAC `q:num` THEN DISCH_TAC THEN
  EXISTS_TAC `8 * k + q` THEN CONJ_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  REWRITE_TAC[GSYM WORD_ADD; WORD_ADD_ASSOC] THEN AP_TERM_TAC THEN ARITH_TAC)
in
let CONTAINED_SELF = prove
 (`!r:int64#num. contained r r`,
  REWRITE_TAC[CONTAINED; FORALL_PAIR_THM] THEN MESON_TAC[])
in
let SUBBLOCK_NONOVERLAPPING = prove
 (`!regions (a:int64) l (a':int64) l'.
     contained (a',l') (a,l) /\ ALL (nonoverlapping (a,l)) regions
     ==> ALL (nonoverlapping (a',l')) regions`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC ALL_IMP THEN
  EXISTS_TAC `nonoverlapping (a:int64,l)` THEN ASM_REWRITE_TAC[] THEN
  REWRITE_TAC[FORALL_PAIR_THM] THEN
  MAP_EVERY X_GEN_TAC [`b1:int64`; `b2:num`] THEN STRIP_TAC THEN
  MATCH_MP_TAC NONOVERLAPPING_SUBREGIONS THEN
  MAP_EVERY EXISTS_TAC [`a:int64`; `l:num`; `b1:int64`; `b2:num`] THEN
  ASM_REWRITE_TAC[CONTAINED_SELF])
in
let WORD_SUB_WORD = prove
 (`!a b:num. b <= a ==> word_sub (word a:int64) (word b) = word (a - b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word (a - b):int64 = word_sub (word a) (word b)` ASSUME_TAC THENL
   [ASM_SIMP_TAC[WORD_SUB]; ASM_REWRITE_TAC[]])
in
let SUBS_LS_BRIDGE = prove
 (`!u l:int64.
     val u <= val l <=> (~(val l <= val u) \/ word_sub u l = word 0)`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `((word_sub (u:int64) l = word 0) <=> (val u = val l))`
    (fun th -> REWRITE_TAC[th]) THENL
   [REWRITE_TAC[WORD_SUB_EQ_0] THEN MESON_TAC[VAL_EQ]; ALL_TAC] THEN
  ARITH_TAC)
in
let SUBS_LS_STATE = prove
 (`!u l:int64 (s:x86state).
     (read CF s <=> val l <= val u) /\
     (read ZF s <=> word_sub u l = word 0)
     ==> ((~read CF s \/ read ZF s) <=> val u <= val l)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_REWRITE_TAC[] THEN
  MATCH_ACCEPT_TAC (GSYM SUBS_LS_BRIDGE))
in
let SUBS_WRAP_NOT_NATURAL = prove
 (`~(word_sub (word 3:int64) (word 5) = word 0)`,
  REWRITE_TAC[WORD_SUB_EQ_0; GSYM VAL_EQ; VAL_WORD; DIMINDEX_64] THEN
  SUBGOAL_THEN `3 MOD 2 EXP 64 = 3` SUBST1_TAC THENL
   [MATCH_MP_TAC MOD_LT THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `5 MOD 2 EXP 64 = 5` SUBST1_TAC THENL
   [MATCH_MP_TAC MOD_LT THEN ARITH_TAC; ALL_TAC] THEN
  ARITH_TAC)
in
let BIGNUM_FROM_MEMORY_UPDATE_64 = prove
 (`!base:int64 p i znew:num (s:x86state) R.
      i < p /\
      znew < 2 EXP 64 /\
      (!j:num. j < p /\ ~(j = i)
               ==> nonoverlapping (word_add base (word (8 * i)),8)
                                  (word_add base (word (8 * j)),8)) /\
      bignum_from_memory(base,p) s =
        2 EXP (64 * i) *
        val(read (memory :> bytes64 (word_add base (word (8 * i)))) s) + R
      ==> bignum_from_memory(base,p)
            (write (memory :> bytes64 (word_add base (word (8 * i))))
                   (word znew) s) =
          2 EXP (64 * i) * znew + R`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  POP_ASSUM MP_TAC THEN
  ABBREV_TAC `st = write (memory :> bytes64 (word_add base (word (8 * i))))
                         (word znew) s` THEN
  REWRITE_TAC[BIGNUM_FROM_MEMORY] THEN DISCH_TAC THEN
  ABBREV_TAC `f = \i:num. 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s)` THEN
  ABBREV_TAC `f' = \i:num. 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) st)` THEN
  SUBGOAL_THEN `f i = 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s)`
    ASSUME_TAC THENL
   [EXPAND_TAC "f" THEN REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN `nsum {j:num | j < p} f = f i + R`
    (LABEL_TAC "H1") THENL
   [ASM_REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {j:num | j < p} f = f i + nsum ({j:num | j < p} DELETE i) f`
    (LABEL_TAC "D1") THENL
   [CONV_TAC SYM_CONV THEN MATCH_MP_TAC NSUM_DELETE THEN
    REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM] THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {j:num | j < p} f' = f' i + nsum ({j:num | j < p} DELETE i) f'`
    ASSUME_TAC THENL
   [CONV_TAC SYM_CONV THEN MATCH_MP_TAC NSUM_DELETE THEN
    REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM] THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN `f' i = 2 EXP (64 * i) * znew` ASSUME_TAC THENL
   [EXPAND_TAC "f'" THEN EXPAND_TAC "st" THEN REWRITE_TAC[] THEN
    SUBGOAL_THEN `read (memory :> bytes64 (word_add base (word (8 * i))))
        (write (memory :> bytes64 (word_add base (word (8 * i))))
               (word znew) s) = word znew` SUBST1_TAC THENL
     [MATCH_MP_TAC READ_WRITE_VALID_COMPONENT THEN
      CONV_TAC VALID_COMPONENT_CONV;
      ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64]];
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum ({j:num | j < p} DELETE i) f' = nsum ({j:num | j < p} DELETE i) f`
    ASSUME_TAC THENL
   [MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `j:num` THEN
    REWRITE_TAC[IN_DELETE; IN_ELIM_THM] THEN STRIP_TAC THEN
    EXPAND_TAC "f'" THEN EXPAND_TAC "f" THEN EXPAND_TAC "st" THEN
    REWRITE_TAC[] THEN
    AP_TERM_TAC THEN AP_TERM_TAC THEN
    SUBGOAL_THEN `orthogonal_components
        (memory :> bytes64 (word_add base (word (8 * i))))
        (memory :> bytes64 (word_add base (word (8 * j))))`
      ASSUME_TAC THENL
     [MATCH_MP_TAC ORTHOGONAL_COMPONENTS_COMPOSE_RIGHT THEN
      CONJ_TAC THENL [CONV_TAC VALID_COMPONENT_CONV; ALL_TAC] THEN
      REWRITE_TAC[bytes64] THEN
      MATCH_MP_TAC ORTHOGONAL_COMPONENTS_SUB_LEFT THEN
      MATCH_MP_TAC ORTHOGONAL_COMPONENTS_SUB_RIGHT THEN
      REWRITE_TAC[ORTHOGONAL_COMPONENTS_BYTES] THEN
      SUBGOAL_THEN `nonoverlapping ((word_add base (word (8 * i))):int64,8)
                                   ((word_add base (word (8 * j))):int64,8)`
        (MP_TAC o REWRITE_RULE[nonoverlapping]) THENL
       [FIRST_X_ASSUM(MP_TAC o SPEC `j:num`) THEN
        DISCH_THEN MATCH_MP_TAC THEN ASM_REWRITE_TAC[];
        DISCH_TAC THEN ASM_REWRITE_TAC[]];
       ALL_TAC] THEN
    MATCH_MP_TAC READ_WRITE_ORTHOGONAL_COMPONENTS THEN
    ONCE_REWRITE_TAC[ORTHOGONAL_COMPONENTS_SYM] THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  ASM_REWRITE_TAC[] THEN
  SUBGOAL_THEN `f i + nsum ({j:num | j < p} DELETE i) f = f i + R`
    MP_TAC THENL
   [MATCH_MP_TAC EQ_TRANS THEN
    EXISTS_TAC `nsum {j:num | j < p} f` THEN CONJ_TAC THENL
     [REMOVE_THEN "D1" (fun th -> REWRITE_TAC[GSYM th]);
      REMOVE_THEN "H1" ACCEPT_TAC];
    REWRITE_TAC[EQ_ADD_LCANCEL] THEN DISCH_TAC THEN ASM_REWRITE_TAC[]])
in
let WITHIN_ARRAY_NONOVERLAPPING = prove
 (`!base:int64 p i j:num.
     8 * p < 2 EXP 64 /\ i < p /\ j < p /\ ~(i = j)
     ==> nonoverlapping (word_add base (word (8 * i)),8)
                        (word_add base (word (8 * j)),8)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `i < j` THENL
   [SUBGOAL_THEN
     `nonoverlapping ((word (val (base:int64) + 8 * i)):int64,8)
                    ((word (val base + 8 * j)):int64,8)`
      ASSUME_TAC THENL
     [REWRITE_TAC[GSYM NONOVERLAPPING_MODULO; DIMINDEX_64] THEN
      MATCH_MP_TAC NONOVERLAPPING_MODULO_OFFSET_SIMPLE_BOTH THEN
      DISJ1_TAC THEN CONJ_TAC THENL [ASM_ARITH_TAC; ASM_ARITH_TAC];
      ALL_TAC] THEN
    POP_ASSUM MP_TAC THEN REWRITE_TAC[WORD_ADD; WORD_VAL];
    SUBGOAL_THEN
     `nonoverlapping ((word (val (base:int64) + 8 * j)):int64,8)
                    ((word (val base + 8 * i)):int64,8)`
      ASSUME_TAC THENL
     [REWRITE_TAC[GSYM NONOVERLAPPING_MODULO; DIMINDEX_64] THEN
      MATCH_MP_TAC NONOVERLAPPING_MODULO_OFFSET_SIMPLE_BOTH THEN
      DISJ1_TAC THEN CONJ_TAC THENL [ASM_ARITH_TAC; ASM_ARITH_TAC];
      ALL_TAC] THEN
    POP_ASSUM MP_TAC THEN
    REWRITE_TAC[WORD_ADD; WORD_VAL] THEN
    REWRITE_TAC[NONOVERLAPPING_SYM]])
in
let WITHIN_ARRAY_POINTWISE = prove
 (`!base:int64 p i:num.
     8 * p < 2 EXP 64 /\ i < p
     ==> !j:num. j < p /\ ~(j = i) ==>
         nonoverlapping (word_add base (word (8 * i)),8)
                        (word_add base (word (8 * j)),8)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
  ASM_REWRITE_TAC[] THEN ASM_MESON_TAC[])
in
let BIGNUM_FROM_MEMORY_UPDATE_BYTES_64 = prove
 (`!base:int64 p i znew:num (s:x86state) R.
      i < p /\
      znew < 2 EXP 64 /\
      (!j:num. j < p /\ ~(j = i)
               ==> nonoverlapping (word_add base (word (8 * i)),8)
                                  (word_add base (word (8 * j)),8)) /\
      read (memory :> bytes (base,8 * p)) s =
        2 EXP (64 * i) *
        val(read (memory :> bytes64 (word_add base (word (8 * i)))) s) + R
      ==> read (memory :> bytes (base,8 * p))
            (write (memory :> bytes64 (word_add base (word (8 * i))))
                   (word znew) s) =
          2 EXP (64 * i) * znew + R`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `bignum_from_memory(base,p) s =
      2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s) + R`
    ASSUME_TAC THENL
   [REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
  MATCH_MP_TAC BIGNUM_FROM_MEMORY_UPDATE_64 THEN
  REPEAT CONJ_TAC THENL
   [FIRST_ASSUM MATCH_ACCEPT_TAC;
    FIRST_ASSUM MATCH_ACCEPT_TAC;
    FIRST_ASSUM MATCH_ACCEPT_TAC;
    FIRST_ASSUM MATCH_ACCEPT_TAC])
in
let BIGNUM_FROM_MEMORY_POINTWISE_FRAME = prove
 (`!base:int64 p i znew:num (s:x86state) (s':x86state) R.
      i < p /\
      znew < 2 EXP 64 /\
      read (memory :> bytes64 (word_add base (word (8 * i)))) s' = word znew /\
      (!j:num. j < p /\ ~(j = i)
               ==> read (memory :> bytes64 (word_add base (word (8 * j)))) s' =
                   read (memory :> bytes64 (word_add base (word (8 * j)))) s) /\
      read (memory :> bytes (base,8 * p)) s =
        2 EXP (64 * i) *
        val(read (memory :> bytes64 (word_add base (word (8 * i)))) s) + R
      ==> read (memory :> bytes (base,8 * p)) s' =
          2 EXP (64 * i) * znew + R`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  POP_ASSUM MP_TAC THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGNUM_FROM_MEMORY] THEN
  DISCH_TAC THEN
  ABBREV_TAC `f = \i:num. 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s)` THEN
  ABBREV_TAC `f' = \i:num. 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s')` THEN
  SUBGOAL_THEN `f i = 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s)`
    ASSUME_TAC THENL
   [EXPAND_TAC "f" THEN REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN `nsum {j:num | j < p} f = f i + R`
    (LABEL_TAC "H1") THENL
   [ASM_REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {j:num | j < p} f = f i + nsum ({j:num | j < p} DELETE i) f`
    (LABEL_TAC "D1") THENL
   [CONV_TAC SYM_CONV THEN MATCH_MP_TAC NSUM_DELETE THEN
    REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM; AND_CLAUSES] THEN
    FIRST_ASSUM MATCH_ACCEPT_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN `nsum ({j:num | j < p} DELETE i) f = R` ASSUME_TAC THENL
   [SUBGOAL_THEN `f i + nsum ({j:num | j < p} DELETE i) f = f i + R` MP_TAC
      THENL
     [MATCH_MP_TAC EQ_TRANS THEN
      EXISTS_TAC `nsum {j:num | j < p} f` THEN CONJ_TAC THENL
       [ONCE_REWRITE_TAC[EQ_SYM_EQ] THEN REMOVE_THEN "D1" MATCH_ACCEPT_TAC;
        REMOVE_THEN "H1" MATCH_ACCEPT_TAC];
      REWRITE_TAC[EQ_ADD_LCANCEL] THEN DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC];
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {j:num | j < p} f' = f' i + nsum ({j:num | j < p} DELETE i) f'`
    ASSUME_TAC THENL
   [CONV_TAC SYM_CONV THEN MATCH_MP_TAC NSUM_DELETE THEN
    REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM; AND_CLAUSES] THEN
    FIRST_ASSUM MATCH_ACCEPT_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN `f' i = 2 EXP (64 * i) * znew` ASSUME_TAC THENL
   [EXPAND_TAC "f'" THEN REWRITE_TAC[] THEN
    ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64];
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum ({j:num | j < p} DELETE i) f' = nsum ({j:num | j < p} DELETE i) f`
    ASSUME_TAC THENL
   [MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `j:num` THEN
    REWRITE_TAC[IN_DELETE; IN_ELIM_THM] THEN STRIP_TAC THEN
    EXPAND_TAC "f'" THEN EXPAND_TAC "f" THEN REWRITE_TAC[] THEN
    AP_TERM_TAC THEN AP_TERM_TAC THEN
    FIRST_X_ASSUM(MP_TAC o SPEC `j:num`) THEN
    DISCH_THEN MATCH_MP_TAC THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  ASM_REWRITE_TAC[])
in
(* T11.65.6b -- discharge the `c4` prefix from the definition + range bound.   *)
(* `C4_PREFIX_INDEX`: at any product position `t` inside a pass (t < N_r, with  *)
(* N_r = (MIN (r+1) m) - ((r+1) - n)), the fourth word is zero.  Proof: the     *)
(* accumulator window is `C + z + (t+1)*(2^64-1)^2` with `C = 2^128-1`,         *)
(* `z = 2^64-1`, and `t+1 <= N_r <= m < 2^64`, so `ACC_BOUND_3WORD` gives it    *)
(* is `< 2^192`; `c4 t` is that window divided by `2^192`, hence 0 (`DIV_LT`).  *)
(* This is the range certificate `X86_MADD_C4_ZERO_FROM_RANGE` encodes.        *)
let C4_PREFIX_INDEX = prove
 (`!m n r t. m < 2 EXP 64 /\
             t < (MIN (r + 1) m) - ((r + 1) - n)
             ==> c4 t = 0`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  REWRITE_TAC[c4] THEN
  MATCH_MP_TAC DIV_LT THEN
  MATCH_MP_TAC (GEN_ALL (MATCH_MP (TAUT `(p ==> q /\ r) ==> (p ==> r)`)
                                  (SPEC_ALL ACC_BOUND_3WORD))) THEN
  REPEAT CONJ_TAC THENL
   [ ARITH_TAC ;
     ARITH_TAC ;
     SUBGOAL_THEN `MIN (r + 1) m <= m` ASSUME_TAC THENL
      [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `(MIN (r + 1) m) - ((r + 1) - n) <= m` ASSUME_TAC THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_ARITH_TAC ]) in
(* The weighted double sum over all passes vanishes, from `C4_PREFIX_INDEX`.   *)
let C4_OVERFLOW_ZERO_X86 = prove
 (`!m n p. m < 2 EXP 64
      ==> 2 EXP (3 * 64) *
          nsum {r | r < p} (\r. 2 EXP (64 * r) *
            nsum {k | k < (MIN (r + 1) m) - ((r + 1) - n)} (\k. c4 k)) = 0`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
   `nsum {r | r < p} (\r. 2 EXP (64 * r) *
        nsum {k | k < (MIN (r + 1) m) - ((r + 1) - n)} (\k. c4 k)) = 0`
   (fun th -> REWRITE_TAC[th]) THENL
   [ MATCH_MP_TAC NSUM_EQ_0 THEN
     X_GEN_TAC `rr:num` THEN REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN
     SUBGOAL_THEN
      `nsum {k:num | k < (MIN (rr + 1) m) - ((rr + 1) - n)} (\k. c4 k) = 0`
      SUBST1_TAC THENL
      [ MATCH_MP_TAC NSUM_EQ_0 THEN
        X_GEN_TAC `kk:num` THEN REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN
        MATCH_MP_TAC (ISPECL [`m:num`; `n:num`; `rr:num`; `kk:num`] C4_PREFIX_INDEX) THEN
        ASM_REWRITE_TAC[] ;
        REWRITE_TAC[MULT_CLAUSES] ] ;
     REWRITE_TAC[MULT_CLAUSES] ]) in
(* T11.65.6k (XCII.399): terminating premise lemmas for the x86 inner exit.   *)
(* The exit conservation is now discharged by the finite `NUM_RING` lemma      *)
(* MADD_EXIT_STORE_CONSERVATION.  Its five premise groups are supplied from   *)
(* the decoded state, not assumed:                                             *)
(*   (1) the exit accumulator (PADOWN Q at s0) with the c4 lane zero;         *)
(*   (2) the outer invariant at i (s1);                                        *)
(*   (3) the store/shift carries from ACCUMULATE_ADD / ACCUMULATE_ADC_0 and    *)
(*       the no-top-overflow bound (MADD_EXIT_TOP_BOUND_X + MADD_EXIT_SUM_BOUND); *)
(*   (4) the pre/post memory partitions;                                       *)
(*   (5) the pass split (already applied by NSUM_APPEND_ONE above).            *)
let EXP_SUC_RIGHT = prove
 (`!x n. x EXP SUC n = (x EXP n) * x`,
  REPEAT GEN_TAC THEN REWRITE_TAC[CONJUNCT2 EXP] THEN
  MATCH_ACCEPT_TAC (ISPECL [`x:num`; `x EXP n`] MULT_SYM)) in
let BITVAL_CONG = prove
 (`!a b:bool. (a <=> b) ==> bitval a = bitval b`,
  REPEAT GEN_TAC THEN REWRITE_TAC[bitval] THEN
  ASM_CASES_TAC `a:bool` THEN ASM_CASES_TAC `b:bool` THEN
  ASM_REWRITE_TAC[]) in
(* group (3), store: the decoded `add %r13,(%rsi)` leaves a4+a13 = a5 + B*d1. *)
let MADD_STORE_CARRY = prove
 (`!B (x:int64) (y:int64) z:num b:bool.
     B = 2 EXP 64 /\ z = val(word_add x y) /\ (b <=> (B <= val x + val y))
     ==> val x + val y = z + B * bitval b`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBST_ALL_TAC (ASSUME `(B:num) = 2 EXP 64`) THEN
  SUBST_ALL_TAC (ASSUME `z = val (word_add (x:int64) (y:int64))`) THEN
  SUBGOAL_THEN `bitval (b:bool) = bitval (2 EXP 64 <= val (x:int64) + val (y:int64))`
    SUBST1_TAC THENL
   [ MATCH_MP_TAC BITVAL_CONG THEN
     MATCH_ACCEPT_TAC (ASSUME `(b:bool) <=> (2 EXP 64 <= val (x:int64) + val (y:int64))`) ;
     ALL_TAC ] THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC `2 EXP 64 * bitval (2 EXP 64 <= val (x:int64) + val (y:int64)) +
              val (word_add (x:int64) (y:int64))` THEN
  CONJ_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL [`x:int64`; `y:int64`] ACCUMULATE_ADD) ;
     MATCH_ACCEPT_TAC (ISPECL
       [`2 EXP 64 * bitval (2 EXP 64 <= val (x:int64) + val (y:int64))`;
        `val (word_add (x:int64) (y:int64))`] ADD_SYM) ]) in
(* group (3), first shift: the decoded `adc $0,%r14` leaves a14+d1 = a13b+B*d2. *)
let MADD_SHIFT_CARRY = prove
 (`!B (x:int64) b c:bool z:num.
     B = 2 EXP 64 /\ z = val(word_add x (word(bitval b))) /\
     (c <=> (B <= val x + bitval b))
     ==> val x + bitval b = z + B * bitval c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBST_ALL_TAC (ASSUME `(B:num) = 2 EXP 64`) THEN
  SUBST_ALL_TAC (ASSUME `z = val (word_add (x:int64) (word (bitval b)))`) THEN
  SUBGOAL_THEN `bitval (c:bool) = bitval (2 EXP 64 <= val (x:int64) + bitval b)`
    SUBST1_TAC THENL
   [ MATCH_MP_TAC BITVAL_CONG THEN MATCH_ACCEPT_TAC (ASSUME `(c:bool) <=> (2 EXP 64 <= val (x:int64) + bitval b)`) ;
     ALL_TAC ] THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC `2 EXP 64 * bitval (2 EXP 64 <= val (x:int64) + bitval b) +
              val (word_add x (word (bitval b)))` THEN
  CONJ_TAC THENL
   [ MATCH_ACCEPT_TAC (REWRITE_RULE[VAL_WORD_BITVAL]
       (ISPECL [`b:bool`; `x:int64`] ACCUMULATE_ADC_0)) ;
     MATCH_ACCEPT_TAC (ISPECL
       [`2 EXP 64 * bitval (2 EXP 64 <= val (x:int64) + bitval b)`;
        `val (word_add (x:int64) (word (bitval b)))`] ADD_SYM) ]) in
(* group (3), second shift: `adc $0,%r15` has no top carry (the top bound).    *)
let MADD_SHIFT_NO_TOP = prove
 (`!B (x:int64) b:bool z:num.
     B = 2 EXP 64 /\ z = val(word_add x (word(bitval b))) /\
     ~(B <= val x + bitval b)
     ==> val x + bitval b = z`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBST_ALL_TAC (ASSUME `(B:num) = 2 EXP 64`) THEN
  SUBST_ALL_TAC (ASSUME `z = val (word_add (x:int64) (word (bitval b)))`) THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC `2 EXP 64 * bitval (2 EXP 64 <= val (x:int64) + bitval b) +
              val (word_add x (word (bitval b)))` THEN
  CONJ_TAC THENL
   [ MATCH_ACCEPT_TAC (REWRITE_RULE[VAL_WORD_BITVAL]
       (ISPECL [`b:bool`; `x:int64`] ACCUMULATE_ADC_0)) ;
     SUBGOAL_THEN `bitval (2 EXP 64 <= val (x:int64) + bitval b) = 0`
       SUBST1_TAC THENL
      [ REWRITE_TAC[BITVAL_EQ_0] THEN
        MATCH_ACCEPT_TAC (ASSUME `~(2 EXP 64 <= val (x:int64) + bitval b)`) ;
        REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES] ] ]) in
(* group (3), top bound in the B*B form the decoded accumulator produces.      *)
let MADD_EXIT_TOP_BOUND_X = prove
 (`!B a13 a14 a15 h0 l0 P:num.
     B = 2 EXP 64 /\
     a13 + B*a14 + (B*B)*a15 = B*h0 + l0 + P /\
     h0 < B /\ l0 < B /\ P <= (B - 1) EXP 3
     ==> a15 + 1 < B`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBST_ALL_TAC (ASSUME `(B:num) = 2 EXP 64`) THEN
  SUBGOAL_THEN `2 EXP 64 = 18446744073709551616` ASSUME_TAC THENL
   [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
  SUBST_ALL_TAC (ASSUME `2 EXP 64 = 18446744073709551616`) THEN
  SUBGOAL_THEN
   `18446744073709551616 * 18446744073709551616 =
    340282366920938463463374607431768211456` ASSUME_TAC THENL
   [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
  SUBST_ALL_TAC (ASSUME
   `18446744073709551616 * 18446744073709551616 =
    340282366920938463463374607431768211456`) THEN
  SUBGOAL_THEN
   `(18446744073709551616 - 1) EXP 3 =
    6277101735386680762814942322444851025767571854389858533375` ASSUME_TAC THENL
   [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
  SUBST_ALL_TAC (ASSUME
   `(18446744073709551616 - 1) EXP 3 =
    6277101735386680762814942322444851025767571854389858533375` ) THEN
  ASM_ARITH_TAC) in
(* group (3), the exit pass sum bound  P <= (B-1)^3.                           *)
let MADD_EXIT_SUM_BOUND = prove
 (`!a b m n i:num.
     m < 2 EXP 64
     ==> nsum {k | k < (MIN (SUC i) m) - (SUC i - n)}
              (\k. bigdigit b (i - (SUC i - n + k)) *
                   bigdigit a (SUC i - n + k))
         <= (18446744073709551616 - 1) EXP 3`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
   `(18446744073709551616 - 1) EXP 3 =
    (2 EXP 64 - 1) * ((2 EXP 64 - 1) * (2 EXP 64 - 1))` SUBST1_TAC THENL
   [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
  MATCH_MP_TAC LE_TRANS THEN
  EXISTS_TAC `(MIN (SUC i) m - (SUC i - n)) *
              ((2 EXP 64 - 1) * (2 EXP 64 - 1))` THEN
  CONJ_TAC THENL
   [ MATCH_MP_TAC LE_TRANS THEN
     EXISTS_TAC `nsum {k | k < (MIN (SUC i) m) - (SUC i - n)}
                      (\k. (2 EXP 64 - 1) * (2 EXP 64 - 1))` THEN
     CONJ_TAC THENL
      [ MATCH_MP_TAC NSUM_LE THEN
        REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM] THEN
        X_GEN_TAC `k:num` THEN DISCH_TAC THEN
        MATCH_MP_TAC LE_MULT2 THEN CONJ_TAC THENL
         [ MP_TAC (ISPECL [`b:num`; `i - (SUC i - n + k)`] BIGDIGIT_BOUND) THEN
           ARITH_TAC ;
           MP_TAC (ISPECL [`a:num`; `SUC i - n + k`] BIGDIGIT_BOUND) THEN
           ARITH_TAC ] ;
        SIMP_TAC[LE_REFL; NSUM_CONST; FINITE_NUMSEG_LT; CARD_NUMSEG_LT] ] ;
     REWRITE_TAC[LE_MULT_RCANCEL] THEN DISJ1_TAC THEN
     SUBGOAL_THEN `MIN (SUC i) m - (SUC i - n) <= m` ASSUME_TAC THENL
      [ MATCH_MP_TAC LE_TRANS THEN EXISTS_TAC `MIN (SUC i) m` THEN
        CONJ_TAC THENL
         [ ARITH_TAC ;
           REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ARITH_TAC ] ;
        ALL_TAC ] THEN
     UNDISCH_TAC `MIN (SUC i) m - (SUC i - n) <= m` THEN
     UNDISCH_TAC `m < 2 EXP 64` THEN
     SUBGOAL_THEN `2 EXP 64 = 18446744073709551616` SUBST1_TAC THENL
      [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN ARITH_TAC ]) in

(fun g ->
  try
    ((let BIGNUM_MADD_EXEC = X86_MK_CORE_EXEC_RULE bignum_madd_tmc in
W64_GEN_TAC `p:num` THEN W64_GEN_TAC `m:num` THEN W64_GEN_TAC `n:num` THEN W64_GEN_TAC `z:num` THEN W64_GEN_TAC `x:num` THEN W64_GEN_TAC `y:num` THEN X_GEN_TAC `a:num` THEN X_GEN_TAC `b:num` THEN X_GEN_TAC `c:num` THEN X_GEN_TAC `pc:num` THEN REWRITE_TAC[NONOVERLAPPING_CLAUSES] THEN REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; fst BIGNUM_MADD_EXEC] THEN DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN (fun g -> Printf.printf "PRE_CASES\n%!"; flush stdout; ALL_TAC g) THEN ASM_CASES_TAC `p:num = 0` THENL [ (fun g -> Printf.printf "PZERO\n%!"; flush stdout; ALL_TAC g) THEN X86_SIM_TAC BIGNUM_MADD_EXEC (1--4) THEN REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN RULE_ASSUM_TAC(REWRITE_RULE[GSYM BIGNUM_FROM_MEMORY_BYTES]) THEN ASM_SIMP_TAC[LE; ADD_EQ_0; BIGNUM_FROM_MEMORY_TRIVIAL; LOWDIGITS_0; VAL_WORD_0; ADD_CLAUSES; MULT_CLAUSES] THEN REPEAT STRIP_TAC THEN SUBST_ALL_TAC (ASSUME `p = 0`) THEN SUBST_ALL_TAC (ASSUME `m = 0`) THEN SUBST_ALL_TAC (ASSUME `n = 0`) THEN RULE_ASSUM_TAC(REWRITE_RULE[BIGNUM_FROM_MEMORY_TRIVIAL]) THEN EVERY_ASSUM (fun th -> if (is_eq (concl th) && (try (fst (dest_eq (concl th)) = `0`) with _ -> false)) then SUBST_ALL_TAC (SYM th) else ALL_TAC) THEN ASM_REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES]; (fun (gm:goal) -> let (hyps,w)=gm in Printf.printf "REACHED_PNEZERO_START TSIZE=%d HYPS=%d\n%!" (probe_tsize w) (List.length hyps); flush stdout; ALL_TAC gm) THEN ENSURES_WHILE_UP_TAC `p:num` `pc + 0x1e` `pc + 0x7c` `\k s. read R10 s = word k /\ read R8 s = word n /\ read R9 s = word y /\ read RCX s = word x /\ read RDI s = word p /\ read RBP s = word m /\ read RSI s = word_add (word z) (word (8 * k)) /\ bignum_from_memory(word y,n) s = b /\ bignum_from_memory(word x,m) s = a /\ 2 EXP (64 * k) * (2 EXP 64*val (read R14 s) + val (read R13 s)) + bignum_from_memory(word z,p) s + 2 EXP (3 * 64)*nsum {r101 | r101 < k} (\r101. 2 EXP (64 * r101) * nsum {k1 | k1 < (MIN (r101 + 1) m) - ((r101 + 1) - n)} (\k1. c4 k1)) = c + nsum {r101 | r101 < k} (\r101. 2 EXP (64 * r101) * nsum {k1 | k1 < (MIN (r101 + 1) m) - ((r101 + 1) - n)} (\k1. (bigdigit b (r101 - (((r101 + 1) - n) + k1)) * bigdigit a (((r101 + 1) - n) + k1)))) /\ c < 2 EXP (64 * p)` THEN ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL [ (* (0) outer initial obligation: the decoded loop head satisfies the frame and carries *) 
(*   the addend bound.  The bound is derived from the specification's entry equation *) 
(*     bignum_from_memory(z,val p) s0 = <addend>       (precondition) *)
(*   by BIGNUM_FROM_MEMORY_BOUND: an n-word bignum is < 2 EXP (64*n), so the addend *) 
(*     c < 2 EXP (64 * p)       (derived, now an invariant conjunct) *)
X86_SIM_TAC BIGNUM_MADD_EXEC (1--7) THEN REWRITE_TAC[VAL_WORD_0; CONJUNCT1 LT; EMPTY_GSPEC; NSUM_CLAUSES; MULT_CLAUSES; EXP; ADD_CLAUSES] THEN ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES]
THEN SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) (s7:x86state) < 2 EXP (64 * p)` ASSUME_TAC THENL
  [REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN MATCH_ACCEPT_TAC (ISPECL [`p:num`; `word z:int64`; `s7:x86state`] BIGNUM_FROM_MEMORY_BOUND); ALL_TAC] THEN
SUBGOAL_THEN `c = read (memory :> bytes (word z,8 * p)) (s7:x86state)` (fun th -> REWRITE_TAC[th]) THENL
  [REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN TRY (CONV_TAC WORD_RULE); X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN GHOST_INTRO_TAC `c0:num` `\s. val (read R15 s)` THEN GHOST_INTRO_TAC `h0:num` `\s. val (read R14 s)` THEN GHOST_INTRO_TAC `l0:num` `\s. val (read R13 s)` THEN (let X86_STEP_KEEP_TAC = fun th sname regs ->
  X86_STEP_TAC th [] sname None
    (fun st ->
       ASSUME_TAC st THEN
       MAP_EVERY (fun r ->
           let th' = AP_TERM (list_mk_icomb "read" [r]) (SYM st) in
           let th'' = CONV_RULE (RAND_CONV (REPEATC COMPONENT_READ_OVER_WRITE_CONV)) th' in
           ASSUME_TAC th'') regs THEN
       STRIP_TAC) in
let X86_VSTEPS_KEEP_TAC = fun th regs snums ->
  MAP_EVERY (fun n -> X86_STEP_KEEP_TAC th ("s" ^ string_of_int n) regs) snums in
let X86_VACCSTEP_KEEP_TAC = fun th aflag s regs ->
  X86_STEP_KEEP_TAC th s regs THEN
  (if aflag then TRY(ACCUMULATE_ARITH_TAC s THEN CLARIFY_TAC) else ALL_TAC) in
(* XCII.185 premises: [region=inner-initial rule=Initialisation component=accumulator transition=prologue]; [region=inner-body rule=Preservation component=accumulator transition=body]; [region=inner-back rule=Preservation component=counter transition=back-edge]; [region=inner-exit rule=Exit component=store-frame transition=store]; [region=inner-exit rule=Exit component=simulation transition=store]; [region=inner-exit rule=Exit component=carriers transition=store]; [region=inner-zero rule=ZeroTrip component=conservation transition=skip] *) (* XCII.161/XCII.167: split the zero-trip pass (N_i = 0) from the inner PADOWN rule *) ASM_CASES_TAC `(MIN (i + 1) m) - ((i + 1) - n):num = 0` THENL [ (* zero-trip: the decoded b.ls skips the inner loop; the epilogue stores; the same conservation with a zero pass contribution (`CONSERV_ZERO`) applies rather than a separate argument *) (* premise identity: region=inner-zero rule=ZeroTrip component=conservation transition=skip *) ((* zero-trip: the decoded `jbe` at object 0x45 is taken when the pass extent
    is zero; the epilogue stores the current accumulated low limb and shifts the
    two carry words.  The conservation is CONSERV_ZERO's shape, instantiated as
    MADD_EXIT_STORE_CONSERVATION with a zero pass contribution (P = 0, Cq = 0,
    a15 = 0); the top-overflow premise is vacuous because `0 + d2 < B`. *)
 let step_val = `val ((word_add ((word i):int64) ((word 1):int64)):int64) = i + 1` in
 SUBGOAL_THEN step_val ASSUME_TAC THENL
  [ REWRITE_TAC[VAL_WORD_ADD] THEN
    SUBGOAL_THEN `val (word i:int64) = i` ASSUME_TAC THENL
     [ REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN
       MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
    SUBGOAL_THEN `i + 1 < 2 EXP 64` ASSUME_TAC THENL
     [ MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i + 1 < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
    ASM_REWRITE_TAC[VAL_WORD_1] THEN MATCH_MP_TAC MOD_LT THEN
    REWRITE_TAC[DIMINDEX_64] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 SUBGOAL_THEN `contained ((word_add (word z) (word (8 * i))):int64,8) ((word z):int64,8 * p)` ASSUME_TAC THENL
  [ MATCH_MP_TAC REGION_SUBBLOCK_CONTAINED THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
 SUBGOAL_THEN `ALL (nonoverlapping ((word_add (word z) (word (8 * i))):int64,8)) [(word pc):int64,143; (word x):int64,8 * m; (word y):int64,8 * n]` (STRIP_ASSUME_TAC o REWRITE_RULE[ALL]) THENL
  [ MATCH_MP_TAC SUBBLOCK_NONOVERLAPPING THEN MAP_EVERY EXISTS_TAC [`(word z):int64`; `8 * p:num`] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
 REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
 X86_VSTEPS_KEEP_TAC BIGNUM_MADD_EXEC [`memory`; `R13`; `R14`; `R15`; `RSI`; `RBP`; `R10`; `CF`] (1--11) THEN
 branch_taken_tac THEN
 X86_VSTEPS_KEEP_TAC BIGNUM_MADD_EXEC [`memory`; `R13`; `R14`; `R15`; `RSI`; `RBP`; `R10`; `CF`] (12--12) THEN
 X86_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s13" [`memory`; `R13`; `R14`; `R15`; `CF`] THEN
 X86_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s14" [`memory`; `R14`; `R15`; `CF`] THEN
 X86_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s15" [`memory`; `R15`; `CF`] THEN
 X86_VSTEPS_KEEP_TAC BIGNUM_MADD_EXEC [`memory`; `R13`; `R14`; `R15`; `RSI`; `CF`] (16--17) THEN
 X86_STEP_KEEP_TAC BIGNUM_MADD_EXEC "s18" [`memory`; `RSI`; `CF`] THEN
 ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[VAL_WORD_SUB_EQ_0] THEN ASM_REWRITE_TAC[] THEN
 report_conj "ZT_CONJ" THEN
 REPEAT CONJ_TAC THENL
  [ CONV_TAC WORD_RULE ;
    CONV_TAC WORD_RULE ;
    (* ---- C2: the conservation, pass P = 0, Cq = 0, a15 = 0 -------------- *)
    let nsum_append_i = prove
     (`!f:num->num n. nsum {k | k < n + 1} f = nsum {k | k < n} f + f n`,
      REPEAT GEN_TAC THEN
      SUBGOAL_THEN `n + 1 = SUC n` SUBST1_TAC THENL
       [ARITH_TAC; REWRITE_TAC[NSUM_APPEND_ONE]]) in
    let scomp sname : tactic = fun (asl,w) ->
      let sv = mk_var(sname,`:x86state`) in
      let th = snd (find (fun (_,t) -> let c = concl t in is_eq c && snd (dest_eq c) = sv) asl) in
      (SUBST1_TAC (SYM th) THEN CONV_TAC (REPEATC COMPONENT_READ_OVER_WRITE_CONV) THEN ASM_REWRITE_TAC[]) (asl,w) in
    let ccsum = `nsum {r101 | r101 < i} (\r101. 2 EXP (64 * r101) * nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)} (\k1. c4 k1))` in
    let sisum = `nsum {r101 | r101 < i} (\r101. 2 EXP (64 * r101) * nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)} (\k1. bigdigit b (r101 - ((r101 + 1) - n + k1)) * bigdigit a ((r101 + 1) - n + k1)))` in
    let psum = `nsum {k1 | k1 < MIN (i + 1) m - ((i + 1) - n)} (\k1. bigdigit b (i - ((i + 1) - n + k1)) * bigdigit a ((i + 1) - n + k1))` in
    let cqsum = `nsum {k1 | k1 < MIN (i + 1) m - ((i + 1) - n)} (\k1. c4 k1)` in
    let wweight = `2 EXP (64 * i)` in
    let ssum = `(nsum {r101 | r101 < i} (\r101. 2 EXP (64 * r101) * nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)} (\k1. bigdigit b (r101 - ((r101 + 1) - n + k1)) * bigdigit a ((r101 + 1) - n + k1)))) + 2 EXP (64 * i) * (nsum {k1 | k1 < MIN (i + 1) m - ((i + 1) - n)} (\k1. bigdigit b (i - ((i + 1) - n + k1)) * bigdigit a ((i + 1) - n + k1)))` in
    (* the pass contributes nothing: both inner index sets are empty *)
    SUBGOAL_THEN (mk_eq(cqsum, `0`)) ASSUME_TAC THENL
     [ REWRITE_TAC[ASSUME `(MIN (i + 1) m) - ((i + 1) - n) = 0`; CONJUNCT1 LT; EMPTY_GSPEC; NSUM_CLAUSES] ;
       ALL_TAC ] THEN
    SUBGOAL_THEN (mk_eq(psum, `0`)) ASSUME_TAC THENL
     [ REWRITE_TAC[ASSUME `(MIN (i + 1) m) - ((i + 1) - n) = 0`; CONJUNCT1 LT; EMPTY_GSPEC; NSUM_CLAUSES] ;
       ALL_TAC ] THEN
    (* split both index sets at the current pass *)
    REWRITE_TAC[nsum_append_i; ASSUME (mk_eq(cqsum, `0`)); MULT_CLAUSES; ADD_CLAUSES] THEN
    (* the accumulator weight at i+1 is W*B *)
    SUBGOAL_THEN `2 EXP (64 * (i + 1)) = (2 EXP (64 * i)) * (2 EXP 64)` SUBST1_TAC THENL
     [ REWRITE_TAC[ARITH_RULE `64 * (i + 1) = 64 * i + 64`; EXP_ADD] ; ALL_TAC ] THEN
    (fun g -> Printf.printf "ZT_MARK_P_CQ\n%!" ; ALL_TAC g) THEN
    (* the pre-store decomposition Z(s12) = B^i * z_i + Rghost *)
    ABBREV_TAC `Rghost = nsum ({j:num | j < p} DELETE i) (\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) (s12:x86state)))` THEN
    SUBGOAL_THEN
     `read (memory :> bytes (word z,8 * p)) s12 =
      2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) + Rghost`
     ASSUME_TAC THENL
     [ MATCH_MP_TAC EQ_TRANS THEN
       EXISTS_TAC `2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) + nsum ({j:num | j < p} DELETE i) (\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s12))` THEN
       CONJ_TAC THENL
       [ REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGNUM_FROM_MEMORY] THEN
         MATCH_MP_TAC EQ_TRANS THEN
         EXISTS_TAC `(\j:num. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s12)) i + nsum ({j:num | j < p} DELETE i) (\j:num. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s12))` THEN
         CONJ_TAC THENL
         [ MATCH_MP_TAC (GSYM NSUM_DELETE) THEN REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM; AND_CLAUSES] THEN ASM_REWRITE_TAC[] ;
           BETA_TAC THEN REWRITE_TAC[] ] ;
         EXPAND_TAC "Rghost" THEN REWRITE_TAC[] ] ;
       ALL_TAC ] THEN
    (fun g -> Printf.printf "ZT_MARK_P_PRE\n%!" ; ALL_TAC g) THEN
    (* the store frame Z(s18) = B^i * znew + Rghost *)
    SUBGOAL_THEN
     `read (memory :> bytes (word z,8 * p)) s18 =
      2 EXP (64 * i) * val (sum_s13:int64) + Rghost`
     ASSUME_TAC THENL
     [ MATCH_MP_TAC (ISPECL [`word z:int64`; `p:num`; `i:num`; `(val (sum_s13:int64)):num`; `(s12:x86state)`; `(s18:x86state)`; `Rghost:num`] BIGNUM_FROM_MEMORY_POINTWISE_FRAME) THEN
       REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; NSUM_DELETE] THEN ASM_REWRITE_TAC[] THEN
       REPEAT CONJ_TAC THENL
        [ MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(sum_s13:int64)` VAL_BOUND)) ;
          REWRITE_TAC[ASSUME `read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s18 = sum_s13`; ISPEC `(sum_s13:int64)` WORD_VAL] ;
          X_GEN_TAC `j:num` THEN STRIP_TAC THEN
          SUBGOAL_THEN `8 * p < 2 EXP 64` ASSUME_TAC THENL
           [ EVERY_ASSUM (fun th -> try let th1 = REWRITE_RULE[ALL; NONOVERLAPPING_CLAUSES] th in MAP_EVERY (fun q -> try MP_TAC (MATCH_MP (ONCE_REWRITE_RULE[IMP_CONJ] NONOVERLAPPING_IMP_SMALL_2) q) with _ -> ALL_TAC) (CONJUNCTS th1) with _ -> ALL_TAC) THEN UNDISCH_TAC `i < p` THEN ARITH_TAC ; ALL_TAC ] THEN
          SUBGOAL_THEN `!jj:num. jj < p /\ ~(jj = i) ==> nonoverlapping ((word_add (word z) (word (8 * i))):int64,8) ((word_add (word z) (word (8 * jj))):int64,8)` ASSUME_TAC THENL
           [ MATCH_MP_TAC WITHIN_ARRAY_POINTWISE THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
          SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word (8 * i))):int64,8) ((word_add (word z) (word (8 * j))):int64,8)` ASSUME_TAC THENL
           [ FIRST_X_ASSUM MATCH_MP_TAC THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
          RULE_ASSUM_TAC (fun th -> try let l,r = dest_eq (concl th) in if is_var r && fst (dest_var r) <> "s12" && is_const (fst (strip_comb l)) && fst (dest_const (fst (strip_comb l))) = "write" then SYM th else th with _ -> th) THEN
          ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC ;
          (fun (asl,w) -> let tm = `2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) + nsum ({j:num | j < p} DELETE i) (\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s12))` in let tb = `(\j:num. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s12)) i + nsum ({j:num | j < p} DELETE i) (\j:num. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s12))` in let sv = find (fun v -> fst (dest_var v) = "s12") (frees w) in let ty = type_of sv in let fix t = match type_vars_in_term t with [] -> t | tv::_ -> inst [(tv,ty)] t in let tm' = fix tm in let tb' = fix tb in (MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC tm' THEN CONJ_TAC THENL [ REWRITE_TAC[BIGNUM_FROM_MEMORY] THEN MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC tb' THEN CONJ_TAC THENL [ MATCH_MP_TAC (GSYM NSUM_DELETE) THEN REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM; AND_CLAUSES] THEN ASM_REWRITE_TAC[] ; BETA_TAC THEN REWRITE_TAC[] ] ; ASM_REWRITE_TAC[] ]) (asl,w)) ] ;
       ALL_TAC ] THEN
    (fun g -> Printf.printf "ZT_MARK_P_FRAME\n%!" ; ALL_TAC g) THEN
    (* the three decoded carry relations, taken from the accumulator's own
       real-arithmetic equations (one per epilogue instruction) *)
    let carry_bitval = prove
     (`!c s n:num. s < 2 EXP 64 /\ 2 EXP 64 * bitval c + s = n
                   ==> (bitval c = bitval (2 EXP 64 <= n))`,
      REPEAT GEN_TAC THEN BOOL_CASES_TAC `c:bool` THEN
      REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES] THEN
      STRIP_TAC THENL
       [ SUBGOAL_THEN `2 EXP 64 <= n` ASSUME_TAC THENL [ASM_ARITH_TAC; ASM_REWRITE_TAC[BITVAL_CLAUSES]] ;
         SUBGOAL_THEN `~(2 EXP 64 <= n)` ASSUME_TAC THENL [ASM_ARITH_TAC; ASM_REWRITE_TAC[BITVAL_CLAUSES]] ]) in
    let carry_eq = prove
     (`!c (d:bool) s n:num. s < 2 EXP 64 /\ 2 EXP 64 * bitval c + s = n /\ (d <=> 2 EXP 64 <= n)
         ==> (c <=> d)`,
      REPEAT GEN_TAC THEN BOOL_CASES_TAC `c:bool` THEN
      REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES] THEN
      STRIP_TAC THENL
       [ SUBGOAL_THEN `2 EXP 64 <= n` ASSUME_TAC THENL [ASM_ARITH_TAC; ASM_REWRITE_TAC[]] ;
         SUBGOAL_THEN `~(2 EXP 64 <= n)` ASSUME_TAC THENL [ASM_ARITH_TAC; ASM_REWRITE_TAC[]] ]) in
    let no_carry = prove
     (`!c s d:num. s < 2 EXP 64 /\ d <= 1 /\ 2 EXP 64 * bitval c + s = d ==> s = d`,
      REPEAT GEN_TAC THEN BOOL_CASES_TAC `c:bool` THEN
      REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES] THEN
      STRIP_TAC THEN ASM_ARITH_TAC) in
    let by_real_assumption : tactic = fun (asl,w) ->
      Printf.printf "BYREAL_GOAL: %s\n%!" (string_of_term w);
      let exact = (try Some (snd (find (fun (_,t) -> concl t = w) asl)) with _ -> None) in
      (match exact with
       | Some th -> MATCH_ACCEPT_TAC th (asl,w)
       | None -> (Printf.printf "BYREAL_NOEXACT\n%!";
           List.iter (fun (_,t) -> let str = string_of_term (concl t) in
              if String.length str > 40 && String.sub str 0 7 = "&2 pow " then Printf.printf "CAND: %s\n%!" str) asl;
           ALL_TAC (asl,w))) in
    (fun g -> Printf.printf "ZT_MARK_N1\n%!" ; ALL_TAC g) THEN
    (* N1: the store's carry equation *)
    SUBGOAL_THEN
     `2 EXP 64 * bitval carry_s13 + val (sum_s13:int64) =
      val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) + val (read R13 (s0:x86state))`
     ASSUME_TAC THENL
     [ REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD; GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
       by_real_assumption ; ALL_TAC ] THEN
    (fun g -> Printf.printf "ZT_MARK_BRIDGE1\n%!" ; ALL_TAC g) THEN
    (* the store carry equals the decoded condition *)
    SUBGOAL_THEN
     `bitval carry_s13 = bitval (2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) + val (read R13 (s0:x86state)))`
     ASSUME_TAC THENL
     [ MATCH_MP_TAC (ISPECL [`carry_s13:bool`; `val (sum_s13:int64)`; `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) + val (read R13 (s0:x86state))`] carry_bitval) THEN
       CONJ_TAC THENL
        [ MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(sum_s13:int64)` VAL_BOUND)) ;
          MATCH_ACCEPT_TAC (ASSUME `2 EXP 64 * bitval carry_s13 + val (sum_s13:int64) = val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) + val (read R13 (s0:x86state))`) ] ;
       ALL_TAC ] THEN
    (fun g -> Printf.printf "ZT_MARK_N2\n%!" ; ALL_TAC g) THEN
    SUBGOAL_THEN `l0 = val (read R13 (s0:x86state))` ASSUME_TAC THENL
     [ MATCH_ACCEPT_TAC (SYM (REWRITE_RULE[ASSUME `read R13 (s12:x86state) = read R13 (s0:x86state)`] (ASSUME `val (read R13 (s12:x86state)) = l0`))) ; ALL_TAC ] THEN
    (* N2: the first adc's carry equation, with the second factor replaced by the
       store carry just identified *)
    SUBGOAL_THEN
     `2 EXP 64 * bitval carry_s14 + val (sum_s14:int64) =
      val (read R14 (s0:x86state)) + bitval (2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) + l0)`
     ASSUME_TAC THENL
     [ (fun g -> dump_all "ZT_N2_START" g) THEN REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD; GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
       by_real_assumption ; ALL_TAC ] THEN
	    let n2eq = `2 EXP 64 * bitval carry_s14 + val (sum_s14:int64) =
	                val (read R14 (s0:x86state)) + bitval (2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) + l0)` in
	    SUBGOAL_THEN
	     `2 EXP 64 * bitval carry_s14 + val (sum_s14:int64) = val (read R14 (s0:x86state)) + bitval carry_s13`
	     ASSUME_TAC THENL
	     [ SUBGOAL_THEN `bitval (2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) + l0) = bitval carry_s13`
	         (fun bth -> MATCH_ACCEPT_TAC (CONV_RULE (RAND_CONV (REWRITE_CONV[bth])) (ASSUME n2eq))) THEN
	       (fun g -> dump_all "ZT_N2P_A" g) THEN REWRITE_TAC[ASSUME `l0 = val (read R13 (s0:x86state))`] THEN
	       (fun g -> dump_all "ZT_N2P_B" g) THEN
	       MATCH_ACCEPT_TAC (SYM (ASSUME `bitval carry_s13 = bitval (2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) + val (read R13 (s0:x86state)))`)) ;
	       ALL_TAC ] THEN
    (fun g -> Printf.printf "ZT_MARK_BRIDGE2\n%!" ; ALL_TAC g) THEN
    (* the second carry equals the decoded condition *)
    SUBGOAL_THEN `read CF (s14:x86state) <=> 2 EXP 64 <= val (read R14 (s0:x86state)) + bitval carry_s13` ASSUME_TAC THENL
     [ FIRST_X_ASSUM (fun th ->
         let c = concl th in
         if (try aconv (rand (rator c)) `read CF (s14:x86state)` with _ -> false)
         then MATCH_ACCEPT_TAC (CONV_RULE (REWRITE_CONV
                 [ SYM (ASSUME `bitval carry_s13 = bitval (2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) + val (read R13 (s0:x86state)))`) ;
                   SYM (ASSUME `val (read R14 (s0:x86state)) = h0`) ;
                   ASSUME `l0 = val (read R13 (s0:x86state))` ;
                   ADD_CLAUSES ]) th)
         else failwith "skip") ;
       ALL_TAC ] THEN
    SUBGOAL_THEN `bitval carry_s14 = bitval (2 EXP 64 <= val (read R14 (s0:x86state)) + bitval carry_s13)` ASSUME_TAC THENL
     [ MATCH_MP_TAC (ISPECL [`carry_s14:bool`; `val (sum_s14:int64)`; `val (read R14 (s0:x86state)) + bitval carry_s13`] carry_bitval) THEN
       CONJ_TAC THENL
        [ MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(sum_s14:int64)` VAL_BOUND)) ;
          MATCH_ACCEPT_TAC (ASSUME `2 EXP 64 * bitval carry_s14 + val (sum_s14:int64) = val (read R14 (s0:x86state)) + bitval carry_s13`) ] ;
       ALL_TAC ] THEN
    SUBGOAL_THEN `bitval carry_s14 = bitval (read CF (s14:x86state))` ASSUME_TAC THENL
     [ MATCH_ACCEPT_TAC (REWRITE_RULE[GSYM (ASSUME `read CF (s14:x86state) <=> 2 EXP 64 <= val (read R14 (s0:x86state)) + bitval carry_s13`)]
        (ASSUME `bitval carry_s14 = bitval (2 EXP 64 <= val (read R14 (s0:x86state)) + bitval carry_s13)`)) ;
       ALL_TAC ] THEN
    (fun g -> Printf.printf "ZT_MARK_N3\n%!" ; ALL_TAC g) THEN
    (* N3: the second adc's carry equation *)
    SUBGOAL_THEN
     `2 EXP 64 * bitval carry_s15 + val (sum_s15:int64) = val (read R15 (s14:x86state)) + bitval (read CF (s14:x86state))`
     ASSUME_TAC THENL
     [ REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD; GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
       by_real_assumption ; ALL_TAC ] THEN
    SUBGOAL_THEN `val (read R15 (s14:x86state)) = 0` ASSUME_TAC THENL
     [ REWRITE_TAC[ASSUME `read R15 (s14:x86state) = read R15 (s12:x86state)`; ASSUME `read R15 (s12:x86state) = word 0`; VAL_WORD_0] ; ALL_TAC ] THEN
    (fun g -> Printf.printf "ZT_MARK_PREM\n%!" ; ALL_TAC g) THEN
    (* the lemma's three carry premises, each in its own orientation *)
    SUBGOAL_THEN
     `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) + l0 =
      val (sum_s13:int64) + 2 EXP 64 * bitval carry_s13` ASSUME_TAC THENL
     [ REWRITE_TAC[ASSUME `l0 = val (read R13 (s0:x86state))`] THEN
       CONV_TAC (RAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) THEN
       MATCH_ACCEPT_TAC (SYM (ASSUME `2 EXP 64 * bitval carry_s13 + val (sum_s13:int64) = val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) + val (read R13 (s0:x86state))`)) ;
       ALL_TAC ] THEN
    (fun g -> Printf.printf "ZT_P8_DONE\n%!" ; ALL_TAC g) THEN
    SUBGOAL_THEN
     `h0 + bitval carry_s13 = val (sum_s14:int64) + 2 EXP 64 * bitval carry_s14` ASSUME_TAC THENL
     [ REWRITE_TAC[SYM (ASSUME `val (read R14 (s0:x86state)) = h0`)] THEN
       CONV_TAC (RAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) THEN
       MATCH_ACCEPT_TAC (SYM (ASSUME `2 EXP 64 * bitval carry_s14 + val (sum_s14:int64) = val (read R14 (s0:x86state)) + bitval carry_s13`)) ;
       ALL_TAC ] THEN
    (fun g -> Printf.printf "ZT_P9_DONE\n%!" ; ALL_TAC g) THEN
    SUBGOAL_THEN
     `val (sum_s15:int64) = bitval carry_s14` ASSUME_TAC THENL
     [ MATCH_MP_TAC (ISPECL [`carry_s15:bool`; `val (sum_s15:int64)`; `bitval carry_s14`] no_carry) THEN
       REPEAT CONJ_TAC THENL
        [ MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(sum_s15:int64)` VAL_BOUND)) ;
          MATCH_ACCEPT_TAC (ISPEC `carry_s14:bool` BITVAL_BOUND) ;
          MATCH_ACCEPT_TAC (CONV_RULE (REWRITE_CONV[ASSUME `val (read R15 (s14:x86state)) = 0`; SYM (ASSUME `bitval carry_s14 = bitval (read CF (s14:x86state))`); ADD_CLAUSES]) (ASSUME `2 EXP 64 * bitval carry_s15 + val (sum_s15:int64) = val (read R15 (s14:x86state)) + bitval (read CF (s14:x86state))`)) ] ;
       ALL_TAC ] THEN
    SUBGOAL_THEN
     `0 + bitval carry_s14 = val (sum_s15:int64)` ASSUME_TAC THENL
     [ REWRITE_TAC[ADD_CLAUSES] THEN
       MATCH_ACCEPT_TAC (SYM (ASSUME `val (sum_s15:int64) = bitval carry_s14`)) ;
       ALL_TAC ] THEN
    (fun g -> Printf.printf "ZT_P10_DONE\n%!" ; ALL_TAC g) THEN
    (* apply the store conservation with the trivial pass *)
    (fun g -> dump_all "ZT_PRELEMMA" g) THEN
    MATCH_MP_TAC (ISPECL
      [ `2 EXP 64` ; `2 EXP (2 * 64)` ; `2 EXP (3 * 64)` ; wweight ;
        cqsum ; psum ; `h0:num` ; `l0:num` ;
        `l0:num` ; `h0:num` ; `0` ;
        `bitval carry_s13` ; `bitval carry_s14` ;
        `val (sum_s14:int64)` ; `val (sum_s15:int64)` ;
        `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) (s12:x86state))` ;
        `val (sum_s13:int64)` ;
        `Rghost:num` ;
        `read (memory :> bytes (word z,8 * p)) (s12:x86state)` ;
        `read (memory :> bytes (word z,8 * p)) (s18:x86state)` ;
        ccsum ; sisum ; ssum ; `c:num` ]
      MADD_EXIT_STORE_CONSERVATION) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       SUBGOAL_THEN `2 * 64 = 64 + 64` SUBST1_TAC THENL [ ARITH_TAC ; REWRITE_TAC[EXP_ADD] ] ;
       SUBGOAL_THEN `3 * 64 = 2 * 64 + 64` SUBST1_TAC THENL [ ARITH_TAC ; REWRITE_TAC[EXP_ADD] ] ;
       (* bounded: only the two pass-zero equations, no whole-context search *)
       REWRITE_TAC[ASSUME (mk_eq(cqsum, `0`)); ASSUME (mk_eq(psum, `0`)); MULT_CLAUSES; ADD_CLAUSES; ADD_AC] ;
       MATCH_ACCEPT_TAC (ASSUME (mk_eq(cqsum, `0`))) ;
       FIRST_X_ASSUM MATCH_ACCEPT_TAC ;
       REFL_TAC ;
       FIRST_X_ASSUM MATCH_ACCEPT_TAC ;
       FIRST_X_ASSUM MATCH_ACCEPT_TAC ;
       FIRST_X_ASSUM MATCH_ACCEPT_TAC ;
       FIRST_X_ASSUM MATCH_ACCEPT_TAC ;
       FIRST_X_ASSUM MATCH_ACCEPT_TAC ] ]);
 (* non-empty diagonal: the rule's a < b premise holds.  The loop-side properties are attempted best-effort so a residual is reported, not swallowed; the exit's store containment, simulation and arithmetic are isolated so each outcome is observable. *) (* inner accumulator recursion over the decoded diagonal b - a = (MIN (i + 1) m) - ((i + 1) - n); operands x[a+j], y[i-a-j] with a = (i + 1) - n summed below; the invariant is the pair `P /\ Q` the P* rule requires, with the counter carried in P *)
ENSURES_WHILE_PADOWN_TAC `(MIN (i + 1) m) - ((i + 1) - n):num` `0`
  `pc + 0x4c` `pc + 0x65`
  `\p1:num s. ((read R10 s = word (i + 1) /\ read R8 s = word n /\ read R9 s = word y /\ read RCX s = word x /\ read RDI s = word p /\ read RBP s = word m /\ read RSI s = word_add (word z) (word (8 * i)) /\ bignum_from_memory(word y,n) s = b /\ bignum_from_memory(word x,m) s = a /\ 2 EXP (64 * i) * (2 EXP 64*h0 + l0) + bignum_from_memory(word z,p) s + 2 EXP (3 * 64)*nsum {r101 | r101 < i} (\r101. 2 EXP (64 * r101) * nsum {k | k < (MIN (r101 + 1) m) - ((r101 + 1) - n)} (\k. c4 k)) = c + nsum {r101 | r101 < i} (\r101. 2 EXP (64 * r101) * nsum {k | k < (MIN (r101 + 1) m) - ((r101 + 1) - n)} (\k. (bigdigit b (r101 - (((r101 + 1) - n) + k)) * bigdigit a (((r101 + 1) - n) + k)))) /\ c < 2 EXP (64 * p)) /\ ((val (read R13 s) + 2 EXP 64*val (read R14 s) + 2 EXP (2 * 64)*val (read R15 s) + 2 EXP (3 * 64)*nsum {j | j < ((MIN (i + 1) m) - ((i + 1) - n)) - (p1)} (\j. c4 j) = 2 EXP 64*h0 + l0 + nsum {j | j < ((MIN (i + 1) m) - ((i + 1) - n)) - (p1)} (\j. (bigdigit b (i - (((i + 1) - n) + j)) * bigdigit a (((i + 1) - n) + j)))) /\ (!t. t < ((MIN (i + 1) m) - ((i + 1) - n)) - (p1) ==> c4 t = 0)) /\ ((p1 <= (MIN (i + 1) m) - ((i + 1) - n))) /\ ((h0 < 2 EXP 64) /\ (l0 < 2 EXP 64)) /\ (read RBX s = word p1) /\ (read R11 s = word_add (word y) (word (8 * ((i + 1) - MIN (i + 1) m) + (2 EXP 64 - 8))) /\ read R12 s = word_add (word x) (word (8 * (MIN (i + 1) m - p1))))) /\ ((read ZF s <=> p1 = 0))` THEN REPEAT CONJ_TAC THENL [ TRY (ASM_ARITH_TAC); TRY ((* premise identity: region=inner-initial rule=Initialisation component=accumulator transition=prologue *) (* (3.1) inner initial: prologue pc + 0x1e -> pc + 0x4c, accumulate the decoded set; the empty partial sum is core NSUM *) (let init_keep = fun s regs ->
   X86_STEP_TAC BIGNUM_MADD_EXEC [] s None
     (fun st ->
        ASSUME_TAC st THEN
        MAP_EVERY (fun r ->
          let th1 = AP_TERM (list_mk_icomb "read" [r]) (SYM st) in
          let th2 = CONV_RULE (RAND_CONV (REPEATC COMPONENT_READ_OVER_WRITE_CONV)) th1 in
          ASSUME_TAC th2) regs THEN
        STRIP_TAC) in
 (REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
  MAP_EVERY (fun n -> let s = "s" ^ string_of_int n in
    step_probe ("init_" ^ s) (init_keep s [`RBX`; `RAX`; `RDX`; `R10`; `CF`; `ZF`; `SF`; `OF`; `R11`; `R12`; `RBP`])) (1--11) THEN
  branch_resolve_tac THEN
  MAP_EVERY (fun n -> let s = "s" ^ string_of_int n in
    step_probe ("init_" ^ s) (init_keep s [`RBX`; `RAX`; `RDX`; `R10`; `CF`; `ZF`; `SF`; `OF`; `R11`; `R12`; `RBP`])) (12--14) THEN
  ENSURES_FINAL_STATE_TAC THEN prune_interm_states THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[VAL_WORD_SUB_EQ_0] THEN ASM_REWRITE_TAC[] THEN
  (* the conservation and flag/transported facts have done their work; the     *)
  (* remaining six counter facts are small arithmetic and must not drag the    *)
  (* 700-node conservation term into ASM_ARITH.  This drops only hypotheses    *)
  (* the residual does not consume. *)
  prune_small 80 THEN REPEAT CONJ_TAC THENL
   [ (* R10: `INC (% r10)` at trimmed 0x21 *) MATCH_MP_TAC INNER_INIT_WORD_ADD THEN REPEAT CONJ_TAC THEN ASM_ARITH_TAC ;
     (* accumulator: the x86 `ADD (Memop ...) (% r13)` stores at innerend, so the     *)
     (* addend limb is not part of this pass's accumulator relation *) REWRITE_TAC[VAL_WORD_0; MULT_CLAUSES; ADD_CLAUSES; NSUM_CLAUSES_NUMSEG_LT; SUB_REFL; NSUM_CLAUSES] THEN ARITH_TAC ;
     (* c4 on the empty pass prefix *) REPEAT STRIP_TAC THEN UNDISCH_TAC `t < 0` THEN ARITH_TAC ;
     (* h0 bound from the ghost `val (read R14 s14) = h0` *) SUBGOAL_THEN `h0 = val (read R14 (s14:x86state))` (fun th -> REWRITE_TAC[th] THEN MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(read R14 (s14:x86state)):int64` VAL_BOUND))) THEN ASM_REWRITE_TAC[] ;
     (* l0 bound from the ghost `val (read R13 s14) = l0` *) SUBGOAL_THEN `l0 = val (read R13 (s14:x86state))` (fun th -> REWRITE_TAC[th] THEN MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(read R13 (s14:x86state)):int64` VAL_BOUND))) THEN ASM_REWRITE_TAC[] ;
     (* RBX: the decoded CMOVB/SUB pass count *) MATCH_MP_TAC INNER_INIT_RBX THEN REPEAT CONJ_TAC THEN ASM_ARITH_TAC ;
     (* R11: the decoded `lea -0x8(%r9,%rdx,8),%r11` at object 0x4b, with
        rdx = (i+1) - min(i+1,m); the displacement -8 is the word 2^64-8. *)
     (SUBGOAL_THEN `2 EXP 64 = 18446744073709551616` (fun th -> REWRITE_TAC[th]) THENL
       [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
      SUBGOAL_THEN `val ((word_sub ((word_add ((word i):int64) ((word 1):int64)):int64) ((if val ((word_add ((word i):int64) ((word 1):int64)):int64) < m then (word_add ((word i):int64) ((word 1):int64)) else ((word m):int64)):int64)):int64) = (i + 1) - MIN (i + 1) m` SUBST1_TAC THENL
       [ MATCH_MP_TAC INIT_R11_VAL THEN REPEAT CONJ_TAC THEN ASM_ARITH_TAC ;
         SUBGOAL_THEN `8 * ((i + 1) - MIN (i + 1) m) + 18446744073709551616 - 8 = 8 * ((i + 1) - MIN (i + 1) m) + 18446744073709551608` (fun th -> REWRITE_TAC[th]) THEN ARITH_TAC ]) ;
     (* R12: the decoded `lea (%rcx,%rax,8),%r12` at object 0x47, with
        rax = max(0,(i+1)-n); the invariant's offset is min(i+1,m) - p1, which
        at p1 = min(i+1,m) - ((i+1)-n) is (i+1)-n (nonzero branch). *)
     (SUBGOAL_THEN `val ((if val ((word_add ((word i):int64) ((word 1):int64)):int64) < n then ((word 0):int64) else word_sub ((word_add ((word i):int64) ((word 1):int64)):int64) ((word n):int64)):int64) = (i + 1) - n` SUBST1_TAC THENL
       [ MATCH_MP_TAC INIT_R12_VAL THEN REPEAT CONJ_TAC THEN ASM_ARITH_TAC ;
         SUBGOAL_THEN `MIN (i + 1) m - (MIN (i + 1) m - ((i + 1) - n)) = (i + 1) - n` SUBST1_TAC THENL
          [ MATCH_MP_TAC MIN_SUB_ID THEN
            MATCH_MP_TAC(ARITH_RULE `~(MIN (i + 1) m - ((i + 1) - n) = 0) ==> (i + 1) - n < MIN (i + 1) m`) THEN
            ASM_REWRITE_TAC[] ;
            REFL_TAC ] ]) ])) THEN ASM_REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; SUB_REFL; ADD_CLAUSES; MULT_CLAUSES]); TRY ((* premise identity: region=inner-body rule=Preservation component=accumulator transition=body *) (* (3.2) inner body: decoded load/mul/umulh/adds/adcs/adc/subs, accumulate [2;4;5;6]; the source product is the setup's ACCUMULATE_MUL/ACCUMULATE_ADC, not restated. XCII.214: the verbose accumulate stepper keeps the pre-state (s0..s7) and the load-provenance component facts, so the accumulator tail can connect the loaded product to the new summand; the discarding simulator (ARM_ACCSIM) dropped both via `DISCARD_OLDSTATE_TAC`.  XCII.221: `ARM_VACCSTEP_KEEP_TAC` additionally retains the step equation so the `s8` memory reads transport to `s1`; the memory facts are proved immediately after the stepper and before the final-state simplification, which is what reindexes the accumulator. *) X_GEN_TAC `i':num` THEN STRIP_TAC THEN VAL_INT64_TAC `i':num` THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN (fun (g:goal) -> Printf.printf "BODY_PRE_ABS TSIZE=%d HYPS=%d\n%!" (probe_tsize (snd g)) (List.length (fst g)); flush stdout; ALL_TAC g) THEN
try_fact "x_src" `read (memory :> bytes64 (word_add (word x) (word (8 * (MIN (i + 1) m - (i' + 1)))))) (s0:x86state) = word (bigdigit a (MIN (i + 1) m - (i' + 1)))`
  (fun g -> (MATCH_MP_TAC (ISPECL [`a:num`; `word x:int64`; `m:num`; `s0:x86state`; `MIN (i + 1) m - (i' + 1):num`] READ_EQ_WORD_BIGDIGIT) THEN
   CONJ_TAC THENL
    [REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[];
     MATCH_MP_TAC (ISPECL [`i:num`; `m:num`; `n:num`; `i':num`] X_SRC_INDEX_BOUND) THEN ASM_REWRITE_TAC[]]) g) THEN
try_fact "y_src" `read (memory :> bytes64 (word_add (word y) (word (8 * (i - (MIN (i + 1) m - (i' + 1))))))) (s0:x86state) = word (bigdigit b (i - (MIN (i + 1) m - (i' + 1))))`
  (fun g -> (MATCH_MP_TAC (ISPECL [`b:num`; `word y:int64`; `n:num`; `s0:x86state`; `i - (MIN (i + 1) m - (i' + 1)):num`] READ_EQ_WORD_BIGDIGIT) THEN
   CONJ_TAC THENL
    [REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[];
     MATCH_MP_TAC (ISPECL [`i:num`; `m:num`; `n:num`; `i':num`] Y_SRC_INDEX_BOUND) THEN ASM_REWRITE_TAC[]]) g) THEN
(fun (g:goal) -> Printf.printf "BODY_POST_ABS TSIZE=%d HYPS=%d\n%!" (probe_tsize (snd g)) (List.length (fst g)); flush stdout; ALL_TAC g) THEN
step_probe ("body_s1") (X86_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s1" [`memory`; `R13`; `R14`; `R15`; `RBP`]) THEN step_probe ("body_s2") (X86_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s2" [`memory`; `R13`; `R14`; `R15`]) THEN step_probe ("body_s3") (X86_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s3" [`memory`; `R13`; `R14`; `R15`]) THEN step_probe ("body_s4") (X86_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s4" [`memory`; `R14`; `R15`]) THEN step_probe ("body_s5") (X86_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s5" [`memory`; `R15`]) THEN step_probe ("body_s6") (X86_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s6" [`memory`]) THEN step_probe ("body_s7") (X86_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s7" [`memory`]) THEN TRY(SUBGOAL_THEN `read memory s7 = read memory s1` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `!addr:int64. read (memory :> bytes64 addr) s7 = read (memory :> bytes64 addr) s1` ASSUME_TAC THENL [ GEN_TAC THEN REWRITE_TAC[bytes64; READ_COMPONENT_COMPOSE; COMPONENT_COMPOSE_ASSOC] THEN ASM_REWRITE_TAC[]; ALL_TAC ]) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[VAL_WORD_SUB_EQ_0] THEN ASM_REWRITE_TAC[] THEN ASM_REWRITE_TAC[GSYM ACCUMULATE_ADC; GSYM ACCUMULATE_MUL; NSUM_CLAUSES_NUMSEG_LT; SUB_REFL; ADD_CLAUSES; MULT_CLAUSES] THEN ASM_SIMP_TAC[WORD_SUB; VAL_WORD; VAL_WORD_1; ARITH] THEN report_conj "BODY_CONJ" THEN REPEAT CONJ_TAC THENL [ TRY((* the c4 channel is identically zero on the pass (C4_PREFIX_INDEX), so the
        fourth-word sum on the LHS is zero and can be cancelled before the
        3-word congruence; no free slack is introduced. *)
     (SUBGOAL_THEN `nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j) = 0` SUBST1_TAC THENL
       [ MATCH_MP_TAC NSUM_EQ_0 THEN X_GEN_TAC `j:num` THEN
         REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN
         MATCH_MP_TAC (ISPECL [`m:num`; `n:num`; `i:num`; `j:num`] C4_PREFIX_INDEX) THEN
         CONJ_TAC THENL [ ASM_REWRITE_TAC[] ; UNDISCH_TAC `j < MIN (i + 1) m - ((i + 1) - n) - i'` THEN ARITH_TAC ] ;
         ALL_TAC ]) THEN
     (* the pre-state accumulator relation (at p1 = i'+1) carries the same
        zero at bound N-(i'+1); zero it in the hypotheses so the transported
        relation has the c4-free shape the congruence below expects. *)
     (SUBGOAL_THEN `nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)} (\j. c4 j) = 0`
        (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th; MULT_CLAUSES; ADD_CLAUSES])) THENL
       [ MATCH_MP_TAC NSUM_EQ_0 THEN X_GEN_TAC `j:num` THEN
         REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN
         MATCH_MP_TAC (ISPECL [`m:num`; `n:num`; `i:num`; `j:num`] C4_PREFIX_INDEX) THEN
         CONJ_TAC THENL [ ASM_REWRITE_TAC[] ; UNDISCH_TAC `j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)` THEN ARITH_TAC ] ;
         ALL_TAC ]) THEN
     REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD] THEN REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES] THEN SIMP_TAC[REAL_MUL_RZERO; REAL_ADD_RID] THEN
MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN
EXISTS_TAC `192` THEN
EXISTS_TAC `&0` THEN
CONJ_TAC THENL [
  CONJ_TAC THENL [
    SIMP_TAC[REAL_LE_ADD; REAL_LE_MUL; REAL_POS];
    REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
    MATCH_MP_TAC(ARITH_RULE `a < 2 EXP 64 /\ b < 2 EXP 64 /\ c < 2 EXP 64 ==> a + 18446744073709551616 * b + 340282366920938463463374607431768211456 * c < 2 EXP 192`) THEN
    REPEAT CONJ_TAC THEN SIMP_TAC[VAL_BOUND_64]
  ];
  CONJ_TAC THENL [
    CONJ_TAC THENL [
      SIMP_TAC[REAL_LE_ADD; REAL_LE_MUL; REAL_POS];
      REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
      MATCH_MP_TAC LET_TRANS THEN
      EXISTS_TAC `18446744073709551616 * h0 + l0 + CARD {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} * (2 EXP 64 - 1) EXP 2` THEN
      CONJ_TAC THENL [
        MATCH_MP_TAC(ARITH_RULE `s <= d ==> a + b + s <= a + b + d`) THEN
        MATCH_MP_TAC NSUM_BOUND THEN REWRITE_TAC[FINITE_NUMSEG_LT; EXP_2] THEN
        REPEAT STRIP_TAC THEN MATCH_MP_TAC LE_MULT2 THEN
        REWRITE_TAC[ARITH_RULE `x <= 2 EXP 64 - 1 <=> x < 2 EXP 64`; BIGDIGIT_BOUND];
        REWRITE_TAC[CARD_NUMSEG_LT] THEN
        SUBGOAL_THEN `(18446744073709551616 * h0 + l0) + 0 + (MIN (i + 1) m - ((i + 1) - n) - i') * (2 EXP 64 - 1) EXP 2 < 2 EXP 192` MP_TAC THENL [
          SUBGOAL_THEN `MIN (i + 1) m <= m` ASSUME_TAC THENL [REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ARITH_TAC; ALL_TAC] THEN
          MATCH_MP_TAC (GEN_ALL (MATCH_MP (TAUT `(p ==> q /\ r) ==> (p ==> r)`) (SPEC_ALL ACC_BOUND_3WORD))) THEN
          REPEAT CONJ_TAC THENL [
            MATCH_MP_TAC(ARITH_RULE `a < 2 EXP 64 /\ b < 2 EXP 64 ==> 18446744073709551616 * a + b <= 2 EXP 128 - 1`) THEN CONJ_TAC THEN FIRST_ASSUM MATCH_ACCEPT_TAC;
            REWRITE_TAC[LE_0];
            MATCH_MP_TAC(ARITH_RULE `MIN (i + 1) m <= m /\ m < 2 EXP 64 /\ i' < MIN (i + 1) m - ((i + 1) - n) ==> MIN (i + 1) m - ((i + 1) - n) - i' <= 2 EXP 64 - 1`) THEN REPEAT CONJ_TAC THEN FIRST_ASSUM MATCH_ACCEPT_TAC
          ];
          ARITH_TAC ]
      ]
    ];
    CONJ_TAC THENL [
      REWRITE_TAC[INTEGER_CLOSED];
      (let int_from_diff = prove(`!x y:real. x - y = --(&2 pow 192 * &(bitval (carry_s6:bool))) ==> integer((x - y) / &2 pow 192 + &0)`, REPEAT GEN_TAC THEN DISCH_TAC THEN SUBGOAL_THEN `(x - y) / &2 pow 192 + &0 = --(&(bitval (carry_s6:bool)))` SUBST1_TAC THENL [ASM_REWRITE_TAC[] THEN CONV_TAC REAL_FIELD; REWRITE_TAC[INTEGER_NEG; INTEGER_CLOSED]]) in
let final_arith = REAL_ARITH `!s5 s6 s7 x6 x7 x8 b6 b7 b8 mu mh c5 c6 c7 h0 l0 SH. (&2 pow 64 * &c5 + &s5 = &x6 + &mu:real) /\ (&2 pow 64 * &c6 + &s6 = &x7 + &mh + &c5) /\ (&2 pow 64 * &c7 + &s7 = &x8 + &c6) /\ (&x6 = &b6) /\ (&x7 = &b7) /\ (&x8 = &b8) /\ (&b6 + &2 pow 64 * &b7 + &2 pow 128 * &b8 = &2 pow 64 * &h0 + &l0 + &SH) ==> (&s5 + &18446744073709551616 * &s6 + &340282366920938463463374607431768211456 * &s7) - (&18446744073709551616 * &h0 + &l0 + &SH + &mu + &2 pow 64 * &mh) = --(&2 pow 192 * &c7)` in
let min_le_left = prove(`!a b:num. MIN a b <= a`, REWRITE_TAC[MIN] THEN REPEAT GEN_TAC THEN COND_CASES_TAC THENL [ARITH_TAC; MATCH_MP_TAC(ARITH_RULE `~(a <= b) ==> b <= a`) THEN ASM_REWRITE_TAC[]]) in
let min_le_right = prove(`!a b:num. MIN a b <= b`, REWRITE_TAC[MIN] THEN REPEAT GEN_TAC THEN COND_CASES_TAC THEN ASM_REWRITE_TAC[] THEN ARITH_TAC) in
let val_word_suc = prove(`!i':num. i' + 1 < 2 EXP 64 ==> val ((word (i' + 1)):int64) = i' + 1`, REPEAT GEN_TAC THEN DISCH_TAC THEN REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]) in
let word_mod_2p64 = prove(`!n:num. word (n + 18446744073709551616):int64 = word n`, GEN_TAC THEN REWRITE_TAC[WORD_EQ; CONG; DIMINDEX_64] THEN SUBGOAL_THEN `18446744073709551616 = 2 EXP 64` SUBST1_TAC THENL [CONV_TAC NUM_REDUCE_CONV; ALL_TAC] THEN ONCE_REWRITE_TAC[GSYM MOD_ADD_MOD] THEN SUBGOAL_THEN `(2 EXP 64) MOD (2 EXP 64) = 0` SUBST1_TAC THENL [MATCH_ACCEPT_TAC (ISPEC `2 EXP 64` MOD_REFL); ALL_TAC] THEN REWRITE_TAC[ADD_CLAUSES; MOD_MOD_REFL]) in
let word_addr_2p64 = prove(`!y off1 off2:num. off2 = off1 + 18446744073709551616 ==> (word_add (word y) (word off1)):int64 = word_add (word y) (word off2)`, REPEAT GEN_TAC THEN DISCH_TAC THEN REWRITE_TAC[GSYM WORD_ADD] THEN SUBGOAL_THEN `y + off2 = (y + off1) + 18446744073709551616` SUBST1_TAC THENL [ASM_REWRITE_TAC[ADD_ASSOC]; ALL_TAC] THEN REWRITE_TAC[ISPEC `y + off1:num` word_mod_2p64]) in
REWRITE_TAC[REAL_OF_NUM_LT] THEN
      SUBGOAL_THEN `MIN (i + 1) m - ((i + 1) - n) - i' = SUC (MIN (i + 1) m - ((i + 1) - n) - (i' + 1))` (fun th -> REWRITE_TAC[th]) THENL
       [ MATCH_MP_TAC(ARITH_RULE `i' + 1 <= (MIN (i + 1) m - ((i + 1) - n)) ==> (MIN (i + 1) m - ((i + 1) - n)) - i' = SUC ((MIN (i + 1) m - ((i + 1) - n)) - (i' + 1))`) THEN ASM_REWRITE_TAC[];
         ALL_TAC ] THEN
      REWRITE_TAC[NSUM_APPEND_ONE; GSYM REAL_OF_NUM_ADD; GSYM REAL_OF_NUM_MUL] THEN
      SUBGOAL_THEN `(i + 1) - n + (MIN (i + 1) m - ((i + 1) - n) - (i' + 1)) = MIN (i + 1) m - (i' + 1)` (fun th -> REWRITE_TAC[th]) THENL
       [ MATCH_MP_TAC(ARITH_RULE `i' + 1 <= M - A ==> A + (M - A - (i' + 1)) = M - (i' + 1)`) THEN ASM_REWRITE_TAC[];
         ALL_TAC ] THEN
      SUBGOAL_THEN `i' + 1 <= MIN (i + 1) m` ASSUME_TAC THENL
       [ MATCH_MP_TAC(ARITH_RULE `i' + 1 <= MIN (i + 1) m - ((i + 1) - n) ==> i' + 1 <= MIN (i + 1) m`) THEN ASM_REWRITE_TAC[];
         ALL_TAC ] THEN
      SUBGOAL_THEN `i' + 1 < 2 EXP 64` ASSUME_TAC THENL
       [ MATCH_MP_TAC(ARITH_RULE `i' + 1 <= MIN (i + 1) m /\ MIN (i + 1) m <= m /\ m < 2 EXP 64 ==> i' + 1 < 2 EXP 64`) THEN REPEAT CONJ_TAC THENL [ASM_REWRITE_TAC[]; MATCH_ACCEPT_TAC (ISPECL [`i + 1:num`; `m:num`] min_le_right); ASM_REWRITE_TAC[]];
         ALL_TAC ] THEN
      SUBGOAL_THEN `val ((word (i' + 1)):int64) = i' + 1` ASSUME_TAC THENL
       [ MATCH_MP_TAC val_word_suc THEN ASM_REWRITE_TAC[];
         ALL_TAC ] THEN
      SUBGOAL_THEN `read (memory :> bytes64 (word_add (word x) (word (8 * (MIN (i + 1) m - (i' + 1)))))) s1 = read (memory :> bytes64 (word_add (word x) (word (8 * (MIN (i + 1) m - (i' + 1)))))) s0` (fun th -> REWRITE_TAC[th]) THENL
       [ ASM_REWRITE_TAC[bytes64; READ_COMPONENT_COMPOSE; COMPONENT_COMPOSE_ASSOC];
         ALL_TAC ] THEN
      SUBGOAL_THEN `(word_add (word y) (word (8 * (i - (MIN (i + 1) m - (i' + 1)))))):int64 = (word_add (word y) (word ((8 * ((i + 1) - MIN (i + 1) m) + 18446744073709551608) + 8 * val ((word (i' + 1)):int64))))`
        (LABEL_TAC "YADDR") THENL
       [ MATCH_MP_TAC word_addr_2p64 THEN
         MATCH_MP_TAC(ARITH_RULE `A <= i + 1 /\ i' + 1 <= A /\ val ((word (i' + 1)):int64) = i' + 1 ==> (8 * ((i + 1) - A) + 18446744073709551608) + 8 * val ((word (i' + 1)):int64) = 8 * (i - (A - (i' + 1))) + 18446744073709551616`) THEN
         REPEAT CONJ_TAC THENL
          [ MATCH_ACCEPT_TAC (ISPECL [`i + 1:num`; `m:num`] min_le_left);
            ASM_REWRITE_TAC[];
            ASM_REWRITE_TAC[] ];
         ALL_TAC ] THEN
      SUBGOAL_THEN `&(val (read (memory :> bytes64 (word_add (word y) (word ((8 * ((i + 1) - MIN (i + 1) m) + 18446744073709551608) + 8 * val ((word (i' + 1)):int64))))) (s0:x86state))) = &(bigdigit b (i - (MIN (i + 1) m - (i' + 1))))`
        (LABEL_TAC "YEQ") THENL
       [ REMOVE_THEN "YADDR" (fun th -> REWRITE_TAC[GSYM th]) THEN ASM_REWRITE_TAC[] THEN
         REWRITE_TAC[VAL_WORD_BIGDIGIT];
         ALL_TAC ] THEN
      SUBGOAL_THEN `&(val ((word (bigdigit a (MIN (i + 1) m - (i' + 1)))):int64)) = &(bigdigit a (MIN (i + 1) m - (i' + 1)))`
        (LABEL_TAC "XEQ") THENL
       [ REWRITE_TAC[VAL_WORD_BIGDIGIT];
         ALL_TAC ] THEN
      SUBGOAL_THEN `&(bigdigit b (i - (MIN (i + 1) m - (i' + 1)))) * &(bigdigit a (MIN (i + 1) m - (i' + 1))) = &(val (mullo_s2:int64)) + &2 pow 64 * &(val (mulhi_s2:int64))`
        (fun th -> REWRITE_TAC[th]) THENL
       [ REMOVE_THEN "YEQ" (fun yth -> REMOVE_THEN "XEQ" (fun xth -> REWRITE_TAC[GSYM yth; GSYM xth])) THEN
         REWRITE_TAC[REAL_ADD_SYM] THEN ASM_REWRITE_TAC[];
         ALL_TAC ] THEN
      REWRITE_TAC[GSYM REAL_ADD_ASSOC] THEN
      MATCH_MP_TAC int_from_diff THEN
      SUBGOAL_THEN `&(val (read R13 s0)) + &2 pow 64 * &(val (read R14 s0)) + &2 pow 128 * &(val (read R15 s0)) = &2 pow 64 * &h0 + &l0 + &(nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)} (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)))` ASSUME_TAC THENL
       [ REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
         SUBGOAL_THEN `2 EXP (2 * 64) = 2 EXP 128` (fun th -> REWRITE_TAC[SYM th]) THENL [CONV_TAC NUM_REDUCE_CONV; ASM_REWRITE_TAC[]];
         ALL_TAC ] THEN
      MATCH_MP_TAC final_arith THEN MAP_EVERY EXISTS_TAC [`val (read R13 s1)`; `val (read R14 s1)`; `val (read R15 s1)`; `val (read R13 s0)`; `val (read R14 s0)`; `val (read R15 s0)`; `bitval carry_s4`; `bitval carry_s5`] THEN REPEAT CONJ_TAC THEN ASM_REWRITE_TAC[])
    ]
  ]
]); (* C1: the c4 prefix is zero throughout the pass, so it is zero on the
            remaining suffix too; `C4_PREFIX_INDEX` is the range certificate and
            needs only `t < N_i`, which follows from `t < N_i - i'`. *)
         (REPEAT STRIP_TAC THEN
          MATCH_MP_TAC (ISPECL [`m:num`; `n:num`; `i:num`; `t:num`] C4_PREFIX_INDEX) THEN
          CONJ_TAC THENL
           [ ASM_REWRITE_TAC[] ;
             SUBGOAL_THEN `MIN (i + 1) m - ((i + 1) - n) - i' <= MIN (i + 1) m - ((i + 1) - n)` ASSUME_TAC THENL
              [ ARITH_TAC ;
                UNDISCH_TAC `t < MIN (i + 1) m - ((i + 1) - n) - i'` THEN
                UNDISCH_TAC `MIN (i + 1) m - ((i + 1) - n) - i' <= MIN (i + 1) m - ((i + 1) - n)` THEN
                ARITH_TAC ] ]); MATCH_MP_TAC(ARITH_RULE `(b:num) + 1 <= c ==> b <= c`) THEN ASM_REWRITE_TAC[]; CONV_TAC WORD_RULE; (* R12: the decoded `add $0x8,%r12` at object 0x58 advances the
              x pointer by one limb; the invariant offset min(i+1,m) - p1
              decreases by exactly that on the back edge. *)
           (REWRITE_TAC[GSYM WORD_ADD; GSYM ADD_ASSOC] THEN
            SUBGOAL_THEN `8 * (MIN (i + 1) m - (i' + 1)) + 8 = 8 * (MIN (i + 1) m - i')` (fun th -> REWRITE_TAC[th]) THEN
             MATCH_MP_TAC(ARITH_RULE `(i' + 1) <= MIN (i + 1) m - ((i + 1) - n) ==> 8 * (MIN (i + 1) m - (i' + 1)) + 8 = 8 * (MIN (i + 1) m - i')`) THEN ASM_REWRITE_TAC[]); (SUBGOAL_THEN `i' + 1 < 2 EXP 64` ASSUME_TAC THENL
           [ MATCH_MP_TAC(ARITH_RULE `(b:num) + 1 <= MIN (i + 1) m - ((i + 1) - n) /\ (MIN (i + 1) m - ((i + 1) - n)) <= m /\ m < 2 EXP 64 ==> b + 1 < 2 EXP 64`) THEN CONJ_TAC THENL [ASM_REWRITE_TAC[]; CONJ_TAC THENL [ARITH_TAC; ASM_REWRITE_TAC[]]]; ALL_TAC ]) THEN
         SUBGOAL_THEN `(i' + 1) MOD 2 EXP dimindex (:64) = i' + 1` SUBST1_TAC THENL
           [ REWRITE_TAC[DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ARITH_TAC ]); TRY ((* premise identity: region=inner-back rule=Preservation component=counter transition=back-edge *) (* (3.3) inner back edge: the decoded b.ne is taken while the counter is positive *) X_GEN_TAC `i':num` THEN STRIP_TAC THEN VAL_INT64_TAC `i':num` THEN X86_SIM_TAC BIGNUM_MADD_EXEC (1--1) THEN ASM_REWRITE_TAC[]); TRY ((* premise identity: region=inner-exit rule=Exit component=store-frame transition=store *) (* (3.4a) inner exit store isolation (T11.32.6): the stored sub-block is contained in the destination array, so the array's non-overlap transfers to it.  These facts are established unconditionally before the simulation attempt, so an unchanged residual still records that the containment itself succeeded; it is not hidden behind a single `TRY` around the whole exit. *) SUBGOAL_THEN `contained ((word_add (word z) (word (8 * i))):int64,8) ((word z):int64,8 * p)` ASSUME_TAC THENL [ MATCH_MP_TAC REGION_SUBBLOCK_CONTAINED THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `ALL (nonoverlapping ((word_add (word z) (word (8 * i))):int64,8)) [(word pc):int64,143; (word x):int64,8 * m; (word y):int64,8 * n]` (STRIP_ASSUME_TAC o REWRITE_RULE[ALL]) THENL [ MATCH_MP_TAC SUBBLOCK_NONOVERLAPPING THEN MAP_EVERY EXISTS_TAC [`(word z):int64`; `8 * p:num`] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN  ALL_TAC) THEN TRY ((* premise identity: region=inner-exit rule=Exit component=simulation transition=store *) (* (3.4b) inner exit simulation (non-discarding): the decoded b.ne is not taken and the low limb is stored; the carried relation must become the outer invariant at i+1.  `ARM_VSTEPS_TAC` keeps the pre-store arithmetic in scope so the conservation step can use it (T11.34.1).  The store is step 2, so the stepper is split after step 1 and the pre-store remainder `R` is ghosted there.  The pre-canon rewrite is the same one `ARM_SIM_TAC` performs, so the `bignum` register reads and byte regions are in the shape the lemmas match. *) REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN X86_VSTEPS_KEEP_TAC BIGNUM_MADD_EXEC [`R13`; `R14`; `R15`; `RSI`; `RBP`] (1--1) THEN TRY (ABBREV_TAC `Rghost = nsum ({j:num | j < p} DELETE i) (\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) (s1:x86state)))`) THEN  X86_VSTEPS_KEEP_TAC BIGNUM_MADD_EXEC [`R13`; `R14`; `R15`; `RSI`; `RBP`] (2--7) THEN (* premise identity: region=inner-exit rule=Exit component=stability transition=store *) (* XCII.396: the decoded store/carry chain, not a stability fiction.  From the
        exit entry: s1 after the not-taken `jne`, s2 after `add %r13,(%rsi)`
        (the store), s3 after `adc $0,%r14`, s4 after `adc $0,%r15`, s5 after
        `mov %r14,%r13`, s6 after `mov %r15,%r14`, s7 after `add $8,%rsi`.  The
        low limb leaves R13 at the store; the two carries land in R14 and R15;
        the two `mov`s shift the accumulator down for the next outer pass. *)
        SUBGOAL_THEN `read R14 (s3:x86state) = word_add (read R14 s2) (word (bitval (read CF s2))) /\
                      read R15 s4 = word_add (read R15 s3) (word (bitval (read CF s3))) /\
                      read R13 s7 = read R14 s4 /\ read R14 s7 = read R15 s5 /\
                      read R15 s7 = read R15 s5 /\
                      read RSI s7 = word_add (read RSI s6) (word 8)` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; ALL_TAC ] THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[VAL_WORD_SUB_EQ_0] THEN ASM_REWRITE_TAC[]) THEN TRY ((* premise identity: region=inner-exit rule=Exit component=carriers transition=store *) (* XCII.178: the exit is generated from the derived decomposition (T11.34.1). Derived relations: (1)*[pre-store partition: Z_k = B^k*z_k + R] ((1), definitional) + (1)*[pre-store decode: Z_k = Σ B^j*z_j] ((1), definitional) + (1)*[A = C_k + z_k + P_k] ((2), decoded) + (-1)*[decoded per-pass step] ((3), decoded) + (1)*[store-frame partition: Z_{k+1} = B^k*z'_k + R] ((4), kernel-lemma) + (1)*[post-store decode: Z_{k+1} = Σ B^j*z'_j] ((4), definitional) + (1)*[partial-sum extension: S_{k+1} = S_k + B^k*P_k] ((5), kernel-lemma). NESTED_CONSERVATION uses the derived coefficients B = 2 EXP 64 and B^i = 2 EXP (64 * i). *) report_conj "EXIT_CONJ" THEN CONJ_TAC THENL
 [ SUBGOAL_THEN `8 * (i + 1) = 8 * i + 8` SUBST1_TAC THENL [ ARITH_TAC ; REWRITE_TAC[WORD_ADD; WORD_ADD_ASSOC] ] ;
   ASM_REWRITE_TAC[] THEN
   REWRITE_TAC[GSYM ADD1; NSUM_APPEND_ONE] THEN REWRITE_TAC[EXP_MULT; SUB_0; GSYM ADD_ASSOC] THEN
   SUBGOAL_THEN `nsum {k:num | k < MIN (SUC i) m - (SUC i - n)} (\k. c4 k) = 0` ASSUME_TAC THENL
    [ MATCH_MP_TAC NSUM_EQ_0 THEN X_GEN_TAC `k:num` THEN REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN
      MATCH_MP_TAC (SPEC `k:num` (REWRITE_RULE[GSYM ADD1] (ASSUME `forall t. t < MIN (i + 1) m - ((i + 1) - n) - 0 ==> c4 t = 0`))) THEN
      REWRITE_TAC[SUB_0] THEN FIRST_X_ASSUM ACCEPT_TAC ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `bitval (read CF s3) = bitval (2 EXP 64 <= val (read R14 s0) + 0 + bitval (2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + val (read R13 s0)))` (fun th -> REWRITE_TAC[SYM th]) THENL
    [ MATCH_MP_TAC BITVAL_CONG THEN MATCH_ACCEPT_TAC (ASSUME `read CF s3 <=> 2 EXP 64 <= val (read R14 s0) + 0 + bitval (2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + val (read R13 s0))`) ; ALL_TAC ] THEN
   SUBGOAL_THEN `bitval (read CF s2) = bitval (2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + val (read R13 s0))` (fun th -> REWRITE_TAC[SYM th]) THENL
    [ MATCH_MP_TAC BITVAL_CONG THEN MATCH_ACCEPT_TAC (ASSUME `read CF s2 <=> 2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + val (read R13 s0)`) ; ALL_TAC ] THEN
   REWRITE_TAC[ASSUME `nsum {k:num | k < MIN (SUC i) m - (SUC i - n)} (\k. c4 k) = 0`] THEN
   REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES] THEN
   SUBGOAL_THEN `(2 EXP 64) EXP SUC i = 2 EXP (64 * i) * 2 EXP 64` SUBST1_TAC THENL
    [ REWRITE_TAC[EXP_SUC_RIGHT] THEN REWRITE_TAC[GSYM EXP_MULT] ; ALL_TAC ] THEN
   REWRITE_TAC[GSYM EXP_MULT] THEN
   CONV_TAC (REWRITE_CONV[GSYM ADD_ASSOC]) THEN
   (* The conservation is now the finite NUM_RING lemma MADD_EXIT_STORE_CONSERVATION
      (T11.65.6k): no tactic walks the 305-hypothesis context.  Its twelve
      premises are supplied from the decoded state, each at its root cause. *)
   MATCH_MP_TAC (ISPECL  [ `2 EXP 64` ; `2 EXP (2 * 64)` ; `2 EXP (3 * 64)` ; `2 EXP (64 * i)` ; `nsum {k:num | k < MIN (SUC i) m - (SUC i - n)} (\k. c4 k)` ; `nsum {j:num | j < MIN (SUC i) m - (SUC i - n)} (\j. bigdigit b (i - ((SUC i) - n + j)) * bigdigit a ((SUC i) - n + j))` ; `h0:num` ; `l0:num` ; `val (read R13 s0)` ; `val (read R14 s0)` ; `val (read R15 s0)` ; `bitval (read CF s2)` ; `bitval (read CF s3)` ; `val ((word_add (read R14 s0) (word (bitval (read CF s2)))):int64)` ; `val ((word_add (read R15 s0) (word (bitval (read CF s3)))):int64)` ; `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)` ; `val (word_add (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) (read R13 s0))` ; `Rghost:num` ; `(read (memory :> bytes (word z,8 * p)) s1):num` ; `read (memory :> bytes (word z,8 * p)) s7` ; `nsum {r101:num | r101 < i} (\r101. 2 EXP (64 * r101) * nsum {k1:num | k1 < MIN (SUC r101) m - (SUC r101 - n)} (\k1. c4 k1))` ; `nsum {r101:num | r101 < i} (\r101. 2 EXP (64 * r101) * nsum {k1:num | k1 < MIN (SUC r101) m - (SUC r101 - n)} (\k1. bigdigit b (r101 - (SUC r101 - n + k1)) * bigdigit a (SUC r101 - n + k1)))` ; `nsum {r101:num | r101 < i} (\r101. 2 EXP (64 * r101) * nsum {k1:num | k1 < MIN (SUC r101) m - (SUC r101 - n)} (\k1. bigdigit b (r101 - (SUC r101 - n + k1)) * bigdigit a (SUC r101 - n + k1))) + 2 EXP (64 * i) * nsum {j:num | j < MIN (SUC i) m - (SUC i - n)} (\j. bigdigit b (i - ((SUC i) - n + j)) * bigdigit a ((SUC i) - n + j))` ; `c:num` ] MADD_EXIT_STORE_CONSERVATION) THEN
   REPEAT CONJ_TAC THENL
    [ REFL_TAC ;
     SUBGOAL_THEN `2 * 64 = 64 + 64` SUBST1_TAC THENL [ ARITH_TAC ; REWRITE_TAC[EXP_ADD] ] ;
     SUBGOAL_THEN `3 * 64 = 2 * 64 + 64` SUBST1_TAC THENL [ ARITH_TAC ; REWRITE_TAC[EXP_ADD] ] ;
     FIRST_X_ASSUM (fun th -> ACCEPT_TAC (REWRITE_RULE[SUB_0; GSYM ADD1] th)) ;
     MATCH_ACCEPT_TAC (ASSUME `nsum {k:num | k < MIN (SUC i) m - (SUC i - n)} (\k. c4 k) = 0`) ;
     FIRST_X_ASSUM (fun th -> ACCEPT_TAC (REWRITE_RULE[GSYM ADD1] (ASSUME `2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + read (memory :> bytes (word z,8 * p)) s1 + 2 EXP (3 * 64) * nsum {r101 | r101 < i} (\r101. 2 EXP (64 * r101) * nsum {k | k < MIN (r101 + 1) m - ((r101 + 1) - n)} (\k. c4 k)) = c + nsum {r101 | r101 < i} (\r101. 2 EXP (64 * r101) * nsum {k | k < MIN (r101 + 1) m - ((r101 + 1) - n)} (\k. bigdigit b (r101 - (((r101 + 1) - n) + k)) * bigdigit a (((r101 + 1) - n) + k)))`))) ;
     REFL_TAC ;
     MATCH_MP_TAC (ISPECL [ `2 EXP 64` ; `read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1` ; `read R13 s0` ; `(val (word_add (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) (read R13 s0))):num` ; `read CF s2` ] MADD_STORE_CARRY) THEN REPEAT CONJ_TAC THENL
      [ REFL_TAC ;
        REFL_TAC ;
        MATCH_ACCEPT_TAC (ASSUME `read CF s2 <=> 2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + val (read R13 s0)`) ] ;
     MATCH_MP_TAC ((ISPECL [ `2 EXP 64` ; `read R14 s0` ; `read CF s2` ; `read CF s3` ; `val (word_add (read R14 s0) (word (bitval (read CF s2))))` ] MADD_SHIFT_CARRY)) THEN REPEAT CONJ_TAC THENL
      [ REFL_TAC ;
        REFL_TAC ;
        MATCH_ACCEPT_TAC (REWRITE_RULE[SYM (MATCH_MP BITVAL_CONG (ASSUME `read CF s2 <=> 2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + val (read R13 s0)`)) ; ADD_CLAUSES] (ASSUME `read CF s3 <=> 2 EXP 64 <= val (read R14 s0) + 0 + bitval (2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + val (read R13 s0))`)) ] ;
     SUBGOAL_THEN `2 EXP 64 = 18446744073709551616` ASSUME_TAC THENL
      [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
     SUBGOAL_THEN
      `2 EXP (2 * 64) = 18446744073709551616 * 18446744073709551616`
      ASSUME_TAC THENL
      [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
     SUBGOAL_THEN `val (read R15 s0) + 1 < 18446744073709551616` ASSUME_TAC THENL
      [ MATCH_MP_TAC ((ISPECL [ `18446744073709551616` ; `val (read R13 s0)` ; `val (read R14 s0)` ; `val (read R15 s0)` ; `h0:num` ; `l0:num` ; `nsum {j:num | j < MIN (SUC i) m - (SUC i - n)} (\j. bigdigit b (i - ((SUC i) - n + j)) * bigdigit a ((SUC i) - n + j))` ] MADD_EXIT_TOP_BOUND_X)) THEN REPEAT CONJ_TAC THENL
        [ MATCH_ACCEPT_TAC (SYM (ASSUME `2 EXP 64 = 18446744073709551616`)) ;
          FIRST_X_ASSUM (fun th -> ACCEPT_TAC (REWRITE_RULE[SUB_0; GSYM ADD1; (ASSUME `nsum {k:num | k < MIN (SUC i) m - (SUC i - n)} (\k. c4 k) = 0`) ; MULT_CLAUSES; ADD_CLAUSES; (ASSUME `2 EXP 64 = 18446744073709551616`); (ASSUME `2 EXP (2 * 64) = 18446744073709551616 * 18446744073709551616`)] th)) ;
          MATCH_ACCEPT_TAC (REWRITE_RULE[(ASSUME `2 EXP 64 = 18446744073709551616`)] (ASSUME `h0 < 2 EXP 64`)) ;
          MATCH_ACCEPT_TAC (REWRITE_RULE[(ASSUME `2 EXP 64 = 18446744073709551616`)] (ASSUME `l0 < 2 EXP 64`)) ;
          MATCH_MP_TAC (ISPECL [ `a:num` ; `b:num` ; `m:num` ; `n:num` ; `i:num` ] MADD_EXIT_SUM_BOUND) THEN MATCH_ACCEPT_TAC (ASSUME `m < 2 EXP 64`) ] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `bitval (read CF s3) <= 1` ASSUME_TAC THENL
      [ MATCH_ACCEPT_TAC (ISPEC `(read CF s3):bool` BITVAL_BOUND) ; ALL_TAC ] THEN
     MATCH_MP_TAC ((ISPECL [ `18446744073709551616` ; `read R15 s0` ; `read CF s3` ; `val (word_add (read R15 s0) (word (bitval (read CF s3))))` ] MADD_SHIFT_NO_TOP)) THEN REPEAT CONJ_TAC THENL
      [ MATCH_ACCEPT_TAC (SYM (ASSUME `2 EXP 64 = 18446744073709551616`)) ;
        REFL_TAC ;
        UNDISCH_TAC `val (read R15 s0) + 1 < 18446744073709551616` THEN UNDISCH_TAC `bitval (read CF s3) <= 1` THEN REWRITE_TAC[ASSUME `2 EXP 64 = 18446744073709551616`] THEN ARITH_TAC ] ;
     REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN (fun (asl,w) -> let tm = `2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + nsum ({j:num | j < p} DELETE i) (\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s1))` in let tb = `(\j:num. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s1)) i + nsum ({j:num | j < p} DELETE i) (\j:num. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s1))` in let sv = find (fun v -> fst (dest_var v) = "s1") (frees w) in let ty = type_of sv in let fix t = match type_vars_in_term t with [] -> t | tv::_ -> inst [(tv,ty)] t in let tm' = fix tm in let tb' = fix tb in (MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC tm' THEN CONJ_TAC THENL [ REWRITE_TAC[BIGNUM_FROM_MEMORY] THEN MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC tb' THEN CONJ_TAC THENL [ MATCH_MP_TAC (GSYM NSUM_DELETE) THEN REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM; AND_CLAUSES] THEN ASM_REWRITE_TAC[]; BETA_TAC THEN REWRITE_TAC[] ]; ASM_REWRITE_TAC[] ]) (asl,w)) ;
     MATCH_MP_TAC (ISPECL [ `word z:int64` ; `p:num` ; `i:num` ; `(val (word_add (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) (read R13 s0))):num` ; `s1:x86state` ; `s7:x86state` ; `Rghost:num` ] BIGNUM_FROM_MEMORY_POINTWISE_FRAME) THEN
      REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; NSUM_DELETE] THEN ASM_REWRITE_TAC[] THEN
      REPEAT CONJ_TAC THENL
       [ MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(word_add (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) (read R13 s0)):int64` VAL_BOUND)) ;
         MATCH_ACCEPT_TAC (SYM (ISPEC `(word_add (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) (read R13 s0)):int64` WORD_VAL)) ;
         X_GEN_TAC `j:num` THEN STRIP_TAC THEN SUBGOAL_THEN `8 * p < 2 EXP 64` ASSUME_TAC THENL [ EVERY_ASSUM (fun th -> try let th1 = REWRITE_RULE[ALL; NONOVERLAPPING_CLAUSES] th in MAP_EVERY (fun q -> try MP_TAC (MATCH_MP (ONCE_REWRITE_RULE[IMP_CONJ] NONOVERLAPPING_IMP_SMALL_2) q) with _ -> ALL_TAC) (CONJUNCTS th1) with _ -> ALL_TAC) THEN UNDISCH_TAC `i < p` THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `!jj:num. jj < p /\ ~(jj = i) ==> nonoverlapping ((word_add (word z) (word (8 * i))):int64,8) ((word_add (word z) (word (8 * jj))):int64,8)` ASSUME_TAC THENL [ MATCH_MP_TAC WITHIN_ARRAY_POINTWISE THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word (8 * i))):int64,8) ((word_add (word z) (word (8 * j))):int64,8)` ASSUME_TAC THENL [ FIRST_X_ASSUM MATCH_MP_TAC THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN RULE_ASSUM_TAC (fun th -> try let l,r = dest_eq (concl th) in if is_var r && fst (dest_var r) <> "s1" && is_const (fst (strip_comb l)) && fst (dest_const (fst (strip_comb l))) = "write" then SYM th else th with _ -> th) THEN ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC ;
         (fun (asl,w) -> let tm = `2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + nsum ({j:num | j < p} DELETE i) (\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s1))` in let tb = `(\j:num. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s1)) i + nsum ({j:num | j < p} DELETE i) (\j:num. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s1))` in let sv = find (fun v -> fst (dest_var v) = "s1") (frees w) in let ty = type_of sv in let fix t = match type_vars_in_term t with [] -> t | tv::_ -> inst [(tv,ty)] t in let tm' = fix tm in let tb' = fix tb in (MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC tm' THEN CONJ_TAC THENL [ REWRITE_TAC[BIGNUM_FROM_MEMORY] THEN MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC tb' THEN CONJ_TAC THENL [ MATCH_MP_TAC (GSYM NSUM_DELETE) THEN REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM; AND_CLAUSES] THEN ASM_REWRITE_TAC[]; BETA_TAC THEN REWRITE_TAC[] ]; ASM_REWRITE_TAC[] ]) (asl,w)) ] ]
 ] THEN ALL_TAC) ] ]); X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN X86_SIM_TAC BIGNUM_MADD_EXEC (1--2) THEN ASM_REWRITE_TAC[]; (* TEKMERION_MADD_STITCH *)
GHOST_INTRO_TAC `cout:int64` `read R13` THEN X86_SIM_TAC BIGNUM_MADD_EXEC (1--3) THEN (* XCII.180: the exit consumes the discovered invariant I = Z + W*C - S, W = 2 EXP (64 * val X9), C = val X6 + B*val X7; the ghost steps W' = B*W, so D_T I = W*(per-pass) = 0.  T11.39.7 obligations follow: init, back edge, exactness, exit. *)
SUBGOAL_THEN `2 EXP (64 * 0) = 1` ASSUME_TAC THENL
[ (TRY (REWRITE_TAC[EXP; MULT_CLAUSES]) THEN (fun g -> Printf.printf "EXIT_OPEN_0\n%!"; ALL_TAC g)) ;
SUBGOAL_THEN `!v:num. 2 EXP (64 * (v + 1)) = 2 EXP 64 * 2 EXP (64 * v)` ASSUME_TAC THENL
[ (TRY (GEN_TAC THEN SUBGOAL_THEN `64 * (v + 1) = 64 * v + 64` SUBST1_TAC THENL [ARITH_TAC; REWRITE_TAC[EXP_ADD; MULT_AC]]) THEN (fun g -> Printf.printf "EXIT_OPEN_1\n%!"; ALL_TAC g)) ;
SUBGOAL_THEN `val (read R13 s3) + 2 EXP 64 * val (read R14 s3) < 2 EXP 128` ASSUME_TAC THENL
[ (TRY (SUBGOAL_THEN `!a:num b:num. a < 2 EXP 64 /\ b < 2 EXP 64 ==> a + 2 EXP 64 * b < 2 EXP 128` ASSUME_TAC THENL [ ARITH_TAC ; SUBGOAL_THEN `val (read R13 s3) < 2 EXP 64` ASSUME_TAC THENL [ MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(read R13 s3):int64` VAL_BOUND)); ALL_TAC ] THEN SUBGOAL_THEN `val (read R14 s3) < 2 EXP 64` ASSUME_TAC THENL [ MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(read R14 s3):int64` VAL_BOUND)); ALL_TAC ] THEN FIRST_X_ASSUM MATCH_MP_TAC THEN ASM_REWRITE_TAC[] ]) THEN (fun g -> Printf.printf "EXIT_OPEN_2\n%!"; ALL_TAC g)) ;
SUBGOAL_THEN `2 EXP (64 * val (read R10 s3)) * (2 EXP 64*val (read R14 s3) + val (read R13 s3)) + bignum_from_memory(word z,p) s3 + 2 EXP (3 * 64)*nsum {r101 | r101 < val (read R10 s3)} (\r101. 2 EXP (64 * r101) * nsum {k | k < (MIN (r101 + 1) m) - ((r101 + 1) - n)} (\k. c4 k)) = c + nsum {r101 | r101 < val (read R10 s3)} (\r101. 2 EXP (64 * r101) * nsum {k | k < (MIN (r101 + 1) m) - ((r101 + 1) - n)} (\k. (bigdigit b (r101 - (((r101 + 1) - n) + k)) * bigdigit a (((r101 + 1) - n) + k))))` ASSUME_TAC THENL
[ (TRY (REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[]) THEN (fun g -> Printf.printf "EXIT_OPEN_3\n%!"; ALL_TAC g)) ;
(let dA_def : term = `dA = \u:num. val (read (memory :> bytes64 (word_add (word x) (word (8 * u)))) (s3:x86state))` in
let dB_def : term = `dB = \u:num. val (read (memory :> bytes64 (word_add (word y) (word (8 * u)))) (s3:x86state))` in
let s_named : term = `nsum {x9 | x9 < p} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. dA ((x9 + 1) - n + k1) * dB (x9 - ((x9 + 1) - n + k1))))` in
let t_rhs : term = `nsum {i,j | i < m /\ j < n /\ i + j < p} (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))` in
let d_rhs : term = `nsum {k | k < p} (\k. 2 EXP (64 * k) * nsum {i,j | i < m /\ j < n /\ i + j = k} (\(i,j). dA i * dB j))` in
let s_inline : term = `nsum {x9 | x9 < p} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s3) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s3)))` in
let s_big : term = `nsum {r101 | r101 < p} (\r101. 2 EXP (64 * r101) * nsum {k1 | k1 < (MIN (r101 + 1) m) - ((r101 + 1) - n)} (\k1. bigdigit b (r101 - (((r101 + 1) - n) + k1)) * bigdigit a (((r101 + 1) - n) + k1)))` in
let eqA : term = `(\u:num. val (read (memory :> bytes64 (word_add (word x) (word (8 * u)))) (s3:x86state))) = dA` in
let eqB : term = `(\u:num. val (read (memory :> bytes64 (word_add (word y) (word (8 * u)))) (s3:x86state))) = dB` in
let sA : term = `nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i)` in
let sB : term = `nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j)` in
let bridge_lhs : term = vsubst [d_rhs, `dr:num`] `(dr + c) MOD (2 EXP (64 * p))` in
let bridge_tm : term = mk_eq (bridge_lhs, `lowdigits (a * b + c) p`) in
ABBREV_TAC dA_def THEN ABBREV_TAC dB_def THEN
(fun g -> dump_all "PRE_S1" g) THEN SUBGOAL_THEN (mk_eq (s_inline, s_named)) (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
 [REWRITE_TAC[GSYM (ASSUME eqA); GSYM (ASSUME eqB); BETA_THM]; ALL_TAC] THEN
(fun g -> dump_all "PRE_S2" g) THEN SUBGOAL_THEN (mk_eq (s_named, t_rhs)) (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
 [REWRITE_TAC[REINDEX]; ALL_TAC] THEN
(fun g -> dump_all "PRE_S3" g) THEN SUBGOAL_THEN (mk_eq (t_rhs, d_rhs)) (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
 [REWRITE_TAC[GSYM DIAG_TRUNC]; ALL_TAC] THEN
(fun g -> dump_all "PRE_S4" g) THEN SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) (s3:x86state) < 2 EXP (64 * p)` ASSUME_TAC THENL
 [REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN MATCH_ACCEPT_TAC (ISPECL [`p:num`; `word z:int64`; `s3:x86state`] BIGNUM_FROM_MEMORY_BOUND); ALL_TAC] THEN
(fun g -> dump_all "PRE_S5" g) THEN SUBGOAL_THEN (mk_eq (sA, `a:num`)) ASSUME_TAC THENL
 [MATCH_MP_TAC (ISPECL [`word x:int64`; `dA:num->num`; `m:num`; `a:num`; `s3:x86state`] SUM_RECOVER) THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
(fun g -> dump_all "PRE_S6" g) THEN SUBGOAL_THEN (mk_eq (sB, `b:num`)) ASSUME_TAC THENL
 [MATCH_MP_TAC (ISPECL [`word y:int64`; `dB:num->num`; `n:num`; `b:num`; `s3:x86state`] SUM_RECOVER) THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
(fun g -> dump_all "PRE_S7" g) THEN SUBGOAL_THEN bridge_tm ASSUME_TAC THENL
 [REWRITE_TAC[BRIDGE_POS] THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
(* T11.65.6d: the conservation now compares like with like.  The transported *)
(* outer invariant carries `bigdigit b(...) * bigdigit a(...)`; CONJ1 needs   *)
(* the `dA`/`dB` diagonal.  The operand frames at s3 (`read bytes x = a`,     *)
(* `read bytes y = b`) and `BIGDIGIT_BIGNUM_FROM_MEMORY` identify each limb; *)
(* the index reindexing is the already-proved `REINDEX`/`DIAG_TRUNC` chain.   *)
(fun g -> dump_all "PRE_BIG" g) THEN
SUBGOAL_THEN (mk_eq (s_big, d_rhs)) (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
 [ MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC s_inline THEN CONJ_TAC THENL
    [ MATCH_MP_TAC (ISPECL [`m:num`; `n:num`; `p:num`; `a:num`; `b:num`;
                            `word x:int64`; `word y:int64`; `s3:x86state`]
                           MADD_BIGDIGIT_SUM_READ) THEN
      CONJ_TAC THENL [ ASM_REWRITE_TAC[] ; ASM_REWRITE_TAC[] ] ;
      MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC s_named THEN CONJ_TAC THENL
       [ REWRITE_TAC[GSYM (ASSUME eqA); GSYM (ASSUME eqB); BETA_THM] ;
         MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC t_rhs THEN CONJ_TAC THENL
          [ REWRITE_TAC[REINDEX] ;
            REWRITE_TAC[GSYM DIAG_TRUNC] ] ] ] ;
    ALL_TAC ] THEN
(fun g -> dump_all "PRE_CONJ" g) THEN CONJ_TAC THENL
 [(fun g -> dump_all "T1_IN" g) THEN
  (* T11.65.6b: cancel the defined `c4` overflow sum from the transported     *)
  (* outer invariant using `C4_OVERFLOW_ZERO_X86` (derived from the c4        *)
  (* definition + the range bound), so the conservation is the exact equation  *)
  (* CONJ1 needs.  This is a derived zero, not a free-slack hypothesis.       *)
  SUBGOAL_THEN `2 EXP (3 * 64) * nsum {r101 | r101 < p} (\r101. 2 EXP (64 * r101) * nsum {k1 | k1 < (MIN (r101 + 1) m) - ((r101 + 1) - n)} (\k1. c4 k1)) = 0`
    (fun c4z -> RULE_ASSUM_TAC (REWRITE_RULE [c4z; ADD_CLAUSES]))
  THENL
   [ MATCH_MP_TAC C4_OVERFLOW_ZERO_X86 THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC bridge_lhs THEN CONJ_TAC THENL
   [MATCH_MP_TAC (ISPECL [`2 EXP (64 * p):num`; `c:num`; d_rhs; `2 EXP 64 * val (read R14 s3) + val (cout:int64):num`; `read (memory :> bytes (word z,8 * p)) (s3:x86state):num`] CONJ1) THEN (fun g -> dump_full "CONJ1_PREMISE" g) THEN ASM_REWRITE_TAC[] THEN record_conservation_refusal "cons-exit";
    ASM_REWRITE_TAC[]];
  DISCH_TAC THEN (fun g -> dump_all "T2_IN" g) THEN
  (* T11.65.6d/XCII.390: the `c4` overflow channel is a proved zero (C4_PREFIX_INDEX
     + C4_OVERFLOW_ZERO_X86), already cancelled in the T1 branch.  T2 is a separate
     conjunct of CONJ_TAC, so it must cancel the same derived zero before the
     transported invariant can match EXIT_CARRY_S's premise; not a new hypothesis. *)
  SUBGOAL_THEN `2 EXP (3 * 64) * nsum {r101 | r101 < p} (\r101. 2 EXP (64 * r101) * nsum {k1 | k1 < (MIN (r101 + 1) m) - ((r101 + 1) - n)} (\k1. c4 k1)) = 0`
    (fun c4z -> RULE_ASSUM_TAC (REWRITE_RULE [c4z; ADD_CLAUSES]))
  THENL [ MATCH_MP_TAC C4_OVERFLOW_ZERO_X86 THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `a < 2 EXP (64 * m)` ASSUME_TAC THENL
   [SUBGOAL_THEN `a = read (memory :> bytes (word x,8 * m)) (s3:x86state)` (fun th -> REWRITE_TAC[th]) THENL
     [ASM_REWRITE_TAC[]; REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN MATCH_ACCEPT_TAC (ISPECL [`m:num`; `word x:int64`; `s3:x86state`] BIGNUM_FROM_MEMORY_BOUND)];
    ALL_TAC] THEN
  (fun g -> dump_all "Q2" g) THEN SUBGOAL_THEN `b < 2 EXP (64 * n)` ASSUME_TAC THENL
   [SUBGOAL_THEN `b = read (memory :> bytes (word y,8 * n)) (s3:x86state)` (fun th -> REWRITE_TAC[th]) THENL
     [ASM_REWRITE_TAC[]; REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN MATCH_ACCEPT_TAC (ISPECL [`n:num`; `word y:int64`; `s3:x86state`] BIGNUM_FROM_MEMORY_BOUND)];
    ALL_TAC] THEN
  (fun g -> dump_all "Q3" g) THEN SUBGOAL_THEN `a * b < 2 EXP (64 * p)` ASSUME_TAC THENL
   [MATCH_MP_TAC (ISPECL [`a:num`; `b:num`; `m:num`; `n:num`; `p:num`] PROD_BOUND) THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  (fun g -> dump_all "Q4" g) THEN SUBGOAL_THEN (mk_eq (d_rhs, `a * b:num`)) ASSUME_TAC THENL
   [MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC t_rhs THEN CONJ_TAC THENL
     [REWRITE_TAC[DIAG_TRUNC];
      MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC `nsum {i,j | i < m /\ j < n} (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))` THEN CONJ_TAC THENL
       [MATCH_MP_TAC TRUNCEQ THEN ASM_REWRITE_TAC[];
        SUBGOAL_THEN `a * b = nsum {i,j | i < m /\ j < n} (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))` ASSUME_TAC THENL
         [MATCH_MP_TAC BIGPROD THEN ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]]]];
    ALL_TAC] THEN
  (fun g -> dump_all "Q5" g) THEN TRY (SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) (s3:x86state) = (a * b + c) MOD (2 EXP (64 * p))` ASSUME_TAC THENL
   [(MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC bridge_lhs THEN CONJ_TAC THENL
     [MATCH_MP_TAC (ISPECL [`2 EXP (64 * p):num`; `c:num`; d_rhs; `2 EXP 64 * val (read R14 s3) + val (cout:int64):num`; `read (memory :> bytes (word z,8 * p)) (s3:x86state):num`] CONJ1) THEN (fun g -> dump_full "CONJ1_PREMISE" g) THEN ASM_REWRITE_TAC[];
      ASM_REWRITE_TAC[lowdigits]] THEN NO_TAC);
    ALL_TAC]) THEN
  (fun g -> dump_all "Q6" g) THEN SUBGOAL_THEN `0 < p` ASSUME_TAC THENL
   [SUBGOAL_THEN `~(p = 0)` ASSUME_TAC THENL [ASM_REWRITE_TAC[]; UNDISCH_TAC `~(p = 0)` THEN ARITH_TAC]; ALL_TAC] THEN
  MATCH_MP_TAC (ISPECL [`p:num`; `a:num`; `b:num`; `c:num`; d_rhs; `read (memory :> bytes (word z,8 * p)) (s3:x86state):num`; `val (read R14 s3):num`; `val (cout:int64):num`] EXIT_CARRY_S) THEN ASM_REWRITE_TAC[]]) ] ] ] ] ] ])) g
  with e ->
    Printf.printf "ANSWER_EXCEPTION: %s\n%!" (Printexc.to_string e);
    raise e)
)

) with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;
report_goals ();;
let remaining_goals =
  match p () with ((_,gl,_)::_) -> List.length gl | [] -> 0;;
(if remaining_goals > 0 || !conservation_refusals <> [] then
   Printf.printf
     "===MANDATORY_CONSERVATION_REFUSED count=%d===\n===HARNESS_FAIL_CLOSED remaining_goals=%d===\n%!"
     (List.length !conservation_refusals) remaining_goals
 else Printf.printf "===HARNESS_CLOSED===\n%!");;
print_string "===END===\n";;
flush stdout;;
if remaining_goals > 0 || !conservation_refusals <> [] then exit 2;;
