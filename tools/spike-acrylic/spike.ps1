<#
  Spike: can DWM put a blur/acrylic behind the island's *card* window shape?

  The card window is a WS_POPUP with WS_EX_NOREDIRECTBITMAP and a window
  region (rounded card + a 44 DIP shadow halo). v0.13 has to honour Windows'
  Transparency effects the way Windows itself does - solid when it is off,
  glass when it is on - so the question is whether any DWM backdrop actually
  composites behind *that* window, or only behind ordinary redirected ones.

  Each variant is created over a text-filled host window and screenshotted,
  so "can you read SECRET through it" is answered by looking, not by API
  return codes (every call below returns S_OK on Windows 11 regardless).

  Variants
    noredir-baseline      the island's window shape, no backdrop at all
    noredir-acrylic       + DWMWA_SYSTEMBACKDROP_TYPE = DWMSBT_TRANSIENTWINDOW
    noredir-blurbehind    + DwmEnableBlurBehindWindow(DWMWBM_BLURBEHIND, rgn)
    noredir-frame-acrylic + DwmExtendFrameIntoClientArea(-1) + acrylic
    normal-acrylic        control: ordinary WS_POPUP + frame + acrylic

  Output: target\soak\acrylic\*.png (BMP-free, GDI+ PNG via PowerShell).

  .EXAMPLE
  powershell -File tools\spike-acrylic\spike.ps1
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$out = Join-Path $repoRoot 'target\soak\acrylic'
New-Item -ItemType Directory -Force -Path $out | Out-Null

Add-Type -Namespace Win32 -Name Dpi -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr ctx);
'@
[Win32.Dpi]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null   # per-monitor v2
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

# ---- raw Win32 for the test windows ---------------------------------------
if (-not ('SpikeWin' -as [type])) {
    Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class SpikeWin {
    public delegate IntPtr WndProc(IntPtr h, uint msg, IntPtr w, IntPtr l);
    static WndProc keep;                       // rooted: must not be collected
    static IntPtr Def(IntPtr h, uint m, IntPtr w, IntPtr l) {
        if (m == 0x0014 /* WM_ERASEBKGND */) return (IntPtr)1;  // "erased": DWM owns it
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
    [StructLayout(LayoutKind.Sequential)] public struct MARGINS { public int cxLeftWidth, cxRightWidth, cyTopHeight, cyBottomHeight; }
    [StructLayout(LayoutKind.Sequential)] public struct DWM_BLURBEHIND {
        public uint dwFlags; public int fEnable; public IntPtr hRgnBlur; public int fTransitionOnMaximized;
    }
    [StructLayout(LayoutKind.Sequential)] public struct MSG {
        public IntPtr hwnd; public uint message; public IntPtr wParam; public IntPtr lParam; public uint time;
        public POINT pt;
    }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int x, y; }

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
    [DllImport("user32.dll")] public static extern int SetWindowRgn(IntPtr h, IntPtr rgn, bool redraw);
    [DllImport("gdi32.dll")] static extern IntPtr CreateRoundRectRgn(int l, int t, int r, int b, int ew, int eh);
    [DllImport("user32.dll")] static extern bool PeekMessageW(out MSG m, IntPtr h, uint min, uint max, uint remove);
    [DllImport("user32.dll")] static extern bool TranslateMessage(ref MSG m);
    [DllImport("user32.dll")] static extern IntPtr DispatchMessageW(ref MSG m);
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, uint attr, ref int val, uint size);
    [DllImport("dwmapi.dll")] static extern int DwmExtendFrameIntoClientArea(IntPtr h, ref MARGINS m);
    [DllImport("dwmapi.dll")] static extern int DwmEnableBlurBehindWindow(IntPtr h, ref DWM_BLURBEHIND b);

    static SpikeWin() {
        keep = Def;
        var cls = new WNDCLASSEXW();
        cls.cbSize = (uint)Marshal.SizeOf(typeof(WNDCLASSEXW));
        cls.style = 0x0003;                                  // CS_HREDRAW | CS_VREDRAW
        cls.lpfnWndProc = Marshal.GetFunctionPointerForDelegate(keep);
        cls.hCursor = LoadCursorW(IntPtr.Zero, (IntPtr)32512);
        cls.lpszClassName = "SpikeAcrylic";
        RegisterClassExW(ref cls);
    }
    [DllImport("user32.dll")] static extern IntPtr LoadCursorW(IntPtr h, IntPtr id);

    // style/ex: exactly the island card window's, so the region and the
    // NOREDIRECTBITMAP flag match what src/window.rs creates.
    public static IntPtr Create(int ex, int style, int x, int y, int w, int h) {
        return CreateWindowExW((uint)ex, "SpikeAcrylic", "spike", (uint)style,
            x, y, w, h, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
    }

    // The island's own region maths: card + SHADOW_HALO(44 DIP) with the
    // radius blown up by the halo, so the shape on screen matches.
    public static void SetCardRegion(IntPtr h, int l, int t, int r, int b, int halo, int radius) {
        IntPtr rg = CreateRoundRectRgn(l - halo, t - halo, r + halo + 1, b + halo + 1,
            (radius + halo * 2), (radius + halo * 2));
        SetWindowRgn(h, rg, true);                            // region owned by the window
    }

    public static void Acrylic(IntPtr h)  { int v = 3; DwmSetWindowAttribute(h, 38, ref v, 4); } // DWMSBT_TRANSIENTWINDOW
    public static void NoBackdrop(IntPtr h) { int v = 1; DwmSetWindowAttribute(h, 38, ref v, 4); } // DWMSBT_NONE

    public static void BlurBehind(IntPtr h, int l, int t, int r, int b) {
        IntPtr rg = CreateRoundRectRgn(l, t, r + 1, b + 1, 16, 16);
        var bb = new DWM_BLURBEHIND { dwFlags = 1 /* DWMWBM_BLURBEHIND */, fEnable = 1, hRgnBlur = rg };
        DwmEnableBlurBehindWindow(h, ref bb);
    }
    public static void Frame(IntPtr h) {
        var m = new MARGINS { cxLeftWidth = -1, cxRightWidth = -1, cyTopHeight = -1, cyBottomHeight = -1 };
        DwmExtendFrameIntoClientArea(h, ref m);
    }
    public static RECT Rect(IntPtr h) { RECT r; GetWindowRect(h, out r); return r; }
    // Non-blocking pump: DWM needs a chance to compose, but nothing here
    // should ever wait on a message that may never arrive.
    public static void Pump(int ms) {
        DateTime end = DateTime.UtcNow.AddMilliseconds(ms);
        MSG m;
        while (DateTime.UtcNow < end) {
            while (PeekMessageW(out m, IntPtr.Zero, 0, 0, 1 /* PM_REMOVE */)) {
                TranslateMessage(ref m); DispatchMessageW(ref m);
            }
            System.Threading.Thread.Sleep(15);
        }
    }
}
'@
}

