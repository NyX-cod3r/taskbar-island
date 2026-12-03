<#
  Control for spike3: does DWM blur behind an ordinary app window?

  spike3 found a perfectly flat backdrop (stddev 0.0) behind every window we
  created, even with Transparency effects switched on. Two explanations stay
  open: this machine/build does not blur at all, or something about the
  spike window's style (topmost popup, no region, WS_EX_NOREDIRECTIONBITMAP)
  stops DWM sampling what is behind it.

  So: put the same `DWMWA_SYSTEMBACKDROP_TYPE` attribute on Notepad - a
  normal, redirected, non-topmost app window - and measure the same
  statistic. Notepad over the terminal's text: a real blur scores a high
  stddev, a flat fill scores ~0.

  Notepad is launched, styled, measured and closed; nothing is left running.

  .EXAMPLE
  powershell -File tools\spike-acrylic\control-notepad.ps1
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$out = Join-Path $repoRoot 'target\soak\acrylic3'
New-Item -ItemType Directory -Force -Path $out | Out-Null
if (-not ('NpCtl' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class NpCtl {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr ctx);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls, string title);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("dwmapi.dll")] public static extern int DwmSetWindowAttribute(IntPtr h, uint attr, ref int val, uint size);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
}
'@
}
[NpCtl]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null
Add-Type -AssemblyName System.Drawing

$npPath = Join-Path $env:SystemRoot 'System32\notepad.exe'
if (-not (Test-Path $npPath)) { $npPath = 'notepad.exe' }
$np = Start-Process $npPath -PassThru
Start-Sleep -Milliseconds 1200
$np.Refresh()
$hwnd = [NpCtl]::FindWindowW('Notepad', $null)
if ($hwnd -eq [IntPtr]::Zero) { $hwnd = [IntPtr]$np.MainWindowHandle }
if ($hwnd -eq [IntPtr]::Zero) { Write-Host 'no notepad window'; exit 1 }

# Acrylic (transient) - the same call spike3 made.
$v = 3
[NpCtl]::DwmSetWindowAttribute($hwnd, 38, [ref]$v, 4) | Out-Null
[NpCtl]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 900

$r = [NpCtl]::RECT
[NpCtl]::GetWindowRect($hwnd, [ref]$r) | Out-Null
Write-Host ("notepad rect ({0},{1})-({2},{3})" -f $r.Left, $r.Top, $r.Right, $r.Bottom)

# Capture the middle of Notepad's client area (10 px in from every edge of
# the title bar band included, so we sample where the backdrop shows).
$x = $r.Left + 12
$y = $r.Top + 40
$w = [Math]::Max(40, ($r.Right - $r.Left) - 24)
$h = [Math]::Max(40, ($r.Bottom - $r.Top) - 52)
$bmp = New-Object System.Drawing.Bitmap($w, $h)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($x, $y, 0, 0, $bmp.Size)
$bmp.Save((Join-Path $out 'control-notepad.png'), [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose()

$sum = 0.0; $sum2 = 0.0; $n = 0
for ($py = 0; $py -lt $h; $py += 2) {
    for ($px = 0; $px -lt $w; $px += 2) {
        $c = $bmp.GetPixel($px, $py)
        $lum = 0.299 * $c.R + 0.587 * $c.G + 0.114 * $c.B
        $sum += $lum; $sum2 += $lum * $lum; $n++
    }
}
$mean = $sum / $n
$sd = [Math]::Sqrt([Math]::Max(0, ($sum2 / $n) - ($mean * $mean)))
$c0 = $bmp.GetPixel([int]($w / 2), [int]($h / 2))
Write-Host ("notepad acrylic: mean={0:N1} stddev={1:N1} centre=#{2:X2}{3:X2}{4:X2} (n={5})" `
    -f $mean, $sd, $c0.R, $c0.G, $c0.B, $n)
$bmp.Dispose()

$np.CloseMainWindow() | Out-Null
Start-Sleep -Milliseconds 500
if (-not $np.HasExited) { $np.Kill() }
Write-Host 'notepad closed'
