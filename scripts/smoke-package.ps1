[CmdletBinding()]
param([string]$PackageDirectory = $PSScriptRoot, [string]$OutputDirectory = (Join-Path $env:TEMP ('roko-package-smoke-' + [guid]::NewGuid().ToString('N'))))

$ErrorActionPreference = 'Stop'
$package = (Resolve-Path -LiteralPath $PackageDirectory).Path
foreach ($line in Get-Content -LiteralPath (Join-Path $package 'SHA256SUMS.txt')) {
    if ($line -notmatch '^([a-fA-F0-9]{64})  ([a-zA-Z0-9_.-]+)$') { throw 'Invalid checksum manifest.' }
    if ((Get-FileHash -LiteralPath (Join-Path $package $Matches[2])).Hash -ne $Matches[1]) { throw "Checksum mismatch: $line" }
}
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Smoke output must be a new directory.' }
$null = New-Item -ItemType Directory -Path $OutputDirectory
$cli = Join-Path $package 'roko-cli.exe'
& $cli demo $OutputDirectory
if ($LASTEXITCODE -ne 0) { throw 'Packaged CLI demo failed.' }
$files = @(Get-ChildItem -LiteralPath $OutputDirectory -Filter '*.roko')
if ($files.Count -ne 1) { throw 'Expected one project from CLI demo.' }
$roundtrip = Join-Path $OutputDirectory 'roundtrip.png'
& $cli export $files[0].FullName $roundtrip
if ($LASTEXITCODE -ne 0) { throw 'Packaged CLI project export failed.' }
$png = Join-Path $OutputDirectory 'potion.png'
if ((Get-FileHash $png).Hash -ne (Get-FileHash $roundtrip).Hash) { throw 'Packaged project roundtrip changed PNG bytes.' }
$start = [Diagnostics.ProcessStartInfo]::new((Join-Path $package 'roko-mcp-server.exe'))
$start.ArgumentList.Add('--root')
$start.ArgumentList.Add($OutputDirectory)
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardInput = $true
$start.RedirectStandardOutput = $true
$start.RedirectStandardError = $true
$process = [Diagnostics.Process]::Start($start)
try {
    $process.StandardInput.WriteLine('{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"package-smoke","version":"1"}}}')
    $response = $process.StandardOutput.ReadLineAsync()
    if (-not $response.Wait(10000)) { throw 'Packaged MCP initialize timed out.' }
    $initialize = $response.Result | ConvertFrom-Json
    if ($initialize.id -ne 1 -or -not $initialize.result.serverInfo) { throw 'Invalid MCP initialize response.' }
    $process.StandardInput.WriteLine('{"jsonrpc":"2.0","method":"notifications/initialized"}')
    $process.StandardInput.WriteLine('{"jsonrpc":"2.0","id":2,"method":"tools/list"}')
    $response = $process.StandardOutput.ReadLineAsync()
    if (-not $response.Wait(10000)) { throw 'Packaged MCP discovery timed out.' }
    $discovery = $response.Result | ConvertFrom-Json
    if ($discovery.id -ne 2 -or $discovery.result.tools.Count -ne 6) { throw 'Expected six packaged MCP tools.' }
    $process.StandardInput.Close()
    if (-not $process.WaitForExit(10000)) { throw 'Packaged MCP did not exit after EOF.' }
    if ($process.ExitCode -ne 0) { throw 'Packaged MCP exited with an error.' }
    [ordered]@{ build = (Get-Content (Join-Path $package 'build.json') -Raw | ConvertFrom-Json); png_sha256 = (Get-FileHash $png).Hash; mcp_tools = $discovery.result.tools.name; protocol = $initialize.result.protocolVersion } | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $OutputDirectory 'smoke.json') -Encoding utf8
} finally {
    if (-not $process.HasExited) { $process.Kill(); $process.WaitForExit() }
    $process.Dispose()
}
Write-Output "PASS: portable checksums, CLI project/PNG roundtrip and real MCP stdio; evidence $OutputDirectory"
