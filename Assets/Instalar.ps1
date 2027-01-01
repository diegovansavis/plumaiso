# DETECTA CONTEXTO SYSTEM (SetupComplete.cmd) E AUTO-ELEVACAO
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
# ==========================================================
# BLOQUEIA OS BOTOES FECHAR (X), MINIMIZAR (_), MAXIMIZAR ([]) E CTRL+C
# (somente em execucao manual/interativa; no SetupComplete.cmd nao ha janela)
# ==========================================================
if (-not $isSystem) {
    [Console]::TreatControlCAsInput = $true
    try {
        $winApi = Add-Type -MemberDefinition @'
            [DllImport("kernel32.dll")]
            public static extern IntPtr GetConsoleWindow();
            [DllImport("user32.dll")]
            public static extern IntPtr GetSystemMenu(IntPtr hWnd, bool bRevert);
            [DllImport("user32.dll")]
            public static extern bool DeleteMenu(IntPtr hMenu, uint uPosition, uint uFlags);
            [DllImport("user32.dll")]
            public static extern int GetWindowLong(IntPtr hWnd, int nIndex);
            [DllImport("user32.dll")]
            public static extern int SetWindowLong(IntPtr hWnd, int nIndex, int dwNewLong);
'@ -Name "Win32WindowLock" -Namespace "Win32" -PassThru -ErrorAction Stop
        $hwnd = $winApi::GetConsoleWindow()
        if ($hwnd -ne [IntPtr]::Zero) {
            $menu = $winApi::GetSystemMenu($hwnd, $false)
            [void]$winApi::DeleteMenu($menu, 0xF060, 0x0000) # SC_CLOSE
            [void]$winApi::DeleteMenu($menu, 0xF020, 0x0000) # SC_MINIMIZE
            [void]$winApi::DeleteMenu($menu, 0xF030, 0x0000) # SC_MAXIMIZE
            $GWL_STYLE = -16
            $WS_MINIMIZEBOX = 0x00020000
            $WS_MAXIMIZEBOX = 0x00010000
            $style = $winApi::GetWindowLong($hwnd, $GWL_STYLE)
            $newStyle = $style -band (-bnot $WS_MINIMIZEBOX) -band (-bnot $WS_MAXIMIZEBOX)
            [void]$winApi::SetWindowLong($hwnd, $GWL_STYLE, $newStyle)
        }
    } catch {}
    # Configuracoes da janela
    $Host.UI.RawUI.WindowTitle = "Instalacao Automatica - Windows 11"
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
        if (Test-Path -LiteralPath $candidate) {
            return $candidate
        }
    }
    return $null
}
function Wait-ForAppInstalled {
    param(
        [string]$RelativePath,
        [int]$MaxSeconds = 20
    )
    for ($t = 0; $t -lt $MaxSeconds; $t++) {
        $found = Test-AppInstalled -RelativePath $RelativePath
        if ($found) { return $found }
        Start-Sleep -Seconds 1
    }
    return $null
}
function Invoke-Installer {
    param(
        [string]$Nome,
        [string]$Caminho,
        [string]$Argumentos,
        [int]$Porcentagem,
        [int]$TimeoutSegundos = 900
    )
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
        Write-Log "ERRO ao iniciar $Nome (Args='$Argumentos'): $($_.Exception.Message)"
        if (-not $isSystem) {
            Write-Host "  [!] $Nome - Erro ao iniciar!" -ForegroundColor Red
        }
        return -1
    }
    if (-not $proc) {
        Write-Log "ERRO: $Nome nao retornou processo valido."
        return -1
    }
    $inicio = Get-Date
    $i = 0
    while (-not $proc.HasExited) {
        if (((Get-Date) - $inicio).TotalSeconds -ge $TimeoutSegundos) {
            Write-Log "ERRO: $Nome excedeu timeout de $TimeoutSegundos segundos."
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
function Apply-UserSettings {
    param([string]$Root)
    # Painel de Controle em Icones grandes
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\ControlPanel" "AllItemsIconView" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\ControlPanel" "StartupPage" 1
    # Opcoes do Explorador de Arquivos
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" "Hidden" 1
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" "HideFileExt" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" "ShowSyncProviderNotifications" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" "IconsOnly" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" "ListviewAlphaSelect" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" "ListviewShadow" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" "TaskbarAnimations" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" "LaunchTo" 1
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" "ShowTaskViewButton" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" "Start_TrackProgs" 0
    # Icones da Area de Trabalho
    $desktopIcons = @{
        "{20D04FE0-3AEA-1069-A2D8-08002B30309D}" = 0
        "{59031a47-3f72-44a7-89c5-5595fe6b30ee}" = 0
        "{645FF040-5081-101B-9F08-00AA002F954E}" = 0
        "{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}" = 0
        "{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}" = 1
    }
    $iconPaths = @(
        "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel",
        "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\ClassicStartMenu"
    )
    foreach ($path in $iconPaths) {
        foreach ($guidKey in $desktopIcons.Keys) {
            Set-RegValue $path $guidKey $desktopIcons[$guidKey]
        }
    }
    # Personalizacao > Cores (Modo escuro, sem transparencia, cinza escuro)
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" "AppsUseLightTheme" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" "SystemUsesLightTheme" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" "EnableTransparency" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" "ColorPrevalence" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\DWM" "ColorizationColor" 0xc44c4a48
    Set-RegValue "$Root\Software\Microsoft\Windows\DWM" "AccentColor" 0xff484a4c
    Set-RegValue "$Root\Software\Microsoft\Windows\DWM" "ColorPrevalence" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\DWM" "EnableAeroPeek" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\DWM" "AlwaysHibernateThumbnails" 0
    # Efeitos Visuais
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects" "VisualFXSetting" 3
    Set-RegValue "$Root\Control Panel\Desktop" "UserPreferencesMask" ([byte[]](0x90,0x12,0x03,0x80,0x10,0x00,0x00,0x00)) Binary
    Set-RegValue "$Root\Control Panel\Desktop" "DragFullWindows" "0" String
    Set-RegValue "$Root\Control Panel\Desktop" "FontSmoothing" "2" String
    Set-RegValue "$Root\Control Panel\Desktop" "MenuShowDelay" "0" String
    Set-RegValue "$Root\Control Panel\Desktop\WindowMetrics" "MinAnimate" "0" String
    # PC Booster (configuracoes por usuario)
    Set-RegValue "$Root\System\GameConfigStore" "GameDVR_Enabled" 0
    Set-RegValue "$Root\System\GameConfigStore" "GameDVR_FSEBehaviorMode" 2
    Set-RegValue "$Root\Software\GameBar" "AutoGameModeEnabled" 1
    Set-RegValue "$Root\Software\GameBar" "ShowStartupPanel" 0
    Set-RegValue "$Root\Control Panel\Mouse" "MouseSpeed" "0" String
    Set-RegValue "$Root\Control Panel\Mouse" "MouseThreshold1" "0" String
    Set-RegValue "$Root\Control Panel\Mouse" "MouseThreshold2" "0" String
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications" "GlobalUserDisabled" 1
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Search" "BackgroundAppGlobalToggle" 0
    Set-RegValue "$Root\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32" "(Default)" "" String
    Set-RegValue "$Root\Control Panel\Keyboard" "KeyboardDelay" "0" String
    Set-RegValue "$Root\Control Panel\Keyboard" "KeyboardSpeed" "31" String
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer" "DesktopProcess" 1
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\Explorer" "link" ([byte[]](0,0,0,0)) Binary
    Set-RegValue "$Root\Control Panel\Accessibility\StickyKeys" "Flags" "506" String
    Set-RegValue "$Root\Software\Microsoft\Windows\Feeds" "ShellFeedsTaskbarViewMode" 2
    Set-RegValue "$Root\Software\Policies\Microsoft\Windows\Explorer" "DisableSearchBoxSuggestions" 1
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager" "SubscribedContent-338388Enabled" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager" "SubscribedContent-338389Enabled" 0
    Set-RegValue "$Root\Software\Microsoft\Windows\InputPersonalization" "RestrictImplicitInkCollection" 1
    Set-RegValue "$Root\Software\Microsoft\Windows\InputPersonalization" "RestrictImplicitTextCollection" 1
    Set-RegValue "$Root\SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot" "TurnOffWindowsCopilot" 1
    # Remove entrada de inicializacao automatica do OneDrive para o usuario
    Remove-ItemProperty -Path "$Root\Software\Microsoft\Windows\CurrentVersion\Run" -Name "OneDriveSetup" -ErrorAction SilentlyContinue
}
# Lista de programas na ordem de instalacao (nomes exatos da pasta Scripts)
$programas = @(
    @{ Nome = "Visual C++ 2005 (x86)";    Arquivo = "vcredist2005_x86.exe";          Args = '/q /c:"msiexec /i vcredist.msi /qn /norestart"' },
    @{ Nome = "Visual C++ 2005 (x64)";    Arquivo = "vcredist2005_x64.exe";          Args = '/q /c:"msiexec /i vcredist.msi /qn /norestart"' },
    @{ Nome = "Visual C++ 2008 (x86)";    Arquivo = "vcredist2008_x86.exe";          Args = '/q /norestart' },
    @{ Nome = "Visual C++ 2008 (x64)";    Arquivo = "vcredist2008_x64.exe";          Args = '/q /norestart' },
    @{ Nome = "Visual C++ 2010 (x86)";    Arquivo = "vcredist2010_x86.exe";          Args = '/q /norestart' },
    @{ Nome = "Visual C++ 2010 (x64)";    Arquivo = "vcredist2010_x64.exe";          Args = '/q /norestart' },
    @{ Nome = "Visual C++ 2012 (x86)";    Arquivo = "vcredist2012_x86.exe";          Args = '/install /quiet /norestart' },
    @{ Nome = "Visual C++ 2012 (x64)";    Arquivo = "vcredist2012_x64.exe";          Args = '/install /quiet /norestart' },
    @{ Nome = "Visual C++ 2013 (x86)";    Arquivo = "vcredist2013_x86.exe";          Args = '/install /quiet /norestart' },
    @{ Nome = "Visual C++ 2013 (x64)";    Arquivo = "vcredist2013_x64.exe";          Args = '/install /quiet /norestart' },
    @{ Nome = "Visual C++ v14 (x86)";     Arquivo = "vcredist_v14.x86.exe";          Args = '/install /quiet /norestart' },
    @{ Nome = "Visual C++ v14 (x64)";     Arquivo = "vcredist_v14.x64.exe";          Args = '/install /quiet /norestart' },
    @{ Nome = "DirectX";                  Arquivo = "DXSETUP.exe";                   Args = '/silent' },
    @{ Nome = "7-Zip";                    Arquivo = "7z2606-x64.exe";                Args = '/S' },
    @{ Nome = "WinRAR";                   Arquivo = "winrar-x64-730br.exe";          Args = '/S' },
    @{ Nome = "Google Chrome";            Arquivo = "Chrome.exe";                    Args = '/silent /install'; FallbackArgs = '--silent --install --system-level'; CheckPath = 'Google\Chrome\Application\chrome.exe'; KillProcs = @('chrome', 'GoogleUpdate', 'updater') },
    @{ Nome = "Brave Browser";            Arquivo = "Brave.exe";                     Args = '/silent /install'; FallbackArgs = '--install --silent --system-level'; CheckPath = 'BraveSoftware\Brave-Browser\Application\brave.exe'; KillProcs = @('brave', 'BraveUpdate', 'BraveCrashHandler', 'BraveCrashHandler64') },
    @{ Nome = "Adobe Acrobat Reader";     Arquivo = "adobe_reader.exe";              Args = '/sAll /rs /rps /msi EULA_ACCEPT=YES' },
    @{ Nome = "Java";                     Arquivo = "java.exe";                      Args = '/s' },
    @{ Nome = "Mister Download Manager";  Arquivo = "mister_dm.exe";                 Args = '/VERYSILENT /NORESTART' },
    @{ Nome = "StartAllBack";             Arquivo = "StartAllBack_3.9.30_setup.exe"; Args = '/elevated /silent' }
)
# Cabecalho do log interno (apenas em C:\Windows\Temp)
"==================================================" | Out-File -FilePath $logPath -Encoding UTF8
"RELATORIO DE INSTALACAO - $(Get-Date -Format 'dd/MM/yyyy HH:mm:ss')" | Out-File -FilePath $logPath -Append -Encoding UTF8
"USUARIO: $($currentIdentity.Name) (isSystem=$isSystem)" | Out-File -FilePath $logPath -Append -Encoding UTF8
"DIRETORIO: $scriptDir" | Out-File -FilePath $logPath -Append -Encoding UTF8
"==================================================" | Out-File -FilePath $logPath -Append -Encoding UTF8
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
        if (-not $isSystem) {
            Write-Host "  [!] $($prog.Nome) - Arquivo nao encontrado!" -ForegroundColor Red
        }
        continue
    }
    Unblock-File -Path $caminho -ErrorAction SilentlyContinue
    if ($prog.KillProcs) {
        Stop-Process -Name $prog.KillProcs -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 300
    }
    $codigo = Invoke-Installer -Nome $prog.Nome -Caminho $caminho -Argumentos $prog.Args -Porcentagem $porcentagem
    Write-Log "$($prog.Nome) finalizado (Args='$($prog.Args)'). Codigo: $codigo"
    # Verificacao pos-instalacao e tentativa alternativa para Chrome e Brave
    if ($prog.CheckPath) {
        $instaladoEm = Wait-ForAppInstalled -RelativePath $prog.CheckPath -MaxSeconds 20
        if (-not $instaladoEm -and $prog.FallbackArgs) {
            Write-Log "AVISO: $($prog.Nome) nao detectado apos primeira tentativa. Tentando FallbackArgs='$($prog.FallbackArgs)'..."
            if ($prog.KillProcs) {
                Stop-Process -Name $prog.KillProcs -Force -ErrorAction SilentlyContinue
                Start-Sleep -Milliseconds 300
            }
            $codigoFallback = Invoke-Installer -Nome $prog.Nome -Caminho $caminho -Argumentos $prog.FallbackArgs -Porcentagem $porcentagem
            Write-Log "$($prog.Nome) fallback finalizado (Args='$($prog.FallbackArgs)'). Codigo: $codigoFallback"
            $instaladoEm = Wait-ForAppInstalled -RelativePath $prog.CheckPath -MaxSeconds 20
        }
        if ($instaladoEm) {
            Write-Log "OK: $($prog.Nome) verificado em $instaladoEm"
        } else {
            Write-Log "ERRO: $($prog.Nome) NAO encontrado em Program Files apos instalacao."
        }
    }
}
if (-not $isSystem) {
    Write-Host "`r  [####################] 100% | Todos os programas foram instalados!          " -ForegroundColor Cyan
    Write-Host ""
}
# ==========================================================
# SILENCIOSO: REMOVER ONEDRIVE E DESATIVAR INTERNET EXPLORER
# ==========================================================
Stop-Process -Name "OneDrive" -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 1
$oneDrivePaths = @(
    "$env:SystemRoot\System32\OneDriveSetup.exe",
    "$env:SystemRoot\SysWOW64\OneDriveSetup.exe"
)
foreach ($od in $oneDrivePaths) {
    if (Test-Path -LiteralPath $od) {
        Start-Process -FilePath $od -ArgumentList "/uninstall" -WindowStyle Hidden -Wait -ErrorAction SilentlyContinue
    }
}
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Windows\OneDrive" "DisableFileSyncNGSC" 1
@(
    "$env:SystemDrive\OneDriveTemp",
    "$env:LOCALAPPDATA\Microsoft\OneDrive",
    "$env:ProgramData\Microsoft OneDrive",
    "$env:SystemDrive\Users\Default\AppData\Local\Microsoft\OneDrive"
) | ForEach-Object {
    if (Test-Path -LiteralPath $_) {
        Remove-Item -Path $_ -Recurse -Force -ErrorAction SilentlyContinue
    }
}
Start-Process -FilePath "dism.exe" -ArgumentList "/online /norestart /disable-feature /featurename:Internet-Explorer-Optional-amd64" -WindowStyle Hidden -Wait -ErrorAction SilentlyContinue
Write-Log "OneDrive removido/bloqueado e Internet Explorer desativado."
# ==========================================================
# SILENCIOSO: IMPORTA GLARYSOFT.REG, COPIA PASTA US E CRIA ATALHOS
# ==========================================================
$regFile = Join-Path $scriptDir "GlarySoft.reg"
if (-not (Test-Path -LiteralPath $regFile)) {
    $regFile = Join-Path (Join-Path $scriptDir "US") "GlarySoft.reg"
}
if (Test-Path -LiteralPath $regFile) {
    Start-Process -FilePath "reg.exe" -ArgumentList "import `"$regFile`"" -WindowStyle Hidden -Wait
    Write-Log "GlarySoft.reg importado no usuario atual."
} else {
    Write-Log "AVISO: GlarySoft.reg nao encontrado em $scriptDir nem em $scriptDir\US."
}
# ==========================================================
# SILENCIOSO: REGS ADICIONAIS (PHOTO VIEWER E CMD NO MENU)
# ==========================================================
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
# Obs.: "Extended"="" faz a opcao CMD aparecer ao segurar Shift + botao direito.
# Se quiser sempre visivel sem Shift, basta apagar as linhas "Extended"="".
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
$tempCmdReg   = "C:\Windows\Temp\CmdContext.reg"
$photoViewerReg | Out-File -FilePath $tempPhotoReg -Encoding Unicode -Force
Start-Process -FilePath "reg.exe" -ArgumentList "import `"$tempPhotoReg`"" -WindowStyle Hidden -Wait
Remove-Item -Path $tempPhotoReg -Force -ErrorAction SilentlyContinue
$cmdContextReg | Out-File -FilePath $tempCmdReg -Encoding Unicode -Force
Start-Process -FilePath "reg.exe" -ArgumentList "import `"$tempCmdReg`"" -WindowStyle Hidden -Wait
Remove-Item -Path $tempCmdReg -Force -ErrorAction SilentlyContinue
Write-Log "Regs do Windows Photo Viewer e CMD no menu de contexto importados em silencio."
$usSource = Join-Path $scriptDir "US"
$usDest = "C:\ProgramData\US"
if (Test-Path -LiteralPath $usSource) {
    if (-not (Test-Path -LiteralPath $usDest)) {
        New-Item -Path $usDest -ItemType Directory -Force | Out-Null
    }
    Copy-Item -Path "$usSource\*" -Destination $usDest -Recurse -Force -ErrorAction SilentlyContinue
    Get-ChildItem -Path $usDest -Recurse -File -ErrorAction SilentlyContinue | Unblock-File -ErrorAction SilentlyContinue
    Write-Log "Pasta US copiada e desbloqueada em $usDest."
    $wsShell = New-Object -ComObject WScript.Shell
    $diskExe = Join-Path $usDest "Ess\LMP\DiskCleaner.exe"
    if (-not (Test-Path -LiteralPath $diskExe)) {
        $diskExe = Get-ChildItem -Path $usDest -Filter "DiskCleaner.exe" -Recurse -File -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
    }
    $oneClickExe = Join-Path $usDest "Ess\LMP\OneClickMaintenance.exe"
    if (-not (Test-Path -LiteralPath $oneClickExe)) {
        $oneClickExe = Get-ChildItem -Path $usDest -Filter "*OneClick*.exe" -Recurse -File -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
    }
    $atalhos = @(
        @{ Nome = "Disk Cleaner"; CaminhoExe = $diskExe;     Padrao = "DiskCleaner.exe" },
        @{ Nome = "OneClick";     CaminhoExe = $oneClickExe; Padrao = "*OneClick*.exe" }
    )
    foreach ($at in $atalhos) {
        $exe = $at.CaminhoExe
        if ($exe -and (Test-Path -LiteralPath $exe)) {
            $shortcut = $wsShell.CreateShortcut("C:\Users\Public\Desktop\$($at.Nome).lnk")
            $shortcut.TargetPath = $exe
            $shortcut.WorkingDirectory = Split-Path -Parent $exe
            $shortcut.IconLocation = "$exe,0"
            $shortcut.Save()
            Write-Log "Atalho $($at.Nome) criado para $exe."
        } else {
            Write-Log "AVISO: Executavel para $($at.Nome) ($($at.Padrao)) nao encontrado em $usDest."
        }
    }
} else {
    Write-Log "AVISO: Pasta US nao encontrada em $scriptDir."
}
# ==========================================================
# ETAPA: OTIMIZANDO SUA AREA DE TRABALHO
# ==========================================================
if (-not $isSystem) {
    Write-Host "  ================================================================" -ForegroundColor Cyan
    Write-Host "                Otimizando sua area de trabalho..." -ForegroundColor Yellow
    Write-Host "  ================================================================" -ForegroundColor Cyan
    Write-Host ""
}
# 1. Plano de energia: Booster Desempenho
if (-not $isSystem) { Write-Host "  [>] Ativando plano de energia Booster Desempenho..." -ForegroundColor White }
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
    if (-not $isSystem) { Write-Host "      [OK] Video, suspensao e disco definidos para Nunca." -ForegroundColor Green }
    Write-Log "Plano Booster Desempenho ativado e configurado (Video/Suspensao/Disco = Nunca)."
}
# 1b. Configuracoes do sistema (botoes, tampa, hibernacao, inicializacao rapida e CPU)
powercfg /h on 2>$null | Out-Null
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power" "HiberbootEnabled" 0
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Power" "HibernateEnabled" 1
if ($guid) {
    Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\$guid\4f971e89-eebd-4455-a8de-9e59040e7347\7648efa3-dd9c-4e3e-b566-50f929386280" "ACSettingIndex" 3
    Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\$guid\4f971e89-eebd-4455-a8de-9e59040e7347\7648efa3-dd9c-4e3e-b566-50f929386280" "DCSettingIndex" 3
    Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\$guid\4f971e89-eebd-4455-a8de-9e59040e7347\96996bc0-ad50-47ec-923b-6f41874dd9eb" "ACSettingIndex" 0
    Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\$guid\4f971e89-eebd-4455-a8de-9e59040e7347\96996bc0-ad50-47ec-923b-6f41874dd9eb" "DCSettingIndex" 0
    Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\$guid\4f971e89-eebd-4455-a8de-9e59040e7347\5ca83367-6e45-459f-a27b-476b1d01c936" "ACSettingIndex" 0
    Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\$guid\4f971e89-eebd-4455-a8de-9e59040e7347\5ca83367-6e45-459f-a27b-476b1d01c936" "DCSettingIndex" 0
}
$activePlan = $guid
if (-not $activePlan) {
    $activePlan = (powercfg /GetActiveScheme) -replace '.*GUID:\s*([a-f0-9-]+).*','$1'
}
if ($activePlan) {
    powercfg /SETACVALUEINDEX $activePlan SUB_PROCESSOR PROCTHROTTLEMIN 100 2>$null
    powercfg /SETACVALUEINDEX $activePlan SUB_PROCESSOR PROCTHROTTLEMAX 100 2>$null
    powercfg /SETACTIVE $activePlan 2>$null
}
Write-Log "Configuracoes de energia do sistema (hibernacao, inicializacao rapida, botoes e CPU) aplicadas."
# 2. UAC: Nunca notificar
if (-not $isSystem) { Write-Host "  [>] Configurando Controle de Conta de Usuario (UAC)..." -ForegroundColor White }
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System" "ConsentPromptBehaviorAdmin" 0
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System" "PromptOnSecureDesktop" 0
if (-not $isSystem) { Write-Host "      [OK] UAC definido para Nunca notificar." -ForegroundColor Green }
Write-Log "UAC configurado para Nunca notificar."
# 3. Preferencias no usuario atual (HKCU)
if (-not $isSystem) { Write-Host "  [>] Aplicando personalizacoes no usuario atual..." -ForegroundColor White }
Apply-UserSettings "HKCU:"
# 4. Perfil padrao (Default User) + GlarySoft.reg
if (-not $isSystem) { Write-Host "  [>] Salvando configuracoes para novos usuarios..." -ForegroundColor White }
reg load "HKU\DefaultUser" "C:\Users\Default\NTUSER.DAT" > $null 2>&1
if ($LASTEXITCODE -eq 0) {
    Apply-UserSettings "Registry::HKU\DefaultUser"
    if (Test-Path -LiteralPath $regFile) {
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
    if ($LASTEXITCODE -ne 0) {
        Write-Log "AVISO: reg unload HKU\DefaultUser retornou codigo $LASTEXITCODE."
    } else {
        Write-Log "Configuracoes salvas e descarregadas no perfil padrao (Default User)."
    }
} else {
    Write-Log "ERRO: Falha ao carregar HKU\DefaultUser (codigo $LASTEXITCODE)."
}
if (-not $isSystem) { Write-Host "      [OK] Configuracoes salvas no perfil padrao do Windows." -ForegroundColor Green }
Write-Log "Personalizacoes do Painel de Controle, Explorador, Area de Trabalho, Cores, Efeitos Visuais e PC Booster aplicadas."
# ==========================================================
# SILENCIOSO: OTIMIZACOES DE SISTEMA (HKLM / SERVICOS / BCD)
# ==========================================================
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile" "SystemResponsiveness" 0
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management\PrefetchParameters" "EnablePrefetcher" 0
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management\PrefetchParameters" "EnableSuperfetch" 0
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\WaitToKillServiceTimeout" "WaitToKillServiceTimeout" "2000" String
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Services\LanmanWorkstation\Parameters" "DisableBandwidthThrottling" 1
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Windows\GameDVR" "AllowGameDVR" 0
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games" "GPU Priority" 8
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games" "Priority" 6
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games" "Scheduling Category" "High" String
bcdedit /set useplatformclock no 2>$null | Out-Null
bcdedit /set disabledynamictick yes 2>$null | Out-Null
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem" "LongPathsEnabled" 1
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows\Windows Error Reporting" "Disabled" 1
Set-Service -Name "SysMain" -StartupType Disabled -ErrorAction SilentlyContinue
Stop-Service -Name "SysMain" -Force -ErrorAction SilentlyContinue
fsutil behavior set disablelastaccess 1 2>$null | Out-Null
fsutil behavior set disable8dot3 1 2>$null | Out-Null
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Services\WSearch" "Start" 3
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU" "NoAutoRebootWithLoggedOnUsers" 1
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config" "DODownloadMode" 0
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Edge" "StartupBoostEnabled" 0
Set-RegValue "HKLM:\SOFTWARE\Policies\Google\Chrome" "BackgroundModeEnabled" 0
Write-Log "Otimizacoes de sistema do PC Booster aplicadas em silencio."
# ==========================================================
# SILENCIOSO: DESATIVAR TELEMETRIA DO WINDOWS
# ==========================================================
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection" "AllowTelemetry" 0
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection" "DisableEnterpriseTelemetry" 1
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection" "DisableOneSettingsDownloads" 1
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection" "AllowTelemetry" 0
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection" "MaxTelemetryAllowed" 0
Set-RegValue "HKLM:\SOFTWARE\Microsoft\Windows\AdvertisingInfo" "DisabledByGroupPolicy" 1
@("DiagTrack", "dmwappushservice") | ForEach-Object {
    Set-Service -Name $_ -StartupType Disabled -ErrorAction SilentlyContinue
    Stop-Service -Name $_ -Force -ErrorAction SilentlyContinue
}
@(
    "\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser",
    "\Microsoft\Windows\Application Experience\ProgramDataUpdater",
    "\Microsoft\Windows\Autochk\Proxy",
    "\Microsoft\Windows\Customer Experience Improvement Program\Consolidator",
    "\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip",
    "\Microsoft\Windows\DiskDiagnostic\Microsoft-Windows-DiskDiagnosticDataCollector"
) | ForEach-Object {
    schtasks /Change /TN $_ /Disable 2>$null | Out-Null
}
Write-Log "Telemetria do Windows desativada em silencio."
# ==========================================================
# SILENCIOSO: DESATIVAR E BLOQUEAR BITLOCKER
# ==========================================================
Set-RegValue "HKLM:\SOFTWARE\Policies\Microsoft\BitLocker" "PreventDeviceEncryption" 1
Set-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\BitLocker" "PreventDeviceEncryption" 1
$volumes = Get-Volume -ErrorAction SilentlyContinue | Where-Object { $_.DriveLetter -and $_.DriveType -eq "Fixed" }
foreach ($vol in $volumes) {
    $drive = "$($vol.DriveLetter):"
    Disable-BitLocker -MountPoint $drive -ErrorAction SilentlyContinue | Out-Null
    manage-bde -off $drive 2>$null | Out-Null
}
Write-Log "BitLocker desativado e criptografia automatica bloqueada em silencio."
# ==========================================================
# FINALIZACAO, LOG INTERNO E REINICIO (APENAS FORA DO SYSTEM)
# ==========================================================
"" | Out-File -FilePath $logPath -Append -Encoding UTF8
"==================================================" | Out-File -FilePath $logPath -Append -Encoding UTF8
"CONCLUIDO EM $(Get-Date -Format 'dd/MM/yyyy HH:mm:ss')" | Out-File -FilePath $logPath -Append -Encoding UTF8
"(Codigo 0 = sucesso; 3010 = sucesso com reinicio)" | Out-File -FilePath $logPath -Append -Encoding UTF8
"==================================================" | Out-File -FilePath $logPath -Append -Encoding UTF8
if ($isSystem) {
    Write-Log "Execucao via SYSTEM/SetupComplete.cmd finalizada sem reiniciar forcado."
    exit 0
}
Write-Host ""
Write-Host "  ================================================================" -ForegroundColor Green
Write-Host "        TUDO INSTALADO E AREA DE TRABALHO OTIMIZADA!" -ForegroundColor Green
Write-Host "  ================================================================" -ForegroundColor Green
Write-Host ""
for ($s = 5; $s -ge 1; $s--) {
    Write-Host "`r  Reiniciando o computador em $s segundos...   " -NoNewline -ForegroundColor Yellow
    Start-Sleep -Seconds 1
}
Restart-Computer -Force
