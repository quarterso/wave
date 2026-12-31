; The installer of a Quarter app for Windows: one file, for this person only, so Windows asks for no administrator.
; makensis -DAPP=Kernel -DABOUT="an editor" -DVERSION=0.0.5 -DTITLE=0.0.5 -DFROM=<folder with the program>
;   -DICON=<ico> -DOUT=<file.exe> [-DENGINE] [-DCLI=kernel-cli.exe] [-DTOOL=voltage] [-DFOLDERS] [-DOPENS=asc [-DOPENS2=..] [-DOPENS3=..] [-DOPENS4=..]] app.nsi
Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma
SetCompressorDictSize 64
RequestExecutionLevel user
!ifndef LABEL
  !define LABEL "${APP}"
  !define LONG "${APP}"
!else
  !define LONG "${LABEL}"
!endif
Name "${LABEL}"
BrandingText "Quarter. The engineering company."
OutFile "${OUT}"
; Always the same folder, so an update replaces and an uninstall removes only what is the app's.
InstallDir "$LOCALAPPDATA\Programs\Quarter\${APP}"
; What Windows shows about the installer itself.
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${LONG}"
VIAddVersionKey "FileDescription" "${LONG}, installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "CompanyName" "Quarter"
VIAddVersionKey "LegalCopyright" "Quarter. See LICENSE.txt and THIRD-PARTY.txt beside the app."

; The folder of the settings, where it is not named as the app is.
!ifndef SETTINGS
  !define SETTINGS "${APP}"
!endif

!include MUI2.nsh
!include FileFunc.nsh
!include LogicLib.nsh
!include WinVer.nsh
!include x64.nsh
!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "${LABEL} ${TITLE}"
!define MUI_WELCOMEPAGE_TEXT "${LONG} is ${ABOUT}.$\r$\n$\r$\nIt is installed for you only and needs no administrator. This is a version in development."
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP}.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Start ${LABEL}"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\Quarter${APP}"

; The apps are 64 bit and need Windows 10 or newer.
Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_OK|MB_ICONINFORMATION "${LABEL} needs 64 bit Windows 10 or newer." /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}
FunctionEnd

; A running program cannot be replaced or removed. Asked of every program of the app before anything is touched:
; an agent may still use the command line or the undo engine when the window is closed.
!macro StillOpen FILE WHAT
  ${If} ${FileExists} "$INSTDIR\${FILE}"
    ClearErrors
    FileOpen $0 "$INSTDIR\${FILE}" a
    ${If} ${Errors}
      StrCpy $1 "${WHAT}"
    ${Else}
      FileClose $0
    ${EndIf}
  ${EndIf}
!macroend
!macro NotRunning un
Function ${un}NotRunning
  again:
  StrCpy $1 ""
!ifdef ENGINE
  !insertmacro StillOpen "engine\quarter.exe" "The undo engine of ${APP} is still at work. Wait a moment"
!endif
!ifdef LIB
  !insertmacro StillOpen "${LIB}" "A part of ${APP} is still in use. Close ${APP}"
!endif
!ifdef CLI
  !insertmacro StillOpen "${CLI}" "${CLI} is still in use, by a terminal or a coding agent. Close that"
!endif
!ifdef TOOL
  !insertmacro StillOpen "cli\${TOOL}.exe" "cli\${TOOL}.exe is still in use, by a terminal or a coding agent. Close that"
!endif
  !insertmacro StillOpen "${APP}.exe" "${APP} is open. Close it, and if its icon is beside the clock, choose Quit there"
  ${If} $1 != ""
    MessageBox MB_RETRYCANCEL|MB_ICONINFORMATION "$1, then try again." /SD IDCANCEL IDRETRY again
    SetErrorLevel 2
    Abort
  ${EndIf}
FunctionEnd
!macroend
!insertmacro NotRunning ""
!insertmacro NotRunning "un."

Section "${APP}" Main
  SectionIn RO
  Call NotRunning
  SetOutPath "$INSTDIR"
  ; The engine's files change names between versions, so the old ones go first.
!ifdef ENGINE
  RMDir /r "$INSTDIR\engine"
!endif
  File "${FROM}\${APP}.exe"
!ifdef CLI
  File "${FROM}\${CLI}"
!endif
!ifdef LIB
  File "${FROM}\${LIB}"
!endif
; The command line of the app. In a folder of its own: on Windows statics.exe and Statics.exe are one name.
!ifdef TOOL
  SetOutPath "$INSTDIR\cli"
  File "${FROM}\cli\${TOOL}.exe"
  SetOutPath "$INSTDIR"
!endif
  File "${FROM}\LICENSE.txt"
  File "${FROM}\NOTICE.txt"
  File "${FROM}\version.txt"
  File "${FROM}\THIRD-PARTY.txt"
!ifdef ENGINE
  File /r "${FROM}\engine"
!endif
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortCut "$SMPROGRAMS\${LABEL}.lnk" "$INSTDIR\${APP}.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\App Paths\${APP}.exe" "" "$INSTDIR\${APP}.exe"
  WriteRegStr HKCU "${UNINST}" "DisplayName" "${LABEL}"
  WriteRegStr HKCU "${UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST}" "Publisher" "Quarter"
  WriteRegStr HKCU "${UNINST}" "DisplayIcon" "$INSTDIR\${APP}.exe"
  WriteRegStr HKCU "${UNINST}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINST}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINST}" "EstimatedSize" "$0"
SectionEnd

