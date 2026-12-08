[CmdletBinding()]
param(
    [string]$OutputDirectory = (Join-Path ([IO.Path]::GetTempPath()) ('roko-presentation-test-' + [guid]::NewGuid().ToString('N')))
)

$ErrorActionPreference = 'Stop'
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Use a new validation directory.' }
New-Item -ItemType Directory -Path $OutputDirectory | Out-Null
$summaryScript = Join-Path $PSScriptRoot 'summarize-presentation.ps1'
$header = 'Application,ProcessID,SwapChainAddress,PresentRuntime,PresentMode,CPUStartQPC,GPUBusy,GPUTime,GPULatency,DisplayLatency,DisplayedTime,AllInputToPhotonLatency,ClickToPhotonLatency'
$data = @(
    'roko-desktop.exe,4242,0x123,DXGI,Composed: Flip,100,0,2.5,1,10,16,NA,NA',
    'roko-desktop.exe,4242,0x123,DXGI,Composed: Flip,200,1.5,3,2,NA,NA,NA,NA',
    'roko-desktop.exe,4242,0x123,DXGI,Composed: Flip,300,NA,NA,NA,NA,NA,NA,NA'
)
$capturePath = Join-Path $OutputDirectory 'valid.csv'
@($header) + $data | Set-Content -LiteralPath $capturePath
$validOutput = Join-Path $OutputDirectory 'valid.json'
$previousCulture = [Threading.Thread]::CurrentThread.CurrentCulture
try {
    [Threading.Thread]::CurrentThread.CurrentCulture = [Globalization.CultureInfo]::GetCultureInfo('fr-FR')
    & $summaryScript -CapturePath $capturePath -DesktopProcessId 4242 -OutputPath $validOutput | Out-Null
} finally { [Threading.Thread]::CurrentThread.CurrentCulture = $previousCulture }
$summary = Get-Content -LiteralPath $validOutput -Raw | ConvertFrom-Json -Depth 20
if ($summary.capture.rows -ne 3 -or $summary.capture.displayed_rows -ne 1 -or $summary.capture.metrics.GPUBusy.count -ne 2 -or $summary.capture.metrics.GPUBusy.unavailable_count -ne 1 -or $summary.capture.metrics.GPUBusy.median_ms -ne 0 -or $summary.capture.metrics.GPUBusy.p95_nearest_rank_ms -ne 1.5) { throw 'Metric statistics or NA accounting failed.' }
if ($summary.capture.metrics.AllInputToPhotonLatency.count -ne 0 -or $null -ne $summary.capture.metrics.AllInputToPhotonLatency.median_ms) { throw 'Missing input metrics must stay unavailable.' }

function Assert-Rejected([string]$Name, [string[]]$Lines, [string]$Workload = '', [switch]$InputRequired) {
    $inputPath = Join-Path $OutputDirectory ($Name + '.csv')
    $outputPath = Join-Path $OutputDirectory ($Name + '.json')
    $Lines | Set-Content -LiteralPath $inputPath
    $rejected = $false
    try {
        & $summaryScript -CapturePath $inputPath -DesktopProcessId 4242 -OutputPath $outputPath -WorkloadPath $Workload -RequireInputSamples:$InputRequired | Out-Null
    } catch { $rejected = $true }
    if (-not $rejected -or (Test-Path -LiteralPath $outputPath)) { throw "Invalid capture was accepted: $Name" }
}

