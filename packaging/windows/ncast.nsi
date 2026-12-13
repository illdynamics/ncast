; Ncast Windows x86_64 installer (NSIS 3).
!define APP_NAME "Ncast"
!define VERSION "0.2.7"
!define PUBLISHER "Ncast contributors"
!define APP_EXE "ncast-app.exe"

Name "${APP_NAME}"
OutFile "ncast-${VERSION}-windows-x86_64-setup.exe"
InstallDir "$PROGRAMFILES64\Ncast"
InstallDirRegKey HKLM "Software\Ncast" "InstallDir"
RequestExecutionLevel admin

Function .onInit
  SetRegView 64
  ReadRegStr $0 HKLM "Software\Ncast" "InstallDir"
  StrCmp $0 "" done
  ; Preserve explicit /D= override; only apply prior path to default location.
  StrCmp $INSTDIR "$PROGRAMFILES64\Ncast" 0 done
  StrCpy $INSTDIR $0
  done:
FunctionEnd

SetCompressor /SOLID lzma

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "FileDescription" "Ncast independent casting"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 Ncast contributors. All rights reserved."

!include "MUI2.nsh"

!define MUI_ICON "ncast.ico"
!define MUI_UNICON "ncast.ico"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "Install"
  SetRegView 64
  SetShellVarContext all
  SetOutPath "$INSTDIR"
  File "ncast-app.exe"
  File "ncast-send.exe"
  File "ncast-recv.exe"
  File "ncast.ico"
  File /r "runtime\*"
  File "..\..\LICENSE"

  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKLM "Software\Ncast" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ncast" "DisplayName" "Ncast"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ncast" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ncast" "Publisher" "${PUBLISHER}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ncast" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ncast" "DisplayIcon" "$\"$INSTDIR\${APP_EXE}$\""

  CreateDirectory "$SMPROGRAMS\Ncast"
  CreateShortcut "$SMPROGRAMS\Ncast\Ncast.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\ncast.ico"
  CreateShortcut "$SMPROGRAMS\Ncast\Uninstall.lnk" "$INSTDIR\uninstall.exe"

SectionEnd

Section "Desktop shortcut"
  SetShellVarContext all
  CreateShortcut "$DESKTOP\Ncast.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\ncast.ico"
SectionEnd

Section "Uninstall"
  SetRegView 64
  SetShellVarContext all
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\ncast.ico"
  Delete "$INSTDIR\ncast-send.exe"
  Delete "$INSTDIR\ncast-recv.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\gst-*.exe"
  Delete "$INSTDIR\*.dll"
  RMDir /r "$INSTDIR\lib"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\Ncast\Ncast.lnk"
  Delete "$SMPROGRAMS\Ncast\Uninstall.lnk"
  RMDir "$SMPROGRAMS\Ncast"
  Delete "$DESKTOP\Ncast.lnk"

  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ncast"
  DeleteRegKey HKLM "Software\Ncast"
SectionEnd
