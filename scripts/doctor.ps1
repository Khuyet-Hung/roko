[CmdletBinding()]
param([switch]$Strict)

$ErrorActionPreference = 'Stop'
$checks = [System.Collections.Generic.List[object]]::new()

function Add-Check {
    param([string]$Name, [bool]$Ready, [string]$Detail)
    $checks.Add([pscustomobject]@{
        Name = $Name
        Status = $(if ($Ready) { 'OK' } else { 'MISSING/UNVERIFIED' })
        Detail = $Detail
    })
}

function Find-Tool {
    param([string]$Name)
    $found = Get-Command $Name -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($found) { return $found.Source }
    if ($Name -in @('rustup', 'rustc', 'cargo')) {
        $cargoRoot = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
        $candidate = Join-Path $cargoRoot "bin\$Name.exe"
        if (Test-Path -LiteralPath $candidate) { return $candidate }
    }
    return $null
}

foreach ($name in @('git', 'rg', 'rustup', 'rustc', 'cargo')) {
    $toolPath = Find-Tool $name
    if ($toolPath) {
        try {
            $version = & $toolPath --version 2>&1
            Add-Check $name ($LASTEXITCODE -eq 0) (($version | Select-Object -First 1 | Out-String).Trim())
        } catch { Add-Check $name $false $_.Exception.Message }
    } else { Add-Check $name $false 'Not found in PATH or standard Cargo location.' }
}

$cargoPath = Find-Tool 'cargo'
foreach ($component in @('fmt', 'clippy')) {
    if ($cargoPath) {
        try {
            $version = & $cargoPath $component --version 2>&1
            Add-Check $component ($LASTEXITCODE -eq 0) (($version | Select-Object -First 1 | Out-String).Trim())
        } catch { Add-Check $component $false $_.Exception.Message }
    } else { Add-Check $component $false 'Cargo unavailable.' }
}

$vswhere = if (${env:ProgramFiles(x86)}) { Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe' } else { $null }
if ($vswhere -and (Test-Path -LiteralPath $vswhere)) {
    try {
        $vsPath = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        Add-Check 'MSVC C++ tools' ([bool]$vsPath) (($vsPath | Out-String).Trim())
    } catch { Add-Check 'MSVC C++ tools' $false $_.Exception.Message }
} else { Add-Check 'MSVC C++ tools' $false 'vswhere not found; custom installations need a compile/link check.' }

$sdkRoot = if (${env:ProgramFiles(x86)}) { Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\Lib' } else { $null }
$sdkLibraries = @()
if ($sdkRoot -and (Test-Path -LiteralPath $sdkRoot)) {
    $sdkLibraries = @(Get-ChildItem -LiteralPath $sdkRoot -Directory | Where-Object {
        (Test-Path -LiteralPath (Join-Path $_.FullName 'um\x64\kernel32.lib')) -and
        (Test-Path -LiteralPath (Join-Path $_.FullName 'ucrt\x64\ucrt.lib'))
    } | Select-Object -ExpandProperty Name)
}
Add-Check 'Windows SDK x64' ($sdkLibraries.Count -gt 0) ($sdkLibraries -join ', ')

$checks | Format-Table -Wrap -AutoSize
Write-Output 'This probe does not compile/link Rust or verify a GPU, MCP client, or live UI.'
if ($Strict -and @($checks | Where-Object { $_.Status -ne 'OK' }).Count -gt 0) {
    throw 'Required development tools are missing or unverified. See docs/environment.md.'
}
