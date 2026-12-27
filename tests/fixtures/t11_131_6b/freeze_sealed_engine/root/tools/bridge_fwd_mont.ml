let fwd_split_limit = 4;;
let fwd_wc_sim_samples = 64;;
let fwd_wc_max_rows = 512;;
let fwd_disable_mask_pairs =
  try Sys.getenv "TEKMERION_FWD_DISABLE_MASK_PAIRS" <> "0"
  with Not_found -> true;;
