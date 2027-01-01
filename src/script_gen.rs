use crate::models::BuildConfig;

fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn sanitize_account_name(raw: &str) -> String {
    let filtered: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-' || *c == ' ')
        .take(20)
        .collect();
    if filtered.trim().is_empty() {
        "Usuario".to_string()
    } else {
        filtered.trim().to_string()
    }
}

pub fn generate_autounattend_xml(cfg: &BuildConfig) -> String {
    let skip_ms = cfg.is_opt_enabled("oobe_skip_ms_account");
    let create_local = cfg.is_opt_enabled("oobe_create_local");
    let run_ps1 = cfg.is_opt_enabled("oobe_first_logon_ps1");
    let clean_start = cfg.is_opt_enabled("oobe_clean_taskbar_start");
    let clear_perf = cfg.is_opt_enabled("oobe_clear_perflogs_panther");
    let rm_bloat = cfg.is_opt_enabled("app_bloat_suite");
    let rm_onedrive = cfg.is_opt_enabled("app_onedrive");
    let disable_telemetry = cfg.is_opt_enabled("svc_diagtrack");
    let disable_backup_intro = cfg.is_opt_enabled("app_backup_intro");

    let account_name = xml_escape(&sanitize_account_name(&cfg.local_account_name));

    let mut sync_cmds: Vec<(String, String)> = Vec::new();
    if disable_telemetry {
        sync_cmds.push((
            r#"reg add "HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection" /v AllowTelemetry /t REG_DWORD /d 0 /f"#.to_string(),
            "Disable telemetry".to_string(),
        ));
    }
    if rm_bloat {
        sync_cmds.push((
            r#"reg add "HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot" /v TurnOffWindowsCopilot /t REG_DWORD /d 1 /f"#.to_string(),
            "Disable Copilot".to_string(),
        ));
        sync_cmds.push((
            r#"reg add "HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsAI" /v DisableAIDataAnalysis /t REG_DWORD /d 1 /f"#.to_string(),
            "Disable Recall".to_string(),
        ));
        sync_cmds.push((
            r#"reg add "HKLM\SOFTWARE\Policies\Microsoft\Edge" /v HideFirstRunExperience /t REG_DWORD /d 1 /f"#.to_string(),
            "Hide Edge first run".to_string(),
        ));
        sync_cmds.push((
            r#"reg add "HKLM\SOFTWARE\Policies\Microsoft\Dsh" /v AllowNewsAndInterests /t REG_DWORD /d 0 /f"#.to_string(),
            "Disable Widgets".to_string(),
        ));
        sync_cmds.push((
            r#"reg add "HKLM\SOFTWARE\Microsoft\PolicyManager\default\NewsAndInterests\AllowNewsAndInterests" /v value /t REG_DWORD /d 0 /f"#.to_string(),
            "Widgets MDM policy".to_string(),
        ));
        sync_cmds.push((
            r#"reg add "HKLM\SOFTWARE\Policies\Microsoft\EdgeUpdate" /v CreateDesktopShortcutDefault /t REG_DWORD /d 0 /f"#.to_string(),
            "Edge no desktop shortcut".to_string(),
        ));
    }
    if rm_bloat || disable_backup_intro {
        sync_cmds.push((
            r#"reg add "HKLM\SOFTWARE\Policies\Microsoft\Windows\CloudContent" /v DisableWindowsConsumerFeatures /t REG_DWORD /d 1 /f"#.to_string(),
            "Disable consumer features".to_string(),
        ));
    }
    if clean_start {
        sync_cmds.push((
            r#"reg add "HKLM\SOFTWARE\Microsoft\PolicyManager\current\device\Start" /v ConfigureStartPins /t REG_SZ /d "{\"pinnedList\":[]}" /f"#.to_string(),
            "Start pins policy empty".to_string(),
        ));
        sync_cmds.push((
            r#"reg add "HKLM\SOFTWARE\Microsoft\PolicyManager\current\device\Start" /v ConfigureStartPins_ProviderSet /t REG_DWORD /d 1 /f"#.to_string(),
            "Start pins provider set".to_string(),
        ));
        sync_cmds.push((
            r#"cmd.exe /c if not exist "C:\Users\Default\AppData\Local\Microsoft\Windows\Shell" md "C:\Users\Default\AppData\Local\Microsoft\Windows\Shell""#.to_string(),
            "Create Default Shell folder".to_string(),
        ));
        sync_cmds.push((
            r#"powershell.exe -NoProfile -Command "[IO.File]::WriteAllBytes('C:\Users\Default\AppData\Local\Microsoft\Windows\Shell\LayoutModification.xml',[Convert]::FromBase64String('PExheW91dE1vZGlmaWNhdGlvblRlbXBsYXRlIHhtbG5zPSJodHRwOi8vc2NoZW1hcy5taWNyb3NvZnQuY29tL1N0YXJ0LzIwMTQvTGF5b3V0TW9kaWZpY2F0aW9uIiB4bWxuczpkZWZhdWx0bGF5b3V0PSJodHRwOi8vc2NoZW1hcy5taWNyb3NvZnQuY29tL1N0YXJ0LzIwMTQvRnVsbERlZmF1bHRMYXlvdXQiIHhtbG5zOnRhc2tiYXI9Imh0dHA6Ly9zY2hlbWFzLm1pY3Jvc29mdC5jb20vU3RhcnQvMjAxNC9UYXNrYmFyTGF5b3V0IiBWZXJzaW9uPSIxIj48Q3VzdG9tVGFza2JhckxheW91dENvbGxlY3Rpb24gUGluTGlzdFBsYWNlbWVudD0iUmVwbGFjZSI+PGRlZmF1bHRsYXlvdXQ6VGFza2JhckxheW91dD48dGFza2JhcjpUYXNrYmFyUGluTGlzdD48dGFza2JhcjpEZXNrdG9wQXBwIERlc2t0b3BBcHBsaWNhdGlvbkxpbmtQYXRoPSIjbGVhdmVlbXB0eSIvPjwvdGFza2JhcjpUYXNrYmFyUGluTGlzdD48L2RlZmF1bHRsYXlvdXQ6VGFza2JhckxheW91dD48L0N1c3RvbVRhc2tiYXJMYXlvdXRDb2xsZWN0aW9uPjwvTGF5b3V0TW9kaWZpY2F0aW9uVGVtcGxhdGU+'))""#.to_string(),
            "Write LayoutModification.xml".to_string(),
        ));
        sync_cmds.push((
            r#"powershell.exe -NoProfile -Command "[IO.File]::WriteAllBytes('C:\Users\Default\AppData\Local\Microsoft\Windows\Shell\LayoutModification.json',[Convert]::FromBase64String('eyJwaW5uZWRMaXN0IjpbXX0='))""#.to_string(),
            "Write LayoutModification.json".to_string(),
        ));
    }
    if rm_onedrive {
        sync_cmds.push((
            r#"cmd.exe /c reg load HKU\pluma-def C:\Users\Default\NTUSER.DAT & reg add "HKU\pluma-def\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" /v TaskbarDa /t REG_DWORD /d 0 /f & reg delete "HKU\pluma-def\Software\Microsoft\Windows\CurrentVersion\Run" /v OneDriveSetup /f >nul 2>&1 & reg unload HKU\pluma-def"#.to_string(),
            "Default user OneDrive/Widgets cleanup".to_string(),
        ));
        sync_cmds.push((
            r#"reg add "HKLM\SOFTWARE\Policies\Microsoft\Windows\OneDrive" /v DisableFileSyncNGSC /t REG_DWORD /d 1 /f"#.to_string(),
            "Disable OneDrive file sync".to_string(),
        ));
    }
    if rm_bloat {
        sync_cmds.push((
            r#"powershell.exe -NoProfile -Command "$n=@('Clipchamp.Clipchamp','Microsoft.BingNews','Microsoft.BingWeather','Microsoft.MicrosoftSolitaireCollection','MSTeams','Microsoft.Copilot','Microsoft.Todos','Microsoft.WindowsFeedbackHub','Microsoft.GetHelp','Microsoft.MicrosoftStickyNotes','Microsoft.PowerAutomateDesktop','Microsoft.Windows.DevHome','Microsoft.OutlookForWindows','Microsoft.MicrosoftOfficeHub','MicrosoftCorporationII.QuickAssist','MicrosoftCorporationII.MicrosoftFamily','Microsoft.WindowsSoundRecorder','Microsoft.WindowsAlarms','Microsoft.BingSearch','MicrosoftWindows.CrossDevice','Microsoft.Edge.GameAssist','Microsoft.Windows.Photos');Get-AppxProvisionedPackage -Online|Where-Object{$n -contains $_.DisplayName}|Remove-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue""#.to_string(),
            "Remove provisioned bloatware apps".to_string(),
        ));
    }

    let mut sync_xml = String::new();
    for (idx, (cmd_path, desc)) in sync_cmds.iter().enumerate() {
        sync_xml.push_str(&format!(
            "                <RunSynchronousCommand wcm:action=\"add\">\n                    <Order>{}</Order>\n                    <Path>{}</Path>\n                    <Description>{}</Description>\n                </RunSynchronousCommand>\n",
            idx + 1,
            xml_escape(cmd_path),
            xml_escape(desc)
        ));
    }

    let specialize_block = if sync_cmds.is_empty() {
        String::new()
    } else {
        format!(
            r#"    <settings pass="specialize">
        <component name="Microsoft-Windows-Deployment"
                   processorArchitecture="amd64"
                   publicKeyToken="31bf3856ad364e35"
                   language="neutral"
                   versionScope="nonSxS"
                   xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State"
                   xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
            <RunSynchronous>
{}            </RunSynchronous>
        </component>
    </settings>

"#,
            sync_xml
        )
    };

    let oobe_block = if skip_ms {
        r#"            <OOBE>
                <HideEULAPage>true</HideEULAPage>
                <HideLocalAccountScreen>false</HideLocalAccountScreen>
                <HideOnlineAccountScreens>true</HideOnlineAccountScreens>
                <HideOEMRegistrationScreen>true</HideOEMRegistrationScreen>
                <HideWirelessSetupInOOBE>true</HideWirelessSetupInOOBE>
                <ProtectYourPC>3</ProtectYourPC>
            </OOBE>"#
    } else {
        r#"            <OOBE>
                <HideOEMRegistrationScreen>true</HideOEMRegistrationScreen>
                <ProtectYourPC>3</ProtectYourPC>
            </OOBE>"#
    };

    let accounts_block = if create_local {
        format!(
            r#"
            <UserAccounts>
                <LocalAccounts>
                    <LocalAccount wcm:action="add">
                        <Name>{}</Name>
                        <Group>Administrators</Group>
                        <Password>
                            <Value></Value>
                            <PlainText>true</PlainText>
                        </Password>
                    </LocalAccount>
                </LocalAccounts>
            </UserAccounts>"#,
            account_name
        )
    } else {
        String::new()
    };

    let mut logon_cmds: Vec<(String, String)> = Vec::new();
    if clear_perf {
        logon_cmds.push((
            r#"cmd.exe /c if exist "%SystemDrive%\PerfLogs" rd /s /q "%SystemDrive%\PerfLogs""#.to_string(),
            "Delete PerfLogs Directory".to_string(),
        ));
        logon_cmds.push((
            r#"cmd.exe /c del /f /q "%PUBLIC%\Desktop\*.lnk" "%USERPROFILE%\Desktop\*.lnk" "%USERPROFILE%\Desktop\*.url""#.to_string(),
            "Clear default desktop shortcuts".to_string(),
        ));
        logon_cmds.push((
            r#"cmd.exe /c if exist "%WINDIR%\Panther\unattend.xml" del /f /q "%WINDIR%\Panther\unattend.xml""#.to_string(),
            "Remove cached answer file".to_string(),
        ));
    }
    if run_ps1 {
        logon_cmds.push((
            r#"powershell.exe -NoProfile -ExecutionPolicy Bypass -File "C:\Windows\Setup\Scripts\Instalar.ps1""#.to_string(),
            "Executar PlumaISO Instalar.ps1 no primeiro login".to_string(),
        ));
    }

    let mut logon_xml = String::new();
    for (idx, (cmd_line, desc)) in logon_cmds.iter().enumerate() {
        logon_xml.push_str(&format!(
            "                <SynchronousCommand wcm:action=\"add\">\n                    <Order>{}</Order>\n                    <Description>{}</Description>\n                    <CommandLine>{}</CommandLine>\n                    <RequiresUserInput>false</RequiresUserInput>\n                </SynchronousCommand>\n",
            idx + 1,
            xml_escape(desc),
            xml_escape(cmd_line)
        ));
    }

    let first_logon_block = if logon_cmds.is_empty() {
        String::new()
    } else {
        format!(
            "\n            <FirstLogonCommands>\n{}            </FirstLogonCommands>",
            logon_xml
        )
    };

    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<unattend xmlns="urn:schemas-microsoft-com:unattend">
    <settings pass="windowsPE">
        <component name="Microsoft-Windows-Setup"
                   processorArchitecture="amd64"
                   publicKeyToken="31bf3856ad364e35"
                   language="neutral"
                   versionScope="nonSxS"
                   xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State"
                   xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
            <UserData>
                <AcceptEula>true</AcceptEula>
                <ProductKey>
                    <WillShowUI>Never</WillShowUI>
                </ProductKey>
            </UserData>
        </component>
    </settings>

{}    <settings pass="oobeSystem">
        <component name="Microsoft-Windows-Shell-Setup"
                   processorArchitecture="amd64"
                   publicKeyToken="31bf3856ad364e35"
                   language="neutral"
                   versionScope="nonSxS"
                   xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State"
                   xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
{}{}{}
        </component>
    </settings>
</unattend>
"#,
        specialize_block, oobe_block, accounts_block, first_logon_block
    )
}

