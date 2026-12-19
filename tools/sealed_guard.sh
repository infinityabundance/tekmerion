#!/bin/sh
# sealed_guard.sh -- mechanical withholding guard for a sealed-pilot run (XCII.228).
#
# Given a task id and the inputs of a command, refuse to run when an input would
# reach a target proof body or an equivalent target-specific correctness theorem.
# The guard is deliberately lexical: it inspects argument names, never their
# contents, so it cannot itself read a proof.
#
# Checks
#   1. the object is a `.o` (never a `.ml`);
#   2. no `--lemmas` / `--prelude` argument points at an upstream proof file, a
#      file under a `proofs/` directory, or a file whose name matches the
#      target's routine;
#   3. a query file, if given, lives under `research/sealed/queries/` (or is one
#      of the explicitly allowed `--allow-query` paths) and is not an upstream
#      `.ml`;
#   4. egress is recorded as `unverified`: this guard cannot prove where bytes
#      are sent, so it says so instead of implying enforcement.
#
# It prints exactly one machine-readable line:
#   sealed_guard: task=<id> verdict=<allow|refuse> reason=<text>
# and exits 0 on allow, 1 on refuse, 2 on a usage error.
#
# `--self-test` runs three synthetic cases (object ok / `.ml` as object /
# upstream proof in `--lemmas`) and exits non-zero unless each expected verdict
# holds.

set -u

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd) || exit 2
ROOT=$(CDPATH= cd -- "$script_dir/.." && pwd) || exit 2

G_TASK=""
G_OBJECT=""
G_QUERY=""
G_ROUTINE=""
G_ALLOW=""
G_LEMMAS=""
G_VERDICT=""
G_REASON=""

usage() {
  cat >&2 <<'USAGE'
usage: tools/sealed_guard.sh --task <id> --object <path> [options]
       tools/sealed_guard.sh --self-test

  --task <id>          sealed task id, e.g. arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT
  --object <path>      the .o given to the engine
  --lemmas <path>      a --lemmas / prelude input (repeatable; --prelude is an alias)
  --prelude <path>     alias for --lemmas
  --query <path>       the formal query, if any
  --allow-query <path> extra query path permitted outside research/sealed/queries/
  --routine <name>     override the routine name derived from the task id
  --self-test          run the three synthetic cases
USAGE
}

