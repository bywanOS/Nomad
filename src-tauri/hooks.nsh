!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec 'taskkill /F /IM nomad.exe'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ExecShell "" "$INSTDIR\nomad.exe"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /IM nomad.exe'
!macroend
