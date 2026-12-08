[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$cargoCommand = Get-Command cargo -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
$cargoRoot = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$cargoPath = if ($cargoCommand) { $cargoCommand.Source } else { Join-Path $cargoRoot 'bin\cargo.exe' }
if (-not (Test-Path -LiteralPath $cargoPath)) { throw 'Cargo not found. Run scripts/doctor.ps1.' }

Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    & $cargoPath fmt --all -- --check
    if ($LASTEXITCODE -ne 0) { throw 'Format check failed.' }
    & $cargoPath clippy --locked --offline --workspace --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'Clippy failed.' }
    & $cargoPath test --locked --offline --workspace
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed.' }
    Write-Output 'PASS: workspace format, clippy and tests.'
} finally {
    Pop-Location
}
