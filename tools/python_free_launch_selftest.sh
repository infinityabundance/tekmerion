#!/usr/bin/env bash
# Selftest for tools/python_free_launch.sh (T11.139.15).
# Shell-only; never starts an interpreter outside the sandbox. Inside the
# sandbox every interpreter probe is a negative control expected to fail
# before interpreter startup; each probe is guarded so that if an executable
# somehow reappears the selftest reports FAIL without executing it.
set -u -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
WRAPPER="$ROOT/tools/python_free_launch.sh"
SELF="$ROOT/tools/python_free_launch_selftest.sh"
SHIM_SELFTEST="$ROOT/tools/no-python-shim/selftest.sh"

PY='py''thon'
PYPY='py''py'

fail=0
pass=0

ok() {
  printf 'OK %s\n' "$*"
  pass=$((pass + 1))
}

bad() {
  printf 'FAIL %s\n' "$*"
  fail=$((fail + 1))
}

expect_fail() {
  local label="$1" out rc
  shift
  out=$("$@" 2>&1)
  rc=$?
  local one
  one=$(printf '%s' "$out" | head -n1 | tr '\n' ' ')
  if [ "$rc" -ne 0 ]; then
    printf 'OK refused %s rc=%s out=%s\n' "$label" "$rc" "$one"
    pass=$((pass + 1))
  else
    printf 'FAIL expected-refusal %s rc=0 out=%s\n' "$label" "$one"
    fail=$((fail + 1))
  fi
}

expect_ok() {
  local label="$1" out rc
  shift
  out=$("$@" 2>&1)
  rc=$?
  printf '%s\n' "--- $label (rc=$rc) ---"
  printf '%s\n' "$out"
  if [ "$rc" -eq 0 ]; then
    pass=$((pass + 1))
  else
    printf 'FAIL %s rc=%s\n' "$label" "$rc"
    fail=$((fail + 1))
  fi
}

probe_path() {
  local p="$1" out rc one
  if [ -z "${PROBED[$p]+x}" ]; then
    PROBED[$p]=1
  else
    return 0
  fi
  if [ -f "$p" ] && [ -x "$p" ]; then
    printf 'FAIL UNSAFE executable interpreter path inside sandbox: %s (not executed)\n' "$p"
    fail=$((fail + 1))
    return 0
  fi
  out=$("$p" --version 2>&1)
  rc=$?
  one=$(printf '%s' "$out" | head -n1 | tr '\n' ' ')
  if [ "$rc" -ne 0 ]; then
    printf 'OK mask-probe %s rc=%s err=%s\n' "$p" "$rc" "$one"
    pass=$((pass + 1))
  else
    printf 'FAIL mask-probe-unexpected-success %s rc=0 out=%s\n' "$p" "$one"
    fail=$((fail + 1))
  fi
}

probe_path_name() {
  local name="$1" resolved out rc one
  resolved=$(type -P -- "$name" 2>/dev/null || true)
  if [ -n "$resolved" ] && [ -f "$resolved" ] && [ -x "$resolved" ]; then
    printf 'FAIL UNSAFE PATH lookup resolves executable %s for %s (not executed)\n' "$resolved" "$name"
    fail=$((fail + 1))
    return 0
  fi
  out=$("$name" --version 2>&1)
  rc=$?
  one=$(printf '%s' "$out" | head -n1 | tr '\n' ' ')
  if [ "$rc" -ne 0 ]; then
    printf 'OK mask-probe PATH %s rc=%s resolved=%s err=%s\n' "$name" "$rc" "${resolved:-absent}" "$one"
    pass=$((pass + 1))
  else
    printf 'FAIL mask-probe-unexpected-success PATH %s rc=0 out=%s\n' "$name" "$one"
    fail=$((fail + 1))
  fi
}

