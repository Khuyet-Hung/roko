[CmdletBinding()]
param([string]$OutputDirectory = '.local/godot-package')

$ErrorActionPreference = 'Stop'
$repository = Split-Path -Parent $PSScriptRoot
$output = [IO.Path]::GetFullPath((Join-Path $repository $OutputDirectory))
if (Test-Path -LiteralPath $output) { throw 'Use a new output directory to preserve artifacts.' }
$stage = Join-Path $output 'stage'
$addons = Join-Path $stage 'addons'
$null = New-Item -ItemType Directory -Path $addons -Force
Copy-Item -LiteralPath (Join-Path $repository 'tools/godot/addons/roko_importer') -Destination $addons -Recurse
$readme = @'
# Roko SpriteFrames for Godot 4.7.2

Extract the addons folder into your Godot project and enable Roko SpriteFrames in Project Settings > Plugins.

Copy sheet.png and sheet.json from a new Roko spritesheet export into one asset folder under res://. Rename the copied JSON to sheet.rokosheet. Assign that resource to AnimatedSprite2D.sprite_frames and set Texture Filter to Nearest. Play all_frames or tag_<id>.

For updates, close Godot, replace both files at the same paths, reopen and click Reimport for sheet.rokosheet. Preserve the .import file. Timing follows Roko frame milliseconds at speed_scale 1 using a 1000 FPS base and integer millisecond durations, preserving even 1 ms. This timebase is not a rendering FPS guarantee. animation/loop is a Godot import option. Tag display names and source IDs are in resource metadata.

No C# dependency. No engine binary or fixture/test plugin is included. Full workflow and evidence: https://github.com/Khuyet-Hung/roko/tree/main/tools/godot
'@
[IO.File]::WriteAllText((Join-Path $stage 'README.md'), $readme, [Text.UTF8Encoding]::new($false))
$manifest = Get-ChildItem -LiteralPath $stage -File -Recurse | Sort-Object FullName | ForEach-Object { [ordered]@{ path = [IO.Path]::GetRelativePath($stage, $_.FullName).Replace('\','/'); sha256 = (Get-FileHash -LiteralPath $_.FullName).Hash.ToLowerInvariant() } }
$manifest | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $stage 'manifest.json') -Encoding utf8
$archive = Join-Path $output 'roko-godot-importer.zip'
Compress-Archive -Path (Join-Path $stage 'addons'),(Join-Path $stage 'README.md'),(Join-Path $stage 'manifest.json') -DestinationPath $archive
Get-FileHash -LiteralPath $archive -Algorithm SHA256 | Format-List
Write-Output "PASS: addon-only package at $archive"
