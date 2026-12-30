; Inno Setup script for View.
;
; Build with:
;   ISCC.exe /DAppVersion=0.1.0 installer\View.iss
;
; The installer copies view.exe into a stable location and registers View as an
; image handler, so after installation the user can right-click an image ->
; "Open with" -> View -> "Always use this app". It never changes the current
; default handlers itself; that choice is left to the user in Windows.

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

#define AppName "View"
#define AppExeName "view.exe"
#define AppPublisher "tangxiaoqi-tangxiao"
#define AppURL "https://github.com/tangxiaoqi-tangxiao/View"
#define AppDescription "View - Image & Long-Strip Comic Viewer"
#define AppProgId "View.Image"
#define AppCapabilities "Software\View\Capabilities"

[Setup]
AppId={{6D4F9B2C-7A31-4E8B-9C5D-2F1A8E6B3D47}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}/issues
AppUpdatesURL={#AppURL}/releases
VersionInfoVersion={#AppVersion}
VersionInfoProductName={#AppName}
VersionInfoDescription={#AppDescription}
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
; Per-user install by default (no admin needed); user can opt into an
; all-users install, which writes the same keys under HKLM instead.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=View-v{#AppVersion}-windows-x64-setup
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\{#AppExeName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; Follow the Windows display language: Simplified Chinese on zh-CN systems,
; English on everything else. No language picker page is shown.
ShowLanguageDialog=no
; Notify Explorer (SHChangeNotify) after the registry entries change, so
; "Open with" picks View up immediately without a reboot or re-logon.
ChangesAssociations=yes

[Languages]
; ShowLanguageDialog=no below makes Setup pick the language matching the
; Windows display language automatically; English is the fallback.
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "chinesesimplified"; MessagesFile: "ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\{#AppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExeName}"
Name: "{autoprograms}\Uninstall {#AppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[Registry]
; ---------------------------------------------------------------------------
; ProgID for images handled by View (single ProgID shared by all types).
; ---------------------------------------------------------------------------
Root: HKA; Subkey: "Software\Classes\{#AppProgId}"; ValueType: string; ValueName: ""; ValueData: "{#AppName} Image"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\{#AppProgId}"; ValueType: string; ValueName: "FriendlyTypeName"; ValueData: "{#AppName} Image"
Root: HKA; Subkey: "Software\Classes\{#AppProgId}\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExeName}"",0"
Root: HKA; Subkey: "Software\Classes\{#AppProgId}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExeName}"" ""%1"""

; ---------------------------------------------------------------------------
; Applications\view.exe: how View is listed and launched from "Open with".
; ---------------------------------------------------------------------------
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExeName}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#AppName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExeName}"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: """{app}\{#AppExeName}"",0"
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExeName}"; ValueType: string; ValueName: ""; ValueData: "{#AppName}"
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExeName}\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExeName}"",0"
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExeName}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExeName}"" ""%1"""
; SupportedTypes is what makes View show up in the "Open with" dialog for
; each of these extensions (removed automatically on uninstall).
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExeName}\SupportedTypes"; ValueType: string; ValueName: ".png"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExeName}\SupportedTypes"; ValueType: string; ValueName: ".jpg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExeName}\SupportedTypes"; ValueType: string; ValueName: ".jpeg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExeName}\SupportedTypes"; ValueType: string; ValueName: ".gif"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExeName}\SupportedTypes"; ValueType: string; ValueName: ".webp"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExeName}\SupportedTypes"; ValueType: string; ValueName: ".bmp"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExeName}\SupportedTypes"; ValueType: string; ValueName: ".ico"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExeName}\SupportedTypes"; ValueType: string; ValueName: ".tif"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExeName}\SupportedTypes"; ValueType: string; ValueName: ".tiff"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExeName}\SupportedTypes"; ValueType: string; ValueName: ".svg"; ValueData: ""

; ---------------------------------------------------------------------------
; OpenWithProgids: adds the View ProgID to each type's "Open with" list.
; Only our own value is added and removed; the key is shared with other apps.
; ---------------------------------------------------------------------------
Root: HKA; Subkey: "Software\Classes\.png\OpenWithProgids"; ValueType: string; ValueName: "{#AppProgId}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.jpg\OpenWithProgids"; ValueType: string; ValueName: "{#AppProgId}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.jpeg\OpenWithProgids"; ValueType: string; ValueName: "{#AppProgId}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.gif\OpenWithProgids"; ValueType: string; ValueName: "{#AppProgId}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.webp\OpenWithProgids"; ValueType: string; ValueName: "{#AppProgId}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.bmp\OpenWithProgids"; ValueType: string; ValueName: "{#AppProgId}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.ico\OpenWithProgids"; ValueType: string; ValueName: "{#AppProgId}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.tif\OpenWithProgids"; ValueType: string; ValueName: "{#AppProgId}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.tiff\OpenWithProgids"; ValueType: string; ValueName: "{#AppProgId}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.svg\OpenWithProgids"; ValueType: string; ValueName: "{#AppProgId}"; ValueData: ""; Flags: uninsdeletevalue

; ---------------------------------------------------------------------------
; Default Programs registration: lists View in Settings > Default apps and
; tells Windows which ProgID handles each extension.
; ---------------------------------------------------------------------------
; Parent key is ours too; remove it on uninstall once Capabilities is gone.
Root: HKA; Subkey: "Software\View"; Flags: uninsdeletekeyifempty
Root: HKA; Subkey: "{#AppCapabilities}"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#AppName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "{#AppCapabilities}"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "{#AppDescription}"
Root: HKA; Subkey: "{#AppCapabilities}"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: """{app}\{#AppExeName}"",0"
Root: HKA; Subkey: "{#AppCapabilities}\FileAssociations"; ValueType: string; ValueName: ".png"; ValueData: "{#AppProgId}"
Root: HKA; Subkey: "{#AppCapabilities}\FileAssociations"; ValueType: string; ValueName: ".jpg"; ValueData: "{#AppProgId}"
Root: HKA; Subkey: "{#AppCapabilities}\FileAssociations"; ValueType: string; ValueName: ".jpeg"; ValueData: "{#AppProgId}"
Root: HKA; Subkey: "{#AppCapabilities}\FileAssociations"; ValueType: string; ValueName: ".gif"; ValueData: "{#AppProgId}"
Root: HKA; Subkey: "{#AppCapabilities}\FileAssociations"; ValueType: string; ValueName: ".webp"; ValueData: "{#AppProgId}"
Root: HKA; Subkey: "{#AppCapabilities}\FileAssociations"; ValueType: string; ValueName: ".bmp"; ValueData: "{#AppProgId}"
Root: HKA; Subkey: "{#AppCapabilities}\FileAssociations"; ValueType: string; ValueName: ".ico"; ValueData: "{#AppProgId}"
Root: HKA; Subkey: "{#AppCapabilities}\FileAssociations"; ValueType: string; ValueName: ".tif"; ValueData: "{#AppProgId}"
Root: HKA; Subkey: "{#AppCapabilities}\FileAssociations"; ValueType: string; ValueName: ".tiff"; ValueData: "{#AppProgId}"
Root: HKA; Subkey: "{#AppCapabilities}\FileAssociations"; ValueType: string; ValueName: ".svg"; ValueData: "{#AppProgId}"
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "{#AppName}"; ValueData: "{#AppCapabilities}"; Flags: uninsdeletevalue

; ---------------------------------------------------------------------------
; App Paths: lets "view.exe" resolve from Run / Open with. Removed on uninstall.
; ---------------------------------------------------------------------------
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#AppExeName}"; ValueType: string; ValueName: ""; ValueData: "{app}\{#AppExeName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#AppExeName}"; ValueType: string; ValueName: "Path"; ValueData: "{app}"
