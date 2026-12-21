#!/bin/sh
task="$1"
out="${2:-}"
case "$task" in
  *.OK_CORRECT) printf 'SYNTHETIC_ANSWER\n' > "$out"; exit 0 ;;
  *.REFUSE_CORRECT) echo "engine refused $task" >&2; exit 1 ;;
  *.CRASH_CORRECT) echo "engine crashed $task" >&2; exit 7 ;;
  *.NOOUT_CORRECT) exit 0 ;;
  *) echo "unknown task $task" >&2; exit 2 ;;
esac