abspath() {
  if command -v realpath >/dev/null 2>&1; then
    realpath -m -- "$1" 2>/dev/null && return 0
  fi
  case "$1" in
    /*) printf '%s\n' "$1" ;;
    *) printf '%s/%s\n' "$(pwd)" "$1" ;;
  esac
}

is_under() {
  # is_under <path> <dir>
  case "$1" in
    "$2"|"$2"/*) return 0 ;;
  esac
  return 1
}

guard_check() {
  G_VERDICT=allow
  G_REASON=""

  object=$G_OBJECT
  query=$G_QUERY
  routine=$G_ROUTINE

  # 1. the object must be an object file, never a proof source.
  if [ -z "$object" ]; then
    G_VERDICT=refuse
    G_REASON="object_missing"
    return 1
  fi
  case "$object" in
    *.ml|*.ML)
      G_VERDICT=refuse
      G_REASON="object_is_ml"
      return 1
      ;;
    *.o|*.O|*.obj)
      ;;
    *)
      G_VERDICT=refuse
      G_REASON="object_not_o"
      return 1
      ;;
  esac
  # A symlink or path traversal must not hide a proof source or proof tree.
  obj_abs=$(abspath "$object")
  case "$obj_abs" in
    *.ml|*.ML)
      G_VERDICT=refuse
      G_REASON="object_resolves_to_ml:$obj_abs"
      return 1
      ;;
  esac
  case "/$obj_abs" in
    *"/proofs/"*|*"/ml_files/"*|*"/toplevel-thms/"*)
      G_VERDICT=refuse
      G_REASON="object_in_forbidden_tree:$obj_abs"
      return 1
      ;;
  esac

  # Derive the routine from <arch>.<routine>.<THEOREM> when not overridden.
  if [ -z "$routine" ]; then
    case "$G_TASK" in
      *.*)
        rest=${G_TASK#*.}
        routine=${rest%%.*}
        ;;
      *)
        routine=""
        ;;
    esac
  fi

  # 2. no lemmas/prelude may point at a proof or a routine-named file.
  while IFS= read -r lem; do
    [ -n "$lem" ] || continue
    case "$lem" in
      *.ml|*.ML)
        G_VERDICT=refuse
        G_REASON="lemmas_is_ml:$lem"
        return 1
        ;;
    esac
    lem_abs=$(abspath "$lem")
    case "$lem_abs" in
      *.ml|*.ML)
        G_VERDICT=refuse
        G_REASON="lemmas_resolves_to_ml:$lem_abs"
        return 1
        ;;
    esac
    case "/$lem_abs" in
      *"/proofs/"*)
        G_VERDICT=refuse
        G_REASON="lemmas_in_proofs:$lem_abs"
        return 1
        ;;
    esac
    case "/$lem" in
      *"/proofs/"*)
        G_VERDICT=refuse
        G_REASON="lemmas_in_proofs:$lem"
        return 1
        ;;
    esac
    if [ -n "$routine" ]; then
      case "/$lem" in
        *"/$routine".*|*"/$routine")
          G_VERDICT=refuse
          G_REASON="lemmas_matches_routine:$lem"
          return 1
          ;;
      esac
    fi
  done <<EOF
$G_LEMMAS
EOF

  # 3. a query must live under the sealed queries directory (or an allowed path)
  #    and must never be an upstream proof.
  if [ -n "$query" ]; then
    case "$query" in
      *.ml|*.ML)
        G_VERDICT=refuse
        G_REASON="query_is_ml"
        return 1
        ;;
    esac
    case "/$query" in
      *"/proofs/"*)
        G_VERDICT=refuse
        G_REASON="query_in_proofs"
        return 1
        ;;
    esac
    qabs=$(abspath "$query")
    case "$qabs" in
      *.ml|*.ML)
        G_VERDICT=refuse
        G_REASON="query_resolves_to_ml:$qabs"
        return 1
        ;;
    esac
    case "/$qabs" in
      *"/proofs/"*)
        G_VERDICT=refuse
        G_REASON="query_in_proofs:$qabs"
        return 1
        ;;
    esac
    queries_dir=$(abspath "$ROOT/research/sealed/queries")
    allowed=0
    if is_under "$qabs" "$queries_dir"; then
      allowed=1
    fi
    if [ "$allowed" -eq 0 ]; then
      while IFS= read -r aq; do
        [ -n "$aq" ] || continue
        if [ "$qabs" = "$(abspath "$aq")" ]; then
          allowed=1
        fi
      done <<EOF
$G_ALLOW
EOF
    fi
    if [ "$allowed" -eq 0 ]; then
      G_VERDICT=refuse
      G_REASON="query_outside_sealed_queries"
      return 1
    fi
  fi

  # 4. egress cannot be enforced here; record it honestly.
  G_REASON="object_o lemmas_ok query_ok; egress: unverified"
  return 0
}

emit_line() {
  printf 'sealed_guard: task=%s verdict=%s reason=%s\n' \
    "$G_TASK" "$G_VERDICT" "$G_REASON"
}

SELF_FAIL=0
self_case() {
  label=$1
  expected=$2
  task=$3
  object=$4
  query=$5
  allow=$6
  lemmas=$7

  G_TASK=$task
  G_OBJECT=$object
  G_QUERY=$query
  G_ROUTINE=""
  G_ALLOW=$allow
  G_LEMMAS=$lemmas

  guard_check || true

  if [ "$G_VERDICT" != "$expected" ]; then
    printf 'sealed_guard: self-test FAIL %s expected=%s got=%s reason=%s\n' \
      "$label" "$expected" "$G_VERDICT" "$G_REASON" >&2
    SELF_FAIL=$((SELF_FAIL + 1))
  else
    printf 'sealed_guard: self-test ok %s verdict=%s\n' "$label" "$G_VERDICT"
  fi
}

self_test() {
  tmp=$(mktemp -d "${TMPDIR:-/tmp}/sealed_guard.XXXXXX") || {
    printf 'sealed_guard: self-test cannot create a temp dir\n' >&2
    exit 2
  }
  trap 'rm -rf "$tmp"' EXIT HUP INT TERM
  mkdir -p "$tmp/proofs"
  : >"$tmp/good.o"
  : >"$tmp/bad.ml"
  : >"$tmp/proofs/bignum_foo.ml"

  task="arm.bignum_foo.BIGNUM_FOO_CORRECT"

  # Case A: an object file is allowed.
  self_case "object-ok" allow "$task" "$tmp/good.o" "" "" ""
  # Case B: a .ml as the object is refused.
  self_case "ml-object" refuse "$task" "$tmp/bad.ml" "" "" ""
  # Case C: an upstream proof passed as --lemmas is refused.
  self_case "proof-lemmas" refuse "$task" "$tmp/good.o" "" "" \
    "$tmp/proofs/bignum_foo.ml"

  trap - EXIT HUP INT TERM
  rm -rf "$tmp"

  if [ "$SELF_FAIL" -ne 0 ]; then
    printf 'sealed_guard: self-test verdict=fail failures=%s\n' "$SELF_FAIL" >&2
    exit 1
  fi
  printf 'sealed_guard: self-test verdict=pass cases=3\n'
  exit 0
}

self_test_requested=0

while [ "$#" -gt 0 ]; do
  case "$1" in
    --task)
      [ "$#" -ge 2 ] || { usage; exit 2; }
      G_TASK=$2
      shift 2
      continue
      ;;
    --task=*)
      G_TASK=${1#--task=}
      ;;
    --object)
      [ "$#" -ge 2 ] || { usage; exit 2; }
      G_OBJECT=$2
      shift 2
      continue
      ;;
    --object=*)
      G_OBJECT=${1#--object=}
      ;;
    --query)
      [ "$#" -ge 2 ] || { usage; exit 2; }
      G_QUERY=$2
      shift 2
      continue
      ;;
    --query=*)
      G_QUERY=${1#--query=}
      ;;
    --routine)
      [ "$#" -ge 2 ] || { usage; exit 2; }
      G_ROUTINE=$2
      shift 2
      continue
      ;;
    --routine=*)
      G_ROUTINE=${1#--routine=}
      ;;
    --allow-query)
      [ "$#" -ge 2 ] || { usage; exit 2; }
      G_ALLOW="$G_ALLOW$2
"
      shift 2
      continue
      ;;
    --allow-query=*)
      G_ALLOW="$G_ALLOW${1#--allow-query=}
"
      ;;
    --lemmas|--prelude)
      [ "$#" -ge 2 ] || { usage; exit 2; }
      G_LEMMAS="$G_LEMMAS$2
"
      shift 2
      continue
      ;;
    --lemmas=*)
      G_LEMMAS="$G_LEMMAS${1#--lemmas=}
"
      ;;
    --prelude=*)
      G_LEMMAS="$G_LEMMAS${1#--prelude=}
"
      ;;
    --self-test)
      self_test_requested=1
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      printf 'sealed_guard: unknown argument %s\n' "$1" >&2
      usage
      exit 2
      ;;
  esac
  shift
done

if [ "$self_test_requested" -eq 1 ]; then
  self_test
fi

if [ -z "$G_TASK" ] || [ -z "$G_OBJECT" ]; then
  usage
  exit 2
fi

if guard_check; then
  emit_line
  exit 0
fi

emit_line
exit 1
