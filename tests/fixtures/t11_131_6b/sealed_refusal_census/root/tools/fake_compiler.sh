#!/bin/sh
task="$1"
out="$5"
case "$task" in
  arm.close.CLOSE) echo "REFUSED at close: needs demo_close"; exit 1 ;;
  arm.emit.EMIT) echo "wrote answer.txt"; echo "answer body" > "$out"; exit 0 ;;
  x86.unknown.UNK) echo "cap.sh: group=1 rc=3 sampled_group_peak_rss_kb=0" >&2; echo "boom failure" >&2; exit 3 ;;
  x86.parse.PARSE) echo "statement did not parse" >&2; exit 1 ;;
  arm.registry.REG) echo "has no registered route for op"; exit 1 ;;
  arm.route.ROUTE) echo "ROUTE_REASON family=demo"; echo "REFUSED by branch selection mismatch"; exit 1 ;;
  x86.structure.STRUCT) echo "REFUSED: placeholder"; exit 1 ;;
  arm.cannot.CANNOT) echo "cannot derive family for object"; exit 1 ;;
  x86.emitroute.EMITR) echo "ROUTE_REASON kind=x"; echo "wrote out"; echo "ans" > "$out"; exit 0 ;;
  *) echo "unexpected task $task" >&2; exit 9 ;;
esac
