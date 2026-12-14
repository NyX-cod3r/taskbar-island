<#
  The "Manage engines..." half of the installer (v0.13.2+).

  install-smoke.ps1 covers a fresh install with every engine ticked. This one
  covers the other path the tray's "Manage engines..." entry takes: a modify
  run that restores the selection the previous install recorded in
  `HKCU\Software\TaskbarIsland\Engines`, downloads nothing for the engines
  already on disk, and deletes the folder of an engine the user unchecked.

  It is cheap on purpose - only Pandoc (40 MB) is fetched again, at the end,
  to put the machine back the way it was. Run it when the selection logic in
  installer\engines.iss changes; it stops the running island and relaunches
  it afterwards.

  Checks
    precondition  Pandoc was on disk, so its removal below means something
    setup         Setup exits 0 with no /COMPONENTS (the record decides)
    pandoc-free   the deselected engine was neither fetched nor kept
    skipped       the still-selected engines were not re-downloaded
    kept          the still-selected engines are still on disk
    record        the selection survived the run for the next modify run
    restored      Pandoc is back and every engine is recorded as selected

  Examples
    powershell -File tools\tests\modify-flow.ps1
#>
[CmdletBinding()]
param(
    # Seconds to wait for each async step (process exit, launch).
    [int]$TimeoutSec = 15
)

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$setup = Join-Path $repoRoot 'dist\TaskbarIsland-Setup.exe'
$installDir = Join-Path $env:LOCALAPPDATA 'Programs\TaskbarIsland'
$installedExe = Join-Path $installDir 'taskbar-island.exe'
$engines = Join-Path $installDir 'engines'
$key = 'HKCU:\Software\TaskbarIsland\Engines'
$log = Join-Path $env:TEMP 'tbi-modify.log'
$checks = 0
$failed = 0

function Check([string]$Name, [bool]$Ok, [string]$Detail = '') {
    $script:checks++
    if ($Ok) { Write-Host "[PASS] $Name" }
    else { $script:failed++; Write-Host "[FAIL] $Name  $Detail" }
}

function Invoke-Setup([string[]]$Arguments) {
    if (Test-Path $log) { Remove-Item $log -Force }
    $proc = Start-Process -FilePath $setup -ArgumentList $Arguments `
        -Wait -PassThru -WindowStyle Hidden
    return $proc
}

if (-not (Test-Path -LiteralPath $setup)) {
    Write-Host "setup not found: $setup (build it first: .\tools\build.ps1 -Mode Installer)"
    exit 1
}

# Setup waits on the app's mutex, so the island has to be out of the way.
Get-Process -Name 'taskbar-island' -ErrorAction SilentlyContinue | Stop-Process -Force
for ($i = 0; $i -lt $TimeoutSec * 10; $i++) {
    if (-not (Get-Process -Name 'taskbar-island' -ErrorAction SilentlyContinue)) { break }
    Start-Sleep -Milliseconds 100
}

# ---- 1. the selection a "Manage engines..." run left behind ---------------
New-Item -Path $key -Force | Out-Null
Set-ItemProperty $key -Name seeded -Value 1 -Type DWord
Set-ItemProperty $key -Name ffmpeg -Value 1 -Type DWord
Set-ItemProperty $key -Name pandoc -Value 0 -Type DWord
Set-ItemProperty $key -Name tesseract -Value 1 -Type DWord

$pandocDir = Join-Path $engines 'pandoc'
Check 'precondition' (Test-Path $pandocDir) "pandoc was on disk before the run"

# ---- 2. a silent modify run with NO /COMPONENTS ---------------------------
# Without an explicit list, PreselectEngines restores the record above.
$proc = Invoke-Setup @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=$log")
Check 'setup' ($proc.ExitCode -eq 0) "exit $($proc.ExitCode); log $log"

$text = if (Test-Path $log) { Get-Content -LiteralPath $log -Raw } else { '' }

# ---- 3. what must have happened -------------------------------------------
Check 'pandoc-free' (-not (Test-Path $pandocDir) -and ($text -notmatch 'engines: pandoc archive verified')) `
    'the deselected engine is still on disk, or the log says it was fetched'
Check 'skipped' (($text -match 'engines: ffmpeg already installed') -and ($text -match 'engines: tesseract already installed')) `
    'a still-selected engine was re-downloaded'
Check 'kept' ((Test-Path (Join-Path $engines 'ffmpeg\bin\ffmpeg.exe')) -and (Test-Path (Join-Path $engines 'tesseract\tesseract.exe'))) `
    'a still-selected engine went missing'

$rec = Get-ItemProperty $key
Check 'record' (($rec.seeded -eq 1) -and ($rec.ffmpeg -eq 1) -and ($rec.pandoc -eq 0) -and ($rec.tesseract -eq 1)) `
    "record: seeded=$($rec.seeded) ffmpeg=$($rec.ffmpeg) pandoc=$($rec.pandoc) tesseract=$($rec.tesseract)"

# ---- 4. put the machine back ----------------------------------------------
# An explicit /COMPONENTS= list wins over the record, and only the missing
# engine is fetched (Setup skips the ones already on disk).
$restore = Invoke-Setup @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART',
    '/COMPONENTS=core,ffmpeg,pandoc,tesseract', "/LOG=$log")
Check 'restored' (($restore.ExitCode -eq 0) -and (Test-Path (Join-Path $pandocDir 'pandoc.exe'))) `
    "restore exit $($restore.ExitCode); pandoc=$(Test-Path (Join-Path $pandocDir 'pandoc.exe'))"

$rec = Get-ItemProperty $key
Check 'record restored' (($rec.pandoc -eq 1) -and ($rec.ffmpeg -eq 1) -and ($rec.tesseract -eq 1)) `
    "record: ffmpeg=$($rec.ffmpeg) pandoc=$($rec.pandoc) tesseract=$($rec.tesseract)"

# ---- relaunch --------------------------------------------------------------
Start-Process -FilePath $installedExe
Start-Sleep -Seconds 2
Check 'island relaunched' ([bool](Get-Process -Name 'taskbar-island' -ErrorAction SilentlyContinue)) 'the island did not come back up'

Write-Host ''
Write-Host "$checks checked, $failed failed"
if ($failed -gt 0) { exit 1 }
exit 0
