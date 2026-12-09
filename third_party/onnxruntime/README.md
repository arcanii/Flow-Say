# ONNX Runtime

Flow-Say runs Kokoro's model through ONNX Runtime (MIT, Microsoft), with the
`ort` crate's `load-dynamic`: the program loads the library as it runs,
from the download's `lib/` by its full path, never by its name (Windows 11
has an older `onnxruntime.dll` of its own in System32). The library is
Microsoft's own release, not one built here, at the version the `ort` in
`Cargo.lock` is made for.

- `ort` **2.0.0-rc.15** (2026-10-19), made for ONNX Runtime **1.31.0**
  (its README's badge and its `ort-sys` downloads). Chosen on 2026-11-16 as
  the newest `ort` at least two weeks old; built without its default
  features (no download of its own, no `api-31`), so it asks only for
  ONNX Runtime's API 17.
- ONNX Runtime **v1.31.0** (2026-10-09), from
  <https://github.com/microsoft/onnxruntime/releases/tag/v1.31.0>. v1.31.1
  (2026-10-26) and v1.32.0 (2026-11-13) were out; 1.31.0 is the one `ort`
  is made for.

| System | Asset | Bytes | SHA-256 |
| --- | --- | --- | --- |
| `macos-aarch64` | `onnxruntime-osx-arm64-1.31.0.tgz` | 36,549,009 | `1031b36dd3bdaa8d976a6130d9cf2a05e9be320b93ae804f8427b91dc3432afc` |
| `linux-x86_64` | `onnxruntime-linux-x64-1.31.0.tgz` | 11,408,003 | `cc5c72baf5ae5c8238a6841f0897227be2d02826b9cf98eaf02fdefaeeb03a57` |
| `windows-x86_64` | `onnxruntime-win-x64-1.31.0.zip` | 82,887,349 | `3958d8a44984160692c1b4ffd0de3cb48f8c39f9d34bb31e433db06e30b82195` |

The Mac's was downloaded on 2026-11-16 and matched GitHub's digest for the
asset, and Linux's and Windows' on 2026-11-17 matched their own (on
Ubuntu 26.04 and on the PC).

On 2026-11-18 Microsoft made its ONNX Runtime repository private, with
its releases, while it looked into malicious content in its GitHub
organization (its agent-framework package on PyPI had been hijacked
through an administrator's account). Nothing says ONNX Runtime's own
releases were touched, and all three files here were fetched before.
Windows' `onnxruntime.dll` (file version 1.31.0.20261008) is signed by
Microsoft Corporation, chained to Microsoft Root Certificate Authority
2011: on 2026-11-19 every copy on the PC, the user's installed
flow-say 0.1.1 among them, had that valid signature and the same
SHA-256 (`0c42dc4e…51cf4c`). `scripts/app-release.ps1` now refuses a DLL
without it (`scripts/microsoft-signed.ps1`). While the repository is
private, the URLs above answer 404, so a build fetches nothing: it needs
the file already in `target/onnxruntime/` (the PC has Windows' zip).

Linux's library needs glibc 2.28 and
libstdc++ (GLIBCXX 3.4.22, CXXABI 1.3.11) at most, which every system of
glibc 2.31 has.

On Windows, `onnxruntime.dll` needs the Visual C++ runtime (`dumpbin
/dependents`: `MSVCP140.dll`, `MSVCP140_1.dll`, `VCRUNTIME140.dll`,
`VCRUNTIME140_1.dll`), and nothing in it imports the zip's
`onnxruntime_providers_shared.dll`, which only other execution providers
than the CPU's load, so that's left out. Windows 11's own `onnxruntime.dll`
in System32 is 1.17; the program loads the download's by its full path, as
the modules of a `say` speaking showed.

## The Visual C++ runtime (Windows)

The download carries the four DLLs the library imports in `lib\` beside
it, since a PC without Microsoft's Visual C++ Redistributable has none,
and `say` has Windows look there before loading the library
(`model::look_beside`, `SetDllDirectoryW`). They're Microsoft's files from
Visual Studio's own redistributable folder
(`VC\Redist\MSVC\<v>\x64\Microsoft.VC145.CRT`), signed by Microsoft,
redistributable under the Visual Studio license terms as Distributable
Code; `scripts/app-release.ps1` pins them (`$vcVersion`, `$vcRuntime`):

| File | Bytes | SHA-256 |
| --- | --- | --- |
| `msvcp140.dll` | 652,136 | `59d325227321d52b9a523ea401ce6787a5d59f78229a0ff3a6f124e5d3445685` |
| `msvcp140_1.dll` | 35,696 | `1c6522f4d005539109aa040f063659704bfda94a224142f50942573cfbcf7ec9` |
| `vcruntime140.dll` | 176,488 | `eb1ee979bf02324712346e5bdbfc59c785388bc50d18cc2688aae4b0734915a0` |
| `vcruntime140_1.dll` | 50,544 | `a14b4a42a2c6df04d6d53a8340816023d953406f7f3d94996c7cab30c414ff63` |

All four are 14.52.37029.0, from Visual Studio 18's 14.52.37025 folder
(2026-11-17). The runtime must be at least as new as the toolset ONNX
Runtime was built with, so a newer ONNX Runtime may need a newer one: update the
version and SHA-256s in the script and here from a Visual Studio that has
it. With a `say` speaking on a PC that also has them in System32, its
modules showed all four loaded from `lib\`.

`scripts/onnxruntime.sh` fetches the Mac's or Linux's tarball into
`target/onnxruntime/`, checks it, and puts the library where the download
has it: `lib/libonnxruntime.dylib` (Microsoft's `libonnxruntime.1.31.0.dylib`)
or `lib/libonnxruntime.so.1` (`libonnxruntime.so.1.31.0`), with its
`LICENSE` and `ThirdPartyNotices.txt`, which go into the download's
notices.

## Updating

1. Move `ort` in `Cargo.toml` to a newer release at least two weeks old,
   and see which ONNX Runtime it's made for (its README's badge, or the
   versions in `ort-sys`'s `build/download/dist.tsv`).
2. Take that release's tarballs' SHA-256s (download each and compare with
   GitHub's digest), and update `VERSION` and the SHA-256s in
   `scripts/onnxruntime.sh`, the Windows release script, and the table
   above.
3. Run `cargo test`, and `say -o` with the real model (CLAUDE.md).
