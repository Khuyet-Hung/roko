[CmdletBinding()]
param([string]$OutputDirectory = '.local/animation-workload')

$ErrorActionPreference = 'Stop'
$repository = Split-Path -Parent $PSScriptRoot
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repository 'target' }
$executable = Join-Path $target 'release/examples/animation-workload.exe'
if (-not (Test-Path -LiteralPath $executable)) { throw 'Build cargo build --locked --release -p roko-session --example animation-workload first.' }
$output = [IO.Path]::GetFullPath((Join-Path $repository $OutputDirectory))
if (Test-Path -LiteralPath $output) { throw 'Use a new output directory to preserve previous evidence.' }
$null = New-Item -ItemType Directory -Path $output
$cases = @(@(32, 32, 8, 2), @(256, 256, 32, 4), @(1024, 256, 64, 1))
$reports = @()
foreach ($case in $cases) {
    $name = $case -join '-'
    $directory = Join-Path $output $name
    $null = New-Item -ItemType Directory -Path $directory
    $stdout = Join-Path $directory 'stdout.log'
    $stderr = Join-Path $directory 'stderr.log'
    $arguments = @(('"{0}"' -f $directory)) + @($case | ForEach-Object { [string]$_ })
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $process = Start-Process -FilePath $executable -ArgumentList $arguments -WindowStyle Hidden -RedirectStandardOutput $stdout -RedirectStandardError $stderr -PassThru
    $maximum = 0L
    while (-not $process.HasExited) {
        $process.Refresh()
        $maximum = [Math]::Max($maximum, $process.WorkingSet64)
        Start-Sleep -Milliseconds 20
    }
    $process.WaitForExit()
    $timer.Stop()
    if ($process.ExitCode -ne 0) { throw "Workload $name failed; inspect $stderr" }
    $metrics = @{}
    foreach ($line in Get-Content -LiteralPath $stdout) {
        if ($line -match '^([a-z_]+)=([0-9.]+)$') { $metrics[$Matches[1]] = [double]::Parse($Matches[2], [Globalization.CultureInfo]::InvariantCulture) }
    }
    if ($metrics.verified_frames -ne $case[2]) { throw 'Missing pixel verification result.' }
    $reports += [ordered]@{ case = $case; elapsed_seconds = $timer.Elapsed.TotalSeconds; sampled_peak_working_set_bytes = $maximum; metrics = $metrics; project_sha256 = (Get-FileHash (Join-Path $directory 'animation.roko')).Hash; sheet_sha256 = (Get-FileHash (Join-Path $directory 'animation.spritesheet/sheet.png')).Hash }
}
$report = [ordered]@{ schema = 'roko.animation-workload.v1'; utc = [DateTime]::UtcNow.ToString('o'); os = [Environment]::OSVersion.VersionString; processor = $env:PROCESSOR_IDENTIFIER; rust = (& rustc --version); executable_sha256 = (Get-FileHash $executable).Hash; sampling_ms = 20; build = 'release'; cases = $reports }
$report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $output 'report.json') -Encoding utf8
Write-Output "PASS: animation workload and pixel assertions; report at $output/report.json"
