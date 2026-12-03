<#
  Compare the acrylic spike shots pixel-by-pixel.

  The question the spike has to answer is not "did the API return S_OK" but
  "where, and how much, did DWM actually paint behind the island's window
  shape". So: diff each variant against `noredir-baseline` (which paints
  nothing and therefore shows the desktop straight through), report the
  bounding box of every differing pixel, and sample a few probe points.

  A backdrop that stops at the card rect is what we want: the 44 DIP halo
  band around it has to stay transparent or the card gets a grey square
  halo. A backdrop that fills the whole region would be a bug.

  .EXAMPLE
  powershell -File tools\spike-acrylic\compare.ps1
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$dir = Join-Path $repoRoot 'target\soak\acrylic'
Add-Type -AssemblyName System.Drawing

function Load-Bmp([string]$Path) { [System.Drawing.Bitmap]::new($Path) }

$base = Load-Bmp (Join-Path $dir 'noredir-baseline.png')
$w = $base.Width
$h = $base.Height
Write-Host ("shot {0}x{1}  (card 400x192 at screen 300,240; pad 52; halo 44)" -f $w, $h)

# Every variant is captured over the same background, so a pixel that moved
# away from the baseline is a pixel DWM painted.
Get-ChildItem $dir -Filter '*.png' | Where-Object { $_.Name -ne 'noredir-baseline.png' } |
    ForEach-Object {
        $bmp = Load-Bmp $_.FullName
        if ($bmp.Width -ne $w -or $bmp.Height -ne $h) {
            Write-Host ("{0}: size {1}x{2} differs - skipped" -f $_.Name, $bmp.Width, $bmp.Height)
            $bmp.Dispose()
            return
        }
        $minX = $w; $maxX = -1; $minY = $h; $maxY = -1; $n = 0
        # Sample every 2nd pixel: the diff is a solid region, and this keeps
        # the loop to ~80k compares per shot instead of 160k*160k.
        for ($y = 0; $y -lt $h; $y += 2) {
            for ($x = 0; $x -lt $w; $x += 2) {
                $a = $base.GetPixel($x, $y)
                $b = $bmp.GetPixel($x, $y)
                $d = [Math]::Abs($a.R - $b.R) + [Math]::Abs($a.G - $b.G) + [Math]::Abs($a.B - $b.B)
                if ($d -gt 24) {
                    $n++
                    if ($x -lt $minX) { $minX = $x }
                    if ($x -gt $maxX) { $maxX = $x }
                    if ($y -lt $minY) { $minY = $y }
                    if ($y -gt $maxY) { $maxY = $y }
                }
            }
        }
        if ($n -eq 0) {
            Write-Host ("{0}: identical to baseline (nothing painted)" -f $_.Name)
        } else {
            # Image space -> screen space: shot origin is (card - pad).
            $sx = $minX + 300 - 52
            $sy = $minY + 240 - 52
            $ex = $maxX + 300 - 52
            $ey = $maxY + 240 - 52
            Write-Host ("{0}: {1} sampled px differ, screen bbox ({2},{3})-({4},{5})" `
                -f $_.Name, $n, $sx, $sy, $ex, $ey)
            Write-Host ("    size {0}x{1}   (card is 400x192 at 300,240; region incl. halo is 488x280 at 256,196)" `
                -f ($ex - $sx + 1), ($ey - $sy + 1))
        }
        $bmp.Dispose()
    }

# Probe the tint: centre of the card, the halo band just outside the card,
# and far outside the region.
$shots = 'noredir-acrylic.png', 'normal-acrylic.png', 'noredir-frame-acrylic.png'
foreach ($s in $shots) {
    $p = Join-Path $dir $s
    if (-not (Test-Path $p)) { continue }
    $bmp = Load-Bmp $p
    $pts = @(
        @{ n = 'centre'; x = 52 + 200; y = 52 + 96 },
        @{ n = 'halo+20'; x = 52 - 20; y = 52 + 96 },
        @{ n = 'outside'; x = 4; y = 4 }
    )
    $parts = $pts | ForEach-Object {
        $c = $bmp.GetPixel($_.x, $_.y)
        "{0}=#{1:X2}{2:X2}{3:X2}" -f $_.n, $c.R, $c.G, $c.B
    }
    Write-Host ("{0}: {1}" -f $s, ($parts -join '  '))
    $bmp.Dispose()
}

$base.Dispose()
