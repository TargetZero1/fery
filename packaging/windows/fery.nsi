!ifndef VERSION
  !define VERSION "0.7.0"
!endif
!ifndef OUTDIR
  !define OUTDIR "release"
!endif

Name "Fery ${VERSION}"
OutFile "${OUTDIR}\Fery_${VERSION}_x64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Fery"
RequestExecutionLevel user
Unicode true

Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section "Install"
  SetOutPath "$INSTDIR"
  File "/oname=Fery.exe" "${OUTDIR}\Fery-Portable.exe"
  File "/oname=fery-cli.exe" "${OUTDIR}\fery-cli.exe"
  CreateDirectory "$SMPROGRAMS\Fery"
  CreateShortcut "$SMPROGRAMS\Fery.lnk" "$INSTDIR\Fery.exe"
  CreateShortcut "$SMPROGRAMS\Fery\Fery.lnk" "$INSTDIR\Fery.exe"
  CreateShortcut "$SMPROGRAMS\Fery\Uninstall Fery.lnk" "$INSTDIR\Uninstall.exe"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Fery" "DisplayName" "Fery"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Fery" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Fery" "UninstallString" "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\Fery.lnk"
  Delete "$SMPROGRAMS\Fery\Fery.lnk"
  Delete "$SMPROGRAMS\Fery\Uninstall Fery.lnk"
  RMDir "$SMPROGRAMS\Fery"
  Delete "$INSTDIR\Fery.exe"
  Delete "$INSTDIR\fery-cli.exe"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Fery"
SectionEnd