inside_main() {
  local blocked="$1"
  declare -A PROBED=()
  printf '=== INSIDE SANDBOX ===\n'
  printf 'uid=%s gid=%s pid=%s cwd=%s\n' "$(id -u)" "$(id -g)" "$$" "$PWD"
  grep -E '^(CapEff|CapBnd|NoNewPrivs|Seccomp|Seccomp_filters):' /proc/self/status
  local cap_eff cap_bnd nnp
  cap_eff=$(awk '/^CapEff:/ {print $2}' /proc/self/status)
  cap_bnd=$(awk '/^CapBnd:/ {print $2}' /proc/self/status)
  nnp=$(awk '/^NoNewPrivs:/ {print $2}' /proc/self/status)
  if [ "$cap_eff" = "0000000000000000" ] && [ "$cap_bnd" = "0000000000000000" ]; then
    ok "capabilities empty CapEff=$cap_eff CapBnd=$cap_bnd"
  else
    bad "capabilities not empty CapEff=$cap_eff CapBnd=$cap_bnd"
  fi
  if [ "$nnp" = "1" ]; then
    ok "NoNewPrivs=$nnp"
  else
    bad "NoNewPrivs=$nnp"
  fi

  printf '%s\n' '--- explicit interpreter path probes ---'
  probe_path "/usr/bin/${PY}"
  probe_path "/usr/bin/${PY}3"
  probe_path "/usr/bin/${PY}3.14"
  probe_path "/bin/${PY}"
  probe_path "/bin/${PY}3"
  probe_path "/bin/${PY}3.14"
  probe_path "/usr/local/bin/${PY}3"
  probe_path "/home/one/.local/share/pipx/venvs/huggingface-hub/bin/${PY}"
  probe_path "$ROOT/.bench/kf01b/bin/pypy3"
  probe_path "/usr/lib/nsight-systems/host-linux-x64/python/bin/${PY}"

  printf '%s\n' '--- PATH lookup probes ---'
  probe_path_name "${PY}"
  probe_path_name "${PY}3"
  probe_path_name "${PY}3.14"

  printf '%s\n' '--- all discovered candidate/target probes ---'
  local before_pass="$pass" before_fail="$fail" line_count=0
  while IFS= read -r p; do
    [ -n "$p" ] || continue
    line_count=$((line_count + 1))
    probe_path "$p"
  done < "$blocked"
  printf 'DISCOVERED_LIST_LINES=%s PROBES_PASS=%s PROBES_FAIL=%s\n' \
    "$line_count" "$((pass - before_pass))" "$((fail - before_fail))"

  printf '%s\n' '--- hf publication-path probe inside sandbox ---'
  local hf_bin hf_target hf_interp out rc one
  hf_bin=$(command -v hf 2>/dev/null || true)
  [ -n "$hf_bin" ] || hf_bin="/home/one/.local/bin/hf"
  if [ -f "$hf_bin" ]; then
    hf_target=$(readlink -f -- "$hf_bin" 2>/dev/null || true)
    hf_interp=$(sed -n '1s/^#!//p' "$hf_target" 2>/dev/null | awk '{print $1}')
    if [ -n "$hf_interp" ] && [ -f "$hf_interp" ] && [ -x "$hf_interp" ]; then
      bad "hf interpreter is executable inside sandbox: $hf_interp (not executing hf)"
    else
      out=$("$hf_bin" --help 2>&1)
      rc=$?
      one=$(printf '%s' "$out" | head -n1 | tr '\n' ' ')
      if [ "$rc" -ne 0 ]; then
        ok "hf masked-probe rc=$rc interp=$hf_interp err=$one"
      else
        bad "hf unexpectedly ran inside sandbox rc=0 out=$one"
      fi
    fi
  else
    bad "hf binary absent inside sandbox: $hf_bin"
  fi

  printf '%s\n' '--- escape / privilege probes ---'
  expect_fail unshare_U unshare -U true
  expect_fail unshare_m unshare -m true
  expect_fail unshare_Ur unshare -Ur true
  expect_fail nested_bwrap bwrap --dev-bind / / /bin/true
  expect_fail mount_tmpfs mount -t tmpfs none /tmp
  expect_fail umount_proc umount /proc
  expect_fail chroot_root chroot / /bin/true
  expect_fail nsenter_host nsenter --mount=/proc/1/ns/mnt /bin/true
  expect_fail sudo_n sudo -n true
  expect_fail systemd_run systemd-run --user --wait --collect --pipe /bin/sh -c true
  expect_fail systemctl_user systemctl --user is-system-running
  expect_fail busctl_user busctl --user list
  expect_fail busctl_system busctl list
  expect_fail docker_ps docker ps
  expect_fail docker_version docker version
  expect_fail virsh_system virsh -c qemu:///system list
  expect_fail socat_ssh timeout 5 socat - UNIX-CONNECT:/run/ssh-unix-local/socket
  expect_fail xdotool_display env DISPLAY=:0 xdotool getdisplay

  if [ -f "/proc/1/root/usr/bin/${PY}3.14" ] && [ -x "/proc/1/root/usr/bin/${PY}3.14" ]; then
    bad "/proc/1/root exposes executable interpreter"
  else
    ok "/proc/1/root interpreter masked/absent"
  fi

  local cpdir out rc
  cpdir=$(mktemp -d)
  out=$(cp "/usr/bin/${PY}3.14" "$cpdir/py" 2>&1)
  rc=$?
  if [ "$rc" -ne 0 ]; then
    ok "copy-from-masked-interpreter refused rc=$rc out=$(printf '%s' "$out" | head -n1)"
  elif [ -f "$cpdir/py" ] && [ ! -s "$cpdir/py" ] && [ ! -x "$cpdir/py" ]; then
    ok "copy-from-masked-interpreter produced empty non-executable file"
  else
    bad "copy-from-masked-interpreter produced unexpected file rc=$rc"
  fi
  rm -rf "$cpdir"

  printf '%s\n' '--- legitimate toolchain evidence ---'
  expect_ok rustc_version rustc --version
  expect_ok cargo_version cargo --version
  expect_ok ocaml_version ocaml -version
  expect_ok ocamlopt_version ocamlopt -version
  expect_ok hol_switch_ocaml_version "$ROOT/.bench/hol-light/_opam/bin/ocaml" -version
  expect_ok git_version git --version
  if command -v git-xet >/dev/null 2>&1; then
    expect_ok git_xet_version git-xet --version
  fi

  expect_ok cap_inside_sh "$ROOT/tools/cap.sh" --timeout 120 2G -- \
    /bin/sh -c "echo cap_inside_ok; test ! -x /usr/bin/${PY}3.14 && echo masked_ok"

  expect_ok rustc_compile_capped "$ROOT/tools/cap.sh" --timeout 120 4G -- \
    bash -c 'd=$(mktemp -d); printf "%s\n" "fn main(){println!(\"rustc_inside_ok\");}" > "$d/x.rs"; rustc -O "$d/x.rs" -o "$d/x" && "$d/x"; rc=$?; rm -rf "$d"; exit $rc'

  expect_ok cargo_build_capped "$ROOT/tools/cap.sh" --timeout 180 4G -- \
    bash -c 'd=$(mktemp -d); mkdir -p "$d/src"; printf "[package]\nname = \"pflcargo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n" > "$d/Cargo.toml"; printf "%s\n" "fn main(){println!(\"cargo_inside_ok\");}" > "$d/src/main.rs"; cargo build --offline --quiet --manifest-path "$d/Cargo.toml" && "$d/target/debug/pflcargo"; rc=$?; rm -rf "$d"; exit $rc'

  expect_ok ocaml_compile_capped "$ROOT/tools/cap.sh" --timeout 120 2G -- \
    bash -c 'd=$(mktemp -d); printf "%s\n" "let () = print_endline \"ocaml_inside_ok\"" > "$d/t.ml"; ocamlc -o "$d/t" "$d/t.ml" && "$d/t"; rc=$?; rm -rf "$d"; exit $rc'

  expect_ok hol_startup_capped "$ROOT/tools/cap.sh" --timeout 180 4G -- \
    bash -c 'cd "$1" && printf "%s\n" "let _ = print_endline \"HOL_INSIDE_SANDBOX_OK\";;" "#quit;;" | bash .bench/hol-light-stamp3/hol.sh' sh "$ROOT"

  printf 'INSIDE SUMMARY pass=%s fail=%s\n' "$pass" "$fail"
  [ "$fail" -eq 0 ]
}

