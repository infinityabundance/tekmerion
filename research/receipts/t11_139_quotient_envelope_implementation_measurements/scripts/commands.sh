#!/bin/bash
# Representative Stage-B commands (run from /mnt/1tb_kingston/Tekmerion).
# All heavy commands were run one at a time under tools/cap.sh or
# tools/cap_cargo.sh; free -g was recorded before each run.
set -u
ROOT=/mnt/1tb_kingston/Tekmerion
CAPTURE=$ROOT/research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh
# Kernel selftests
tools/python_free_launch.sh -- tools/cap.sh --timeout 300 2G -- bash tests/bridge_cmul_quot_selftest.sh
tools/python_free_launch.sh -- bash tests/bridge_cmul_cert_selftest.sh
tools/python_free_launch.sh -- bash tests/bridge_fwd_cert_selftest.sh
# Emit and capture primary targets (one at a time)
tools/python_free_launch.sh -- tools/cap.sh --timeout 120 2G -- \
  target/release/emit_x86 --task x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT --mode answer --out .bench/t11_139_38b/prod/cmul_p521_alt.tactic
tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- bash "$CAPTURE" \
  --task x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT --arch x86 \
  --object .bench/objfiles/x86/p521/bignum_cmul_p521_alt.o \
  --query research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/query_cmul_p521_alt.txt \
  --tactic .bench/t11_139_38b/prod/cmul_p521_alt.tactic \
  --workdir .bench/t11_139_38b/prod/p521_alt_work --cap 4G --timeout 900
# Native refreeze and ripple
tools/python_free_launch.sh -- tools/cap.sh --timeout 120 2G -- \
  target/debug/freeze_sealed_engine --out research/sealed/frozen.json
target/debug/freeze_sealed_engine --verify
tools/python_free_launch.sh -- tools/cap.sh --timeout 300 4G -- \
  target/debug/template_provenance --root . --refresh-evidence research/sealed/frozen.json
tools/python_free_launch.sh -- tools/cap.sh --timeout 300 4G -- \
  target/debug/template_provenance --root . --write
tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- \
  target/debug/evidence_dimensions --historical-audit --out .bench/t11_139_38b/prod/generation_ed_new.csv --evidence-keys-out .bench/t11_139_38b/prod/generation_keys_new.csv
tools/python_free_launch.sh -- tools/cap.sh --timeout 300 4G -- \
  target/debug/fixture_refresh --root . --manifest research/fixture-refresh-manifest.json --apply
tools/python_free_launch.sh -- tools/cap.sh --timeout 300 4G -- \
  target/debug/fixture_refresh --root . --manifest research/fixture-refresh-manifest.json --check
tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- target/debug/port_acceptance --root . --write
tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- target/debug/port_parity --root . --write
tools/python_free_launch.sh -- tools/cap.sh --timeout 300 4G -- target/debug/port_acceptance --root . --check
tools/python_free_launch.sh -- tools/cap.sh --timeout 300 4G -- target/debug/port_parity --root . --check
# Targeted Rust tests
tools/python_free_launch.sh -- tools/cap_cargo.sh --timeout 1500 12G -- cargo test --offline \
  --test state_transition --test t11_139_quotient_envelope_fixtures \
  --test t11_139_private_x86_fixtures --test t11_139_shld_sbb_fixtures \
  --test t11_139_25_freeze_completeness --test t11_139_admission_lifecycle \
  --test t11_139_generic_apply_spend --test tools_freeze --test xcii228_sealed_freeze \
  --test t11_118_18_entrypoint_reachability --test t11_131_7h_experiments_batch3 \
  --test t11_131_2b_evidence_dimensions --test t11_136_7_fixture_refresh \
  --test t11_131_9_port_parity --test t11_131_6f_template_provenance_sealed_reports
# Lints
target/debug/receipt_lint research/receipts
target/debug/todo_lint --root .
