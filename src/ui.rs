use crate::iso_engine::{
    build_custom_iso, find_oscdimg, inspect_iso_readonly, is_running_as_admin, restart_as_admin,
    MountTracker,
};
use crate::updater::{self, UpdateSlot};
use crate::models::{BuildConfig, IsoInspection, MainTab, RiskLevel, ToggleOption};
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke, Vec2};
use std::sync::{Arc, Mutex};
use std::thread;

const BG_DARK: Color32 = Color32::from_rgb(11, 15, 25);
const CARD_BG: Color32 = Color32::from_rgb(17, 24, 39);
const CARD_BORDER: Color32 = Color32::from_rgb(30, 41, 59);
const ACCENT_BLUE: Color32 = Color32::from_rgb(2, 132, 199);
const ACCENT_LIGHT: Color32 = Color32::from_rgb(56, 189, 248);
const GREEN_OK: Color32 = Color32::from_rgb(22, 163, 74);
const AMBER_WARN: Color32 = Color32::from_rgb(217, 119, 6);
const INDIGO_PROT: Color32 = Color32::from_rgb(99, 102, 241);
const RED_DANGER: Color32 = Color32::from_rgb(185, 28, 28);
const TEXT_MAIN: Color32 = Color32::from_rgb(248, 250, 252);
const TEXT_MUTED: Color32 = Color32::from_rgb(148, 163, 184);

#[derive(Clone, Default)]
pub struct WorkerState {
    pub busy: bool,
    pub progress: f32,
    pub status_text: String,
    pub inspection: Option<IsoInspection>,
    pub success_message: Option<String>,
    pub error_logs: Vec<String>,
}

pub struct PlumaIsoApp {
    pub config: BuildConfig,
    pub active_tab: MainTab,
    pub is_admin: bool,
    pub has_oscdimg: bool,
    pub worker: Arc<Mutex<WorkerState>>,
    pub mount_tracker: Arc<Mutex<MountTracker>>,
    pub header_logo: Option<egui::TextureHandle>,
    pub update_slot: UpdateSlot,
    pub update_error: Option<String>,
}

impl PlumaIsoApp {
    pub fn new(cc: &eframe::CreationContext<'_>, mount_tracker: Arc<Mutex<MountTracker>>) -> Self {
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = BG_DARK;
        style.visuals.window_fill = CARD_BG;
        style.visuals.widgets.inactive.corner_radius = CornerRadius::same(18);
        style.visuals.widgets.hovered.corner_radius = CornerRadius::same(18);
        style.visuals.widgets.active.corner_radius = CornerRadius::same(18);
        cc.egui_ctx.set_style(style);

        let header_logo = load_logo_texture(&cc.egui_ctx);

        Self {
            config: BuildConfig::default(),
            active_tab: MainTab::Inicio,
            is_admin: is_running_as_admin(),
            has_oscdimg: find_oscdimg().is_some(),
            worker: Arc::new(Mutex::new(WorkerState::default())),
            mount_tracker,
            header_logo,
            update_slot: { let slot: UpdateSlot = Arc::new(Mutex::new(None)); updater::spawn_checker(Arc::clone(&slot), cc.egui_ctx.clone()); slot },
            update_error: None,
        }
    }

    fn push_error(&self, msg: String) {
        if let Ok(mut w) = self.worker.lock() {
            if w.error_logs.last().map(|s| s == &msg).unwrap_or(false) {
                return;
            }
            if w.error_logs.len() >= 50 {
                w.error_logs.remove(0);
            }
            w.error_logs.push(msg);
        }
    }

    fn start_inspect_iso(&self, iso_path: String) {
        let worker = Arc::clone(&self.worker);
        let tracker = Arc::clone(&self.mount_tracker);
        if let Ok(mut w) = worker.lock() {
            w.busy = true;
            w.progress = 0.25;
            w.status_text = "Lendo ISO original em modo somente leitura...".to_string();
            w.success_message = None;
        }
        thread::spawn(move || {
            let res = inspect_iso_readonly(&iso_path, &tracker);
            if let Ok(mut w) = worker.lock() {
                w.busy = false;
                w.progress = 0.0;
                match res {
                    Ok(info) => {
                        w.status_text = format!(
                            "ISO lida com seguranca (somente leitura): {} edicao(oes) encontrada(s).",
                            info.editions.len()
                        );
                        w.inspection = Some(info);
                    }
                    Err(err) => {
                        w.status_text = "Falha ao ler ISO.".to_string();
                        if w.error_logs.len() >= 50 {
                            w.error_logs.remove(0);
                        }
                        w.error_logs.push(err);
                    }
                }
            }
        });
    }