pub fn generate_instalar_ps1(cfg: &BuildConfig) -> String {
    let mut ps = String::new();

    ps.push_str(
        r#"# ==========================================================
# PlumaISO - Script de Pos-Instalacao Automatica (Windows 11)
# ==========================================================
$currentIdentity = [Security.Principal.WindowsIdentity]::GetCurrent()
$isSystem = ($currentIdentity.User.Value -eq "S-1-5-18")
$isAdmin = ([Security.Principal.WindowsPrincipal] $currentIdentity).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)

if (-not $isAdmin -and -not $isSystem) {
    if ($MyInvocation.MyCommand.Path) {
        Start-Process -FilePath "powershell.exe" -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$($MyInvocation.MyCommand.Path)`"" -Verb RunAs
    }
    exit
}
"#,
    );

    if cfg.is_opt_enabled("oem_quickedit_lock") {
        ps.push_str(
            r#"
if (-not $isSystem) {
    [Console]::TreatControlCAsInput = $true
    try {
        $winApi = Add-Type -MemberDefinition @'
            [DllImport("kernel32.dll")]
            public static extern IntPtr GetConsoleWindow();
            [DllImport("kernel32.dll")]
            public static extern IntPtr GetStdHandle(int nStdHandle);
            [DllImport("kernel32.dll")]
            public static extern bool GetConsoleMode(IntPtr hConsoleHandle, out uint lpMode);
            [DllImport("kernel32.dll")]
            public static extern bool SetConsoleMode(IntPtr hConsoleHandle, uint dwMode);
            [DllImport("user32.dll")]
            public static extern IntPtr GetSystemMenu(IntPtr hWnd, bool bRevert);
            [DllImport("user32.dll")]
            public static extern bool DeleteMenu(IntPtr hMenu, uint uPosition, uint uFlags);
            [DllImport("user32.dll")]
            public static extern int GetWindowLong(IntPtr hWnd, int nIndex);
            [DllImport("user32.dll")]
            public static extern int SetWindowLong(IntPtr hWnd, int nIndex, int dwNewLong);
'@ -Name "Win32WindowLock" -Namespace "Win32" -PassThru -ErrorAction Stop

        $STD_INPUT_HANDLE = -10
        $ENABLE_QUICK_EDIT_MODE = 0x0040
        $ENABLE_EXTENDED_FLAGS = 0x0080
        $hStdin = $winApi::GetStdHandle($STD_INPUT_HANDLE)
        [uint32]$consoleMode = 0
        if ($winApi::GetConsoleMode($hStdin, [ref]$consoleMode)) {
            $consoleMode = ($consoleMode -band (-bnot $ENABLE_QUICK_EDIT_MODE)) -bor $ENABLE_EXTENDED_FLAGS
            [void]$winApi::SetConsoleMode($hStdin, $consoleMode)
        }

        $hwnd = $winApi::GetConsoleWindow()
        if ($hwnd -ne [IntPtr]::Zero) {
            $menu = $winApi::GetSystemMenu($hwnd, $false)
            [void]$winApi::DeleteMenu($menu, 0xF060, 0x0000)
            [void]$winApi::DeleteMenu($menu, 0xF020, 0x0000)
            [void]$winApi::DeleteMenu($menu, 0xF030, 0x0000)

            $GWL_STYLE = -16
            $WS_MINIMIZEBOX = 0x00020000
            $WS_MAXIMIZEBOX = 0x00010000
            $style = $winApi::GetWindowLong($hwnd, $GWL_STYLE)
            $newStyle = $style -band (-bnot $WS_MINIMIZEBOX) -band (-bnot $WS_MAXIMIZEBOX)
            [void]$winApi::SetWindowLong($hwnd, $GWL_STYLE, $newStyle)
        }
    } catch {}
}
"#,
        );
    }

    ps.push_str(
        r##"
if (-not $isSystem) {
    $Host.UI.RawUI.WindowTitle = "PlumaISO - Instalacao Automatica Windows 11"
    $Host.UI.RawUI.BackgroundColor = "Black"
    $Host.UI.RawUI.ForegroundColor = "White"
    Clear-Host
}

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$logPath = "C:\Windows\Temp\InstallLog.txt"
if (-not (Test-Path -LiteralPath "C:\Windows\Temp")) {
    New-Item -Path "C:\Windows\Temp" -ItemType Directory -Force | Out-Null
}

function Write-Log {
    param([string]$Message)
    "[$(Get-Date -Format 'HH:mm:ss')] $Message" | Out-File -FilePath $logPath -Append -Encoding UTF8
}

function Set-RegValue {
    param(
        [string]$Path,
        [string]$Name,
        [object]$Value,
        [Microsoft.Win32.RegistryValueKind]$Type = [Microsoft.Win32.RegistryValueKind]::DWord
    )
    try {
        if (-not (Test-Path -LiteralPath $Path)) {
            New-Item -Path $Path -Force -ErrorAction Stop | Out-Null
        }
        if ($Type -eq [Microsoft.Win32.RegistryValueKind]::DWord) {
            Set-ItemProperty -LiteralPath $Path -Name $Name -Value ([int]$Value) -Type DWord -ErrorAction Stop
        } elseif ($Type -eq [Microsoft.Win32.RegistryValueKind]::String) {
            Set-ItemProperty -LiteralPath $Path -Name $Name -Value ([string]$Value) -Type String -ErrorAction Stop
        } elseif ($Type -eq [Microsoft.Win32.RegistryValueKind]::Binary) {
            Set-ItemProperty -LiteralPath $Path -Name $Name -Value ([byte[]]$Value) -Type Binary -ErrorAction Stop
        }
    } catch {
        Write-Log "ERRO REG ($Path -> $Name): $($_.Exception.Message)"
    }
}

function Test-AppInstalled {
    param([string]$RelativePath)
    if ([string]::IsNullOrWhiteSpace($RelativePath)) { return $null }
    $roots = @($env:ProgramFiles, ${env:ProgramFiles(x86)}) | Where-Object { $_ }
    foreach ($root in $roots) {
        $candidate = Join-Path $root $RelativePath
        if (Test-Path -LiteralPath $candidate) { return $candidate }
    }
    return $null
}

function Wait-ForAppInstalled {
    param([string]$RelativePath, [int]$MaxSeconds = 20)
    for ($t = 0; $t -lt $MaxSeconds; $t++) {
        $found = Test-AppInstalled -RelativePath $RelativePath
        if ($found) { return $found }
        Start-Sleep -Seconds 1
    }
    return $null
}

function Invoke-Installer {
    param([string]$Nome, [string]$Caminho, [string]$Argumentos, [int]$Porcentagem, [int]$TimeoutSegundos = 900)
    $pontos = @(".", "..", "...", "....", ".....", "......", ".......")
    $proc = $null
    try {
        if ($Nome -like "Visual C++ 2005*" -or $Nome -like "Visual C++ 2008*") {
            $proc = Start-Process -FilePath "cmd.exe" -ArgumentList "/c `"`"$Caminho`" $Argumentos`"" -WorkingDirectory $scriptDir -WindowStyle Hidden -PassThru -ErrorAction Stop
        } elseif ([string]::IsNullOrWhiteSpace($Argumentos)) {
            $proc = Start-Process -FilePath $Caminho -WorkingDirectory $scriptDir -WindowStyle Hidden -PassThru -ErrorAction Stop
        } else {
            $proc = Start-Process -FilePath $Caminho -ArgumentList $Argumentos -WorkingDirectory $scriptDir -WindowStyle Hidden -PassThru -ErrorAction Stop
        }
    } catch {
        Write-Log "ERRO ao iniciar $Nome : $($_.Exception.Message)"
        return -1
    }
    if (-not $proc) { return -1 }

    $inicio = Get-Date
    $i = 0
    while (-not $proc.HasExited) {
        if (((Get-Date) - $inicio).TotalSeconds -ge $TimeoutSegundos) {
            Write-Log "ERRO: $Nome excedeu timeout."
            Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
            return -2
        }
        if (-not $isSystem) {
            $p = $pontos[$i % $pontos.Count]
            $barra = ("#" * [math]::Floor($Porcentagem / 5)).PadRight(20, "-")
            Write-Host "`r  [$barra] $Porcentagem% | Instalando: $Nome$p          " -NoNewline -ForegroundColor Green
        }
        Start-Sleep -Milliseconds 180
        $i++
    }
    $proc.WaitForExit()
    return $proc.ExitCode
}

