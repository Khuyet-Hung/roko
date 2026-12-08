[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Endpoint,
    [Parameter(Mandatory)][string]$Server,
    [string]$DocumentId = 'desktop-smoke',
    [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$EvidenceName = 'desktop',
    [switch]$PaintProbe
)

$ErrorActionPreference = 'Stop'
$repositoryRoot = Split-Path -Parent $PSScriptRoot
$evidenceDirectory = Join-Path $repositoryRoot '.local/desktop-evidence'
New-Item -ItemType Directory -Path $evidenceDirectory -Force | Out-Null
$script:rpcId = 0
$script:businessId = [uint64]0
$script:transcript = [System.Collections.Generic.List[object]]::new()
$process = [System.Diagnostics.Process]::new()
$started = $false
$process.StartInfo.FileName = (Resolve-Path -LiteralPath $Server).Path
$process.StartInfo.ArgumentList.Add('--connect')
$process.StartInfo.ArgumentList.Add((Resolve-Path -LiteralPath $Endpoint).Path)
$process.StartInfo.UseShellExecute = $false
$process.StartInfo.CreateNoWindow = $true
$process.StartInfo.RedirectStandardInput = $true
$process.StartInfo.RedirectStandardOutput = $true
$process.StartInfo.RedirectStandardError = $true

function Invoke-Rpc([string]$Method, [object]$Parameters) {
    $script:rpcId++
    $request = @{ jsonrpc = '2.0'; id = $script:rpcId; method = $Method; params = $Parameters }
    $process.StandardInput.WriteLine(($request | ConvertTo-Json -Depth 50 -Compress))
    $deadline = [DateTime]::UtcNow.AddSeconds(20)
    while ([DateTime]::UtcNow -lt $deadline) {
        $line = $process.StandardOutput.ReadLineAsync()
        if (-not $line.Wait(20000)) { throw 'MCP response timed out.' }
        if ($null -eq $line.Result) { throw 'MCP stdout closed before a response.' }
        $response = $line.Result | ConvertFrom-Json -Depth 60
        if ($response.id -ne $request.id) { continue }
        if ($response.error) { throw "MCP RPC error: $($response.error.code)" }
        return $response.result
    }
    throw 'MCP response deadline exceeded.'
}

function Invoke-Tool([string]$Name, [object]$Arguments) {
    $result = Invoke-Rpc 'tools/call' @{ name = $Name; arguments = $Arguments }
    $script:transcript.Add(@{ tool = $Name; arguments = $Arguments; result = $result.structuredContent })
    if ($result.isError) { throw "Roko tool failed: $($result.structuredContent.error.code)" }
    return $result
}

function Get-RequestId {
    if ($script:businessId -eq [uint64]::MaxValue) { throw 'Request counter exhausted.' }
    $script:businessId++
    return $script:businessId.ToString()
}

function Wait-Job([object]$Job) {
    $deadline = [DateTime]::UtcNow.AddSeconds(20)
    while ([DateTime]::UtcNow -lt $deadline) {
        $result = Invoke-Tool 'roko_job' @{ session_id = $sessionId; action = @{ op = 'poll'; job_id = $Job.job_id } }
        if ($result.structuredContent.settled) {
            if ($result.structuredContent.status -ne 'succeeded') { throw "Job failed: $($result.structuredContent.status)" }
            return $result
        }
        Start-Sleep -Milliseconds 10
    }
    throw 'Roko job did not settle.'
}

function Remove-JobRecord([object]$Job) {
    Invoke-Tool 'roko_job' @{ session_id = $sessionId; client_id = $clientId; action = @{ op = 'forget'; request_id = (Get-RequestId); job_id = $Job.job_id } } | Out-Null
}

try {
    if (-not $process.Start()) { throw 'MCP sidecar could not start.' }
    $started = $true
    $stderr = $process.StandardError.ReadToEndAsync()
    Invoke-Rpc 'initialize' @{ protocolVersion = '2025-11-25'; capabilities = @{}; clientInfo = @{ name = 'roko-desktop-verification'; version = '1' } } | Out-Null
    $process.StandardInput.WriteLine('{"jsonrpc":"2.0","method":"notifications/initialized","params":{}}')
    $session = (Invoke-Tool 'roko_session' @{}).structuredContent
    if ($session.mode -ne 'attached') { throw 'Verification requires attached mode.' }
    $sessionId = $session.session_id
    $clientId = $session.client_id
    $script:businessId = [uint64]::Parse($session.next_request_id) - 1
    $documents = (Invoke-Tool 'roko_document' @{ session_id = $sessionId }).structuredContent.documents
    $document = @($documents | Where-Object { $_.version.document_id -eq $DocumentId })
    if ($document.Count -ne 1) { throw 'Expected exactly one verification document created in the GUI.' }
    $document = $document[0]
    $target = $document.version
    if ($PaintProbe) {
        if ($document.width -lt 4 -or $document.height -lt 4 -or $document.layers.Count -eq 0) { throw 'Probe needs a canvas of at least 4x4 and a layer.' }
        $layer = $document.layers[-1].layer_id
        $edit = Invoke-Tool 'roko_edit' @{ session_id = $sessionId; client_id = $clientId; request_id = (Get-RequestId); action = @{
            op = 'batch'; target = $target; commands = @(@{ op = 'write_pixels'; layer_id = $layer; rect = @{ x = 1; y = 1; width = 3; height = 3 }; pixels = @{ encoding = 'solid'; rgba = @(78, 216, 158, 255) } })
        } }
        $target = $edit.structuredContent.version
    }
    $job = (Invoke-Tool 'roko_preview' @{ session_id = $sessionId; client_id = $clientId; request_id = (Get-RequestId); target = $target }).structuredContent.job
    $preview = Wait-Job $job
    $image = @($preview.content | Where-Object { $_.type -eq 'image' -and $_.mimeType -eq 'image/png' })
    if ($image.Count -ne 1) { throw 'Expected actual MCP PNG image content.' }
    $bytes = [Convert]::FromBase64String($image[0].data)
    $previewPath = Join-Path $evidenceDirectory "$EvidenceName-preview.png"
    [System.IO.File]::WriteAllBytes($previewPath, $bytes)
    Remove-JobRecord $job
    $job = (Invoke-Tool 'roko_file' @{ session_id = $sessionId; client_id = $clientId; request_id = (Get-RequestId); action = @{ op = 'export'; target = $target; path = "$EvidenceName.png" } }).structuredContent.job
    $export = Wait-Job $job
    $expectedHash = [Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData($bytes))
    $actualHash = (Get-FileHash -LiteralPath $export.structuredContent.output.path -Algorithm SHA256).Hash
    if ($actualHash -ne $expectedHash) { throw 'Export differs from the same-version preview.' }
    Remove-JobRecord $job
    $script:transcript | ConvertTo-Json -Depth 60 | Set-Content -LiteralPath (Join-Path $evidenceDirectory "$EvidenceName-transcript.json")
    [pscustomobject]@{ Document = $DocumentId; Revision = $target.revision; Mode = $session.mode; ExportMatchesPreview = $true; Preview = $previewPath; Export = $export.structuredContent.output.path }
} finally {
    if ($started -and -not $process.HasExited) {
        $process.StandardInput.Close()
        if (-not $process.WaitForExit(5000)) { $process.Kill(); $process.WaitForExit() }
    }
    $process.Dispose()
}
