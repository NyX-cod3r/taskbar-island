<#
  Pascal Script brace check for the Inno Setup scripts.

  `{ }` comments do not nest and strings are skipped, so a brace pair that was
  written as *text* inside a comment - `{app}`, `{tmp}`, `{sys}` - closes the
  comment early and the rest of the line becomes code (ISCC: "'BEGIN'
  expected"). This scans a script the way the compiler lexes it and reports
  every stray `}` that lands outside a comment and outside a string.

  Example
    .\tools\check-iss-comments.ps1 installer\installer.iss installer\engines.iss
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true, Position = 0)]
    [string[]]$Path
)

$ErrorActionPreference = 'Stop'
$bad = 0

foreach ($file in $Path) {
    $text = Get-Content -LiteralPath $file -Raw
    # Only [Code] is Pascal; sections before it are `;`-commented directives.
    $codeAt = $text.IndexOf('[Code]')
    if ($codeAt -ge 0) { $text = $text.Substring($codeAt) }

    $i = 0
    $line = 1
    $inString = $false
    $inComment = $false
    $inLineComment = $false

    while ($i -lt $text.Length) {
        $c = $text[$i]
        if ($c -eq "`n") { $line++ }

        if ($inLineComment) {
            if ($c -eq "`n") { $inLineComment = $false }
            $i++
            continue
        }
        if ($inString) {
            if ($c -eq "'") {
                # '' is an escaped quote inside a string.
                if (($i + 1) -lt $text.Length -and $text[$i + 1] -eq "'") { $i += 2; continue }
                $inString = $false
            }
            $i++
            continue
        }
        if ($inComment) {
            if ($c -eq '}') { $inComment = $false }
            $i++
            continue
        }

        if ($c -eq "'") { $inString = $true; $i++; continue }
        if ($c -eq '{') { $inComment = $true; $i++; continue }
        if ($c -eq '/' -and ($i + 1) -lt $text.Length -and $text[$i + 1] -eq '/') {
            $inLineComment = $true
            $i += 2
            continue
        }
        if ($c -eq '}') {
            Write-Host ("{0}:{1}: stray '}}' outside any comment or string" -f $file, $line)
            $bad++
        }
        $i++
    }
    if ($inComment) {
        Write-Host ("{0}: comment left open at end of file (a '{{' inside it was meant as text?)" -f $file)
        $bad++
    }
    if ($inString) {
        Write-Host ("{0}: string left open at end of file" -f $file)
        $bad++
    }
}

if ($bad -gt 0) { exit 1 }
Write-Host 'ok: no stray braces'
exit 0
