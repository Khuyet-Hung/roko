[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Endpoint,
    [Parameter(Mandatory)][string]$Server,
    [Parameter(Mandatory)][int]$DesktopProcessId,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [ValidateSet('debug','release','custom')][string]$BuildProfile = 'custom',
    [ValidateRange(3,100)][int]$EditSamples = 12,
    [ValidateRange(1,10)][int]$PreviewSamples = 3,
    [ValidateRange(0,30)][int]$HoldLastCaseSeconds = 0,
    [ValidateRange(0,10)][int]$SettleEachCaseSeconds = 0
)

$ErrorActionPreference = 'Stop'
$desktop = Get-Process -Id $DesktopProcessId -ErrorAction Stop
if ($desktop.ProcessName -ne 'roko-desktop') { throw 'Expected a roko-desktop process.' }
$serverPath = (Resolve-Path -LiteralPath $Server).Path
$endpointPath = (Resolve-Path -LiteralPath $Endpoint).Path
New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
$outputPath = (Resolve-Path -LiteralPath $OutputDirectory).Path
$scriptHash = (Get-FileHash -LiteralPath $PSCommandPath).Hash
$script:rpcId = 0
$script:requestId = [uint64]0
$script:sampledWorkingSet = [long]0
$script:lastRpcMs = 0.0
$script:lastPreviewBytes = $null
$script:transportRetries = [System.Collections.Generic.List[object]]::new()
$script:caseResults = [System.Collections.Generic.List[object]]::new()
$script:activeJobs = [System.Collections.Generic.HashSet[string]]::new()
$script:target = $null
$script:failure = $null
$process = [Diagnostics.Process]::new()
$process.StartInfo.FileName = $serverPath
$process.StartInfo.ArgumentList.Add('--connect')
$process.StartInfo.ArgumentList.Add($endpointPath)
$process.StartInfo.UseShellExecute = $false
$process.StartInfo.CreateNoWindow = $true
$process.StartInfo.RedirectStandardInput = $true
$process.StartInfo.RedirectStandardOutput = $true
$process.StartInfo.RedirectStandardError = $true
$started = $false

function Update-MemorySample {
    $desktop.Refresh()
    $script:sampledWorkingSet = [Math]::Max($script:sampledWorkingSet, $desktop.WorkingSet64)
}

function Invoke-BenchmarkRpc([string]$Method, [object]$Parameters) {
    $script:rpcId++
    $request = @{ jsonrpc = '2.0'; id = $script:rpcId; method = $Method; params = $Parameters }
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $process.StandardInput.WriteLine(($request | ConvertTo-Json -Depth 30 -Compress))
    $deadline = [DateTime]::UtcNow.AddSeconds(20)
    while ([DateTime]::UtcNow -lt $deadline) {
        $line = $process.StandardOutput.ReadLineAsync()
        if (-not $line.Wait(20000)) { throw 'Benchmark RPC timed out.' }
        if ($null -eq $line.Result) { throw 'Benchmark RPC stdout closed.' }
        $response = $line.Result | ConvertFrom-Json -Depth 40
        if ($response.id -ne $request.id) { continue }
        $timer.Stop()
        $script:lastRpcMs = $timer.Elapsed.TotalMilliseconds
        Update-MemorySample
        if ($response.error) { throw "Benchmark RPC error: $($response.error.code)" }
        return $response.result
    }
    throw 'Benchmark RPC deadline exceeded.'
}

function Invoke-BenchmarkTool([string]$Name, [object]$Arguments, [switch]$AllowDomainError) {
    $result = Invoke-BenchmarkRpc 'tools/call' @{ name = $Name; arguments = $Arguments }
    if ($result.structuredContent.error.code -eq 'OUTCOME_UNKNOWN') {
        $firstAttemptMs = $script:lastRpcMs
        $script:transportRetries.Add(@{ tool = $Name; request_id = $Arguments.request_id; code = 'OUTCOME_UNKNOWN'; retry = 'exact envelope once on same sidecar/client/session' })
        $result = Invoke-BenchmarkRpc 'tools/call' @{ name = $Name; arguments = $Arguments }
        $script:lastRpcMs += $firstAttemptMs
    }
    if ($result.isError -and -not $AllowDomainError) { throw "Benchmark tool failed: $($result.structuredContent.error.code)" }
    return $result
}

function New-BenchmarkMutation([object]$Action) {
    if ($script:requestId -eq [uint64]::MaxValue) { throw 'Request counter exhausted.' }
    $script:requestId++
    return @{ session_id = $sessionId; client_id = $clientId; request_id = $script:requestId.ToString(); action = $Action }
}

function Invoke-BenchmarkEdit([object]$Commands) {
    $mutation = New-BenchmarkMutation @{ op = 'batch'; target = $script:target; commands = @($Commands) }
    $script:target = (Invoke-BenchmarkTool 'roko_edit' $mutation).structuredContent.version
}

