# Build Gigabyte Lite V1.0.1 (Rust application + setup wrapper).
# Usage: powershell -ExecutionPolicy Bypass -File .\build-v1.0.1.ps1 [-SkipSetup]
#
# The Rust application is built from .\rust with Cargo (GNU toolchain on Windows).
# The setup program is the proven installer/uninstaller from .\setup, recompiled
# in a temporary folder with the V1.0.1 version string and the Rust executable
# embedded as its payload. Other build outputs (V0.3 BETA in .\dist, V1.0 in
# .\dist\V1.0) are never touched. Results are written to .\dist\V1.0.1.

param(
    [switch]$SkipSetup,
    [string]$OutputDir = ""
)

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$rustDir = Join-Path $root 'rust'
$dist = if ($OutputDir) { $OutputDir } else { Join-Path $root 'dist\V1.0.1' }

if (-not (Test-Path $rustDir)) { throw "Rust project not found: $rustDir" }
New-Item -ItemType Directory -Force -Path $dist | Out-Null

# ---------- Toolchain environment ----------
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if (Test-Path $cargoBin) { $env:PATH = "$cargoBin;$env:PATH" }
$mingwCandidates = @(
    (Join-Path $root '..\OpenCode\temp\winlibs\mingw64\bin'),
    (Join-Path $root '..\..\OpenCode\temp\winlibs\mingw64\bin')
)
if (-not (Get-Command gcc -ErrorAction SilentlyContinue)) {
    foreach ($mingw in $mingwCandidates) {
        if (Test-Path (Join-Path $mingw 'gcc.exe')) {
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

# ---------- Rust application ----------
Write-Host 'Building GigabyteLite.exe (Rust, release)...' -ForegroundColor Cyan
& cargo build --release --manifest-path (Join-Path $rustDir 'Cargo.toml')
if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }

$rustExe = Join-Path $rustDir 'target\release\GigabyteLite.exe'
if (-not (Test-Path $rustExe)) { throw "Rust executable not found: $rustExe" }
$outExe = Join-Path $dist 'GigabyteLite.exe'
Copy-Item -LiteralPath $rustExe -Destination $outExe -Force
$exeItem = Get-Item $outExe
$exeHash = (Get-FileHash $outExe -Algorithm SHA256).Hash
Write-Host ("App:    {0}  ({1:N1} KB)  SHA256 {2}" -f $outExe, ($exeItem.Length / 1KB), $exeHash) -ForegroundColor Green

# ---------- Setup / uninstaller wrapper ----------
$setupExe = Join-Path $dist 'GigabyteLiteSetup.exe'
if (-not $SkipSetup) {
    $setupSrc = Join-Path $root 'setup'
    $appSrc = Join-Path $root 'src'
    $csc = Join-Path $root 'tools\csc\csc.exe'
    $fw = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319'
    $iconPath = Join-Path $root 'app.ico'

    if (-not (Test-Path $csc)) { throw "Roslyn compiler not found: $csc" }
    if (-not (Test-Path $iconPath)) { throw "Icon not found: $iconPath" }

    $refs = @(
        'mscorlib.dll', 'System.dll', 'System.Core.dll', 'System.Drawing.dll',
        'System.Windows.Forms.dll', 'System.Management.dll', 'System.Web.Extensions.dll',
        'Microsoft.CSharp.dll', 'System.Security.dll', 'System.IO.Compression.dll',
        'System.IO.Compression.FileSystem.dll'
    ) | ForEach-Object { Join-Path $fw $_ }
    foreach ($ref in $refs) { if (-not (Test-Path $ref)) { throw "Reference assembly missing: $ref" } }

    $utf8 = New-Object System.Text.UTF8Encoding($false)
    $temp = Join-Path ([System.IO.Path]::GetTempPath()) ('GigabyteLiteSetupV101_' + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Force -Path $temp | Out-Null
    try {
        $sources = @()
        foreach ($file in (Get-ChildItem -Path $setupSrc -Filter '*.cs' | Sort-Object Name)) {
            $text = [System.IO.File]::ReadAllText($file.FullName, [System.Text.Encoding]::UTF8)
            $text = $text.Replace('"V0.3 BETA"', '"V1.0.1"')
            $text = $text.Replace('Gigabyte Lite V0.3 BETA installer', 'Gigabyte Lite V1.0.1 installer')
            $text = $text.Replace('"0.3.0.0"', '"1.0.1.0"')
            $target = Join-Path $temp $file.Name
            [System.IO.File]::WriteAllText($target, $text, $utf8)
            $sources += $target
        }
        $manifestSrc = [System.IO.File]::ReadAllText((Join-Path $setupSrc 'app.manifest'), [System.Text.Encoding]::UTF8)
        $manifestOut = Join-Path $temp 'app.manifest'
        [System.IO.File]::WriteAllText($manifestOut, $manifestSrc.Replace('0.3.0.0', '1.0.1.0'), $utf8)

        # V0.3 helper classes shared with the installer (GCC manager, model allowlist,
        # logging). Copied to the temp folder so the version strings match V1.0.1
        # without modifying the shared sources under .\src.
        foreach ($name in @('GccManager.cs', 'ModelCatalog.cs', 'Localization.cs', 'Logger.cs')) {
            $text = [System.IO.File]::ReadAllText((Join-Path $appSrc $name), [System.Text.Encoding]::UTF8)
            $text = $text.Replace('"V0.3 BETA"', '"V1.0.1"')
            $text = $text.Replace('Gigabyte Lite V0.3 BETA installer', 'Gigabyte Lite V1.0.1 installer')
            $target = Join-Path $temp $name
            [System.IO.File]::WriteAllText($target, $text, $utf8)
            $sources += $target
        }

        $setupArgs = @(
            '/nologo', '/target:winexe', '/platform:anycpu', '/optimize+', '/debug-',
            '/langversion:latest', '/codepage:65001',
            ('/win32icon:' + $iconPath),
            ('/win32manifest:' + $manifestOut),
            ('/out:' + $setupExe),
            ('/resource:' + $outExe + ',GigabyteLiteSetup.Payload.exe')
        )
        foreach ($ref in $refs) { $setupArgs += '/r:' + $ref }
        $setupArgs += $sources

        Write-Host 'Building GigabyteLiteSetup.exe...' -ForegroundColor Cyan
        & $csc @setupArgs
        if ($LASTEXITCODE -ne 0) { throw "Setup compilation failed with exit code $LASTEXITCODE" }
    }
    finally {
        try { Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue } catch { }
    }

    $setupItem = Get-Item $setupExe
    $setupHash = (Get-FileHash $setupExe -Algorithm SHA256).Hash
    Write-Host ("Setup:  {0}  ({1:N1} KB)  SHA256 {2}" -f $setupExe, ($setupItem.Length / 1KB), $setupHash) -ForegroundColor Green
}

# ---------- Checksums ----------
$sums = Join-Path $dist 'SHA256SUMS.txt'
$lines = @()
$lines += ('{0}  GigabyteLite.exe' -f $exeHash)
if (Test-Path $setupExe) {
    $lines += ('{0}  GigabyteLiteSetup.exe' -f (Get-FileHash $setupExe -Algorithm SHA256).Hash)
}
[System.IO.File]::WriteAllText($sums, (($lines -join "`r`n") + "`r`n"), (New-Object System.Text.UTF8Encoding($false)))
Write-Host ("Sums:   {0}" -f $sums) -ForegroundColor Green