# ---- text host: something worth reading through ----------------------------
$form = New-Object System.Windows.Forms.Form
$form.Text = 'spike text host'
$form.StartPosition = 'Manual'
$form.Location = New-Object System.Drawing.Point(120, 120)
$form.Size = New-Object System.Drawing.Size(760, 520)
$form.FormBorderStyle = 'None'
$label = New-Object System.Windows.Forms.Label
$label.Dock = 'Fill'
$label.BackColor = [System.Drawing.Color]::White
$label.ForeColor = [System.Drawing.Color]::Black
$label.Font = New-Object System.Drawing.Font('Consolas', 22, [System.Drawing.FontStyle]::Bold)
$label.Text = ("SECRET TEXT BEHIND`r`n" * 14)
$form.Controls.Add($label)
$form.TopMost = $true          # keep the text host above the console so the
                               # screenshots answer "readable through it?"
$form.Show()
[System.Windows.Forms.Application]::DoEvents()
Start-Sleep -Milliseconds 400
# Diagnostics: where is the host, and is it really on screen?
Write-Host ("host bounds {0} handleCreated={1}" -f $form.Bounds, $form.IsHandleCreated)
$dbg = New-Object System.Drawing.Bitmap([System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Width,
    [System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Height)
$dg = [System.Drawing.Graphics]::FromImage($dbg)
$dg.CopyFromScreen(0, 0, 0, 0, $dbg.Size)
$dbg.Save((Join-Path $out '00-host.png'), [System.Drawing.Imaging.ImageFormat]::Png)
$dg.Dispose(); $dbg.Dispose()

function Save-Screen([string]$Path, [int]$x, [int]$y, [int]$w, [int]$h) {
    $bmp = New-Object System.Drawing.Bitmap($w, $h)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($x, $y, 0, 0, $bmp.Size)
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
}

# Card geometry in screen pixels: 400x192 DIP card at 100 % = 400x192, halo 44.
$cardL = 300; $cardT = 240; $cardR = $cardL + 400; $cardB = $cardT + 192
$halo = 44; $radius = 8

# WS_POPUP | the island's ex-style (TOOLWINDOW|NOACTIVATE|TOPMOST|NOREDIRECTBITMAP)
$style = [int]0x80000000
$noredir = 0x80 -bor 0x08000000 -bor 0x00000008 -bor 0x00200000
$normal  = 0x80 -bor 0x08000000 -bor 0x00000008

$cases = @(
    @{ name = 'noredir-baseline';   ex = $noredir; setup = { param($h) } },
    @{ name = 'noredir-acrylic';    ex = $noredir; setup = { param($h) [SpikeWin]::Acrylic($h) } },
    @{ name = 'noredir-blurbehind'; ex = $noredir; setup = { param($h) [SpikeWin]::BlurBehind($h, 0, 0, 400, 192) } },
    @{ name = 'noredir-frame-acrylic'; ex = $noredir; setup = { param($h) [SpikeWin]::Frame($h); [SpikeWin]::Acrylic($h) } },
    @{ name = 'normal-acrylic';     ex = $normal;  setup = { param($h) [SpikeWin]::Frame($h); [SpikeWin]::Acrylic($h) } }
)

$report = @()
foreach ($c in $cases) {
    $h = [SpikeWin]::Create($c.ex, $style, $cardL, $cardT, 400, 192)
    if ($h -eq [IntPtr]::Zero) { $report += "$($c.name): CreateWindowExW failed"; continue }
    & $c.setup $h
    [SpikeWin]::SetCardRegion($h, $cardL, $cardT, $cardR, $cardB, $halo, $radius)
    [SpikeWin]::ShowWindow($h, 5) | Out-Null    # SW_SHOW
    [SpikeWin]::UpdateWindow($h) | Out-Null
    [SpikeWin]::Pump(700)

    $r = [SpikeWin]::Rect($h)
    $pad = $halo + 8
    Save-Screen -Path (Join-Path $out "$($c.name).png") `
        -x ($r.Left - $pad) -y ($r.Top - $pad) `
        -w (($r.Right - $r.Left) + $pad * 2) -h (($r.Bottom - $r.Top) + $pad * 2)
    $report += "$($c.name): rect ($($r.Left),$($r.Top))-($($r.Right),$($r.Bottom))"
    Write-Host $report[-1]
    [SpikeWin]::DestroyWindow($h) | Out-Null
    [SpikeWin]::Pump(200)
}

$form.Close()
$report | ForEach-Object { Write-Host $_ }
Write-Host "shots in $out"
