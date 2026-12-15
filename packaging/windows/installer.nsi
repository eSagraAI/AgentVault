; AgentVault per-user installer (no admin required).
; Build with makensis from the NSIS 3.x portable distribution.

Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"

!define APP_NAME "AgentVault"
!ifndef APP_VERSION
  !define APP_VERSION "0.1.0"
!endif
!define APP_PUBLISHER "AgentVault contributors"
!define APP_EXE "agentvault.exe"

!ifndef SOURCE_DIR
  !define SOURCE_DIR "..\..\dist\AgentVault-0.1.0-windows-x64"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "..\..\dist\AgentVault-Setup-0.1.0.exe"
!endif
!ifndef ICON_FILE
  !define ICON_FILE "..\..\assets\branding\agentvault.ico"
!endif

Name "${APP_NAME} ${APP_VERSION}"
BrandingText "${APP_NAME} ${APP_VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "Software\AgentVault" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

VIProductVersion "0.1.0.0"
VIAddVersionKey /LANG=1033 "ProductName" "${APP_NAME}"
VIAddVersionKey /LANG=1033 "ProductVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=1033 "FileVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=1033 "FileDescription" "AgentVault installer"
VIAddVersionKey /LANG=1033 "CompanyName" "${APP_PUBLISHER}"
VIAddVersionKey /LANG=1033 "LegalCopyright" "MIT License"

!define MUI_ICON "${ICON_FILE}"
!define MUI_UNICON "${ICON_FILE}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Launch AgentVault"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${SOURCE_DIR}\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_RESERVEFILE_LANGDLL

Function .onInit
  !insertmacro MUI_LANGDLL_DISPLAY
FunctionEnd

Section "AgentVault" SecMain
  SetShellVarContext current
  SetOutPath "$INSTDIR"

  File "${SOURCE_DIR}\agentvault.exe"
  File "${SOURCE_DIR}\agentvault-mcp.exe"
  File "${SOURCE_DIR}\agentvault-relay.exe"
  File "${SOURCE_DIR}\av.exe"
  File "${SOURCE_DIR}\LICENSE"
  File "${SOURCE_DIR}\THIRD_PARTY_NOTICES.md"
  File "${SOURCE_DIR}\README.md"
  File "${SOURCE_DIR}\README.en.md"
  File "${SOURCE_DIR}\README.zh-CN.md"
  File "${SOURCE_DIR}\CHANGELOG.md"

  SetOutPath "$INSTDIR\docs"
  File "${SOURCE_DIR}\docs\SECURITY.md"
  File "${SOURCE_DIR}\docs\MCP.md"
  File "${SOURCE_DIR}\docs\SYNC.md"

  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\AgentVault"
  CreateShortcut "$SMPROGRAMS\AgentVault\AgentVault.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortcut "$SMPROGRAMS\AgentVault\Uninstall AgentVault.lnk" "$INSTDIR\uninstall.exe"
  CreateShortcut "$DESKTOP\AgentVault.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0

  WriteRegStr HKCU "Software\AgentVault" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AgentVault" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AgentVault" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AgentVault" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AgentVault" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AgentVault" "DisplayIcon" "$INSTDIR\${APP_EXE}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AgentVault" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AgentVault" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AgentVault" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AgentVault" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$INSTDIR\agentvault.exe"
  Delete "$INSTDIR\agentvault-mcp.exe"
  Delete "$INSTDIR\agentvault-relay.exe"
  Delete "$INSTDIR\av.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD_PARTY_NOTICES.md"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\README.en.md"
  Delete "$INSTDIR\README.zh-CN.md"
  Delete "$INSTDIR\CHANGELOG.md"
  Delete "$INSTDIR\docs\SECURITY.md"
  Delete "$INSTDIR\docs\MCP.md"
  Delete "$INSTDIR\docs\SYNC.md"
  RMDir "$INSTDIR\docs"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\AgentVault\AgentVault.lnk"
  Delete "$SMPROGRAMS\AgentVault\Uninstall AgentVault.lnk"
  RMDir "$SMPROGRAMS\AgentVault"
  Delete "$DESKTOP\AgentVault.lnk"

  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AgentVault"
  DeleteRegKey HKCU "Software\AgentVault"
  ; Vault data in %APPDATA%\AgentVault is intentionally preserved.
SectionEnd
