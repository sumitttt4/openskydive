!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr HKCU "Software\Classes\openskydive" "" "URL:OpenSkydive workflow"
  WriteRegStr HKCU "Software\Classes\openskydive" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\openskydive\shell\open\command" "" '"$INSTDIR\openskydive.exe" "%1"'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ReadRegStr $0 HKCU "Software\Classes\openskydive\shell\open\command" ""
  ${If} $0 == '"$INSTDIR\openskydive.exe" "%1"'
    DeleteRegKey HKCU "Software\Classes\openskydive"
  ${EndIf}
!macroend
