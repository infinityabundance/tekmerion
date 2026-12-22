#!/usr/bin/env bash
# dev_jail.sh -- run a command with the human-proof trees hidden/empty.
#
# The default-deny lock in the native `proof_access` tool relies on filesystem
# modes.
# A development command that should not even see the human-proof paths can run
# under this wrapper: each default-denied root
#
#   .bench/s2n-bignum/*/proofs
#   .bench/ml_files
#
# is replaced, inside an unprivileged user+mount namespace, by an empty
# directory.  Proof files are absent inside the namespace and the host tree is
# untouched (including its mode-000 lock).
#
# Backends, tried in order:
#   1. unshare -r -m   (unprivileged user namespace + mount namespace)
#   2. bwrap           (bubblewrap unprivileged sandbox, if installed)
#   3. fail closed: exit 2 with the exact probe error, unless
#      --allow-no-isolation is passed (then run with a fixture TMPDIR and a
#      loud warning; this is an explicit unsafe fallback, never silent).
#
# Usage:
#   tools/dev_jail.sh --without-proofs -- <command> [args...]
#   tools/dev_jail.sh --check
#   tools/dev_jail.sh [--repo DIR] [--without-proofs] [--allow-no-isolation] -- CMD...
#
# --without-proofs is accepted for readability; hiding the proof roots is the
# wrapper's purpose and is always performed when a backend is available.

set -u

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
default_repo="$(cd "$here/.." && pwd)"
repo="$default_repo"
check_only=0
allow_no_isolation=0
backend_pref="auto"

usage() {
  cat >&2 <<'EOF'
usage: tools/dev_jail.sh [--repo DIR] [--without-proofs] [--allow-no-isolation] -- <command> [args...]
       tools/dev_jail.sh --check [--repo DIR]
  Runs <command> with .bench/s2n-bignum/*/proofs and .bench/ml_files replaced
  by empty directories inside an unprivileged isolation namespace, so proof
  content is absent and reading it fails closed. The host tree is untouched.
EOF
  exit 2
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --repo)
      [ "$#" -ge 2 ] || usage
      repo="$2"
      shift 2
      ;;
    --repo=*)
      repo="${1#--repo=}"
      shift
      ;;
    --without-proofs)
      shift
      ;;
    --allow-no-isolation)
      allow_no_isolation=1
      shift
      ;;
    --check)
      check_only=1
      shift
      ;;
    --backend)
      [ "$#" -ge 2 ] || usage
      backend_pref="$2"
      shift 2
      ;;
    -h|--help)
      usage
      ;;
    --)
      shift
      break
      ;;
    *)
      echo "dev_jail.sh: unknown argument '$1'" >&2
      usage
      ;;
  esac
done

if [ "$check_only" -eq 0 ] && [ "$#" -eq 0 ]; then
  usage
fi

repo="$(cd "$repo" && pwd)" || {
  echo "dev_jail.sh: repository not found: $repo" >&2
  exit 2
}

roots=()
shopt -s nullglob
for candidate in "$repo"/.bench/s2n-bignum/*/proofs "$repo"/.bench/ml_files; do
  if [ -e "$candidate" ] || [ -L "$candidate" ]; then
    roots+=("$candidate")
  fi
done
shopt -u nullglob

unshare_probe_error=""
bwrap_probe_error=""

probe_unshare() {
  local err
  if ! command -v unshare >/dev/null 2>&1; then
    unshare_probe_error="unshare not installed"
    return 1
  fi
  if err="$(unshare -r -m -- true 2>&1)"; then
    return 0
  fi
  unshare_probe_error="unshare -r -m failed: ${err:-unknown error}"
  return 1
}

probe_bwrap() {
  local err
  if ! command -v bwrap >/dev/null 2>&1; then
    bwrap_probe_error="bwrap not installed"
    return 1
  fi
  if err="$(bwrap --ro-bind / / /bin/true 2>&1)"; then
    return 0
  fi
  bwrap_probe_error="bwrap failed: ${err:-unknown error}"
  return 1
}

choose_backend() {
  case "$backend_pref" in
    auto)
      if probe_unshare; then
        echo "unshare-user-mount"
        return 0
      fi
      if probe_bwrap; then
        echo "bwrap"
        return 0
      fi
      return 1
      ;;
    unshare)
      if probe_unshare; then
        echo "unshare-user-mount"
        return 0
      fi
      return 1
      ;;
    bwrap)
      if probe_bwrap; then
        echo "bwrap"
        return 0
      fi
      return 1
      ;;
    *)
      echo "dev_jail.sh: unknown backend '$backend_pref'" >&2
      return 2
      ;;
  esac
}

