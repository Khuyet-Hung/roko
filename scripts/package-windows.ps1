[CmdletBinding()]
param([string]$OutputDirectory = '.local/packages', [string]$TargetDirectory = '')

$ErrorActionPreference = 'Stop'
$repository = Split-Path -Parent $PSScriptRoot
if (-not $TargetDirectory) { $TargetDirectory = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repository 'target' } }
$output = [IO.Path]::GetFullPath((Join-Path $repository $OutputDirectory))
$stage = Join-Path $output 'roko-windows-x64'
if (Test-Path -LiteralPath $stage) { throw 'Use a new output directory; package staging already exists.' }
$null = New-Item -ItemType Directory -Path $stage -Force
foreach ($name in @('roko-desktop.exe', 'roko-cli.exe', 'roko-mcp-server.exe')) {
    $source = Join-Path $TargetDirectory "release/$name"
    if (-not (Test-Path -LiteralPath $source)) { throw "Missing release binary: $source" }
    Copy-Item -LiteralPath $source -Destination $stage
}
Copy-Item -LiteralPath (Join-Path $repository 'docs/portable-windows.md') -Destination (Join-Path $stage 'README.md')
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'start-roko.ps1') -Destination $stage
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'smoke-package.ps1') -Destination $stage
$revision = (& git -C $repository rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0) { throw 'Cannot identify package source revision.' }
$dirty = @(& git -C $repository status --porcelain).Count -ne 0
[ordered]@{ version = '0.1.0'; source_revision = $revision; source_dirty = $dirty; target = 'x86_64-pc-windows-msvc'; toolchain = (& rustc --version); created_utc = [DateTime]::UtcNow.ToString('o') } | ConvertTo-Json | Set-Content (Join-Path $stage 'build.json') -Encoding utf8
$hashes = Get-ChildItem -LiteralPath $stage -File | Sort-Object Name | ForEach-Object { '{0}  {1}' -f (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant(), $_.Name }
$hashes | Set-Content -LiteralPath (Join-Path $stage 'SHA256SUMS.txt') -Encoding utf8
$archive = Join-Path $output 'roko-windows-x64.zip'
Compress-Archive -LiteralPath $stage -DestinationPath $archive
Get-FileHash -LiteralPath $archive -Algorithm SHA256 | Format-List
Write-Output "PASS: portable package at $archive"
