#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RiskLevel {
    Seguro,
    Atencao,
    Protegido,
}

impl RiskLevel {
    pub fn label(self) -> &'static str {
        match self {
            RiskLevel::Seguro => "Seguro",
            RiskLevel::Atencao => "Atencao",
            RiskLevel::Protegido => "Protegido (Politica)",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ToggleOption {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub risk: RiskLevel,
    pub enabled: bool,
}

#[derive(Clone, Debug)]
pub struct InstallerOption {
    pub id: &'static str,
    pub name: &'static str,
    pub filename: &'static str,
    pub args: &'static str,
    pub fallback_args: Option<&'static str>,
    pub check_path: Option<&'static str>,
    pub kill_procs: &'static [&'static str],
    pub enabled: bool,
}

#[derive(Clone, Debug)]
pub struct WimEdition {
    pub index: u32,
    pub name: String,
    #[allow(dead_code)]
    pub description: String,
    pub size_gb: f64,
}

#[derive(Clone, Debug)]
pub struct IsoInspection {
    #[allow(dead_code)]
    pub iso_path: String,
    pub iso_size_gb: f64,
    pub image_file_rel: String,
    #[allow(dead_code)]
    pub is_esd: bool,
    pub has_sxs_netfx3: bool,
    pub has_bios_boot: bool,
    pub has_uefi_boot: bool,
    pub editions: Vec<WimEdition>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MainTab {
    Inicio,
    EdicaoOobe,
    AppsRecursos,
    ServicosSistema,
    ProgramasOem,
    GerarIso,
}

#[derive(Clone, Debug)]
pub struct BuildConfig {
    pub source_iso_path: String,
    pub work_dir: String,
    pub output_iso_path: String,
    pub installers_source_dir: String,
    pub selected_edition_index: u32,
    pub keep_only_selected_edition: bool,
    pub compress_to_esd: bool,
    pub local_account_name: String,

