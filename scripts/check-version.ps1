param([string]$Tag = '')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$cargo = Get-Content -LiteralPath (Join-Path $root 'src-tauri/Cargo.toml') -Raw
if ($cargo -notmatch '(?ms)^\[package\]\s*.*?^version\s*=\s*"([^"]+)"') { throw 'Cargo package version missing' }
$version = $Matches[1]
if ($version -notmatch '^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$') { throw "Invalid release version: $version" }
$config = Get-Content -LiteralPath (Join-Path $root 'src-tauri/tauri.conf.json') -Raw | ConvertFrom-Json
if ($config.version -ne $version) { throw 'Tauri and Cargo versions differ' }
$lock = Get-Content -LiteralPath (Join-Path $root 'src-tauri/Cargo.lock') -Raw
if ($lock -notmatch '(?ms)^\[\[package\]\]\s*name = "ftag-editor"\s*version = "([^"]+)"' -or $Matches[1] -ne $version) { throw 'Cargo.lock package version differs' }
$installer = Get-Content -LiteralPath (Join-Path $root 'installer/Touchline.nsi') -Raw
if ($installer -notmatch '(?m)^!define VERSION "([^"]+)"' -or $Matches[1] -ne $version) { throw 'Installer version differs' }
if ($Tag -and $Tag -cne "v$version") { throw "Tag $Tag does not match v$version" }
if (-not (Test-Path -LiteralPath (Join-Path $root "releases/$version.md"))) { throw "Missing releases/$version.md" }
Write-Output $version
