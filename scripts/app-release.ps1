#Requires -Version 7
# Make Flow-Say's download for flowapp on Windows, as Flow-Phonebook's
# scripts\app-release.ps1 makes its own: build say and flow-say, build
# espeak-ng from its pinned source (scripts\build-espeak-ng.ps1), take ONNX
# Runtime's library from Microsoft's own release, check that it and the
# Visual C++ runtime are signed by Microsoft (scripts\microsoft-signed.ps1),
# pack them with the page,
# the skill and the notices as
# target\apps\flow-say-<version>-windows-x86_64.tar.gz, unpack that into a
# scratch folder and try it, sign the tarball with Flow's update key, and
# write its entry into flowapp's catalog (apps.json) with Flow's
# examples\app_catalog.rs, run from a checkout of Flow. It also makes
# espeak-ng's Corresponding Source, target\apps\espeak-ng-<v>-source.tar.gz,
# the same as the Mac's, which goes up beside every release (GPL-3.0).
#
#   pwsh scripts\app-release.ps1 [-Flow <dir>] [-Unsigned] [-Catalog <file>] [-KeyFile <file>] [-SkipBuild] [-Kokoro <dir>]
#
# The tarball holds bin\say.exe and bin\flow-say.exe (the same program),
# lib\onnxruntime.dll with the Visual C++ runtime's four DLLs beside it,
# libexec\espeak-ng.exe, share\espeak-ng-data\,
# share\man\man1\flow-say.1 with say.1 pointing at it, skills\say\SKILL.md,
# LICENSE-MIT, LICENSE-APACHE, THIRD-PARTY-NOTICES.txt and flowapp.json, which
# tells flowapp to run flow-say --hello once it's installed.
#
# Always x64, as Flow's Windows releases are. The programs aren't
# code-signed, as Flow's own aren't yet; the tarball is signed with Flow's
# key (-KeyFile, by default ~\.flow-signing\flow-update.key), which flowapp
# checks before it unpacks anything. -Unsigned stops once the tarball is
# made and tried. Publish only when asked: then the tarball goes on the
# release flow-say-v<version> in arcanii/Flow-releases, with espeak-ng's
# source where it isn't there yet, and the catalog to that repo's main as
# apps.json.
#
# Run with -Unsigned first on 2026-11-17, with
# RUSTUP_TOOLCHAIN=stable where the default Rust is older than Cargo.toml's
# rust-version. ONNX Runtime's onnxruntime.dll needs the Visual C++
# runtime (msvcp140, msvcp140_1, vcruntime140, vcruntime140_1), which the
# download carries beside it in lib\, from Visual Studio's Redist folder
# ($vcRuntime below); onnxruntime_providers_shared.dll isn't needed.
[CmdletBinding()]
param(
    [string]$Flow,         # a checkout of Flow, for its tools (default ..\Flow-Terminal beside this repository, or $env:FLOW_TERMINAL)
    [switch]$Unsigned,     # stop once the tarball is made and tried
    [string]$Catalog,      # the catalog to write into (default target\apps\apps.json, begun from the published one)
    [string]$KeyFile = (Join-Path $env:USERPROFILE '.flow-signing\flow-update.key'),
    [switch]$SkipBuild,    # pack what target\ has already
    [string]$Kokoro        # a folder whose kokoro\ holds Kokoro's files, to try it speaking (default target\home; fetched there, 354 MB, where they aren't yet)
)
$ErrorActionPreference = 'Stop'
$releases = 'arcanii/Flow-releases'
$catalogUrl = "https://raw.githubusercontent.com/$releases/main/apps.json"
$app = 'flow-say'
$programs = @('say', 'flow-say')
$summary = "Flow-Say: say in Kokoro's voices, with the Mac's flags, and a skill for the assistant; the voice (354 MB) is fetched the first time it speaks, and it asks how to address you"
# Microsoft's own ONNX Runtime, at the version the ort in Cargo.lock is made
# for; third_party\onnxruntime\README.md keeps it, and scripts/onnxruntime.sh
# the Mac's and Linux's.
$ortVersion = '1.31.0'
$ortName = "onnxruntime-win-x64-$ortVersion"
$ortSha256 = '3958d8a44984160692c1b4ffd0de3cb48f8c39f9d34bb31e433db06e30b82195'
$ortUrl = "https://github.com/microsoft/onnxruntime/releases/download/v$ortVersion/$ortName.zip"
$library = 'onnxruntime.dll'
# The Visual C++ runtime onnxruntime.dll imports, carried beside it in lib\,
# since a PC without Microsoft's redistributable has none (say finds them
# there: model.rs, look_beside). Taken from Visual Studio's own Redist
# folder, Microsoft's files as they come, pinned like the rest: a newer
# Visual Studio brings newer ones, to be pinned here when it does.
$vcVersion = '14.52.37029.0'
$vcRuntime = [ordered]@{
    'msvcp140.dll'       = '59d325227321d52b9a523ea401ce6787a5d59f78229a0ff3a6f124e5d3445685'
    'msvcp140_1.dll'     = '1c6522f4d005539109aa040f063659704bfda94a224142f50942573cfbcf7ec9'
    'vcruntime140.dll'   = 'eb1ee979bf02324712346e5bdbfc59c785388bc50d18cc2688aae4b0734915a0'
    'vcruntime140_1.dll' = 'a14b4a42a2c6df04d6d53a8340816023d953406f7f3d94996c7cab30c414ff63'
}
# This script is in scripts; the repo root is one level up.
$root = Split-Path -Path $PSScriptRoot -Parent
if (-not $Flow) { $Flow = if ($env:FLOW_TERMINAL) { $env:FLOW_TERMINAL } else { Join-Path (Split-Path -Path $root -Parent) 'Flow-Terminal' } }
$flowManifest = Join-Path $Flow 'Cargo.toml'
if (-not (Test-Path -LiteralPath (Join-Path $Flow 'examples\app_catalog.rs'))) { throw "No checkout of Flow at $Flow (pass -Flow)." }
$target = 'x86_64-pc-windows-msvc'
$platform = 'windows-x86_64'
$out = Join-Path $root 'target\apps'
$parts = Join-Path $out "parts-$platform"
New-Item -ItemType Directory -Force -Path $out | Out-Null
if (-not $Catalog) { $Catalog = Join-Path $out 'apps.json' }
if (-not $Kokoro) { $Kokoro = Join-Path $root 'target\home' }
if (-not $Unsigned -and -not (Test-Path -LiteralPath $KeyFile)) { throw "No key file at $KeyFile to sign with (pass -KeyFile, or -Unsigned)." }
Set-Location -LiteralPath $root

