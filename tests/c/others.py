"""The headers of ggml, OpenCL and HIP, and a calculation with ggml (SC-001
and SC-002 of specs/040-c-both-ways).

    python3 tests/c/others.py [--only headers | ggml]

Each archive is of one commit and held to its hash. The headers go through
`tests/headers.rs`: the C of a program that calls every one of their functions
has to agree with them. ggml is built, and a layer of a neural network gives
the same bits from Grizzly and from C. It needs cmake, a compiler of C++ and
Clang. No GPU is used: OpenCL and HIP are read and compiled, and not linked.
"""

import argparse
import hashlib
import os
import pathlib
import shutil
import subprocess
import sys
import tarfile
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
HERE = ROOT / "target" / "others"
WINDOWS = sys.platform == "win32"

ARCHIVES = {
    # v1.3.0
    "ggml": (
        "ggml-org/ggml",
        "cf5a18a2cc18801a3dd80981e710824bba92ca11",
        "015454ed7a396a57c225151775cf5a250ececcae27a39735fa1897eea2addc49",
    ),
    # v2026.12.21
    "opencl": (
        "KhronosGroup/OpenCL-Headers",
        "e82abf52e15b56c5877eb69b34c624c03f89b851",
        "2417ad6871ce645c9ee8f419a622d3aed187b2f028898ae7b116c0dc4b07d8fa",
    ),
    # rocm-7.2.4, whose headers are in two repositories
    "hip": (
        "ROCm/HIP",
        "bc9af25177f96c0fea93198b89cf4c3cf08f3ea3",
        "355b8a40634d24256dca1a5505430952db6899544764a36d9e23ccf3065396ab",
    ),
    "clr": (
        "ROCm/clr",
        "fe5035afc8713dfc6adedd3c00c4306c93a160f8",
        "568e46df18a7f6026cc8d581273c34a21e47e4836e6648cda61efa1944df7127",
    ),
}
# What the build of HIP writes, with the numbers of its file VERSION.
HIP_VERSION = """#define HIP_VERSION_MAJOR 7
#define HIP_VERSION_MINOR 2
#define HIP_VERSION_PATCH 53211
#define HIP_VERSION (HIP_VERSION_MAJOR * 10000000 + HIP_VERSION_MINOR * 100000 + HIP_VERSION_PATCH)
"""


def fetch(name):
    """The folder with the files of an archive."""
    folder = HERE / name
    if folder.is_dir():
        return folder
    repository, commit, sha256 = ARCHIVES[name]
    url = f"https://codeload.github.com/{repository}/tar.gz/{commit}"
    HERE.mkdir(parents=True, exist_ok=True)
    archive = HERE / f"{name}.tar.gz"
    with urllib.request.urlopen(url) as got:
        archive.write_bytes(got.read())
    found = hashlib.sha256(archive.read_bytes()).hexdigest()
    if found != sha256:
        sys.exit(f"{url} has the hash {found}, and not {sha256}")
    part = HERE / f"{name}.part"
    shutil.rmtree(part, ignore_errors=True)
    with tarfile.open(archive) as tar:
        tar.extractall(part, filter="data")
    next(part.iterdir()).rename(folder)
    part.rmdir()
    return folder


def run(*command, **more):
    print("$", *command, flush=True)
    return subprocess.run([str(c) for c in command], check=True, **more)


def headers():
    hip = HERE / "hip-include"
    shutil.rmtree(hip, ignore_errors=True)
    shutil.copytree(fetch("hip") / "include", hip)
    shutil.copytree(fetch("clr") / "hipamd" / "include", hip, dirs_exist_ok=True)
    (hip / "hip" / "hip_version.h").write_text(HIP_VERSION)
    for names, folder, flags in [
        ("ggml.h ggml-cpu.h ggml-backend.h gguf.h", fetch("ggml") / "include", ""),
        ("CL/cl.h CL/cl_ext.h", fetch("opencl"), "-DCL_TARGET_OPENCL_VERSION=300"),
        ("hip/hip_runtime_api.h", hip, "-D__HIP_PLATFORM_AMD__"),
    ]:
        env = dict(
            os.environ,
            GRIZZLY_HEADERS=names,
            GRIZZLY_HEADERS_FROM=str(folder),
            GRIZZLY_HEADERS_FLAGS=flags,
        )
        run("cargo", "test", "--test", "headers", "--", "--nocapture", cwd=ROOT, env=env)


