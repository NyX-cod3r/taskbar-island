<#
  Live Convert end-to-end: shelf card -> Convert button -> a real recipe tile
  -> the output file on disk.

  Why this exists: `cargo test` proves the registry, the slot layout and the
  queue, but none of them touch the pill, the card window, the hit map, or the
  real ffmpeg sitting next to the installed copy. This drives the *installed*
  island the way a person would and fails unless tests\corpus\photo.png
  appears.

  Each step is screenshotted into target\soak\convert\:
    1. seed shelf.json with exactly one convertible image, so
       window::shelf_convert_paths returns it with no selection;
    2. launch the installed exe with TBI_LOG=1 and walk the pin to Shelf from
       the app's own `activity.show:` lines;
    3. click the pill -> shelf card;
    4. click the Convert button (content right - 18 DIP, content y + 14 DIP);
    5. screenshot the quick grid, then try the page switch (More / Back);
    6. click tile 0 (`image.to.png` for a .jpg) and wait for the file.

  Geometry comes from design.rs and nowhere else. The card host's window
  region is the flyout inflated by SHADOW_HALO on every side, so insetting
  that bounding box by 44 DIP * scale recovers the 400 x 192 flyout the whole
  layout is written against; the recovered size is asserted before anything is
  clicked, because a wrong origin would otherwise silently click the taskbar.

  A failed page switch is not fatal on its own: `choose_tile` ignores every
  tile click while the card is not Choosing, so a stray click either flips the
  page or starts the conversion early -- both end at the same output file.

  Everything is ASCII: Windows PowerShell 5.1 reads a BOM-less script as the
  ANSI code page and a non-ASCII byte inside a string literal can end it.

.EXAMPLE
  powershell -File tools\tests\convert-e2e.ps1

.EXAMPLE
  powershell -File tools\tests\convert-e2e.ps1 -Light -Out target\soak\convert-light
  Same flow in the light theme (the Convert grid is new and had only been seen
  dark); the owner's theme is restored in the finally block either way.
#>
[CmdletBinding()]
param(
    [int]$OpenWaitMs = 900,
    [int]$JobWaitMs = 60000,
    [string]$Out = '',
    # Run the whole flow in the light theme instead of dark, and put the
    # owner's theme back afterwards. The Convert grid is new in v0.13 and had
    # only ever been seen dark, so the light pass is how that surface gets
    # covered; the default run is unchanged.
    [switch]$Light
)

$ErrorActionPreference = 'Stop'

# Any throw below reports its own line: PowerShell otherwise swallows the
# position when the error surfaces after a finally block has run.
trap {
    Write-Host ("ERROR line {0}: {1}" -f $_.InvocationInfo.ScriptLineNumber, $_.Exception.Message)
    break
}
$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not $Out) { $Out = Join-Path $repoRoot 'target\soak\convert' }
# Evidence from a previous run would otherwise sit beside this one's and make a
# failed run look like it captured a shot it never took.
if (Test-Path -Path $Out) {
    Remove-Item -Path (Join-Path $Out '*') -Recurse -Force -ErrorAction SilentlyContinue
}
New-Item -ItemType Directory -Path $Out -Force | Out-Null
New-Item -ItemType Directory -Force -Path $Out | Out-Null

$logPath = Join-Path $env:TEMP 'taskbar-island.log'
$corpus = Join-Path $repoRoot 'tests\corpus'
$source = Join-Path $corpus 'photo.jpg'
$output = Join-Path $corpus 'photo.png'
$shelfPath = Join-Path $env:LOCALAPPDATA 'TaskbarIsland\shelf.json'

$script:fail = New-Object System.Collections.Generic.List[string]
$script:shots = New-Object System.Collections.Generic.List[string]

function Check([string]$Name, [bool]$Ok, [string]$Detail) {
    if ($Ok) {
        Write-Host ("[PASS] {0} - {1}" -f $Name, $Detail)
    } else {
        Write-Host ("[FAIL] {0} - {1}" -f $Name, $Detail)
        $script:fail.Add("$Name - $Detail")
    }
}

# ---- native helpers --------------------------------------------------------
if (-not ('TbiE2e' -as [type])) {
    Add-Type -Namespace Win32 -Name DpiE2e -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr ctx);
