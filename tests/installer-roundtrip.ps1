$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$version = (Get-Content -LiteralPath (Join-Path $workspace 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json).version
$testInstall = [IO.Path]::GetFullPath((Join-Path $workspace "test-output\installer-roundtrip-$version"))
if (-not $testInstall.StartsWith($workspace + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) { throw 'Test installation escaped the workspace' }
if (Test-Path -LiteralPath $testInstall) { throw 'Test installation folder already exists' }
$regPath = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Touchline.Test'
if (Test-Path -LiteralPath $regPath) { throw 'Test uninstall registration already exists' }
$desktopLink = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Touchline Test.lnk'
$menuDir = Join-Path ([Environment]::GetFolderPath('Programs')) 'Touchline Test'
if ((Test-Path -LiteralPath $desktopLink) -or (Test-Path -LiteralPath $menuDir)) { throw 'Test shortcuts already exist' }
$setup = Join-Path $workspace "dist\Touchline-Setup-$version.exe"
$installed = Start-Process -FilePath $setup -ArgumentList @('/S', '/TESTMODE=1', "/D=$testInstall") -WindowStyle Hidden -Wait -PassThru
if ($installed.ExitCode -ne 0) { throw "Installer exit code $($installed.ExitCode)" }
$appPath = Join-Path $testInstall 'Touchline.exe'
if (-not (Test-Path -LiteralPath $appPath)) { throw 'Installed executable missing' }
if (-not (Test-Path -LiteralPath (Join-Path $testInstall 'docs\ALLOCATION.md'))) { throw 'Allocation rules documentation missing' }
if (-not (Test-Path -LiteralPath (Join-Path $testInstall 'docs\CLUB-IMPORT.md'))) { throw 'Club import guide missing' }
if (-not (Test-Path -LiteralPath (Join-Path $testInstall 'docs\MANAGER.md'))) { throw 'Manager guide missing' }
if (-not (Test-Path -LiteralPath (Join-Path $testInstall 'docs\CLUB-ADVISOR.md'))) { throw 'Club advisor guide missing' }
if (-not (Test-Path -LiteralPath (Join-Path $testInstall 'docs\PLAY-CALCULATOR.md'))) { throw 'Calculator guide missing' }
$registration = Get-ItemProperty -LiteralPath $regPath
if ($registration.DisplayVersion -ne $version) { throw 'Wrong registered version' }
if ($registration.UninstallString -ne ('"' + (Join-Path $testInstall 'Uninstall.exe') + '"')) { throw 'Uninstaller command quoting is incorrect' }
$shortcutReader = New-Object -ComObject WScript.Shell
foreach ($link in @($desktopLink, (Join-Path $menuDir 'Touchline.lnk'))) {
    if (-not (Test-Path -LiteralPath $link)) { throw "Shortcut missing: $link" }
    if ($shortcutReader.CreateShortcut($link).TargetPath -ne $appPath) { throw 'Shortcut points to the wrong executable' }
}
$sourceHash = (Get-FileHash -LiteralPath (Join-Path $workspace 'src-tauri\target\release\ftag-editor.exe')).Hash
if ((Get-FileHash -LiteralPath $appPath).Hash -ne $sourceHash) { throw 'Installed executable differs from the release' }
Write-Output 'Verified installed executable, version, uninstall registration and desktop/Start menu shortcuts.'
$uninstalled = Start-Process -FilePath (Join-Path $testInstall 'Uninstall.exe') -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
if ($uninstalled.ExitCode -ne 0) { throw "Uninstaller exit code $($uninstalled.ExitCode)" }
for ($attempt=0; $attempt -lt 40; $attempt++) {
    if (-not (Test-Path -LiteralPath $regPath)) { break }
    Start-Sleep -Milliseconds 250
}
foreach ($path in @($regPath,$desktopLink,$menuDir,$testInstall)) {
    if (Test-Path -LiteralPath $path) { throw "Uninstall left a test artifact: $path" }
}
Write-Output 'Verified uninstall removed the test application, registration and shortcuts.'
