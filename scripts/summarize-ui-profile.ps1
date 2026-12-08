[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$ProfilePath,
    [Parameter(Mandatory)][string]$OutputPath
)

$ErrorActionPreference = 'Stop'
if (Test-Path -LiteralPath $OutputPath) { throw 'Summary output must be a new file.' }
$captureData = Get-Content -LiteralPath $ProfilePath -Raw | ConvertFrom-Json -Depth 30
if ($captureData.schema_version -ne 1 -or $captureData.complete -ne $true) { throw 'Profiling capture is not complete.' }
if ($captureData.frames_dropped -ne 0 -or $captureData.ready_dropped -ne 0) { throw 'Capture reached its sample cap; inspect raw data before summarizing.' }
if (@($captureData.frames).Count -ne $captureData.frames_total -or @($captureData.metadata_frame_to_paint_queue).Count -ne $captureData.ready_total) { throw 'Profile sample counts disagree.' }

function Get-UiProfileStats([object[]]$Samples) {
    if ($Samples.Count -eq 0) { return $null }
    $values = foreach ($sample in $Samples) {
        if ($null -eq $sample -or $sample -is [string] -or $sample -is [bool]) { throw 'Missing or nonnumeric duration in profile.' }
        $number = [double]$sample
        if (-not [double]::IsFinite($number) -or $number -lt 0) { throw 'Invalid duration in profile.' }
        $number
    }
    $sorted = @($values | Sort-Object)
    return @{ count = $sorted.Count; median_ms = $sorted[[int][Math]::Ceiling($sorted.Count * 0.5) - 1]; p95_nearest_rank_ms = $sorted[[int][Math]::Ceiling($sorted.Count * 0.95) - 1]; max_ms = $sorted[-1] }
}

$groups = $captureData.frames | Group-Object -Property {
    if ($null -eq $_.document) { 'null' }
    else { @($_.document.session_id, $_.document.document_id, $_.document.generation) | ConvertTo-Json -Compress }
}
$documents = foreach ($group in $groups) {
    $document = $group.Group[0].document
    $ready = if ($null -eq $document) { @() } else {
        @($captureData.metadata_frame_to_paint_queue | Where-Object {
            $_.version.session_id -eq $document.session_id -and $_.version.document_id -eq $document.document_id -and $_.version.generation -eq $document.generation
        })
    }
    @{
        document = if ($null -eq $document) { $null } else { @{ session_id = $document.session_id; document_id = $document.document_id; generation = $document.generation } }
        completed_versions = @($ready | ForEach-Object { $_.version })
        callback_cpu = Get-UiProfileStats @($group.Group | ForEach-Object { $_.cpu_ms })
        callback_cpu_awaiting_preview = Get-UiProfileStats @($group.Group | Where-Object { -not $_.paint_queued } | ForEach-Object { $_.cpu_ms })
        callback_cpu_with_preview = Get-UiProfileStats @($group.Group | Where-Object { $_.paint_queued } | ForEach-Object { $_.cpu_ms })
        painted_callback_count = @($group.Group | Where-Object { $_.paint_queued }).Count
        metadata_frame_to_paint_queue = Get-UiProfileStats @($ready | ForEach-Object { $_.latency_ms })
    }
}
$summary = @{
    schema_version = 1; profile_sha256 = (Get-FileHash -LiteralPath $ProfilePath).Hash
    measurement = 'Desktop::ui CPU callback and first metadata frame to CPU paint queue; completed observations only. Callback gaps, GPU time, OS input and photon latency are not summarized as FPS.'
    frames_total = $captureData.frames_total; ready_total = $captureData.ready_total; metadata_observations_total = $captureData.metadata_observations_total
    invalidated_observations = $captureData.invalidated_observations; pending_at_exit = $captureData.pending_at_exit; documents = @($documents)
}
$file = [IO.File]::Open([IO.Path]::GetFullPath($OutputPath), [IO.FileMode]::CreateNew, [IO.FileAccess]::Write)
try {
    $bytes = [Text.Encoding]::UTF8.GetBytes(($summary | ConvertTo-Json -Depth 20))
    $file.Write($bytes)
} finally { $file.Dispose() }
$summary
