<#
  Diff the spike2 shots against `ref-no-window` (the bare background) and
  report, in screen coordinates, exactly where DWM painted.

  Three questions get answered by the numbers:
    - painted bbox == card rect          -> backdrop stops at the region
    - painted bbox == window rect        -> backdrop floods the window rect
    - pixels darkened in the halo band   -> DWM draws its own drop shadow,
                                            so the island's 44 DIP halo and
                                            hand-drawn shadow are unnecessary
                                              there

  .EXAMPLE
  powershell -File tools\spike-acrylic\compare2.ps1
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$dir = Join-Path $repoRoot 'target\soak\acrylic2'
Add-Type -AssemblyName System.Drawing

$originX = 300 - 60     # shot origin, screen pixels
$originY = 240 - 60
$card = @{ l = 300; t = 240; r = 700; b = 432 }
$win = @{ l = 256; t = 196; r = 744; b = 476 }      # card + 44 halo

function Load([string]$n) { [System.Drawing.Bitmap]::new((Join-Path $dir "$n.png")) }

# GetPixel costs ~100 us of PowerShell overhead per call; with 160k pixels
# per shot and five shots that is minutes. LockBits gives the whole frame as
# one byte[] and the diff runs in plain arithmetic.
function Get-Pixels([System.Drawing.Bitmap]$bmp) {
    $rect = [System.Drawing.Rectangle]::new(0, 0, $bmp.Width, $bmp.Height)
    $data = $bmp.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::ReadOnly,
        [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    try {
        $n = $data.Stride * $bmp.Height
        $buf = [byte[]]::new($n)
        [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $buf, 0, $n)
        return ,@($buf, $data.Stride)
    } finally { $bmp.UnlockBits($data) }
}

$ref = Load 'ref-no-window'
$w = $ref.Width; $h = $ref.Height
$refPx = Get-Pixels $ref
$refBuf = $refPx[0]; $refStride = $refPx[1]
Write-Host ("shot {0}x{1} at screen ({2},{3}); card ({4},{5})-({6},{7}); window rect ({8},{9})-({10},{11})" `
    -f $w, $h, $originX, $originY, $card.l, $card.t, $card.r, $card.b, $win.l, $win.t, $win.r, $win.b)

foreach ($name in 'win-only', 'region-only', 'acrylic-rect', 'acrylic-halo') {
    $p = Join-Path $dir "$name.png"
    if (-not (Test-Path $p)) { Write-Host ("{0}: missing" -f $name); continue }
    $bmp = Load $name
    $px = Get-Pixels $bmp
    $buf = $px[0]; $stride = $px[1]
    $minX = $w; $maxX = -1; $minY = $h; $maxY = -1; $n = 0
    $haloDark = 0; $haloLit = 0
    for ($y = 0; $y -lt $h; $y++) {
        $row = $y * $stride
        $refRow = $y * $refStride
        for ($x = 0; $x -lt $w; $x++) {
            $i = $row + $x * 4
            $j = $refRow + $x * 4
            $dr = [Math]::Abs($buf[$i + 2] - $refBuf[$j + 2])
            $dg = [Math]::Abs($buf[$i + 1] - $refBuf[$j + 1])
            $db = [Math]::Abs($buf[$i] - $refBuf[$j])
            if (($dr + $dg + $db) -le 24) { continue }
            $n++
            if ($x -lt $minX) { $minX = $x }
            if ($x -gt $maxX) { $maxX = $x }
            if ($y -lt $minY) { $minY = $y }
            if ($y -gt $maxY) { $maxY = $y }
            # Inside the halo band but outside the card?
            $sx = $x + $originX; $sy = $y + $originY
            $inWin = $sx -ge $win.l -and $sx -lt $win.r -and $sy -ge $win.t -and $sy -lt $win.b
            $inCard = $sx -ge $card.l -and $sx -lt $card.r -and $sy -ge $card.t -and $sy -lt $card.b
            if ($inWin -and -not $inCard) {
                $lum = ($refBuf[$j + 2] + $refBuf[$j + 1] + $refBuf[$j]) / 3.0
                $lum2 = ($buf[$i + 2] + $buf[$i + 1] + $buf[$i]) / 3.0
                if ($lum2 -lt $lum - 6) { $haloDark++ } elseif ($lum2 -gt $lum + 6) { $haloLit++ }
            }
        }
    }
    if ($n -eq 0) {
        Write-Host ("{0}: nothing painted (identical to the bare background)" -f $name)
        continue
    }
    $sx0 = $minX + $originX; $sy0 = $minY + $originY
    $sx1 = $maxX + $originX; $sy1 = $maxY + $originY
    Write-Host ("{0}: {1} px, painted bbox ({2},{3})-({4},{5})  = {6}x{7}" `
        -f $name, $n, $sx0, $sy0, $sx1, $sy1, ($sx1 - $sx0 + 1), ($sy1 - $sy0 + 1))
    Write-Host ("    halo band: {0} px darker (a DWM shadow), {1} px lighter (glass)" `
        -f $haloDark, $haloLit)
    $bmp.Dispose()
}

# Tint probes: card centre, 20 px outside the card's left edge (halo band),
# and a corner of the shot that is outside every rect.
foreach ($name in 'acrylic-rect', 'acrylic-halo') {
    $p = Join-Path $dir "$name.png"
    if (-not (Test-Path $p)) { continue }
    $bmp = Load $name
    $pts = @(
        @{ n = 'centre'; x = 60 + 200; y = 60 + 96 },
        @{ n = 'halo-20'; x = 60 - 20; y = 60 + 96 },
        @{ n = 'outside'; x = 2; y = 2 }
    )
    $parts = $pts | ForEach-Object {
        $c = $bmp.GetPixel($_.x, $_.y)
        "{0}=#{1:X2}{2:X2}{3:X2}" -f $_.n, $c.R, $c.G, $c.B
    }
    Write-Host ("{0}: {1}" -f $name, ($parts -join '  '))
    $bmp.Dispose()
}

$ref.Dispose()
