# XCII.124 — the telescoping theorem in the kernel, and the Rust rule bound to it (T11.22.9)

Scope: prove the general telescoping identity once in HOL Light and bind
`SummationCertificate` to the kernel fact it instantiates. Base commit `e780ca4`
(`staging`). No proof construction was added to the benchmark path; no HOL
rebuild; no network.

## Resources

`free -g` before any run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          61          14           1          49          64
Swap:            125           0         125
```

Cap = min(12 GiB, 64/3 = 21.3 GiB) = **12 GiB**. The kernel run and every cargo
invocation below ran through `tools/cap.sh`. The proof run's wrapper line is
`cap.sh: group=1515813 rc=0 sampled_group_peak_rss_kb=129508
max_process_vmhwm_kb=111152` (0.13 GiB peak).

The run reuses the existing stamped HOL Light image at
`.bench/hol-light-stamp3`; no image was rebuilt. The stamped kernel exposes
`stamp_of : thm -> int list`; the three permitted axioms are allocated ids
`1 = ETA_AX`, `2 = SELECT_AX`, `3 = INFINITY_AX`.

## The kernel proof

Script: `tools/telescope_check.ml`. Run command (exactly):

```
cat tools/telescope_check.ml | .bench/hol-light-stamp3/hol.sh
```

Exit status `0`; `check_axioms ()` passed (it prints nothing on success). The
four report lines (the leading `#` in the raw log is the OCaml toplevel prompt):

```
NSUM_0 hyps=0 mask=[1,2,3] sha256=f530c23c00c1c2cb1979fd4c9e24191951a8cac95f111ed93f9ef1d06f31aedd statement=forall f. seq_sum f 0 = 0
NSUM_SUC hyps=0 mask=[1,2,3] sha256=d102094626489a6f9c2cdcbef6f29e116da892840542e2fca9e0b40a2988df54 statement=forall f n. seq_sum f (SUC n) = seq_sum f n + f n
TELESCOPE_STEP hyps=0 mask=[1,2,3] sha256=4390d2c1d9b7c8f0d9740ee67ea6dfcb9dbaee51d3dbd3cadab3dddba05f66ed statement=forall A p. (forall n. A (SUC n) = A n + p n) ==> (forall N. A N = A 0 + seq_sum p N)
TELESCOPE_WEIGHTED hyps=0 mask=[1,2,3] sha256=f781f654b1af17fa35087c30966f426d29e73a261e216d9c2b8e9059b661066a statement=forall A w p. (forall n. A (SUC n) = A n + w n * p n) ==> (forall N. A N = A 0 + seq_sum (\k. w k * p k) N)
===TELESCOPE_OK===
```

| theorem | statement | hyps | axiom mask | statement SHA-256 |
|---|---|---|---:|---|
| `NSUM_0` | `forall f. seq_sum f 0 = 0` | 0 | `[1,2,3]` | `f530c23c…31aedd` |
| `NSUM_SUC` | `forall f n. seq_sum f (SUC n) = seq_sum f n + f n` | 0 | `[1,2,3]` | `d1020946…88df54` |
| `TELESCOPE_STEP` | `forall A p. (forall n. A (SUC n) = A n + p n) ==> (forall N. A N = A 0 + seq_sum p N)` | 0 | `[1,2,3]` | `4390d2c1…5f66ed` |
| `TELESCOPE_WEIGHTED` | `forall A w p. (forall n. A (SUC n) = A n + w n * p n) ==> (forall N. A N = A 0 + seq_sum (\k. w k * p k) N)` | 0 | `[1,2,3]` | `f781f654…1066a` |

`TELESCOPE_STEP` is proved by `INDUCT_TAC` on `N` using only the recurrence
hypothesis. `TELESCOPE_WEIGHTED` is derived from it with `p := \k. w k * p k`
(`MATCH_MP_TAC` + `BETA_THM`). The carrier is `num`. HOL Light's built-in
`nsum` is set-based (`nsum {i | i < k} f`), so the script defines a separate
num-indexed recursion `seq_sum` with the kernel's recursive-definition rule; the
statement digests are over that constant, not over the set-based `nsum`.

The digests use the project convention (the same self-contained `canon` +
`sha256_hex` as `tools/w1_hol_capture.ml`): `string_of_term (concl th)` with
runs of whitespace collapsed to one space and trimmed, hashed with SHA-256
(FIPS 180-4), computed in the proving session.

