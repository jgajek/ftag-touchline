Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!define VERSION "0.23.27"
!define APPNAME "Touchline"
Name "Touchline - FTG Save Editor"
OutFile "..\dist\Touchline-Setup-${VERSION}.exe"
InstallDir "$LOCALAPPDATA\Programs\Touchline"
InstallDirRegKey HKCU "Software\Touchline" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Touchline FTG Save Editor"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "Touchline Setup"
VIAddVersionKey "LegalCopyright" "Touchline contributors"
!define MUI_ICON "..\src-tauri\icons\icon.ico"
!define MUI_UNICON "..\src-tauri\icons\icon.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TEXT "Install the local Football, Tactics and Glory savegame editor.$\r$\n$\r$\nThis installer adds Touchline to Windows Installed apps and creates Start menu and optional desktop shortcuts. It does not modify the game or its saves.$\r$\n$\r$\nMicrosoft Edge WebView2 Runtime is required."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Touchline.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open Touchline"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH
!insertmacro MUI_LANGUAGE "English"
Var TestMode
Var RegKey
Var ShortcutName
Function .onInit
  SetShellVarContext current
  StrCpy $TestMode "0"
  ${GetParameters} $R0
  ${GetOptions} $R0 "/TESTMODE=" $TestMode
  ${If} $TestMode == "1"
    StrCpy $RegKey "Touchline.Test"
    StrCpy $ShortcutName "Touchline Test"
  ${Else}
    StrCpy $RegKey "Touchline"
    StrCpy $ShortcutName "Touchline"
  ${EndIf}
FunctionEnd
Section "Touchline application (required)" SecApp
  SectionIn RO
  SetOutPath "$INSTDIR"
  ClearErrors
  File /oname=Touchline.exe "..\src-tauri\target\release\ftag-editor.exe"
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONSTOP "Close Touchline, then run this installer again."
    SetErrorLevel 2
    Abort
  ${EndIf}
  File /oname=README.md "..\README.md"
  SetOutPath "$INSTDIR\docs"
  File "..\docs\*.md"
  SetOutPath "$INSTDIR\docs\screenshots"
  File "..\docs\screenshots\*.png"
  SetOutPath "$INSTDIR"
  WriteINIStr "$INSTDIR\install.ini" "Install" "TestMode" "$TestMode"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\$RegKey" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\$RegKey" "DisplayName" "$ShortcutName - FTG Save Editor"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\$RegKey" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\$RegKey" "Publisher" "Touchline"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\$RegKey" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\$RegKey" "DisplayIcon" "$INSTDIR\Touchline.exe,0"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\$RegKey" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\$RegKey" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\$RegKey" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\$RegKey" "NoRepair" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\$RegKey" "EstimatedSize" 24000
  CreateDirectory "$SMPROGRAMS\$ShortcutName"
  CreateShortcut "$SMPROGRAMS\$ShortcutName\Touchline.lnk" "$INSTDIR\Touchline.exe"
  CreateShortcut "$SMPROGRAMS\$ShortcutName\Uninstall.lnk" "$INSTDIR\Uninstall.exe"
SectionEnd
Section "Desktop shortcut" SecDesktop
  CreateShortcut "$DESKTOP\$ShortcutName.lnk" "$INSTDIR\Touchline.exe"
SectionEnd
!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
!insertmacro MUI_DESCRIPTION_TEXT ${SecApp} "Install Touchline for your Windows account, including an uninstaller and Start menu shortcuts."
!insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Add a Touchline shortcut to your desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_END
Function un.onInit
  SetShellVarContext current
  ReadINIStr $TestMode "$INSTDIR\install.ini" "Install" "TestMode"
  ${If} $TestMode == "1"
    StrCpy $RegKey "Touchline.Test"
    StrCpy $ShortcutName "Touchline Test"
  ${Else}
    StrCpy $RegKey "Touchline"
    StrCpy $ShortcutName "Touchline"
  ${EndIf}
FunctionEnd
Section "Uninstall"
  ClearErrors
  Delete "$INSTDIR\Touchline.exe"
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONSTOP "Close Touchline and run the uninstaller again."
    SetErrorLevel 2
    Abort
  ${EndIf}
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\docs\ALLOCATION.md"
  Delete "$INSTDIR\docs\CLUB-IMPORT.md"
  Delete "$INSTDIR\docs\MANAGER.md"
  Delete "$INSTDIR\docs\CLUB-ADVISOR.md"
  Delete "$INSTDIR\docs\PLAY-CALCULATOR.md"
  Delete "$INSTDIR\docs\EDITOR-RULES-AUDIT.md"
  Delete "$INSTDIR\docs\FORMATION-REASONING.md"
  Delete "$INSTDIR\docs\GOAL-ACCEPTANCE.md"
  Delete "$INSTDIR\docs\MATCH-SIMULATION.md"
  Delete "$INSTDIR\docs\REAL_WORLD_IMPORT.md"
  Delete "$INSTDIR\docs\RECOMMENDER-COVERAGE.md"
  Delete "$INSTDIR\docs\ROLE_PROFILES.md"
  Delete "$INSTDIR\docs\STARTUP-RNG-BOUNDARY.md"
  Delete "$INSTDIR\docs\TACTICAL-PRINCIPLES.md"
  Delete "$INSTDIR\docs\RELEASING.md"
  Delete "$INSTDIR\docs\screenshots\match-advisor.png"
  Delete "$INSTDIR\docs\screenshots\squad-planning.png"
  Delete "$INSTDIR\docs\screenshots\player-development.png"
  Delete "$INSTDIR\docs\screenshots\contracts-transfers.png"
  RMDir "$INSTDIR\docs\screenshots"
  RMDir "$INSTDIR\docs"
  Delete "$INSTDIR\install.ini"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$DESKTOP\$ShortcutName.lnk"
  Delete "$SMPROGRAMS\$ShortcutName\Touchline.lnk"
  Delete "$SMPROGRAMS\$ShortcutName\Uninstall.lnk"
  RMDir "$SMPROGRAMS\$ShortcutName"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\$RegKey"
  DeleteRegKey HKCU "Software\$RegKey"
  ; Imported images and WebView data are user data and deliberately retained.
SectionEnd