'@
    Add-Type @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public class TbiE2e {
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc cb, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, EnumProc cb, IntPtr l);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern IntPtr FindWindowW(string cls, string title);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern int GetWindowRgn(IntPtr h, IntPtr rgn);
    [DllImport("gdi32.dll")] static extern IntPtr CreateRectRgn(int l, int t, int r, int b);
    [DllImport("gdi32.dll")] static extern int GetRegionData(IntPtr rgn, int size, IntPtr data);
    [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr o);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags, uint dx, uint dy, int data, UIntPtr extra);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT p);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint flags);
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] struct RGNDATAHEADER {
        public uint dwSize, iType, nCount, nRgnSize;
        public RECT rcBound;
    }
    [StructLayout(LayoutKind.Sequential)] struct RGNDATA { public RGNDATAHEADER hdr; }

    static IntPtr Match(string cls, bool topOnly) {
        IntPtr found = IntPtr.Zero;
        EnumProc probe = (h, l) => {
            var sb = new StringBuilder(256);
            GetClassNameW(h, sb, 256);
            if (string.Equals(sb.ToString(), cls, StringComparison.OrdinalIgnoreCase) && IsWindowVisible(h)) {
                found = h; return false;
            }
            return true;
        };
        if (topOnly) EnumWindows(probe, IntPtr.Zero);
        else EnumChildWindows(IntPtr.Zero, probe, IntPtr.Zero);
        return found;
    }

    // The island is a WS_CHILD of Shell_TrayWnd, so the top-level pass can
    // miss it depending on shell state; fall back to the child walk.
    public static IntPtr FindByClass(string cls) {
        IntPtr h = Match(cls, true);
        return h != IntPtr.Zero ? h : Match(cls, false);
    }

    // v0.11 Stage A: the pill is a WS_CHILD of Shell_TrayWnd while the
    // top-level window of the same class is the card host - FindByClass
    // returns the host (whose region is empty while the card is closed).
    public static IntPtr FindPill(string cls) {
        IntPtr tb = FindWindowW("Shell_TrayWnd", null);
        if (tb != IntPtr.Zero) {
            IntPtr found = IntPtr.Zero;
            EnumProc probe = (h, l) => {
                var sb = new StringBuilder(256);
                GetClassNameW(h, sb, 256);
                if (string.Equals(sb.ToString(), cls, StringComparison.OrdinalIgnoreCase)) {
                    found = h; return false;
                }
                return true;
            };
            EnumChildWindows(tb, probe, IntPtr.Zero);
            if (found != IntPtr.Zero) return found;
        }
        return FindByClass(cls);
    }

    // Top-level window whose *text* contains $needle. The safe-mode balloon
    // is matched on its text because its class differs between shells, and
    // the notice string is the only place that text exists.
    public static IntPtr ByText(string needle) {
        IntPtr found = IntPtr.Zero;
        EnumProc probe = (h, l) => {
            if (!IsWindowVisible(h)) return true;
            var sb = new StringBuilder(1024);
            GetWindowTextW(h, sb, 1024);
            if (sb.ToString().IndexOf(needle, StringComparison.OrdinalIgnoreCase) >= 0) {
                found = h; return false;
            }
            return true;
        };
        EnumWindows(probe, IntPtr.Zero);
        return found;
    }

    // The window that would actually receive a click at this point, resolved
    // to its root so an internal child still counts as our own window.
    public static IntPtr At(int x, int y) {
        POINT p; p.X = x; p.Y = y;
        IntPtr w = WindowFromPoint(p);
        if (w == IntPtr.Zero) return w;
        IntPtr root = GetAncestor(w, 2 /* GA_ROOT */);
        return root != IntPtr.Zero ? root : w;
    }

    public static string ClassOf(IntPtr h) {
        var sb = new StringBuilder(256);
        GetClassNameW(h, sb, 256);
        return sb.ToString();
    }

    public static string TextOf(IntPtr h) {
        var sb = new StringBuilder(1024);
        GetWindowTextW(h, sb, 1024);
        return sb.ToString();
    }

    public static RECT Rect(IntPtr h) { RECT r; GetWindowRect(h, out r); return r; }

    // Region rects in *window-local* coordinates; the caller shifts them by
    // the window's screen origin.
    public static List<RECT> RegionRects(IntPtr hwnd) {
        var outRects = new List<RECT>();
        if (hwnd == IntPtr.Zero) return outRects;
        IntPtr rgn = CreateRectRgn(0, 0, 0, 0);
        try {
            if (GetWindowRgn(hwnd, rgn) == 0) return outRects;   // NULLREGION
            int size = GetRegionData(rgn, 0, IntPtr.Zero);
            if (size <= 0) return outRects;
            IntPtr buf = Marshal.AllocHGlobal(size);
            try {
                if (GetRegionData(rgn, size, buf) == 0) return outRects;
                int header = Marshal.SizeOf(typeof(RGNDATAHEADER));
                var hdr = (RGNDATA)Marshal.PtrToStructure(buf, typeof(RGNDATA));
                int rectSize = Marshal.SizeOf(typeof(RECT));
                for (int i = 0; i < hdr.hdr.nCount; i++) {
                    IntPtr p = IntPtr.Add(buf, header + i * rectSize);
                    outRects.Add((RECT)Marshal.PtrToStructure(p, typeof(RECT)));
                }
            } finally { Marshal.FreeHGlobal(buf); }
        } finally { DeleteObject(rgn); }
        return outRects;
    }

    // The union of both island windows' regions, in screen coordinates: the
    // pill child's own rounded rect plus the host's card + halo rect.
    public static List<RECT> ScreenRects(IntPtr pill, IntPtr host) {
        var outRects = new List<RECT>();
        AddScreen(outRects, pill);
        if (host != pill) AddScreen(outRects, host);
        return outRects;
    }
    static void AddScreen(List<RECT> outRects, IntPtr hwnd) {
        if (hwnd == IntPtr.Zero) return;
        RECT wr; GetWindowRect(hwnd, out wr);
        foreach (var r in RegionRects(hwnd)) {
            outRects.Add(new RECT {
                Left = wr.Left + r.Left, Top = wr.Top + r.Top,
                Right = wr.Left + r.Right, Bottom = wr.Top + r.Bottom
            });
        }
    }

    public static RECT BBox(List<RECT> rects) {
        var b = new RECT { Left = int.MaxValue, Top = int.MaxValue, Right = int.MinValue, Bottom = int.MinValue };
        foreach (var r in rects) {
            if (r.Left < b.Left) b.Left = r.Left;
            if (r.Top < b.Top) b.Top = r.Top;
            if (r.Right > b.Right) b.Right = r.Right;
            if (r.Bottom > b.Bottom) b.Bottom = r.Bottom;
        }
        return b;
    }

    public static void Click(int x, int y) {
        SetCursorPos(x, y);
        System.Threading.Thread.Sleep(30);
        mouse_event(0x0002, 0, 0, 0, UIntPtr.Zero);   // LEFTDOWN
        System.Threading.Thread.Sleep(30);
        mouse_event(0x0004, 0, 0, 0, UIntPtr.Zero);   // LEFTUP
    }

    // One WM_MOUSEWHEEL posted straight to the island: exactly one message,
    // one notch, no dependence on which window happens to own the focus.
    public static void PostWheel(IntPtr hwnd, int x, int y, int notches) {
        uint lp = (uint)((y & 0xFFFF) << 16) | (uint)(x & 0xFFFF);
        uint wp = (uint)((notches * 120 & 0xFFFF) << 16);
        PostMessage(hwnd, 0x020A /* WM_MOUSEWHEEL */, (IntPtr)wp, (IntPtr)lp);
    }

    // The card's own wnd_proc reads WM_KEYDOWN directly, so no focus dance is
    // needed: posting the real VK_ESCAPE closes whatever is open.
    public static void Escape(IntPtr hwnd) {
        PostMessage(hwnd, 0x100 /* WM_KEYDOWN */, (IntPtr)0x1B /* VK_ESCAPE */, IntPtr.Zero);
    }

    // The island is a WS_CHILD of Shell_TrayWnd and therefore never receives
    // an HWND_BROADCAST; post the theme change to it directly. The handler is
    // `WM_SETTINGCHANGE | WM_THEMECHANGED` -> refresh_theme().
    public static void ThemeChanged(IntPtr hwnd) {
        PostMessage(hwnd, 0x31A /* WM_THEMECHANGED */, IntPtr.Zero, IntPtr.Zero);
    }

    public static void BroadcastSettingChange() {
        IntPtr r;
        SendMessageTimeout((IntPtr)0xffff, 0x1A, IntPtr.Zero, "ImmersiveColorSet", 0x0002, 3000, out r);
        SendMessageTimeout((IntPtr)0xffff, 0x1A, IntPtr.Zero, "WindowsThemeElement", 0x0002, 3000, out r);
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern IntPtr SendMessageTimeout(IntPtr h, uint msg, IntPtr w, string l, uint flags, uint timeout, out IntPtr result);
}
'@
}

