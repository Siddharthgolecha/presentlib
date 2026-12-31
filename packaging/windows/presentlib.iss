#define AppVersion GetEnv('PRESENTLIB_VERSION')
[Setup]
AppId={{A5897475-638C-4419-98C3-71A81A4B29CC}
AppName=presentlib
AppVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\presentlib
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\target\dist
OutputBaseFilename=presentlib-x86_64-pc-windows-gnu-setup
Compression=lzma2
SolidCompression=yes
UninstallDisplayIcon={app}\presentlib.exe
[Files]
Source: "..\..\target\release\presentlib.exe"; DestDir: "{app}"; Flags: ignoreversion
