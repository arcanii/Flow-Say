#Requires -Version 7
# Build espeak-ng from its pinned source for Flow-Say's download on Windows,
# as scripts/build-espeak-ng.sh does on the Mac and Linux: the program
# alone, without audio, MBROLA, sonic, Klatt or speechPlayer (only its
# phonemes are used), linked to its own library statically and to the C
# runtime statically, and the data of the seven languages Kokoro's voices
# speak. espeak-ng is GPL-3.0 and Flow-Say only ever runs it as a program
# of its own, so this script is part of its Corresponding Source and goes up
# beside every release with upstream's tarball (Flow-Say's DESIGN.md,
# "espeak-ng and the GPL"; third_party/espeak-ng/README.md).
#
#   pwsh scripts\build-espeak-ng.ps1 [-Out <dir>]
#
# It fetches upstream's tarball into target\espeak-ng\ (once, checked by its
# SHA-256), builds in target\espeak-ng\build\, and leaves the download's
# layout in <dir> (default target\espeak-ng\out):
#
#   libexec\espeak-ng.exe
#   share\espeak-ng-data\   phontab, phonindex, phondata, intonations,
#                           lang\, and en_dict, es_dict, fr_dict, hi_dict,
#                           it_dict and pt_dict
#
# so FLOW_SAY_HOME=<dir> tries it. The program is built with espeak-ng's
# CMake and MSVC (run it from a Developer PowerShell, or where cmake finds
# Visual Studio), given SONIC_LIB and SONIC_INC, since its cmake\deps.cmake
# fetches sonic from git wherever they aren't found, even when it isn't
# used. The data is compiled as the Mac's and Linux's autotools compile it
# (Makefile.am's phsource/phonemes.stamp and espeak-ng-data/%_dict), each
# language's dictionary from every one of its dictsource files, so the
# phonemes are the same on every system: first run on 2026-11-17 (Visual
# Studio 18, MSVC 14.52, CMake's Visual Studio generator, no Developer
# PowerShell needed), its ten data files byte for byte the Mac's.
[CmdletBinding()]
param(
    [string]$Out    # the download's layout goes here (default target\espeak-ng\out)
)
$ErrorActionPreference = 'Stop'
$version = '1.52.0'
$sha256 = 'bb4338102ff3b49a81423da8a1a158b420124b055b60fa76cfb4b18677130a23'
$url = "https://github.com/espeak-ng/espeak-ng/archive/refs/tags/$version.tar.gz"
# The languages of the voices Flow-Say speaks: American and British English
# (en), Spanish, French, Hindi, Italian and Brazilian Portuguese (pt).
$langs = @('en', 'es', 'fr', 'hi', 'it', 'pt')

$root = Split-Path -Path $PSScriptRoot -Parent
$work = Join-Path $root 'target\espeak-ng'
if (-not $Out) { $Out = Join-Path $work 'out' }
New-Item -ItemType Directory -Force -Path $Out, $work | Out-Null
$Out = (Resolve-Path -LiteralPath $Out).Path

$tarball = Join-Path $work "espeak-ng-$version.tar.gz"
if (-not (Test-Path -LiteralPath $tarball)) {
    Write-Host "Fetching espeak-ng $version from $url"
    Invoke-WebRequest -Uri $url -OutFile "$tarball.part"
    Move-Item -LiteralPath "$tarball.part" -Destination $tarball -Force
}
$got = (Get-FileHash -Algorithm SHA256 -LiteralPath $tarball).Hash.ToLowerInvariant()
if ($got -ne $sha256) {
    Remove-Item -LiteralPath $tarball -Force
    throw "$tarball has SHA-256 $got, not $sha256"
}

$build = Join-Path $work 'build'
if (Test-Path -LiteralPath $build) { Remove-Item -LiteralPath $build -Recurse -Force }
New-Item -ItemType Directory -Path $build | Out-Null
$tar = Join-Path $env:SystemRoot 'System32\tar.exe'
# Windows makes no symbolic link without an administrator or Developer Mode,
# and none on a network share, so the tarball's links (1.52.0 has one,
# src/include/espeak/speak_lib.h, the old name of espeak-ng's header) are
# left out and each made a copy of the file it points to.
$links = & $tar -tvzf $tarball | Where-Object { $_ -like 'l*' } | ForEach-Object {
    if ($_ -match ' (espeak-ng-\S+) -> (\S+)$') { [pscustomobject]@{ Path = $Matches[1]; Target = $Matches[2] } }
}
$leftOut = @($links | ForEach-Object { '--exclude', $_.Path })
& $tar -xzf $tarball -C $build @leftOut
if ($LASTEXITCODE) { throw "tar couldn't unpack $tarball (exit $LASTEXITCODE)" }
foreach ($link in $links) {
    $at = Join-Path $build $link.Path
    Copy-Item -LiteralPath (Join-Path (Split-Path -Path $at -Parent) $link.Target) -Destination $at
}
$src = Join-Path $build "espeak-ng-$version"
$cmakeBuild = Join-Path $src 'cmake-build'

