#!/bin/sh
# Spike S7: the harness's start, with the secret Velocity made for itself at its first start.
set -eu
PAPER_VELOCITY_SECRET=$(cat /forwarding/secret)
export PAPER_VELOCITY_SECRET
exec sh /paper/start.sh
