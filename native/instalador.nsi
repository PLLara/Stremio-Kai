; Instalador do Windows, para o usuário atual e sem pedir administrador.
; Quem chama é empacotar_windows.py, que informa ORIGEM, DESTINO, ICONE e VERSAO.
Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma
Name "DESGRAÇAFLIX"
OutFile "${DESTINO}"
InstallDir "$LOCALAPPDATA\Programs\DESGRACAFLIX"
InstallDirRegKey HKCU "Software\DESGRACAFLIX" "Pasta"
RequestExecutionLevel user
BrandingText "DESGRAÇAFLIX ${VERSAO}"

!include MUI2.nsh
!define MUI_ICON "${ICONE}"
!define MUI_UNICON "${ICONE}"
!define MUI_FINISHPAGE_RUN "$INSTDIR\kai-native.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir o DESGRAÇAFLIX"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

VIProductVersion "${VERSAO}.0"
VIAddVersionKey "ProductName" "DESGRAÇAFLIX"
VIAddVersionKey "FileDescription" "Instalador do DESGRAÇAFLIX"
VIAddVersionKey "FileVersion" "${VERSAO}"
VIAddVersionKey "LegalCopyright" "GPL-3.0"

!define SAIDA "Software\Microsoft\Windows\CurrentVersion\Uninstall\DESGRACAFLIX"

Section
    SetOutPath "$INSTDIR"
    ; Ele pode estar só na bandeja. Este pedido guarda tudo e encerra a cópia aberta.
    IfFileExists "$INSTDIR\kai-native.exe" 0 +3
        ExecWait '"$INSTDIR\kai-native.exe" --sair'
        Sleep 1500
    ; Com o aplicativo aberto o arquivo não pode ser trocado.
    tentar:
    ClearErrors
    SetOverwrite try
    File "${ORIGEM}\kai-native.exe"
    IfErrors 0 livre
        MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Feche o DESGRAÇAFLIX para continuar." /SD IDCANCEL IDRETRY tentar
        Abort "Instalação cancelada."
    livre:
    SetOverwrite on
    File "${ORIGEM}\*.*"
    WriteUninstaller "$INSTDIR\Desinstalar.exe"
    CreateShortcut "$SMPROGRAMS\DESGRAÇAFLIX.lnk" "$INSTDIR\kai-native.exe"
    WriteRegStr HKCU "Software\DESGRACAFLIX" "Pasta" "$INSTDIR"
    WriteRegStr HKCU "${SAIDA}" "DisplayName" "DESGRAÇAFLIX"
    WriteRegStr HKCU "${SAIDA}" "DisplayVersion" "${VERSAO}"
    WriteRegStr HKCU "${SAIDA}" "DisplayIcon" "$INSTDIR\kai-native.exe"
    WriteRegStr HKCU "${SAIDA}" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
    WriteRegStr HKCU "${SAIDA}" "QuietUninstallString" '"$INSTDIR\Desinstalar.exe" /S'
    WriteRegDWORD HKCU "${SAIDA}" "NoModify" 1
    WriteRegDWORD HKCU "${SAIDA}" "NoRepair" 1
SectionEnd

Section "Uninstall"
    ; Encerra a cópia aberta e devolve ao Windows o que os Ajustes ligaram.
    ExecWait '"$INSTDIR\kai-native.exe" --remover'
    Sleep 1500
    ; Só o que o instalador colocou. Biblioteca, preferências e vídeos ficam.
    !include "${ORIGEM}\..\apagar.nsh"
    Delete "$INSTDIR\Desinstalar.exe"
    RMDir "$INSTDIR"
    Delete "$SMPROGRAMS\DESGRAÇAFLIX.lnk"
    DeleteRegKey HKCU "${SAIDA}"
    DeleteRegKey HKCU "Software\DESGRACAFLIX"
SectionEnd
