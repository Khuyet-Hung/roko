[CmdletBinding()]
param([string]$Root = (Join-Path $PSScriptRoot 'projects'))

$ErrorActionPreference = 'Stop'
if (-not (Test-Path -LiteralPath $Root)) { $null = New-Item -ItemType Directory -Path $Root }
& (Join-Path $PSScriptRoot 'roko-desktop.exe') --root $Root
if ($LASTEXITCODE -ne 0) { throw 'Roko desktop failed to start or exited with an error.' }
