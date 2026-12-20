#!/bin/sh
# Packages the binaries in target/release as a local release, the way
# .github/workflows/release.yml does, for the installer tests.
#   installer/test/package.sh <tag> <target> <release folder> [<toolchain archive>]
# Writes <release folder>/<tag>/<archive> and <release folder>/<tag>/SHA256SUMS.
# On Linux and macOS it adds a toolchain archive: the one given, such as
# grizzly-toolchain-23.1.5-x86_64-linux.tar.xz from installer/toolchain/trim.sh,
# or else a stand-in named grizzly-toolchain-0.0.1-<target>.tar.xz whose clang
# answers --version and builds with the system's cc. While FAKE_LIBC is set,
# it builds nothing and succeeds only once that file exists, for the C
# library tests.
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
mkdir -p "$STAGE/$NAME/share/grizzly/debug"
cp src/rt/debug/grizzly_gdb.py src/rt/debug/grizzly_lldb.py "$STAGE/$NAME/share/grizzly/debug/"
cp "target/release/grizzly$EXE" "target/release/grz$EXE" "$STAGE/$NAME/"
OUT_ABS="$(cd "$OUT" && pwd)"
if [ -n "$EXE" ]; then
    (cd "$STAGE" && 7z a -tzip "$OUT_ABS/$NAME.zip" "$NAME" >/dev/null)
else
    tar -C "$STAGE" -czf "$OUT_ABS/$NAME.tar.gz" "$NAME"
fi
case "$TARGET" in
    *windows) ;;
    *)
        if [ $# -ge 4 ]; then
            cp "$4" "$OUT_ABS/"
        else
            tc="grizzly-toolchain-0.0.1-$TARGET"
            mkdir -p "$STAGE/$tc/bin"
            # shellcheck disable=SC2016 # expanded when the stand-in runs
            printf '#!/bin/sh\nif [ "$1" = --version ]; then echo "clang version 0.0.1"; exit 0; fi\nif [ -n "${FAKE_LIBC:-}" ]; then [ -e "$FAKE_LIBC" ]; exit; fi\nexec cc "$@"\n' >"$STAGE/$tc/bin/clang"
            chmod 755 "$STAGE/$tc/bin/clang"
            echo 0.0.1 >"$STAGE/$tc/.grizzly-toolchain"
            tar -C "$STAGE" -cf - "$tc" | xz >"$OUT_ABS/$tc.tar.xz"
        fi
        ;;
esac
rm -rf "${STAGE:?}"
if command -v sha256sum >/dev/null 2>&1; then
    (cd "$OUT_ABS" && sha256sum grizzly-* >SHA256SUMS)
else
    (cd "$OUT_ABS" && shasum -a 256 grizzly-* >SHA256SUMS)
fi
echo "packaged $OUT_ABS"
