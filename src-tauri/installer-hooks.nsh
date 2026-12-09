; Uninstalling NEXORA removes everything it may have set up outside its folder:
; the optional weekly care task, a leftover hidden Disk Cleanup task, and the
; "Start with Windows" entry. During an update these are kept (weekly care and
; Start with Windows are re-applied by NEXORA when it opens).
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    nsExec::Exec '"$SYSDIR\schtasks.exe" /Delete /TN "NEXORA\Weekly care" /F'
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "NEXORA"
  ${EndIf}
  nsExec::Exec '"$SYSDIR\schtasks.exe" /Delete /TN "NEXORA\Disk cleanup" /F'
!macroend