### The script

```ocaml
(* tools/telescope_check.ml -- the general telescoping identity (T11.22.9).
 *
 * The Rust summation in `src/tools/arith_derive.rs` constructs
 *
 *   A_N = A_0 + SUM_{j<N} P_j
 *
 * by adding two consecutive concrete instances and observing that the
 * interior SSA state cancels.  That is a two-instance algebraic replay, not a
 * universal induction over N.  This script proves the identity once, for all N,
 * in the HOL Light kernel:
 *
 *   NSUM_0              seq_sum f 0 = 0
 *   NSUM_SUC            seq_sum f (SUC n) = seq_sum f n + f n
 *   TELESCOPE_STEP      (!n. A (SUC n) = A n + p n)
 *                         ==> !N. A N = A 0 + seq_sum p N
 *   TELESCOPE_WEIGHTED  (!n. A (SUC n) = A n + w n * p n)
 *                         ==> !N. A N = A 0 + seq_sum (\k. w k * p k) N
 *
 * The carrier is `num` (natural numbers): the simplest carrier that matches
 * how the Rust side renders the sum.  HOL Light's built-in `nsum` is set-based
 * (`nsum {i | i < k} f`), so `seq_sum` is a separate num-indexed recursion,
 * defined with the kernel's recursive-definition rule.  TELESCOPE_WEIGHTED is
 * a derived instance of TELESCOPE_STEP (`p := \k. w k * p k`); it is proved
 * so a certificate can name the weighted shape directly.
 *
 * Run (the existing stamped HOL Light image; no rebuild):
 *
 *   cat tools/telescope_check.ml | .bench/hol-light-stamp3/hol.sh
 *
 * The stamped kernel exposes `stamp_of : thm -> int list`, the per-theorem
 * axiom mask.  Axiom ids are allocated by `new_axiom`, so the three permitted
 * axioms are 1 = ETA_AX, 2 = SELECT_AX, 3 = INFINITY_AX.
 *)

(* ------------------------------------------------------------------------- *)
(* A num-indexed finite sum: the carrier the Rust rule renders.               *)
(* ------------------------------------------------------------------------- *)

let seq_sum = define
  `(seq_sum (f:num->num) 0 = 0) /\
   (!f n. seq_sum f (SUC n) = seq_sum f n + f n)`;;

let NSUM_0 = prove
  (`!f:num->num. seq_sum f 0 = 0`,
   REWRITE_TAC[seq_sum]);;

let NSUM_SUC = prove
  (`!f:num->num n. seq_sum f (SUC n) = seq_sum f n + f n`,
   REWRITE_TAC[seq_sum]);;

(* ------------------------------------------------------------------------- *)
(* The telescoping identity, by induction on N.                              *)
(* The induction uses only the recurrence hypothesis; it does not assume any  *)
(* concrete iteration index or that the recurrence holds only for the bound.  *)
(* ------------------------------------------------------------------------- *)

let TELESCOPE_STEP = prove
  (`!(A:num->num) (p:num->num).
      (!n. A (SUC n) = A n + p n) ==>
      (!N. A N = A 0 + seq_sum p N)`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN INDUCT_TAC THEN
   ASM_REWRITE_TAC[seq_sum; ADD_CLAUSES; ADD_ASSOC]);;

(* The weighted form is the same identity with the summand `w k * p k`.       *)

let TELESCOPE_WEIGHTED = prove
  (`!(A:num->num) (w:num->num) (p:num->num).
      (!n. A (SUC n) = A n + w n * p n) ==>
      (!N. A N = A 0 + seq_sum (\k. w k * p k) N)`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN
   MATCH_MP_TAC (SPECL [`A:num->num`; `\k:num. w k * p k`] TELESCOPE_STEP) THEN
   ASM_REWRITE_TAC[BETA_THM]);;

(* ------------------------------------------------------------------------- *)
(* Statement digest: the project convention.                                 *)
(*                                                                           *)
(* `canon` and `sha256_hex` are the same self-contained implementations as    *)
(* `tools/w1_hol_capture.ml`: the printed term has formatting whitespace      *)
(* collapsed (so the digest is independent of line breaking) and is hashed    *)
(* with SHA-256 (FIPS 180-4).  No external process, no non-stdlib library.    *)
(* ------------------------------------------------------------------------- *)

let canon s =
  let b = Buffer.create (String.length s) in
  let sp = ref true in
  String.iter
    (fun c ->
      if c = ' ' || c = '\n' || c = '\t' || c = '\r' then
        (if not !sp then Buffer.add_char b ' '; sp := true)
      else (Buffer.add_char b c; sp := false))
    s;
  Buffer.contents b;;

let sha256_hex (message : string) =
  let k = [|
    0x428a2f98l; 0x71374491l; 0xb5c0fbcfl; 0xe9b5dba5l;
    0x3956c25bl; 0x59f111f1l; 0x923f82a4l; 0xab1c5ed5l;
    0xd807aa98l; 0x12835b01l; 0x243185bel; 0x550c7dc3l;
    0x72be5d74l; 0x80deb1fel; 0x9bdc06a7l; 0xc19bf174l;
    0xe49b69c1l; 0xefbe4786l; 0x0fc19dc6l; 0x240ca1ccl;
    0x2de92c6fl; 0x4a7484aal; 0x5cb0a9dcl; 0x76f988dal;
    0x983e5152l; 0xa831c66dl; 0xb00327c8l; 0xbf597fc7l;
    0xc6e00bf3l; 0xd5a79147l; 0x06ca6351l; 0x14292967l;
    0x27b70a85l; 0x2e1b2138l; 0x4d2c6dfcl; 0x53380d13l;
    0x650a7354l; 0x766a0abbl; 0x81c2c92el; 0x92722c85l;
    0xa2bfe8a1l; 0xa81a664bl; 0xc24b8b70l; 0xc76c51a3l;
    0xd192e819l; 0xd6990624l; 0xf40e3585l; 0x106aa070l;
    0x19a4c116l; 0x1e376c08l; 0x2748774cl; 0x34b0bcb5l;
    0x391c0cb3l; 0x4ed8aa4al; 0x5b9cca4fl; 0x682e6ff3l;
    0x748f82eel; 0x78a5636fl; 0x84c87814l; 0x8cc70208l;
    0x90befffal; 0xa4506cebl; 0xbef9a3f7l; 0xc67178f2l |] in
  let rotr x n =
    Int32.logor (Int32.shift_right_logical x n) (Int32.shift_left x (32 - n)) in
  let get32 s i =
    let b j = Int32.of_int (Char.code s.[i + j]) in
    Int32.logor (Int32.shift_left (b 0) 24)
      (Int32.logor (Int32.shift_left (b 1) 16)
        (Int32.logor (Int32.shift_left (b 2) 8) (b 3))) in
  let len = String.length message in
  let padded = Buffer.create (len + 72) in
  Buffer.add_string padded message;
  Buffer.add_char padded '\x80';
  let pad = if len mod 64 < 56 then 56 - len mod 64 else 120 - len mod 64 in
  for _ = 1 to pad - 1 do Buffer.add_char padded '\x00' done;
  let bitlen = Int64.mul (Int64.of_int len) 8L in
  for i = 7 downto 0 do
    Buffer.add_char padded
      (Char.chr
         (Int64.to_int
            (Int64.logand (Int64.shift_right_logical bitlen (8 * i)) 0xffL)))
  done;
  let data = Buffer.contents padded in
  let h0 = ref 0x6a09e667l and h1 = ref 0xbb67ae85l
  and h2 = ref 0x3c6ef372l and h3 = ref 0xa54ff53al
  and h4 = ref 0x510e527fl and h5 = ref 0x9b05688cl
  and h6 = ref 0x1f83d9abl and h7 = ref 0x5be0cd19l in
  let w = Array.make 64 0l in
  let blocks = String.length data / 64 in
  for block = 0 to blocks - 1 do
    let base = block * 64 in
    for i = 0 to 15 do w.(i) <- get32 data (base + (i * 4)) done;
    for i = 16 to 63 do
      let s0 = Int32.logxor (rotr w.(i - 15) 7)
                 (Int32.logxor (rotr w.(i - 15) 18)
                    (Int32.shift_right_logical w.(i - 15) 3)) in
      let s1 = Int32.logxor (rotr w.(i - 2) 17)
                 (Int32.logxor (rotr w.(i - 2) 19)
                    (Int32.shift_right_logical w.(i - 2) 10)) in
      w.(i) <- Int32.add (Int32.add w.(i - 16) s0) (Int32.add w.(i - 7) s1)
    done;
    let a = ref !h0 and b = ref !h1 and c = ref !h2 and d = ref !h3
    and e = ref !h4 and f = ref !h5 and g = ref !h6 and h = ref !h7 in
    for i = 0 to 63 do
      let s1 = Int32.logxor (rotr !e 6)
                 (Int32.logxor (rotr !e 11) (rotr !e 25)) in
      let ch = Int32.logxor (Int32.logand !e !f)
                 (Int32.logand (Int32.lognot !e) !g) in
      let t1 = Int32.add (Int32.add (Int32.add !h s1)
                            (Int32.add ch k.(i))) w.(i) in
      let s0 = Int32.logxor (rotr !a 2)
                 (Int32.logxor (rotr !a 13) (rotr !a 22)) in
      let maj = Int32.logxor (Int32.logand !a !b)
                  (Int32.logxor (Int32.logand !a !c) (Int32.logand !b !c)) in
      let t2 = Int32.add s0 maj in
      h := !g; g := !f; f := !e;
      e := Int32.add !d t1;
      d := !c; c := !b; b := !a;
      a := Int32.add t1 t2
    done;
    h0 := Int32.add !h0 !a; h1 := Int32.add !h1 !b;
    h2 := Int32.add !h2 !c; h3 := Int32.add !h3 !d;
    h4 := Int32.add !h4 !e; h5 := Int32.add !h5 !f;
    h6 := Int32.add !h6 !g; h7 := Int32.add !h7 !h
  done;
  String.concat ""
    (List.map (fun x -> Printf.sprintf "%08lx" x)
       [!h0; !h1; !h2; !h3; !h4; !h5; !h6; !h7]);;

(* ------------------------------------------------------------------------- *)
(* Report: every theorem must close with no hypotheses and the standard mask. *)
(* ------------------------------------------------------------------------- *)

let telescope_theorems = [
  ("NSUM_0", NSUM_0);
  ("NSUM_SUC", NSUM_SUC);
  ("TELESCOPE_STEP", TELESCOPE_STEP);
  ("TELESCOPE_WEIGHTED", TELESCOPE_WEIGHTED);
];;

List.iter (fun (name, th) ->
  let statement = canon (string_of_term (concl th)) in
  Printf.printf "%s hyps=%d mask=[%s] sha256=%s statement=%s\n%!"
    name (List.length (hyp th))
    (String.concat "," (List.map string_of_int (stamp_of th)))
    (sha256_hex statement) statement)
  telescope_theorems;;

check_axioms ();;

let standard_mask th = stamp_of th = [1; 2; 3];;

if List.for_all (fun (_, th) -> hyp th = []) telescope_theorems
then (if List.for_all (fun (_, th) -> standard_mask th) telescope_theorems
      then Printf.printf "===TELESCOPE_OK===\n%!"
      else failwith "TELESCOPE: a theorem carries an axiom outside [ETA_AX; SELECT_AX; INFINITY_AX]")
else failwith "TELESCOPE: a theorem retained hypotheses";;
```

