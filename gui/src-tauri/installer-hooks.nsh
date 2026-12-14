; Labalaba NSIS installer hooks.
; Wired via bundle.windows.nsis.installerHooks in tauri.conf.json.

!macro NSIS_HOOK_PREUNINSTALL
  ; Stop the daemon and remove its autostart entry before files are removed.
  ; User data (tasks.yaml, logs/) is preserved — only the service entry is cleared.
  ; ExecWait blocks until the daemon process exits (or times out per OS defaults).
  ExecWait '"$INSTDIR\labalaba-daemon.exe" cleanup'
!macroend

; During a CLI update the installer can start before the calling process
; exits. Check both sidecars before NSIS starts replacing any app files.
!macro LabalabaWaitForExit BINARY
  Push $R0
  Push $R1
  StrCpy $R0 50
  ${DoWhile} ${FileExists} "$INSTDIR\${BINARY}.exe"
    ClearErrors
    FileOpen $R1 "$INSTDIR\${BINARY}.exe" a
    ${IfNot} ${Errors}
      FileClose $R1
      ${ExitDo}
    ${EndIf}
    IntOp $R0 $R0 - 1
    ${If} $R0 == 0
      Abort "Cannot replace ${BINARY}.exe. Close Labalaba and retry the update."
    ${EndIf}
    Sleep 100
  ${Loop}
  Pop $R1
  Pop $R0
!macroend

!macro NSIS_HOOK_PREINSTALL
  ${If} $UpdateMode = 1
    !insertmacro LabalabaWaitForExit "labalaba-cli"
    !insertmacro LabalabaWaitForExit "labalaba-daemon"
  ${EndIf}
!macroend
