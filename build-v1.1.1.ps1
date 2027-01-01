# Build Gigabyte Lite V1.1.1 (Rust application + Rust setup/uninstaller).
# Usage: powershell -ExecutionPolicy Bypass -File .\build-v1.1.1.ps1 [-SkipSetup] [-OutputDir <dir>]
#
# Both executables are built from .\rust with Cargo (GNU toolchain on Windows).
# GigabyteLite.exe is built first without an embedded payload and copied to the
# output folder. GigabyteLiteSetup.exe is then built with GIGABYTELITE_PAYLOAD
# pointing at that copy, so the exact application bytes are embedded in the
# setup executable and verified after the build.
#
# Published/older artifacts (V0.3 BETA in .\dist, V1.0, V1.0.1 and V1.1) are
# never touched. Results are written to .\dist\V1.1.1.

param(
    [switch]$SkipSetup,
    [string]$OutputDir = ""
)

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$rustDir = Join-Path $root 'rust'
$manifest = Join-Path $rustDir 'Cargo.toml'
$defaultDist = Join-Path $root 'dist\V1.1.1'
$dist = if ($OutputDir) { [IO.Path]::GetFullPath($OutputDir) } else { [IO.Path]::GetFullPath($defaultDist) }
$sep = [IO.Path]::DirectorySeparatorChar

if (-not (Test-Path -LiteralPath $rustDir)) { throw "Rust project not found: $rustDir" }
if (-not (Test-Path -LiteralPath $manifest)) { throw "Cargo manifest not found: $manifest" }

function Test-SameOrUnder {
    param([string]$Path, [string]$Base)
    return ($Path.Equals($Base, [StringComparison]::OrdinalIgnoreCase) -or
        $Path.StartsWith($Base.TrimEnd($sep) + $sep, [StringComparison]::OrdinalIgnoreCase))
}

# Never allow output into the published release folders, inside them, or into
# one of their parent folders (which would risk clobbering neighboring files).
# Writing directly into .\dist itself is rejected because that folder holds the
# published V0.3 BETA files alongside the versioned release folders.
$distRoot = [IO.Path]::GetFullPath((Join-Path $root 'dist'))
if ((Test-SameOrUnder $distRoot $dist) -or $dist.Equals($distRoot, [StringComparison]::OrdinalIgnoreCase)) {
    throw "Refusing to write into protected release directory: $dist"
}
$protectedDirs = @(
    (Join-Path $root 'dist\V1.1'),
    (Join-Path $root 'dist\V1.0.1'),
    (Join-Path $root 'dist\V1.0')
) | ForEach-Object { [IO.Path]::GetFullPath($_) }

foreach ($protected in $protectedDirs) {
    if ((Test-SameOrUnder $dist $protected) -or (Test-SameOrUnder $protected $dist)) {
        throw "Refusing to write into protected release directory: $dist"
    }
}

New-Item -ItemType Directory -Force -Path $dist | Out-Null

# ---------- Toolchain environment ----------
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if (Test-Path -LiteralPath $cargoBin) { $env:PATH = "$cargoBin;$env:PATH" }
$mingwCandidates = @(
    (Join-Path $root '..\OpenCode\temp\winlibs\mingw64\bin'),
    (Join-Path $root '..\..\OpenCode\temp\winlibs\mingw64\bin')
)
if (-not (Get-Command gcc -ErrorAction SilentlyContinue)) {
    foreach ($mingw in $mingwCandidates) {
        if (Test-Path -LiteralPath (Join-Path $mingw 'gcc.exe')) {
            $env:PATH = "$mingw;$env:PATH"
            break
        }
    }
}
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'cargo.exe not found. Install the Rust toolchain (https://rustup.rs) first.'
}
if (-not (Get-Command gcc -ErrorAction SilentlyContinue)) {
    throw 'MinGW gcc.exe not found in PATH. Install MinGW-w64 (GNU Rust toolchain) first.'
}

function Assert-FileVersion {
    param([string]$Path, [string]$Expected)
    $info = (Get-Item -LiteralPath $Path).VersionInfo
    if ($info.FileVersion -ne $Expected -or $info.ProductVersion -ne $Expected) {
        throw "Unexpected version resource in $Path (file=$($info.FileVersion), product=$($info.ProductVersion), expected=$Expected)"
    }
}

$previousPayload = [Environment]::GetEnvironmentVariable('GIGABYTELITE_PAYLOAD', 'Process')
$setupExe = Join-Path $dist 'GigabyteLiteSetup.exe'
$exeHash = $null
$setupHash = $null

