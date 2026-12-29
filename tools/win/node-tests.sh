#!/bin/sh
set -eu

. "$(dirname "$0")/common.sh"

exec node --test tests/*.test.mjs
