#!/bin/sh
# tools/bootstrap_lab.sh — provision the verification laboratory, idempotently and fail-closed.
#
# Dry-run by default. `--apply` executes. A failed step is reported AND makes the
# script exit non-zero; it is never silently retried or downgraded.
#
# Platform-aware: the package manager is chosen from /etc/os-release (pacman on
# Arch/CachyOS, apt on Debian/Ubuntu, dnf on Fedora, zypper on openSUSE), brew on
# Darwin. Pinned tarball tools are only fetched when research/toolchains.lock.json
# records a `url` AND a `sha256`; otherwise the script names the exact prerequisite
# and exits non-zero (EXTERNAL_ACTION_REQUIRED), rather than substituting a tool.

set -u
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
APPLY=0
[ "${1:-}" = "--apply" ] && APPLY=1

FAILURES=0
EXTERNAL=0

run() {
    if [ "$APPLY" -eq 1 ]; then
        echo "+ $*"
        "$@"
        rc=$?
        if [ "$rc" -ne 0 ]; then
            echo "bootstrap_lab: FAILED (rc=$rc): $*" >&2
            FAILURES=$((FAILURES + 1))
        fi
    else
        echo "  would run: $*"
    fi
}

have() { command -v "$1" >/dev/null 2>&1; }

# state <tool> — ask the doctor, do not guess.
state() {
    "$ROOT/tools/lab_doctor.sh" 2>/dev/null | awk -v t="$1" '$2==t {print $3; exit}'
}

os_release() {
    key=$1
    [ -r /etc/os-release ] && . /etc/os-release 2>/dev/null
    eval "printf '%s' \"\${$key:-}\""
}

PKG=""
case "$(uname -s)" in
    Darwin) PKG=brew ;;
    Linux)
        ID=$(os_release ID)
        LIKE=$(os_release ID_LIKE)
        case "$ID $LIKE" in
            *arch*|*cachyos*|*manjaro*) PKG=pacman ;;
            *debian*|*ubuntu*|*mint*|*pop*) PKG=apt ;;
            *fedora*|*rhel*|*centos*) PKG=dnf ;;
            *suse*|*opensuse*) PKG=zypper ;;
        esac
        ;;
esac

install_pkg() {
    name=$1
    case "$PKG" in
        pacman) run sudo pacman -S --needed --noconfirm "$name" ;;
        apt)    run sudo apt-get install -y "$name" ;;
        dnf)    run sudo dnf install -y "$name" ;;
        zypper) run sudo zypper --non-interactive install "$name" ;;
        brew)   run brew install "$name" ;;
        *) echo "bootstrap_lab: no package manager detected for this host" >&2
           echo "bootstrap_lab: the exact requirement is: install '$name' with the platform package manager" >&2
           EXTERNAL=$((EXTERNAL + 1)); return 1 ;;
    esac
}

echo "== host =="
echo "  uname: $(uname -srm)"
echo "  package manager: ${PKG:-none detected}"
[ -r /etc/os-release ] && echo "  os-release: $(os_release PRETTY_NAME)"

echo "== core =="
for pair in "cadical:cadical" "rocq:coq" "qemu-aarch64:qemu-user"; do
    tool=${pair%%:*}; pkg=${pair##*:}
    s=$(state "$tool")
    if [ "$s" = "ok" ]; then echo "  $tool: ok"; else
        echo "  $tool: ${s:-unknown}"
        install_pkg "$pkg" || true
    fi
done

if [ ! -x "$ROOT/.bench/kf01b/lrat-trim-src/lrat-trim" ] && [ -d "$ROOT/.bench/kf01b/lrat-trim-src" ]; then
    run make -C "$ROOT/.bench/kf01b/lrat-trim-src"
fi

echo "== pinned frontier trees (recovered, not reinstalled) =="
for tool in metamath metamath-zero candle-cake nanoda dedukti lambdapi holtrace; do
    printf '  %-16s %s\n' "$tool" "$(state "$tool")"
done
echo "  These live under .bench/frontier and .bench/kf01b; see research/receipts/lviii-frontier-installed.md."

echo "== pinned toolchains =="
if [ -x "$HOME/.kani/kani-0.67.0/bin/kani-driver" ]; then echo "  kani 0.67.0: ok"; else
    echo "  kani: missing — record the release URL+sha256 in research/toolchains.lock.json"; EXTERNAL=$((EXTERNAL + 1)); fi

echo "== missing tools =="
# Each missing tool must name how it is obtained. Pinned URLs are honoured only with a digest.
sed -n '/"missing": \[/,/^  \]/p' "$ROOT/research/toolchains.lock.json" | awk '
  /"name":/ { gsub(/[",]/, ""); name=$2 }
  /"acquisition":/ { sub(/^.*"acquisition": "/, ""); sub(/".*$/, ""); acq=$0 }
  /"url":/ { sub(/^.*"url": "/, ""); sub(/".*$/, ""); url=$0 }
  /"sha256":/ { sub(/^.*"sha256": "/, ""); sub(/".*$/, ""); sum=$0 }
  /^    \}/ {
    if (name != "" && url == "" ) printf "  %-16s EXTERNAL_ACTION_REQUIRED: %s\n", name, acq;
    if (name != "" && url != "" && sum == "") printf "  %-16s FAIL: url without sha256\n", name;
    if (name != "" && url != "" && sum != "") printf "  %-16s PINNED: %s %s\n", name, url, sum;
    name=""; acq=""; url=""; sum=""
  }
'

for tool in verus isabelle cake_lpr sail aeneas refinedrust z3 cvc5; do
    if [ "$(state "$tool")" = "ok" ]; then continue; fi
    case "$tool" in
        z3|cvc5) install_pkg "$tool" || true ;;
        *) : ;;  # enumerated above from the lock; nothing is downloaded without a digest
    esac
done

echo
if [ "$APPLY" -eq 0 ]; then
    echo "dry run: re-run with --apply to execute the commands above"
fi
if [ "$FAILURES" -ne 0 ]; then
    echo "bootstrap_lab: $FAILURES step(s) FAILED" >&2
    exit 1
fi
if [ "$APPLY" -eq 1 ] && [ "$EXTERNAL" -ne 0 ]; then
    echo "bootstrap_lab: $EXTERNAL item(s) require an external action (see above)" >&2
    exit 1
fi
if [ "$APPLY" -eq 1 ]; then
    echo "apply finished: run tools/lab_doctor.sh --json=research/toolchains.json"
else
    echo "bootstrap_lab: plan complete"
fi
