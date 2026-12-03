<#
  Spike 2: where does DWM's system backdrop actually paint, and does DWM
  give a region-clipped window its own drop shadow?

  Spike 1 established that `DWMWA_SYSTEMBACKDROP_TYPE = DWMSBT_TRANSIENTWINDOW`
  paints *something* behind a `WS_EX_NOREDIRECTIONBITMAP` window, and that it
  stops at the window rect (the region there was larger than the window, so
  the window rect won). It could not tell us the two things the island needs:

    1. Does the backdrop stop at the window *region* too? The island's card
       host window spans pill + card + shadow halo, so a backdrop that fills
       the window rect would put a glass band across the taskbar, and one
       that fills the region would still put glass in the 44 DIP halo that
       has to stay transparent for our own soft shadow.
    2. Does DWM drop-shadow a window that has a region? The island draws its
       own shadow inside the halo precisely because it believed DWM would
       not. If DWM does shadow a backdrop window, the halo can go.

  Cases (window rect / region / backdrop):

    ref-no-window   none                       - the bare desktop, for diffs
    win-only        card+halo / none    off    - window rect alone
    region-only     card+halo / card     off    - does a DWM shadow appear?
    acrylic-rect    card+halo / card     on     - backdrop vs region
    acrylic-halo    card+halo / card+halo on    - backdrop fills the region?

  Every shot is captured over the same terminal + white-host background, so
  a pixel that differs from `ref-no-window` is a pixel DWM or GDI painted.

  Output: target\soak\acrylic2\*.png, printed bounding boxes.

  .EXAMPLE
  powershell -File tools\spike-acrylic\spike2.ps1
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$out = Join-Path $repoRoot 'target\soak\acrylic2'
New-Item -ItemType Directory -Force -Path $out | Out-Null
Get-ChildItem $out -Filter '*.png' -ErrorAction SilentlyContinue | Remove-Item -Force

Add-Type -Namespace Win32 -Name Dpi -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr ctx);
'@
[Win32.Dpi]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null   # per-monitor v2
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

