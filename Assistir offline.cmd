@echo off
setlocal
set "KAI_MPV=%~dp0portable_config\mpv\mpv.exe"
powershell.exe -NoProfile -STA -Command ^
  "Add-Type -AssemblyName System.Windows.Forms; $pick = New-Object System.Windows.Forms.OpenFileDialog; $pick.Title = 'Assistir offline - Stremio Kai'; $pick.InitialDirectory = Join-Path $env:USERPROFILE 'Videos\Stremio Kai'; $pick.Filter = 'Videos|*.mkv;*.mp4;*.m4v;*.avi;*.webm;*.mov;*.ts;*.m2ts;*.mpg;*.mpeg;*.wmv;*.flv;*.ogv'; if ($pick.ShowDialog() -eq 'OK') { & $env:KAI_MPV '--no-config' '--' $pick.FileName }"
