#!/usr/bin/env bash
# Copies the runtime and the C API of one Infinite Props release into
# vendor/infinite-props, where build.rs compiles them.
#
#   scripts/vendor.sh [--check] [SOURCE]
#
# SOURCE is a local infinite-props checkout or a git URL (by default the public
# repository). Files are read from the release tag with `git archive`, never from
# a working tree. --check rebuilds the copy in a temporary folder and fails when
# it differs from the committed one.
set -euo pipefail

TAG=v2.1.1
REPO_URL=https://github.com/jCzachor6/infinite-props.git
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$ROOT/infinite_props/vendor/infinite-props"

check=0
if [[ "${1:-}" == "--check" ]]; then
    check=1
    shift
fi
source="${1:-$REPO_URL}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

if [[ -d "$source" ]]; then
    repo="$source"
else
    git -c advice.detachedHead=false clone --quiet --depth 1 --branch "$TAG" "$source" "$work/repo"
    repo="$work/repo"
fi
commit="$(git -C "$repo" rev-parse "$TAG^{commit}")"

mkdir -p "$work/tree"
git -C "$repo" archive "$TAG" runtime backends/capi cmake/RuntimeSources.cmake cmake/CApiSources.cmake \
    cmake/CAbi.cmake CMakeLists.txt licenses/MPL-2.0.txt | tar -x -C "$work/tree"
tree="$work/tree"

# The C++ sources the release builds must be exactly the .cpp files copied.
listed="$(sed -n '/set(IPROP_RUNTIME_SOURCES/,/)/p' "$tree/cmake/RuntimeSources.cmake" |
    grep -oE '[a-z0-9_/]+\.cpp' | sort)"
found="$(cd "$tree/runtime" && find . -name '*.cpp' | sed 's|^\./||' | sort)"
if [[ "$listed" != "$found" ]]; then
    echo "runtime/*.cpp differs from cmake/RuntimeSources.cmake" >&2
    exit 1
fi
capi="$(grep -A3 'foreach(source' "$tree/cmake/CApiSources.cmake" | grep -oE '[a-z0-9_]+\.cpp' | sort)"

out="$work/out"
mkdir -p "$out/runtime" "$out/backends/capi"
(cd "$tree/runtime" && find . \( -name '*.cpp' -o -name '*.hpp' \) -print0 | xargs -0 tar -cf - | tar -x -C "$out/runtime")
for file in $capi; do
    cp "$tree/backends/capi/$file" "$out/backends/capi/"
done
cp "$tree"/backends/capi/*.hpp "$tree/backends/capi/iprop.h" "$out/backends/capi/"
cp "$tree/licenses/MPL-2.0.txt" "$out/LICENSE-MPL-2.0.txt"

# BuildVersion.hpp, configured as CMake would.
version="$(grep -A1 '^project(iprop' "$tree/CMakeLists.txt" | grep -oE 'VERSION [0-9]+\.[0-9]+\.[0-9]+' | cut -d' ' -f2)"
IFS=. read -r major minor patch <<<"$version"
abi_major="$(grep -oE 'IPROP_C_ABI_VERSION_MAJOR [0-9]+' "$tree/cmake/CAbi.cmake" | cut -d' ' -f2)"
abi_minor="$(grep -oE 'IPROP_C_ABI_VERSION_MINOR [0-9]+' "$tree/cmake/CAbi.cmake" | cut -d' ' -f2)"
sed -e "s/@PROJECT_VERSION_MAJOR@/$major/" -e "s/@PROJECT_VERSION_MINOR@/$minor/" \
    -e "s/@PROJECT_VERSION_PATCH@/$patch/" -e "s/@IPROP_C_ABI_VERSION_MAJOR@/$abi_major/" \
    -e "s/@IPROP_C_ABI_VERSION_MINOR@/$abi_minor/" \
    "$tree/backends/capi/BuildVersion.hpp.in" >"$out/backends/capi/BuildVersion.hpp"
if grep -q '@' "$out/backends/capi/BuildVersion.hpp"; then
    echo "BuildVersion.hpp.in has a placeholder this script does not know" >&2
    exit 1
fi

cat >"$out/SOURCE" <<EOF
Infinite Props $version runtime and C API (MPL-2.0), unmodified.
Repository: https://github.com/jCzachor6/infinite-props
Tag: $TAG
Commit: $commit
Copied by scripts/vendor.sh: runtime/ (*.cpp, *.hpp), backends/capi/ (the C API
sources, headers and iprop.h). BuildVersion.hpp is configured from
BuildVersion.hpp.in with product $version and C ABI $abi_major.$abi_minor.
EOF

if [[ $check == 1 ]]; then
    if diff -r "$out" "$DEST"; then
        echo "vendor/infinite-props matches $TAG ($commit)"
    else
        echo "vendor/infinite-props differs from $TAG" >&2
        exit 1
    fi
else
    rm -rf "$DEST"
    mkdir -p "$(dirname "$DEST")"
    cp -R "$out" "$DEST"
    echo "vendored Infinite Props $version ($TAG, $commit) into vendor/infinite-props"
fi
