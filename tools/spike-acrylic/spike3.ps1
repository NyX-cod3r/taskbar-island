<#
  Spike 3: is DWM's backdrop a real acrylic blur, or a flat surface?

  Spike 2 proved the backdrop floods the whole window *rect* (the region is
  ignored) and that, behind a `WS_EX_NOREDIRECTIONBITMAP` window, it came out
  a perfectly flat #D3D3D3 - no trace of the high-contrast terminal text that
  is actually behind it. A flat grey rectangle is not Windows' material, so
  before the island adopts this API the variants below have to be checked
  for a real blur.

  Each case paints over the same terminal text, then we measure the
  luminance standard deviation inside the card: a flat surface scores ~0,
  a real blur of text scores tens. `WindowFromPoint` is reported too, to
  settle why the WinForms host never showed up.

    noredir          WS_EX_NOREDIRECTIONBITMAP + acrylic          (spike 2)
    noredir-dark     + DWMWA_USE_IMMERSIVE_DARK_MODE
    normal           plain redirected window + acrylic
    normal-dark      + immersive dark mode
    normal-dark-erase  immersive dark, WM_ERASEBKGND left to DWM

  Output: target\soak\acrylic3\*.png and a printed table.

  .EXAMPLE
  powershell -File tools\spike-acrylic\spike3.ps1
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$out = Join-Path $repoRoot 'target\soak\acrylic3'
New-Item -ItemType Directory -Force -Path $out | Out-Null
Get-ChildItem $out -Filter '*.png' -ErrorAction SilentlyContinue | Remove-Item -Force

Add-Type -Namespace Win32 -Name Dpi -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr ctx);
'@
[Win32.Dpi]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

