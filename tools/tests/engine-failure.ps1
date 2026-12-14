<#
  The "what if the download is wrong?" check (v0.13.2+).

  installer\engines.iss downloads engine archives and refuses anything whose
  SHA-256 does not match the value compiled into the script. This builds a
  poisoned copy of the setup (one engine's hash replaced with a wrong one)
  and runs it: Setup must abort with a clear message, leave the engine that
  was already verified alone, and never put the tampered archive - or a
  half-extracted folder - into the install directory.

  It stashes `engines\pandoc` first so the poisoned run actually has
  something to fetch, then re-runs the real setup to put Pandoc back, and
  relaunches the island. Cost: two 40 MB downloads.

  Checks
    built       the poisoned setup compiled
    aborted     Setup exited non-zero (a silent run must not continue)
    log         the failure is named in Setup's own log
    not-extracted  no engines\pandoc folder appeared
    untouched   the other engines are still on disk
    intact      the installed executable is byte-identical to target\release
    restored    the real setup put Pandoc back and the island is running

  Examples
    powershell -File tools\tests\engine-failure.ps1
#>
[CmdletBinding()]
param(
    [int]$TimeoutSec = 60
)

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$setup = Join-Path $repoRoot 'dist\TaskbarIsland-Setup.exe'
$installDir = Join-Path $env:LOCALAPPDATA 'Programs\TaskbarIsland'
$installedExe = Join-Path $installDir 'taskbar-island.exe'
$releaseExe = Join-Path $repoRoot 'target\release\taskbar-island.exe'
$engines = Join-Path $installDir 'engines'
$poisonDir = Join-Path $repoRoot 'target\poison'
$poison = Join-Path $poisonDir 'TaskbarIsland-Setup.exe'
$log = Join-Path $env:TEMP 'tbi-engine-failure.log'
$restoreLog = Join-Path $env:TEMP 'tbi-engine-failure-restore.log'
$checks = 0
$failed = 0

function Check([string]$Name, [bool]$Ok, [string]$Detail = '') {
    $script:checks++
    if ($Ok) { Write-Host "[PASS] $Name" }
    else { $script:failed++; Write-Host "[FAIL] $Name  $Detail" }
}

function Find-ISCC {
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
    )
    foreach ($c in $candidates) { if (Test-Path -LiteralPath $c) { return $c } }
    $cmd = Get-Command 'ISCC.exe' -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    return $null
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

# ---- 1. build a setup with one wrong hash ----------------------------------
$iscc = Find-ISCC
if (-not $iscc) { Write-Host 'ISCC.exe not found (install Inno Setup 6)'; exit 1 }
# The version comes from Cargo.toml like everywhere else - a literal here
# would rot on the next bump and trip the single-source rule.
$cargo = Get-Content -LiteralPath (Join-Path $repoRoot 'Cargo.toml') -Raw
if ($cargo -notmatch '(?m)^version\s*=\s*"([^"]+)"') { Write-Host 'Cargo.toml has no version'; exit 1 }
$version = $Matches[1]
New-Item -ItemType Directory -Force -Path $poisonDir | Out-Null
$badSha = ('0' * 63) + '1'
& $iscc "/DMyAppVersion=$version" "/DMyAppName=TaskbarIsland" `
    '/DAppExePath=..\target\release\taskbar-island.exe' "/DEngineShaPandoc=$badSha" `
    "/O$poisonDir" (Join-Path $repoRoot 'installer\installer.iss') | Out-Null
Check 'built' (($LASTEXITCODE -eq 0) -and (Test-Path $poison)) "iscc exit $LASTEXITCODE; $poison"
if ($failed -gt 0) { exit 1 }

# ---- 2. give it something to fetch -----------------------------------------
# Everything else stays on disk, so only Pandoc is downloaded.
$pandocDir = Join-Path $engines 'pandoc'
$stash = Join-Path $repoRoot 'target\pandoc-stash'
if (Test-Path $stash) { Remove-Item $stash -Recurse -Force }
if (Test-Path $pandocDir) { Move-Item $pandocDir $stash }
Check 'stashed' (-not (Test-Path $pandocDir)) "pandoc is still at $pandocDir"

$exeBefore = if (Test-Path $installedExe) { (Get-FileHash $installedExe -Algorithm SHA256).Hash } else { '' }

# ---- 3. run the poisoned setup ---------------------------------------------
if (Test-Path $log) { Remove-Item $log -Force }
$proc = Start-Process -FilePath $poison `
    -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART',
        '/COMPONENTS=core,ffmpeg,pandoc,tesseract', "/LOG=$log" `
    -Wait -PassThru -WindowStyle Hidden
$text = if (Test-Path $log) { Get-Content -LiteralPath $log -Raw } else { '' }

# ---- 4. it must refuse, loudly, without touching the install ---------------
Check 'aborted' ($proc.ExitCode -ne 0) "poisoned setup exited $($proc.ExitCode) - a wrong hash must stop it"
Check 'log' ($text -match 'engines: pandoc download failed') 'the log does not name the failure'
# Keep the reason visible: it is the line a user's support request would quote.
$reason = ($text -split "`r?`n" | Where-Object { $_ -match 'engines: pandoc download failed' } | Select-Object -First 1)
if ($reason) { Write-Host "  $reason" }
Check 'not-extracted' (-not (Test-Path $pandocDir)) 'a tampered archive reached engines\pandoc'
Check 'kept-others' ((Test-Path (Join-Path $engines 'ffmpeg\bin\ffmpeg.exe')) -and (Test-Path (Join-Path $engines 'tesseract\tesseract.exe'))) 'the other engines were disturbed'
$exeAfter = if (Test-Path $installedExe) { (Get-FileHash $installedExe -Algorithm SHA256).Hash } else { '' }
$exeRelease = if (Test-Path $releaseExe) { (Get-FileHash $releaseExe -Algorithm SHA256).Hash } else { '' }
Check 'intact' (($exeAfter -ne '') -and ($exeAfter -eq $exeBefore) -and ($exeRelease -eq '' -or $exeAfter -eq $exeRelease)) `
    "installed=$($exeAfter.Substring(0, [Math]::Min(12, $exeAfter.Length))) before=$($exeBefore.Substring(0, [Math]::Min(12, $exeBefore.Length)))"

# ---- 5. put the machine back ----------------------------------------------
if (Test-Path $restoreLog) { Remove-Item $restoreLog -Force }
$restore = Start-Process -FilePath $setup `
    -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART',
        '/COMPONENTS=core,ffmpeg,pandoc,tesseract', "/LOG=$restoreLog" `
    -Wait -PassThru -WindowStyle Hidden
Check 'restored' (($restore.ExitCode -eq 0) -and (Test-Path (Join-Path $pandocDir 'pandoc.exe'))) `
    "restore exit $($restore.ExitCode); pandoc=$(Test-Path (Join-Path $pandocDir 'pandoc.exe'))"

if (Test-Path $stash) { Remove-Item $stash -Recurse -Force }
Remove-Item $poisonDir -Recurse -Force -ErrorAction SilentlyContinue

Start-Process -FilePath $installedExe
Start-Sleep -Seconds 2
Check 'island relaunched' ([bool](Get-Process -Name 'taskbar-island' -ErrorAction SilentlyContinue)) 'the island did not come back up'

Write-Host ''
Write-Host "$checks checked, $failed failed"
if ($failed -gt 0) { exit 1 }
exit 0
