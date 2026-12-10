; Traygent NSIS installer hooks, wired in tauri.conf.json ->
; bundle.windows.nsis.installerHooks.

; Uninstalling removes Traygent's own login Run value (startup.rs -> VALUE_NAME),
; but only when it still starts this installation: a value for another install
; path is left alone, like the app's own conflict rule. An in-app update runs the
; old uninstaller with /UPDATE; that keeps the value, so autostart survives it.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ClearErrors
    ReadRegStr $R0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "io.github.fo0.traygent"
    ${IfNot} ${Errors}
    ${AndIf} $R0 == '"$INSTDIR\${MAINBINARYNAME}.exe" --autostart'
      DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "io.github.fo0.traygent"
    ${EndIf}
  ${EndIf}
!macroend