try {
    # The application binary must not depend on a stale payload path from the
    # caller's environment; only the setup build embeds the payload.
    [Environment]::SetEnvironmentVariable('GIGABYTELITE_PAYLOAD', $null, 'Process')

    # ---------- Rust application ----------
    Write-Host 'Building GigabyteLite.exe (Rust, release)...' -ForegroundColor Cyan
    & cargo build --release --manifest-path $manifest --bin GigabyteLite
    if ($LASTEXITCODE -ne 0) { throw "cargo build (GigabyteLite) failed with exit code $LASTEXITCODE" }

    $rustExe = Join-Path $rustDir 'target\release\GigabyteLite.exe'
    if (-not (Test-Path -LiteralPath $rustExe)) { throw "Rust executable not found: $rustExe" }
    $outExe = Join-Path $dist 'GigabyteLite.exe'
    Copy-Item -LiteralPath $rustExe -Destination $outExe -Force
    Assert-FileVersion -Path $outExe -Expected '1.1.1.0'

    $exeItem = Get-Item -LiteralPath $outExe
    $exeHash = (Get-FileHash -LiteralPath $outExe -Algorithm SHA256).Hash
    Write-Host ("App:    {0}  ({1:N1} KB)  SHA256 {2}" -f $outExe, ($exeItem.Length / 1KB), $exeHash) -ForegroundColor Green

    # ---------- Rust setup / uninstaller ----------
    if (-not $SkipSetup) {
        Write-Host 'Building GigabyteLiteSetup.exe (Rust, release, embedded payload)...' -ForegroundColor Cyan
        [Environment]::SetEnvironmentVariable('GIGABYTELITE_PAYLOAD', $outExe, 'Process')
        try {
            & cargo build --release --manifest-path $manifest --bin GigabyteLiteSetup
            if ($LASTEXITCODE -ne 0) { throw "cargo build (GigabyteLiteSetup) failed with exit code $LASTEXITCODE" }
        }
        finally {
            [Environment]::SetEnvironmentVariable('GIGABYTELITE_PAYLOAD', $null, 'Process')
        }

        $rustSetup = Join-Path $rustDir 'target\release\GigabyteLiteSetup.exe'
        if (-not (Test-Path -LiteralPath $rustSetup)) { throw "Rust setup executable not found: $rustSetup" }
        Copy-Item -LiteralPath $rustSetup -Destination $setupExe -Force
        Assert-FileVersion -Path $setupExe -Expected '1.1.1.0'

        # Verify that the setup executable contains the exact built application
        # as one contiguous byte range (the embedded payload).
        if (-not ('GigabyteLitePayloadProbe' -as [type])) {
            Add-Type -TypeDefinition @'
using System;
public static class GigabyteLitePayloadProbe
{
    public static int Find(byte[] haystack, byte[] needle)
    {
        if (needle == null || needle.Length == 0) return 0;
        if (haystack == null || needle.Length > haystack.Length) return -1;
        int last = haystack.Length - needle.Length;
        byte first = needle[0];
        for (int i = 0; i <= last; i++)
        {
            if (haystack[i] != first) continue;
            int j = 1;
            while (j < needle.Length && haystack[i + j] == needle[j]) j++;
            if (j == needle.Length) return i;
        }
        return -1;
    }
}
'@
        }
        $appBytes = [IO.File]::ReadAllBytes($outExe)
        $setupBytes = [IO.File]::ReadAllBytes($setupExe)
        $payloadOffset = [GigabyteLitePayloadProbe]::Find($setupBytes, $appBytes)
        if ($payloadOffset -lt 0) {
            throw "Embedded payload verification failed: $setupExe does not contain the exact bytes of $outExe"
        }
        Write-Host ("Payload verified at offset 0x{0:X} ({1} bytes)." -f $payloadOffset, $appBytes.Length) -ForegroundColor Green

        $setupItem = Get-Item -LiteralPath $setupExe
        $setupHash = (Get-FileHash -LiteralPath $setupExe -Algorithm SHA256).Hash
        Write-Host ("Setup:  {0}  ({1:N1} KB)  SHA256 {2}" -f $setupExe, ($setupItem.Length / 1KB), $setupHash) -ForegroundColor Green
    }
}
finally {
    [Environment]::SetEnvironmentVariable('GIGABYTELITE_PAYLOAD', $previousPayload, 'Process')
}

# ---------- Checksums ----------
$sums = Join-Path $dist 'SHA256SUMS.txt'
$lines = @()
$lines += ('{0}  GigabyteLite.exe' -f $exeHash)
if (-not $SkipSetup -and $setupHash) {
    $lines += ('{0}  GigabyteLiteSetup.exe' -f $setupHash)
}
[System.IO.File]::WriteAllText($sums, (($lines -join "`r`n") + "`r`n"), (New-Object System.Text.UTF8Encoding($false)))
Write-Host ("Sums:   {0}" -f $sums) -ForegroundColor Green