"==================================================" | Out-File -FilePath $logPath -Encoding UTF8
"RELATORIO PLUMAISO - $(Get-Date -Format 'dd/MM/yyyy HH:mm:ss')" | Out-File -FilePath $logPath -Append -Encoding UTF8
"==================================================" | Out-File -FilePath $logPath -Append -Encoding UTF8
"##,
    );

    // Programas silenciosos selecionados
    let active_installers: Vec<&crate::models::InstallerOption> =
        cfg.installers.iter().filter(|i| i.enabled).collect();
    if !active_installers.is_empty() {
        ps.push_str("\n$programas = @(\n");
        for (idx, inst) in active_installers.iter().enumerate() {
            let comma = if idx + 1 < active_installers.len() { "," } else { "" };
            let fb = inst
                .fallback_args
                .map(|s| format!("; FallbackArgs = '{}'", s.replace('\'', "''")))
                .unwrap_or_default();
            let cp = inst
                .check_path
                .map(|s| format!("; CheckPath = '{}'", s.replace('\'', "''")))
                .unwrap_or_default();
            let kp = if inst.kill_procs.is_empty() {
                String::new()
            } else {
                let joined = inst
                    .kill_procs
                    .iter()
                    .map(|p| format!("'{}'", p))
                    .collect::<Vec<_>>()
                    .join(",");
                format!("; KillProcs = @({})", joined)
            };
            ps.push_str(&format!(
                "    @{{ Nome = \"{}\"; Arquivo = \"{}\"; Args = '{}' {}{}{} }}{}\n",
                inst.name,
                inst.filename,
                inst.args.replace('\'', "''"),
                fb,
                cp,
                kp,
                comma
            ));
        }
        ps.push_str(
            r#")

if (-not $isSystem) {
    Write-Host ""
    Write-Host "  ================================================================" -ForegroundColor Cyan
    Write-Host "        Aguarde enquanto os programas sao instalados." -ForegroundColor Yellow
    Write-Host "                 Nao desligue o computador." -ForegroundColor White
    Write-Host "  ================================================================" -ForegroundColor Cyan
    Write-Host ""
}

$total = $programas.Count
$atual = 0
foreach ($prog in $programas) {
    $atual++
    $caminho = Join-Path $scriptDir $prog.Arquivo
    $porcentagem = [math]::Round(($atual / $total) * 100)
    if (-not (Test-Path -LiteralPath $caminho)) {
        Write-Log "ERRO: $($prog.Nome) ($($prog.Arquivo)) nao encontrado."
        continue
    }
    Unblock-File -Path $caminho -ErrorAction SilentlyContinue
    if ($prog.KillProcs) {
        Stop-Process -Name $prog.KillProcs -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 300
    }
    $codigo = Invoke-Installer -Nome $prog.Nome -Caminho $caminho -Argumentos $prog.Args -Porcentagem $porcentagem
    Write-Log "$($prog.Nome) finalizado. Codigo: $codigo"

    if ($prog.CheckPath) {
        $instaladoEm = Wait-ForAppInstalled -RelativePath $prog.CheckPath -MaxSeconds 20
        if (-not $instaladoEm -and $prog.FallbackArgs) {
            if ($prog.KillProcs) {
                Stop-Process -Name $prog.KillProcs -Force -ErrorAction SilentlyContinue
                Start-Sleep -Milliseconds 300
            }
            $codigoFallback = Invoke-Installer -Nome $prog.Nome -Caminho $caminho -Argumentos $prog.FallbackArgs -Porcentagem $porcentagem
            Write-Log "$($prog.Nome) fallback finalizado. Codigo: $codigoFallback"
            $instaladoEm = Wait-ForAppInstalled -RelativePath $prog.CheckPath -MaxSeconds 20
        }
        if ($instaladoEm) { Write-Log "OK: $($prog.Nome) verificado em $instaladoEm" }
    }
}
if (-not $isSystem) {
    Write-Host "`r  [####################] 100% | Programas concluidos!                     " -ForegroundColor Cyan
    Write-Host ""
}
"#,
        );
    }

    if cfg.is_opt_enabled("app_onedrive") {
        ps.push_str(
            r#"
# Remover e bloquear OneDrive
Stop-Process -Name "OneDrive" -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 1
foreach ($od in @("$env:SystemRoot\System32\OneDriveSetup.exe", "$env:SystemRoot\SysWOW64\OneDriveSetup.exe")) {
    if (Test-Path -LiteralPath $od) {
        Start-Process -FilePath $od -ArgumentList "/uninstall" -WindowStyle Hidden -Wait -ErrorAction SilentlyContinue
    }
}
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Windows\OneDrive" "DisableFileSyncNGSC" 1
@("$env:SystemDrive\OneDriveTemp", "$env:LOCALAPPDATA\Microsoft\OneDrive", "$env:ProgramData\Microsoft OneDrive", "$env:SystemDrive\Users\Default\AppData\Local\Microsoft\OneDrive") | ForEach-Object {
    if (Test-Path -LiteralPath $_) { Remove-Item -Path $_ -Recurse -Force -ErrorAction SilentlyContinue }
}
Write-Log "OneDrive removido e bloqueado."
"#,
        );
    }

    if cfg.is_opt_enabled("feat_disable_ie") {
        ps.push_str(
            r#"
Start-Process -FilePath "dism.exe" -ArgumentList "/online /norestart /disable-feature /featurename:Internet-Explorer-Optional-amd64" -WindowStyle Hidden -Wait -ErrorAction SilentlyContinue
Write-Log "Internet Explorer opcional desativado."
"#,
        );
    }

    if cfg.is_opt_enabled("app_zunemusic") || cfg.is_opt_enabled("app_bloat_suite") || cfg.is_opt_enabled("app_backup_intro") {
        ps.push_str("\n# Aplicativos e politicas de componentes protegidos\n");
        let mut appx_list: Vec<&str> = Vec::new();
        if cfg.is_opt_enabled("app_zunemusic") {
            appx_list.push("Microsoft.ZuneMusic");
        }
        if cfg.is_opt_enabled("app_bloat_suite") {
            appx_list.extend_from_slice(&[
                "Clipchamp.Clipchamp",
                "Microsoft.BingNews",
                "Microsoft.BingWeather",
                "Microsoft.MicrosoftSolitaireCollection",
                "MSTeams",
                "Microsoft.Copilot",
                "Microsoft.Todos",
                "Microsoft.WindowsFeedbackHub",
                "Microsoft.GetHelp",
                "Microsoft.MicrosoftStickyNotes",
                "Microsoft.PowerAutomateDesktop",
                "Microsoft.Windows.DevHome",
                "Microsoft.OutlookForWindows",
                "Microsoft.MicrosoftOfficeHub",
                "MicrosoftCorporationII.QuickAssist",
                "MicrosoftCorporationII.MicrosoftFamily",
                "Microsoft.WindowsSoundRecorder",
                "Microsoft.WindowsAlarms",
                "Microsoft.BingSearch",
                "MicrosoftWindows.CrossDevice",
                "Microsoft.Edge.GameAssist",
                "Microsoft.Windows.Photos",
            ]);
        }
        if !appx_list.is_empty() {
            let formatted = appx_list
                .iter()
                .map(|a| format!("\"{}\"", a))
                .collect::<Vec<_>>()
                .join(", ");
            ps.push_str(&format!(
                r#"foreach ($appName in @({})) {{
    Get-AppxPackage -AllUsers -Name "*$appName*" -ErrorAction SilentlyContinue | Remove-AppxPackage -AllUsers -ErrorAction SilentlyContinue
    Get-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue | Where-Object {{ $_.DisplayName -like "*$appName*" }} | Remove-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue | Out-Null
}}
"#,
                formatted
            ));
        }
        if cfg.is_opt_enabled("app_backup_intro") {
            ps.push_str(
                r#"Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Windows\CloudContent" "DisableWindowsConsumerFeatures" 1
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsBackup" "DisableWindowsBackup" 1
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsBackup" "DisableMonitoring" 1
"#,
            );
        }
        ps.push_str("Write-Log \"Apps e politicas processados.\"\n");
    }

    if cfg.is_opt_enabled("feat_netfx3") {
        ps.push_str(
            r#"
$sxsDir = Join-Path $scriptDir "sxs"
if (Test-Path -LiteralPath $sxsDir) {
    $dismNetFx = Start-Process -FilePath "dism.exe" -ArgumentList "/online /enable-feature /featurename:NetFx3 /All /Source:`"$sxsDir`" /LimitAccess /NoRestart" -WindowStyle Hidden -Wait -PassThru -ErrorAction SilentlyContinue
    Write-Log ".NET Framework 3.5 offline finalizado. Codigo: $($dismNetFx.ExitCode)"
} else {
    $dismNetFx = Start-Process -FilePath "dism.exe" -ArgumentList "/online /enable-feature /featurename:NetFx3 /All /NoRestart" -WindowStyle Hidden -Wait -PassThru -ErrorAction SilentlyContinue
    Write-Log ".NET Framework 3.5 online finalizado. Codigo: $($dismNetFx.ExitCode)"
}
"#,
        );
    }

    if cfg.is_opt_enabled("feat_smb1") {
        ps.push_str(
            r#"
$dismSmb = Start-Process -FilePath "dism.exe" -ArgumentList "/online /enable-feature /featurename:SMB1Protocol /All /NoRestart" -WindowStyle Hidden -Wait -PassThru -ErrorAction SilentlyContinue
Write-Log "SMB 1.0/CIFS finalizado. Codigo: $($dismSmb.ExitCode)"
"#,
        );
    }

    if cfg.is_opt_enabled("twk_sharing_advanced") {
        ps.push_str(
            r#"
@("fdPHost", "FDResPub", "SSDPSRV", "upnphost") | ForEach-Object {
    Set-Service -Name $_ -StartupType Automatic -ErrorAction SilentlyContinue
    Start-Service -Name $_ -ErrorAction SilentlyContinue
}
netsh advfirewall firewall set rule group="Network Discovery" new enable=Yes 2>$null | Out-Null
netsh advfirewall firewall set rule group="Descoberta de Rede" new enable=Yes 2>$null | Out-Null
netsh advfirewall firewall set rule group="File and Printer Sharing" new enable=Yes 2>$null | Out-Null
netsh advfirewall firewall set rule group="Compartilhamento de Arquivo e Impressora" new enable=Yes 2>$null | Out-Null
$prevProgress = $ProgressPreference
$ProgressPreference = 'SilentlyContinue'
Enable-NetFirewallRule -Name "NETDIS-*","FPS-*" -ErrorAction SilentlyContinue
$ProgressPreference = $prevProgress
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Services\FDResPub" "Start" 2
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System" "EnablePublicFolderSharing" 0
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Lsa\MSV1_0" "NtlmMinClientSec" 536870912
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Lsa\MSV1_0" "NtlmMinServerSec" 536870912
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Lsa" "everyoneincludesanonymous" 1
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Lsa" "LimitBlankPasswordUse" 0
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters" "RestrictNullSessAccess" 0
Write-Log "Configuracoes de compartilhamento avancadas aplicadas."
"#,
        );
    }

    if cfg.is_opt_enabled("oem_glary_us") {
        ps.push_str(
            r#"
$regFile = Join-Path $scriptDir "GlarySoft.reg"
if (-not (Test-Path -LiteralPath $regFile)) { $regFile = Join-Path (Join-Path $scriptDir "US") "GlarySoft.reg" }
if (Test-Path -LiteralPath $regFile) {
    Start-Process -FilePath "reg.exe" -ArgumentList "import `"$regFile`"" -WindowStyle Hidden -Wait
    Write-Log "GlarySoft.reg importado."
}
$usSource = Join-Path $scriptDir "US"
$usDest = "C:\ProgramData\US"
if (Test-Path -LiteralPath $usSource) {
    if (-not (Test-Path -LiteralPath $usDest)) { New-Item -Path $usDest -ItemType Directory -Force | Out-Null }
    Copy-Item -Path "$usSource\*" -Destination $usDest -Recurse -Force -ErrorAction SilentlyContinue
    Get-ChildItem -Path $usDest -Recurse -File -ErrorAction SilentlyContinue | Unblock-File -ErrorAction SilentlyContinue
    $wsShell = New-Object -ComObject WScript.Shell
    $diskExe = Join-Path $usDest "Ess\LMP\DiskCleaner.exe"
    if (-not (Test-Path -LiteralPath $diskExe)) { $diskExe = Get-ChildItem -Path $usDest -Filter "DiskCleaner.exe" -Recurse -File -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName }
    $oneClickExe = Join-Path $usDest "Ess\LMP\OneClickMaintenance.exe"
    if (-not (Test-Path -LiteralPath $oneClickExe)) { $oneClickExe = Get-ChildItem -Path $usDest -Filter "*OneClick*.exe" -Recurse -File -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName }
    foreach ($at in @(@{Nome="Disk Cleaner";Exe=$diskExe}, @{Nome="OneClick";Exe=$oneClickExe})) {
        if ($at.Exe -and (Test-Path -LiteralPath $at.Exe)) {
            $sc = $wsShell.CreateShortcut("C:\Users\Public\Desktop\$($at.Nome).lnk")
            $sc.TargetPath = $at.Exe
            $sc.WorkingDirectory = Split-Path -Parent $at.Exe
            $sc.IconLocation = "$($at.Exe),0"
            $sc.Save()
        }
    }
    Write-Log "Pasta US copiada e atalhos criados."
}
"#,
        );
    }

    if cfg.is_opt_enabled("twk_classic_context_photoviewer") {
        ps.push_str(
            r#"
$photoViewerReg = @'
Windows Registry Editor Version 5.00

[HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations]
".tif"="PhotoViewer.FileAssoc.Tiff"
".tiff"="PhotoViewer.FileAssoc.Tiff"
".bmp"="PhotoViewer.FileAssoc.Tiff"
".gif"="PhotoViewer.FileAssoc.Tiff"
".jpeg"="PhotoViewer.FileAssoc.Tiff"
".jpg"="PhotoViewer.FileAssoc.Tiff"
".png"="PhotoViewer.FileAssoc.Tiff"
".jpe"="PhotoViewer.FileAssoc.Tiff"
".jxr"="PhotoViewer.FileAssoc.Tiff"
".jfif"="PhotoViewer.FileAssoc.Tiff"
".dib"="PhotoViewer.FileAssoc.Tiff"
'@
$cmdContextReg = @'
Windows Registry Editor Version 5.00

[HKEY_CLASSES_ROOT\Directory\shell\cmdprompt]
@="@shell32.dll,-8506"
"Extended"=""
"NoWorkingDirectory"=""
[HKEY_CLASSES_ROOT\Directory\shell\cmdprompt\command]
@="cmd.exe /s /k pushd \"%V\""
[HKEY_CLASSES_ROOT\Directory\Background\shell\cmdprompt]
@="@shell32.dll,-8506"
"Extended"=""
"NoWorkingDirectory"=""
[HKEY_CLASSES_ROOT\Directory\Background\shell\cmdprompt\command]
@="cmd.exe /s /k pushd \"%V\""
[HKEY_CLASSES_ROOT\Drive\shell\cmdprompt]
@="@shell32.dll,-8506"
"Extended"=""
"NoWorkingDirectory"=""
[HKEY_CLASSES_ROOT\Drive\shell\cmdprompt\command]
@="cmd.exe /s /k pushd \"%V\""
'@
$tempPhotoReg = "C:\Windows\Temp\PhotoViewer.reg"
$tempCmdReg = "C:\Windows\Temp\CmdContext.reg"
$photoViewerReg | Out-File -FilePath $tempPhotoReg -Encoding Unicode -Force
Start-Process -FilePath "reg.exe" -ArgumentList "import `"$tempPhotoReg`"" -WindowStyle Hidden -Wait
Remove-Item -Path $tempPhotoReg -Force -ErrorAction SilentlyContinue
$cmdContextReg | Out-File -FilePath $tempCmdReg -Encoding Unicode -Force
Start-Process -FilePath "reg.exe" -ArgumentList "import `"$tempCmdReg`"" -WindowStyle Hidden -Wait
Remove-Item -Path $tempCmdReg -Force -ErrorAction SilentlyContinue
"#,
        );
    }

    if cfg.is_opt_enabled("twk_power_booster") {
        ps.push_str(
            r#"
$guid = $null
$dup = powercfg -duplicatescheme e9a42b02-d5df-448d-aa00-03f14749eb61
if ($dup -match '([a-f0-9-]{36})') {
    $guid = $Matches[1]
    powercfg /changename $guid "Booster Desempenho" "Plano otimizado para desempenho maximo"
    powercfg -setactive $guid
    powercfg /change monitor-timeout-ac 0
    powercfg /change monitor-timeout-dc 0
    powercfg /change standby-timeout-ac 0
    powercfg /change standby-timeout-dc 0
    powercfg /change disk-timeout-ac 0
    powercfg /change disk-timeout-dc 0
}
powercfg /h on 2>$null | Out-Null
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power" "HiberbootEnabled" 0
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Power" "HibernateEnabled" 1
if ($guid) {
    powercfg /SETACVALUEINDEX $guid 4f971e89-eebd-4455-a8de-9e59040e7347 7648efa3-dd9c-4e3e-b566-50f929386280 3 2>$null
    powercfg /SETDCVALUEINDEX $guid 4f971e89-eebd-4455-a8de-9e59040e7347 7648efa3-dd9c-4e3e-b566-50f929386280 3 2>$null
    powercfg /SETACVALUEINDEX $guid 4f971e89-eebd-4455-a8de-9e59040e7347 96996bc0-ad50-47ec-923b-6f41874dd9eb 0 2>$null
    powercfg /SETDCVALUEINDEX $guid 4f971e89-eebd-4455-a8de-9e59040e7347 96996bc0-ad50-47ec-923b-6f41874dd9eb 0 2>$null
    powercfg /SETACVALUEINDEX $guid 4f971e89-eebd-4455-a8de-9e59040e7347 5ca83367-6e45-459f-a27b-476b1d01c936 0 2>$null
    powercfg /SETDCVALUEINDEX $guid 4f971e89-eebd-4455-a8de-9e59040e7347 5ca83367-6e45-459f-a27b-476b1d01c936 0 2>$null
    powercfg /SETACVALUEINDEX $guid SUB_PROCESSOR PROCTHROTTLEMIN 100 2>$null
    powercfg /SETACVALUEINDEX $guid SUB_PROCESSOR PROCTHROTTLEMAX 100 2>$null
    powercfg /SETACTIVE $guid 2>$null
}
Write-Log "Plano de energia Booster Desempenho aplicado."
"#,
        );
    }

    if cfg.is_opt_enabled("twk_uac_never") {
        ps.push_str(
            r#"
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System" "ConsentPromptBehaviorAdmin" 0
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System" "PromptOnSecureDesktop" 0
"#,
        );
    }

    // Preferencias por usuario (Apply-UserSettings para HKCU e DefaultUser)
    ps.push_str("\nfunction Apply-UserSettings {\n    param([string]$Root)\n");
    if cfg.is_opt_enabled("twk_dark_theme_wallpaper") {
        ps.push_str(
            r#"    Set-RegValue "$Root\Control Panel\Desktop" "Wallpaper" "C:\Windows\Web\Wallpaper\Windows\img19.jpg" String
    Set-RegValue "$Root\Control Panel\Desktop" "WallpaperStyle" "10" String
    Set-RegValue "$Root\Control Panel\Desktop" "TileWallpaper" "0" String
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" "AppsUseLightTheme" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" "SystemUsesLightTheme" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" "EnableTransparency" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" "ColorPrevalence" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\DWM" "ColorizationColor" 0xc44c4a48
    Set-RegValue "$Root\Software\Microsoft\Windows\DWM" "AccentColor" 0xff484a4c
    Set-RegValue "$Root\Software\Microsoft\Windows\DWM" "ColorPrevalence" 0
"#,
        );
    }
    if cfg.is_opt_enabled("twk_desktop_explorer_tray") {
        ps.push_str(
            r#"    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\ControlPanel" "AllItemsIconView" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\ControlPanel" "StartupPage" 1
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" "Hidden" 1
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" "HideFileExt" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" "ShowSyncProviderNotifications" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" "LaunchTo" 1
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" "ShowTaskViewButton" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer" "EnableAutoTray" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\Shell\Bags\1\Desktop" "FFlags" 1075839525 DWord
    $downloadsTopView = "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\FolderTypes\{885a186e-a440-4ada-812b-db871b942259}\TopViews\{00000000-0000-0000-0000-000000000000}"
    Set-RegValue $downloadsTopView "LogicalViewMode" 3 DWord
    Set-RegValue $downloadsTopView "IconSize" 96 DWord
    Set-RegValue $downloadsTopView "GroupView" 0 DWord
    Set-RegValue $downloadsTopView "GroupBy" "" String
    Set-RegValue $downloadsTopView "SortByList" "prop:System.ItemNameDisplay" String
    $desktopIcons = @{
        "{20D04FE0-3AEA-1069-A2D8-08002B30309D}" = 0
        "{59031a47-3f72-44a7-89c5-5595fe6b30ee}" = 0
        "{645FF040-5081-101B-9F08-00AA002F954E}" = 0
        "{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}" = 0
        "{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}" = 1
    }
    foreach ($path in @("$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel", "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\ClassicStartMenu")) {
        foreach ($guidKey in $desktopIcons.Keys) { Set-RegValue $path $guidKey $desktopIcons[$guidKey] }
    }
"#,
        );
    }
    if cfg.is_opt_enabled("twk_classic_context_photoviewer") {
        ps.push_str(
            r#"    Set-RegValue "$Root\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32" "(Default)" "" String
"#,
        );
    }
    if cfg.is_opt_enabled("twk_visual_effects_boost") {
        ps.push_str(
            r#"    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects" "VisualFXSetting" 3
    Set-RegValue "$Root\Control Panel\Desktop" "UserPreferencesMask" ([byte[]](0x90,0x12,0x03,0x80,0x10,0x00,0x00,0x00)) Binary
    Set-RegValue "$Root\Control Panel\Desktop" "DragFullWindows" "0" String
    Set-RegValue "$Root\Control Panel\Desktop" "FontSmoothing" "2" String
    Set-RegValue "$Root\Control Panel\Desktop" "MenuShowDelay" "0" String
    Set-RegValue "$Root\Control Panel\Desktop\WindowMetrics" "MinAnimate" "0" String
    Set-RegValue "$Root\System\GameConfigStore" "GameDVR_Enabled" 0
    Set-RegValue "$Root\System\GameConfigStore" "GameDVR_FSEBehaviorMode" 2
    Set-RegValue "$Root\Software\GameBar" "AutoGameModeEnabled" 1
    Set-RegValue "$Root\Software\GameBar" "ShowStartupPanel" 0
    Set-RegValue "$Root\Control Panel\Mouse" "MouseSpeed" "0" String
    Set-RegValue "$Root\Control Panel\Mouse" "MouseThreshold1" "0" String
    Set-RegValue "$Root\Control Panel\Mouse" "MouseThreshold2" "0" String
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications" "GlobalUserDisabled" 1
    Set-RegValue "$Root\Software\Policies\Microsoft\Windows\Explorer" "DisableSearchBoxSuggestions" 1
"#,
        );
    }
    if cfg.is_opt_enabled("app_backup_intro") {
        ps.push_str(
            r#"    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement" "ScoobeSystemSettingEnabled" 0
"#,
        );
    }
    if cfg.is_opt_enabled("app_onedrive") {
        ps.push_str(
            r#"    Remove-ItemProperty -Path "$Root\Software\Microsoft\Windows\CurrentVersion\Run" -Name "OneDriveSetup" -ErrorAction SilentlyContinue
"#,
        );
    }
    ps.push_str("}\nApply-UserSettings \"HKCU:\"\n");
    ps.push_str(
        r#"reg load "HKU\DefaultUser" "C:\Users\Default\NTUSER.DAT" > $null 2>&1
if ($LASTEXITCODE -eq 0) {
    Apply-UserSettings "Registry::HKU\DefaultUser"
    if ($regFile -and (Test-Path -LiteralPath $regFile)) {
        $regContent = Get-Content -Path $regFile -Raw
        if ($regContent) {
            $tempReg = "C:\Windows\Temp\GlarySoft_Default.reg"
            ($regContent -replace "HKEY_CURRENT_USER", "HKEY_USERS\DefaultUser") | Set-Content -Path $tempReg -Encoding Unicode
            Start-Process -FilePath "reg.exe" -ArgumentList "import `"$tempReg`"" -WindowStyle Hidden -Wait
            Remove-Item -Path $tempReg -Force -ErrorAction SilentlyContinue
        }
    }
    [gc]::Collect()
    [gc]::WaitForPendingFinalizers()
    Start-Sleep -Milliseconds 500
    reg unload "HKU\DefaultUser" > $null 2>&1
}
"#,
    );

    if cfg.is_opt_enabled("twk_visual_effects_boost") {
        ps.push_str(
            r#"
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile" "SystemResponsiveness" 0
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management\PrefetchParameters" "EnablePrefetcher" 0
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management\PrefetchParameters" "EnableSuperfetch" 0
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\WaitToKillServiceTimeout" "WaitToKillServiceTimeout" "2000" String
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Services\LanmanWorkstation\Parameters" "DisableBandwidthThrottling" 1
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Windows\GameDVR" "AllowGameDVR" 0
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games" "GPU Priority" 8
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games" "Priority" 6
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games" "Scheduling Category" "High" String
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem" "LongPathsEnabled" 1
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU" "NoAutoRebootWithLoggedOnUsers" 1
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config" "DODownloadMode" 0
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Edge" "StartupBoostEnabled" 0
Set-RegValue "HKLM:\SOFTWARE\Policies\Google\Chrome" "BackgroundModeEnabled" 0
fsutil behavior set disablelastaccess 1 2>$null | Out-Null
fsutil behavior set disable8dot3 1 2>$null | Out-Null
"#,
        );
    }

    // Servicos selecionados para desativar
    let mut svcs: Vec<&str> = Vec::new();
    if cfg.is_opt_enabled("svc_sysmain") {
        svcs.push("SysMain");
    }
    if cfg.is_opt_enabled("svc_diagtrack") {
        svcs.extend_from_slice(&["DiagTrack", "dmwappushservice"]);
        ps.push_str(
            r#"
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection" "AllowTelemetry" 0
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection" "DisableEnterpriseTelemetry" 1
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection" "DisableOneSettingsDownloads" 1
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection" "AllowTelemetry" 0
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection" "MaxTelemetryAllowed" 0
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows\AdvertisingInfo" "DisabledByGroupPolicy" 1
"#,
        );
    }
    if cfg.is_opt_enabled("svc_wersvc") {
        svcs.push("WerSvc");
        ps.push_str("Set-RegValue \"HKLM:\\SOFTWARE\\Microsoft\\Windows\\Windows Error Reporting\" \"Disabled\" 1\n");
    }
    if cfg.is_opt_enabled("svc_fax") {
        svcs.push("Fax");
    }
    if cfg.is_opt_enabled("svc_remoteregistry") {
        svcs.push("RemoteRegistry");
    }
    if cfg.is_opt_enabled("svc_wisvc") {
        svcs.push("wisvc");
    }
    if cfg.is_opt_enabled("svc_retaildemo") {
        svcs.push("RetailDemo");
    }
    if cfg.is_opt_enabled("svc_trkwks") {
        svcs.push("TrkWks");
    }
    if cfg.is_opt_enabled("svc_dps") {
        svcs.extend_from_slice(&["DPS", "WdiServiceHost", "WdiSystemHost"]);
    }
    if cfg.is_opt_enabled("svc_phonesvc") {
        svcs.push("PhoneSvc");
    }

    if !svcs.is_empty() {
        let joined = svcs
            .iter()
            .map(|s| format!("\"{}\"", s))
            .collect::<Vec<_>>()
            .join(", ");
        ps.push_str(&format!(
            r#"@({}) | ForEach-Object {{
    Set-Service -Name $_ -StartupType Disabled -ErrorAction SilentlyContinue
    Stop-Service -Name $_ -Force -ErrorAction SilentlyContinue
}}
Write-Log "Servicos selecionados desativados."
"#,
            joined
        ));
    }

    if cfg.is_opt_enabled("twk_bitlocker_off") {
        ps.push_str(
            r#"
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\BitLocker" "PreventDeviceEncryption" 1
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\BitLocker" "PreventDeviceEncryption" 1
Get-Volume -ErrorAction SilentlyContinue | Where-Object { $_.DriveLetter -and $_.DriveType -eq "Fixed" } | ForEach-Object {
    $drive = "$($_.DriveLetter):"
    Disable-BitLocker -MountPoint $drive -ErrorAction SilentlyContinue | Out-Null
    manage-bde -off $drive 2>$null | Out-Null
}
Write-Log "BitLocker desativado e bloqueado."
"#,
        );
    }

    if cfg.is_opt_enabled("oem_clean_mdm_downloads") {
        ps.push_str(
            r#"
$downloadsDir = Join-Path $env:USERPROFILE "Downloads"
if (Test-Path -LiteralPath $downloadsDir) {
    @("Compressed", "Documents", "Music", "Programs", "Torrents", "Video", "Pictures", "General") | ForEach-Object {
        $mdmFolder = Join-Path $downloadsDir $_
        if (Test-Path -LiteralPath $mdmFolder) { Remove-Item -LiteralPath $mdmFolder -Recurse -Force -ErrorAction SilentlyContinue }
    }
}
"#,
        );
    }

    if cfg.is_opt_enabled("oem_clean_scripts_reboot") {
        ps.push_str(
            r#"
if ($scriptDir -ieq "C:\Windows\Setup\Scripts") {
    Set-Location -LiteralPath "C:\" -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath "C:\Windows\Setup\Scripts" -Recurse -Force -ErrorAction SilentlyContinue
}
"#,
        );
    }

    ps.push_str(
        r#"
Write-Log "CONCLUIDO COM SUCESSO."
if ($isSystem) { exit 0 }

Write-Host ""
Write-Host "  ================================================================" -ForegroundColor Green
Write-Host "        TUDO INSTALADO E AREA DE TRABALHO OTIMIZADA!" -ForegroundColor Green
Write-Host "  ================================================================" -ForegroundColor Green
Write-Host ""
"#,
    );

    if cfg.is_opt_enabled("oem_clean_scripts_reboot") {
        ps.push_str(
            r#"
for ($s = 5; $s -ge 1; $s--) {
    Write-Host "`r  Reiniciando o computador em $s segundos...   " -NoNewline -ForegroundColor Yellow
    Start-Sleep -Seconds 1
}
Restart-Computer -Force
"#,
        );
    }

    ps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autounattend_contains_local_account_and_wmic_config() {
        let cfg = BuildConfig::default();
        let xml = generate_autounattend_xml(&cfg);
        assert!(xml.contains("http://schemas.microsoft.com/WMIConfig/2002/State"));
        assert!(xml.contains("<Name>Usuario</Name>"));
        assert!(xml.contains("<Value></Value>"));
        assert!(xml.contains("<HideOnlineAccountScreens>true</HideOnlineAccountScreens>"));
        assert!(xml.contains(r#"C:\Windows\Setup\Scripts\Instalar.ps1"#));
    }

    #[test]
    fn instalar_ps1_respects_toggles_and_vanguard_safety() {
        let mut cfg = BuildConfig::default();
        if let Some(svc) = cfg.services_disable.iter_mut().find(|s| s.id == "svc_fax") {
            svc.enabled = false;
        }
        let ps = generate_instalar_ps1(&cfg);
        assert!(ps.contains("ENABLE_QUICK_EDIT_MODE"));
        assert!(ps.contains("StartAllBack_3.9.30_setup.exe"));
        assert!(!ps.contains("\"Fax\""));
        assert!(!ps.to_lowercase().contains("patch"));
    }
}
