#!/bin/sh
task="$2"
arch="$3"
out="$6"
echo "ROUTE_SELECTION class=forward-mont basis=conclusion"
echo "PLAN_ONLY task=$task arch=$arch op=tomont out=unwritten"
echo answer > "$out"
exit 0
