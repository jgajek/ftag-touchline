param([string]$NsisPath = "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe", [switch]$SkipBuild)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    if (-not $SkipBuild) {
        cargo build --release --features custom-protocol --manifest-path src-tauri/Cargo.toml
        if ($LASTEXITCODE -ne 0) { throw 'Rust build failed' }
    }
    if (-not (Test-Path -LiteralPath $NsisPath)) { throw 'Install NSIS, then pass -NsisPath with its makensis.exe path.' }
    New-Item -ItemType Directory -Path dist -Force | Out-Null
    & $NsisPath /INPUTCHARSET UTF8 /V2 installer\Touchline.nsi
    if ($LASTEXITCODE -ne 0) { throw 'Installer build failed' }
    Copy-Item -LiteralPath src-tauri\target\release\ftag-editor.exe -Destination dist\Touchline.exe -Force
    Copy-Item -LiteralPath README.md -Destination dist\README.md -Force
    New-Item -ItemType Directory -Path dist\docs -Force | Out-Null
    Get-ChildItem -LiteralPath docs -Filter '*.md' -File | Copy-Item -Destination dist\docs -Force
    Copy-Item -LiteralPath docs\screenshots -Destination dist\docs -Recurse -Force
} finally { Pop-Location }
