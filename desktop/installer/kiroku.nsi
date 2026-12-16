; Kiroku Masaüstü kurulum paketi (NSIS 3, Unicode).
; Kullanıcı başına kurar (%LOCALAPPDATA%\Programs\Kiroku), yönetici izni istemez.
; Derleme: scripts/build-installer.sh (VERSION, SRCDIR ve OUTFILE tanımlarını verir).
;
; Sessiz kurulum: Kiroku-Setup-X.Y.Z.exe /S        Güncelleme (uygulama başlatır): /S /UPDATE
; Kullanıcı verileri (%APPDATA%\Kiroku, oturum anahtarı) kaldırırken silinmez.

Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !error "VERSION tanımlı değil (ör. -DVERSION=0.1.0)"
!endif
!ifndef SRCDIR
  !error "SRCDIR tanımlı değil"
!endif
!ifndef OUTFILE
  !define OUTFILE "Kiroku-Setup-${VERSION}.exe"
!endif

!define APP "Kiroku"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Kiroku"

Name "${APP}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\Kiroku"
InstallDirRegKey HKCU "Software\Kiroku" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ShowInstDetails nevershow
BrandingText "Kiroku ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1055 "ProductName" "Kiroku"
VIAddVersionKey /LANG=1055 "FileDescription" "Kiroku kurulumu"
VIAddVersionKey /LANG=1055 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1055 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1055 "LegalCopyright" "Kiroku"

!define MUI_ICON "..\assets\kiroku.ico"
!define MUI_UNICON "..\assets\kiroku.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\kiroku.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Kiroku'yu başlat"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${SRCDIR}\LICENSES.txt"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Turkish"

Var IsUpdate

Function .onInit
  StrCpy $IsUpdate "0"
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/UPDATE" $R1
  ${IfNot} ${Errors}
    StrCpy $IsUpdate "1"
  ${EndIf}
FunctionEnd

; Çalışan Kiroku'yu kapatır ve exe'nin kilidi kalkana kadar (en çok ~10 sn) bekler
!macro CloseRunning
  ${If} ${FileExists} "$INSTDIR\kiroku.exe"
    ExecWait '"$INSTDIR\kiroku.exe" --quit'
    StrCpy $R2 0
    ${Do}
      ClearErrors
      FileOpen $R3 "$INSTDIR\kiroku.exe" a
      ${IfNot} ${Errors}
        FileClose $R3
        ${Break}
      ${EndIf}
      IntOp $R2 $R2 + 1
      ${If} $R2 >= 20
        ${Break}
      ${EndIf}
      Sleep 500
    ${Loop}
  ${EndIf}
!macroend

Section "Kiroku" SecMain
  SectionIn RO
  !insertmacro CloseRunning
  SetOutPath "$INSTDIR"
  SetOverwrite on
  File "${SRCDIR}\kiroku.exe"
  File "${SRCDIR}\kiroku-cpu.exe"
  File "${SRCDIR}\libmpv-2.dll"
  File "${SRCDIR}\LICENSES.txt"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; Başlat menüsü kısayolunu uygulama yazar: bildirimler için uygulama kimliği (AUMID) gerekir
  ExecWait '"$INSTDIR\kiroku.exe" --register'
  CreateShortCut "$SMPROGRAMS\Kiroku (uyumluluk modu).lnk" "$INSTDIR\kiroku-cpu.exe" "" "$INSTDIR\kiroku-cpu.exe" 0

  WriteRegStr HKCU "Software\Kiroku" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "Kiroku"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "Kiroku"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\kiroku.exe"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" "$0"

  ; Uygulama içi güncellemeden sonra Kiroku yeniden açılır
  ${If} $IsUpdate == "1"
    Exec '"$INSTDIR\kiroku.exe"'
  ${EndIf}
SectionEnd

Section "Uninstall"
  !insertmacro CloseRunning
  ; Başlat menüsü kısayolu ve "Windows ile başlat" kaydı
  ExecWait '"$INSTDIR\kiroku.exe" --unregister'
  Delete "$SMPROGRAMS\Kiroku (uyumluluk modu).lnk"
  Delete "$SMPROGRAMS\Kiroku.lnk"
  Delete "$INSTDIR\kiroku.exe"
  Delete "$INSTDIR\kiroku-cpu.exe"
  Delete "$INSTDIR\libmpv-2.dll"
  Delete "$INSTDIR\LICENSES.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINST_KEY}"
  DeleteRegKey HKCU "Software\Kiroku"
SectionEnd
