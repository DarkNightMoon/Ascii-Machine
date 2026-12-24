; GLYPH NSIS installer (Windows x64).
; Build after scripts\package-windows.ps1 with:
;   makensis /DVERSION=0.1.0 scripts\installer.nsi
; Expects dist\glyph-<VERSION>-windows-x64\ to exist.
Unicode true
!ifndef VERSION
  !define VERSION "0.1.0"
!endif
!define APPNAME "GLYPH"
!define COMPANY "GLYPH"
!define REGKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\GLYPH"
!define STAGE "dist\glyph-\${VERSION}-windows-x64"
!define OUT "dist\glyph-\${VERSION}-setup.exe"
Name "\${APPNAME} \${VERSION}"
OutFile "\${OUT}"
InstallDir "$PROGRAMFILES64\GLYPH"
InstallDirRegKey HKLM "Software\GLYPH" "InstallDir"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section "GLYPH (required)" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "\${STAGE}\glyph.exe"
  File "\${STAGE}\README.md"
  File "\${STAGE}\LICENSE"
  File "\${STAGE}\glyph.ico"
  SetOutPath "$INSTDIR\ffmpeg"
  IfFileExists "\${STAGE}\ffmpeg\ffmpeg.exe" 0 ffmpeg_done
    File "\${STAGE}\ffmpeg\ffmpeg.exe"
    IfFileExists "\${STAGE}\ffmpeg\ffprobe.exe" 0 ffmpeg_done
      File "\${STAGE}\ffmpeg\ffprobe.exe"
  ffmpeg_done:
  IfFileExists "\${STAGE}\ffmpeg\licenses\*.*" 0 ffmpeg_licenses_done
    SetOutPath "$INSTDIR\ffmpeg\licenses"
    File "\${STAGE}\ffmpeg\licenses\*.*"
  ffmpeg_licenses_done:
  WriteRegStr HKLM "Software\GLYPH" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "\${REGKEY}" "DisplayName" "\${APPNAME}"
  WriteRegStr HKLM "\${REGKEY}" "DisplayVersion" "\${VERSION}"
  WriteRegStr HKLM "\${REGKEY}" "Publisher" "\${COMPANY}"
  WriteRegStr HKLM "\${REGKEY}" "DisplayIcon" "$INSTDIR\glyph.ico"
  WriteRegStr HKLM "\${REGKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "\${REGKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKLM "\${REGKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKLM "\${REGKEY}" "NoModify" 1
  WriteRegDWORD HKLM "\${REGKEY}" "NoRepair" 1
  WriteRegStr HKCU "Software\Classes\.glyph" "" "GLYPH.Project"
  WriteRegStr HKCU "Software\Classes\GLYPH.Project" "" "GLYPH Project"
  WriteRegStr HKCU "Software\Classes\GLYPH.Project\DefaultIcon" "" "$INSTDIR\glyph.ico,0"
  WriteRegStr HKCU "Software\Classes\GLYPH.Project\shell\open\command" "" '"$INSTDIR\glyph.exe" --open "%1"'
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  WriteUninstaller "$INSTDIR\uninstall.exe"
SectionEnd

Section "Desktop shortcut" SecDesktop
  CreateShortCut "$DESKTOP\GLYPH.lnk" "$INSTDIR\glyph.exe" "" "$INSTDIR\glyph.ico"
SectionEnd
Section "Start menu shortcut" SecStartMenu
  CreateDirectory "$SMPROGRAMS\GLYPH"
  CreateShortCut "$SMPROGRAMS\GLYPH\GLYPH.lnk" "$INSTDIR\glyph.exe" "" "$INSTDIR\glyph.ico"
  CreateShortCut "$SMPROGRAMS\GLYPH\Uninstall GLYPH.lnk" "$INSTDIR\uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\GLYPH.lnk"
  Delete "$SMPROGRAMS\GLYPH\GLYPH.lnk"
  Delete "$SMPROGRAMS\GLYPH\Uninstall GLYPH.lnk"
  RMDir "$SMPROGRAMS\GLYPH"
  Delete "$INSTDIR\glyph.exe"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\glyph.ico"
  Delete "$INSTDIR\ffmpeg\ffmpeg.exe"
  Delete "$INSTDIR\ffmpeg\ffprobe.exe"
  RMDir /r "$INSTDIR\ffmpeg\licenses"
  RMDir "$INSTDIR\ffmpeg"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "\${REGKEY}"
  DeleteRegKey HKLM "Software\GLYPH"
  DeleteRegKey HKCU "Software\Classes\GLYPH.Project"
  DeleteRegKey HKCU "Software\Classes\.glyph"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  ; User data under %APPDATA%\Glyph is intentionally kept on uninstall.
SectionEnd