    // OOBE e Unattend
    pub oobe_options: Vec<ToggleOption>,
    // Apps Store para desinstalar / politicas
    pub app_removals: Vec<ToggleOption>,
    // Recursos Windows (NetFx3, SMB1, IE)
    pub windows_features: Vec<ToggleOption>,
    // Servicos Windows para desativar
    pub services_disable: Vec<ToggleOption>,
    // Otimizacoes de Sistema e Interface
    pub system_tweaks: Vec<ToggleOption>,
    // Programas silenciosos ($OEM$)
    pub installers: Vec<InstallerOption>,
    // Extras $OEM$ (GlarySoft.reg, pasta US + atalhos, limpeza Downloads, auto-limpeza Scripts)
    pub oem_extras: Vec<ToggleOption>,
}

impl Default for BuildConfig {
    fn default() -> Self {
        let default_installers_dir = if std::path::Path::new(r"C:\ISO_Win11_Original\sources\$OEM$\$$\Setup\Scripts").exists() {
            r"C:\ISO_Win11_Original\sources\$OEM$\$$\Setup\Scripts".to_string()
        } else {
            String::new()
        };

        let desktop_iso = std::env::var("USERPROFILE")
            .map(|p| format!(r"{}\Desktop\Win11_PlumaISO.iso", p))
            .unwrap_or_else(|_| r"C:\Win11_PlumaISO.iso".to_string());

        Self {
            source_iso_path: String::new(),
            work_dir: r"C:\PlumaISO_Work".to_string(),
            output_iso_path: desktop_iso,
            installers_source_dir: default_installers_dir,
            selected_edition_index: 1,
            keep_only_selected_edition: true,
            compress_to_esd: false,
            local_account_name: "Usuario".to_string(),

            oobe_options: vec![
                ToggleOption {
                    id: "oobe_skip_ms_account",
                    name: "Pular Conta Microsoft e Wi-Fi no OOBE",
                    description: "Oculta telas de login online, Wi-Fi, EULA e registro OEM durante a instalacao.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "oobe_create_local",
                    name: "Criar Conta Local Automatica (Admin, sem senha salva)",
                    description: "Cria conta local no grupo Administrators sem gravar senha em arquivo ou log.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "oobe_first_logon_ps1",
                    name: "Executar Instalar.ps1 ao Entrar na Area de Trabalho",
                    description: "Roda o script visivel no primeiro login via FirstLogonCommands (nao usa SYSTEM oculto).",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "oobe_clean_taskbar_start",
                    name: "Limpar Barra de Tarefas e Menu Iniciar Padrao",
                    description: "Aplica LayoutModification.xml/.json e politica ConfigureStartPins vazia para novos perfis.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "oobe_clear_perflogs_panther",
                    name: "Limpar PerfLogs, atalhos iniciais e cached unattend.xml",
                    description: "Remove PerfLogs, atalhos iniciais da Microsoft e Panther\\unattend.xml no primeiro logon.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
            ],

            app_removals: vec![
                ToggleOption {
                    id: "app_onedrive",
                    name: "Remover e Bloquear OneDrive",
                    description: "Desinstala OneDriveSetup, remove pastas locais/Default User e bloqueia sincronizacao por politica.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "app_bloat_suite",
                    name: "Desinstalar Bloatware Padrao (22 Apps Provisionados)",
                    description: "Remove Clipchamp, Bing News/Weather/Search, Solitaire, Teams, Copilot, To Do, Feedback Hub, Get Help, Sticky Notes, Power Automate, Dev Home, Outlook, Office Hub, Quick Assist, Family, Gravador, Alarmes, Cross Device, Game Assist e Fotos.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "app_zunemusic",
                    name: "Desinstalar Reprodutor Multimidia (ZuneMusic)",
                    description: "Remove o pacote Microsoft.ZuneMusic da imagem e do usuario.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "app_backup_intro",
                    name: "Desativar Backup do Windows e Introducao (Politica)",
                    description: "Componentes protegidos do sistema (Client.CBS): nao devem ser apagados a forca para nao quebrar o Windows; sao desativados via politica.",
                    risk: RiskLevel::Protegido,
                    enabled: true,
                },
            ],

            windows_features: vec![
                ToggleOption {
                    id: "feat_netfx3",
                    name: "Ativar .NET Framework 3.5 (2.0 e 3.0) Offline",
                    description: "Copia o pacote .cab da pasta sources\\sxs da ISO e habilita via DISM sem precisar de internet.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "feat_smb1",
                    name: "Ativar Suporte a Compartilhamento SMB 1.0/CIFS",
                    description: "Habilita o recurso SMB1Protocol via DISM para compatibilidade com dispositivos antigos na rede.",
                    risk: RiskLevel::Atencao,
                    enabled: true,
                },
                ToggleOption {
                    id: "feat_disable_ie",
                    name: "Desativar Internet Explorer Opcional",
                    description: "Desabilita o recurso Internet-Explorer-Optional-amd64 via DISM.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
            ],

            services_disable: vec![
                ToggleOption {
                    id: "svc_sysmain",
                    name: "SysMain (Superfetch)",
                    description: "Reduz leituras em segundo plano no SSD; seguro desativar.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "svc_diagtrack",
                    name: "DiagTrack e dmwappushservice (Telemetria)",
                    description: "Desativa servicos e tarefas agendadas de telemetria e coleta diagnostica.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "svc_wersvc",
                    name: "WerSvc (Relatorio de Erros do Windows)",
                    description: "Desativa envio automatico de relatorios de erro.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "svc_fax",
                    name: "Fax (Servico de Fax)",
                    description: "Desativa suporte legado a modem/fax.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "svc_remoteregistry",
                    name: "RemoteRegistry (Registro Remoto)",
                    description: "Impede edicao remota do registro; aumenta seguranca.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "svc_wisvc",
                    name: "wisvc (Servico Windows Insider)",
                    description: "Desnecessario para uso padrao fora do programa Insider.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "svc_retaildemo",
                    name: "RetailDemo (Demonstracao de Varejo)",
                    description: "Servico apenas para computadores de vitrine de loja.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "svc_trkwks",
                    name: "TrkWks (Rastreamento de Link Distribuido)",
                    description: "Util apenas em redes corporativas de dominio.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "svc_dps",
                    name: "DPS / WdiServiceHost / WdiSystemHost",
                    description: "Servicos de diagnostico automatico de problemas do Windows.",
                    risk: RiskLevel::Atencao,
                    enabled: true,
                },
                ToggleOption {
                    id: "svc_phonesvc",
                    name: "PhoneSvc (Servico de Telefonia)",
                    description: "Nao afeta fone de ouvido nem microfone.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
            ],

            system_tweaks: vec![
                ToggleOption {
                    id: "twk_power_booster",
                    name: "Plano de Energia Booster Desempenho",
                    description: "CPU em 100% na tomada; video, suspensao e disco em Nunca; botoes configurados via powercfg.",
                    risk: RiskLevel::Atencao,
                    enabled: true,
                },
                ToggleOption {
                    id: "twk_uac_never",
                    name: "UAC: Nunca Notificar",
                    description: "Desativa avisos de elevacao para administradores (menos cliques, menor barreira contra execucao).",
                    risk: RiskLevel::Atencao,
                    enabled: true,
                },
                ToggleOption {
                    id: "twk_dark_theme_wallpaper",
                    name: "Tema Escuro, Sem Transparencia e Papel de Parede Escuro",
                    description: "Aplica modo escuro, cinza #4c4a48, sem transparencia e img19.jpg (Windows 11 Dark Bloom).",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "twk_desktop_explorer_tray",
                    name: "Icones Padrao, Organizar Automaticamente, Tray Visivel e Downloads",
                    description: "Mostra Computador/Usuario/Lixeira/Painel, icones da bandeja sempre visiveis, extensoes e Downloads em Icones grandes sem agrupamento.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "twk_classic_context_photoviewer",
                    name: "Menu de Contexto Classico Win10, Photo Viewer e CMD no Menu",
                    description: "Restaura menu completo no botao direito, Visualizador de Fotos classico e CMD com Shift+clique direito.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "twk_visual_effects_boost",
                    name: "Otimizacoes de Efeitos Visuais, Jogos e Sistema (PC Booster)",
                    description: "Desativa GameDVR/aceleracao de mouse, ajusta prioridade de jogos, Prefetch/Superfetch, LongPaths, Edge/Chrome background.",
                    risk: RiskLevel::Atencao,
                    enabled: true,
                },
                ToggleOption {
                    id: "twk_sharing_advanced",
                    name: "Compartilhamento Avancado (Privada/Publica, 128 bits, Sem Senha)",
                    description: "Ativa descoberta de rede e compartilhamento, desativa Pasta Publica e compartilhamento por senha.",
                    risk: RiskLevel::Atencao,
                    enabled: true,
                },
                ToggleOption {
                    id: "twk_bitlocker_off",
                    name: "Desativar e Bloquear Criptografia Automatica (BitLocker)",
                    description: "Impede criptografia automatica do dispositivo e desativa BitLocker em volumes fixos.",
                    risk: RiskLevel::Atencao,
                    enabled: true,
                },
                ToggleOption {
                    id: "twk_vanguard_preserve",
                    name: "Preservar Compatibilidade Riot Vanguard (Obrigatorio para LoL)",
                    description: "Mantem Secure Boot, TPM 2.0, VBS, HVCI, IOMMU e Windows Defender intactos, sem burlar anticheat.",
                    risk: RiskLevel::Protegido,
                    enabled: true,
                },
            ],

            installers: vec![
                InstallerOption { id: "inst_sab", name: "StartAllBack 3.9.30 (1o da fila, sem ativador)", filename: "StartAllBack_3.9.30_setup.exe", args: "/elevated /silent", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_vc05_86", name: "Visual C++ 2005 (x86)", filename: "vcredist2005_x86.exe", args: "/q /c:\"msiexec /i vcredist.msi /qn /norestart\"", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_vc05_64", name: "Visual C++ 2005 (x64)", filename: "vcredist2005_x64.exe", args: "/q /c:\"msiexec /i vcredist.msi /qn /norestart\"", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_vc08_86", name: "Visual C++ 2008 (x86)", filename: "vcredist2008_x86.exe", args: "/q /norestart", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_vc08_64", name: "Visual C++ 2008 (x64)", filename: "vcredist2008_x64.exe", args: "/q /norestart", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_vc10_86", name: "Visual C++ 2010 (x86)", filename: "vcredist2010_x86.exe", args: "/q /norestart", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_vc10_64", name: "Visual C++ 2010 (x64)", filename: "vcredist2010_x64.exe", args: "/q /norestart", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_vc12_86", name: "Visual C++ 2012 (x86)", filename: "vcredist2012_x86.exe", args: "/install /quiet /norestart", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_vc12_64", name: "Visual C++ 2012 (x64)", filename: "vcredist2012_x64.exe", args: "/install /quiet /norestart", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_vc13_86", name: "Visual C++ 2013 (x86)", filename: "vcredist2013_x86.exe", args: "/install /quiet /norestart", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_vc13_64", name: "Visual C++ 2013 (x64)", filename: "vcredist2013_x64.exe", args: "/install /quiet /norestart", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_vc14_86", name: "Visual C++ v14 (x86)", filename: "vcredist_v14.x86.exe", args: "/install /quiet /norestart", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_vc14_64", name: "Visual C++ v14 (x64)", filename: "vcredist_v14.x64.exe", args: "/install /quiet /norestart", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_dx", name: "DirectX", filename: "DXSETUP.exe", args: "/silent", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_7zip", name: "7-Zip", filename: "7z2606-x64.exe", args: "/S", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_winrar", name: "WinRAR", filename: "winrar-x64-730br.exe", args: "/S", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_chrome", name: "Google Chrome", filename: "Chrome.exe", args: "/silent /install", fallback_args: Some("--silent --install --system-level"), check_path: Some(r"Google\Chrome\Application\chrome.exe"), kill_procs: &["chrome", "GoogleUpdate", "updater"], enabled: true },
                InstallerOption { id: "inst_brave", name: "Brave Browser", filename: "Brave.exe", args: "/silent /install", fallback_args: Some("--install --silent --system-level"), check_path: Some(r"BraveSoftware\Brave-Browser\Application\brave.exe"), kill_procs: &["brave", "BraveUpdate", "BraveCrashHandler", "BraveCrashHandler64"], enabled: true },
                InstallerOption { id: "inst_adobe", name: "Adobe Acrobat Reader", filename: "adobe_reader.exe", args: "/sAll /rs /rps /msi EULA_ACCEPT=YES", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_java", name: "Java", filename: "java.exe", args: "/s", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
                InstallerOption { id: "inst_mdm", name: "Mister Download Manager", filename: "mister_dm.exe", args: "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /ALLUSERS", fallback_args: None, check_path: None, kill_procs: &[], enabled: true },
            ],

            oem_extras: vec![
                ToggleOption {
                    id: "oem_glary_us",
                    name: "Importar GlarySoft.reg, copiar pasta US e criar atalhos",
                    description: "Copia pasta US para C:\\ProgramData\\US, importa GlarySoft.reg e cria atalhos Disk Cleaner e OneClick.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "oem_quickedit_lock",
                    name: "Desativar QuickEdit Mode e travar janela do script",
                    description: "Impede pausa ao clicar na janela do PowerShell e desativa botoes X/_/[] durante a instalacao.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "oem_clean_mdm_downloads",
                    name: "Limpar pastas extras do Mister DM em Downloads",
                    description: "Exclui permanentemente Compressed, Documents, Music, Programs, Torrents, Video, Pictures e General.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
                ToggleOption {
                    id: "oem_clean_scripts_reboot",
                    name: "Remover C:\\Windows\\Setup\\Scripts e reiniciar em 5s",
                    description: "Apaga a pasta de scripts permanentemente apos concluir e reinicia o Windows automaticamente.",
                    risk: RiskLevel::Seguro,
                    enabled: true,
                },
            ],
        }
    }
}

impl BuildConfig {
    pub fn is_opt_enabled(&self, id: &str) -> bool {
        self.oobe_options
            .iter()
            .chain(self.app_removals.iter())
            .chain(self.windows_features.iter())
            .chain(self.services_disable.iter())
            .chain(self.system_tweaks.iter())
            .chain(self.oem_extras.iter())
            .find(|o| o.id == id)
            .map(|o| o.enabled)
            .unwrap_or(false)
    }
}
