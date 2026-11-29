# SPDX-License-Identifier: GPL-3.0-or-later
# SPDX-FileCopyrightText: 2026 EON contributors
#
# GStreamer for Windows builds (Servo's media back end: <video>, <audio>).
# Downloads the official MSVC runtime and development packages, checks them against the
# SHA-256 pinned here, and unpacks them with an administrative extraction: nothing is
# installed, no UAC prompt, the system is not touched. Exports what the build needs
# (pkg-config, its search path, the DLL folder) to GitHub Actions, or prints it.
#
#   pwsh packaging/gstreamer-windows.ps1 -Dest <folder>

param([Parameter(Mandatory)][string]$Dest)
$ErrorActionPreference = 'Stop'

$version = '1.26.11'
$packages = @{
    "gstreamer-1.0-msvc-x86_64-$version.msi"       = '31cbc21fa0950b5c1e79c80959b2799805cb05a7a35953a13a9f790776137605'
    "gstreamer-1.0-devel-msvc-x86_64-$version.msi" = 'af0a0720692052aaf5fb0cf2847ef34a87016ef0f914328d516f049e6c86f587'
}
$base = "https://gstreamer.freedesktop.org/data/pkg/windows/$version/msvc"

New-Item -ItemType Directory -Force $Dest | Out-Null
$Dest = (Resolve-Path $Dest).Path
foreach ($name in $packages.Keys) {
    $file = Join-Path $Dest $name
    if (-not (Test-Path $file)) {
        & curl.exe -sSfL --retry 3 -o $file "$base/$name"
        if ($LASTEXITCODE -ne 0) { throw "download failed: $name" }
    }
    $hash = (Get-FileHash -Algorithm SHA256 $file).Hash.ToLowerInvariant()
    if ($hash -ne $packages[$name]) { throw "$name has SHA-256 $hash, expected $($packages[$name])" }
    $p = Start-Process msiexec.exe -Wait -PassThru -ArgumentList @('/a', "`"$file`"", '/qn', "TARGETDIR=`"$Dest\tree`"")
    if ($p.ExitCode -ne 0) { throw "msiexec /a $name exited $($p.ExitCode)" }
}

$root = Join-Path $Dest 'tree\PFiles64\gstreamer\1.0\msvc_x86_64'
if (-not (Test-Path "$root\bin\pkg-config.exe")) { throw "unexpected layout: no $root\bin\pkg-config.exe" }
$vars = [ordered]@{
    PKG_CONFIG      = "$root\bin\pkg-config.exe"
    PKG_CONFIG_PATH = "$root\lib\pkgconfig"
    EON_GSTREAMER   = $root
}
foreach ($k in $vars.Keys) {
    if ($env:GITHUB_ENV) { "$k=$($vars[$k])" | Out-File -Append -Encoding utf8 $env:GITHUB_ENV }
    else { "$k=$($vars[$k])" }
}
if ($env:GITHUB_PATH) { "$root\bin" | Out-File -Append -Encoding utf8 $env:GITHUB_PATH }
else { "PATH+=$root\bin" }
