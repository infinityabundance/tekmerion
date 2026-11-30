#!/bin/bash
# XXXV.5: explicit lever events, no inferred counts.
#
# Parses one phase-mode `.correct` artefact and reports, for every lever the
# phase run is supposed to exercise, a fired/skipped count and a reason.  It
# reads **only** the explicit `LEVER <name> ...` events the tactics print at the
# point the lever actually fires.  It does not infer a lever from the older
# diagnostic markers (`TEKMERION_LIVE`, `AGGREGATE cache-hit`, `ORACLE fact
# ... why=carry-cert`, `HOIST ...`, `BORROW certificate ...`); those remain as
# human-readable detail but carry no gate authority.
#
# usage: lever_report.sh <phase.correct> [contract.json]
#
# With a contract, the explicit events are additionally checked against a sealed
# expected-lever contract (EPI.06, `src/episteme/lever.rs`) and a missing or
# unexpected mechanism fails the run.
#
# output (one line per lever, then a verdict):
#   LEVER <name> fired=<n> skipped=<n> reasons=<comma-list-or-none>
#   LEVER_REPORT_OK
#   LEVER_REPORT_FAIL <reasons>          (exit 1)
#
# Event grammar (one line; the token after LEVER names the lever):
#
#   LEVER liveness on=1 instructions=<n> first_store=<n>   -> fire
#   LEVER liveness on=0 reason=<reason>                    -> declared skip
#
#   LEVER supersede step=<n> dropped=<m> delta=<d>         -> one per dropping step
#   LEVER supersede fired=<k>                              -> cumulative summary
#     k>0 is a fire; k=0 with a summary present is a declared skip (`zero-drops`).
#
#   LEVER frame step=<n> components=<m>                    -> one per MAYCHANGE step
#
#   LEVER aggregate-cache result=hit [limbs=<n>]           -> fire
#   LEVER aggregate-cache result=stale|miss|none ...       -> declared skip
#   LEVER aggregate-cache result=replaced-by-residue ...   -> declared skip
#
#   LEVER carry-certificate result=checked                 -> fire
#   LEVER carry-certificate result=antecedent|aggregate-band|aggregate
#                                  |undetermined|replaced-by-residue ...
#                                                          -> declared skip
#
#   LEVER hoist result=checked [facts=<n>]                 -> fire
#   LEVER hoist result=skipped reason=<reason>             -> declared skip
#   LEVER hoist result=replaced-by-residue ...             -> declared skip
#
#   LEVER selector-fold result=checked                     -> fire
#   LEVER selector-fold result=not-used reason=<reason>    -> declared skip
#
#   LEVER borrow ... result=checked                        -> fire
#   LEVER borrow result=skipped reason=<reason>            -> declared skip
#
#   LEVER modular-projection ... result=checked            -> fire
#   LEVER modular-projection result=skipped reason=<reason>-> declared skip
#
# required levers (absent fails): `liveness`, `frame`, `aggregate cache`,
# `carry certificate`.  Optional levers are `supersede`, `hoist`,
# `selector fold`, `borrow`, `modular-projection`; when no event mentions them
# the report declares `not-used reason=no-event` instead of failing.
#
# Reasons are sanitised for the comma list: whitespace becomes `_`, commas
# become `;`.
set -u

F=${1:-}
CONTRACT=${2:-}
if [ -z "$F" ] || [ ! -f "$F" ]; then
  echo "usage: lever_report.sh <phase.correct> [contract.json]" >&2
  echo "LEVER_REPORT_FAIL no-input-file"
  exit 2
fi

FAILS=()
fail () { FAILS+=("$1"); }

san () {
  printf '%s' "$1" | tr ' \t,' '__;'
}

join_reasons () {
  local out="" r
  local -A seen=()
  for r in "$@"; do
    [ -n "$r" ] || continue
    [ -n "${seen[$r]:-}" ] && continue
    seen[$r]=1
    out="${out:+$out,}$r"
  done
  printf '%s' "${out:-none}"
}

c () { grep -cE -- "$1" "$F" 2>/dev/null || true; }
lines () { grep -E -- "$1" "$F" 2>/dev/null || true; }

emit () {
  local name=$1 fired=$2 skipped=$3
  shift 3
  local reasons r nr=0
  for r in "$@"; do [ -n "$r" ] && nr=$((nr + 1)); done
  reasons=$(join_reasons "$@")
  echo "LEVER $name fired=$fired skipped=$skipped reasons=$reasons"
  if [ "$skipped" -gt 0 ] && [ "$nr" -eq 0 ]; then
    fail "$name:empty-reason"
  fi
}

