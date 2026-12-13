(* XCII.594: the benchmark moduli the emitted `mod` answers reduce by.
   The approved X25_defs supplies only the field primes `p_*`; these three
   group moduli are absent.  Each value below is reconstructed from the
   routine's own constant loading in the executable source
   `.bench/s2n-bignum/{arm,x86}/**/bignum_mod_*.S` (limbs little-endian),
   cross-checked ARM against the x86 `2^256 - n` complement, and is a
   definition only -- no theorem about it is claimed.  This is an additive
   module opened after the frozen prelude/defs for the *local capture*;
   the official evaluator's benchmark environment already defines these
   constants, so this module is not used there. *)
open Hol_lib;;

let m_25519 = new_definition `m_25519 = 0x80000000000000000000000000000000A6F7CEF517BCE6B2C09318D2E7AE9F68`;;
let n_256k1 = new_definition `n_256k1 = 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141`;;
let n_sm2 = new_definition `n_sm2 = 0xFFFFFFFEFFFFFFFFFFFFFFFFFFFFFFFF7203DF6B21C6052B53BBF40939D54123`;;
