#!/bin/sh
task="$2"
arch="$3"
echo "ROUTE_SELECTION class=forward-mont basis=conclusion"
echo "PLAN_ONLY task=$task arch=$arch op=tomont out=unwritten"
exit 0