backend="$(choose_backend)" || backend_rc=$?
backend_rc="${backend_rc:-0}"

if [ "$check_only" -eq 1 ]; then
  if [ "$backend_rc" -ne 0 ] || [ -z "$backend" ]; then
    echo "dev_jail: backend=none blocker=\"unshare: ${unshare_probe_error}; bwrap: ${bwrap_probe_error}\""
    for root in "${roots[@]}"; do
      echo "dev_jail: root=${root#"$repo"/}"
    done
    exit 3
  fi
  echo "dev_jail: backend=$backend roots=${#roots[@]}"
  for root in "${roots[@]}"; do
    echo "dev_jail: root=${root#"$repo"/}"
  done
  exit 0
fi

if [ "$backend_rc" -ne 0 ] || [ -z "$backend" ]; then
  blocker="unshare: ${unshare_probe_error}; bwrap: ${bwrap_probe_error}"
  echo "dev_jail.sh: cannot isolate proof roots: $blocker" >&2
  if [ "$allow_no_isolation" -ne 1 ]; then
    echo "dev_jail.sh: refusing to run without isolation (fail closed); pass --allow-no-isolation for the unsafe TMPDIR-only fallback" >&2
    exit 2
  fi
  echo "dev_jail.sh: WARNING --allow-no-isolation set; running with fixture TMPDIR, proof roots are NOT hidden" >&2
  tmpdir="$(mktemp -d "${TMPDIR:-/tmp}/tekmerion-dev-jail-XXXXXX")" || {
    echo "dev_jail.sh: cannot create fallback TMPDIR" >&2
    exit 2
  }
  trap 'rm -rf "$tmpdir"' EXIT
  mkdir -p "$tmpdir/tmp"
  export TMPDIR="$tmpdir/tmp"
  export TEKMERION_DEV_JAIL="no-isolation-fallback"
  "$@"
  exit $?
fi

tmp="$(mktemp -d "${TMPDIR:-/tmp}/tekmerion-dev-jail-XXXXXX")" || {
  echo "dev_jail.sh: cannot create temporary mount directory" >&2
  exit 2
}
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/empty" "$tmp/tmp"
# The empty source is mode 000 as well: the proof root reads as locked and
# empty inside the namespace (no proof file exists there; opening a proof path
# fails closed with ENOENT).  The mapped namespace root can still list the
# empty directory; an ordinary non-root process sees permission denied.
chmod 0000 "$tmp/empty"

quote_sh() {
  printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"
}

script="$tmp/launch.sh"
{
  echo '#!/usr/bin/env bash'
  echo 'set -eu'
  echo 'mount --make-rprivate / 2>/dev/null || true'
  for root in "${roots[@]}"; do
    q_root="$(quote_sh "$root")"
    q_empty="$(quote_sh "$tmp/empty")"
    echo "if [ -e $q_root ] || [ -L $q_root ]; then mount --bind $q_empty $q_root; fi"
  done
  # Drop the capabilities granted in the user namespace so mode-000 denies
  # work exactly as on the host (the namespace root is only needed for mount).
  echo 'if command -v setpriv >/dev/null 2>&1; then'
  echo '  exec setpriv --bounding-set=-all --inh-caps=-all --ambient-caps=-all -- "$@"'
  echo 'fi'
  echo 'exec "$@"'
} > "$script"
chmod 0755 "$script"

export TMPDIR="$tmp/tmp"
export TEKMERION_DEV_JAIL="$backend"

if [ "$backend" = "unshare-user-mount" ]; then
  unshare -r -m -- "$script" "$@"
  rc=$?
elif [ "$backend" = "bwrap" ]; then
  bwrap_args=(--ro-bind / / --dev /dev --proc /proc --bind "$tmp" "$tmp")
  for root in "${roots[@]}"; do
    bwrap_args+=(--bind "$tmp/empty" "$root")
  done
  bwrap "${bwrap_args[@]}" "$@"
  rc=$?
else
  echo "dev_jail.sh: unknown backend '$backend'" >&2
  exit 2
fi
exit $rc
