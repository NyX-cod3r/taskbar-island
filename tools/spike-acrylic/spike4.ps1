<#
  Spike 4: which window style, if any, lets DWM actually blur?

  spike3: every popup variant (topmost, with or without
  WS_EX_NOREDIRECTIONBITMAP, with or without immersive dark) painted a
  perfectly flat backdrop - stddev 0.0 over high-contrast terminal text that
  is genuinely behind the window. Notepad is not installed on this image, so
  the control is built here instead: an ordinary WS_OVERLAPPEDWINDOW - the
  style every normal app uses - with and without WS_EX_TOPMOST.

  The island's card host must stay a topmost popup (that is what keeps it
  above the taskbar), so only `overlapped-topmost` being flat would still
  sink the DWM route; a blur there would make a separate plain glass window
  worth building.

  Each case measures luminance mean/stddev inside the window's client area:
  flat = ~0 stddev, a real blur of the terminal's text = tens.

  Output: target\soak\acrylic4\*.png and a printed table.

  .EXAMPLE
  powershell -File tools\spike-acrylic\spike4.ps1
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$out = Join-Path $repoRoot 'target\soak\acrylic4'
New-Item -ItemType Directory -Force -Path $out | Out-Null
Get-ChildItem $out -Filter '*.png' -ErrorAction SilentlyContinue | Remove-Item -Force
Add-Type -AssemblyName System.Drawing

if (-not ('Spike4' -as [type])) {
    Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Spike4 {
    public delegate IntPtr WndProc(IntPtr h, uint msg, IntPtr w, IntPtr l);
    static WndProc keep;
    static IntPtr Def(IntPtr h, uint m, IntPtr w, IntPtr l) {
        if (m == 0x0014 /* WM_ERASEBKGND */) return (IntPtr)1;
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
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern IntPtr LoadCursorW(IntPtr h, IntPtr id);
    [DllImport("user32.dll")] static extern bool PeekMessageW(out MSG m, IntPtr h, uint min, uint max, uint remove);
    [DllImport("user32.dll")] static extern bool TranslateMessage(ref MSG m);
    [DllImport("user32.dll")] static extern IntPtr DispatchMessageW(ref MSG m);
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, uint attr, ref int val, uint size);

    static Spike4() {
        keep = Def;
        var cls = new WNDCLASSEXW();
        cls.cbSize = (uint)Marshal.SizeOf(typeof(WNDCLASSEXW));
        cls.style = 0x0003;
        cls.lpfnWndProc = Marshal.GetFunctionPointerForDelegate(keep);
        cls.hCursor = LoadCursorW(IntPtr.Zero, (IntPtr)32512);
        cls.lpszClassName = "Spike4";
        RegisterClassExW(ref cls);
    }
    public static IntPtr Create(uint ex, uint style, int x, int y, int w, int h) {
        return CreateWindowExW(ex, "Spike4", "spike4", style, x, y, w, h,
            IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
    }
    public static void Acrylic(IntPtr h)  { int v = 3; DwmSetWindowAttribute(h, 38, ref v, 4); }
    public static void Dark(IntPtr h)     { int v = 1; DwmSetWindowAttribute(h, 20, ref v, 4); }
    public static void None(IntPtr h)     { int v = 1; DwmSetWindowAttribute(h, 38, ref v, 4); }
    public static RECT Rect(IntPtr h) { RECT r; GetWindowRect(h, out r); return r; }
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

$x = 320; $y = 260; $w = 420; $h = 220
$pad = 30
$WS_OVERLAPPEDWINDOW = [uint32]0x00CF0000
$WS_POPUP = [uint32]2147483648   # 0x80000000; the literal parses as Int32
$EX_TOPMOST = [uint32]0x80
$EX_TOOL_NOACT = [uint32](0x08000000 -bor 0x00000008)
$EX_NOREDIR = [uint32]0x00200000

$cases = @(
    @{ name = 'overlapped';         ex = [uint32]0;           style = $WS_OVERLAPPEDWINDOW; acrylic = $true;  dark = $false },
    @{ name = 'overlapped-dark';    ex = [uint32]0;           style = $WS_OVERLAPPEDWINDOW; acrylic = $true;  dark = $true  },
    @{ name = 'overlapped-topmost'; ex = $EX_TOPMOST;         style = $WS_OVERLAPPEDWINDOW; acrylic = $true;  dark = $false },
    @{ name = 'popup-topmost';      ex = ($EX_TOPMOST -bor $EX_TOOL_NOACT); style = $WS_POPUP; acrylic = $true; dark = $false },
    @{ name = 'overlapped-no-acr';  ex = [uint32]0;           style = $WS_OVERLAPPEDWINDOW; acrylic = $false; dark = $false }
)

foreach ($c in $cases) {
    $hwnd = [Spike4]::Create($c.ex, $c.style, $x, $y, $w, $h)
    if ($hwnd -eq [IntPtr]::Zero) { Write-Host ("{0}: create failed" -f $c.name); continue }
    if ($c.acrylic) { [Spike4]::Acrylic($hwnd) } else { [Spike4]::None($hwnd) }
    if ($c.dark) { [Spike4]::Dark($hwnd) }
    [Spike4]::ShowWindow($hwnd, 5) | Out-Null
    [Spike4]::UpdateWindow($hwnd) | Out-Null
    [Spike4]::Pump(800)
    $r = [Spike4]::Rect($hwnd)
    # Sample strictly inside the window so the caption/borders cannot skew it.
    $sx = $r.Left + 14; $sy = $r.Top + 40
    $sw = [Math]::Max(20, ($r.Right - $r.Left) - 28)
    $sh = [Math]::Max(20, ($r.Bottom - $r.Top) - 54)
    $bmp = New-Object System.Drawing.Bitmap($sw, $sh)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($sx, $sy, 0, 0, $bmp.Size)
    $bmp.Save((Join-Path $out "$($c.name).png"), [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose()

    $sum = 0.0; $sum2 = 0.0; $n = 0
    for ($py = 0; $py -lt $sh; $py += 2) {
        for ($px = 0; $px -lt $sw; $px += 2) {
            $c2 = $bmp.GetPixel($px, $py)
            $lum = 0.299 * $c2.R + 0.587 * $c2.G + 0.114 * $c2.B
            $sum += $lum; $sum2 += $lum * $lum; $n++
        }
    }
    $mean = $sum / $n
    $sd = [Math]::Sqrt([Math]::Max(0, ($sum2 / $n) - ($mean * $mean)))
    $mid = $bmp.GetPixel([int]($sw / 2), [int]($sh / 2))
    Write-Host ("{0,-20} mean={1,6:N1} stddev={2,6:N1} centre=#{3:X2}{4:X2}{5:X2} rect=({6},{7})-({8},{9})" `
        -f $c.name, $mean, $sd, $mid.R, $mid.G, $mid.B, $r.Left, $r.Top, $r.Right, $r.Bottom)
    $bmp.Dispose()
    [Spike4]::DestroyWindow($hwnd) | Out-Null
    [Spike4]::Pump(300)
}

Write-Host "shots in $out"