function Measure-BenchmarkPreview {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $mutation = New-BenchmarkMutation $null
    $mutation.Remove('action')
    $mutation.target = $script:target
    $job = (Invoke-BenchmarkTool 'roko_preview' $mutation).structuredContent.job
    $script:activeJobs.Add($job.job_id) | Out-Null
    $deadline = [DateTime]::UtcNow.AddSeconds(60)
    do {
        $result = Invoke-BenchmarkTool 'roko_job' @{ session_id = $sessionId; action = @{ op = 'poll'; job_id = $job.job_id } }
        if ($result.structuredContent.settled) { break }
        if ([DateTime]::UtcNow -ge $deadline) { throw 'Preview job deadline exceeded.' }
        Start-Sleep -Milliseconds 20
    } while ($true)
    $timer.Stop()
    if ($result.structuredContent.status -ne 'succeeded') { throw 'Preview failed.' }
    $images = @($result.content | Where-Object { $_.type -eq 'image' -and $_.mimeType -eq 'image/png' })
    if ($images.Count -ne 1) { throw 'Missing PNG preview image.' }
    $script:lastPreviewBytes = [Convert]::FromBase64String($images[0].data)
    if ($result.structuredContent.output.version.revision -ne $script:target.revision) { throw 'Preview revision mismatch.' }
    $mutation = New-BenchmarkMutation @{ op = 'forget'; job_id = $job.job_id }
    $mutation.action.request_id = $mutation.request_id
    $mutation.Remove('request_id')
    Invoke-BenchmarkTool 'roko_job' $mutation | Out-Null
    $script:activeJobs.Remove($job.job_id) | Out-Null
    return $timer.Elapsed.TotalMilliseconds
}

function Get-BenchmarkSummary([double[]]$Samples) {
    $sorted = @($Samples | Sort-Object)
    return @{ count = $sorted.Count; median_ms = $sorted[[int][Math]::Ceiling($sorted.Count * 0.5) - 1]; p95_nearest_rank_ms = $sorted[[int][Math]::Ceiling($sorted.Count * 0.95) - 1]; max_ms = $sorted[-1]; samples_ms = $Samples }
}

function Close-BenchmarkDocument {
    $deadline = [DateTime]::UtcNow.AddSeconds(60)
    do {
        $result = Invoke-BenchmarkTool 'roko_edit' (New-BenchmarkMutation @{ op = 'close'; target = $script:target }) -AllowDomainError
        if (-not $result.isError) { return }
        if ($result.structuredContent.error.code -ne 'DOCUMENT_BUSY') { throw "Cannot close benchmark document: $($result.structuredContent.error.code)" }
        if ([DateTime]::UtcNow -ge $deadline) { throw 'Desktop preview did not release the benchmark document.' }
        Start-Sleep -Milliseconds 20
    } while ($true)
}

