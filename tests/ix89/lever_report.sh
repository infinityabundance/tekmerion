#!/bin/bash
# XXXIV.1.3: make a silent lever failure impossible.
#
# Parses one phase-mode `.correct` artefact and reports, for every lever the
# phase run is supposed to exercise, a fired/skipped count and a reason.  A
# declared lever that skipped without a declared reason fails the report, as
# does a lever from the required set that left no trace at all.
#
# usage: lever_report.sh <phase.correct>
#
# output (one line per lever, then a verdict):
#   LEVER <name> fired=<n> skipped=<n> reasons=<comma-list-or-none>
#   LEVER_REPORT_OK
#   LEVER_REPORT_FAIL <reasons>          (exit 1)
#
# levers and their log markers, verified against a real phase artefact
# (`.bench/ix89/gen/arm_neg_p25519.phase.correct`):
#
#   liveness          `TEKMERION_LIVENESS instructions=...`       -> fire
#                     `TEKMERION_LIVENESS_UNAVAILABLE <reason>`   -> skip; the
#                     reason is the token after the marker and must be
#                     `empty-decode`, `non-straight-line` or an exception text.
#
#   supersede         `TEKMERION_LIVE step=N dropped=<n>`: n>0 is a fire.
#                     Zero total drops over the whole artefact is a skip and
#                     carries the phase tag plus the liveness line as reason.
#
#   frame             the one-shot MAYCHANGE rule raises on failure and prints
#                     no line on success, so "no failure" is a fire; the fire
#                     count is the number of distinct `TEKMERION_LIVE step=N`
#                     ids.  A `TEKMERION_MAYCHANGE_UPDATE_RULE:` string is a
#                     skip and its tail is the exception reason.
#
#   aggregate cache   `AGGREGATE cache-hit` is a fire; `cache-stale` and
#                     `cache-miss` are skips with that literal reason; a real
#                     build (`AGGREGATE limbs=...`) that has no cache marker at
#                     all counts as a fire.
#
#   carry certificate `ORACLE fact ... why=carry-cert` is a fire.  The
#                     aggregate, aggregate-band, antecedent, antecedent-hoist
#                     routes and `ORACLE undetermined ...` are skips with the
#                     route as reason.
#
#   hoist             `HOIST aggregates=... facts=...` is a fire; `HOIST skip`,
#                     `HOIST none` and `HOIST failed: <reason>` are skips.
#
#   selector fold     `BRIDGE_CANON_ZERO_SELECT_TAC` emits no log line today;
#                     with no marker it is reported `not-instrumented`, a
#                     declared skip, not a failure.
#
#   residue close     `TEKMERION_RESIDUE_CLOSE fired=1 ...` (XXXVII) is the
#                     direct-residue close, which removes the region the
#                     aggregate/certificate/hoist levers instrument.  When it
#                     fired, those three levers report `replaced-by-residue`
#                     instead of `absent` (and `absent` does not fail).
#
#   borrow            `BORROW certificate fired=1 ...` (XXXIX) is the
#                     two-sided borrow/flag certificate.  Absent on a shape that
#                     does not take the early-borrow split; reported as a
#                     declared skip, not a failure.
#
# absent levers: `liveness`, `frame`, `aggregate cache` and `carry certificate`
# are required and fail when entirely absent; `supersede`, `hoist`,
# `selector fold` and `borrow` do not.
#
# Reasons are sanitised for the comma list: whitespace becomes `_`, commas
# become `;`.
set -u

F=${1:-}
if [ -z "$F" ] || [ ! -f "$F" ]; then
  echo "usage: lever_report.sh <phase.correct>" >&2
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

PHASE_TAG=$(san "$(basename "$F")")

# XXXVII: the direct-residue close replaces the whole reference/aggregate/
# certificate/hoist region.  When it fired it prints `TEKMERION_RESIDUE_CLOSE
# fired=1 ...`; the three levers that lived in that region then declare
# `replaced-by-residue` instead of `absent`.  Without the marker (the old route)
# every line below is byte-identical to the pre-XXXVII report.
residue=$(c '^TEKMERION_RESIDUE_CLOSE fired=1')