def ggml():
    source, build = fetch("ggml"), HERE / "ggml-build"
    options = ["TESTS", "EXAMPLES", "NATIVE", "OPENMP", "BLAS", "METAL", "ACCELERATE"]
    names = {"TESTS": "GGML_BUILD_TESTS", "EXAMPLES": "GGML_BUILD_EXAMPLES"}
    off = [f"-D{names.get(o, 'GGML_' + o)}=OFF" for o in options]
    # Clang, and not the compiler of Visual Studio, whose C the program in C
    # is not written for. The library of C++ there may ask for a newer Clang
    # than the one of the machine, which has all that ggml needs.
    ninja = ["-G", "Ninja", "-DCMAKE_C_COMPILER=clang", "-DCMAKE_CXX_COMPILER=clang++",
             "-DCMAKE_CXX_FLAGS=-D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH"]
    libraries = HERE / "ggml-libraries"
    run(
        "cmake", "-S", source, "-B", build, *(ninja if WINDOWS else []), *off,
        "-DCMAKE_BUILD_TYPE=Release", "-DBUILD_SHARED_LIBS=ON",
        f"-DCMAKE_LIBRARY_OUTPUT_DIRECTORY={libraries}",
        f"-DCMAKE_ARCHIVE_OUTPUT_DIRECTORY={libraries}",
        f"-DCMAKE_RUNTIME_OUTPUT_DIRECTORY={libraries}",
        stdout=subprocess.DEVNULL,
    )
    made = subprocess.run(["cmake", "--build", build, "--parallel"], stdout=subprocess.PIPE, text=True)
    if made.returncode != 0:
        sys.exit("\n".join(made.stdout.splitlines()[-60:]))

    package = HERE / "layer"
    shutil.rmtree(package, ignore_errors=True)
    shutil.copytree(ROOT / "tests" / "c" / "ggml", package)
    shutil.copytree(source / "include", package / "include")
    where = {"win32": "PATH", "darwin": "DYLD_LIBRARY_PATH"}.get(sys.platform, "LD_LIBRARY_PATH")
    before = os.environ.get(where)
    env = dict(os.environ, GRIZZLY_CFLAGS=f"-L{libraries}")
    # A `.dll` goes to the folder of the programs, which ggml chooses.
    folders = [str(libraries), str(build / "bin")]
    env[where] = os.pathsep.join(folders + ([before] if before else []))

    program = package / ("same.exe" if WINDOWS else "same")
    run(
        "clang", "-std=c11", "-O2", package / "same.c", f"-I{package / 'include'}",
        f"-L{libraries}", "-lggml-cpu", "-lggml-base", "-o", program,
    )
    right = run(program, env=env, capture_output=True, text=True).stdout.split()
    if len(right) != 16:
        sys.exit(f"the program in C gave {right}")
    for how in [], ["--release"]:
        got = run(
            "cargo", "run", "--quiet", "--bin", "grizzly", "--", "run", *how, package,
            cwd=ROOT, env=env, stdout=subprocess.PIPE, text=True,
        ).stdout.split()
        if got != right:
            sys.exit(f"C gave {right}\nand Grizzly gave {got}")
    print(f"ggml: {len(right)} numbers, the same bits from C and from Grizzly")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--only", choices=["headers", "ggml"])
    only = parser.parse_args().only
    if only != "ggml":
        headers()
    if only != "headers":
        ggml()


if __name__ == "__main__":
    main()
