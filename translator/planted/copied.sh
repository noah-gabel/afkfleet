#!/bin/sh
# Runs a program in its own place, so that its exit code and its end stay its own, and copies what it writes on its
# first output into a file on the way:
#   sh copied.sh <file> <program> [args…]
set -eu
copy=$1
shift
mkfifo "$copy.pipe"
tee "$copy" <"$copy.pipe" &
exec "$@" >"$copy.pipe"
