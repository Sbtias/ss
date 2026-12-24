[Setup]
AppId={{9F8E0D1A-88B3-4B2E-92E1-9B71A0000001}
AppName=SoftynScript
AppVersion=2.3.0
AppPublisher=Sbtias
DefaultDirName={autopf}\SoftynScript
DefaultGroupName=SoftynScript
OutputDir=output
OutputBaseFilename=SoftynScript-Setup
Compression=lzma
SolidCompression=yes
ChangesEnvironment=yes
ArchitecturesInstallIn64BitMode=x64

[Files]
Source: "..\dist\ss.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\ss-ide.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\vscode-extension\softynscript-2.3.0.vsix"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\SoftynScript IDE"; Filename: "{app}\ss-ide.exe"
Name: "{group}\SoftynScript Documentation"; Filename: "https://github.com/Sbtias/ss"

[Registry]
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}"; Flags: preservestringtype

[Run]
Filename: "{cmd}"; Parameters: "/C ""{code:GetVSCodeCode}"" --install-extension ""{app}\softynscript-2.3.0.vsix"" --force"; Flags: runhidden waituntilterminated; StatusMsg: "Installing the SoftynScript extension in Visual Studio Code..."; Check: VSCodeCodeExists

[Code]
function GetVSCodeCode(Param: String): String;
var
  Candidate: String;
begin
  Result := '';

  Candidate := ExpandConstant('{localappdata}\Programs\Microsoft VS Code\bin\code.cmd');
  if FileExists(Candidate) then
  begin
    Result := Candidate;
    Exit;
  end;

  Candidate := ExpandConstant('{pf}\Microsoft VS Code\bin\code.cmd');
  if FileExists(Candidate) then
  begin
    Result := Candidate;
    Exit;
  end;

  Candidate := ExpandConstant('{pf32}\Microsoft VS Code\bin\code.cmd');
  if FileExists(Candidate) then
  begin
    Result := Candidate;
    Exit;
  end;
end;

function VSCodeCodeExists: Boolean;
begin
  Result := GetVSCodeCode('') <> '';
end;

function InitializeSetup(): Boolean;
begin
  Result := True;
end;