    fn start_build_iso(&self) {
        let cfg = self.config.clone();
        let worker = Arc::clone(&self.worker);
        let tracker = Arc::clone(&self.mount_tracker);
        if let Ok(mut w) = worker.lock() {
            w.busy = true;
            w.progress = 0.02;
            w.status_text = "Iniciando criacao da nova ISO...".to_string();
            w.success_message = None;
        }
        thread::spawn(move || {
            let res = build_custom_iso(&cfg, &tracker, |pct, msg| {
                if let Ok(mut w) = worker.lock() {
                    w.progress = pct;
                    w.status_text = msg.to_string();
                }
            });
            if let Ok(mut w) = worker.lock() {
                w.busy = false;
                match res {
                    Ok(ok_msg) => {
                        w.progress = 1.0;
                        w.status_text = "Nova ISO gerada e validada com sucesso!".to_string();
                        w.success_message = Some(ok_msg);
                    }
                    Err(err) => {
                        w.progress = 0.0;
                        w.status_text = "Erro ao gerar nova ISO.".to_string();
                        if w.error_logs.len() >= 50 {
                            w.error_logs.remove(0);
                        }
                        w.error_logs.push(err);
                    }
                }
            }
        });
    }
}

impl eframe::App for PlumaIsoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Atualização obrigatória, sem Depois: bloqueia até atualizar
        let pending = self.update_slot.lock().ok().and_then(|s| s.clone());
        if let Some(info) = pending {
            let busy = self.worker.lock().map(|w| w.busy).unwrap_or(false);
            if !busy {
                egui::CentralPanel::default().frame(egui::Frame::new().fill(BG_DARK)).show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(180.0);
                        ui.label(RichText::new("Nova versão do PlumaISO").size(26.0).strong().color(TEXT_MAIN));
                        ui.add_space(10.0);
                        ui.label(RichText::new(format!("Versão {} disponível. Atualize para continuar.", info.version)).size(15.0).color(TEXT_MUTED));
                        ui.add_space(24.0);
                        if pill_button(ui, "Atualizar agora", ACCENT_BLUE, 220.0).clicked() {
                            match updater::apply(&info) {
                                Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                                Err(e) => self.update_error = Some(e),
                            }
                        }
                        if let Some(err) = &self.update_error {
                            ui.add_space(14.0);
                            ui.label(RichText::new(err.clone()).size(13.0).color(RED_DANGER));
                        }
                    });
                });
                return;
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            if let Ok(mut tracker) = self.mount_tracker.lock() {
                tracker.dismount_all();
            }
        }

        let (busy, progress, status_text, inspection, success_message, error_logs) = {
            if let Ok(w) = self.worker.lock() {
                (
                    w.busy,
                    w.progress,
                    w.status_text.clone(),
                    w.inspection.clone(),
                    w.success_message.clone(),
                    w.error_logs.clone(),
                )
            } else {
                (false, 0.0, String::new(), None, None, Vec::new())
            }
        };

        if busy {
            ctx.request_repaint();
        }

        // Seleciona automaticamente o indice do Windows 11 Pro na primeira leitura
        if let Some(ref info) = inspection {
            if !info.editions.iter().any(|e| e.index == self.config.selected_edition_index) {
                if let Some(pro) = info
                    .editions
                    .iter()
                    .find(|e| e.name.eq_ignore_ascii_case("Windows 11 Pro"))
                    .or_else(|| info.editions.first())
                {
                    self.config.selected_edition_index = pro.index;
                }
            }
        }

        // Cabecalho executivo
        egui::TopBottomPanel::top("plumaiso_header")
            .frame(egui::Frame::new().fill(CARD_BG).inner_margin(egui::Margin::symmetric(18, 12)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(ref tex) = self.header_logo {
                        ui.add(egui::Image::new(tex).fit_to_exact_size(Vec2::new(36.0, 36.0)));
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("PlumaISO")
                                .size(20.0)
                                .strong()
                                .color(TEXT_MAIN),
                        );
                        ui.label(
                            RichText::new("Editor Executivo de ISO Windows 11 (Somente Leitura na Original)")
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("v1.0").size(12.5).strong().color(ACCENT_LIGHT));
                        ui.add_space(10.0);

                        if !self.is_admin {
                            if pill_button(ui, "Reiniciar como Admin", AMBER_WARN, 165.0).clicked() {
                                match restart_as_admin() {
                                    Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                                    Err(e) => self.push_error(e),
                                }
                            }
                        } else {
                            badge(ui, "Administrador OK", GREEN_OK);
                        }

                        if !self.has_oscdimg {
                            badge(ui, "ADK oscdimg ausente", RED_DANGER);
                        }
                    });
                });

                ui.add_space(10.0);
                // Barra de abas com botoes pilula do mesmo tamanho
                ui.horizontal(|ui| {
                    let tabs = [
                        (MainTab::Inicio, "1. ISO e Pastas"),
                        (MainTab::EdicaoOobe, "2. Edicao e OOBE"),
                        (MainTab::AppsRecursos, "3. Apps e Recursos"),
                        (MainTab::ServicosSistema, "4. Servicos e Ajustes"),
                        (MainTab::ProgramasOem, "5. Programas $OEM$"),
                        (MainTab::GerarIso, "6. Gerar Nova ISO"),
                    ];
                    for (tab, label) in tabs {
                        let selected = self.active_tab == tab;
                        let bg = if selected { ACCENT_BLUE } else { Color32::from_rgb(30, 41, 59) };
                        if pill_button(ui, label, bg, 146.0).clicked() {
                            self.active_tab = tab;
                        }
                    }
                });
            });

        // Rodape de status e log de erros discreto
        egui::TopBottomPanel::bottom("plumaiso_footer")
            .frame(egui::Frame::new().fill(CARD_BG).inner_margin(egui::Margin::symmetric(18, 10)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if busy {
                        ui.add(egui::ProgressBar::new(progress).desired_width(240.0).show_percentage());
                    }
                    let msg = if status_text.is_empty() {
                        "Pronto. Nenhuma ISO original sera modificada.".to_string()
                    } else {
                        status_text.clone()
                    };
                    ui.label(RichText::new(msg).size(12.5).color(TEXT_MAIN));

                    if !error_logs.is_empty() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if pill_button(ui, "Copiar Erros", RED_DANGER, 120.0).clicked() {
                                ui.ctx().copy_text(error_logs.join("\n"));
                            }
                            ui.label(
                                RichText::new(format!("{} erro(s)", error_logs.len()))
                                    .size(12.0)
                                    .color(Color32::from_rgb(248, 113, 113)),
                            );
                        });
                    }
                });
            });

        // Corpo principal
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG_DARK).inner_margin(egui::Margin::same(18)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    match self.active_tab {
                        MainTab::Inicio => self.render_tab_inicio(ui, busy, inspection.as_ref()),
                        MainTab::EdicaoOobe => self.render_tab_edicao_oobe(ui, inspection.as_ref()),
                        MainTab::AppsRecursos => self.render_tab_apps_recursos(ui),
                        MainTab::ServicosSistema => self.render_tab_servicos_sistema(ui),
                        MainTab::ProgramasOem => self.render_tab_programas_oem(ui),
                        MainTab::GerarIso => self.render_tab_gerar_iso(
                            ui,
                            busy,
                            inspection.as_ref(),
                            success_message.as_deref(),
                            &error_logs,
                        ),
                    }
                });
            });
    }
}

