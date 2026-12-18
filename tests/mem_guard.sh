#!/bin/sh
# tests/mem_guard.sh -- behaviour checks for tools/mem_guard.sh.
#
# Uses a fake `free` (MEMGUARD_FREE) and a fake pressure file
# (MEMGUARD_PRESSURE) so the four cases are deterministic and independent of the
# host's actual memory. Prints PASS/FAIL per case and exits non-zero if any case
# fails.

set -u

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 1

tmp="$(mktemp -d)" || exit 1
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

fake_free="$tmp/free"
cat > "$fake_free" <<'FAKE'
#!/bin/sh
printf '              total        used        free      shared  buff/cache   available\n'
printf 'Mem:             125          17          92           0          16         %s\n' "${FAKE_AVAIL:-0}"
printf 'Swap:            125          23         102\n'
FAKE
chmod +x "$fake_free"

pressure="$tmp/pressure"
write_pressure() {
  printf 'some avg10=%s avg60=%s avg300=%s total=0\n' "$1" "$1" "$1" > "$pressure"
  printf 'full avg10=%s avg60=%s avg300=%s total=0\n' "$1" "$1" "$1" >> "$pressure"
}

pass=0
fail=0
ok() { printf 'PASS: %s\n' "$1"; pass=$((pass + 1)); }
no() { printf 'FAIL: %s\n' "$1"; fail=$((fail + 1)); }

# run <available_gb> <full_avg10> <mem_guard args...>
run() {
  avail="$1"
  press="$2"
  shift 2
  write_pressure "$press"
  out=$(MEMGUARD_FREE="$fake_free" MEMGUARD_PRESSURE="$pressure" \
        FAKE_AVAIL="$avail" tools/mem_guard.sh "$@" 2>"$tmp/err")
  rc=$?
  err=$(cat "$tmp/err")
}

# 1. Plenty of memory -> allow, chosen == class cap (build default is 16G).
run 108 0.00 build
if [ "$rc" -eq 0 ] &&
   printf '%s' "$out" | grep -q 'verdict=allow' &&
   printf '%s' "$out" | grep -q 'class_cap_gb=16' &&
   printf '%s' "$out" | grep -q 'chosen_gb=16'; then
  ok "case 1: available=108G build -> allow, chosen_gb=16"
else
  no "case 1: rc=$rc out=[$out] err=[$err]"
fi

# 2. Available < 3 * class cap -> refuse with exit 3.
run 10 0.00 lemma
if [ "$rc" -eq 3 ] &&
   printf '%s' "$out" | grep -q 'verdict=refuse' &&
   printf '%s' "$err" | grep -q 'stop and report instead of running'; then
  ok "case 2: available=10G lemma (needs 18G) -> refuse, exit 3"
else
  no "case 2: rc=$rc out=[$out] err=[$err]"
fi

# 3. Large memory -> chosen_gb never exceeds 32.
run 1200 0.00 --cap 64G
if [ "$rc" -eq 0 ] &&
   printf '%s' "$out" | grep -q 'recommended_gb=32' &&
   printf '%s' "$out" | grep -q 'chosen_gb=32'; then
  ok "case 3: available=1200G --cap 64G -> chosen_gb=32 (capped)"
else
  no "case 3: rc=$rc out=[$out] err=[$err]"
fi

# 4. High pressure with free memory -> allow plus a warning.
run 108 42.00 build
if [ "$rc" -eq 0 ] &&
   printf '%s' "$out" | grep -q 'verdict=allow' &&
   printf '%s' "$err" | grep -q 'WARNING'; then
  ok "case 4: available=108G full avg10=42% -> allow with warning"
else
  no "case 4: rc=$rc out=[$out] err=[$err]"
fi

# 5. The 16G build/test default refuses below 3x = 48G available.
run 47 0.00 build
if [ "$rc" -eq 3 ] &&
   printf '%s' "$out" | grep -q 'class_cap_gb=16' &&
   printf '%s' "$out" | grep -q 'verdict=refuse' &&
   printf '%s' "$err" | grep -q 'available=47G < 3 \* class_cap=48G'; then
  ok "case 5: available=47G build (16G cap needs 48G) -> refuse, exit 3"
else
  no "case 5: rc=$rc out=[$out] err=[$err]"
fi

# 6. Exactly 48G available allows the 16G default.
run 48 0.00 build
if [ "$rc" -eq 0 ] &&
   printf '%s' "$out" | grep -q 'class_cap_gb=16' &&
   printf '%s' "$out" | grep -q 'chosen_gb=16' &&
   printf '%s' "$out" | grep -q 'verdict=allow'; then
  ok "case 6: available=48G == 3x build cap 16G -> allow, chosen_gb=16"
else
  no "case 6: rc=$rc out=[$out] err=[$err]"
fi

# 7. The test class also defaults to 16G.
run 108 0.00 test
if [ "$rc" -eq 0 ] &&
   printf '%s' "$out" | grep -q 'class=test' &&
   printf '%s' "$out" | grep -q 'class_cap_gb=16'; then
  ok "case 7: available=108G test -> class_cap_gb=16"
else
  no "case 7: rc=$rc out=[$out] err=[$err]"
fi

# 8. Deliberate lower task-sized classes stay lower.
run 108 0.00 capture
if [ "$rc" -eq 0 ] &&
   printf '%s' "$out" | grep -q 'class_cap_gb=3' &&
   printf '%s' "$out" | grep -q 'chosen_gb=3'; then
  ok "case 8: available=108G capture -> class_cap_gb=3"
else
  no "case 8: rc=$rc out=[$out] err=[$err]"
fi
run 108 0.00 lemma
if [ "$rc" -eq 0 ] &&
   printf '%s' "$out" | grep -q 'class_cap_gb=6' &&
   printf '%s' "$out" | grep -q 'chosen_gb=6'; then
  ok "case 9: available=108G lemma -> class_cap_gb=6"
else
  no "case 9: rc=$rc out=[$out] err=[$err]"
fi

printf '\nmem_guard tests: %s passed, %s failed\n' "$pass" "$fail"
if [ "$fail" -ne 0 ]; then
  exit 1
fi
echo "ALL PASS"
exit 0
