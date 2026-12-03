<#
  Flip Windows' "Transparency effects" on, re-run spike3, put it back.

  spike3 measured a perfectly flat backdrop (stddev 0.0) behind every window
  variant, which is what Windows does when `EnableTransparency = 0`: DWM has
  no blur to show, so it paints a flat fallback. If that reading is right,
  turning the setting on must produce a real blur of the terminal text
  behind the card, and the stddev jumps off zero.

  The value is read first and restored in a `finally`, so a failure mid-run
  cannot leave the owner's personalisation setting changed.

  .EXAMPLE
  powershell -File tools\spike-acrylic\with-transparency.ps1
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$name = 'EnableTransparency'

$existed = $false
$was = $null
try {
    $item = Get-ItemProperty -Path $key -Name $name -ErrorAction Stop
    $was = [int]$item.$name
    $existed = $true
} catch {
    Write-Host "EnableTransparency is absent (Windows default applies)"
}

try {
    Write-Host ("EnableTransparency: {0} -> 1" -f $(if ($existed) { $was } else { '<absent>' }))
    Set-ItemProperty -Path $key -Name $name -Value 1 -Type DWord
    # A bare registry write is not how Windows flips this: Settings broadcasts
    # WM_SETTINGCHANGE("ImmersiveColorSet") and DWM only re-evaluates its
    # backdrop policy on that message. Without it the first run measured a
    # backdrop DWM still believed was in "transparency off" mode.
    if (-not ('Cfg' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Cfg {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr SendMessageTimeout(IntPtr h, uint msg, IntPtr w,
        string l, uint flags, uint timeout, out IntPtr result);
}
'@
    }
    $res = [IntPtr]::Zero
    [Cfg]::SendMessageTimeout([IntPtr]0xffff, 0x001A, [IntPtr]::Zero,
        'ImmersiveColorSet', 0x2, 5000, [ref]$res) | Out-Null
    Write-Host "broadcast WM_SETTINGCHANGE(ImmersiveColorSet) sent"
    Start-Sleep -Seconds 4     # let DWM pick the change up
    $now = (Get-ItemProperty -Path $key -Name $name).$name
    Write-Host "now $now - running spike3 against the transparent desktop"
    & (Join-Path $PSScriptRoot 'spike3.ps1')
} finally {
    if ($existed) {
        Set-ItemProperty -Path $key -Name $name -Value $was -Type DWord
        Write-Host ("restored EnableTransparency = {0}" -f $was)
    } else {
        Remove-ItemProperty -Path $key -Name $name -ErrorAction SilentlyContinue
        Write-Host "removed EnableTransparency (was absent)"
    }
    $back = (Get-ItemProperty -Path $key -Name $name -ErrorAction SilentlyContinue).$name
    Write-Host ("verified: EnableTransparency = {0}" -f $(if ($null -eq $back) { '<absent>' } else { $back }))
    # Restore the owner's choice to DWM as well, not just to the registry.
    if ('Cfg' -as [type]) {
        $res2 = [IntPtr]::Zero
        [Cfg]::SendMessageTimeout([IntPtr]0xffff, 0x001A, [IntPtr]::Zero,
            'ImmersiveColorSet', 0x2, 5000, [ref]$res2) | Out-Null
        Write-Host "restore broadcast sent"
    }
}