## The binding file

`research/axis-a/kernel-lemmas.json` records, for each theorem: id, canonical
statement, statement SHA-256, hypothesis count, axiom mask, script path and run
command. It also names the axiom ids and the digest convention, and states the
scope: the identity is kernel-proved; the machine-transition correspondence is
not. The certificate's `TELESCOPE_STEP` entry is marked
`"instantiates": "SummationCertificate.step (A := accumulator, p := signed
contribution)"`; `TELESCOPE_WEIGHTED` is marked `"derived_from":
"TELESCOPE_STEP"`.

## The Rust binding

`src/tools/arith_derive.rs`:

```rust
pub struct KernelLemmaBinding {
    pub id: &'static str,
    pub statement_digest: &'static str,
}

pub const TELESCOPE_STEP_LEMMA: KernelLemmaBinding = KernelLemmaBinding {
    id: "TELESCOPE_STEP",
    statement_digest: "4390d2c1d9b7c8f0d9740ee67ea6dfcb9dbaee51d3dbd3cadab3dddba05f66ed",
};

pub const TELESCOPE_WEIGHTED_LEMMA: KernelLemmaBinding = KernelLemmaBinding {
    id: "TELESCOPE_WEIGHTED",
    statement_digest: "f781f654b1af17fa35087c30966f426d29e73a261e216d9c2b8e9059b661066a",
};
```

