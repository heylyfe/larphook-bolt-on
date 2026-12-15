#!/bin/sh
# Build the Bolt-On package on Linux or macOS. This is a thin wrapper around
# tools/pack.js so every system builds the same package from one code path.
#
#   sh tools/pack.sh            writes dist/larp.bolt-on-<version>.larpmod
#   sh tools/pack.sh <folder>   writes <folder>/larp.bolt-on-<version>.larpmod
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
exec node "$root/tools/pack.js" "$@"