if (-not ('Spike3' -as [type])) {
    Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class Spike3 {
    public delegate IntPtr WndProc(IntPtr h, uint msg, IntPtr w, IntPtr l);
    static WndProc keep;
    static bool eraseToDwm;

    public static void SetEraseToDwm(bool v) { eraseToDwm = v; }

    static IntPtr Def(IntPtr h, uint m, IntPtr w, IntPtr l) {
        if (m == 0x0014 /* WM_ERASEBKGND */) return eraseToDwm ? IntPtr.Zero : (IntPtr)1;
        return DefWindowProcW(h, m, w, l);
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct WNDCLASSEXW {
        public uint cbSize, style;
        public IntPtr lpfnWndProc;
        public int cbClsExtra, cbWndExtra;
        public IntPtr hInstance, hIcon, hCursor, hbrBackground;
        [MarshalAs(UnmanagedType.LPWStr)] public string lpszMenuName;
        [MarshalAs(UnmanagedType.LPWStr)] public string lpszClassName;
        public IntPtr hIconSm;
    }
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int x, y; }
    [StructLayout(LayoutKind.Sequential)] public struct MSG {
        public IntPtr hwnd; public uint message; public IntPtr wParam; public IntPtr lParam; public uint time;
        public POINT pt;
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern ushort RegisterClassExW(ref WNDCLASSEXW c);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern IntPtr CreateWindowExW(uint ex, string cls, string name, uint style,
        int x, int y, int w, int h, IntPtr parent, IntPtr menu, IntPtr inst, IntPtr param);
    [DllImport("user32.dll")] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")] public static extern bool UpdateWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool DestroyWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern int SetWindowRgn(IntPtr h, IntPtr rgn, bool redraw);
    [DllImport("gdi32.dll")] static extern IntPtr CreateRoundRectRgn(int l, int t, int r, int b, int ew, int eh);
    [DllImport("user32.dll")] static extern IntPtr LoadCursorW(IntPtr h, IntPtr id);
    [DllImport("user32.dll")] static extern bool PeekMessageW(out MSG m, IntPtr h, uint min, uint max, uint remove);
    [DllImport("user32.dll")] static extern bool TranslateMessage(ref MSG m);
    [DllImport("user32.dll")] static extern IntPtr DispatchMessageW(ref MSG m);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr WindowFromPoint(POINT p);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, uint attr, ref int val, uint size);

    static Spike3() {
        keep = Def;
        var cls = new WNDCLASSEXW();
        cls.cbSize = (uint)Marshal.SizeOf(typeof(WNDCLASSEXW));
        cls.style = 0x0003;
        cls.lpfnWndProc = Marshal.GetFunctionPointerForDelegate(keep);
        cls.hCursor = LoadCursorW(IntPtr.Zero, (IntPtr)32512);
        cls.lpszClassName = "Spike3";
        RegisterClassExW(ref cls);
    }

    public static IntPtr Create(int ex, int style, int x, int y, int w, int h) {
        return CreateWindowExW((uint)ex, "Spike3", "spike3", (uint)style,
            x, y, w, h, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
    }

    public static void Acrylic(IntPtr h)  { int v = 3; DwmSetWindowAttribute(h, 38, ref v, 4); }
    public static void Dark(IntPtr h)     { int v = 1; DwmSetWindowAttribute(h, 20, ref v, 4); }
    public static void Square(IntPtr h)   { SetWindowRgn(h, IntPtr.Zero, true); }

    public static string Describe(int x, int y) {
        IntPtr h = WindowFromPoint(new POINT { x = x, y = y });
        var c = new StringBuilder(256); GetClassName(h, c, 256);
        var t = new StringBuilder(256); GetWindowText(h, t, 256);
        return string.Format("hwnd=0x{0:X} class={1} visible={2} title={3}",
            h.ToInt64(), c, IsWindowVisible(h), t);
    }

    public static void Pump(int ms) {
        DateTime end = DateTime.UtcNow.AddMilliseconds(ms);
        MSG m;
        while (DateTime.UtcNow < end) {
            while (PeekMessageW(out m, IntPtr.Zero, 0, 0, 1)) {
                TranslateMessage(ref m); DispatchMessageW(ref m);
            }
            System.Threading.Thread.Sleep(15);
        }
    }
}
'@
}

$style = [int]0x80000000                        # WS_POPUP
$noredir = 0x80 -bor 0x08000000 -bor 0x00000008 -bor 0x00200000
$normal = 0x80 -bor 0x08000000 -bor 0x00000008

# What is actually on top at the card centre? Settles the host-form question.
Write-Host ("at card centre: {0}" -f [Spike3]::Describe(500, 336))

$cardL = 300; $cardT = 240; $w = 400; $h = 192
$pad = 40
$shotX = $cardL - $pad; $shotY = $cardT - $pad
$shotW = $w + $pad * 2; $shotH = $h + $pad * 2

function Save-Screen([string]$Path) {
    $bmp = New-Object System.Drawing.Bitmap($shotW, $shotH)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($shotX, $shotY, 0, 0, $bmp.Size)
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
}

$cases = @(
    @{ name = 'noredir';          ex = $noredir; dark = $false; erase = $false },
    @{ name = 'noredir-dark';     ex = $noredir; dark = $true;  erase = $false },
    @{ name = 'normal';           ex = $normal;  dark = $false; erase = $false },
    @{ name = 'normal-dark';      ex = $normal;  dark = $true;  erase = $false },
    @{ name = 'normal-dark-erase';ex = $normal;  dark = $true;  erase = $true  }
)

foreach ($c in $cases) {
    [Spike3]::SetEraseToDwm([bool]$c.erase)
    $hwnd = [Spike3]::Create($c.ex, $style, $cardL, $cardT, $w, $h)
    if ($hwnd -eq [IntPtr]::Zero) { Write-Host ("{0}: create failed" -f $c.name); continue }
    [Spike3]::Acrylic($hwnd)
    if ($c.dark) { [Spike3]::Dark($hwnd) }
    [Spike3]::Square($hwnd)                       # no region: the card rect only
    [Spike3]::ShowWindow($hwnd, 5) | Out-Null
    [Spike3]::UpdateWindow($hwnd) | Out-Null
    [Spike3]::Pump(700)
    Save-Screen (Join-Path $out "$($c.name).png")
    [Spike3]::DestroyWindow($hwnd) | Out-Null
    [Spike3]::Pump(250)
    Write-Host ("{0}: captured" -f $c.name)
}

# Flat or blurred? Sample the card interior (excluding a 6 px margin) and
# report the luminance mean/standard deviation. A real acrylic blur of the
# terminal's text has a stddev of tens; a flat surface is ~0-3.
foreach ($c in $cases) {
    $p = Join-Path $out "$($c.name).png"
    if (-not (Test-Path $p)) { continue }
    $bmp = [System.Drawing.Bitmap]::new($p)
    $sum = 0.0; $sum2 = 0.0; $n = 0
    for ($y = $pad + 6; $y -lt $pad + $h - 6; $y += 2) {
        for ($x = $pad + 6; $x -lt $pad + $w - 6; $x += 2) {
            $c2 = $bmp.GetPixel($x, $y)
            $lum = 0.299 * $c2.R + 0.587 * $c2.G + 0.114 * $c2.B
            $sum += $lum; $sum2 += $lum * $lum; $n++
        }
    }
    $mean = $sum / $n
    $var = [Math]::Max(0, ($sum2 / $n) - ($mean * $mean))
    $sd = [Math]::Sqrt($var)
    $centre = $bmp.GetPixel($pad + [int]($w / 2), $pad + [int]($h / 2))
    Write-Host ("{0,-18} mean={1,6:N1}  stddev={2,6:N1}  centre=#{3:X2}{4:X2}{5:X2}" `
        -f $c.name, $mean, $sd, $centre.R, $centre.G, $centre.B)
    $bmp.Dispose()
}

Write-Host "shots in $out"