`SummationCertificate` gains `pub lemma: KernelLemmaBinding`; `sum_over_bound`
sets `lemma: TELESCOPE_STEP_LEMMA`. The general identity is the one the rule
instantiates because the certificate's contribution `p` may be signed or a sum;
`TELESCOPE_WEIGHTED` is the corollary with `p := \k. w k * p k` and is recorded
for completeness. The binding is data: **emission does not depend on the kernel
at build time**.

`tests/tools_arith_derive.rs` adds
`a_summation_certificate_names_the_kernel_telescoping_lemma`, which parses the
committed JSON, requires the certificate's id and digest to match the
`TELESCOPE_STEP` entry, requires both telescoping lemmas to have `hyps=0` and
mask `[1,2,3]`, and requires `tools/telescope_check.ml` and the `NSUM_0` /
`NSUM_SUC` entries to exist. A drifting digest, a missing script, or a
certificate naming an unrecorded lemma fails the test.

## Honesty: what is proved, and what is not

**Kernel-proved (the general identity).** For all natural `N`, if
`!n. A (SUC n) = A n + p n` then `A N = A 0 + sum_{j<N} p j`, with the
recursion equations and the weighted corollary. The proofs have no hypotheses
and use only the three standard axioms.

**Not kernel-proved (and not claimed):**