if (-not ('Spike2' -as [type])) {
    Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Spike2 {
    public delegate IntPtr WndProc(IntPtr h, uint msg, IntPtr w, IntPtr l);
    static WndProc keep;
    static IntPtr Def(IntPtr h, uint m, IntPtr w, IntPtr l) { return DefWindowProcW(h, m, w, l); }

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
    [DllImport("gdi32.dll")] static extern IntPtr CreateRectRgn(int l, int t, int r, int b);
    [DllImport("user32.dll")] static extern IntPtr LoadCursorW(IntPtr h, IntPtr id);
    [DllImport("user32.dll")] static extern bool PeekMessageW(out MSG m, IntPtr h, uint min, uint max, uint remove);
    [DllImport("user32.dll")] static extern bool TranslateMessage(ref MSG m);
    [DllImport("user32.dll")] static extern IntPtr DispatchMessageW(ref MSG m);
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, uint attr, ref int val, uint size);

    static Spike2() {
        keep = Def;
        var cls = new WNDCLASSEXW();
        cls.cbSize = (uint)Marshal.SizeOf(typeof(WNDCLASSEXW));
        cls.style = 0x0003;
        cls.lpfnWndProc = Marshal.GetFunctionPointerForDelegate(keep);
        cls.hCursor = LoadCursorW(IntPtr.Zero, (IntPtr)32512);
        cls.lpszClassName = "Spike2";
        RegisterClassExW(ref cls);
    }

    public static IntPtr Create(int ex, int style, int x, int y, int w, int h) {
        return CreateWindowExW((uint)ex, "Spike2", "spike2", (uint)style,
            x, y, w, h, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
    }

    // region: "card" = the rounded card only, "halo" = card + SHADOW_HALO,
    // "" = no region at all (the window rect is the whole surface).
    public static void SetRegion(IntPtr h, string mode, int l, int t, int r, int b, int halo, int radius) {
        if (mode.Length == 0) { SetWindowRgn(h, IntPtr.Zero, true); return; }
        int x0 = l, y0 = t, x1 = r + 1, y1 = b + 1;
        int rad = radius;
        if (mode == "halo") { x0 -= halo; y0 -= halo; x1 += halo; y1 += halo; rad = radius + halo * 2; }
        IntPtr rg = CreateRoundRectRgn(x0, y0, x1, y1, rad, rad);
        SetWindowRgn(h, rg, true);   // region owned by the window on success
    }

    public static void Acrylic(IntPtr h)  { int v = 3; DwmSetWindowAttribute(h, 38, ref v, 4); }
    public static void NoBackdrop(IntPtr h) { int v = 1; DwmSetWindowAttribute(h, 38, ref v, 4); }
    public static RECT Rect(IntPtr h) { RECT r; GetWindowRect(h, out r); return r; }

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

# ---- background: a white host behind the card, so "readable through it?"
#      and "is the tint light or dark" are both answerable ---------------
$form = New-Object System.Windows.Forms.Form
$form.Text = 'spike2 host'
$form.StartPosition = 'Manual'
$form.Location = New-Object System.Drawing.Point(160, 150)
$form.Size = New-Object System.Drawing.Size(700, 460)
$form.FormBorderStyle = 'None'
$form.TopMost = $true
$label = New-Object System.Windows.Forms.Label
$label.Dock = 'Fill'
$label.BackColor = [System.Drawing.Color]::White
$label.ForeColor = [System.Drawing.Color]::Black
$label.Font = New-Object System.Drawing.Font('Consolas', 24, [System.Drawing.FontStyle]::Bold)
$label.Text = ("SECRET TEXT BEHIND`r`n" * 12)
$form.Controls.Add($label)
$form.Show()
[System.Windows.Forms.Application]::DoEvents()
# Pump so the host actually paints before the first capture.
[Spike2]::Pump(500)

$pad = 60
$cardL = 300; $cardT = 240; $cardR = $cardL + 400; $cardB = $cardT + 192
$halo = 44; $radius = 8
$shotX = $cardL - $pad; $shotY = $cardT - $pad
$shotW = 400 + $pad * 2; $shotH = 192 + $pad * 2

function Save-Screen([string]$Path) {
    $bmp = New-Object System.Drawing.Bitmap($shotW, $shotH)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($shotX, $shotY, 0, 0, $bmp.Size)
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
}

$style = [int]0x80000000                       # WS_POPUP
$noredir = 0x80 -bor 0x08000000 -bor 0x00000008 -bor 0x00200000

$cases = @(
    @{ name = 'ref-no-window'; win = $null; region = '';      acrylic = $false },
    # window rect = card + halo, no region: the window rect alone.
    @{ name = 'win-only';      win = @(($cardL - $halo), ($cardT - $halo), (400 + $halo * 2), (192 + $halo * 2)); region = ''; acrylic = $false },
    # same rect, region = card: does DWM drop-shadow the region?
    @{ name = 'region-only';   win = @(($cardL - $halo), ($cardT - $halo), (400 + $halo * 2), (192 + $halo * 2)); region = 'card'; acrylic = $false },
    # backdrop vs region: painted bbox must be the card, not the rect.
    @{ name = 'acrylic-rect';  win = @(($cardL - $halo), ($cardT - $halo), (400 + $halo * 2), (192 + $halo * 2)); region = 'card'; acrylic = $true },
    # backdrop with the halo in the region: glass in the halo?
    @{ name = 'acrylic-halo';  win = @(($cardL - $halo), ($cardT - $halo), (400 + $halo * 2), (192 + $halo * 2)); region = 'halo'; acrylic = $true }
)

foreach ($c in $cases) {
    if ($null -eq $c.win) {
        Save-Screen (Join-Path $out "$($c.name).png")
        Write-Host "$($c.name): captured (no window)"
        continue
    }
    $h = [Spike2]::Create($noredir, $style, $c.win[0], $c.win[1], $c.win[2], $c.win[3])
    if ($h -eq [IntPtr]::Zero) { Write-Host "$($c.name): CreateWindowExW failed"; continue }
    if ($c.acrylic) { [Spike2]::Acrylic($h) } else { [Spike2]::NoBackdrop($h) }
    [Spike2]::SetRegion($h, $c.region, $cardL, $cardT, $cardR, $cardB, $halo, $radius)
    [Spike2]::ShowWindow($h, 5) | Out-Null
    [Spike2]::UpdateWindow($h) | Out-Null
    [Spike2]::Pump(700)
    $r = [Spike2]::Rect($h)
    Save-Screen (Join-Path $out "$($c.name).png")
    Write-Host ("{0}: window rect ({1},{2})-({3},{4})" -f $c.name, $r.Left, $r.Top, $r.Right, $r.Bottom)
    [Spike2]::DestroyWindow($h) | Out-Null
    [Spike2]::Pump(250)
}

$form.Close()
Write-Host "shots in $out"