# --- liveness --------------------------------------------------------------
nlive=$(c '^TEKMERION_LIVENESS instructions=')
nunavail=$(c '^TEKMERION_LIVENESS_UNAVAILABLE')
LINE_LIVENESS=$(grep -m1 -E '^TEKMERION_LIVENESS instructions=' "$F" 2>/dev/null || true)
LINE_LIVENESS_UNAV=$(grep -m1 -E '^TEKMERION_LIVENESS_UNAVAILABLE' "$F" 2>/dev/null || true)
if [ "$nlive" -eq 0 ] && [ "$nunavail" -eq 0 ]; then
  emit liveness 0 0 absent
  fail "liveness:absent"
else
  reasons=()
  while IFS= read -r line; do
    r=${line#TEKMERION_LIVENESS_UNAVAILABLE}
    r=$(printf '%s' "$r" | sed 's/^[[:space:]]*//; s/[[:space:]]*$//')
    if [ -z "$r" ]; then
      fail "liveness:empty-reason"
      reasons+=("EMPTY-REASON")
    else
      reasons+=("$(san "$r")")
    fi
  done < <(grep -E '^TEKMERION_LIVENESS_UNAVAILABLE' "$F" 2>/dev/null)
  emit liveness "$nlive" "$nunavail" ${reasons[@]+"${reasons[@]}"}
fi

# --- supersede -------------------------------------------------------------
nsteps=$(grep -oE '^TEKMERION_LIVE step=[0-9]+' "$F" 2>/dev/null \
          | sed 's/.*=//' | sort -nu | wc -l)
nlive_lines=$(c '^TEKMERION_LIVE step=')
ndrop_steps=$(grep -oE '^TEKMERION_LIVE step=[0-9]+ dropped=[1-9][0-9]*' "$F" 2>/dev/null \
               | sort -u | wc -l)
ndrop_total=$(grep -oE '^TEKMERION_LIVE step=[0-9]+ dropped=[0-9]+' "$F" 2>/dev/null \
               | sed 's/.*dropped=//' | awk '{s+=$1} END{print s+0}')
if [ "$nlive_lines" -eq 0 ]; then
  emit supersede 0 0 absent
elif [ "${ndrop_total:-0}" -gt 0 ]; then
  emit supersede "$ndrop_steps" 0 none
else
  liv_detail=$(san "${LINE_LIVENESS:-$LINE_LIVENESS_UNAV}")
  [ -n "$liv_detail" ] || liv_detail=no-liveness-line
  emit supersede 0 1 "zero-drops" "phase=$PHASE_TAG" "liveness=$liv_detail"
fi

# --- frame (one-shot MAYCHANGE rule) ---------------------------------------
nframe_fail=$(c 'TEKMERION_MAYCHANGE_UPDATE_RULE:')
if [ "$nframe_fail" -eq 0 ]; then
  if [ "$nsteps" -gt 0 ]; then
    emit frame "$nsteps" 0 none
  else
    emit frame 0 0 absent
    fail "frame:absent"
  fi
else
  reasons=()
  while IFS= read -r line; do
    r=$(printf '%s\n' "$line" \
         | sed -n 's/.*TEKMERION_MAYCHANGE_UPDATE_RULE:[[:space:]]*//p')
    if [ -z "$r" ]; then
      fail "frame:empty-reason"
      reasons+=("EMPTY-REASON")
    else
      reasons+=("$(san "$r")")
    fi
  done < <(grep -E 'TEKMERION_MAYCHANGE_UPDATE_RULE:' "$F" 2>/dev/null)
  fired=$((nsteps - nframe_fail)); [ "$fired" -ge 0 ] || fired=0
  emit frame "$fired" "$nframe_fail" ${reasons[@]+"${reasons[@]}"}
fi

# --- aggregate cache -------------------------------------------------------
hit=$(c '^AGGREGATE cache-hit')
stale=$(c '^AGGREGATE cache-stale')
miss=$(c '^AGGREGATE cache-miss')
builds=$(c '^AGGREGATE limbs=')
ctotal=$((hit + stale + miss))
reasons=()
[ "$stale" -gt 0 ] && reasons+=("cache-stale")
[ "$miss" -gt 0 ] && reasons+=("cache-miss")
if [ "$ctotal" -gt 0 ]; then
  emit "aggregate cache" "$hit" "$((stale + miss))" ${reasons[@]+"${reasons[@]}"}
elif [ "$builds" -gt 0 ]; then
  emit "aggregate cache" "$builds" 0 none
elif [ "$residue" -gt 0 ]; then
  emit "aggregate cache" 0 0 replaced-by-residue
else
  emit "aggregate cache" 0 0 absent
  fail "aggregate cache:absent"
fi

# --- carry certificate -----------------------------------------------------
cert=$(c '^ORACLE fact .* why=carry-cert$')
band=$(c '^ORACLE fact .* why=aggregate-band$')
agg=$(c '^ORACLE fact .* why=aggregate$')
ante=$(c '^ORACLE fact .* why=antecedent$')
anteh=$(c '^ORACLE fact .* why=antecedent-hoist$')
undet=$(c '^ORACLE undetermined')
reasons=()
[ "$band" -gt 0 ] && reasons+=("aggregate-band")
[ "$agg" -gt 0 ] && reasons+=("aggregate")
[ "$ante" -gt 0 ] && reasons+=("antecedent")
[ "$anteh" -gt 0 ] && reasons+=("antecedent-hoist")
if [ "$undet" -gt 0 ]; then
  while IFS= read -r why; do
    reasons+=("undetermined-${why:-unknown}")
  done < <(grep -E '^ORACLE undetermined' "$F" 2>/dev/null \
            | sed -n 's/.*why=\([A-Za-z0-9_-]*\).*/\1/p' | sort -u)
  # an undetermined line with no `why=' token still needs a reason
  nwhy=$(grep -E '^ORACLE undetermined' "$F" 2>/dev/null | grep -c 'why=' || true)
  [ "$nwhy" -lt "$undet" ] && reasons+=("undetermined-unknown")
fi
cskip=$((band + agg + ante + anteh + undet))
if [ "$((cert + cskip))" -eq 0 ]; then
  if [ "$residue" -gt 0 ]; then
    emit "carry certificate" 0 0 replaced-by-residue
  else
    emit "carry certificate" 0 0 absent
    fail "carry certificate:absent"
  fi
else
  emit "carry certificate" "$cert" "$cskip" ${reasons[@]+"${reasons[@]}"}
fi

# --- hoist -----------------------------------------------------------------
hfire=$(c '^HOIST aggregates=[0-9]+')
hskip=$(c '^HOIST skip')
hnone=$(c '^HOIST none')
hfail=$(c '^HOIST failed:')
if [ "$((hfire + hskip + hnone + hfail))" -eq 0 ]; then
  if [ "$residue" -gt 0 ]; then
    emit hoist 0 0 replaced-by-residue
  else
    emit hoist 0 0 absent
  fi
else
  reasons=()
  if [ "$hskip" -gt 0 ]; then
    while IFS= read -r line; do
      car=$(printf '%s\n' "$line" | sed -n 's/.*carriers=\([0-9][0-9]*\).*/\1/p')
      if [ -n "$car" ]; then reasons+=("skip-carriers=$car"); else reasons+=("skip"); fi
    done < <(grep -E '^HOIST skip' "$F" 2>/dev/null)
  fi
  [ "$hnone" -gt 0 ] && reasons+=("no-facts")
  if [ "$hfail" -gt 0 ]; then
    while IFS= read -r line; do
      r=$(printf '%s\n' "$line" | sed -n 's/^HOIST failed:[[:space:]]*//p')
      if [ -z "$r" ]; then
        fail "hoist:empty-reason"
        reasons+=("EMPTY-REASON")
      else
        reasons+=("$(san "$r")")
      fi
    done < <(grep -E '^HOIST failed:' "$F" 2>/dev/null)
  fi
  emit hoist "$hfire" "$((hskip + hnone + hfail))" ${reasons[@]+"${reasons[@]}"}
fi

# --- selector fold (zero selector) -----------------------------------------
sel=$(c '^BRIDGE_CANON_ZERO_SELECT_TAC')
if [ "$sel" -eq 0 ]; then
  emit "selector fold" 0 1 not-instrumented
else
  emit "selector fold" "$sel" 0 none
fi

# --- borrow certificate (XXXIX) --------------------------------------------
# The two-sided certificate prints exactly once when it closes the early
# subtract chain.  A task without that shape declares the skip; it is not a
# required lever.
borrow=$(c '^BORROW certificate fired=1')
if [ "$borrow" -eq 0 ]; then
  emit borrow 0 1 not-used
else
  emit borrow "$borrow" 0 none
fi

# --- verdict ---------------------------------------------------------------
if [ "${#FAILS[@]}" -eq 0 ]; then
  echo "LEVER_REPORT_OK"
  exit 0
fi
echo "LEVER_REPORT_FAIL $(join_reasons "${FAILS[@]}")"
exit 1
