!macro NSIS_HOOK_POSTUNINSTALL
  ; Clean up autostart registry entry left by tauri-plugin-autostart
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "TODOlist"
!macroend
