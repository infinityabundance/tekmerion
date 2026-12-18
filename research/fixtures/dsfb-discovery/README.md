# DSFB obstruction-directed discovery fixture (T11.116.23 / XCII.744)

This is a deterministic synthetic restricted-typed-semantics instance for
`tools/incremental_dsfb.rs` (`discover`).  It is not derived from a human proof
file or from any `.bench` proof tree, and it makes no claim about an actual
hardware routine.  The semantics file is a declared exact linear model of a
fold/carry/quotient/conditional-correction machine step over a symbolic limb
base; the fixture is deliberately small so every obstruction witness, semantic
validation certificate and final exact certificate can be checked by hand.

* `folded_correction.system`: base relation system `A` (`2x11`) whose target
  `e` is genuinely obstructed (`A^T lambda = e` has no rational solution).
* `folded_correction.semantics`: declared machine-semantics facts
  `s0..s12` plus nonnegativity witnesses `cr >= 0` and `qr >= 0`.  Each semantic
  fact is an exact linear equation; candidate relations are validated by exact
  rational span membership against these facts.
* `folded_correction.relationships`: typed candidates:

  * `c7` carry bound `0 <= c <= 15` (relation `c + cr = 15`, residue witness
    `cr`), derived from `s0 + s1`;
  * `c8` conditional correction `raw = corr + 11*d`, derived from `s8 - s9`;
  * `c9` zero-carry/borrow condition `d = 0`, derived from `s2 - 2*s3`;
  * `c10` modular cancellation congruence `mod_in = mod_out (mod 11)` with
    explicit quotient atom `q`, derived from `s4 - s5`;
  * `c11` quotient bound `0 <= q <= 1` (relation `q + qr = 1`, residue witness
    `qr`), derived from `s6 + s7`;
  * `c0` unsound `c = 0` (false under `s11: c = 9`), relevant to the initial
    obstruction witness but refused as `false_under_facts`;
  * `c14` `mod_out = 0` (not entailed and consistent), refused as
    `not_entailed`;
  * `c1` zero affine relation and `c2` `ghost = 0` (certified true but
    `r^T v = 0` for every obstruction witness), rejected as irrelevant;
  * `c3` unannotated bounds, refused `needs_nonnegativity_witness`;
  * `c4` nonlinear product decomposition, refused `nonlinear_term`;
  * `c5` congruence without quotient witness, refused
    `needs_quotient_witness`;
  * `c6` opaque recurrence, refused `uncertified_recurrence`;
  * `c12` carry bound whose residue lacks a supplied nonnegativity witness,
    refused `needs_nonnegativity_witness`;
  * `c13` carry bound with a negative upper endpoint, refused
    `invalid_candidate`.

All five adopted relationships are required: removing any one leaves the target
obstructed.  The emitted `tekmerion-native-arith-cert/v1` certificate is
independently replayed by `tools/native_arith_check.rs` in the tests.