$id = (cargo pkgid -p flow-say)
if ($LASTEXITCODE -or -not $id) { throw 'cargo pkgid -p flow-say failed' }
$version = ($id.Trim() -split '[#@]')[-1]
# A patch release's number after it (0.1.5.1), from Cargo.toml's
# [workspace.metadata.flow-say], as the programs say it (engine/build.rs).
$inPatchTable = $false
foreach ($line in Get-Content -LiteralPath (Join-Path $root 'Cargo.toml')) {
    $bare = ($line -split '#')[0].Trim()
    if ($bare.StartsWith('[')) { $inPatchTable = $bare -eq '[workspace.metadata.flow-say]' }
    elseif ($inPatchTable -and $bare -match '^patch\s*=\s*(\d+)$' -and [int]$Matches[1] -ne 0) { $version = "$version.$($Matches[1])" }
}
$espeakVersion = ((Select-String -LiteralPath (Join-Path $PSScriptRoot 'build-espeak-ng.ps1') -Pattern "^\`$version = '([^']+)'").Matches[0].Groups[1].Value)
$espeakSrc = Join-Path $root "target\espeak-ng\build\espeak-ng-$espeakVersion"
$releaseUrl = "https://github.com/$releases/releases/tag/$app-v$version"
Write-Host "$app $version for $platform"

