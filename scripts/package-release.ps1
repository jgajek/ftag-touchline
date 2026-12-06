param([string]$NsisPath = "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe", [switch]$SkipBuild)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$version = & (Join-Path $PSScriptRoot 'check-version.ps1')
& (Join-Path $root 'build-installer.ps1') -NsisPath $NsisPath -SkipBuild:$SkipBuild
$dist = Join-Path $root 'dist'
$portable = Join-Path $dist "Touchline-$version-windows-x64.zip"
$notes = Join-Path $dist "Touchline-$version-release-notes.md"
Copy-Item -LiteralPath (Join-Path $root "releases/$version.md") -Destination $notes -Force
Compress-Archive -LiteralPath (Join-Path $dist 'Touchline.exe'), (Join-Path $dist 'README.md'), (Join-Path $dist 'docs') -DestinationPath $portable -Force
$assets = @((Join-Path $dist "Touchline-Setup-$version.exe"), $portable, $notes)
$lines = foreach ($asset in $assets) {
    $hash = (Get-FileHash -LiteralPath $asset -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $([IO.Path]::GetFileName($asset))"
}
[IO.File]::WriteAllLines((Join-Path $dist 'SHA256SUMS.txt'), $lines, [Text.UTF8Encoding]::new($false))
Write-Output "Packaged Touchline $version with SHA256SUMS.txt"
