(* mont_help_load_test.ml -- focused load/typecheck test for the committed
   Montgomery helper library.  Linking and running this unit evaluates every
   top-level `prove` in `Mont_telescopes` (bundled into `Mont_help`) and the
   committed n=4..9 width helpers, so each binding below is kernel-checked at
   module load, not merely parsed. *)

open Hol_lib;;
open X25_prelude_arm;;
open X25_defs;;
open Dev_moduli;;
open Mont_help;;

let _ : thm = DEV_B64_EQ;;
let _ : thm = VAL_POS_REAL;;
let _ : thm = VAL_LE_REAL;;
let _ : thm = VAL_LT_B_REAL;;
let _ : thm = PROD_LE_REAL;;
let _ : thm = VAL_PROD_LE_REAL;;
let _ : thm = BITVAL_POS_REAL;;
let _ : thm = BITVAL_LE1_REAL;;
let _ : thm = BITVAL_ZERO_LT1;;
let _ : thm = BITVAL_NOT_REAL;;
let _ : thm = BOUNDARY_ZERO;;
let _ : thm = WORD_VAL_BITVAL;;
let _ : thm = WORD_VAL_BITVAL0;;
let _ : thm = MONT_PIN_MOD;;
let _ : thm = MONT_PIN;;
let _ : thm = MONT_SUB_ZERO;;
let _ : thm = DEV_LT_SUC;;
let _ : thm = DEV_LT_SUC_IMP;;
let _ : thm = DEV_NUMSEG_LT_POS;;
let _ : thm = DEV_RPOW_SUC_R;;
let _ : thm = DEV_R_ADD_STEP;;
let _ : thm = DEV_R_ADD_STEP2;;
let _ : thm = DEV_WC_TEL_LT_R;;
let _ : thm = DEV_WC_TEL_N_R;;
let _ : thm = DEV_WC_TEL_LT_R_ALT;;
let _ : thm = DEV_WC_TEL_N_R_ALT;;
let _ : thm = BOR_STEP;;
let _ : thm = DEV_BOR_TEL_LT_R_ALT;;
let _ : thm = DEV_BOR_TEL_N_R_ALT;;
let _ : thm = MONT_CELL_CARRY_ZERO;;
let _ : thm = MONT_CARRY_ZERO_LT;;
let _ : thm = MONT_TOP_BORROW_ZERO;;
let _ : thm = MONT_SUB_ZERO2;;
let _ : thm = MONT_FOLD_EQ;;
let _ : thm = MONT_ZERO_BOUND;;
let _ : thm = PINMOD;;
let _ : thm = MONT_CORRECTION_N9;;
let _ : thm = MONT_TEL_ADD_N9;;
let _ : thm = MONT_TEL_PROD_N9;;
let _ : thm = MONT_SELECT_MOD_N9;;

print_string "MONT_HELP_LOAD_TEST_OK\n"; flush stdout;;
