[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$CapturePath,
    [Parameter(Mandatory)][ValidateRange(1,2147483647)][int]$DesktopProcessId,
    [Parameter(Mandatory)][string]$OutputPath,
    [string]$WorkloadPath,
    [switch]$RequireInputSamples
)

$ErrorActionPreference = 'Stop'
$culture = [Globalization.CultureInfo]::InvariantCulture
if (Test-Path -LiteralPath $OutputPath) { throw 'Summary output must be a new file.' }
$captureFile = Get-Item -LiteralPath $CapturePath
if ($captureFile.Length -gt 16MB) { throw 'Capture exceeds the 16 MiB analysis limit.' }
$rows = @(Import-Csv -LiteralPath $CapturePath -Delimiter ',')
if ($rows.Count -eq 0 -or $rows.Count -gt 100000) { throw 'Capture must contain 1..100000 rows.' }
$required = @('Application','ProcessID','SwapChainAddress','PresentRuntime','PresentMode','CPUStartQPC','GPUBusy','GPUTime','GPULatency','DisplayLatency','DisplayedTime')
foreach ($column in $required) {
    if ($column -notin $rows[0].PSObject.Properties.Name) { throw "Missing PresentMon v2 column: $column" }
}

function Read-Metric([string]$Value, [string]$Name) {
    if ($Value -ceq 'NA') { return $null }
    $number = 0.0
    if ([string]::IsNullOrWhiteSpace($Value) -or -not [double]::TryParse($Value,[Globalization.NumberStyles]::Float,$culture,[ref]$number) -or -not [double]::IsFinite($number) -or $number -lt 0) {
        throw "Invalid metric: $Name"
    }
    return $number
}

function Get-PresentationStats([object[]]$Frames, [string]$Column) {
    $values = @(foreach ($frame in $Frames) {
        $value = Read-Metric $frame.$Column $Column
        if ($null -ne $value) { $value }
    })
    $sorted = @($values | Sort-Object)
    return @{
        count = $values.Count; unavailable_count = $Frames.Count - $values.Count
        median_ms = if ($values.Count) { $sorted[[int][Math]::Ceiling($values.Count * 0.5) - 1] } else { $null }
        p95_nearest_rank_ms = if ($values.Count) { $sorted[[int][Math]::Ceiling($values.Count * 0.95) - 1] } else { $null }
        max_ms = if ($values.Count) { $sorted[-1] } else { $null }
    }
}

$metrics = @('GPUBusy','GPUTime','GPULatency','DisplayLatency','DisplayedTime')
foreach ($optional in @('AllInputToPhotonLatency','ClickToPhotonLatency')) {
    if ($optional -in $rows[0].PSObject.Properties.Name) { $metrics += $optional }
}
foreach ($row in $rows) {
    $processNumber = 0
    $qpc = 0L
    if ($row.Application -cne 'roko-desktop.exe' -or -not [int]::TryParse($row.ProcessID,[ref]$processNumber) -or $processNumber -ne $DesktopProcessId) { throw 'Capture contains a different process.' }
    if (-not [long]::TryParse($row.CPUStartQPC,[Globalization.NumberStyles]::None,$culture,[ref]$qpc) -or $qpc -le 0) { throw 'Invalid CPUStartQPC.' }
    foreach ($metric in $metrics) { $null = Read-Metric $row.$metric $metric }
    Add-Member -InputObject $row -NotePropertyName ParsedQpc -NotePropertyValue $qpc
}

function Summarize-Frames([object[]]$Frames) {
    $statistics = @{}
    foreach ($metric in $metrics) { $statistics[$metric] = Get-PresentationStats $Frames $metric }
    return @{
        rows = $Frames.Count
        displayed_rows = @($Frames | Where-Object DisplayedTime -cne 'NA').Count
        presentation_modes = @($Frames | Group-Object PresentMode | ForEach-Object { @{ mode = $_.Name; count = $_.Count } })
        swapchains = @($Frames.SwapChainAddress | Sort-Object -Unique)
        metrics = $statistics
    }
}

$caseSummaries = @()
if ($WorkloadPath) {
    $workload = Get-Content -LiteralPath $WorkloadPath -Raw | ConvertFrom-Json -Depth 30
    if ($workload.schema_version -ne 1 -or $workload.desktop_process_id -ne $DesktopProcessId -or $workload.qpc_frequency -ne [Diagnostics.Stopwatch]::Frequency -or $null -ne $workload.failure -or $null -ne $workload.unfinished_target -or @($workload.unfinished_jobs).Count -ne 0 -or @($workload.cases).Count -ne 4) {
        throw 'Workload identity, completion or QPC clock is invalid.'
    }
    $orderedRows = @($rows | Sort-Object ParsedQpc)
    $minimumQpc = $orderedRows[0].ParsedQpc
    $maximumQpc = $orderedRows[-1].ParsedQpc
    $previousEnd = 0L
    foreach ($case in $workload.cases) {
        $start = 0L
        $end = 0L
        if (-not [long]::TryParse($case.started_qpc,[ref]$start) -or -not [long]::TryParse($case.finished_qpc,[ref]$end) -or $start -le $previousEnd -or $end -le $start -or $start -lt $minimumQpc -or $end -gt $maximumQpc) { throw 'Workload windows overlap or exceed capture coverage.' }
        $frames = @($rows | Where-Object { $_.ParsedQpc -ge $start -and $_.ParsedQpc -lt $end })
        if ($frames.Count -eq 0) { throw 'No presentation samples in a workload window.' }
        $caseSummaries += @{ size = $case.size; layers = $case.layers; started_qpc = $case.started_qpc; finished_qpc = $case.finished_qpc; presentation = Summarize-Frames $frames }
        $previousEnd = $end
    }
}

$summary = @{
    schema_version = 1; desktop_process_id = $DesktopProcessId
    capture_sha256 = (Get-FileHash -LiteralPath $CapturePath).Hash
    workload_sha256 = if ($WorkloadPath) { (Get-FileHash -LiteralPath $WorkloadPath).Hash } else { $null }
    measurement = 'PresentMon v2 ETW timing for one process; workload groups use CPUStartQPC in [start,end). Includes idle/coalesced presents. Input fields, if present, are software estimates, not optical photon measurements or document commit latency. No FPS inferred.'
    capture = Summarize-Frames $rows; cases = $caseSummaries
}
if ($RequireInputSamples) {
    $displayed = @($rows | Where-Object DisplayedTime -cne 'NA')
    foreach ($column in @('AllInputToPhotonLatency','ClickToPhotonLatency')) {
        if ($column -notin $metrics -or (Get-PresentationStats $displayed $column).count -eq 0) { throw "No displayed input timing samples: $column" }
    }
}
$summary['input_samples_required'] = [bool]$RequireInputSamples
$outputFile = [IO.File]::Open([IO.Path]::GetFullPath($OutputPath),[IO.FileMode]::CreateNew,[IO.FileAccess]::Write)
try {
    $bytes = [Text.Encoding]::UTF8.GetBytes(($summary | ConvertTo-Json -Depth 20))
    $outputFile.Write($bytes)
} finally { $outputFile.Dispose() }
$summary
