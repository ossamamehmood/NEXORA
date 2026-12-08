; Removes NEXORA's optional weekly care task when NEXORA is uninstalled.
; (During an update NEXORA puts the task back the next time it opens.)
!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec '"$SYSDIR\schtasks.exe" /Delete /TN "NEXORA\Weekly care" /F'
!macroend
