[Setup]
AppId={{9F8E0D1A-88B3-4B2E-92E1-9B71A0000001}
AppName=SBT Lang
AppVersion=1.0.0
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

[Icons]
Name: "{group}\SBT Lang Documentation"; Filename: "https://github.com/Sbtias/ss"

[Registry]
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}"; Flags: preservestringtype

[Code]
function InitializeSetup(): Boolean;
begin
  Result := True;
end;