# espeak-ng's compat headers (src\include\compat) ask GCC's and Clang's
# __has_include_next whether the system has a header before falling back to
# what Windows has. MSVC knows no such macro, and from 14.5 an #if calling a
# function-like macro it doesn't know is an error (C7780), where upstream's
# CI on Visual Studio 2022 got by. A header of the build's own, forced into
# each file, says the system has none, as those MSVCs read it, so each
# header takes its Windows branch; espeak-ng's source is left as it came.
$shim = Join-Path $work 'has-include-next.h'
[System.IO.File]::WriteAllText($shim, "#ifndef __has_include_next`n#define __has_include_next(header) 0`n#endif`n")

# Nothing of this computer's folders in the program: its source files'
# names trimmed of the tarball's folder. CMake begins its flags with these.
$env:CFLAGS = "/d1trimfile:$src\ /FI$shim"
$env:CXXFLAGS = "/d1trimfile:$src\ /FI$shim"
# The build runs the espeak-ng it has just made to compile the data; a
# path of the user's own must not send it to other data.
Remove-Item Env:ESPEAK_DATA_PATH -ErrorAction SilentlyContinue

$log = Join-Path $work 'build.log'
Set-Content -LiteralPath $log -Value ''
function Step([string]$What, [scriptblock]$Run) {
    & $Run *>> $log
    if ($LASTEXITCODE) {
        Get-Content -LiteralPath $log -Tail 40 | Write-Host
        throw "$What failed (exit $LASTEXITCODE); all of it is in $log"
    }
}

# SONIC_LIB and SONIC_INC are given only so deps.cmake fetches nothing;
# USE_LIBSONIC off, nothing of them is used. The C runtime is linked
# statically (CMP0091, which espeak-ng's cmake_minimum_required 3.8 leaves
# old), so espeak-ng.exe needs no Visual C++ redistributable.
Step 'cmake' {
    cmake -S $src -B $cmakeBuild -A x64 `
        '-DSONIC_LIB=unused' '-DSONIC_INC=unused' '-DUSE_LIBSONIC=OFF' '-DUSE_LIBPCAUDIO=OFF' `
        '-DUSE_MBROLA=OFF' '-DUSE_KLATT=OFF' '-DUSE_SPEECHPLAYER=OFF' '-DUSE_ASYNC=OFF' `
        '-DEXTRA_cmn=OFF' '-DEXTRA_ru=OFF' '-DEXTRA_yue=OFF' '-DBUILD_SHARED_LIBS=OFF' `
        '-DCMAKE_POLICY_DEFAULT_CMP0091=NEW' '-DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded'
}
Step 'cmake --build' { cmake --build $cmakeBuild --config Release --target espeak-ng-bin }
$exe = Join-Path $cmakeBuild 'src\Release\espeak-ng.exe'
if (-not (Test-Path -LiteralPath $exe)) { throw "no $exe after the build" }

# The data, as the autotools compile it: intonations and phonemes from the
# source's root, then each dictionary from dictsource, with the source's
# own espeak-ng-data as the data compiled into.
$env:ESPEAK_DATA_PATH = $src
try {
    Push-Location -LiteralPath $src
    try {
        Step 'compiling the intonations' { & $exe --compile-intonations }
        Step 'compiling the phonemes' { & $exe --compile-phonemes }
    } finally { Pop-Location }
    Push-Location -LiteralPath (Join-Path $src 'dictsource')
    try {
        foreach ($lang in $langs) {
            Remove-Item -LiteralPath (Join-Path $src "espeak-ng-data\${lang}_dict") -ErrorAction SilentlyContinue
            Step "compiling $lang's dictionary" { & $exe "--compile=$lang" }
        }
    } finally { Pop-Location }
} finally {
    Remove-Item Env:ESPEAK_DATA_PATH -ErrorAction SilentlyContinue
}

$libexec = Join-Path $Out 'libexec'
$data = Join-Path $Out 'share\espeak-ng-data'
Remove-Item -LiteralPath (Join-Path $libexec 'espeak-ng.exe'), $data -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $libexec, $data | Out-Null
Copy-Item -LiteralPath $exe -Destination $libexec
$built = Join-Path $src 'espeak-ng-data'
Copy-Item -LiteralPath (Join-Path $built 'phontab'), (Join-Path $built 'phonindex'), (Join-Path $built 'phondata'), (Join-Path $built 'intonations') -Destination $data
Copy-Item -LiteralPath (Join-Path $built 'lang') -Destination $data -Recurse
foreach ($lang in $langs) { Copy-Item -LiteralPath (Join-Path $built "${lang}_dict") -Destination $data }

Write-Host "espeak-ng $version in $Out"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
& (Join-Path $libexec 'espeak-ng.exe') "--path=$(Join-Path $Out 'share')" -q --ipa -v en-us 'Flow says hello.'
