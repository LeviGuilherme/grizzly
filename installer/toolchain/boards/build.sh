#!/bin/sh
# Builds the toolchain archive of one chip for one system (specs/037-boards):
#   installer/toolchain/boards/build.sh <chip> <target> <output folder>
# <chip> is esp32s3 or atmega328p, <target> x86_64-linux, aarch64-macos or
# x86_64-windows. Runs on Linux, with GNU tar, xz, zip, git, and a Clang and
# an llvm-ar that know the AVR; the one of the atmega328p for Windows also
# needs cmake and ninja.
#
# The archive has bin/clang and bin/ld.lld, the headers of Clang that need no
# C library, and lib/libbuiltins.a, the operations the chip has no instruction
# for. The one of the atmega328p has no bin on Linux and macOS, where the Clang
# of the installation knows the AVR. Neither the Clang installed on Windows nor
# the one LLVM publishes for it does, so that one is built here, from the
# sources of the same version, with nothing but the AVR. It takes most of an
# hour.
#
# BOARDS_DOWNLOADS=<folder> keeps what is downloaded, for the next run.
set -eu
chip="$1"
target="$2"
out="$3"
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck disable=SC1091 # plain assignments, read at run time
. "$here/../llvm.env"
# shellcheck disable=SC1091
. "$here/boards.env"
work="$(mktemp -d)"
trap 'rm -rf "${work:?}"' EXIT
downloads="${BOARDS_DOWNLOADS:-$work}"
mkdir -p "$downloads" "$out"
name="grizzly-toolchain-$chip-$BOARDS_VERSION-$target"
to="$work/$name"
mkdir -p "$to/lib"

# fetch <url> <sha256> <file>
fetch() {
    [ -f "$downloads/$3" ] || curl -fsSL --retry 3 -o "$downloads/$3" "$1"
    echo "$2  $downloads/$3" | sha256sum -c - >&2
}

# take <archive> <folder in it> <major version> <suffix of the programs>
take() {
    mkdir "$work/from"
    # Not every archive has every name: Windows has no links.
    tar -xJf "$downloads/$1" -C "$work/from" --strip-components=1 --wildcards \
        "$2/bin/clang$4" "$2/bin/clang-$3$4" "$2/bin/lld$4" "$2/bin/ld.lld$4" \
        "$2/bin/*.dll" "$2/lib/clang/$3/include/*std*.h" \
        "$2/lib/clang/$3/include/float.h" "$2/lib/clang/$3/include/limits.h" \
        "$2/lib/clang-runtimes/xtensa-esp-unknown-elf/esp32s3/lib/libclang_rt.builtins.a" \
        "$2/LICENSE.txt" "$2/THIRD-PARTY-LICENSES.txt" 2>/dev/null || true
    mkdir -p "$to/bin" "$to/lib/clang/$3"
    cp -L "$work/from/bin/clang$4" "$work/from/bin/ld.lld$4" "$to/bin/"
    for dll in libc++ libunwind libwinpthread-1; do
        if [ -f "$work/from/bin/$dll.dll" ]; then cp "$work/from/bin/$dll.dll" "$to/bin/"; fi
    done
    cp -R "$work/from/lib/clang/$3/include" "$to/lib/clang/$3/"
}

