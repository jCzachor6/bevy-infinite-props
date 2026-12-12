#!/usr/bin/env bash
# Rebuilds tests/fixtures with the official tools of the vendored release: the
# shared host-binding fixtures of Infinite Props (backends/test/prepare-bindings.py),
# rendered by the release's own ipc and ipgen, which every binding is checked
# against. Also compiles the example props in assets/props from the release's
# open examples (examples/language, CC-BY-4.0).
#
#   scripts/fixtures.sh [SOURCE]
#
# SOURCE is a local infinite-props checkout or a git URL, read at the release tag.
# The SDK is downloaded from the GitHub release and checked against its
# SHA256SUMS. Needs curl, python3 and a macOS or Linux machine.
set -euo pipefail

TAG=v2.0.0
VERSION=${TAG#v}
REPO_URL=https://github.com/jCzachor6/infinite-props.git
RELEASE=https://github.com/jCzachor6/infinite-props/releases/download/$TAG
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$ROOT/infinite_props/tests/fixtures"
source="${1:-$REPO_URL}"

case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) platform=macos-arm64 ;;
    Darwin-x86_64) platform=macos-x86_64 ;;
    Linux-x86_64) platform=linux-x86_64 ;;
    *) echo "no Infinite Props SDK for $(uname -s) $(uname -m)" >&2; exit 1 ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

archive="iprop-$VERSION-$platform.tar.gz"
curl -fsSL -o "$work/$archive" "$RELEASE/$archive"
curl -fsSL -o "$work/SHA256SUMS" "$RELEASE/iprop-$VERSION-SHA256SUMS.txt"
expected="$(awk -v name="$archive" '$2 == name || $2 == "*" name {print $1}' "$work/SHA256SUMS")"
actual="$(shasum -a 256 "$work/$archive" | cut -d' ' -f1)"
if [[ -z "$expected" || "$expected" != "$actual" ]]; then
    echo "$archive does not match the release's SHA256SUMS" >&2
    exit 1
fi
mkdir -p "$work/sdk"
tar -xzf "$work/$archive" -C "$work/sdk"
tools="$(dirname "$(find "$work/sdk" -type f -name ipc | head -n 1)")"
[[ -x "$tools/ipc" && -x "$tools/ipgen" ]] || { echo "the SDK has no ipc and ipgen" >&2; exit 1; }

if [[ -d "$source" ]]; then
    repo="$source"
else
    git -c advice.detachedHead=false clone --quiet --depth 1 --branch "$TAG" "$source" "$work/repo"
    repo="$work/repo"
fi
mkdir -p "$work/tree"
git -C "$repo" archive "$TAG" backends/test backends/capi/test tests/fixtures examples/language |
    tar -x -C "$work/tree"

out="$work/out"
python3 "$work/tree/backends/test/prepare-bindings.py" "$tools" "$out" >/dev/null

rm -rf "$DEST"
mkdir -p "$DEST"
for file in bindings.iprop bindings.rgba bindings.json binding-normal.iprop binding-normal.rgba \
    binding-normal.normal.rgba bindings-derived.normal.rgba bindings-derived-custom.normal.rgba \
    binding-trap.iprop binding-unicode.iprop execution-slow.iprop backend-raw-values.iprop \
    backend-empty-values.iprop backend-normalized-names.iprop part-bindings.json; do
    cp "$out/$file" "$DEST/"
done
cp "$out/binding-maps.iprop" "$out/binding-maps.rgba" "$out"/binding-maps.*.rgba "$DEST/"
for directory in "$out"/part-binding-*; do
    name="$(basename "$directory")"
    mkdir -p "$DEST/$name"
    cp "$directory/root.iprop" "$directory/expected.json" "$DEST/$name/"
done
cat >"$DEST/SOURCE" <<EOF
Made by scripts/fixtures.sh from Infinite Props $TAG: backends/test/prepare-bindings.py
of the tag, run with ipc and ipgen of $archive
(sha256 $actual).
EOF

PROPS="$ROOT/assets/props"
examples="$work/tree/examples/language"
rm -rf "$PROPS"
mkdir -p "$PROPS/parts" "$PROPS/materials"
for name in material-tree relief relief-parts stone-wall gap-bevel; do
    cp "$examples/$name.ips" "$PROPS/"
    "$tools/ipc" "$examples/$name.ips" -o "$PROPS/$name.iprop" >/dev/null
done
cp "$examples/parts/relief-wing.ips" "$PROPS/parts/"
cp "$examples/materials/forest.ips" "$PROPS/materials/"
cat >"$PROPS/README.md" <<EOF
# Example props

The \`.ips\` files here are unmodified copies of open examples from
[Infinite Props](https://github.com/jCzachor6/infinite-props) $TAG (\`examples/language/\`),
© jakubczachor, licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
The \`.iprop\` files are compiled from them with \`ipc\` of $archive.
\`scripts/fixtures.sh\` makes them; they are not part of the published crate.
EOF
echo "fixtures and example props from $archive"
