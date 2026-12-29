#!/bin/bash
# T11.140.4 command transcript (run from /mnt/1tb_kingston/Tekmerion).
# RC values are the actual observed return codes.

# Backup of the bound engine source before temporary instrumentation.
cp -p tools/bridge_cmul.ml .bench/t11_140_4/bridge_cmul.orig.ml

# Temporary diagnostic instrumentation applied to tools/bridge_cmul.ml, parsed
# with the pinned HOL Light camlp5 preprocessor, then archived as scratch.
# (Detailed wrappers are visible in instrumented_bridge_cmul.ml.txt.)
# Parse check RC=0.

# Emission of the four diagnostic tactics (release emitter reads tools/bridge_cmul.ml):
tools/python_free_launch.sh -- tools/cap.sh --timeout 120 2G -- target/release/emit_x86 --task x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT --mode answer --out .bench/t11_140_4/cmul_p256.tactic
# RC=0
tools/python_free_launch.sh -- tools/cap.sh --timeout 120 2G -- target/release/emit_x86 --task x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT --mode answer --out .bench/t11_140_4/cmul_p256_alt.tactic
# RC=0
tools/python_free_launch.sh -- tools/cap.sh --timeout 120 2G -- target/release/emit_x86 --task x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT --mode answer --out .bench/t11_140_4/cmul_p384_alt.tactic
# RC=0
tools/python_free_launch.sh -- tools/cap.sh --timeout 120 2G -- target/release/emit_x86 --task x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT --mode answer --out .bench/t11_140_4/cmul_p521_alt.tactic
# RC=0

# Immediate restoration of the bound engine source before any capture.
cp -p .bench/t11_140_4/bridge_cmul.orig.ml tools/bridge_cmul.ml
# sha256sum verified c5eb5b67d93da45c68736227d673ed1d52d2a043477495930d6db6485be93b27
git diff --exit-code tools/bridge_cmul.ml
# RC=0

# Captures, strictly one at a time, with stats env var exported to capture.exe.
# free -g was recorded before each run; all showed available >= 54 GiB.
TEKMERION_CMUL_STATS=1 tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- bash research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh --task x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT --arch x86 --object .bench/objfiles/x86/p384/bignum_cmul_p384_alt.o --query research/receipts/t11_139_quotient_envelope_implementation_measurements/queries/query_cmul_p384_alt.txt --tactic .bench/t11_140_4/cmul_p384_alt.tactic --workdir .bench/t11_140_4/work_p384_alt --cap 4G --timeout 900
# RC=0; inner cap.sh: group=1560 rc=0 sampled_group_peak_rss_kb=416932 max_process_vmhwm_kb=416932 elapsed_s=67.255
# outer cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=734608 max_process_vmhwm_kb=673916 elapsed_s=86.482
TEKMERION_CMUL_STATS=1 tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- bash research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh --task x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT --arch x86 --object .bench/objfiles/x86/p256/bignum_cmul_p256.o --query research/receipts/t11_139_quotient_envelope_implementation_measurements/queries/query_cmul_p256.txt --tactic .bench/t11_140_4/cmul_p256.tactic --workdir .bench/t11_140_4/work_p256 --cap 4G --timeout 900
# RC=0; inner cap.sh: group=1560 rc=0 sampled_group_peak_rss_kb=400176 max_process_vmhwm_kb=403864 elapsed_s=68.682
# outer cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=721544 max_process_vmhwm_kb=672796 elapsed_s=87.892
TEKMERION_CMUL_STATS=1 tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- bash research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh --task x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT --arch x86 --object .bench/objfiles/x86/p256/bignum_cmul_p256_alt.o --query research/receipts/t11_139_quotient_envelope_implementation_measurements/queries/query_cmul_p256_alt.txt --tactic .bench/t11_140_4/cmul_p256_alt.tactic --workdir .bench/t11_140_4/work_p256_alt --cap 4G --timeout 900
# RC=0; inner cap.sh: group=1572 rc=0 sampled_group_peak_rss_kb=422240 max_process_vmhwm_kb=422412 elapsed_s=78.390
# outer cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=690260 max_process_vmhwm_kb=674208 elapsed_s=97.760
TEKMERION_CMUL_STATS=1 tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- bash research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh --task x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT --arch x86 --object .bench/objfiles/x86/p521/bignum_cmul_p521_alt.o --query research/receipts/t11_139_quotient_envelope_implementation_measurements/queries/query_cmul_p521_alt.txt --tactic .bench/t11_140_4/cmul_p521_alt.tactic --workdir .bench/t11_140_4/work_p521_alt --cap 4G --timeout 900
# RC=0; inner cap.sh: group=1570 rc=0 sampled_group_peak_rss_kb=535252 max_process_vmhwm_kb=535252 elapsed_s=757.496
# outer cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=688900 max_process_vmhwm_kb=672772 elapsed_s=776.593

# Final checks.
target/debug/freeze_sealed_engine --verify
# verify=ok; RC=0
git diff --exit-code tools/bridge_cmul.ml research/sealed/frozen.json
# RC=0