# The Clang and the linker of the AVR for Windows, built with the C++ compiler
# that makes programs for it.
avr_clang() {
    archive="llvm-mingw-$MINGW_TAG-ucrt-ubuntu-22.04-x86_64.tar.xz"
    fetch "https://github.com/mstorsjo/llvm-mingw/releases/download/$MINGW_TAG/$archive" \
        "$MINGW_SHA256_X86_64_LINUX" "$archive"
    mkdir "$work/mingw"
    tar -xJf "$downloads/$archive" -C "$work/mingw" --strip-components=1
    git -C "$work/llvm" sparse-checkout add llvm clang lld libc cmake third-party libunwind/include
    cxx="$work/mingw/bin/x86_64-w64-mingw32"
    cmake -G Ninja -S "$work/llvm/llvm" -B "$work/build" \
        -DCMAKE_BUILD_TYPE=MinSizeRel -DCMAKE_SYSTEM_NAME=Windows \
        -DCMAKE_C_COMPILER="$cxx-clang" -DCMAKE_CXX_COMPILER="$cxx-clang++" \
        -DCMAKE_RC_COMPILER="$cxx-windres" \
        -DCMAKE_FIND_ROOT_PATH="$work/mingw/x86_64-w64-mingw32" \
        -DCMAKE_FIND_ROOT_PATH_MODE_PROGRAM=NEVER \
        -DCMAKE_FIND_ROOT_PATH_MODE_LIBRARY=ONLY -DCMAKE_FIND_ROOT_PATH_MODE_INCLUDE=ONLY \
        -DCMAKE_EXE_LINKER_FLAGS="-static -s" \
        -DLLVM_HOST_TRIPLE=x86_64-w64-windows-gnu -DLLVM_DEFAULT_TARGET_TRIPLE=avr \
        -DLLVM_ENABLE_PROJECTS="clang;lld" -DLLVM_TARGETS_TO_BUILD=AVR \
        -DLLVM_ENABLE_ZLIB=OFF -DLLVM_ENABLE_ZSTD=OFF -DLLVM_ENABLE_LIBXML2=OFF \
        -DLLVM_ENABLE_ASSERTIONS=OFF -DLLVM_INCLUDE_TESTS=OFF -DLLVM_INCLUDE_BENCHMARKS=OFF \
        -DLLVM_INCLUDE_EXAMPLES=OFF -DLLVM_INCLUDE_DOCS=OFF -DCLANG_INCLUDE_TESTS=OFF \
        -DCLANG_ENABLE_STATIC_ANALYZER=OFF -DCLANG_PLUGIN_SUPPORT=OFF \
        -DLLVM_ENABLE_PLUGINS=OFF -DLLVM_BUILD_TOOLS=OFF > "$work/cmake.log" ||
        { tail -30 "$work/cmake.log" >&2; exit 1; }
    ninja -C "$work/build" clang lld clang-resource-headers > "$work/ninja.log" ||
        { tail -40 "$work/ninja.log" >&2; exit 1; }
    major="${LLVM_VERSION%%.*}"
    mkdir -p "$to/bin" "$to/lib/clang/$major/include"
    cp -L "$work/build/bin/clang.exe" "$to/bin/clang.exe"
    cp -L "$work/build/bin/lld.exe" "$to/bin/ld.lld.exe"
    for h in "$work/build/lib/clang/$major/include"/*std*.h \
        "$work/build/lib/clang/$major/include"/float.h "$work/build/lib/clang/$major/include"/limits.h; do
        cp "$h" "$to/lib/clang/$major/include/"
    done
    cp "$work/llvm/llvm/LICENSE.TXT" "$to/LICENSE-LLVM.TXT"
}

case "$target" in
    x86_64-linux)
        esp=x86_64-linux-gnu
        esp_sha="$ESP_CLANG_SHA256_X86_64_LINUX"
        exe=
        ;;
    aarch64-macos)
        esp=aarch64-apple-darwin
        esp_sha="$ESP_CLANG_SHA256_AARCH64_MACOS"
        exe=
        ;;
    x86_64-windows)
        esp=x86_64-w64-mingw32
        esp_sha="$ESP_CLANG_SHA256_X86_64_WINDOWS"
        exe=.exe
        ;;
    *)
        echo "build.sh: no toolchain for $target" >&2
        exit 1
        ;;
esac

case "$chip" in
    esp32s3)
        archive="clang-esp-$ESP_CLANG_VERSION-$esp.tar.xz"
        fetch "https://github.com/espressif/llvm-project/releases/download/esp-$ESP_CLANG_VERSION/$archive" \
            "$esp_sha" "$archive"
        take "$archive" esp-clang "$ESP_CLANG_MAJOR" "$exe"
        cp "$work/from/lib/clang-runtimes/xtensa-esp-unknown-elf/esp32s3/lib/libclang_rt.builtins.a" \
            "$to/lib/libbuiltins.a"
        cp "$work/from/LICENSE.txt" "$work/from/THIRD-PARTY-LICENSES.txt" "$to/"
        ;;
    atmega328p)
        git -c advice.detachedHead=false clone -q --depth 1 --filter=blob:none --sparse \
            -b "llvmorg-$LLVM_VERSION" https://github.com/llvm/llvm-project.git "$work/llvm"
        test "$(git -C "$work/llvm" rev-parse HEAD)" = "$LLVM_COMMIT"
        git -C "$work/llvm" sparse-checkout set compiler-rt/lib/builtins
        if [ -n "$exe" ]; then avr_clang; fi
        rt="$work/llvm/compiler-rt/lib/builtins"
        cp "$work/llvm/compiler-rt/LICENSE.TXT" "$to/LICENSE.TXT"
        mkdir "$work/o"
        # What a program of Grizzly reaches: shifts, products and divisions of
        # 64 bits, and floating point. `double` has 64 bits, as an `f64`.
        for f in ashldi3 ashrdi3 lshrdi3 muldi3 cmpdi2 ucmpdi2 udivmoddi4 \
            udivdi3 umoddi3 divdi3 moddi3 divmoddi4 \
            clzsi2 clzdi2 ctzsi2 ctzdi2 popcountsi2 popcountdi2 bswapsi2 bswapdi2 \
            addsf3 subsf3 mulsf3 divsf3 negsf2 comparesf2 \
            adddf3 subdf3 muldf3 divdf3 negdf2 comparedf2 \
            extendsfdf2 truncdfsf2 fp_mode \
            fixsfsi fixsfdi fixunssfsi fixunssfdi fixdfsi fixdfdi fixunsdfsi fixunsdfdi \
            floatsisf floatdisf floatunsisf floatundisf floatsidf floatdidf floatunsidf floatundidf \
            avr/mulqi3 avr/mulhi3 avr/divmodhi4 avr/udivmodhi4 avr/divmodqi4 avr/udivmodqi4 \
            avr_long; do
            case "$f" in
                avr/*) source="$rt/$f.S" ;;
                avr_long) source="$here/avr_long.S" ;;
                *) source="$rt/$f.c" ;;
            esac
            "${BOARDS_CLANG:-clang}" --target=avr -mmcu=atmega328p -mdouble=64 -Os -std=c11 \
                -ffreestanding -fno-builtin -ffunction-sections -I "$rt" \
                -c "$source" -o "$work/o/$(basename "$f").o"
        done
        "${BOARDS_AR:-llvm-ar}" rcsD "$to/lib/libbuiltins.a" "$work"/o/*.o
        ;;
    *)
        echo "build.sh: no chip $chip" >&2
        exit 1
        ;;
esac

printf '%s\n' "$BOARDS_VERSION" > "$to/.grizzly-toolchain"
# The `tar` of older Windows does not read xz.
if [ -n "$exe" ]; then
    (cd "$work" && zip -q -9 -r "$name.zip" "$name")
    mv "$work/$name.zip" "$out/"
    echo "$out/$name.zip"
else
    tar -C "$work" -cf - "$name" | xz -9 -T0 > "$out/$name.tar.xz"
    echo "$out/$name.tar.xz"
fi
