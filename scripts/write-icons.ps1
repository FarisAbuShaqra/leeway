# Draws the Leeway tray mark into the PNG and ICO files Tauri bundles.
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$out = Join-Path $root "src-tauri\icons"
New-Item -ItemType Directory -Force -Path $out | Out-Null

function New-Meter([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap $size, $size
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.Clear([System.Drawing.Color]::FromArgb(255, 20, 22, 26))
    $pad = [Math]::Max(2, [int]($size * 0.16))
    $y = [int]($size * 0.42)
    $h = [Math]::Max(3, [int]($size * 0.16))
    $w = $size - (2 * $pad)
    $track = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 58, 56, 52))
    $g.FillRectangle($track, $pad, $y, $w, $h)
    $fillW = [int]($w * 0.28)
    $fill = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 210, 123, 104))
    $g.FillRectangle($fill, $pad, $y, $fillW, $h)
    $capW = [Math]::Max(2, [int]($size * 0.08))
    $cap = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 125, 186, 154))
    $g.FillRectangle($cap, $pad + $w - $capW, $y, $capW, $h)
    $g.Dispose()
    $track.Dispose()
    $fill.Dispose()
    $cap.Dispose()
    return $bmp
}

function Save-Png($bmp, [string]$path) {
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
}

$png32 = New-Meter 32
$png128 = New-Meter 128
$png256 = New-Meter 256
Save-Png $png32 (Join-Path $out "32x32.png")
Save-Png $png128 (Join-Path $out "128x128.png")
Save-Png $png256 (Join-Path $out "128x128@2x.png")

# Read the files back. A byte[] that has passed through a hashtable is easy
# for Windows PowerShell 5.1 to unroll, and BinaryWriter then writes one byte.
$images = @(
    [pscustomobject]@{ Size = 32; Bytes = [System.IO.File]::ReadAllBytes((Join-Path $out "32x32.png")) },
    [pscustomobject]@{ Size = 128; Bytes = [System.IO.File]::ReadAllBytes((Join-Path $out "128x128.png")) },
    [pscustomobject]@{ Size = 256; Bytes = [System.IO.File]::ReadAllBytes((Join-Path $out "128x128@2x.png")) }
)

$png32.Dispose()
$png128.Dispose()
$png256.Dispose()

# Vista ICO: each entry stores a PNG.
$ms = New-Object System.IO.MemoryStream
$bw = New-Object System.IO.BinaryWriter $ms
$bw.Write([UInt16]0)
$bw.Write([UInt16]1)
$bw.Write([UInt16]$images.Count)
$offset = 6 + (16 * $images.Count)
foreach ($image in $images) {
    $dim = if ($image.Size -ge 256) { 0 } else { [byte]$image.Size }
    $bw.Write([byte]$dim)
    $bw.Write([byte]$dim)
    $bw.Write([byte]0)
    $bw.Write([byte]0)
    $bw.Write([UInt16]1)
    $bw.Write([UInt16]32)
    $bw.Write([UInt32]$image.Bytes.Length)
    $bw.Write([UInt32]$offset)
    $offset += $image.Bytes.Length
}
foreach ($image in $images) {
    # BinaryWriter.Write(byte[]) binds to Write(bool) after a hashtable
    # round-trip in Windows PowerShell 5.1, which stores a single 0x01.
    $payload = [byte[]]$image.Bytes
    $bw.BaseStream.Write($payload, 0, $payload.Length)
}
$bw.Flush()
[System.IO.File]::WriteAllBytes((Join-Path $out "icon.ico"), $ms.ToArray())
$bw.Dispose()
$ms.Dispose()
$icoPath = Join-Path $out "icon.ico"
$ico = [System.IO.File]::ReadAllBytes($icoPath)
$expected = 6 + (16 * $images.Count)
foreach ($image in $images) { $expected += $image.Bytes.Length }
if ($ico.Length -ne $expected) {
    throw "icon.ico is $($ico.Length) bytes; expected $expected"
}
$payloadStart = 6 + (16 * $images.Count)
if ($ico[$payloadStart] -ne 0x89 -or $ico[$payloadStart + 1] -ne 0x50) {
    throw "icon.ico payload is not a PNG"
}
foreach ($pair in @(
    @{ Path = "32x32.png"; Size = 32 },
    @{ Path = "128x128.png"; Size = 128 },
    @{ Path = "128x128@2x.png"; Size = 256 }
)) {
    $check = New-Object System.Drawing.Bitmap (Join-Path $out $pair.Path)
    $ok = $check.Width -eq $pair.Size -and $check.Height -eq $pair.Size
    $check.Dispose()
    if (-not $ok) { throw "$($pair.Path) is not $($pair.Size)x$($pair.Size)" }
}
Write-Output "wrote icons to $out ($expected bytes)"
