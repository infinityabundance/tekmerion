#!/bin/sh
cap="$1"; shift
[ "$1" = "--" ] && shift
exec "$@"
