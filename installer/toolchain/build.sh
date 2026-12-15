#!/bin/sh
# Builds the toolchain archive of one target: downloads the LLVM release
# pinned in llvm.env and its licence, checks both against their SHA-256 and
# trims the release with trim.sh (specs/012-bundled-clang, R1 to R3).
#   installer/toolchain/build.sh <target> <output folder>
# <target> is x86_64-linux or aarch64-macos. Runs on Linux (GNU tar, xz).
set -eu
target="$1"
out="$2"
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck disable=SC1091 # plain assignments, read at run time
. "$here/llvm.env"
case "$target" in
    x86_64-linux)
        llvm=Linux-X64
        sha="$LLVM_SHA256_X86_64_LINUX"
        ;;
    aarch64-macos)
        llvm=macOS-ARM64
        sha="$LLVM_SHA256_AARCH64_MACOS"
        ;;
    *)
        echo "build.sh: no toolchain for $target" >&2
        exit 1
        ;;
esac
work="$(mktemp -d)"
trap 'rm -rf "${work:?}"' EXIT
base="https://github.com/llvm/llvm-project/releases/download/llvmorg-$LLVM_VERSION"
curl -fsSL --retry 3 -o "$work/llvm.tar.xz" "$base/LLVM-$LLVM_VERSION-$llvm.tar.xz"
curl -fsSL --retry 3 -o "$work/LICENSE.TXT" \
    "https://raw.githubusercontent.com/llvm/llvm-project/llvmorg-$LLVM_VERSION/llvm/LICENSE.TXT"
echo "$sha  $work/llvm.tar.xz" | sha256sum -c -
echo "$LLVM_LICENSE_SHA256  $work/LICENSE.TXT" | sha256sum -c -
"$here/trim.sh" "$work/llvm.tar.xz" "$LLVM_VERSION" "$target" "$work/LICENSE.TXT" "$out"