try {
    $started = $process.Start()
    if (-not $started) { throw 'Benchmark sidecar did not start.' }
    $stderr = $process.StandardError.ReadToEndAsync()
    Invoke-BenchmarkRpc 'initialize' @{ protocolVersion = '2025-11-25'; capabilities = @{}; clientInfo = @{ name = 'roko-desktop-benchmark'; version = '1' } } | Out-Null
    $process.StandardInput.WriteLine('{"jsonrpc":"2.0","method":"notifications/initialized"}')
    $session = (Invoke-BenchmarkTool 'roko_session' @{}).structuredContent
    if ($session.mode -ne 'attached') { throw 'Benchmark requires attached mode.' }
    $sessionId = $session.session_id
    $clientId = $session.client_id
    $script:requestId = [uint64]::Parse($session.next_request_id) - 1
    $documents = (Invoke-BenchmarkTool 'roko_document' @{ session_id = $sessionId }).structuredContent.documents
    if (@($documents).Count -ne 0) { throw 'Use a dedicated empty desktop session for this benchmark.' }
    $desktop.Refresh()
    $baselineWorkingSet = $desktop.WorkingSet64
    $cases = @(@{ size = 32; layers = 1 }, @{ size = 256; layers = 8 }, @{ size = 1024; layers = 1 }, @{ size = 1024; layers = 16 })
    foreach ($case in $cases) {
        Write-Output "START: $($case.size)x$($case.size), $($case.layers) layers"
        $script:sampledWorkingSet = [long]0
        $desktop.Refresh()
        $cpuBefore = $desktop.TotalProcessorTime.TotalMilliseconds
        $caseTimer = [Diagnostics.Stopwatch]::StartNew()
        $caseStartedQpc = [Diagnostics.Stopwatch]::GetTimestamp()
        $id = "bench-$($case.size)-$($case.layers)-$([guid]::NewGuid().ToString('N').Substring(0,8))"
        $mutation = New-BenchmarkMutation @{ op = 'create'; document_id = $id; width = $case.size; height = $case.size }
        $script:target = (Invoke-BenchmarkTool 'roko_edit' $mutation).structuredContent.document.version
        for ($layer = 1; $layer -le $case.layers; $layer++) {
            Invoke-BenchmarkEdit @(
                @{ op = 'create_layer'; layer_id = $layer.ToString(); name = "Layer $layer" },
                @{ op = 'write_pixels'; layer_id = $layer.ToString(); rect = @{ x = 0; y = 0; width = $case.size; height = $case.size }; pixels = @{ encoding = 'solid'; rgba = @((($layer * 31) % 256), (($layer * 67) % 256), 180, 96) } }
            )
        }
        $null = Measure-BenchmarkPreview
        $edits = [System.Collections.Generic.List[double]]::new()
        for ($iteration = 0; $iteration -lt $EditSamples; $iteration++) {
            Invoke-BenchmarkEdit @(@{ op = 'write_pixels'; layer_id = $case.layers.ToString(); rect = @{ x = $iteration % $case.size; y = 0; width = 1; height = 1 }; pixels = @{ encoding = 'solid'; rgba = @($iteration, 200, 50, 128) } })
            $edits.Add($script:lastRpcMs)
            Start-Sleep -Milliseconds 25
        }
        $previews = [System.Collections.Generic.List[double]]::new()
        for ($iteration = 0; $iteration -lt $PreviewSamples; $iteration++) { $previews.Add((Measure-BenchmarkPreview)) }
        $caseTimer.Stop()
        $caseFinishedQpc = [Diagnostics.Stopwatch]::GetTimestamp()
        [IO.File]::WriteAllBytes((Join-Path $outputPath "case-$($case.size)-$($case.layers).png"), $script:lastPreviewBytes)
        $desktop.Refresh()
        $script:caseResults.Add(@{
            size = $case.size; layers = $case.layers; preview_png_sha256 = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($script:lastPreviewBytes)); edit_ack = (Get-BenchmarkSummary $edits.ToArray()); preview_png_ready = (Get-BenchmarkSummary $previews.ToArray())
            sampled_peak_working_set_bytes = $script:sampledWorkingSet; process_lifetime_peak_working_set_bytes = $desktop.PeakWorkingSet64
            private_bytes_after = $desktop.PrivateMemorySize64; desktop_cpu_ms = $desktop.TotalProcessorTime.TotalMilliseconds - $cpuBefore; elapsed_ms = $caseTimer.Elapsed.TotalMilliseconds
            started_qpc = $caseStartedQpc.ToString([Globalization.CultureInfo]::InvariantCulture); finished_qpc = $caseFinishedQpc.ToString([Globalization.CultureInfo]::InvariantCulture)
        })
        $script:caseResults[-1] | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $outputPath "case-$($case.size)-$($case.layers).json")
        Write-Output "DONE: $($case.size)x$($case.size), $($case.layers) layers"
        if ($case.size -eq 1024 -and $case.layers -eq 16 -and $HoldLastCaseSeconds -gt 0) { Start-Sleep -Seconds $HoldLastCaseSeconds }
        if ($SettleEachCaseSeconds -gt 0) { Start-Sleep -Seconds $SettleEachCaseSeconds }
        Close-BenchmarkDocument
        $script:target = $null
    }
} catch {
    $script:failure = $_.Exception.Message
    throw
} finally {
    if ($started) {
        $report = @{
            schema_version = 1; after_case_settle_seconds = $SettleEachCaseSeconds; last_case_extra_hold_seconds = $HoldLastCaseSeconds; transport_retries = @($script:transportRetries.ToArray()); script_sha256 = $scriptHash; measured_at_utc = [DateTime]::UtcNow.ToString('o'); failure = $script:failure; cases = @($script:caseResults.ToArray())
            baseline_working_set_bytes = $baselineWorkingSet; profile = $BuildProfile; operating_system = [Environment]::OSVersion.VersionString; server_sha256 = (Get-FileHash -LiteralPath $serverPath).Hash
            desktop_sha256 = (Get-FileHash -LiteralPath $desktop.Path).Hash; logical_processors = [Environment]::ProcessorCount
            desktop_process_id = $DesktopProcessId; qpc_frequency = [Diagnostics.Stopwatch]::Frequency
            measurement = 'PowerShell MCP stdio round trips to a separate visible desktop; CPU preview plus PNG transport; working set sampled after RPC; peak working set is process lifetime. Includes measurement overhead. Not GPU FPS, input-to-photon latency or Linux RSS.'
            unfinished_target = $script:target; unfinished_jobs = @($script:activeJobs)
        }
        $report | ConvertTo-Json -Depth 20 | Set-Content -LiteralPath (Join-Path $outputPath 'desktop-benchmark.json')
        $process.StandardInput.Close()
        if (-not $process.WaitForExit(5000)) { $process.Kill(); $process.WaitForExit() }
    }
    $process.Dispose()
}
