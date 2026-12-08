[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$scriptFiles = Get-ChildItem -LiteralPath $PSScriptRoot -File -Recurse | Where-Object { $_.Extension -in @('.ps1', '.psm1') }
foreach ($scriptFile in $scriptFiles) {
    $parseTokens = $null
    $parseErrors = $null
    [System.Management.Automation.Language.Parser]::ParseFile($scriptFile.FullName, [ref]$parseTokens, [ref]$parseErrors) | Out-Null
    if ($parseErrors.Count -gt 0) { throw "Invalid PowerShell syntax: $($scriptFile.FullName)" }
    if (@($parseTokens | Where-Object { $_.Kind -eq 'Comment' }).Count -gt 0) {
        throw "Code comments are forbidden: $($scriptFile.FullName)"
    }
}
Write-Output 'PASS: PowerShell syntax and no-comment policy.'
