# Resource and cap notes

`free -g` before tests (`free_g_before_tests.txt`): total 125, used 22, free 86,
buff/cache 17, available 102; swap 125 total, 38 used, 87 free.
`free -g` after tests (`free_g_after_tests.txt`): total 125, used 22, free 85,
buff/cache 17, available 102; swap 125 total, 37 used, 87 free.

The host had 102 GB available before every test run, so the 8G cap passed the
3x rule (required 24 GB). `tools/cap.sh` preflight reported
`available_gb=103 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0`
for the final inventory/acceptance regeneration. No cap fired and no OOM
occurred.

Commands used `tools/cap.sh --timeout 900 8G --` with `-j1`; builds used
`CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16` and tests used
`CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16
CARGO_PROFILE_TEST_OPT_LEVEL=0`. All heavy work ran sequentially. No HOL Light
proof build, no `make`, no emitter sweep and no target benchmark ran. The two
script self-checks were bounded by `tools/cap.sh --timeout 180 8G`
(`tools/barrier_selfcheck.sh`, 0.127 s recorded) and
`tools/cap.sh --timeout 240 8G` (`tools/sealed_jail_selftest.sh`, 0.167 s
recorded). Disk free remained above 50 GB throughout.