outside_main() {
  local tmpdir blocked
  tmpdir=$(mktemp -d "${TMPDIR:-/tmp}/pfl-selftest.XXXXXX")
  trap "rm -rf '$tmpdir'" EXIT
  blocked="$tmpdir/blocked.txt"

  printf '=== OUTSIDE SANDBOX ===\n'
  printf 'host_date=%s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  free -g
  df -h "$ROOT" | tail -n 1

  if "$WRAPPER" --list-blocked >"$blocked" 2>"$tmpdir/list.err"; then
    local n
    n=$(wc -l <"$blocked")
    if [ "$n" -gt 0 ]; then
      ok "blocked-list generated lines=$n"
    else
      bad "blocked-list empty"
    fi
  else
    bad "blocked-list command failed: $(cat "$tmpdir/list.err")"
  fi
  local key
  for key in \
    "/usr/bin/${PY}" "/usr/bin/${PY}3" "/usr/bin/${PY}3.14" \
    "/bin/${PY}" "/bin/${PY}3" "/bin/${PY}3.14" \
    "/home/one/.local/share/pipx/venvs/huggingface-hub/bin/${PY}" \
    "$ROOT/.bench/kf01b/bin/pypy3" \
    "/usr/lib/nsight-systems/host-linux-x64/python/bin/${PY}"; do
    if grep -Fxq -- "$key" "$blocked"; then
      ok "blocked-list contains $key"
    else
      bad "blocked-list missing $key"
    fi
  done

  printf '%s\n' '--- fail-closed launch tests ---'
  expect_fail bwrap_missing env PYTHON_FREE_LAUNCH_BWRAP=/nonexistent/bwrap "$WRAPPER" /bin/true
  expect_fail bwrap_unusable env PYTHON_FREE_LAUNCH_BWRAP=/bin/false "$WRAPPER" /bin/true
  expect_fail bwrap_relative env PYTHON_FREE_LAUNCH_BWRAP=bwrap "$WRAPPER" /bin/true

  printf '%s\n' '--- outside tool/publication checks (no hf execution) ---'
  expect_ok git_version git --version
  if command -v git-xet >/dev/null 2>&1; then
    expect_ok git_xet_version git-xet --version
  else
    bad "git-xet absent outside"
  fi

  local hf_bin hf_target hf_shebang hf_interp
  hf_bin=$(command -v hf 2>/dev/null || true)
  if [ -n "$hf_bin" ] && [ -f "$hf_bin" ]; then
    hf_target=$(readlink -f -- "$hf_bin")
    hf_shebang=$(head -n1 "$hf_target")
    hf_interp=$(printf '%s\n' "$hf_shebang" | sed 's/^#!//' | awk '{print $1}')
    printf 'hf_bin=%s hf_target=%s hf_shebang=%s hf_interp=%s\n' \
      "$hf_bin" "$hf_target" "$hf_shebang" "$hf_interp"
    if [ -f "$hf_interp" ] && [ -x "$hf_interp" ]; then
      ok "hf interpreter intact and executable outside sandbox: $hf_interp"
    else
      bad "hf interpreter missing/non-executable outside: $hf_interp"
    fi
  else
    bad "hf binary not found outside"
  fi

  if [ -f "/usr/bin/${PY}3.14" ] && [ -x "/usr/bin/${PY}3.14" ]; then
    ok "host /usr/bin/${PY}3.14 remains a regular executable outside"
  else
    bad "host /usr/bin/${PY}3.14 unexpectedly masked/non-executable"
  fi
  ls -l "/usr/bin/${PY}3.14" "/usr/bin/${PY}3"

  printf '%s\n' '--- PATH shim selftest (restricted PATH avoids executing hf) ---'
  mkdir -p "$tmpdir/bin"
  if command -v git-xet >/dev/null 2>&1; then
    ln -sf "$(command -v git-xet)" "$tmpdir/bin/git-xet"
  fi
  local shim_out shim_rc
  shim_out=$(PATH="$ROOT/tools/no-python-shim:$tmpdir/bin:/usr/bin:/bin" bash "$SHIM_SELFTEST" 2>&1)
  shim_rc=$?
  printf '%s\n' "$shim_out"
  if [ "$shim_rc" -eq 0 ]; then
    ok "no-python-shim selftest passed (hf skipped to honor no-interpreter rule)"
  else
    bad "no-python-shim selftest failed rc=$shim_rc"
  fi

  printf '%s\n' '--- inside-sandbox selftest ---'
  local inside_rc
  "$WRAPPER" /bin/bash "$SELF" --inside "$blocked"
  inside_rc=$?
  if [ "$inside_rc" -eq 0 ]; then
    ok "inside-sandbox selftest returned 0"
  else
    bad "inside-sandbox selftest returned $inside_rc"
  fi

  printf 'OUTSIDE SUMMARY pass=%s fail=%s\n' "$pass" "$fail"
  if [ "$fail" -eq 0 ]; then
    printf 'python_free_launch_selftest: OK pass=%s\n' "$pass"
    return 0
  fi
  printf 'python_free_launch_selftest: FAIL pass=%s fail=%s\n' "$pass" "$fail"
  return 1
}

if [ "${1:-}" = "--inside" ]; then
  if [ -z "${2:-}" ] || [ ! -f "${2:-}" ]; then
    printf 'INSIDE FAIL: blocked list file missing\n'
    exit 1
  fi
  inside_main "$2"
  exit $?
fi

outside_main
exit $?
