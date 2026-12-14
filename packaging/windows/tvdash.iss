; Windows installer for tvdash (Inno Setup 6).
;
; Built by bundle.ps1 -Installer, which passes the bundle folder and the version:
;   ISCC.exe /DAppVersion=1.17.0 /DBundleDir=<dist\tvdash-...-windows-x64> /DOutDir=<dist> tvdash.iss
;
; Installs for the current user (no admin) into %LOCALAPPDATA%\Programs\tvdash, the same
; folder and Start menu entry install.ps1 uses, so it upgrades a script install in place.
; Uninstalling keeps config (%APPDATA%\tvdash), the browser profile and log
; (%LOCALAPPDATA%\tvdash) and the sign-ins in Windows Credential Manager.

#ifndef AppVersion
  #error Pass /DAppVersion=x.y.z (bundle.ps1 -Installer does this)
#endif
#ifndef BundleDir
  #error Pass /DBundleDir=<bundle folder> (bundle.ps1 -Installer does this)
#endif
#ifndef OutDir
  #define OutDir "."
#endif

[Setup]
AppId={{6E0B3F52-9C1D-4B7A-A8E4-2D5F7C1B9A30}
AppName=tvdash
AppVersion={#AppVersion}
AppVerName=tvdash {#AppVersion}
AppPublisher=tvdash
DefaultDirName={localappdata}\Programs\tvdash
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#OutDir}
OutputBaseFilename=tvdash-{#AppVersion}-windows-x64-setup
SetupIconFile=tvdash.ico
UninstallDisplayIcon={app}\tvdash.exe
UninstallDisplayName=tvdash
WizardStyle=modern
Compression=lzma2/ultra64
SolidCompression=yes
; tvdash is single-instance: ask to close a running copy before replacing it.
CloseApplications=yes
RestartApplications=no

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
Name: "autostart"; Description: "Start tvdash when I sign in"; Flags: unchecked

[Files]
Source: "{#BundleDir}\tvdash.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BundleDir}\libmpv-2.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BundleDir}\mpv.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BundleDir}\tvdash.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BundleDir}\back-pill\*"; DestDir: "{app}\back-pill"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{userprograms}\tvdash"; Filename: "{app}\tvdash.exe"; WorkingDir: "{app}"; Comment: "TV dashboard: Plex, Jellyfin and streaming on the TV"
Name: "{userdesktop}\tvdash"; Filename: "{app}\tvdash.exe"; WorkingDir: "{app}"; Tasks: desktopicon
Name: "{userstartup}\tvdash"; Filename: "{app}\tvdash.exe"; WorkingDir: "{app}"; Tasks: autostart

[Run]
Filename: "{app}\tvdash.exe"; Description: "Start tvdash now"; WorkingDir: "{app}"; Flags: nowait postinstall skipifsilent