# Per-monitor v2 awareness so screen coordinates are physical pixels.
[Win32.DpiE2e]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null

Add-Type -AssemblyName System.Windows.Forms, System.Drawing

# The desktop DC can be briefly unavailable (another process capturing, a
# lock/unlock); a screenshot is evidence, not the thing under test, so retry
# instead of aborting the run over it.
function Save-Screen([string]$Path, [int]$x, [int]$y, [int]$w, [int]$h) {
    for ($attempt = 0; $attempt -lt 5; $attempt++) {
        try {
            $bmp = New-Object System.Drawing.Bitmap($w, $h)
            $g = [System.Drawing.Graphics]::FromImage($bmp)
            $g.CopyFromScreen($x, $y, 0, 0, $bmp.Size)
            $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
            $g.Dispose(); $bmp.Dispose()
            return
        } catch {
            $why = $_.Exception.Message
            Start-Sleep -Milliseconds 400
            if ($attempt -eq 4) {
                Write-Warning ("  screenshot failed after retries: {0} - {1}" -f $Path, $why)
            }
        }
    }
}

# ---- stop the island and seed one convertible image ------------------------
if (-not (Test-Path -Path $source)) { throw "missing corpus input: $source" }
$existing = Get-Process -Name taskbar-island -ErrorAction SilentlyContinue
foreach ($p in $existing) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
if ($existing) { Start-Sleep -Milliseconds 700 }

