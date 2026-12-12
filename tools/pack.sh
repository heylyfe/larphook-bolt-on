#!/bin/sh
# Build the Bolt-On package and print its size and sha256.
#
#   sh tools/pack.sh            writes dist/larp.bolt-on-<version>.larpmod
#   sh tools/pack.sh <folder>   writes <folder>/larp.bolt-on-<version>.larpmod
#
# The version comes from mod.toml. The zip holds main.lua, mod.toml,
# config.toml, assets/models/ and assets/sounds/ at its root, which is the
# layout the loader installs. The zip is written with fixed timestamps and a
# sorted file list, so the same sources give the same bytes on every machine.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
out=${1:-"$root/dist"}
version=$(sed -n 's/^version[[:space:]]*=[[:space:]]*"\(.*\)"/\1/p' "$root/mod.toml" | head -n 1)

if [ -z "$version" ]; then
    echo "pack.sh: no version in mod.toml" >&2
    exit 1
fi

name="larp.bolt-on-$version.larpmod"
stage="$out/stage/bolt-on"

rm -rf "$out/stage"
mkdir -p "$stage/assets"
cp "$root/main.lua" "$root/mod.toml" "$root/config.toml" "$stage/"
cp -R "$root/assets/models" "$root/assets/sounds" "$stage/assets/"
find "$stage" -name '*.larpmod' -delete

python3 - "$stage" "$out/$name" <<'PY'
import os
import sys

stage, path = sys.argv[1], sys.argv[2]
files = []
for base, _, names in os.walk(stage):
    for name in names:
        files.append(os.path.relpath(os.path.join(base, name), stage))

with open(path, "wb") as raw:
    with __import__("zipfile").ZipFile(raw, "w", __import__("zipfile").ZIP_DEFLATED, 9) as archive:
        for relative in sorted(files):
            entry = __import__("zipfile").ZipInfo(relative.replace(os.sep, "/"), (2026, 1, 1, 0, 0, 0))
            entry.compress_type = __import__("zipfile").ZIP_DEFLATED
            entry.external_attr = 0o644 << 16
            with open(os.path.join(stage, relative), "rb") as handle:
                archive.writestr(entry, handle.read())
    print(f"{len(files)} files")
PY

rm -rf "$out/stage"

size=$(wc -c <"$out/$name" | tr -d ' ')
hash=$(sha256sum "$out/$name" | cut -d' ' -f1)
echo "$out/$name"
echo "  $size bytes"
echo "  sha256 $hash"
