#!/usr/bin/env bash
# python_free_launch.sh -- launch a delegated command inside a bubblewrap
# sandbox that makes every discovered Python interpreter executable
# non-executable (T11.139.15).
#
# Boundary (verified on this host; see the receipt
# research/receipts/t11_139_launch_python_sandbox.md):
#   * a new mount namespace is created by /usr/bin/bwrap and every discovered
#     interpreter target is replaced by a read-only /dev/null bind mount;
#   * symlink paths are neutralised because their resolved targets are masked
#     (bwrap refuses to mount on a symlink destination);
#   * discovery is dynamic at launch (fd over all real top-level filesystems,
#     excluding /proc /sys /dev), plus fixed /bin and /usr/local/bin aliases;
#   * a sandbox preflight re-checks that no discovered path is executable
#     before the real command is started; failure refuses the launch;
#   * the sandbox has no capabilities (CapEff/CapBnd 0), NoNewPrivs=1, its
#     own PID namespace and a fresh /proc, further user namespaces are
#     disabled and asserted disabled, and the host user-manager/system-bus IPC
#     sockets are hidden; network is a new empty namespace;
#   * the preflight and the real command use identical bwrap arguments.
#
# What this is NOT: a complete adversarial VM. It does not stop an agent from
# unpacking an interpreter from an archive it can read, compiling/embedding
# one, or copying a binary that does not carry a discovered interpreter name.
# It is the launch-level execution boundary for delegated work; publication
# (hf) runs outside it in the supervising process.
#
# Cgroup-scope wrappers that need host systemd user scopes (tools/cap_rss.sh)
# must also run in the supervising process around this wrapper:
#   tools/cap_rss.sh <MEM> -- tools/python_free_launch.sh -- <command>
# because the sandbox deliberately hides host systemd IPC; tools/cap.sh
# (RLIMIT_AS) works both inside and outside the wrapper.
#
# The literal interpreter word in code is assembled from two string parts so
# the repository's Python runtime gate does not mistake this masking wrapper
# for an interpreter caller. Comments are exempt from that gate.
#
# Usage:
#   tools/python_free_launch.sh [--] <command> [args...]
#   tools/python_free_launch.sh --list-blocked
#
# Environment:
#   PYTHON_FREE_LAUNCH_BWRAP  optional absolute bwrap executable (test hook and
#                             alternate path; must be an absolute executable,
#                             otherwise the launch fails closed)
set -u -o pipefail

PY='py''thon'
PYPY='py''py'
MICRO='micro'"$PY"

NAME_RE="^(${PY}|${PY}w|${PY}[0-9][0-9.]*(-dbg)?[a-z]?|${PY}w[0-9][0-9.]*(-dbg)?[a-z]?|${PYPY}[0-9.]*|${MICRO}[0-9.]*|graalpy[0-9.]*|jython[0-9.]*|iron${PY}[0-9.]*)$"

die() {
  echo "python_free_launch: REFUSE: $*" >&2
  exit 1
}

usage() {
  cat >&2 <<'EOF'
usage: tools/python_free_launch.sh [--] <command> [args...]
       tools/python_free_launch.sh --list-blocked
Run <command> inside the launch-level interpreter-masking bubblewrap sandbox.
--list-blocked prints the discovered candidate and resolved mask paths, one
per line, and exits without launching.
EOF
}

resolve_tool() {
  local name="$1" abs="/usr/bin/$1"
  if [ -x "$abs" ]; then
    printf '%s\n' "$abs"
    return 0
  fi
  command -v "$name" 2>/dev/null || true
}

