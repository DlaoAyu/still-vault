; 静匣 StillVault 1.0.1 Windows x64 安装包脚本（NSIS 3）
; 完全离线安装：不下载任何组件、不检查更新、不写联网配置。
; 用法（Linux 交叉编译或 Windows 原生）：
;   makensis -DVERSION=1.0.4 -DSRCEXE=target/x86_64-pc-windows-gnu/release/stillvault.exe \
;     -DICON=$PWD/assets/stillvault.ico installer/stillvault.nsi

Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !define VERSION "1.0.1"
!endif
!ifndef SRCEXE
  !define SRCEXE "target/x86_64-pc-windows-gnu/release/stillvault.exe"
!endif
!ifndef OUTFILE
  !define OUTFILE "dist/StillVault-Setup-${VERSION}-x64.exe"
!endif
; 1.0.4：安装包/卸载程序图标与 exe、快捷方式保持同一套设计。
!ifndef ICON
  !define ICON "assets/stillvault.ico"
!endif

!define APP_NAME "静匣 StillVault"
!define APP_ID "StillVault"
!define PUBLISHER "StillVault"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}"

Name "${APP_NAME} ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$PROGRAMFILES64\${APP_ID}"
InstallDirRegKey HKLM "Software\${APP_ID}" "InstallDir"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
SetCompressorDictSize 32

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "FileDescription" "${APP_NAME} 安装程序"
VIAddVersionKey "FileVersion" "${VERSION}.0"
VIAddVersionKey "ProductVersion" "${VERSION}.0"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "LegalCopyright" "MIT License, Copyright (c) 2026 DlaoAyu"

!define MUI_ABORTWARNING
!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"

Section "主程序" SecMain
  SetOutPath "$INSTDIR"
  File "${SRCEXE}"
  FileOpen $0 "$INSTDIR\离线说明.txt" w
  FileWrite $0 "静匣 StillVault ${VERSION}$\r$\n"
  FileWrite $0 "本程序完全离线运行：不联网、无遥测、无自动更新。$\r$\n"
  FileWrite $0 "主密码无法找回，请自行妥善备份库文件与主密码。$\r$\n"
  FileWrite $0 "License: MIT (Copyright (c) 2026 DlaoAyu)$\r$\n"
  FileClose $0

  WriteRegStr HKLM "Software\${APP_ID}" "InstallDir" "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\stillvault.exe"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\卸载 ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\stillvault.exe"

  WriteRegStr HKLM "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINST_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\stillvault.exe"
  WriteRegStr HKLM "${UNINST_KEY}" "UninstallString" "$INSTDIR\Uninstall.exe"
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\stillvault.exe"
  Delete "$INSTDIR\离线说明.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\卸载 ${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"
  Delete "$DESKTOP\${APP_NAME}.lnk"

  DeleteRegKey HKLM "${UNINST_KEY}"
  DeleteRegKey HKLM "Software\${APP_ID}"

  ; 明确不删除用户库文件与配置，避免误删密码数据。
  MessageBox MB_ICONINFORMATION "程序已卸载。$\r$\n您的密码库文件与配置未被删除，如需彻底清理请手动删除库文件所在目录。"
SectionEnd
