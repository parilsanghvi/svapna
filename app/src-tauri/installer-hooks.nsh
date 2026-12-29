; svapna's NSIS installer hooks (launcher spec L5, L6), set only by tauri.release.conf.json.

!define SVAPNA_RUNNING_MESSAGE "Open svapna, choose Quit daemon, close it, then run this again."
!define SVAPNA_DATA_FOLDER_MESSAGE "svapna can't be installed inside its data folder ($PROFILE\.svapna or $PROFILE\.svapna-dev). Choose another folder."

; Refuses with a message box, or under /S on the parent console, and exit code 2 (LC12).
!macro SVAPNA_REFUSE text
  ${If} ${Silent}
    !insertmacro WriteErrorToConsole "${text}$\n"
  ${Else}
    MessageBox MB_ICONSTOP "${text}"
  ${EndIf}
  SetErrorLevel 2
  Abort "${text}"
!macroend

; Sets out to 1 when $INSTDIR is the folder base or inside it; LogicLib's == ignores case, as Windows paths do.
!macro SVAPNA_INSIDE base out
  StrCpy ${out} 0
  ${If} $INSTDIR == "${base}"
    StrCpy ${out} 1
  ${Else}
    StrLen $R6 "${base}\"
    StrCpy $R5 $INSTDIR $R6
    ${IfThen} $R5 == "${base}\" ${|} StrCpy ${out} 1 ${|}
  ${EndIf}
!macroend

; LC18: refuses an install folder in a svapna data folder; nothing there is removed, even the empty folder Section Install's SetOutPath may have just made.
!macro SVAPNA_REFUSE_DATA_FOLDER
  !insertmacro SVAPNA_INSIDE "$PROFILE\.svapna" $R7
  ${If} $R7 = 0
    !insertmacro SVAPNA_INSIDE "$PROFILE\.svapna-dev" $R7
  ${EndIf}
  ${If} $R7 = 1
    !insertmacro SVAPNA_REFUSE "${SVAPNA_DATA_FOLDER_MESSAGE}"
  ${EndIf}
!macroend

; Refuses while this install's svapna.exe or svapna-daemon.exe runs, matched by full path through the Restart Manager; any Restart Manager failure counts as running.
!macro SVAPNA_REFUSE_IF_RUNNING
  StrCpy $R8 0
  ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
  ${OrIf} ${FileExists} "$INSTDIR\svapna-daemon.exe"
    !insertmacro RestartManager_StartSession $R9
    ${If} $R9 == ""
      StrCpy $R8 1
    ${Else}
      ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
        !insertmacro RestartManager_RegisterFile $R9 "$INSTDIR\${MAINBINARYNAME}.exe"
        ${IfThen} $0 <> 0 ${|} StrCpy $R8 1 ${|}
      ${EndIf}
      ${If} ${FileExists} "$INSTDIR\svapna-daemon.exe"
        !insertmacro RestartManager_RegisterFile $R9 "$INSTDIR\svapna-daemon.exe"
        ${IfThen} $0 <> 0 ${|} StrCpy $R8 1 ${|}
      ${EndIf}
      ${If} $R8 = 0
        ; ERROR_SUCCESS means no process has either file open; ERROR_MORE_DATA (234) means one does.
        System::Call 'RSTRTMGR::RmGetList(i $R9, *i .r1, *i .r2, p 0, *i .r3) i .r0'
        ${IfThen} $0 <> 0 ${|} StrCpy $R8 1 ${|}
      ${EndIf}
      !insertmacro RestartManager_EndSession $R9
    ${EndIf}
  ${EndIf}
  ${If} $R8 = 1
    !insertmacro SVAPNA_REFUSE "${SVAPNA_RUNNING_MESSAGE}"
  ${EndIf}
!macroend

; Under /S or /P Tauri overwrites $DESKTOP\svapna.lnk before NSIS_HOOK_POSTINSTALL, so a copy of an existing one is kept in $PLUGINSDIR to put back.
!macro SVAPNA_BACKUP_DESKTOP_SHORTCUT
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    ${If} ${FileExists} "$DESKTOP\${PRODUCTNAME}.lnk"
      InitPluginsDir
      CreateDirectory "$PLUGINSDIR\svapna-desktop"
      CopyFiles /SILENT "$DESKTOP\${PRODUCTNAME}.lnk" "$PLUGINSDIR\svapna-desktop"
    ${EndIf}
  ${EndIf}
!macroend

!macro SVAPNA_RESTORE_DESKTOP_SHORTCUT
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    ${If} ${FileExists} "$PLUGINSDIR\svapna-desktop\${PRODUCTNAME}.lnk"
      Delete "$DESKTOP\${PRODUCTNAME}.lnk"
      CopyFiles /SILENT "$PLUGINSDIR\svapna-desktop\${PRODUCTNAME}.lnk" "$DESKTOP"
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro SVAPNA_REFUSE_DATA_FOLDER
  !insertmacro SVAPNA_REFUSE_IF_RUNNING
  !insertmacro SVAPNA_BACKUP_DESKTOP_SHORTCUT
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro SVAPNA_REFUSE_IF_RUNNING
!macroend

!macro NSIS_HOOK_PREFINISHPAGE
  !undef MUI_FINISHPAGE_SHOWREADME
  !undef MUI_FINISHPAGE_SHOWREADME_TEXT
  !undef MUI_FINISHPAGE_SHOWREADME_FUNCTION
!macroend

; Silent and passive installs skip the finish page, so Tauri makes a desktop shortcut for them; ours is deleted and any shortcut the user had is put back.
!macro NSIS_HOOK_POSTINSTALL
  ${If} $UpdateMode <> 1
    ${If} $PassiveMode = 1
    ${OrIf} ${Silent}
      !insertmacro IsShortcutTarget "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
      Pop $ShortcutTargetMatches
      ${If} $ShortcutTargetMatches = 1
        Delete "$DESKTOP\${PRODUCTNAME}.lnk"
      ${EndIf}
    ${EndIf}
  ${EndIf}
  !insertmacro SVAPNA_RESTORE_DESKTOP_SHORTCUT
!macroend

; Removes the entry that starts this install at login (V2.5 D6 L5); another install's stays.
!macro SVAPNA_REMOVE_LOGIN_ENTRY
  ReadRegStr $R7 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "svapna"
  ${If} $R7 == '"$INSTDIR\svapna-daemon.exe"'
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "svapna"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    !insertmacro SVAPNA_REMOVE_LOGIN_ENTRY
    MessageBox MB_ICONINFORMATION "svapna is uninstalled. Your data folder ($PROFILE\.svapna) and your key in Windows Credential Manager were kept. Delete them yourself if you no longer want them." /SD IDOK
  ${EndIf}
!macroend