$shelfBackup = $null
$hadShelf = Test-Path -Path $shelfPath
if ($hadShelf) {
    $shelfBackup = Join-Path $Out 'shelf.json.bak'
    Copy-Item -Path $shelfPath -Destination $shelfBackup -Force
}

# Theme is machine state; whatever -Light does, the owner's value comes back.
$personalize = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$wasSystem = (Get-ItemProperty -Path $personalize -Name SystemUsesLightTheme -ErrorAction SilentlyContinue).SystemUsesLightTheme
$wasApps = (Get-ItemProperty -Path $personalize -Name AppsUseLightTheme -ErrorAction SilentlyContinue).AppsUseLightTheme
if ($Light) { Write-Host "theme at start: SystemUsesLightTheme=$wasSystem AppsUseLightTheme=$wasApps (light pass)" }
# A plain JSON array of paths; ShelfStore::load keeps only what still exists.
'["' + ($source -replace '\\', '\\\\') + '"]' | Set-Content -Path $shelfPath -Encoding ascii
Remove-Item -Path $output -Force -ErrorAction SilentlyContinue

Remove-Item -Path $logPath -ErrorAction SilentlyContinue
$env:TBI_LOG = '1'
$exe = Join-Path $env:LOCALAPPDATA 'Programs\TaskbarIsland\taskbar-island.exe'
if (-not (Test-Path -Path $exe)) { throw "installed exe not found: $exe" }
Start-Process -FilePath $exe

$h = [IntPtr]::Zero
$script:pill = [IntPtr]::Zero
for ($i = 0; $i -lt 40 -and ($h -eq [IntPtr]::Zero -or $script:pill -eq [IntPtr]::Zero); $i++) {
    Start-Sleep -Milliseconds 250
    $h = [TbiE2e]::FindByClass('TaskbarIsland')
    $script:pill = [TbiE2e]::FindPill('TaskbarIsland')
}
if ($h -eq [IntPtr]::Zero) { throw 'pill window did not come up after launch' }
if ($script:pill -eq [IntPtr]::Zero) { $script:pill = $h }
Write-Host ("installed copy: {0}" -f $exe)
Write-Host ("island windows: host {0}, pill {1}" -f $h, $script:pill)

# Flip to light before anything is opened, and give refresh_theme() time to
# land, so every card in this run is drawn light rather than mid-swap.
if ($Light) {
    Set-ItemProperty -Path $personalize -Name SystemUsesLightTheme -Value 1
    Set-ItemProperty -Path $personalize -Name AppsUseLightTheme -Value 1
    [TbiE2e]::BroadcastSettingChange()
    [TbiE2e]::ThemeChanged($h)
    Start-Sleep -Milliseconds 1500
    Write-Host 'switched to light'
}

# ---- pin state, read back from the app's own log --------------------------
function Get-PinLines {
    if (-not (Test-Path -Path $logPath)) { return @() }
    return @(Get-Content -Path $logPath | Where-Object { $_ -like 'activity.show: *' })
}

function Get-Pin {
    $lines = Get-PinLines
    if ($lines.Count -eq 0) { return $null }
    return ($lines[$lines.Count - 1] -replace '^activity\.show: ', '')
}

# Walk to $target one notch at a time, verifying every step against the log.
function Set-Pin([string]$Target) {
    for ($i = 0; $i -lt 8; $i++) {
        $now = Get-Pin
        if ($now -eq $Target) { return $now }
        [TbiE2e]::Escape($h)
        Start-Sleep -Milliseconds 450
        $before = (Get-PinLines).Count
        [TbiE2e]::PostWheel($h, $script:cx, $script:cy, 1)
        for ($w = 0; $w -lt 20; $w++) {
            Start-Sleep -Milliseconds 100
            if ((Get-PinLines).Count -gt $before) { break }
        }
    }
    return (Get-Pin)
}

# ---- geometry -------------------------------------------------------------
function Get-Origin([IntPtr]$hwnd) {
    $r = [TbiE2e]::Rect($hwnd)
    return @($r.Left, $r.Top)
}

# Pill box (screen) and its centre - only ever read with the card closed, so
# the union is exactly the pill.
function Refresh-Pill {
    $rects = [TbiE2e]::ScreenRects($script:pill, $h)
    if ($rects.Count -eq 0) { $script:pillBox = $null; return }
    $b = [TbiE2e]::BBox($rects)
    $script:pillBox = $b
    $script:cx = [int](($b.Left + $b.Right) / 2)
    $script:cy = [int](($b.Top + $b.Bottom) / 2)
}

