let bridge_slice_control =
  try Sys.getenv "TEKMERION_SLICE_CONTROL" with Not_found -> "";;
