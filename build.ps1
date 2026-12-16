# Сборка Gigabyte Lite компилятором Roslyn (csc) без .NET SDK
# Запуск: powershell -ExecutionPolicy Bypass -File .\build.ps1

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = $PSScriptRoot
$src = Join-Path $root 'src'
$dist = Join-Path $root 'dist'
$tools = Join-Path $root 'tools\csc\csc.exe'
$fw = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319'
$iconPath = Join-Path $root 'app.ico'

if (-not (Test-Path $tools)) { throw "Не найден компилятор: $tools" }
if (-not (Test-Path $src)) { throw "Не найдена папка исходников: $src" }
New-Item -ItemType Directory -Force -Path $dist | Out-Null

# ---------- Генерация app.ico ----------
function New-RoundedPath {
    param([System.Drawing.RectangleF]$Rect, [single]$Radius)
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = $Radius * 2
    $path.AddArc($Rect.X, $Rect.Y, $d, $d, 180, 90)
    $path.AddArc($Rect.Right - $d, $Rect.Y, $d, $d, 270, 90)
    $path.AddArc($Rect.Right - $d, $Rect.Bottom - $d, $d, $d, 0, 90)
    $path.AddArc($Rect.X, $Rect.Bottom - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    return $path
}

function New-IconBitmap {
    param([int]$Size)
    $bmp = New-Object System.Drawing.Bitmap($Size, $Size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
    $g.Clear([System.Drawing.Color]::Transparent)

    $pad = [single]([Math]::Max(1, $Size * 0.035))
    $rect = New-Object System.Drawing.RectangleF($pad, $pad, [single]($Size - 2 * $pad), [single]($Size - 2 * $pad))
    $radius = [single]($Size * 0.23)
    $path = New-RoundedPath -Rect $rect -Radius $radius
    $c1 = [System.Drawing.Color]::FromArgb(255, 255, 122, 26)
    $c2 = [System.Drawing.Color]::FromArgb(255, 226, 66, 0)
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush($rect, $c1, $c2, [single]90)
    $g.FillPath($brush, $path)

    $font = New-Object System.Drawing.Font('Segoe UI', [single]($Size * 0.58), [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
    $sf = New-Object System.Drawing.StringFormat
    $sf.Alignment = [System.Drawing.StringAlignment]::Center
    $sf.LineAlignment = [System.Drawing.StringAlignment]::Center
    $textRect = New-Object System.Drawing.RectangleF(0, [single]($Size * 0.03), $Size, $Size)
    $g.DrawString('G', $font, [System.Drawing.Brushes]::White, $textRect, $sf)

    $sf.Dispose()
    $font.Dispose()
    $brush.Dispose()
    $path.Dispose()
    $g.Dispose()
    return $bmp
}

function Get-IconDib {
    param([System.Drawing.Bitmap]$Bmp)
    $w = $Bmp.Width
    $h = $Bmp.Height
    $rect = New-Object System.Drawing.Rectangle(0, 0, $w, $h)
    $data = $Bmp.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::ReadOnly, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $stride = $data.Stride
    $pixels = New-Object byte[] ($stride * $h)
    [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $pixels, 0, $pixels.Length)
    $Bmp.UnlockBits($data)

    $rowBytes = $w * 4
    $dib = New-Object byte[] ($rowBytes * $h)
    for ($y = 0; $y -lt $h; $y++) {
        [Array]::Copy($pixels, $y * $stride, $dib, ($h - 1 - $y) * $rowBytes, $rowBytes)
    }

    $ms = New-Object System.IO.MemoryStream
    $bw = New-Object System.IO.BinaryWriter($ms)
    $bw.Write([uint32]40)
    $bw.Write([int32]$w)
    $bw.Write([int32]($h * 2))
    $bw.Write([uint16]1)
    $bw.Write([uint16]32)
    $bw.Write([uint32]0)
    $bw.Write([uint32]($w * $h * 4))
    $bw.Write([uint32]0)
    $bw.Write([uint32]0)
    $bw.Write([uint32]0)
    $bw.Write([uint32]0)
    $bw.Write($dib)

    # AND-маска: все пиксели непрозрачные, достаточно нулей
    $maskStride = [int]([Math]::Floor(($w + 31) / 32) * 4)
    $mask = New-Object byte[] ($maskStride * $h)
    $bw.Write($mask, 0, $mask.Length)
    $bw.Flush()
    $result = $ms.ToArray()
    $bw.Dispose()
    $ms.Dispose()
    return ,$result
}

function New-AppIcon {
    param([string]$Path)
    $sizes = @(16, 20, 24, 32, 40, 48, 64, 128, 256)
    $images = @()
    foreach ($size in $sizes) {
        $bmp = New-IconBitmap -Size $size
        $images += @{ Size = $size; Data = (Get-IconDib -Bmp $bmp) }
        $bmp.Dispose()
    }

    $ms = New-Object System.IO.MemoryStream
    $bw = New-Object System.IO.BinaryWriter($ms)
    $bw.Write([uint16]0)
    $bw.Write([uint16]1)
    $bw.Write([uint16]$images.Count)

    $offset = 6 + 16 * $images.Count
    foreach ($img in $images) {
        $s = $img.Size
        $bw.Write([byte]($(if ($s -ge 256) { 0 } else { $s })))
        $bw.Write([byte]($(if ($s -ge 256) { 0 } else { $s })))
        $bw.Write([byte]0)
        $bw.Write([byte]0)
        $bw.Write([uint16]1)
        $bw.Write([uint16]32)
        $bw.Write([uint32]$img.Data.Length)
        $bw.Write([uint32]$offset)
        $offset += $img.Data.Length
    }
    foreach ($img in $images) {
        $bytes = [byte[]]$img.Data
        $bw.Write($bytes, 0, $bytes.Length)
    }
    $bw.Flush()
    [System.IO.File]::WriteAllBytes($Path, $ms.ToArray())
    $bw.Dispose()
    $ms.Dispose()
}

Write-Host 'Генерация иконки...' -ForegroundColor DarkGray
New-AppIcon -Path $iconPath

# ---------- Компиляция ----------
$refs = @(
    'mscorlib.dll',
    'System.dll',
    'System.Core.dll',
    'System.Drawing.dll',
    'System.Windows.Forms.dll',
    'System.Management.dll',
    'System.Web.Extensions.dll',
    'Microsoft.CSharp.dll',
    'System.Security.dll',
    'System.IO.Compression.dll',
    'System.IO.Compression.FileSystem.dll'
) | ForEach-Object { Join-Path $fw $_ }

foreach ($ref in $refs) {
    if (-not (Test-Path $ref)) { throw "Не найдена ссылка: $ref" }
}

$sources = Get-ChildItem -Path $src -Filter '*.cs' | Sort-Object Name | Select-Object -ExpandProperty FullName
if ($sources.Count -eq 0) { throw 'В папке src нет исходников.' }

$outExe = Join-Path $dist 'GigabyteLite.exe'
$iconArg = '/win32icon:' + $iconPath
$manifestArg = '/win32manifest:' + (Join-Path $root 'app.manifest')
$outArg = '/out:' + $outExe
$compilerArgs = @(
    '/nologo',
    '/target:winexe',
    '/platform:anycpu',
    '/optimize+',
    '/debug-',
    '/langversion:latest',
    '/codepage:65001',
    $iconArg,
    $manifestArg,
    $outArg
)
foreach ($ref in $refs) { $compilerArgs += '/r:' + $ref }

# Иконка как управляемый ресурс: окно и трей берут её изнутри exe,
# не завися от кэша оболочки Windows.
$compilerArgs += '/resource:' + $iconPath + ',GigabyteLite.app.ico'

# Профили CPUOC (PL1/PL2) для поддерживаемых моделей.
$profileDir = Join-Path $src 'profiles'
if (Test-Path $profileDir) {
    foreach ($profile in Get-ChildItem -Path $profileDir -Filter '*.xml' | Sort-Object Name) {
        $compilerArgs += '/resource:' + $profile.FullName + ',GigabyteLite.Profiles.' + $profile.Name
    }
}

$compilerArgs += $sources

Write-Host 'Компиляция GigabyteLite.exe...' -ForegroundColor Cyan
& $tools @compilerArgs
if ($LASTEXITCODE -ne 0) { throw "Компиляция завершилась с кодом $LASTEXITCODE" }

$file = Get-Item $outExe
$hash = (Get-FileHash $outExe -Algorithm SHA256).Hash

# ---------- Установщик ----------
$setupSrc = Join-Path $root 'setup'
if (Test-Path $setupSrc) {
    $setupSources = Get-ChildItem -Path $setupSrc -Filter '*.cs' | Sort-Object Name | Select-Object -ExpandProperty FullName
    if ($setupSources.Count -eq 0) { throw 'В папке setup нет исходников установщика.' }

    # Общие с приложением исходники: allowlist моделей и управление GCC.
    $setupSources += @(
        (Join-Path $src 'GccManager.cs'),
        (Join-Path $src 'ModelCatalog.cs'),
        (Join-Path $src 'Localization.cs'),
        (Join-Path $src 'Logger.cs')
    )

    $setupExe = Join-Path $dist 'GigabyteLiteSetup.exe'
    $setupArgs = @(
        '/nologo',
        '/target:winexe',
        '/platform:anycpu',
        '/optimize+',
        '/debug-',
        '/langversion:latest',
        '/codepage:65001',
        ('/win32icon:' + $iconPath),
        ('/win32manifest:' + (Join-Path $setupSrc 'app.manifest')),
        ('/out:' + $setupExe),
        ('/resource:' + $outExe + ',GigabyteLiteSetup.Payload.exe')
    )
    foreach ($ref in $refs) { $setupArgs += '/r:' + $ref }
    $setupArgs += $setupSources

    Write-Host 'Компиляция GigabyteLiteSetup.exe...' -ForegroundColor Cyan
    & $tools @setupArgs
    if ($LASTEXITCODE -ne 0) { throw "Сборка установщика завершилась с кодом $LASTEXITCODE" }

    $setupFile = Get-Item $setupExe
    $setupHash = (Get-FileHash $setupExe -Algorithm SHA256).Hash
}

Write-Host ''
Write-Host ('Готово: ' + $file.FullName) -ForegroundColor Green
Write-Host ('Размер: ' + [Math]::Round($file.Length / 1KB, 1) + ' КБ')
Write-Host ('SHA256: ' + $hash)
if ($null -ne $setupFile) {
    Write-Host ('Установщик: ' + $setupFile.FullName) -ForegroundColor Green
    Write-Host ('Размер: ' + [Math]::Round($setupFile.Length / 1KB, 1) + ' КБ')
    Write-Host ('SHA256: ' + $setupHash)
}