!ifdef FOLDERS
Section "Open folders with a right click" Menu
  WriteRegStr HKCU "Software\Classes\Directory\shell\Quarter${APP}" "" "Open in ${APP}"
  WriteRegStr HKCU "Software\Classes\Directory\shell\Quarter${APP}" "Icon" "$INSTDIR\${APP}.exe"
  WriteRegStr HKCU "Software\Classes\Directory\shell\Quarter${APP}\command" "" '"$INSTDIR\${APP}.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\Directory\Background\shell\Quarter${APP}" "" "Open in ${APP}"
  WriteRegStr HKCU "Software\Classes\Directory\Background\shell\Quarter${APP}" "Icon" "$INSTDIR\${APP}.exe"
  WriteRegStr HKCU "Software\Classes\Directory\Background\shell\Quarter${APP}\command" "" '"$INSTDIR\${APP}.exe" "%V"'
SectionEnd
!endif

; It joins the list of Open with. What opens them now stays what opens them.
!macro OpensOne EXT
  WriteRegStr HKCU "Software\Classes\Quarter${APP}.${EXT}" "" "${APP} file"
  WriteRegStr HKCU "Software\Classes\Quarter${APP}.${EXT}\DefaultIcon" "" "$INSTDIR\${APP}.exe"
  WriteRegStr HKCU "Software\Classes\Quarter${APP}.${EXT}\shell\open\command" "" '"$INSTDIR\${APP}.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\.${EXT}\OpenWithProgids" "Quarter${APP}.${EXT}" ""
!macroend
; Removes a key only when nothing is in it, no value and no other key: what other programs wrote there stays.
!macro ForgetEmpty KEY
  ClearErrors
  EnumRegValue $0 HKCU "${KEY}" 0
  ${If} ${Errors}
    ClearErrors
    EnumRegKey $0 HKCU "${KEY}" 0
    ${If} $0 == ""
      DeleteRegKey /ifempty HKCU "${KEY}"
    ${EndIf}
  ${EndIf}
!macroend
!macro ForgetOne EXT
  DeleteRegKey HKCU "Software\Classes\Quarter${APP}.${EXT}"
  DeleteRegValue HKCU "Software\Classes\.${EXT}\OpenWithProgids" "Quarter${APP}.${EXT}"
  !insertmacro ForgetEmpty "Software\Classes\.${EXT}\OpenWithProgids"
  !insertmacro ForgetEmpty "Software\Classes\.${EXT}"
!macroend

!ifdef OPENS
Section "Open the files of its field" Files
  !insertmacro OpensOne "${OPENS}"
!ifdef OPENS2
  !insertmacro OpensOne "${OPENS2}"
!endif
!ifdef OPENS3
  !insertmacro OpensOne "${OPENS3}"
!endif
!ifdef OPENS4
  !insertmacro OpensOne "${OPENS4}"
!endif
SectionEnd
!endif

Section /o "Icon on the desktop" Desk
  CreateShortCut "$DESKTOP\${LABEL}.lnk" "$INSTDIR\${APP}.exe"
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${Main} "The app."
!ifdef FOLDERS
  !insertmacro MUI_DESCRIPTION_TEXT ${Menu} "Adds Open in ${APP} to the menu of folders."
!endif
!ifdef OPENS
  !insertmacro MUI_DESCRIPTION_TEXT ${Files} "Adds ${APP} to the list of Open with for the files it reads, such as .${OPENS}."
!endif
  !insertmacro MUI_DESCRIPTION_TEXT ${Desk} "A shortcut on the desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  Call un.NotRunning
  Delete "$INSTDIR\${APP}.exe"
!ifdef CLI
  Delete "$INSTDIR\${CLI}"
!endif
!ifdef LIB
  Delete "$INSTDIR\${LIB}"
!endif
!ifdef TOOL
  Delete "$INSTDIR\cli\${TOOL}.exe"
  RMDir "$INSTDIR\cli"
!endif
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\NOTICE.txt"
  Delete "$INSTDIR\version.txt"
  Delete "$INSTDIR\THIRD-PARTY.txt"
!ifdef ENGINE
  RMDir /r "$INSTDIR\engine"
!endif
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  RMDir "$LOCALAPPDATA\Programs\Quarter"
  Delete "$SMPROGRAMS\${LABEL}.lnk"
  Delete "$DESKTOP\${LABEL}.lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\App Paths\${APP}.exe"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\Quarter${APP}"
  DeleteRegKey HKCU "Software\Classes\Directory\Background\shell\Quarter${APP}"
!ifdef OPENS
  !insertmacro ForgetOne "${OPENS}"
!endif
!ifdef OPENS2
  !insertmacro ForgetOne "${OPENS2}"
!endif
!ifdef OPENS3
  !insertmacro ForgetOne "${OPENS3}"
!endif
!ifdef OPENS4
  !insertmacro ForgetOne "${OPENS4}"
!endif
  DeleteRegKey HKCU "${UNINST}"
  ; The card that tells other Quarter apps where this one is.
  Delete "$APPDATA\Quarter\apps\${CARD}.json"
  ; What is the person's stays unless they say so. Their projects are never touched.
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Also delete the settings of ${APP} and what it keeps beside them: its lists, its copies, and work that you have not saved to a file yet?$\r$\n$\r$\nThe files that you saved are not touched." /SD IDNO IDNO keep
    RMDir /r "$APPDATA\Quarter\${SETTINGS}"
    RMDir /r "$LOCALAPPDATA\Quarter\${SETTINGS}"
  keep:
  ; Only when they are empty: another app of ours may still keep something there.
  RMDir "$APPDATA\Quarter\apps"
  RMDir "$APPDATA\Quarter"
  RMDir "$LOCALAPPDATA\Quarter"
SectionEnd
