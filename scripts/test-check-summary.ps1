[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$repositoryRoot = Split-Path -Parent $PSScriptRoot
$fixtureRoot = Join-Path $repositoryRoot ('.local/check-summary-tests/' + [guid]::NewGuid().ToString('N') + ' path with spaces')
$shellName = if ($PSVersionTable.PSEdition -eq 'Core') { 'pwsh.exe' } else { 'powershell.exe' }
$shellPath = Join-Path $PSHOME $shellName

function Invoke-SummaryFixture {
    param([string]$Name, [string]$Body, [int]$ExpectedExitCode)

    $fixtureDirectory = Join-Path $fixtureRoot $Name
    $fixtureScripts = Join-Path $fixtureDirectory 'scripts'
    $null = New-Item -ItemType Directory -Path $fixtureScripts -Force
    $wrapperPath = Join-Path $fixtureScripts 'check-summary.ps1'
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'check-summary.ps1') -Destination $wrapperPath
    Set-Content -LiteralPath (Join-Path $fixtureScripts 'check.ps1') -Value $Body -Encoding UTF8
    $outputPath = Join-Path $fixtureDirectory 'summary.log'
    $errorPath = Join-Path $fixtureDirectory 'summary-errors.log'
    $process = Start-Process -FilePath $shellPath -ArgumentList @('-NoProfile', '-NonInteractive', '-File', ('"{0}"' -f $wrapperPath)) -RedirectStandardOutput $outputPath -RedirectStandardError $errorPath -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode -ne $ExpectedExitCode) { throw "$Name exit code mismatch: $($process.ExitCode)" }
    $summaryLines = @(Get-Content -LiteralPath $outputPath)
    if ($summaryLines.Count -gt 150) { throw "$Name summary exceeded its line budget." }
    $logDirectories = @(Get-ChildItem -LiteralPath (Join-Path $fixtureDirectory '.local/checks') -Directory)
    if ($logDirectories.Count -ne 1) { throw "$Name did not create a unique log directory." }
    $rawStdout = Get-Content -LiteralPath (Join-Path $logDirectories[0].FullName 'stdout.log') -Raw
    $rawStderr = Get-Content -LiteralPath (Join-Path $logDirectories[0].FullName 'stderr.log') -Raw
    if ($Name -eq 'success') {
        if ($summaryLines -notcontains 'Reported tests: 5 passed; 0 failed; 1 ignored') { throw 'Test totals were not aggregated.' }
        if ($rawStdout -notmatch 'full-output-marker' -or $rawStderr -notmatch 'stderr-marker') { throw 'Successful process logs were not preserved.' }
        if ($summaryLines -contains 'full-output-marker') { throw 'Successful process output was not condensed.' }
    } elseif ($Name -eq 'failure') {
        if ($rawStdout -notmatch 'early-diagnostic' -or $rawStderr -notmatch 'failure-marker') { throw 'Failure logs were not preserved.' }
        if ($summaryLines -notcontains 'failure-marker') { throw 'Failure diagnostics were not shown.' }
        if ($summaryLines -contains 'early-diagnostic') { throw 'Failure tail was not bounded.' }
        if (@($summaryLines -match 'line shortened; see full log').Count -eq 0) { throw 'Long failure lines were not marked as shortened.' }
        if ($rawStdout -notmatch ('x' * 2000)) { throw 'Long raw lines were truncated.' }
    } elseif ($rawStderr -notmatch 'terminating-marker') {
        throw 'Terminating error was not preserved.'
    }
}

Invoke-SummaryFixture -Name success -ExpectedExitCode 0 -Body @'
Write-Output 'full-output-marker'
[Console]::Error.WriteLine('stderr-marker')
Write-Output 'test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s'
Write-Output 'test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s'
Write-Output 'PASS: fixture'
exit 0
'@
Invoke-SummaryFixture -Name failure -ExpectedExitCode 7 -Body @'
Write-Output 'early-diagnostic'
1..80 | ForEach-Object { Write-Output ('line-{0}' -f $_) }
Write-Output ('x' * 2000)
[Console]::Error.WriteLine('failure-marker')
exit 7
'@
Invoke-SummaryFixture -Name terminating -ExpectedExitCode 1 -Body @'
throw 'terminating-marker'
'@
Write-Output 'PASS: check summary preserves logs, exit codes and bounded output across success/failure/terminating errors.'
