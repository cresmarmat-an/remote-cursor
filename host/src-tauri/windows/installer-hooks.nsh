; Lets phones on Private and Domain networks reach Remote Cursor without a Windows
; Firewall prompt. Public networks stay blocked; the app explains how to change that.
; The rule is removed again on uninstall. Running netsh needs the per-machine install.

!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec 'netsh advfirewall firewall delete rule name="Remote Cursor"'
  Pop $0
  nsExec::Exec 'netsh advfirewall firewall add rule name="Remote Cursor" dir=in action=allow program="$INSTDIR\remote-cursor.exe" enable=yes profile=private,domain'
  Pop $0
  StrCmp $0 "0" +2 0
    DetailPrint "Could not add the Windows Firewall rule (code $0). Windows will ask on first use instead."
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'netsh advfirewall firewall delete rule name="Remote Cursor"'
  Pop $0
!macroend
