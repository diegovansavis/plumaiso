//! Nucleo do PlumaISO: leitura da imagem, plano de alteracoes e geracao
//! do processo de exportacao. Sem interface aqui, para testar em qualquer
//! sistema. A ISO original nunca e alterada: tudo trabalha numa copia.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Acao {
    Manter,
    Desativar,
    Remover,
}

impl Acao {
    pub fn rotulo(self) -> &'static str {
        match self {
            Acao::Manter => "Manter",
            Acao::Desativar => "Desativar",
            Acao::Remover => "Remover",
        }
    }
    pub fn proxima(self, permite_remover: bool) -> Acao {
        match self {
            Acao::Manter => Acao::Desativar,
            Acao::Desativar if permite_remover => Acao::Remover,
            _ => Acao::Manter,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Categoria {
    Aplicativo,
    Recurso,
    Capacidade,
    Pacote,
    Servico,
    Ajuste,
}

impl Categoria {
    pub fn rotulo(self) -> &'static str {
        match self {
            Categoria::Aplicativo => "Aplicativos",
            Categoria::Recurso => "Recursos",
            Categoria::Capacidade => "Componentes",
            Categoria::Pacote => "Pacotes",
            Categoria::Servico => "Serviços",
            Categoria::Ajuste => "Ajustes",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub categoria: Categoria,
    pub nome: String,
    pub detalhe: String,
    pub risco: String,
    pub acao: Acao,
    pub permite_remover: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Indice {
    pub numero: u32,
    pub nome: String,
    pub descricao: String,
    pub tamanho: String,
    pub arquitetura: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plano {
    pub indice: u32,
    pub manter_so_indice: bool,
    pub itens: Vec<Item>,
    pub pasta_drivers: String,
    pub drivers_no_boot: bool,
    pub pasta_atualizacoes: String,
    pub pasta_oem: String,
    pub usar_script_diego: bool,
    pub automatica: Automatica,
}

impl Default for Plano {
    fn default() -> Self {
        Plano {
            indice: 1,
            manter_so_indice: true,
            itens: Vec::new(),
            pasta_drivers: String::new(),
            drivers_no_boot: true,
            pasta_atualizacoes: String::new(),
            pasta_oem: String::new(),
            usar_script_diego: true,
            automatica: Automatica::default(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Automatica {
    pub ativa: bool,
    pub idioma: String,
    pub teclado: String,
    pub usuario_local: String,
    pub pular_conta_microsoft: bool,
    pub pular_oobe: bool,
    pub nome_pc: String,
}

impl Default for Automatica {
    fn default() -> Self {
        Automatica {
            ativa: false,
            idioma: "pt-BR".into(),
            teclado: "00010416".into(),
            usuario_local: String::new(),
            pular_conta_microsoft: true,
            pular_oobe: false,
            nome_pc: String::new(),
        }
    }
}

impl Plano {
    pub fn pendentes(&self) -> Vec<&Item> {
        self.itens.iter().filter(|i| i.acao != Acao::Manter).collect()
    }
    pub fn resumo(&self) -> String {
        let p = self.pendentes();
        let rem = p.iter().filter(|i| i.acao == Acao::Remover).count();
        let des = p.len() - rem;
        format!(
            "{} alteração(ões) pendente(s): {} remover, {} desativar. Índice {}.{}",
            p.len(),
            rem,
            des,
            self.indice,
            if self.manter_so_indice { " Só este índice na ISO nova." } else { "" }
        )
    }
}

/// Risco conhecido por nome: avisar antes, nunca bloquear sem explicar.
pub fn risco(categoria: Categoria, nome: &str) -> String {
    let n = nome.to_lowercase();
    let criticos = [
        "defender", "securityhealth", "windowsupdate", "servicing", "store",
        "vclibs", "net.native", "ui.xaml", "desktopappinstaller", "winget",
        "shell experience", "startmenuexperience", "search", "textinput",
        "rpcss", "dcomlaunch", "plugplay", "power", "profsvc", "gpsvc",
        "netfx", "winsxs", "driverstore", "boot", "efi", "recovery",
    ];
    if criticos.iter().any(|c| n.contains(c)) {
        return "ALTO: pode quebrar atualização, loja, busca ou inicialização. Só mexa sabendo.".into();
    }
    let medios = ["xbox", "gaming", "onedrive", "edge", "copilot", "teams", "outlook", "bing", "telemetry", "diagtrack", "sysmain", "wsearch", "spooler", "hyper-v", "smb", "ie-", "internet-explorer", "media", "fax", "print"];
    if medios.iter().any(|c| n.contains(c)) {
        return "Médio: some a função ligada a ele; o Windows continua ligando.".into();
    }
    match categoria {
        Categoria::Pacote => "Médio: pacote do sistema; remover pode impedir atualização futura.".into(),
        Categoria::Servico => "Baixo a médio: serviço parado pode afetar a função dele.".into(),
        _ => "Baixo: item comum de remover/desativar.".into(),
    }
}

fn campos(bloco: &str) -> Vec<(String, String)> {
    bloco
        .lines()
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string()))
        .collect()
}

fn pega(c: &[(String, String)], chaves: &[&str]) -> String {
    for k in chaves {
        if let Some((_, v)) = c.iter().find(|(kk, _)| kk == k) {
            if !v.is_empty() {
                return v.clone();
            }
        }
    }
    String::new()
}

/// DISM /Get-WimInfo ou /Get-ImageInfo (ingles e portugues).
pub fn ler_indices(saida: &str) -> Vec<Indice> {
    let mut out = Vec::new();
    for bloco in saida.split("\r\n\r\n").flat_map(|b| b.split("\n\n")) {
        let c = campos(bloco);
        let num = pega(&c, &["index", "índice", "indice"]);
        if let Ok(numero) = num.parse::<u32>() {
            out.push(Indice {
                numero,
                nome: pega(&c, &["name", "nome"]),
                descricao: pega(&c, &["description", "descrição", "descricao"]),
                tamanho: pega(&c, &["size", "tamanho"]),
                arquitetura: pega(&c, &["architecture", "arquitetura"]),
            });
        }
    }
    out.sort_by_key(|i| i.numero);
    out.dedup_by_key(|i| i.numero);
    out
}

pub fn ler_apps(saida: &str) -> Vec<Item> {
    let mut out = Vec::new();
    for bloco in saida.split("\r\n\r\n").flat_map(|b| b.split("\n\n")) {
        let c = campos(bloco);
        let pacote = pega(&c, &["packagename", "nome do pacote"]);
        if pacote.is_empty() {
            continue;
        }
        let nome = {
            let d = pega(&c, &["displayname", "nome de exibição", "nome de exibicao"]);
            if d.is_empty() { pacote.clone() } else { d }
        };
        out.push(Item {
            categoria: Categoria::Aplicativo,
            detalhe: pacote,
            risco: risco(Categoria::Aplicativo, &nome),
            nome,
            acao: Acao::Manter,
            permite_remover: true,
        });
    }
    out
}

pub fn ler_recursos(saida: &str) -> Vec<Item> {
    let mut out = Vec::new();
    let mut nome = String::new();
    for linha in saida.lines() {
        let l = linha.trim();
        if let Some((k, v)) = l.split_once(':') {
            let k = k.trim().to_lowercase();
            if k == "feature name" || k == "nome do recurso" {
                nome = v.trim().to_string();
            } else if (k == "state" || k == "estado") && !nome.is_empty() {
                out.push(Item {
                    categoria: Categoria::Recurso,
                    detalhe: format!("Estado atual: {}", v.trim()),
                    risco: risco(Categoria::Recurso, &nome),
                    nome: std::mem::take(&mut nome),
                    acao: Acao::Manter,
                    permite_remover: false,
                });
            }
        }
    }
    out
}

pub fn ler_capacidades(saida: &str) -> Vec<Item> {
    let mut out = Vec::new();
    let mut nome = String::new();
    for linha in saida.lines() {
        if let Some((k, v)) = linha.trim().split_once(':') {
            let k = k.trim().to_lowercase();
            if k.contains("capability identity") || k.contains("identidade da capacidade") {
                nome = v.trim().to_string();
            } else if (k == "state" || k == "estado") && !nome.is_empty() {
                out.push(Item {
                    categoria: Categoria::Capacidade,
                    detalhe: format!("Estado atual: {}", v.trim()),
                    risco: risco(Categoria::Capacidade, &nome),
                    nome: std::mem::take(&mut nome),
                    acao: Acao::Manter,
                    permite_remover: true,
                });
            }
        }
    }
    out
}

pub fn ler_pacotes(saida: &str) -> Vec<Item> {
    let mut out = Vec::new();
    for bloco in saida.split("\r\n\r\n").flat_map(|b| b.split("\n\n")) {
        let c = campos(bloco);
        let id = pega(&c, &["package identity", "identidade do pacote"]);
        if id.is_empty() {
            continue;
        }
        out.push(Item {
            categoria: Categoria::Pacote,
            detalhe: pega(&c, &["state", "estado"]),
            risco: risco(Categoria::Pacote, &id),
            nome: id,
            acao: Acao::Manter,
            permite_remover: true,
        });
    }
    out
}

/// Saida de `reg query ...\Services` + Start de cada um, montada pelo
/// programa em linhas "nome|start|descricao".
pub fn ler_servicos(saida: &str) -> Vec<Item> {
    saida
        .lines()
        .filter_map(|l| {
            let mut p = l.splitn(3, '|');
            let nome = p.next()?.trim().to_string();
            if nome.is_empty() {
                return None;
            }
            let start = p.next().unwrap_or("").trim();
            let desc = p.next().unwrap_or("").trim();
            let modo = match start {
                "0" => "Boot",
                "1" => "Sistema",
                "2" => "Automático",
                "3" => "Manual",
                "4" => "Desativado",
                _ => "Desconhecido",
            };
            Some(Item {
                categoria: Categoria::Servico,
                detalhe: format!("Início: {modo}. {desc}"),
                risco: risco(Categoria::Servico, &nome),
                nome,
                acao: Acao::Manter,
                permite_remover: false,
            })
        })
        .collect()
}

/// Ajustes conhecidos (registro offline), no espirito do script do Diego.
pub fn ajustes_padrao() -> Vec<Item> {
    let lista: &[(&str, &str)] = &[
        ("Telemetria do Windows", "AllowTelemetry=0 e serviços DiagTrack/dmwappushservice desativados"),
        ("Copilot", "TurnOffWindowsCopilot=1"),
        ("OneDrive", "DisableFileSyncNGSC=1 e sem iniciar com o usuário"),
        ("BitLocker automático", "PreventDeviceEncryption=1"),
        ("Game DVR / gravação de jogos", "AllowGameDVR=0, GameDVR_Enabled=0"),
        ("SysMain (Superfetch)", "Serviço desativado, menos processo em segundo plano"),
        ("Busca do Windows (WSearch)", "Início manual, menos disco ocupado"),
        ("Sugestões e conteúdo patrocinado", "ContentDeliveryManager e busca sem sugestões"),
        ("Widgets / notícias na barra", "ShellFeedsTaskbarViewMode=2"),
        ("Tema escuro sem transparência", "AppsUseLightTheme=0, EnableTransparency=0"),
        ("Extensões de arquivo visíveis", "HideFileExt=0 e arquivos ocultos visíveis"),
        ("Menu clássico do botão direito", "CLSID do menu antigo do Windows 11"),
        ("Plano de energia Booster Desempenho", "Desempenho máximo, tela/suspensão/disco em Nunca (no Instalar.ps1)"),
        ("UAC nunca notificar", "ConsentPromptBehaviorAdmin=0 (cuidado: menos proteção)"),
    ];
    lista
        .iter()
        .map(|(nome, detalhe)| Item {
            categoria: Categoria::Ajuste,
            nome: nome.to_string(),
            detalhe: detalhe.to_string(),
            risco: if nome.contains("UAC") {
                "ALTO: programa malicioso roda sem pedir permissão.".into()
            } else {
                "Baixo: ajuste de registro conhecido.".into()
            },
            acao: Acao::Manter,
            permite_remover: false,
        })
        .collect()
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// autounattend.xml da instalacao automatica (conta local, idioma,
/// pular conta Microsoft com BypassNRO, FirstLogonCommands do OEM).
pub fn autounattend(a: &Automatica, com_oem: bool) -> String {
    let usuario = if a.usuario_local.trim().is_empty() { "Usuario" } else { a.usuario_local.trim() };
    let nome_pc = if a.nome_pc.trim().is_empty() {
        String::new()
    } else {
        format!("<ComputerName>{}</ComputerName>", esc(a.nome_pc.trim()))
    };
    let oobe = if a.pular_oobe {
        "<HideEULAPage>true</HideEULAPage><HideOnlineAccountScreens>true</HideOnlineAccountScreens><HideWirelessSetupInOOBE>true</HideWirelessSetupInOOBE><ProtectYourPC>3</ProtectYourPC>"
    } else {
        "<HideEULAPage>true</HideEULAPage><ProtectYourPC>3</ProtectYourPC>"
    };
    let first_logon = if com_oem {
        r#"<FirstLogonCommands><SynchronousCommand wcm:action="add"><Order>1</Order><CommandLine>powershell.exe -NoProfile -ExecutionPolicy Bypass -File C:\Windows\Setup\Scripts\Instalar.ps1</CommandLine><Description>Programas e otimizacoes do PlumaISO</Description></SynchronousCommand></FirstLogonCommands>"#
    } else {
        ""
    };
    let bypass = if a.pular_conta_microsoft {
        r#"<RunSynchronous><RunSynchronousCommand wcm:action="add"><Order>1</Order><Path>reg add HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\OOBE /v BypassNRO /t REG_DWORD /d 1 /f</Path></RunSynchronousCommand></RunSynchronous>"#
    } else {
        ""
    };
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<unattend xmlns="urn:schemas-microsoft-com:unattend" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State">
  <settings pass="windowsPE">
    <component name="Microsoft-Windows-International-Core-WinPE" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS">
      <SetupUILanguage><UILanguage>{idioma}</UILanguage></SetupUILanguage>
      <InputLocale>{teclado}</InputLocale><SystemLocale>{idioma}</SystemLocale>
      <UILanguage>{idioma}</UILanguage><UserLocale>{idioma}</UserLocale>
    </component>
    <component name="Microsoft-Windows-Setup" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS">
      <UserData><AcceptEula>true</AcceptEula></UserData>
    </component>
  </settings>
  <settings pass="specialize">
    <component name="Microsoft-Windows-Shell-Setup" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS">
      {nome_pc}
    </component>
    <component name="Microsoft-Windows-Deployment" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS">
      {bypass}
    </component>
  </settings>
  <settings pass="oobeSystem">
    <component name="Microsoft-Windows-International-Core" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS">
      <InputLocale>{teclado}</InputLocale><SystemLocale>{idioma}</SystemLocale>
      <UILanguage>{idioma}</UILanguage><UserLocale>{idioma}</UserLocale>
    </component>
    <component name="Microsoft-Windows-Shell-Setup" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS">
      <OOBE>{oobe}</OOBE>
      <UserAccounts><LocalAccounts><LocalAccount wcm:action="add">
        <Name>{usuario}</Name><DisplayName>{usuario}</DisplayName><Group>Administrators</Group>
        <Password><Value></Value><PlainText>true</PlainText></Password>
      </LocalAccount></LocalAccounts></UserAccounts>
      {first_logon}
    </component>
  </settings>
</unattend>
"#,
        idioma = esc(&a.idioma),
        teclado = esc(&a.teclado),
        usuario = esc(usuario),
    )
}

fn ps_esc(s: &str) -> String {
    s.replace('\'', "''")
}

/// Script PowerShell de exportacao: copia a ISO, edita a copia com DISM,
/// integra drivers/atualizacoes, OEM e gera ISO nova inicializavel.
/// A ISO original e montada somente leitura e nunca alterada.
pub fn script_exportacao(plano: &Plano, iso_origem: &str, iso_destino: &str, trabalho: &str) -> String {
    let mut passos = String::new();
    for item in plano.pendentes() {
        match (item.categoria, item.acao) {
            (Categoria::Aplicativo, Acao::Remover) => passos.push_str(&format!(
                "Passo 'Remover aplicativo {}' {{ dism /Image:$mount /Remove-ProvisionedAppxPackage /PackageName:'{}' }}\n",
                ps_esc(&item.nome), ps_esc(&item.detalhe)
            )),
            (Categoria::Recurso, Acao::Desativar) => passos.push_str(&format!(
                "Passo 'Desativar recurso {}' {{ dism /Image:$mount /Disable-Feature /FeatureName:'{}' /NoRestart }}\n",
                ps_esc(&item.nome), ps_esc(&item.nome)
            )),
            (Categoria::Capacidade, Acao::Remover) => passos.push_str(&format!(
                "Passo 'Remover componente {}' {{ dism /Image:$mount /Remove-Capability /CapabilityName:'{}' }}\n",
                ps_esc(&item.nome), ps_esc(&item.nome)
            )),
            (Categoria::Pacote, Acao::Remover) => passos.push_str(&format!(
                "Passo 'Remover pacote {}' {{ dism /Image:$mount /Remove-Package /PackageName:'{}' /NoRestart }}\n",
                ps_esc(&item.nome), ps_esc(&item.nome)
            )),
            (Categoria::Servico, Acao::Desativar) => passos.push_str(&format!(
                "Passo 'Desativar servico {}' {{ reg add \"HKLM\\PlumaSYSTEM\\ControlSet001\\Services\\{}\" /v Start /t REG_DWORD /d 4 /f }}\n",
                ps_esc(&item.nome), ps_esc(&item.nome)
            )),
            (Categoria::Ajuste, Acao::Desativar) => passos.push_str(&ajuste_ps(&item.nome)),
            _ => {}
        }
    }
    let drivers = if plano.pasta_drivers.trim().is_empty() {
        String::new()
    } else {
        format!(
            "Passo 'Integrar drivers' {{ dism /Image:$mount /Add-Driver /Driver:'{}' /Recurse }}\n",
            ps_esc(plano.pasta_drivers.trim())
        )
    };
    let drivers_boot = if plano.drivers_no_boot && !plano.pasta_drivers.trim().is_empty() {
        format!(
            r#"if (Test-Path "$iso\sources\boot.wim") {{
  dism /Mount-Image /ImageFile:"$iso\sources\boot.wim" /Index:2 /MountDir:$mountBoot
  if ($LASTEXITCODE -eq 0) {{
    dism /Image:$mountBoot /Add-Driver /Driver:'{d}' /Recurse
    dism /Unmount-Image /MountDir:$mountBoot /Commit
  }}
}}
"#,
            d = ps_esc(plano.pasta_drivers.trim())
        )
    } else {
        String::new()
    };
    let atualizacoes = if plano.pasta_atualizacoes.trim().is_empty() {
        String::new()
    } else {
        format!(
            "Passo 'Integrar atualizacoes' {{ Get-ChildItem '{}' -Include *.msu,*.cab -Recurse | Sort-Object Name | ForEach-Object {{ dism /Image:$mount /Add-Package /PackagePath:$_.FullName /NoRestart }} }}\n",
            ps_esc(plano.pasta_atualizacoes.trim())
        )
    };
    let oem = if plano.pasta_oem.trim().is_empty() && !plano.usar_script_diego {
        String::new()
    } else {
        let copia = if plano.pasta_oem.trim().is_empty() {
            String::new()
        } else {
            format!(
                "Copy-Item '{}' $scripts -Recurse -Force\n",
                ps_esc(&format!("{}\\*", plano.pasta_oem.trim().trim_end_matches('\\')))
            )
        };
        format!(
            r#"$scripts = "$iso\sources\$OEM$\$$\Setup\Scripts"
New-Item -ItemType Directory -Force $scripts | Out-Null
{copia}if (Test-Path "$PSScriptRoot\Instalar.ps1") {{ Copy-Item "$PSScriptRoot\Instalar.ps1" $scripts -Force }}
"@echo off`r`nexit /b 0" | Set-Content "$scripts\SetupComplete.cmd" -Encoding ASCII
"#
        )
    };
    let automatica = if plano.automatica.ativa {
        "Copy-Item \"$PSScriptRoot\\autounattend.xml\" \"$iso\\autounattend.xml\" -Force\n".to_string()
    } else {
        String::new()
    };
    let exportar = if plano.manter_so_indice {
        format!(
            "dism /Export-Image /SourceImageFile:$origemImagem /SourceIndex:{} /DestinationImageFile:\"$iso\\sources\\install.wim\" /Compress:max /CheckIntegrity\n",
            plano.indice
        )
    } else {
        "Copy-Item $origemImagem \"$iso\\sources\\install.wim\" -Force\n".to_string()
    };
    let montar_indice = if plano.manter_so_indice { 1 } else { plano.indice };

    format!(
        r#"$ErrorActionPreference = 'Stop'
$isoOrigem = '{origem}'
$isoDestino = '{destino}'
$trabalho = '{trabalho}'
$iso = Join-Path $trabalho 'iso'
$mount = Join-Path $trabalho 'mount'
$mountBoot = Join-Path $trabalho 'mount-boot'
function Passo($nome, $bloco) {{
  Write-Host "[PlumaISO] $nome"
  & $bloco
  if ($LASTEXITCODE -ne 0) {{ Write-Warning "Passo '$nome' retornou $LASTEXITCODE; seguindo e registrando." }}
}}
if (Test-Path $isoDestino) {{ throw "Destino ja existe: $isoDestino" }}
New-Item -ItemType Directory -Force $iso, $mount, $mountBoot | Out-Null
$img = Mount-DiskImage -ImagePath $isoOrigem -PassThru -Access ReadOnly
try {{
  $letra = ($img | Get-Volume).DriveLetter
  if (-not $letra) {{ throw 'Nao consegui montar a ISO original.' }}
  robocopy "$letra`:\" $iso /E /NFL /NDL /NJH /NJS | Out-Null
  if ($LASTEXITCODE -ge 8) {{ throw "Copia da ISO falhou ($LASTEXITCODE)." }}
}} finally {{ Dismount-DiskImage -ImagePath $isoOrigem | Out-Null }}
Get-ChildItem $iso -Recurse -File | ForEach-Object {{ $_.IsReadOnly = $false }}
$origemImagem = "$iso\sources\install.wim"
if (-not (Test-Path $origemImagem)) {{ $origemImagem = "$iso\sources\install.esd" }}
if (-not (Test-Path $origemImagem)) {{ throw 'sources\install.wim ou install.esd nao encontrado.' }}
$copiaImagem = Join-Path $trabalho 'install-origem.wim'
Move-Item $origemImagem $copiaImagem -Force
$origemImagem = $copiaImagem
{exportar}if ($LASTEXITCODE -ne 0) {{ throw "Exportar indice falhou ($LASTEXITCODE)." }}
dism /Mount-Image /ImageFile:"$iso\sources\install.wim" /Index:{montar_indice} /MountDir:$mount
if ($LASTEXITCODE -ne 0) {{ throw "Montar imagem falhou ($LASTEXITCODE)." }}
$commit = $false
try {{
  reg load HKLM\PlumaSYSTEM "$mount\Windows\System32\config\SYSTEM" | Out-Null
  reg load HKLM\PlumaSOFTWARE "$mount\Windows\System32\config\SOFTWARE" | Out-Null
  reg load HKLM\PlumaDEFAULT "$mount\Users\Default\NTUSER.DAT" | Out-Null
{passos}{drivers}{atualizacoes}  dism /Image:$mount /Cleanup-Image /StartComponentCleanup /ResetBase
  $commit = $true
}} finally {{
  reg unload HKLM\PlumaDEFAULT 2>$null | Out-Null
  reg unload HKLM\PlumaSOFTWARE 2>$null | Out-Null
  reg unload HKLM\PlumaSYSTEM 2>$null | Out-Null
  if ($commit) {{ dism /Unmount-Image /MountDir:$mount /Commit }} else {{ dism /Unmount-Image /MountDir:$mount /Discard }}
}}
if (-not $commit) {{ throw 'Edicao da imagem falhou; ISO nova nao gerada.' }}
{drivers_boot}{oem}{automatica}$oscdimg = Get-Command oscdimg.exe -ErrorAction SilentlyContinue
if ($oscdimg) {{
  & $oscdimg.Source -m -o -u2 -udfver102 "-bootdata:2#p0,e,b$iso\boot\etfsboot.com#pEF,e,b$iso\efi\microsoft\boot\efisys.bin" $iso $isoDestino
}} else {{
  # Sem ADK: IMAPI2FS do proprio Windows, com boot BIOS+UEFI.
  $fsi = New-Object -ComObject IMAPI2FS.MsftFileSystemImage
  $fsi.FileSystemsToCreate = 4
  $fsi.VolumeName = 'PlumaISO'
  $fsi.Root.AddTree($iso, $false)
  $boot = New-Object -ComObject IMAPI2FS.BootOptions
  $stream = New-Object -ComObject ADODB.Stream
  $stream.Type = 1; $stream.Open(); $stream.LoadFromFile("$iso\efi\microsoft\boot\efisys.bin")
  $boot.AssignBootImage($stream); $boot.PlatformId = 0xEF; $boot.Emulation = 0
  $fsi.BootImageOptions = $boot
  $result = $fsi.CreateResultImage()
  $out = New-Object -ComObject ADODB.Stream
  $out.Type = 1; $out.Open(); $out.Write($result.ImageStream); $out.SaveToFile($isoDestino, 2); $out.Close()
}}
if (-not (Test-Path $isoDestino)) {{ throw 'ISO nova nao foi criada.' }}
Write-Host "[PlumaISO] Pronto: $isoDestino"
"#,
        origem = ps_esc(iso_origem),
        destino = ps_esc(iso_destino),
        trabalho = ps_esc(trabalho),
    )
}

fn ajuste_ps(nome: &str) -> String {
    let cmds: &[&str] = match nome {
        "Telemetria do Windows" => &[
            r#"reg add "HKLM\PlumaSOFTWARE\Policies\Microsoft\Windows\DataCollection" /v AllowTelemetry /t REG_DWORD /d 0 /f"#,
            r#"reg add "HKLM\PlumaSYSTEM\ControlSet001\Services\DiagTrack" /v Start /t REG_DWORD /d 4 /f"#,
            r#"reg add "HKLM\PlumaSYSTEM\ControlSet001\Services\dmwappushservice" /v Start /t REG_DWORD /d 4 /f"#,
        ],
        "Copilot" => &[r#"reg add "HKLM\PlumaSOFTWARE\Policies\Microsoft\Windows\WindowsCopilot" /v TurnOffWindowsCopilot /t REG_DWORD /d 1 /f"#],
        "OneDrive" => &[r#"reg add "HKLM\PlumaSOFTWARE\Policies\Microsoft\Windows\OneDrive" /v DisableFileSyncNGSC /t REG_DWORD /d 1 /f"#],
        "BitLocker automático" => &[r#"reg add "HKLM\PlumaSYSTEM\ControlSet001\Control\BitLocker" /v PreventDeviceEncryption /t REG_DWORD /d 1 /f"#],
        "Game DVR / gravação de jogos" => &[r#"reg add "HKLM\PlumaSOFTWARE\Policies\Microsoft\Windows\GameDVR" /v AllowGameDVR /t REG_DWORD /d 0 /f"#],
        "SysMain (Superfetch)" => &[r#"reg add "HKLM\PlumaSYSTEM\ControlSet001\Services\SysMain" /v Start /t REG_DWORD /d 4 /f"#],
        "Busca do Windows (WSearch)" => &[r#"reg add "HKLM\PlumaSYSTEM\ControlSet001\Services\WSearch" /v Start /t REG_DWORD /d 3 /f"#],
        "Sugestões e conteúdo patrocinado" => &[
            r#"reg add "HKLM\PlumaSOFTWARE\Policies\Microsoft\Windows\CloudContent" /v DisableWindowsConsumerFeatures /t REG_DWORD /d 1 /f"#,
        ],
        "Widgets / notícias na barra" => &[r#"reg add "HKLM\PlumaSOFTWARE\Policies\Microsoft\Dsh" /v AllowNewsAndInterests /t REG_DWORD /d 0 /f"#],
        "Tema escuro sem transparência" => &[
            r#"reg add "HKLM\PlumaDEFAULT\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" /v AppsUseLightTheme /t REG_DWORD /d 0 /f"#,
            r#"reg add "HKLM\PlumaDEFAULT\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" /v SystemUsesLightTheme /t REG_DWORD /d 0 /f"#,
            r#"reg add "HKLM\PlumaDEFAULT\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" /v EnableTransparency /t REG_DWORD /d 0 /f"#,
        ],
        "Extensões de arquivo visíveis" => &[
            r#"reg add "HKLM\PlumaDEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" /v HideFileExt /t REG_DWORD /d 0 /f"#,
            r#"reg add "HKLM\PlumaDEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" /v Hidden /t REG_DWORD /d 1 /f"#,
        ],
        "Menu clássico do botão direito" => &[
            r#"reg add "HKLM\PlumaDEFAULT\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32" /ve /t REG_SZ /d "" /f"#,
        ],
        "UAC nunca notificar" => &[
            r#"reg add "HKLM\PlumaSOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System" /v ConsentPromptBehaviorAdmin /t REG_DWORD /d 0 /f"#,
        ],
        _ => &[],
    };
    let mut s = String::new();
    for c in cmds {
        s.push_str(&format!("Passo 'Ajuste {}' {{ {} }}\n", ps_esc(nome), c));
    }
    s
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn indices_en_e_pt() {
        let en = "Index : 1\nName : Windows 11 Home\nDescription : Windows 11 Home\nSize : 15 GB\n\nIndex : 6\nName : Windows 11 Pro\nSize : 16 GB\n";
        let v = ler_indices(en);
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].nome, "Windows 11 Pro");
        let pt = "Índice : 3\nNome : Windows 11 Pro\nTamanho : 16 GB\n";
        assert_eq!(ler_indices(pt)[0].numero, 3);
    }

    #[test]
    fn apps_recursos_servicos() {
        let apps = ler_apps("DisplayName : Microsoft.BingNews\nPackageName : Microsoft.BingNews_1.0_neutral_~_x\n");
        assert_eq!(apps.len(), 1);
        assert!(apps[0].permite_remover);
        let rec = ler_recursos("Feature Name : MediaPlayback\nState : Enabled\n");
        assert_eq!(rec[0].nome, "MediaPlayback");
        let svc = ler_servicos("DiagTrack|2|Telemetria\nSysMain|2|Superfetch\n");
        assert_eq!(svc.len(), 2);
        assert!(svc[0].risco.contains("Médio") || svc[0].risco.contains("ALTO"));
    }

    #[test]
    fn plano_e_script_nao_mexe_original() {
        let mut plano = Plano::default();
        plano.indice = 6;
        let mut item = ler_apps("DisplayName : Microsoft.XboxApp\nPackageName : Microsoft.XboxApp_1_neutral_~_x\n")[0].clone();
        item.acao = Acao::Remover;
        plano.itens.push(item);
        plano.pasta_drivers = "D:\\Drivers".into();
        let s = script_exportacao(&plano, "D:\\Win11.iso", "D:\\Pluma.iso", "D:\\Trabalho");
        assert!(s.contains("Mount-DiskImage"));
        assert!(s.contains("ReadOnly"));
        assert!(s.contains("/SourceIndex:6"));
        assert!(s.contains("Remove-ProvisionedAppxPackage"));
        assert!(s.contains("boot.wim"));
        assert!(!s.contains("Remove-Item $isoOrigem"));
    }

    #[test]
    fn automatica_conta_local() {
        let mut a = Automatica::default();
        a.ativa = true;
        a.usuario_local = "Diego".into();
        let x = autounattend(&a, true);
        assert!(x.contains("BypassNRO"));
        assert!(x.contains("FirstLogonCommands"));
        assert!(x.contains("WMIConfig"));
        assert!(!x.contains("WMICrusive"));
    }
}
