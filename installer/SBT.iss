[Setup]
AppId={{9F8E0D1A-88B3-4B2E-92E1-9B71A0000001}
AppName=SBT Lang
AppVersion=1.8.0
AppPublisher=Sbtias
DefaultDirName={autopf}\SBT Lang
DefaultGroupName=SBT Lang
OutputDir=output
OutputBaseFilename=SBT-Setup
Compression=lzma
SolidCompression=yes
ChangesEnvironment=yes
ArchitecturesInstallIn64BitMode=x64

[Files]
Source: "..\dist\sbt.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\vscode-extension\sbt-lang-1.8.0.vsix"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\SBT Lang Documentation"; Filename: "https://github.com/Sbtias/ss"

[Registry]
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}"; Flags: preservestringtype

[Run]
Filename: "{cmd}"; Parameters: "/C ""{code:GetVSCodeCode}"" --install-extension ""{app}\sbt-lang-1.8.0.vsix"" --force"; Flags: runhidden waituntilterminated; StatusMsg: "Installing the SBT Lang extension in Visual Studio Code..."; Check: VSCodeCodeExists

[Code]
var
  VSCodeCodePath: String;

function VSCodeCodeExists: Boolean;
var
  Candidate: String;
begin
  Candidate := ExpandConstant('{localappdata}\Programs\Microsoft VS Code\bin\code.cmd');
  if FileExists(Candidate) then
  begin
    VSCodeCodePath := Candidate;
    Result := True;
    Exit;
  end;

  Candidate := ExpandConstant('{pf}\Microsoft VS Code\bin\code.cmd');
  if FileExists(Candidate) then
  begin
    VSCodeCodePath := Candidate;
    Result := True;
    Exit;
  end;

  Candidate := ExpandConstant('{pf32}\Microsoft VS Code\bin\code.cmd');
  if FileExists(Candidate) then
  begin
    VSCodeCodePath := Candidate;
    Result := True;
    Exit;
  end;

  Result := False;
end;

function GetVSCodeCode(Param: String): String;
begin
  Result := VSCodeCodePath;
end;

function InitializeSetup(): Boolean;
begin
  Result := True;
end;