1. **The per-iteration premise is the actual machine transition.** The
   certificate's `step` is a symbolic linear equation produced by
   `compose_body`; it is not a kernel theorem about the ARM/x86 state. The
   identity is instantiated in *shape*, not in *semantics*.
2. **The bound is the loop's.** `LoopBound::from_decoded` takes the extent from
   the caller; `BoundMonotone` and `BoundBounded` remain `pending` obligations
   (`T11.22.6`).
3. **The summand is indexed by the iteration.** `PartialSum` renders the
   summand before substitution, so the sum has no `k` dependence in the Rust
   certificate (`T11.22.7`). The HOL `seq_sum` *is* indexed, which is exactly
   the gap between the two.
4. **Instantiation at proof time.** The certificate carries the lemma id and
   digest; it does not apply the HOL theorem to a kernel-checked transition.
   That is deliberate (no build-time kernel dependency) and is the remaining
   `T11.22.9` acceptance item ("instantiate it with certified transition
   premises").

Accordingly `TODO.md` records `T11.22.9` as `[~]` (partial), not `[x]`.

## Non-regression

`cargo test --offline` (100 suites): **1166 passed / 0 failed / 7 ignored**,
exit `0`. The targeted suite:

```
running 53 tests
...
test a_summation_certificate_names_the_kernel_telescoping_lemma ... ok
test result: ok. 53 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The final doc-test tail:

```
test src/tools/arith_derive.rs - tools::arith_derive::DischargedObligation (line 4450) - compile fail ... ok
test result: ok. 7 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.02s
```

`cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.58s
cap.sh: group=1521808 rc=0 sampled_group_peak_rss_kb=3033504 max_process_vmhwm_kb=982588
```

The six anchors, re-hashed from the recorded anchor files
(`.bench/xcii115/anchors/`, with the same bytes under `.bench/xcii117/anchors/`):

| anchor | task | bytes | SHA-256 |
|---|---|---:|---|
| `fec6d538…` | `arm.bignum_add` | 376129 | `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5` |
| `74f29f03…` | `arm.bignum_sub` | 376644 | `74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9` |
| `04a6a56e…` | `x86.bignum_add` | 372319 | `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479` |
| `674d3ed9…` | `x86.bignum_sub` | 376452 | `674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355` |
| `9e5fe2d5…` | `x86.bignum_add` (`BIGNUM_ADD_WINDOWS_CORRECT`) | 373177 | `9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc` |
| `035e1634…` | `x86.bignum_sub` (`BIGNUM_SUB_WINDOWS_CORRECT`) | 377206 | `035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc` |

No emitter or proof bytes were changed (`src/tools/emit.rs` untouched), so the
anchors are unchanged; the byte-identical emission tests
(`arm_answers_are_byte_identical`, `x86_answers_are_byte_identical`) passed in
the full suite. The ledger `research/axis-a/coverage-summary.json` still reads
`"official_accepted": 253` and was not modified.

## What remains

`T11.22.9` is partial. The next step is to make the per-iteration premise a
kernel theorem about the decoded transition (which is `T11.22.6` + `T11.22.7`
plus a state-semantics link), then instantiate `TELESCOPE_STEP` with it. Until
then the certificate names the right kernel fact but does not prove that its
`step` equation is the machine's transition.