# The reason token after `reason=` on an event line (empty => `fallback`).
event_reason () {
  local r
  r=$(printf '%s' "$1" | sed -n 's/.*reason=//p')
  if [ -z "$r" ]; then printf '%s' "$2"; else san "$r"; fi
}

# The `result=` token on an event line.
event_result () {
  printf '%s' "$1" | sed -n 's/.*result=\([A-Za-z0-9_-]*\).*/\1/p'
}

# --- liveness --------------------------------------------------------------
n_on=$(c '^LEVER liveness on=1')
n_off=$(c '^LEVER liveness on=0')
if [ "$((n_on + n_off))" -eq 0 ]; then
  emit liveness 0 0 absent
  fail "liveness:absent"
else
  reasons=()
  while IFS= read -r line; do
    reasons+=("$(event_reason "$line" no-reason)")
  done < <(lines '^LEVER liveness on=0')
  emit liveness "$n_on" "$n_off" ${reasons[@]+"${reasons[@]}"}
fi

# --- supersede -------------------------------------------------------------
nstep_events=$(c '^LEVER supersede step=')
summary_fired=$(lines '^LEVER supersede fired=' \
                | sed -n 's/^LEVER supersede fired=\([0-9][0-9]*\).*/\1/p' \
                | sort -n | tail -1)
if [ -z "$summary_fired" ] && [ "$nstep_events" -eq 0 ]; then
  emit supersede 0 1 not-used no-event
elif [ "${summary_fired:-0}" -gt 0 ]; then
  emit supersede "$summary_fired" 0 none
elif [ "$nstep_events" -gt 0 ]; then
  emit supersede "$nstep_events" 0 none
else
  emit supersede 0 1 zero-drops
fi

# --- frame -----------------------------------------------------------------
nframe=$(lines '^LEVER frame step=' \
         | sed -n 's/^LEVER frame step=\([0-9][0-9]*\).*/\1/p' \
         | sort -nu | wc -l)
if [ "$nframe" -eq 0 ]; then
  emit frame 0 0 absent
  fail "frame:absent"
else
  emit frame "$nframe" 0 none
fi

# --- aggregate cache -------------------------------------------------------
ah=$(c '^LEVER aggregate-cache result=hit')
ast=$(c '^LEVER aggregate-cache result=stale')
am=$(c '^LEVER aggregate-cache result=miss')
an=$(c '^LEVER aggregate-cache result=none')
ar=$(c '^LEVER aggregate-cache result=replaced-by-residue')
# LXXI: a route whose mechanism is *not part of* the close declares it
# inapplicable.  That is a declared skip, not the silent absence the `absent`
# verdict exists to catch.
ai=$(c '^LEVER aggregate-cache result=inapplicable')
atot=$((ah + ast + am + an + ar + ai))
if [ "$atot" -eq 0 ]; then
  emit "aggregate cache" 0 0 absent
  fail "aggregate cache:absent"
else
  reasons=()
  [ "$ast" -gt 0 ] && reasons+=("cache-stale")
  [ "$am" -gt 0 ] && reasons+=("cache-miss")
  if [ "$an" -gt 0 ]; then
    while IFS= read -r line; do
      reasons+=("$(event_reason "$line" aggregate-none)")
    done < <(lines '^LEVER aggregate-cache result=none')
  fi
  [ "$ar" -gt 0 ] && reasons+=("replaced-by-residue")
  if [ "$ai" -gt 0 ]; then
    while IFS= read -r line; do
      reasons+=("$(event_reason "$line" aggregate-inapplicable)")
    done < <(lines '^LEVER aggregate-cache result=inapplicable')
  fi
  emit "aggregate cache" "$ah" "$((ast + am + an + ar + ai))" \
    ${reasons[@]+"${reasons[@]}"}
fi

# --- carry certificate -----------------------------------------------------
cchecked=$(c '^LEVER carry-certificate result=checked')
ctot=$(lines '^LEVER carry-certificate ' | wc -l)
if [ "$ctot" -eq 0 ]; then
  emit "carry certificate" 0 0 absent
  fail "carry certificate:absent"