Assert-Rejected 'wrong-process' (@($header) + @($data[0].Replace(',4242,',',4243,')))
Assert-Rejected 'wrong-application' (@($header) + @($data[0].Replace('roko-desktop.exe','other.exe')))
Assert-Rejected 'missing-header' @('Application,ProcessID','roko-desktop.exe,4242')
Assert-Rejected 'empty' @($header)
Assert-Rejected 'input-all-na' (@($header) + $data) -InputRequired
$noInputHeader = $header.Replace(',AllInputToPhotonLatency,ClickToPhotonLatency','')
Assert-Rejected 'input-missing-columns' @($noInputHeader,$data[0].Replace(',16,NA,NA',',16')) -InputRequired
$numericInput = $data[0].Replace(',16,NA,NA',',16,5.5,7.5')
$numericPath = Join-Path $OutputDirectory 'numeric-input.csv'
@($header,$numericInput) | Set-Content -LiteralPath $numericPath
$numericOutput = Join-Path $OutputDirectory 'numeric-input.json'
& $summaryScript -CapturePath $numericPath -DesktopProcessId 4242 -OutputPath $numericOutput -RequireInputSamples | Out-Null
$inputSummary = Get-Content -LiteralPath $numericOutput -Raw | ConvertFrom-Json -Depth 20
if ($inputSummary.input_samples_required -ne $true -or $inputSummary.capture.metrics.AllInputToPhotonLatency.median_ms -ne 5.5 -or $inputSummary.capture.metrics.ClickToPhotonLatency.median_ms -ne 7.5) { throw 'Input timing validation failed.' }
Assert-Rejected 'input-not-displayed' @($header,$numericInput.Replace(',10,16,',',NA,NA,')) -InputRequired
Assert-Rejected 'truncated' (@($header) + @('roko-desktop.exe,4242,0x123,DXGI,Composed: Flip,100,1'))
Assert-Rejected 'bad-qpc' (@($header) + @($data[0].Replace(',100,',',oops,')))
foreach ($invalid in @('-1','NaN','Infinity','oops','')) {
    Assert-Rejected ('bad-metric-' + [guid]::NewGuid().ToString('N')) (@($header) + @($data[0].Replace(',2.5,',(',' + $invalid + ','))))
}

$oldHash = (Get-FileHash -LiteralPath $validOutput).Hash
$rejected = $false
try { & $summaryScript -CapturePath $capturePath -DesktopProcessId 4242 -OutputPath $validOutput | Out-Null } catch { $rejected = $true }
if (-not $rejected -or (Get-FileHash -LiteralPath $validOutput).Hash -ne $oldHash) { throw 'Existing output was overwritten.' }

$timelineRows = foreach ($qpc in @(50,150,250,350,450,550,650,750,850)) { $data[0].Replace(',100,',(",$qpc,")) }
$timelineInput = Join-Path $OutputDirectory 'timeline.csv'
@($header) + $timelineRows | Set-Content -LiteralPath $timelineInput
$workload = @{
    schema_version = 1; desktop_process_id = 4242; qpc_frequency = [Diagnostics.Stopwatch]::Frequency
    failure = $null; unfinished_target = $null; unfinished_jobs = @()
    cases = @(foreach ($index in 0..3) { @{ size = 32; layers = 1; started_qpc = (100 + $index * 200).ToString(); finished_qpc = (200 + $index * 200).ToString() } })
}
$workloadPath = Join-Path $OutputDirectory 'workload.json'
$workload | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $workloadPath
$timelineOutput = Join-Path $OutputDirectory 'timeline.json'
& $summaryScript -CapturePath $timelineInput -DesktopProcessId 4242 -OutputPath $timelineOutput -WorkloadPath $workloadPath | Out-Null
$timelineSummary = Get-Content -LiteralPath $timelineOutput -Raw | ConvertFrom-Json -Depth 20
if (@($timelineSummary.cases).Count -ne 4 -or @($timelineSummary.cases | Where-Object { $_.presentation.rows -ne 1 }).Count -ne 0) { throw 'Workload grouping failed.' }
$workload.cases[0].started_qpc = '1'
$workload | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $workloadPath
Assert-Rejected 'uncovered-window' (@($header) + $timelineRows) $workloadPath
$workload.cases[0].started_qpc = '100'
$workload.failure = 'incomplete'
$workload | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $workloadPath
Assert-Rejected 'failed-workload' (@($header) + $timelineRows) $workloadPath
Write-Output "PASS: presentation summary validation; artifacts at $OutputDirectory"