# The host region is the flyout inflated by SHADOW_HALO (44 DIP) on every
# side. The pill lives *below* the flyout and is 224 DIP wide against the
# halo's 488, so it can push the region's bottom edge past the halo's (it
# measured 7 px lower at 125 %) while the top and both side edges stay the
# halo's. Take the origin from the top-left inset and the size from
# design.rs; the region's width is the assertion that says that top-left
# corner really is the flyout's, because only the halo can reach it.
function Get-FlyRect {
    $rects = [TbiE2e]::RegionRects($h)
    if ($rects.Count -eq 0) { return $null }
    $b = [TbiE2e]::BBox($rects)
    $o = Get-Origin $h
    $halo = [int][Math]::Round(44.0 * $script:scale)
    $left = $o[0] + $b.Left + $halo
    $top = $o[1] + $b.Top + $halo
    $w = [int][Math]::Round(400.0 * $script:scale)
    $hh = [int][Math]::Round(192.0 * $script:scale)
    return @{
        Left = $left; Top = $top; Right = ($left + $w); Bottom = ($top + $hh)
        W = $w; H = $hh
        Span = ($b.Right - $b.Left)
        WantSpan = [int][Math]::Round(488.0 * $script:scale)
    }
}

# The §4 safe-mode notice is a one-shot tray balloon that lands exactly on
# the Convert button. It is a *different window*, so a click that reaches it
# dismisses it and takes the card down with it (a shell window taking
# foreground closes the card, spec 1). Clear it while no card is open: the
# notice fires once per process, so this is the only time it can interfere.
# Clicking it is safe - tray_proc only reacts to button-up/context-menu
# events, and a balloon click arrives as NIN_BALLOONUSERCLICK.
function Clear-Balloon([int]$WaitMs) {
    $deadline = [DateTime]::UtcNow.AddMilliseconds($WaitMs)
    $b = [TbiE2e]::ByText('TranslucentTB')
    while ($b -eq [IntPtr]::Zero -and [DateTime]::UtcNow -lt $deadline) {
        Start-Sleep -Milliseconds 250
        $b = [TbiE2e]::ByText('TranslucentTB')
    }
    if ($b -eq [IntPtr]::Zero) {
        Write-Host '  no safe-mode balloon'
        return $true
    }
    $r = [TbiE2e]::Rect($b)
    Write-Host ("  clearing safe-mode balloon ({0},{1})-({2},{3})" -f `
            $r.Left, $r.Top, $r.Right, $r.Bottom)
    [TbiE2e]::Click([int](($r.Left + $r.Right) / 2), [int](($r.Top + $r.Bottom) / 2))
    for ($w = 0; $w -lt 40; $w++) {
        Start-Sleep -Milliseconds 150
        if ([TbiE2e]::ByText('TranslucentTB') -eq [IntPtr]::Zero) { return $true }
    }
    return $false
}

# Is the card actually open? Not "does our HWND own this point" - the host's
# window rect still spans the flyout area after the card closes, while its
# *region* is only the pill, so WindowFromPoint keeps returning us for a point
# that is really outside every region. The region's span is the truth: 488 DIP
# wide only when the halo (and therefore the card) is there.
function Test-CardOpen {
    $fly = Get-FlyRect
    if ($null -eq $fly) { return $false }
    return ([Math]::Abs($fly.Span - $fly.WantSpan) -le 6)
}

# Reopen the card if something took it down (a tray notice taking foreground
# closes it, spec 1), then make sure it is showing the *requested* view.
# Restoring is not enough on its own: a reopened card always comes back on the
# shelf, so asking for Convert without re-clicking would leave tile 0 pointing
# at the file tile and the next click would open the photo instead of
# converting it.
function Repair-Card([string]$View) {
    for ($t = 0; $t -lt 5; $t++) {
        if (Test-CardOpen) { $script:flyPx = Get-FlyRect }
        else {
            [TbiE2e]::Escape($h)
            Start-Sleep -Milliseconds 300
            [TbiE2e]::Click($script:cx, $script:cy)
            Start-Sleep -Milliseconds $OpenWaitMs
            if (-not (Test-CardOpen)) { continue }
            $script:flyPx = Get-FlyRect
        }
        if ($View -eq 'Shelf') { return $true }
        # On Convert already? The shelf snapshot is the reference: a small
        # delta means we are still looking at the photo.
        $delta = Compare-Tiles $script:shelfTile (Get-TilePixels 0 0)
        if ($delta -ge 40) { return $true }
        $btn = Fly-Point 374.0 22.0
        [TbiE2e]::Click($btn[0], $btn[1])
        Start-Sleep -Milliseconds $OpenWaitMs
        if (-not (Test-CardOpen)) { continue }
        $delta = Compare-Tiles $script:shelfTile (Get-TilePixels 0 0)
        if ($delta -ge 40) { return $true }
    }
    return $false
}

# Screen centre of a DIP offset measured from the flyout's own origin.
function Fly-Point([double]$DipX, [double]$DipY) {
    $ox = $script:flyPx['Left']
    $oy = $script:flyPx['Top']
    $dx = [int][Math]::Round($DipX * $script:scale)
    $dy = [int][Math]::Round($DipY * $script:scale)
    $x = $ox + $dx
    $y = $oy + $dy
    return @($x, $y)
}

# Centre of grid tile (row, col). The grid starts at content.y +
# CONVERT_HEADER_H + CONVERT_STACK_GAP = fly + 44 DIP; tiles are 62.52 DIP
# wide on a 70.52 DIP pitch. Two rows share the 140 DIP grid, so each is
# (140 - 8) / 2 = 66 DIP tall - the quick page of a .jpg always fills two.
function Tile-Centre([int]$Row, [int]$Col) {
    $gx = 47.4 + ($Col * 70.52)
    $gy = 44.0 + ($Row * 74.0)
    return (Fly-Point ($gx + 31.26) ($gy + 33.0))
}

# A single screen pixel as "R,G,B". The shell is identical for both cards, so
# the only thing that tells shelf from convert is the *content*: tile 0 sits
# over the shelved photo (colour bars, bright) and over the first recipe tile
# (flat dark) once the view has switched. Comparing the same points before and
# after a click says which card is up - "a card is open" never could, and a
# miss would otherwise send the tile click into the file tile and open the
# photo instead of converting it.
function Sample-Pixel([int]$x, [int]$y) {
    for ($a = 0; $a -lt 5; $a++) {
        try {
            $bmp = New-Object System.Drawing.Bitmap(1, 1)
            $g = [System.Drawing.Graphics]::FromImage($bmp)
            $g.CopyFromScreen($x, $y, 0, 0, (New-Object System.Drawing.Size(1, 1)))
            $c = $bmp.GetPixel(0, 0)
            $g.Dispose()
            $bmp.Dispose()
            return ("{0},{1},{2}" -f $c.R, $c.G, $c.B)
        } catch {
            Start-Sleep -Milliseconds 300
        }
    }
    return ''
}

function Pixel-Delta([string]$a, [string]$b) {
    if (-not $a -or -not $b) { return 999 }
    $pa = $a.Split(',')
    $pb = $b.Split(',')
    $d = [Math]::Abs([int]$pa[0] - [int]$pb[0])
    $d += [Math]::Abs([int]$pa[1] - [int]$pb[1])
    $d += [Math]::Abs([int]$pa[2] - [int]$pb[2])
    return $d
}

# Snapshot of five points inside tile 0, so the same spots can be compared
# after a click.
function Get-TilePixels([int]$Row, [int]$Col) {
    $c = Tile-Centre $Row $Col
    $got = @()
    foreach ($off in @(@(0, 0), @(-12, -12), @(12, -12), @(-12, 12), @(12, 12))) {
        $x = $c[0] + [int][Math]::Round($off[0] * $script:scale)
        $y = $c[1] + [int][Math]::Round($off[1] * $script:scale)
        $got += (, (Sample-Pixel $x $y))
    }
    return ,$got
}

# Largest per-point change between two snapshots: one dark pixel of the photo
# cannot masquerade as "nothing changed", and a flat swap of photo for recipe
# tile cannot hide behind an average.
function Compare-Tiles($Before, $After) {
    $worst = 0
    for ($i = 0; $i -lt $Before.Count -and $i -lt $After.Count; $i++) {
        $d = Pixel-Delta $Before[$i] $After[$i]
        if ($d -gt $worst) { $worst = $d }
    }
    return $worst
}

function Shot([string]$Name, [int]$Pad) {
    $rects = [TbiE2e]::ScreenRects($script:pill, $h)
    if ($rects.Count -eq 0) { Write-Warning "  skip $Name (empty region)"; return }
    $b = [TbiE2e]::BBox($rects)
    $x = [Math]::Max(0, $b.Left - $Pad)
    $y = [Math]::Max(0, $b.Top - $Pad)
    $w = ($b.Right + $Pad) - $x
    $hh = ($b.Bottom + $Pad) - $y
    $path = Join-Path $Out "$Name.png"
    Save-Screen $path $x $y $w $hh
    $script:shots.Add($path)
    Write-Host ("  {0}: {1}x{2} at ({3},{4})" -f $Name, $w, $hh, $x, $y)
}

# ---- run ------------------------------------------------------------------
$script:scale = 1.0
$script:pillBox = $null
$script:cx = 0
$script:cy = 0
$script:flyPx = $null
$script:shelfTile = $null

# Clear the one-time safe-mode balloon before any card is open, so it can
# never sit between the pointer and the Convert button.
Check 'safe-mode balloon cleared' (Clear-Balloon 10000) 'balloon gone before the card opens'

try {
    $pin = Set-Pin 'Some(Shelf)'
    Check 'pin shelf' ($pin -eq 'Some(Shelf)') "reached $pin"
    Start-Sleep -Milliseconds 300
    Refresh-Pill
    if (-not $script:pillBox) { throw 'pill region is empty - is a taskbar activity live?' }
    Write-Host ("pill box ({0},{1})-({2},{3}) centre {4},{5}" -f `
            $script:pillBox.Left, $script:pillBox.Top, `
            $script:pillBox.Right, $script:pillBox.Bottom, $script:cx, $script:cy)

    # 1. shelf card
    [TbiE2e]::Click($script:cx, $script:cy)
    Start-Sleep -Milliseconds $OpenWaitMs
    Shot '01-shelf-card' 40

    # 2. flyout origin, asserted before anything is clicked against it
    $dpi = [TbiE2e]::GetDpiForWindow($h)
    $script:scale = $dpi / 96.0
    $fly = Get-FlyRect
    if ($null -eq $fly) { throw 'card host has no region - the card never opened' }
    $wantW = [int][Math]::Round(400.0 * $script:scale)
    $wantH = [int][Math]::Round(192.0 * $script:scale)
    Write-Host ("dpi {0} scale {1:N3} flyout {2}x{3} at ({4},{5}) region span {6} (want {7})" -f `
            $dpi, $script:scale, $fly.W, $fly.H, $fly.Left, $fly.Top, $fly.Span, $fly.WantSpan)
    Check 'flyout span' (
        [Math]::Abs($fly.Span - $fly.WantSpan) -le 6
    ) ("measured {0}, want {1} (+/-6)" -f $fly.Span, $fly.WantSpan)
    # Independent check: the card opens centred over the pill, so the two
    # centres must agree even though they were measured from different
    # windows.
    $pillCx = [int](($script:pillBox.Left + $script:pillBox.Right) / 2)
    $flyCx = [int](($fly.Left + $fly.Right) / 2)
    Check 'centred over pill' (
        [Math]::Abs($flyCx - $pillCx) -le 2
    ) ("flyout {0} vs pill {1}" -f $flyCx, $pillCx)
    $script:flyPx = $fly
    # The shelf card is provably up (region) and this is tile 0's appearance
    # while it holds the photo - the reference every later "which view is
    # this?" comparison is made against.
    $script:shelfTile = Get-TilePixels 0 0

    # 3. Convert button: right edge of the content column, 18 DIP in; its
    #    centre is 14 DIP below the content top (toolbar height 28).
    #    The one-shot tray balloons land exactly here and are a *different
    #    window*: a click that reaches one dismisses it and takes the card
    #    down with it. So: prove the card is open from its region, prove the
    #    point is ours from the window under it, clear anything else, and
    #    retry the whole step if the card went down anyway.
    $convertOpen = $false
    for ($g = 0; $g -lt 4; $g++) {
        if (-not (Repair-Card 'Shelf')) { break }
        $btn = Fly-Point 374.0 22.0
        $top = [TbiE2e]::At($btn[0], $btn[1])
        if ($top -ne $h -and $top -ne $script:pill) {
            $r = [TbiE2e]::Rect($top)
            Write-Host ("  overlay at the Convert button: hwnd={0} class='{1}' text='{2}' ({3},{4})-({5},{6})" -f `
                    $top, [TbiE2e]::ClassOf($top), [TbiE2e]::TextOf($top), `
                    $r.Left, $r.Top, $r.Right, $r.Bottom)
            [TbiE2e]::Click([int](($r.Left + $r.Right) / 2), [int](($r.Top + $r.Bottom) / 2))
            Start-Sleep -Milliseconds 700
            continue
        }
        Check ("convert button reachable (try {0})" -f $g) (
            $top -eq $h -or $top -eq $script:pill
        ) ("window at the click point: {0} '{1}'" -f [TbiE2e]::ClassOf($top), [TbiE2e]::TextOf($top))
        # Tile 0 holds the shelved photo right now; the convert view replaces it
        # with the first recipe tile. "A card is open" cannot tell the two
        # apart, and a miss would leave the shelf card up and send the next
        # click into the file tile.
        $before = Get-TilePixels 0 0
        [TbiE2e]::Click($btn[0], $btn[1])
        Start-Sleep -Milliseconds $OpenWaitMs
        if (-not (Test-CardOpen)) {
            Write-Host '  the card went down on the Convert click - reopening'
            continue
        }
        $delta = Compare-Tiles $before (Get-TilePixels 0 0)
        Write-Host ("  tile 0 changed by {0} after the Convert click" -f $delta)
        if ($delta -ge 40) { $convertOpen = $true; break }
        Write-Host '  tile 0 did not change - still on the shelf card, retrying'
    }
    Check 'convert view opened' $convertOpen 'tile 0 swapped from the photo to a recipe tile'
    Shot '02-convert-quick' 40

    # 4. the page switch, then home again. A miss here is survivable: while
    #    the card is not Choosing, choose_tile drops the click, so the worst
    #    case is that the conversion below starts one step earlier.
    if (-not (Repair-Card 'Convert')) { throw 'could not restore the convert view before More' }
    $more = Tile-Centre 1 0
    [TbiE2e]::Click($more[0], $more[1])
    Start-Sleep -Milliseconds 500
    Shot '03-convert-more' 40

    if (-not (Repair-Card 'Convert')) { throw 'could not restore the convert view before Back' }
    $back = Tile-Centre 0 0
    [TbiE2e]::Click($back[0], $back[1])
    Start-Sleep -Milliseconds 500
    Shot '04-convert-back' 40

    # 5. tile 0 of the quick page is the first recipe that reads a .jpg:
    #    registry order puts image.to.jpg first but `reads` excludes it, so
    #    image.to.png wins and writes photo.png beside the input.
    if (-not (Repair-Card 'Convert')) { throw 'could not restore the convert view before the recipe click' }
    $tile0 = Tile-Centre 0 0
    [TbiE2e]::Click($tile0[0], $tile0[1])

    $deadline = [DateTime]::UtcNow.AddMilliseconds($JobWaitMs)
    while (-not (Test-Path -Path $output) -and [DateTime]::UtcNow -lt $deadline) {
        Start-Sleep -Milliseconds 250
    }
    $produced = Test-Path -Path $output
    $size = 0
    if ($produced) { $size = (Get-Item -Path $output).Length }
    Check 'output written' $produced ("{0} ({1} bytes)" -f $output, $size)

    Start-Sleep -Milliseconds 700
    Shot '05-convert-done' 40

    if ($produced) {
        Move-Item -Path $output -Destination (Join-Path $Out 'photo.png') -Force
    }

    # 6. evidence: the whole app log (flyout/foreground/close reasons are in
    #    there, not just the convert lines), kept in the repo.
    if (Test-Path -Path $logPath) {
        Copy-Item -Path $logPath -Destination (Join-Path $Out 'app.log') -Force
        $all = @(Get-Content -Path $logPath)
        $lines = @($all | Where-Object { $_ -like '*convert*' })
        $lines | Out-File -FilePath (Join-Path $Out 'convert.log') -Encoding utf8
        Write-Host ("log lines: {0} total, {1} convert" -f $all.Count, $lines.Count)
        $lines | Select-Object -First 20 | ForEach-Object { Write-Host "    $_" }
    }
}
finally {
    [TbiE2e]::Escape($h)
    Start-Sleep -Milliseconds 450

    # Put the owner's shelf back and restart so the app reloads it.
    if ($hadShelf -and $shelfBackup -and (Test-Path -Path $shelfBackup)) {
        Copy-Item -Path $shelfBackup -Destination $shelfPath -Force
    } else {
        Remove-Item -Path $shelfPath -Force -ErrorAction SilentlyContinue
    }
    Remove-Item -Path (Join-Path $Out 'shelf.json.bak') -Force -ErrorAction SilentlyContinue

    Get-PinLines | Out-File -FilePath (Join-Path $Out 'pins.log') -Encoding utf8
    Remove-Item -Path $logPath -Force -ErrorAction SilentlyContinue

    # Put the owner's theme back before the restart, so the island comes up in
    # it rather than inheriting the light pass.
    if ($Light) {
        if ($null -ne $wasSystem) { Set-ItemProperty -Path $personalize -Name SystemUsesLightTheme -Value $wasSystem }
        if ($null -ne $wasApps) { Set-ItemProperty -Path $personalize -Name AppsUseLightTheme -Value $wasApps }
        [TbiE2e]::BroadcastSettingChange()
        Write-Host ("theme restored: SystemUsesLightTheme={0} AppsUseLightTheme={1}" -f $wasSystem, $wasApps)
    }

    $running = Get-Process -Name taskbar-island -ErrorAction SilentlyContinue
    foreach ($p in $running) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
    if ($running) { Start-Sleep -Milliseconds 700 }
    Start-Process -FilePath $exe
    Write-Host 'island restarted with the original shelf'
}

Write-Host ''
Write-Host ("saved {0} screenshots to {1}" -f $script:shots.Count, $Out)
$script:shots | ForEach-Object { Write-Host "  $_" }
Write-Host ''
if ($script:fail.Count -gt 0) {
    Write-Host ("E2E FAILED: {0} check(s)" -f $script:fail.Count)
    $script:fail | ForEach-Object { Write-Host "  - $_" }
    exit 1
}
Write-Host 'E2E PASS'
exit 0
