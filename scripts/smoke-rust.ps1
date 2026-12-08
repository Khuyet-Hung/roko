[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
$smokeRoot = Join-Path $repoRoot '.local\toolchain-smoke'
$cargoCommand = Get-Command cargo -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
$cargoRoot = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$cargoPath = if ($cargoCommand) { $cargoCommand.Source } else { Join-Path $cargoRoot 'bin\cargo.exe' }
if (-not (Test-Path -LiteralPath $cargoPath)) { throw 'Cargo is not available. Run scripts/doctor.ps1 first.' }

New-Item -ItemType Directory -Path (Join-Path $smokeRoot 'src') -Force | Out-Null
@'
[package]
name = "roko-toolchain-smoke"
version = "0.1.0"
edition = "2024"
publish = false

[workspace]
'@ | Set-Content -LiteralPath (Join-Path $smokeRoot 'Cargo.toml') -Encoding utf8
@'
fn main() {
    println!("Roko Rust toolchain: compile, link and run OK");
}
'@ | Set-Content -LiteralPath (Join-Path $smokeRoot 'src\main.rs') -Encoding utf8

$manifest = Join-Path $smokeRoot 'Cargo.toml'
foreach ($step in @('fmt', 'clippy', 'run')) {
    $cargoArgs = switch ($step) {
        'fmt' { @('fmt', '--manifest-path', $manifest, '--', '--check') }
        'clippy' { @('clippy', '--offline', '--manifest-path', $manifest, '--', '-D', 'warnings') }
        'run' { @('run', '--offline', '--manifest-path', $manifest) }
    }
    & $cargoPath @cargoArgs
    if ($LASTEXITCODE -ne 0) { throw "Toolchain smoke check failed: $step" }
}
Write-Output 'PASS: fmt, clippy, compile, MSVC link and executable run.'
