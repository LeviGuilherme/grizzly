#!/bin/sh
# Trims an official LLVM release archive into Grizzly's toolchain archive
# (specs/012-bundled-clang, R2): only what building a program needs, listed in
# keep.txt next to this script, plus LLVM's licence and a marker file.
#
#   trim.sh <llvm-archive.tar.xz> <llvm-version> <target> <licence-file> <out-dir>
#
# Writes <out-dir>/grizzly-toolchain-<llvm-version>-<target>.tar.xz.
set -eu

archive=$1
version=$2
target=$3
licence=$4
out=$5
major=${version%%.*}
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

top=$(tar -tJf "$archive" | head -n 1 | cut -d/ -f1)
patterns=$(grep -v '^#' "$here/keep.txt" | grep -v '^$' | sed "s/<major>/$major/g; s|^|$top/|")
set -f
# shellcheck disable=SC2086 # the patterns are globs for tar, one per word
tar -xJf "$archive" -C "$work" --wildcards $patterns 2>/dev/null || true
set +f

name="grizzly-toolchain-$version-$target"
mv "$work/$top" "$work/$name"
test -x "$work/$name/bin/clang" || { echo "trim.sh: no bin/clang in $archive" >&2; exit 1; }
cp "$licence" "$work/$name/LICENSE.TXT"
case $target in
    *-linux)
        # Clang reads clang.cfg next to itself: link with the bundled lld,
        # compiler-rt and libunwind, so the system needs no linker and no
        # GCC of its own, only the C library's development files.
        printf '%s\n' -fuse-ld=lld --rtlib=compiler-rt --unwindlib=libunwind \
            > "$work/$name/bin/clang.cfg"
        ;;
esac
printf '%s\n' "$version" > "$work/$name/.grizzly-toolchain"
mkdir -p "$out"
tar -C "$work" -cf - "$name" | xz -9 -T0 > "$out/$name.tar.xz"
echo "$out/$name.tar.xz"
