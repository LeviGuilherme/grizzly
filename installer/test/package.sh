#!/bin/sh
# Packages the binaries in target/release as a local release, the way
# .github/workflows/release.yml does, for the installer tests.
#   installer/test/package.sh <tag> <target> <release folder>
# Writes <release folder>/<tag>/<archive> and <release folder>/<tag>/SHA256SUMS.
set -eu
TAG="$1"
TARGET="$2"
OUT="$3/$TAG"
NAME="grizzly-$TAG-$TARGET"
EXE=""
case "$TARGET" in *windows) EXE=".exe" ;; esac

STAGE="$(mktemp -d)"
mkdir -p "$STAGE/$NAME" "$OUT"
cp README.md LICENSE LICENSE-RUNTIME NOTICE "$STAGE/$NAME/"
cp "target/release/grizzly$EXE" "target/release/grz$EXE" "$STAGE/$NAME/"
OUT_ABS="$(cd "$OUT" && pwd)"
if [ -n "$EXE" ]; then
    (cd "$STAGE" && 7z a -tzip "$OUT_ABS/$NAME.zip" "$NAME" >/dev/null)
else
    tar -C "$STAGE" -czf "$OUT_ABS/$NAME.tar.gz" "$NAME"
fi
rm -rf "${STAGE:?}"
if command -v sha256sum >/dev/null 2>&1; then
    (cd "$OUT_ABS" && sha256sum grizzly-* >SHA256SUMS)
else
    (cd "$OUT_ABS" && shasum -a 256 grizzly-* >SHA256SUMS)
fi
echo "packaged $OUT_ABS"