else
  reasons=()
  while IFS= read -r line; do
    res=$(event_result "$line")
    case "$res" in
      checked) ;;
      undetermined)
        why=$(printf '%s' "$line" | sed -n 's/.*reason=//p')
        reasons+=("undetermined-${why:-unknown}") ;;
      "") reasons+=("unknown") ;;
      *) reasons+=("$res") ;;
    esac
  done < <(lines '^LEVER carry-certificate ')
  emit "carry certificate" "$cchecked" "$((ctot - cchecked))" \
    ${reasons[@]+"${reasons[@]}"}
fi

# --- hoist -----------------------------------------------------------------
hchecked=$(c '^LEVER hoist result=checked')
htot=$(lines '^LEVER hoist ' | wc -l)
if [ "$htot" -eq 0 ]; then
  emit hoist 0 1 not-used no-event
else
  reasons=()
  while IFS= read -r line; do
    res=$(event_result "$line")
    case "$res" in
      checked) ;;
      skipped) reasons+=("$(event_reason "$line" skipped)") ;;
      replaced-by-residue) reasons+=("replaced-by-residue") ;;
      "") reasons+=("unknown") ;;
      *) reasons+=("$res") ;;
    esac
  done < <(lines '^LEVER hoist ')
  emit hoist "$hchecked" "$((htot - hchecked))" \
    ${reasons[@]+"${reasons[@]}"}
fi

# --- selector fold (zero selector) -----------------------------------------
schecked=$(c '^LEVER selector-fold .*result=checked')
stot=$(lines '^LEVER selector-fold ' | wc -l)
if [ "$stot" -eq 0 ]; then
  emit "selector fold" 0 1 not-used no-event
else
  reasons=()
  while IFS= read -r line; do
    res=$(event_result "$line")
    case "$res" in
      checked) ;;
      not-used) reasons+=("$(event_reason "$line" not-used)") ;;
      "") reasons+=("unknown") ;;
      *) reasons+=("$res") ;;
    esac
  done < <(lines '^LEVER selector-fold ')
  emit "selector fold" "$schecked" "$((stot - schecked))" \
    ${reasons[@]+"${reasons[@]}"}
fi

# --- borrow certificate ----------------------------------------------------
bchecked=$(c '^LEVER borrow .*result=checked')
btot=$(lines '^LEVER borrow ' | wc -l)
if [ "$btot" -eq 0 ]; then
  emit borrow 0 1 not-used no-event
else
  reasons=()
  while IFS= read -r line; do
    res=$(event_result "$line")
    case "$res" in
      checked) ;;
      skipped) reasons+=("$(event_reason "$line" skipped)") ;;
      "") reasons+=("unknown") ;;
      *) reasons+=("$res") ;;
    esac
  done < <(lines '^LEVER borrow ')
  emit borrow "$bchecked" "$((btot - bchecked))" \
    ${reasons[@]+"${reasons[@]}"}
fi

# --- modular projection (direct-residue close) -----------------------------
mchecked=$(c '^LEVER modular-projection .*result=checked')
mtot=$(lines '^LEVER modular-projection ' | wc -l)
if [ "$mtot" -eq 0 ]; then
  emit "modular-projection" 0 1 not-used no-event
else
  reasons=()
  while IFS= read -r line; do
    res=$(event_result "$line")
    case "$res" in
      checked) ;;
      skipped) reasons+=("$(event_reason "$line" skipped)") ;;
      "") reasons+=("unknown") ;;
      *) reasons+=("$res") ;;
    esac
  done < <(lines '^LEVER modular-projection ')
  emit "modular-projection" "$mchecked" "$((mtot - mchecked))" \
    ${reasons[@]+"${reasons[@]}"}
fi

# --- sealed expected-lever contract (EPI.06) -------------------------------
if [ -n "$CONTRACT" ]; then
  LEVER_BIN=""
  for candidate in target/debug/lever_contract target/release/lever_contract; do
    if [ -x "$candidate" ]; then LEVER_BIN=$candidate; break; fi
  done
  if [ -z "$LEVER_BIN" ]; then
    echo "LEVER_CONTRACT_FAIL no-checker-binary (build it: cargo build --offline --bin lever_contract)" >&2
    fail "contract:no-checker-binary"
  elif ! "$LEVER_BIN" "$CONTRACT" "$F"; then
    fail "contract:rejected"
  fi
fi

# --- verdict ---------------------------------------------------------------
if [ "${#FAILS[@]}" -eq 0 ]; then
  echo "LEVER_REPORT_OK"
  exit 0
fi
echo "LEVER_REPORT_FAIL $(join_reasons "${FAILS[@]}")"
exit 1
