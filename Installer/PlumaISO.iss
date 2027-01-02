#define MyAppName "PlumaISO"
#ifndef MyAppVersion
  #define MyAppVersion "1.0"
#endif
#define MyAppPublisher "PlumaISO"
#define MyAppExeName "PlumaISO.exe"

[Setup]
AppId={{A925BB86-0DAE-4DE2-9443-8007FB8D7889}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=Output
OutputBaseFilename=PlumaISO-Setup
SetupIconFile=..\assets\plumaiso.ico
UninstallDisplayIcon={app}\{#MyAppExeName},0
UninstallDisplayName={#MyAppName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=no
RestartApplications=no
ShowLanguageDialog=no
VersionInfoVersion={#MyAppVersion}.0.0
VersionInfoProductName={#MyAppName}
VersionInfoDescription=PlumaISO - Instalador pequeno (baixa a versao mais nova)
VersionInfoCopyright={#MyAppPublisher}

[Languages]
Name: "brazilian"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "Criar atalho na area de trabalho"; GroupDescription: "Atalhos:"

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; IconIndex: 0; Comment: "Editor de ISO do Windows 11"
Name: "{autoprograms}\Desinstalar o {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; IconIndex: 0; Tasks: desktopicon

[UninstallDelete]
Type: filesandordirs; Name: "{app}"

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Abrir o {#MyAppName} agora"; Flags: shellexec nowait postinstall skipifsilent; Check: AppExeExists

[Code]
var
  StagingDir: String;

function AppExeExists: Boolean;
begin
  Result := FileExists(ExpandConstant('{app}\{#MyAppExeName}'));
end;

procedure CopyRequiredFile(const FileName: String);
var
  Src, Dst: String;
begin
  Src := StagingDir + '\' + FileName;
  Dst := ExpandConstant('{app}\') + FileName;
  if not FileExists(Src) then
    RaiseException('Arquivo baixado nao encontrado: ' + FileName + '. Verifique a internet e tente instalar de novo.');
  if not FileCopy(Src, Dst, False) then
    RaiseException('Nao foi possivel copiar ' + FileName + '. Feche o PlumaISO e tente de novo.');
  if not FileExists(Dst) then
    RaiseException('Arquivo nao ficou na pasta do programa: ' + FileName);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ScriptPath, PsCmd: String;
  ResultCode: Integer;
begin
  Result := '';
  StagingDir := ExpandConstant('{commonappdata}\PlumaISO\stage');
  ForceDirectories(StagingDir);
  ScriptPath := ExpandConstant('{tmp}\pluma_fetch.ps1');
  SaveStringToFile(ScriptPath,
    '$ErrorActionPreference = "Stop"' + #13#10 +
    '[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12' + #13#10 +
    '$hdr = @{ "User-Agent" = "PlumaISO-Installer" }' + #13#10 +
    '$manifest = Invoke-RestMethod -Uri "https://github.com/diegovansavis/plumaiso/releases/latest/download/manifest.json" -Headers $hdr -TimeoutSec 15' + #13#10 +
    'if (-not ($manifest.files | Where-Object { $_.name -eq "PlumaISO.exe" })) { throw "manifest_missing_file" }' + #13#10 +
    '$stage = "' + StagingDir + '"' + #13#10 +
    'foreach ($f in $manifest.files) {' + #13#10 +
    '  if ($f.name -ne "PlumaISO.exe") { throw "unexpected_file" }' + #13#10 +
    '  $dst = Join-Path $stage $f.name' + #13#10 +
    '  Invoke-WebRequest -Uri $f.url -OutFile $dst -UseBasicParsing -TimeoutSec 60' + #13#10 +
    '  $sz = (Get-Item $dst).Length' + #13#10 +
    '  $hash = (Get-FileHash $dst -Algorithm SHA256).Hash.ToLower()' + #13#10 +
    '  if ($sz -ne [int64]$f.size -or $hash -ne $f.sha256.ToLower()) { throw "integrity_fail" }' + #13#10 +
    '}' + #13#10,
    False);
  PsCmd := '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "' + ScriptPath + '"';
  if not Exec('powershell.exe', PsCmd, '', SW_HIDE, ewWaitUntilTerminated, ResultCode) or (ResultCode <> 0) then
    Result := 'Sem internet ou nao foi possivel baixar do GitHub agora. Conecte-se a internet e tente de novo.';
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  ResultCode: Integer;
begin
  if CurStep = ssInstall then
  begin
    Exec('taskkill.exe', '/F /IM PlumaISO.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    Sleep(1000);
  end
  else if CurStep = ssPostInstall then
  begin
    ForceDirectories(ExpandConstant('{app}'));
    CopyRequiredFile('PlumaISO.exe');
    DelTree(StagingDir, True, True, True);
    if WizardSilent() then
      Exec(ExpandConstant('{app}\{#MyAppExeName}'), '', '', SW_SHOWNORMAL, ewNoWait, ResultCode);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    Exec('taskkill.exe', '/F /IM PlumaISO.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    Sleep(1000);
  end;
end;
