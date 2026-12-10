; HorizonCraft VR — one-click Windows installer (Inno Setup)
; Per-user install (no UAC), Desktop + Start Menu shortcuts straight into
; horizon-client.exe, best-effort automatic resource preparation.
;
; Build (CI does this; see .github/workflows/windows-arm64-vr.yml):
;   iscc /DArch=x64   /DSourceDir=<staging-x64>   /DOutputDir=<out> packaging\windows\HorizonCraft.iss
;   iscc /DArch=arm64 /DSourceDir=<staging-arm64> /DOutputDir=<out> packaging\windows\HorizonCraft.iss
;
; Staging dir contract (files CI places there):
;   horizon-client.exe  horizon-ctl.exe  horizon-prepare.exe  horizon-server.exe
;   openxr_loader.dll   research-lock.json   PLAY.txt   README-WINDOWS-VR.md

#ifndef Arch
  #define Arch "x64"
#endif
#if Arch == "arm64"
  ; "arm64compatible" needs Inno Setup 6.5+; Chocolatey on the GH runners
  ; ships older, so use the plain native identifier (CI-verified).
  #define ArchIds "arm64"
#elif Arch == "x64"
  #define ArchIds "x64compatible"
#else
  #error Unknown Arch (expected "x64" or "arm64")
#endif
#ifndef SourceDir
  #define SourceDir "..\..\dist\horizoncraft-vr-windows-{#Arch}"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\dist\installer-{#Arch}"
#endif
#ifndef AppVersion
  #define AppVersion "1.0.3"
#endif

#define MyAppName "HorizonCraft VR"

[Setup]
AppId={{F16512FF-FBB5-4BE5-B3B3-20375D7F18DA}
AppName={#MyAppName}
AppVersion={#AppVersion}
AppPublisher=PcRoGamer (HorizonCraft-VR fork)
AppSupportURL=https://github.com/PcRoGamer/HorizonCraft-VR
DefaultDirName={localappdata}\HorizonCraft-VR
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed={#ArchIds}
ArchitecturesInstallIn64BitMode={#ArchIds}
OutputDir={#OutputDir}
OutputBaseFilename=HorizonCraft-VR-Setup-{#Arch}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
UninstallDisplayName={#MyAppName}

[Dirs]
Name: "{app}\resources"
Name: "{app}\game"

[Files]
Source: "{#SourceDir}\horizon-client.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\horizon-ctl.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\horizon-prepare.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\horizon-server.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\openxr_loader.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\research-lock.json"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\PLAY.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\README-WINDOWS-VR.md"; DestDir: "{app}"; Flags: ignoreversion
; Sibling of this script (not staged by CI):
Source: "prepare-install.ps1"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autodesktop}\HorizonCraft VR"; Filename: "{app}\horizon-client.exe"; Parameters: "--resources ""{app}\resources"" --game-dir ""{app}\game"""; WorkingDir: "{app}"; IconFilename: "{app}\horizon-client.exe"; Comment: "HorizonCraft VR"
Name: "{autostartmenu}\HorizonCraft VR\HorizonCraft VR"; Filename: "{app}\horizon-client.exe"; Parameters: "--resources ""{app}\resources"" --game-dir ""{app}\game"""; WorkingDir: "{app}"; IconFilename: "{app}\horizon-client.exe"; Comment: "HorizonCraft VR"

[Run]
; Best-effort: prepares resources from the user's own Minecraft 26.3.
; prepare-install.ps1 always exits 0 so a machine without Minecraft/Java
; still gets a successful install; see PLAY.txt for the manual step.
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\prepare-install.ps1"" -AppDir ""{app}"" -ResourcesDir ""{app}\resources"""; WorkingDir: "{app}"; Flags: waituntilidle; StatusMsg: "Preparing Horizon resources from your Minecraft 26.3..."; Description: "Prepare Horizon resources now (needs Minecraft 26.3 played once from the official launcher)"
