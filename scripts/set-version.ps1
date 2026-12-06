param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$utf8 = [Text.UTF8Encoding]::new($false)
$changes = @(
    @('src-tauri/Cargo.toml', '(?ms)(^\[package\]\s*.*?^version\s*=\s*")[^"]+'),
    @('src-tauri/Cargo.lock', '(?ms)(^\[\[package\]\]\s*name = "ftag-editor"\s*version = ")[^"]+'),
    @('src-tauri/tauri.conf.json', '("version"\s*:\s*")[^"]+'),
    @('installer/Touchline.nsi', '(?m)(^!define VERSION ")[^"]+')
)
foreach ($change in $changes) {
    $path = Join-Path $root $change[0]
    $text = [IO.File]::ReadAllText($path)
    $regex = [regex]::new($change[1])
    if ($regex.Matches($text).Count -ne 1) { throw "Expected one version in $path" }
    $updated = $regex.Replace($text, { param($m) $m.Groups[1].Value + $Version }, 1)
    [IO.File]::WriteAllText($path, $updated, $utf8)
}
Write-Output "Set version $Version. Add releases/$Version.md, then run scripts/check-version.ps1."
