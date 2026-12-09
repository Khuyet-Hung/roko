[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$repositoryRoot = Split-Path -Parent $PSScriptRoot
$runDirectory = Join-Path $repositoryRoot ('.local/checks/' + [guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $runDirectory -Force
$stdoutPath = Join-Path $runDirectory 'stdout.log'
$stderrPath = Join-Path $runDirectory 'stderr.log'
$shellName = if ($PSVersionTable.PSEdition -eq 'Core') { 'pwsh.exe' } else { 'powershell.exe' }
$shellPath = Join-Path $PSHOME $shellName
$checkPath = Join-Path $PSScriptRoot 'check.ps1'
$timer = [System.Diagnostics.Stopwatch]::StartNew()
$checkProcess = Start-Process -FilePath $shellPath -ArgumentList @('-NoProfile', '-NonInteractive', '-File', ('"{0}"' -f $checkPath)) -WorkingDirectory $repositoryRoot -RedirectStandardOutput $stdoutPath -RedirectStandardError $stderrPath -WindowStyle Hidden -Wait -PassThru
$timer.Stop()
$exitCode = $checkProcess.ExitCode
$stdoutLines = @(Get-Content -LiteralPath $stdoutPath)
$testTotals = @{ passed = 0; failed = 0; ignored = 0 }
foreach ($line in $stdoutLines) {
    if ($line -match '^test result: .*? (\d+) passed; (\d+) failed; (\d+) ignored;') {
        $testTotals.passed += [int]$Matches[1]
        $testTotals.failed += [int]$Matches[2]
        $testTotals.ignored += [int]$Matches[3]
    }
}
$logBytes = (Get-Item -LiteralPath $stdoutPath).Length + (Get-Item -LiteralPath $stderrPath).Length
Write-Output ('Baseline exit: {0}; elapsed: {1:N1}s; full logs: {2} bytes' -f $exitCode, $timer.Elapsed.TotalSeconds, $logBytes)
Write-Output ('Reported tests: {0} passed; {1} failed; {2} ignored' -f $testTotals.passed, $testTotals.failed, $testTotals.ignored)
Write-Output ('stdout: {0}' -f $stdoutPath)
Write-Output ('stderr: {0}' -f $stderrPath)
if ($exitCode -eq 0) {
    $stdoutLines | Where-Object { $_ -like 'PASS:*' } | Select-Object -Last 8
} else {
    Write-Output 'FAIL: baseline stopped; last 60 lines per stream follow. Read the full logs for earlier diagnostics.'
    foreach ($logPath in @($stdoutPath, $stderrPath)) {
        Write-Output ('--- {0} ---' -f [System.IO.Path]::GetFileName($logPath))
        Get-Content -LiteralPath $logPath -Tail 60 | ForEach-Object {
            if ($_.Length -gt 1200) { $_.Substring(0, 1200) + ' [line shortened; see full log]' } else { $_ }
        }
    }
}
exit $exitCode