# The build's own folders out of the programs (panics name their source
# files): the user's profile as ~ and the repo as flow-say, parted by
# 0x1f; for the programs' build alone, so the tools run below aren't built
# again. build-espeak-ng.ps1 trims espeak-ng's own source folder away.
if (-not $SkipBuild) {
    if (-not (rustup target list --installed | Where-Object { $_ -eq $target })) {
        throw "The $target Rust target isn't installed. Add it: rustup target add $target"
    }
    $flags = $env:CARGO_ENCODED_RUSTFLAGS
    # These take the place of .cargo\config.toml's, so its static C runtime
    # is asked for again.
    $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~" + [char]0x1f + "--remap-path-prefix=$root=flow-say" + [char]0x1f + '-Ctarget-feature=+crt-static'
    try {
        cargo build --release --locked --target $target --bins
        if ($LASTEXITCODE) { throw "cargo build failed (exit $LASTEXITCODE)" }
    } finally {
        $env:CARGO_ENCODED_RUSTFLAGS = $flags
    }
    if (Test-Path -LiteralPath $parts) { Remove-Item -LiteralPath $parts -Recurse -Force }
    & (Join-Path $PSScriptRoot 'build-espeak-ng.ps1') -Out $parts

    # ONNX Runtime: Microsoft's zip, checked, its library by the name
    # Flow-Say loads it by, and its license and notices for the download's.
    $zip = Join-Path $root "target\onnxruntime\$ortName.zip"
    New-Item -ItemType Directory -Force -Path (Split-Path -Path $zip -Parent) | Out-Null
    if (-not (Test-Path -LiteralPath $zip)) {
        Write-Host "Fetching ONNX Runtime $ortVersion from $ortUrl"
        Invoke-WebRequest -Uri $ortUrl -OutFile "$zip.part"
        Move-Item -LiteralPath "$zip.part" -Destination $zip -Force
    }
    $got = (Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash.ToLowerInvariant()
    if ($got -ne $ortSha256) {
        Remove-Item -LiteralPath $zip -Force
        throw "$zip has SHA-256 $got, not $ortSha256"
    }
    $unpacked = Join-Path $root 'target\onnxruntime\unpacked'
    if (Test-Path -LiteralPath $unpacked) { Remove-Item -LiteralPath $unpacked -Recurse -Force }
    Expand-Archive -LiteralPath $zip -DestinationPath $unpacked
    $ort = Join-Path $unpacked $ortName
    New-Item -ItemType Directory -Force -Path (Join-Path $parts 'lib'), (Join-Path $parts 'share\onnxruntime') | Out-Null
    Copy-Item -LiteralPath (Join-Path $ort "lib\$library") -Destination (Join-Path $parts 'lib')
    Copy-Item -LiteralPath (Join-Path $ort 'LICENSE'), (Join-Path $ort 'ThirdPartyNotices.txt') -Destination (Join-Path $parts 'share\onnxruntime')

    # The Visual C++ runtime, from Visual Studio's Redist folder, each file
    # checked against the pinned version's.
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $vs = if (Test-Path -LiteralPath $vswhere) { & $vswhere -latest -products * -property installationPath }
    $crt = if ($vs) { Get-ChildItem -Path (Join-Path $vs 'VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT') -Directory -ErrorAction SilentlyContinue |
        Where-Object { (Get-Item -LiteralPath (Join-Path $_.FullName 'vcruntime140.dll') -ErrorAction SilentlyContinue).VersionInfo.FileVersion -eq $vcVersion } | Select-Object -First 1 }
    if (-not $crt) { throw "No Visual C++ runtime $vcVersion in Visual Studio's VC\Redist\MSVC (x64): pin the one there is ($PSCommandPath)." }
    foreach ($dll in $vcRuntime.Keys) {
        $from = Join-Path $crt.FullName $dll
        $got = (Get-FileHash -Algorithm SHA256 -LiteralPath $from).Hash.ToLowerInvariant()
        if ($got -ne $vcRuntime[$dll]) { throw "$from has SHA-256 $got, not $($vcRuntime[$dll])" }
        Copy-Item -LiteralPath $from -Destination (Join-Path $parts 'lib')
    }
}
foreach ($need in @("libexec\espeak-ng.exe", "lib\$library") + @($vcRuntime.Keys | ForEach-Object { "lib\$_" })) {
    if (-not (Test-Path -LiteralPath (Join-Path $parts $need))) { throw "No $need in ${parts}: run it without -SkipBuild." }
}
if (-not (Test-Path -LiteralPath $espeakSrc)) { throw "No ${espeakSrc}: run it without -SkipBuild." }
# Each DLL is Microsoft's own, signed by it, besides being the one pinned
# (scripts\microsoft-signed.ps1); -SkipBuild's too.
. (Join-Path $PSScriptRoot 'microsoft-signed.ps1')
Write-Host 'Checking that the DLLs are signed by Microsoft'
foreach ($dll in @($library) + @($vcRuntime.Keys)) { Assert-MicrosoftSigned (Join-Path $parts "lib\$dll") }

function Invoke-FlowExample([string]$Name) {
    # With installer detection on, Windows takes an exe that has no manifest
    # and "update" in its name for an installer, and won't start it without
    # elevation (update_key). RunAsInvoker starts it with the user's own rights.
    $layer = $env:__COMPAT_LAYER
    $env:__COMPAT_LAYER = 'RunAsInvoker'
    try {
        cargo run --quiet --locked --example $Name --manifest-path $flowManifest -- @args
        if ($LASTEXITCODE) { throw "Flow's examples\$Name.rs failed (exit $LASTEXITCODE)" }
    } finally {
        $env:__COMPAT_LAYER = $layer
    }
}

$stage = Join-Path $out "stage\$app"
if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory -Path (Join-Path $stage 'bin'), (Join-Path $stage 'lib'), (Join-Path $stage 'libexec'), (Join-Path $stage 'share\man\man1'), (Join-Path $stage 'skills\say') | Out-Null
foreach ($p in $programs) { Copy-Item -LiteralPath (Join-Path $root "target\$target\release\$p.exe") -Destination (Join-Path $stage 'bin') }
Copy-Item -LiteralPath (Join-Path $parts 'libexec\espeak-ng.exe') -Destination (Join-Path $stage 'libexec')
foreach ($dll in @($library) + @($vcRuntime.Keys)) { Copy-Item -LiteralPath (Join-Path $parts "lib\$dll") -Destination (Join-Path $stage 'lib') }
Copy-Item -LiteralPath (Join-Path $parts 'share\espeak-ng-data') -Destination (Join-Path $stage 'share') -Recurse
Copy-Item -LiteralPath (Join-Path $root 'man\flow-say.1') -Destination (Join-Path $stage 'share\man\man1')
# man say finds this one, as Windows has no say of its own.
[System.IO.File]::WriteAllText((Join-Path $stage 'share\man\man1\say.1'), ".so man1/flow-say.1`n")
Copy-Item -LiteralPath (Join-Path $root 'skills\say\SKILL.md') -Destination (Join-Path $stage 'skills\say')
Copy-Item -LiteralPath (Join-Path $root 'LICENSE-MIT'), (Join-Path $root 'LICENSE-APACHE'), (Join-Path $root 'flowapp.json') -Destination $stage
$crates = Join-Path $out "crates-$platform.txt"
Invoke-FlowExample third_party_notices --manifest-path (Join-Path $root 'Cargo.toml') --target $target --package flow-say --binary 'say and flow-say' --out $crates

# THIRD-PARTY-NOTICES.txt, as scripts/notices.sh writes it on the Mac and
# Linux: espeak-ng with where its Corresponding Source is, ONNX Runtime,
# Kokoro's vocabulary, the Rust crates, then the license texts.
$rule = '-' * 79
$ortShare = Join-Path $parts 'share\onnxruntime'
function Text([string]$Title, [string]$Path) {
    "`n$rule`n$Title`n$rule`n`n" + [System.IO.File]::ReadAllText($Path)
}
$head = @"
Flow-Say - third-party notices
==============================

Flow-Say's programs, say and flow-say, are built from the open-source Rust
crates listed below. Its download carries espeak-ng, run as a program of
its own for its phonemes, Microsoft's ONNX Runtime, which runs Kokoro's
model, and the Visual C++ runtime ONNX Runtime needs; the model and its
voices are fetched the first time it speaks, and UniDic the first time a
Japanese voice does, not carried. Their copyright notices and licenses
follow.

$rule
espeak-ng
$rule

espeak-ng $espeakVersion (libexec/espeak-ng.exe and share/espeak-ng-data), built from its
unchanged source
    License: GPL-3.0-or-later
    Source:  https://github.com/espeak-ng/espeak-ng
    Its Corresponding Source, upstream's tarball of $espeakVersion with the scripts
    that built it, is espeak-ng-$espeakVersion-source.tar.gz beside this
    download, at $releaseUrl.
    Its license (COPYING) and those of the code it includes (COPYING.APACHE,
    COPYING.BSD2 and COPYING.UCD) follow the other sections.

$rule
ONNX Runtime
$rule

ONNX Runtime $ortVersion (lib/$library), Microsoft's own release, unchanged
    License: MIT
    Source:  https://github.com/microsoft/onnxruntime
    Its license (LICENSE) and its ThirdPartyNotices.txt follow the other
    sections.

$rule
Microsoft Visual C++ runtime
$rule

The Visual C++ runtime $vcVersion, which ONNX Runtime's library needs:
lib/msvcp140.dll, lib/msvcp140_1.dll, lib/vcruntime140.dll and
lib/vcruntime140_1.dll, Microsoft's files as Visual Studio's redistributable
folder has them, unchanged
    Copyright (c) Microsoft Corporation. All rights reserved.
    Redistributed as Distributable Code under the Microsoft Visual Studio
    license terms. Where Microsoft's Visual C++ Redistributable is
    installed, Windows Update keeps that one up to date; say loads these
    copies for ONNX Runtime alone.

$rule
Kokoro
$rule

Kokoro-82M's vocabulary (its config.json), carried in say and flow-say
    License: Apache-2.0 (its text is LICENSE-APACHE, beside this file)
    Source:  https://huggingface.co/hexgrad/Kokoro-82M
    Kokoro's model and voices, exported to ONNX and packed by kokoro-onnx
    (https://github.com/thewh1teagle/kokoro-onnx), are Apache-2.0 too, and
    are fetched from kokoro-onnx's release the first time say speaks, not
    carried.

Kokoro-82M-v1.1-zh's vocabulary (its config.json), carried in say and
flow-say for flow-say-zh's voices
    License: Apache-2.0 (its text is LICENSE-APACHE, beside this file)
    Source:  https://huggingface.co/hexgrad/Kokoro-82M-v1.1-zh
    Its model and voices are fetched the first time one of flow-say-zh's
    voices speaks, not carried.

$rule
misaki
$rule

misaki's Japanese word list (misaki/data/ja_words.txt), carried in say and
flow-say, by which Japanese words found side by side are said as one, and
misaki 0.9.4's lists of Mandarin words said with a neutral tone and not
(misaki/tone_sandhi.py, from PaddleSpeech's, Apache-2.0 too), for
flow-say-zh's voices
    License: Apache-2.0 (its text is LICENSE-APACHE, beside this file)
    Source:  https://github.com/hexgrad/misaki
    Nothing else of misaki's is carried: Flow-Say's Japanese and Mandarin
    phonemes are its own, written to give what misaki's gave Kokoro.

$rule
UniDic
$rule

UniDic 2.1.2 (unidic-mecab-2.1.2), which Japanese is read with, as lindera
6.2.0 builds it (lindera-unidic-6.2.0.zip), fetched from lindera's release
(https://github.com/lindera/lindera/releases/tag/v6.2.0) the first time a
Japanese voice speaks, not carried
    License: BSD-3-Clause
    Copyright (c) 2011-2017, The UniDic Consortium. Its notice is the
    NOTICE.txt it's unpacked with.

$rule
pypinyin
$rule

pypinyin 0.55.0's dictionaries (pypinyin/phrases_dict.json and
pypinyin/pinyin_dict.json), carried in say and flow-say, by which Mandarin
is read in pinyin
    License: MIT
    Source:  https://github.com/mozillazg/python-pinyin
    Nothing else of pypinyin's is carried: Flow-Say's Mandarin phonemes are
    its own, written to give what misaki's gave Kokoro. Its license follows
    the other sections.

$rule
jieba
$rule

jieba's dictionary (dict.txt), which jieba-rs builds into say and flow-say,
by which Mandarin's words are found
    License: MIT
    Source:  https://github.com/fxsjy/jieba (built in by jieba-rs,
             https://github.com/messense/jieba-rs)
    Its license follows the other sections.


"@ -replace "`r`n", "`n"
$notices = $head + [System.IO.File]::ReadAllText($crates) +
    (Text "espeak-ng ${espeakVersion}: COPYING" (Join-Path $espeakSrc 'COPYING')) +
    (Text "espeak-ng ${espeakVersion}: COPYING.APACHE" (Join-Path $espeakSrc 'COPYING.APACHE')) +
    (Text "espeak-ng ${espeakVersion}: COPYING.BSD2" (Join-Path $espeakSrc 'COPYING.BSD2')) +
    (Text "espeak-ng ${espeakVersion}: COPYING.UCD" (Join-Path $espeakSrc 'COPYING.UCD')) +
    (Text "ONNX Runtime ${ortVersion}: LICENSE" (Join-Path $ortShare 'LICENSE')) +
    (Text "ONNX Runtime ${ortVersion}: ThirdPartyNotices.txt" (Join-Path $ortShare 'ThirdPartyNotices.txt')) +
    (Text "pypinyin 0.55.0: LICENSE" (Join-Path $root 'third_party\pypinyin\LICENSE')) +
    (Text "jieba: LICENSE" (Join-Path $root 'third_party\jieba\LICENSE'))
[System.IO.File]::WriteAllText((Join-Path $stage 'THIRD-PARTY-NOTICES.txt'), $notices)

# The download: what's staged, at the tarball's top. Windows' own tar
# (bsdtar), which flowapp unpacks with too; it writes no owner's name.
$tar = Join-Path $env:SystemRoot 'System32\tar.exe'
$file = "$app-$version-$platform.tar.gz"
$tarball = Join-Path $out $file
if (Test-Path -LiteralPath $tarball) { Remove-Item -LiteralPath $tarball -Force }
& $tar -czf $tarball -C $stage .
if ($LASTEXITCODE) { throw "tar failed (exit $LASTEXITCODE)" }

# espeak-ng's Corresponding Source, the same as the Mac's: upstream's
# tarball as build-espeak-ng.ps1 checked it, with the scripts that build it
# and its README here. It goes up once a release.
$sourceName = "espeak-ng-$espeakVersion-source"
$sourceStage = Join-Path $out "stage\$sourceName"
if (Test-Path -LiteralPath $sourceStage) { Remove-Item -LiteralPath $sourceStage -Recurse -Force }
New-Item -ItemType Directory -Path $sourceStage | Out-Null
Copy-Item -LiteralPath (Join-Path $root "target\espeak-ng\espeak-ng-$espeakVersion.tar.gz"), (Join-Path $PSScriptRoot 'build-espeak-ng.sh'), (Join-Path $PSScriptRoot 'build-espeak-ng.ps1') -Destination $sourceStage
Copy-Item -LiteralPath (Join-Path $root 'third_party\espeak-ng\README.md') -Destination $sourceStage
$sourceTarball = Join-Path $out "$sourceName.tar.gz"
if (Test-Path -LiteralPath $sourceTarball) { Remove-Item -LiteralPath $sourceTarball -Force }
& $tar -czf $sourceTarball -C (Join-Path $out 'stage') $sourceName
if ($LASTEXITCODE) { throw "tar failed on espeak-ng's source (exit $LASTEXITCODE)" }

# Unpacked as flowapp unpacks it, and tried, before anything is signed.
$tried = Join-Path ([System.IO.Path]::GetTempPath()) "flow-say-$PID"
$home_ = Join-Path ([System.IO.Path]::GetTempPath()) "flow-say-home-$PID"
foreach ($d in $tried, $home_) {
    if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force }
    New-Item -ItemType Directory -Path $d | Out-Null
}
$saved = @{ FLOW_SAY_HOME = $env:FLOW_SAY_HOME; Encoding = [Console]::OutputEncoding }
try {
    & $tar -xzf $tarball -C $tried
    if ($LASTEXITCODE) { throw "tar couldn't unpack $tarball (exit $LASTEXITCODE)" }
    $say = Join-Path $tried 'bin\say.exe'
    foreach ($p in $programs) {
        $said = & (Join-Path $tried "bin\$p.exe") --flow-say-version
        if ($LASTEXITCODE -or "$said" -ne "$p (Flow-Say) $version") { throw "bin\$p.exe says '$said', not $version" }
    }
    foreach ($f in @('share\man\man1\flow-say.1', 'share\man\man1\say.1', 'skills\say\SKILL.md', 'THIRD-PARTY-NOTICES.txt', 'flowapp.json') + @($vcRuntime.Keys | ForEach-Object { "lib\$_" })) {
        if (-not (Test-Path -LiteralPath (Join-Path $tried $f))) { throw "no $f" }
    }
    # flowapp runs its hello once it's installed in a terminal; elsewhere
    # it says nothing.
    $hello = (Get-Content -Raw -LiteralPath (Join-Path $tried 'flowapp.json') | ConvertFrom-Json).hello -join ' '
    if ($hello -ne 'flow-say --hello') { throw "flowapp.json's hello is '$hello', not flow-say --hello" }
    $said = '' | & (Join-Path $tried 'bin\flow-say.exe') --hello 2>&1
    if ($LASTEXITCODE -or "$said") { throw "bin\flow-say.exe --hello said '$said' outside a terminal (exit $LASTEXITCODE)" }
    # The programs carry their own C runtime, so they start where there's
    # no Visual C++ runtime, and load none before ONNX Runtime does.
    foreach ($p in $programs) {
        if (Select-String -LiteralPath (Join-Path $tried "bin\$p.exe") -SimpleMatch -Pattern 'vcruntime140' -Quiet) { throw "bin\$p.exe imports the Visual C++ runtime (built without +crt-static?)" }
    }
    [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
    $voices = @(& $say -v '?').Count
    if ($voices -ne 54) { throw "say -v '?' lists $voices voices, not 54" }
    $phonemes = & (Join-Path $tried 'libexec\espeak-ng.exe') "--path=$(Join-Path $tried 'share')" -q --ipa -v en-us 'Hello there.'
    if ("$phonemes" -notlike '*həlˈoʊ*') { throw "espeak-ng's phonemes for Hello there. are '$phonemes'" }
    Write-Host "  say and flow-say say they're $version, list the 54 voices, and espeak-ng gives phonemes"
    # Speaking, which loads the library and runs the model: in a home of
    # the unpacked parts and Kokoro's files (junctions, which need no
    # administrator), fetched first where they aren't there.
    $env:FLOW_SAY_HOME = $Kokoro
    & $say --ready *> $null
    if ($LASTEXITCODE) {
        Write-Host "  fetching Kokoro's files into $Kokoro\kokoro, to try it speaking"
        '' | & $say --setup
        if ($LASTEXITCODE) { throw "bin\say.exe --setup couldn't fetch Kokoro's files (exit $LASTEXITCODE)" }
    }
    foreach ($d in 'bin', 'lib', 'libexec', 'share') { New-Item -ItemType Junction -Path (Join-Path $home_ $d) -Target (Join-Path $tried $d) | Out-Null }
    # A junction leads only to this computer's own disks: one to a network
    # share is made but shows nothing, so from a share Kokoro's two files
    # are copied in instead (354 MB).
    $kokoroFiles = (Resolve-Path -LiteralPath (Join-Path $Kokoro 'kokoro')).Path
    $drive = [System.IO.Path]::GetPathRoot($kokoroFiles)
    if ($drive.StartsWith('\\') -or [System.IO.DriveInfo]::new($drive).DriveType -eq 'Network') {
        New-Item -ItemType Directory -Path (Join-Path $home_ 'kokoro') | Out-Null
        Copy-Item -Path (Join-Path $kokoroFiles '*.onnx'), (Join-Path $kokoroFiles '*.bin') -Destination (Join-Path $home_ 'kokoro')
    } else {
        New-Item -ItemType Junction -Path (Join-Path $home_ 'kokoro') -Target $kokoroFiles | Out-Null
    }
    $env:FLOW_SAY_HOME = $home_
    $wav = Join-Path $home_ 'hello.wav'
    & $say -o $wav 'Hello there.'
    if ($LASTEXITCODE) { throw "bin\say.exe couldn't speak to a WAV (exit $LASTEXITCODE)" }
    $bytes = [System.IO.File]::ReadAllBytes($wav)
    if ($bytes.Length -lt 20000 -or [System.Text.Encoding]::ASCII.GetString($bytes, 0, 4) -ne 'RIFF') { throw "bin\say.exe wrote no speech to hello.wav" }
    Write-Host '  it loads ONNX Runtime and speaks to a WAV'
    # Nothing in it may name the build's folders.
    $named = Get-ChildItem -LiteralPath $tried -Recurse -File | Where-Object { Select-String -LiteralPath $_.FullName -SimpleMatch -Pattern $env:USERPROFILE, $root -Quiet }
    if ($named) { throw "$($named.Name -join ', ') name the build's folders" }
    Write-Host "  nothing in it names the build's folders"
} finally {
    $env:FLOW_SAY_HOME = $saved.FLOW_SAY_HOME
    [Console]::OutputEncoding = $saved.Encoding
    # The junctions first, so what they point at is left alone.
    Get-ChildItem -LiteralPath $home_ -Attributes ReparsePoint -ErrorAction SilentlyContinue | ForEach-Object { $_.Delete() }
    Remove-Item -LiteralPath $home_, $tried -Recurse -Force -ErrorAction SilentlyContinue
}

$size = (Get-Item -LiteralPath $tarball).Length
if ($Unsigned) {
    Write-Host ('Made {0} ({1:N1} MB), unsigned: nothing more done, and {2}.' -f $tarball, ($size / 1MB), $sourceTarball)
    exit 0
}

# Signed with Flow's key, as the appcasts' downloads are.
$sig = Invoke-FlowExample update_key sign $tarball $KeyFile
$sig = "$sig".Trim()
if (-not $sig) { throw "update_key printed no signature for $tarball" }

# Its entry, into the catalog, begun from the published one: a catalog
# begun empty would drop the other apps when it's published.
if (-not (Test-Path -LiteralPath $Catalog)) {
    try {
        Invoke-WebRequest -Uri $catalogUrl -OutFile $Catalog
    } catch {
        Remove-Item -LiteralPath $Catalog -Force -ErrorAction SilentlyContinue
        throw "Couldn't read the published catalog ($catalogUrl): $_. Pass -Catalog with a copy of it."
    }
}
$url = "https://github.com/$releases/releases/download/$app-v$version/$file"
Invoke-FlowExample app_catalog --catalog $Catalog --app $app --version $version --summary $summary --programs ($programs -join ',') `
    --platform $platform --url $url --file $tarball --signature $sig

Write-Host ''
Write-Host ('Made {0} ({1:N1} MB), and {2}.' -f $tarball, ($size / 1MB), $sourceTarball)
Write-Host 'Next, when asked to publish:'
Write-Host "  1. Where the release $app-v$version is (the Mac's download of it, with espeak-ng's source):"
Write-Host "        gh release upload $app-v$version --repo $releases `"$tarball`" `"$tarball.sig`""
Write-Host "     else, espeak-ng's source going up with it (GPL-3.0 asks for it beside the download):"
Write-Host "        gh release create $app-v$version --repo $releases --title `"Flow-Say $version`" --latest=false --notes `"…`" `"$tarball`" `"$tarball.sig`" `"$sourceTarball`""
Write-Host "  2. Commit $Catalog as apps.json on main in $releases."
