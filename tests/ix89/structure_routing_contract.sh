#!/bin/sh
# tests/ix89/structure_routing_contract.sh — the mandatory no-name / no-constant contract.
#
# FAIL if any route decision can depend on the routine's name or curve:
#   * a task id, family token, or curve constant appears in the classifier source;
#   * the emitter binary contains a held-out task id (dispatch would be keyed on it);
#   * a held-out task's emit log has no ROUTE line (the class was not printed).
#
# Output: exactly one of ROUTE_CONTRACT_OK / ROUTE_CONTRACT_PARTIAL / ROUTE_CONTRACT_FAIL
# Exit:   0 for OK/PARTIAL, 1 for FAIL, 2 for a usage error.
set -u

TASKS=""; LOGS=""; SHAPE=""; BINARY=""
while [ $# -gt 0 ]; do
    case "$1" in
        --tasks) TASKS=${2:-}; shift 2 ;;
        --logs) LOGS=${2:-}; shift 2 ;;
        --shape-src) SHAPE=${2:-}; shift 2 ;;
        --binary) BINARY=${2:-}; shift 2 ;;
        *) echo "structure_routing_contract: unknown argument $1" >&2; exit 2 ;;
    esac
done
[ -n "$TASKS" ] && [ -n "$LOGS" ] && [ -n "$SHAPE" ] && [ -n "$BINARY" ] || {
    echo "usage: structure_routing_contract.sh --tasks F --logs DIR --shape-src F --binary B" >&2
    exit 2
}
[ -r "$TASKS" ] || { echo "ROUTE_CONTRACT_FAIL"; echo "no task list: $TASKS" >&2; exit 1; }
[ -r "$SHAPE" ] || { echo "ROUTE_CONTRACT_FAIL"; echo "no classifier source: $SHAPE" >&2; exit 1; }

fail=0
routed=0
total=0

# 1. No routine name, family token or curve constant in the classifier source.
while read -r tid dir base tag; do
    [ -n "$tid" ] || continue
    total=$((total + 1))
    for token in "$tid" "$base" "$dir"; do
        if grep -qF -- "$token" "$SHAPE"; then
            echo "FORBIDDEN_IN_CLASSIFIER token=$token file=$SHAPE" >&2
            fail=1
        fi
    done
    # The literal operation spelling may appear as a parameter of a chosen close
    # (`goal_op`), but may NOT be a dispatch key: no `=>` arm may select on it, and
    # the classifier may not mention a real task id.
    if grep -qE '=>.*"(add|sub|neg|double)"' "$SHAPE"; then
        echo "FORBIDDEN_OP_KEY file=$SHAPE" >&2
        fail=1
    fi
    if grep -qF 'bignum_' "$SHAPE"; then
        echo "FORBIDDEN_TASK_PREFIX file=$SHAPE" >&2
        fail=1
    fi
done < "$TASKS"

# 2. The emitter binary must not contain a held-out task id (name-keyed dispatch).
while read -r tid dir base tag; do
    [ -n "$tid" ] || continue
    if [ -n "$base" ] && strings "$BINARY" 2>/dev/null | grep -qxF -- "$tid"; then
        echo "TASK_ID_IN_BINARY task=$tid" >&2
        fail=1
    fi
done < "$TASKS"

# 3. Every task that emitted must have printed its class.
while read -r tid dir base tag; do
    [ -n "$tid" ] || continue
    log="$LOGS/${tag}.phase.emit.log"
    [ -r "$log" ] || continue
    if grep -q '^ROUTE ' "$log"; then
        routed=$((routed + 1))
    elif grep -q '^REFUSED by structure' "$log"; then
        :  # refused after classification is acceptable: the class was printed
    else
        echo "NO_ROUTE_RECORD task=$tid log=$log" >&2
        fail=1
    fi
done < "$TASKS"

if [ "$fail" -eq 1 ]; then
    echo "ROUTE_CONTRACT_FAIL"
    exit 1
fi
if [ "$routed" -eq 0 ] && [ "$total" -gt 0 ]; then
    echo "ROUTE_CONTRACT_PARTIAL"
    exit 0
fi
echo "ROUTE_CONTRACT_OK"
exit 0