impl PlumaIsoApp {
    fn render_tab_inicio(
        &mut self,
        ui: &mut egui::Ui,
        busy: bool,
        inspection: Option<&IsoInspection>,
    ) {
        section_card(ui, "ISO Original do Windows 11 (Somente Leitura)", |ui| {
            ui.label(
                RichText::new("A ISO escolhida aqui nunca sera modificada. Ela e montada somente leitura apenas para ler e copiar os arquivos.")
                    .size(12.5)
                    .color(TEXT_MUTED),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_sized(
                    [ui.available_width() - 320.0, 34.0],
                    egui::TextEdit::singleline(&mut self.config.source_iso_path)
                        .hint_text("Selecione o arquivo .iso original do Windows 11..."),
                );
                if pill_button(ui, "Escolher ISO", ACCENT_BLUE, 145.0).clicked() && !busy {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Imagem ISO", &["iso"])
                        .pick_file()
                    {
                        let p = path.to_string_lossy().to_string();
                        self.config.source_iso_path = p.clone();
                        self.start_inspect_iso(p);
                    }
                }
                if pill_button(ui, "Ler ISO Agora", Color32::from_rgb(30, 41, 59), 145.0).clicked()
                    && !busy
                    && !self.config.source_iso_path.trim().is_empty()
                {
                    self.start_inspect_iso(self.config.source_iso_path.clone());
                }
            });

            if let Some(info) = inspection {
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    badge(ui, &format!("Tamanho: {:.2} GB", info.iso_size_gb), ACCENT_BLUE);
                    badge(ui, &format!("Imagem: {}", info.image_file_rel), Color32::from_rgb(51, 65, 85));
                    badge(
                        ui,
                        if info.has_sxs_netfx3 { ".NET 3.5 sxs: Presente" } else { ".NET 3.5 sxs: Ausente" },
                        if info.has_sxs_netfx3 { GREEN_OK } else { AMBER_WARN },
                    );
                    badge(
                        ui,
                        if info.has_bios_boot && info.has_uefi_boot {
                            "Boot: BIOS + UEFI"
                        } else {
                            "Boot: Parcial"
                        },
                        if info.has_bios_boot && info.has_uefi_boot { GREEN_OK } else { AMBER_WARN },
                    );
                });
            }
        });

        ui.add_space(12.0);
        section_card(ui, "Pasta de Trabalho e Nova ISO (Separada da Original)", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Pasta de trabalho:").size(13.0).color(TEXT_MAIN));
                ui.add_sized(
                    [ui.available_width() - 170.0, 34.0],
                    egui::TextEdit::singleline(&mut self.config.work_dir),
                );
                if pill_button(ui, "Escolher Pasta", Color32::from_rgb(30, 41, 59), 150.0).clicked() && !busy {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        self.config.work_dir = folder.to_string_lossy().to_string();
                    }
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Salvar nova ISO em:").size(13.0).color(TEXT_MAIN));
                ui.add_sized(
                    [ui.available_width() - 170.0, 34.0],
                    egui::TextEdit::singleline(&mut self.config.output_iso_path),
                );
                if pill_button(ui, "Escolher Local", ACCENT_BLUE, 150.0).clicked() && !busy {
                    if let Some(file) = rfd::FileDialog::new()
                        .add_filter("Imagem ISO", &["iso"])
                        .set_file_name("Win11_PlumaISO.iso")
                        .save_file()
                    {
                        self.config.output_iso_path = file.to_string_lossy().to_string();
                    }
                }
            });
        });
    }

    fn render_tab_edicao_oobe(&mut self, ui: &mut egui::Ui, inspection: Option<&IsoInspection>) {
        section_card(ui, "Edicoes Disponiveis na ISO Original", |ui| {
            if let Some(info) = inspection {
                ui.label(
                    RichText::new("Escolha a edicao alvo (ex.: Windows 11 Pro). Voce pode manter so ela para reduzir a ISO.")
                        .size(12.5)
                        .color(TEXT_MUTED),
                );
                ui.add_space(8.0);
                for ed in &info.editions {
                    let selected = self.config.selected_edition_index == ed.index;
                    ui.horizontal(|ui| {
                        let btn_label = if selected { "Selecionada" } else { "Selecionar" };
                        let btn_color = if selected { GREEN_OK } else { Color32::from_rgb(30, 41, 59) };
                        if pill_button(ui, btn_label, btn_color, 130.0).clicked() {
                            self.config.selected_edition_index = ed.index;
                        }
                        ui.label(
                            RichText::new(format!("[Indice {}] {} ({:.2} GB)", ed.index, ed.name, ed.size_gb))
                                .size(13.5)
                                .strong()
                                .color(TEXT_MAIN),
                        );
                    });
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    toggle_pill_pair(
                        ui,
                        &mut self.config.keep_only_selected_edition,
                        "Manter apenas a edicao selecionada (recomendado)",
                        RiskLevel::Seguro,
                    );
                });
                ui.horizontal(|ui| {
                    toggle_pill_pair(
                        ui,
                        &mut self.config.compress_to_esd,
                        "Compactar imagem final para ESD (menor tamanho, mais lento para gerar)",
                        RiskLevel::Atencao,
                    );
                });
            } else {
                ui.label(RichText::new("Leia uma ISO na aba '1. ISO e Pastas' para listar as edicoes reais.").color(AMBER_WARN));
            }
        });

        ui.add_space(12.0);
        section_card(ui, "Conta Local e OOBE (autounattend.xml)", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Nome da conta local (Admin, sem senha salva):").size(13.0).color(TEXT_MAIN));
                ui.add_sized([220.0, 34.0], egui::TextEdit::singleline(&mut self.config.local_account_name));
            });
            ui.add_space(8.0);
            render_toggle_list(ui, &mut self.config.oobe_options);
        });
    }

    fn render_tab_apps_recursos(&mut self, ui: &mut egui::Ui) {
        section_card(ui, "Aplicativos para Desinstalar / Politicas de Protegidos", |ui| {
            render_toggle_list(ui, &mut self.config.app_removals);
        });
        ui.add_space(12.0);
        section_card(ui, "Recursos do Windows (DISM)", |ui| {
            render_toggle_list(ui, &mut self.config.windows_features);
        });
    }

    fn render_tab_servicos_sistema(&mut self, ui: &mut egui::Ui) {
        section_card(ui, "Servicos em Segundo Plano para Desativar", |ui| {
            render_toggle_list(ui, &mut self.config.services_disable);
        });
        ui.add_space(12.0);
        section_card(ui, "Ajustes do Windows, Rede e Riot Vanguard", |ui| {
            render_toggle_list(ui, &mut self.config.system_tweaks);
        });
    }

    fn render_tab_programas_oem(&mut self, ui: &mut egui::Ui) {
        section_card(ui, "Pasta de Origem dos Instaladores, Pasta US e GlarySoft.reg", |ui| {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [ui.available_width() - 170.0, 34.0],
                    egui::TextEdit::singleline(&mut self.config.installers_source_dir)
                        .hint_text("Pasta contendo Chrome.exe, Brave.exe, vcredist*, US, GlarySoft.reg..."),
                );
                if pill_button(ui, "Escolher Pasta", ACCENT_BLUE, 150.0).clicked() {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        self.config.installers_source_dir = folder.to_string_lossy().to_string();
                    }
                }
            });
        });

        ui.add_space(12.0);
        section_card(ui, "Extras da Pasta $OEM$ e Limpeza Final", |ui| {
            render_toggle_list(ui, &mut self.config.oem_extras);
        });

        ui.add_space(12.0);
        section_card(ui, "Programas Silenciosos no Primeiro Login (Instalar.ps1)", |ui| {
            let src_dir = std::path::Path::new(&self.config.installers_source_dir);
            for inst in &mut self.config.installers {
                let exists = !self.config.installers_source_dir.trim().is_empty()
                    && src_dir.join(inst.filename).exists();
                ui.horizontal(|ui| {
                    let btn_txt = if inst.enabled { "Ativado" } else { "Desativado" };
                    let btn_col = if inst.enabled { GREEN_OK } else { Color32::from_rgb(51, 65, 85) };
                    if pill_button(ui, btn_txt, btn_col, 115.0).clicked() {
                        inst.enabled = !inst.enabled;
                    }
                    badge(
                        ui,
                        if exists { "Arquivo OK" } else { "Nao achado" },
                        if exists { GREEN_OK } else { AMBER_WARN },
                    );
                    ui.label(
                        RichText::new(format!("{} ({})", inst.name, inst.filename))
                            .size(13.0)
                            .color(TEXT_MAIN),
                    );
                });
                ui.add_space(4.0);
            }
        });
    }

    fn render_tab_gerar_iso(
        &mut self,
        ui: &mut egui::Ui,
        busy: bool,
        inspection: Option<&IsoInspection>,
        success_message: Option<&str>,
        error_logs: &[String],
    ) {
        section_card(ui, "Resumo Antes de Gerar a Nova ISO", |ui| {
            let active_apps = self.config.app_removals.iter().filter(|o| o.enabled).count();
            let active_feats = self.config.windows_features.iter().filter(|o| o.enabled).count();
            let active_svcs = self.config.services_disable.iter().filter(|o| o.enabled).count();
            let active_twks = self.config.system_tweaks.iter().filter(|o| o.enabled).count();
            let active_inst = self.config.installers.iter().filter(|i| i.enabled).count();

            ui.label(RichText::new(format!("ISO Original (somente leitura): {}", self.config.source_iso_path)).size(13.0).color(TEXT_MAIN));
            ui.label(RichText::new(format!("Pasta de trabalho: {}", self.config.work_dir)).size(13.0).color(TEXT_MAIN));
            ui.label(RichText::new(format!("Nova ISO de saida: {}", self.config.output_iso_path)).size(13.0).color(ACCENT_LIGHT));
            if let Some(info) = inspection {
                if let Some(ed) = info.editions.iter().find(|e| e.index == self.config.selected_edition_index) {
                    ui.label(
                        RichText::new(format!(
                            "Edicao selecionada: [{}] {} | Manter somente ela: {}",
                            ed.index,
                            ed.name,
                            if self.config.keep_only_selected_edition { "Sim" } else { "Nao" }
                        ))
                        .size(13.0)
                        .color(TEXT_MAIN),
                    );
                }
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                badge(ui, &format!("Apps/Politicas: {}", active_apps), ACCENT_BLUE);
                badge(ui, &format!("Recursos: {}", active_feats), ACCENT_BLUE);
                badge(ui, &format!("Servicos off: {}", active_svcs), ACCENT_BLUE);
                badge(ui, &format!("Ajustes: {}", active_twks), ACCENT_BLUE);
                badge(ui, &format!("Programas $OEM$: {}", active_inst), ACCENT_BLUE);
            });

            ui.add_space(14.0);
            let can_build = !busy
                && !self.config.source_iso_path.trim().is_empty()
                && !self.config.work_dir.trim().is_empty()
                && !self.config.output_iso_path.trim().is_empty()
                && self.has_oscdimg;

            ui.add_enabled_ui(can_build, |ui| {
                if pill_button(ui, "Gerar Nova ISO Personalizada", ACCENT_BLUE, 260.0).clicked() {
                    self.start_build_iso();
                }
            });

            if let Some(ok) = success_message {
                ui.add_space(10.0);
                ui.label(RichText::new(ok).size(13.5).strong().color(Color32::from_rgb(74, 222, 128)));
            }
        });

        if !error_logs.is_empty() {
            ui.add_space(12.0);
            section_card(ui, "Log de Erros (Somente Falhas)", |ui| {
                for err in error_logs {
                    ui.label(RichText::new(err).size(12.5).color(Color32::from_rgb(248, 113, 113)));
                }
            });
        }
    }
}