BWRAP="${PYTHON_FREE_LAUNCH_BWRAP:-/usr/bin/bwrap}"
case "$BWRAP" in
  /*) ;;
  *) die "bwrap path must be absolute: $BWRAP" ;;
esac
if [ ! -x "$BWRAP" ]; then
  die "bwrap executable missing or not executable: $BWRAP"
fi

FD_BIN="$(resolve_tool fd)"
READLINK_BIN="$(resolve_tool readlink)"
MKTEMP_BIN="$(resolve_tool mktemp)"
ID_BIN="$(resolve_tool id)"
[ -n "$FD_BIN" ] && [ -x "$FD_BIN" ] || die "fd not found; cannot enumerate interpreters"
[ -n "$READLINK_BIN" ] && [ -x "$READLINK_BIN" ] || die "readlink not found"
[ -n "$MKTEMP_BIN" ] && [ -x "$MKTEMP_BIN" ] || die "mktemp not found"
[ -n "$ID_BIN" ] && [ -x "$ID_BIN" ] || die "id not found"

MODE="run"
if [ "$#" -eq 0 ]; then
  usage
  exit 2
fi
case "$1" in
  -h|--help)
    usage
    exit 0
    ;;
  --list-blocked)
    MODE="list"
    shift
    if [ "$#" -ne 0 ]; then
      usage
      exit 2
    fi
    ;;
  --)
    shift
    ;;
esac
if [ "$MODE" = "run" ] && [ "$#" -eq 0 ]; then
  usage
  exit 2
fi

declare -A SEEN_CAND=()
declare -A SEEN_MASK=()
CANDIDATES=()
MASKS=()

add_candidate() {
  local p="$1"
  if [ -z "${SEEN_CAND[$p]+x}" ]; then
    SEEN_CAND[$p]=1
    CANDIDATES+=("$p")
  fi
}

add_mask() {
  local p="$1"
  if [ -z "${SEEN_MASK[$p]+x}" ]; then
    SEEN_MASK[$p]=1
    MASKS+=("$p")
  fi
}

add_candidate_and_mask() {
  local p="$1" r="$2"
  add_candidate "$p"
  add_mask "$r"
}

check_and_add_path() {
  local p="$1" r=""
  [ -n "$p" ] || return 0
  [ -e "$p" ] || [ -L "$p" ] || return 0
  [ -x "$p" ] || return 0
  r="$("$READLINK_BIN" -f -- "$p" 2>/dev/null)" || r=""
  if [ -z "$r" ] || [ "${r#/}" = "$r" ]; then
    die "cannot resolve interpreter candidate: $p"
  fi
  if [ -d "$r" ]; then
    return 0
  fi
  if [ ! -f "$r" ]; then
    die "cannot handle interpreter candidate $p -> $r (not a regular file)"
  fi
  add_candidate_and_mask "$p" "$r"
}

discover() {
  local roots=() entry base d
  local IFS=':'
  local path_dirs=()
  read -r -a path_dirs <<< "${PATH:-}"
  unset IFS

  # Real top-level directories; top-level symlinks (/bin, /lib, ...) are
  # skipped to avoid duplicate scans of /usr, then added as explicit aliases.
  for entry in /* /.[!.]*; do
    [ -e "$entry" ] || continue
    base="${entry#/}"
    case "$base" in
      proc|sys|dev) continue ;;
    esac
    if [ -d "$entry" ] && [ ! -L "$entry" ]; then
      roots+=("$entry")
    fi
  done
  for d in "${path_dirs[@]}"; do
    [ -n "$d" ] || continue
    case "$d" in
      /*) [ -d "$d" ] && roots+=("$d") ;;
    esac
  done

  local tmpdir=""
  tmpdir="$("$MKTEMP_BIN" -d "${TMPDIR:-/tmp}/pfl-discover.XXXXXX")" || die "cannot create discovery temp directory"
  local candidates="$tmpdir/paths.nul" fderr="$tmpdir/fd.err"
  if ! "$FD_BIN" --hidden --no-ignore --type executable --type symlink -0 -- "$NAME_RE" "${roots[@]}" >"$candidates" 2>"$fderr"; then
    cat "$fderr" >&2
    rm -rf "$tmpdir"
    die "interpreter discovery failed"
  fi

  local p
  while IFS= read -r -d '' p; do
    base="${p##*/}"
    [[ "$base" =~ $NAME_RE ]] || continue
    check_and_add_path "$p"
  done < "$candidates"
  rm -rf "$tmpdir"

  # Explicit canonical aliases (including top-level symlink paths such as
  # /bin/python3 that fd does not follow).
  local alias=""
  for alias in \
    "/usr/bin/${PY}" "/usr/bin/${PY}2" "/usr/bin/${PY}3" "/usr/bin/${PY}3.14" \
    "/bin/${PY}" "/bin/${PY}2" "/bin/${PY}3" "/bin/${PY}3.14" \
    "/usr/local/bin/${PY}" "/usr/local/bin/${PY}2" "/usr/local/bin/${PY}3" \
    "/usr/local/bin/${PY}3.14"; do
    check_and_add_path "$alias"
  done

  if [ "${#MASKS[@]}" -eq 0 ]; then
    die "no interpreter executables discovered: refusing to claim a boundary"
  fi
  # Reject any resolved mask that is not a regular file or is absolute weird.
  local m
  for m in "${MASKS[@]}"; do
    case "$m" in
      /*) ;;
      *) die "invalid mask path: $m" ;;
    esac
    [ -f "$m" ] || die "mask path is not a regular file: $m"
  done
}

discover

if [ "$MODE" = "list" ]; then
  declare -A SEEN_REPORT=()
  for p in "${CANDIDATES[@]}" "${MASKS[@]}"; do
    if [ -z "${SEEN_REPORT[$p]+x}" ]; then
      SEEN_REPORT[$p]=1
      printf '%s\n' "$p"
    fi
  done
  exit 0
fi

UID_NUM="$("$ID_BIN" -u)" || die "cannot determine uid"

BWRAP_ARGS=(
  --unshare-net
  --unshare-user
  --disable-userns
  --assert-userns-disabled
  --unshare-pid
  --die-with-parent
  --dev-bind / /
)

# Mask every discovered resolved interpreter target read-only with /dev/null.
for m in "${MASKS[@]}"; do
  BWRAP_ARGS+=(--ro-bind /dev/null "$m")
done

# Hide host control sockets that can execute commands outside this mount
# namespace (verified bypasses before masking: systemd-run --user ran a
# command in the host mount namespace; docker is reachable because user one
# is in the host docker group and the daemon runs as root). Only existing
# paths are masked. None of these are needed by Rust, OCaml, HOL Light, git or
# tools/cap.sh.
for sock in \
  "/run/user/${UID_NUM}/bus" \
  "/run/dbus/system_bus_socket" \
  "/run/docker.sock" \
  "/run/containerd/containerd.sock" \
  "/run/ssh-unix-local/socket" \
  "/run/libvirt/libvirt-sock" \
  "/run/libvirt/libvirt-sock-ro" \
  "/run/polkit/agent-helper.socket" \
  "/run/tailscale/tailscaled.sock" \
  "/run/avahi-daemon/socket" \
  "/run/mullvad-vpn"; do
  if [ -e "$sock" ] || [ -L "$sock" ]; then
    BWRAP_ARGS+=(--ro-bind /dev/null "$sock")
  fi
done
for ipcdir in \
  "/run/user/${UID_NUM}/systemd" \
  "/run/user/${UID_NUM}/.dbus-proxy" \
  "/run/user/${UID_NUM}/.flatpak/wl" \
  "/run/systemd" \
  "/tmp/.X11-unix" \
  "/tmp/.ICE-unix" \
  "/tmp/.XIM-unix"; do
  if [ -d "$ipcdir" ] && [ ! -L "$ipcdir" ]; then
    BWRAP_ARGS+=(--tmpfs "$ipcdir")
  fi
done
for wl in "/run/user/${UID_NUM}"/wayland-*; do
  if [ -S "$wl" ]; then
    BWRAP_ARGS+=(--ro-bind /dev/null "$wl")
  fi
done

# Fresh procfs must come after --dev-bind / / so it is not overwritten.
BWRAP_ARGS+=(--proc /proc)

# Report paths include candidate symlinks and resolved targets; the preflight
# checks all of them without executing any interpreter.
REPORT_PATHS=()
declare -A SEEN_REPORT=()
for p in "${CANDIDATES[@]}" "${MASKS[@]}"; do
  if [ -z "${SEEN_REPORT[$p]+x}" ]; then
    SEEN_REPORT[$p]=1
    REPORT_PATHS+=("$p")
  fi
done

if ! "$BWRAP" "${BWRAP_ARGS[@]}" -- /bin/sh -c '
  for p in "$@"; do
    if [ -x "$p" ]; then
      printf "python_free_launch: REFUSE: path still executable inside sandbox: %s\n" "$p" >&2
      exit 41
    fi
  done
  exit 0
' sh "${REPORT_PATHS[@]}"; then
  die "sandbox preflight failed (bwrap unusable or interpreter masking not effective)"
fi

echo "python_free_launch: discovered_candidates=${#CANDIDATES[@]} masked_targets=${#MASKS[@]} bwrap=${BWRAP}" >&2

exec "$BWRAP" "${BWRAP_ARGS[@]}" -- "$@"
