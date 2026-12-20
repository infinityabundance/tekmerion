#!/bin/sh
if [ "$1" != "--freeze-check" ]; then echo "bad args" >&2; exit 2; fi
if grep -q FAIL "$2" 2>/dev/null; then echo "GATE FAIL $2"; exit 7; fi
if [ ! -f "$2" ]; then echo "MISSING $2"; exit 3; fi
echo "GATE PASS $2"
exit 0