fn render_toggle_list(ui: &mut egui::Ui, items: &mut [ToggleOption]) {
    for item in items {
        ui.horizontal(|ui| {
            let btn_text = if item.enabled { "Ativado" } else { "Desativado" };
            let btn_color = if item.enabled { GREEN_OK } else { Color32::from_rgb(51, 65, 85) };
            if pill_button(ui, btn_text, btn_color, 115.0).clicked() {
                item.enabled = !item.enabled;
            }
            let risk_color = match item.risk {
                RiskLevel::Seguro => GREEN_OK,
                RiskLevel::Atencao => AMBER_WARN,
                RiskLevel::Protegido => INDIGO_PROT,
            };
            badge(ui, item.risk.label(), risk_color);
            ui.vertical(|ui| {
                ui.label(RichText::new(item.name).size(13.5).strong().color(TEXT_MAIN));
                ui.label(RichText::new(item.description).size(12.0).color(TEXT_MUTED));
            });
        });
        ui.add_space(6.0);
    }
}

fn toggle_pill_pair(ui: &mut egui::Ui, value: &mut bool, label: &str, risk: RiskLevel) {
    let btn_text = if *value { "Ativado" } else { "Desativado" };
    let btn_color = if *value { GREEN_OK } else { Color32::from_rgb(51, 65, 85) };
    if pill_button(ui, btn_text, btn_color, 115.0).clicked() {
        *value = !*value;
    }
    let risk_color = match risk {
        RiskLevel::Seguro => GREEN_OK,
        RiskLevel::Atencao => AMBER_WARN,
        RiskLevel::Protegido => INDIGO_PROT,
    };
    badge(ui, risk.label(), risk_color);
    ui.label(RichText::new(label).size(13.0).color(TEXT_MAIN));
}

fn section_card<F>(ui: &mut egui::Ui, title: &str, add_contents: F)
where
    F: FnOnce(&mut egui::Ui),
{
    egui::Frame::new()
        .fill(CARD_BG)
        .stroke(Stroke::new(1.0_f32, CARD_BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(title).size(15.5).strong().color(ACCENT_LIGHT));
            ui.add_space(8.0);
            add_contents(ui);
        });
}

fn pill_button(ui: &mut egui::Ui, text: &str, bg: Color32, width: f32) -> egui::Response {
    let btn = egui::Button::new(RichText::new(text).size(13.0).strong().color(TEXT_MAIN))
        .fill(bg)
        .corner_radius(CornerRadius::same(18))
        .min_size(Vec2::new(width, 34.0));
    ui.add(btn)
}

fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 40))
        .stroke(Stroke::new(1.0_f32, color))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).strong().color(TEXT_MAIN));
        });
}

fn load_logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let bytes = include_bytes!("../assets/plumaiso.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("plumaiso_logo", color_image, egui::TextureOptions::LINEAR))
}
