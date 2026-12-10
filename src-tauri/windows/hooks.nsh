!define CC_WINDOWS_HOOK_DIR "${__FILEDIR__}"
Var CCPreviousExecutable
!macro CC_REQUIRE_APP_CLOSED executablePath
  ; No RmShutdown/kill: an external installer cannot decide whether a learner's
  ; active reply has been saved. In-app updates exit through native maintenance.
  !insertmacro RestartManager_StartSession $RestartManagerSession
  ${If} $RestartManagerSession != ""
    !insertmacro RestartManager_RegisterFile $RestartManagerSession "${executablePath}"
    ${If} $0 = 0
      System::Call 'RSTRTMGR::RmGetList(p $RestartManagerSession, *i .r1, *i .r2, p 0, *i .r3) i .r0'
      ${If} $0 = ${ERROR_MORE_DATA}
        !insertmacro RestartManager_EndSession $RestartManagerSession
        IfSilent +2
        MessageBox MB_ICONSTOP|MB_OK "Finish or stop your active reply, then close College Companion and retry. Setup will not terminate the app."
        SetErrorLevel 1
        Abort
      ${EndIf}
    ${EndIf}
    !insertmacro RestartManager_EndSession $RestartManagerSession
  ${EndIf}
!macroend
!macro NSIS_HOOK_POSTINSTALL
  ${If} $NoShortcutMode != 1
    CreateDirectory "$SMPROGRAMS\College Companion"
    CreateShortcut "$SMPROGRAMS\College Companion\College Companion.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "$SMPROGRAMS\College Companion\College Companion.lnk"
  ${EndIf}
!macroend
!macro NSIS_HOOK_PREINSTALL
  ; Always converge on one per-user production installation. Older registered
  ; custom-location installations are found before this directory is populated.
  StrCpy $INSTDIR "$LOCALAPPDATA\College Companion"
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File /oname=retire-installations.ps1 "${CC_WINDOWS_HOOK_DIR}\retire-installations.ps1"
  ${GetOptions} $CMDLINE "/CCPREVIOUS=" $CCPreviousExecutable
  ClearErrors
  nsExec::ExecToStack /TIMEOUT=180000 '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\retire-installations.ps1" -InstallDirectory "$INSTDIR" -Publisher "${MANUFACTURER}" -PreviousExecutableBase64 "$CCPreviousExecutable"'
  Pop $0
  Pop $1
  ${If} $0 != 0
    DetailPrint "$1"
    !insertmacro WriteErrorToConsole "$1$\n"
    IfSilent +2
    MessageBox MB_ICONSTOP|MB_OK "College Companion could not finish replacing the previous version.$\r$\n$\r$\n$1$\r$\n$\r$\nYour library and settings have been preserved."
    SetErrorLevel 1
    Abort
  ${EndIf}
  SetOutPath "$INSTDIR"
!macroend
