[CmdletBinding()]
param([string]$OutputDirectory = '.local/tools/godot-4.7.2')

$ErrorActionPreference = 'Stop'
$version = '4.7.2'
$repository = Split-Path -Parent $PSScriptRoot
$directory = [IO.Path]::GetFullPath((Join-Path $repository $OutputDirectory))
if (Test-Path -LiteralPath $directory) { throw 'Use a new directory for the verified Godot runtime.' }
$null = New-Item -ItemType Directory -Path $directory
$platformName = if ($IsWindows) { 'win64.exe' } elseif ($IsLinux) { 'linux.x86_64' } else { throw 'Godot verification supports Windows/Linux x64.' }
$archiveName = "Godot_v$version-stable_$platformName.zip"
$base = "https://github.com/godotengine/godot-builds/releases/download/$version-stable"
$archive = Join-Path $directory $archiveName
Invoke-WebRequest -Uri "$base/$archiveName" -OutFile $archive
$checksums = Join-Path $directory 'SHA512-SUMS.txt'
Invoke-WebRequest -Uri "$base/SHA512-SUMS.txt" -OutFile $checksums
$line = @(Get-Content -LiteralPath $checksums | Where-Object { $_.EndsWith($archiveName) })
if ($line.Count -ne 1 -or $line[0].Substring(0,128) -ne (Get-FileHash -LiteralPath $archive -Algorithm SHA512).Hash) { throw 'Official Godot SHA512 mismatch.' }
Expand-Archive -LiteralPath $archive -DestinationPath $directory
$executable = Join-Path $directory "Godot_v$version-stable_$platformName"
if ($IsLinux) { & chmod +x $executable; if ($LASTEXITCODE -ne 0) { throw 'Godot chmod failed.' } }
$result = [ordered]@{ engine_version = $version; executable = $executable; sha256 = (Get-FileHash -LiteralPath $executable).Hash; official_archive_sha512 = (Get-FileHash -LiteralPath $archive -Algorithm SHA512).Hash }
$result | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $directory 'installation.json') -Encoding utf8
Write-Output "PASS: official Godot checksum verified; executable $executable"
