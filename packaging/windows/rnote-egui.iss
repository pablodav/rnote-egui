; Inno Setup installer script for Rnote (egui) on Windows 10/11 (x86_64)
; Pure Rust eframe/wgpu/hayro binary — zero GTK4/Adwaita/Poppler DLLs needed.

#ifndef MyAppVersion
  #define MyAppVersion "0.2.0"
#endif

#define MyAppName "Rnote (egui)"
#define MyAppPublisher "The Rnote Contributors"
#define MyAppURL "https://github.com/flxzt/rnote"
#define MyAppExeName "rnote-egui.exe"
#define MyAppAssocExtInk ".inkbook"
#define MyAppAssocExtRnote ".rnote"

[Setup]
AppId={{8D6C872D-0C92-4FAF-A495-518545049EAB}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
DefaultDirName={autopf}\Rnote-egui
DefaultGroupName=Rnote (egui)
AllowNoIcons=yes
LicenseFile=..\..\LICENSE
OutputDir=..\..\target\windows-installer
OutputBaseFilename=rnote-egui-{#MyAppVersion}-win64-setup
SetupIconFile=..\icons\rnote-egui.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesAssociations=yes
PrivilegesRequired=lowest

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\icons\rnote-egui.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\CREDITS.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\rnote-egui.ico"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\rnote-egui.ico"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Classes\{#MyAppAssocExtInk}\OpenWithProgids"; ValueType: string; ValueName: "RnoteEgui.Inkbook"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\RnoteEgui.Inkbook"; ValueType: string; ValueName: ""; ValueData: "Rnote Inkbook Document"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\RnoteEgui.Inkbook\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\rnote-egui.ico"
Root: HKA; Subkey: "Software\Classes\RnoteEgui.Inkbook\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""

Root: HKA; Subkey: "Software\Classes\{#MyAppAssocExtRnote}\OpenWithProgids"; ValueType: string; ValueName: "RnoteEgui.Rnote"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\RnoteEgui.Rnote"; ValueType: string; ValueName: ""; ValueData: "Rnote Vector Document"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\RnoteEgui.Rnote\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\rnote-egui.ico"
Root: HKA; Subkey: "Software\Classes\RnoteEgui.Rnote\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
