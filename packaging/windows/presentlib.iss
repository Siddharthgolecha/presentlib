#define AppVersion GetEnv('PRESENTLIB_VERSION')
#ifndef BinaryDir
#define BinaryDir "..\..\target\release"
#endif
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
ChangesEnvironment=yes
[Files]
Source: "{#BinaryDir}\presentlib.exe"; DestDir: "{app}"; Flags: ignoreversion

[Code]
procedure UpdatePath(Removing: Boolean);
var
  Current, Entry, Marker: string;
  Position: Integer;
begin
  Entry := ExpandConstant('{app}');
  Marker := 'Software\presentlib\Installer';
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', Current) then
    Current := '';
  Current := ';' + Current + ';';
  Position := Pos(';' + Lowercase(Entry) + ';', Lowercase(Current));
  if Removing then begin
    if not RegValueExists(HKCU, Marker, 'AddedPath') then exit;
    if Position > 0 then begin
      Delete(Current, Position + 1, Length(Entry) + 1);
      RegWriteExpandStringValue(HKCU, 'Environment', 'Path', Copy(Current, 2, Length(Current) - 2));
    end;
    RegDeleteValue(HKCU, Marker, 'AddedPath');
  end else if Position = 0 then begin
    if Current = ';;' then Current := ';';
    if not RegWriteExpandStringValue(HKCU, 'Environment', 'Path', Copy(Current, 2, Length(Current)) + Entry) then
      RaiseException('Could not update your user PATH.');
    RegWriteStringValue(HKCU, Marker, 'AddedPath', Entry);
  end;
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step = ssPostInstall then UpdatePath(False);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then UpdatePath(True);
end;
