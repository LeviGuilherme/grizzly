# Data Model: Packages

## Project file (`grizzly.toml`)

```toml
[package]
name = "probe"            # required, a module name
version = "0.1.0"         # required, X.Y.Z
description = "..."       # optional
license = "MIT-0"         # optional
repository = "https://..."# optional

[dependencies]
ansi = { path = "../ansi" }
crc = { git = "https://example.com/crc.git", version = "2.1" }

[mirror]
url = "https://mirror.example.com/"
```

Known but refused in this release (`E0306`, naming the release): `[build]`, `[options]`, `options` of a dependency, `unsafe`, `forbid`, `publish`.

## Lock (`grizzly.lock`)

```toml
# Written by grizzly. Do not edit.
version = 1

[lock.ansi]
source = "path:../ansi"
version = "0.1.0"
hash = "sha256:..."

[lock.crc]
source = "git:https://example.com/crc.git"
version = "2.3.1"
commit = "..."
hash = "sha256:..."
```

## Module interface summary (`build/cache/<module>.sum`)

| Field | Meaning |
| --- | --- |
| `format` | the summary's format version |
| `compiler` | the compiler version that wrote it |
| `profile` | development or release |
| `source` | SHA-256 of the module's file |
| `imports` | each imported module with its interface hash |
| `interface` | SHA-256 of the public interface text |
| `changes` | pools each public function changes (empty until stage 6) |
| `stores` | `fn` types the module stores (empty until stage 6) |

## Package (in memory)

`Package { name, version, root, src, kind: Program | Library, deps: name → Package }`, resolved by `deps` before `modules::load`.
