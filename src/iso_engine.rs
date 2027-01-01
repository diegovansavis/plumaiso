use crate::models::{BuildConfig, IsoInspection, WimEdition};
use crate::script_gen::{generate_autounattend_xml, generate_instalar_ps1};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Default)]
pub struct MountTracker {
    pub mounted_isos: Vec<String>,
    pub mounted_wim_dirs: Vec<String>,
}

impl MountTracker {
    pub fn track_iso(&mut self, iso_path: &str) {
        if !self.mounted_isos.iter().any(|p| p.eq_ignore_ascii_case(iso_path)) {
            self.mounted_isos.push(iso_path.to_string());
        }
    }

    pub fn untrack_iso(&mut self, iso_path: &str) {
        self.mounted_isos.retain(|p| !p.eq_ignore_ascii_case(iso_path));
    }

    pub fn dismount_all(&mut self) {
        for wim_dir in self.mounted_wim_dirs.drain(..) {
            let _ = run_hidden(
                "dism.exe",
                &["/Unmount-Image", &format!("/MountDir:{}", wim_dir), "/Discard"],
            );
        }
        for iso in self.mounted_isos.drain(..) {
            let escaped = iso.replace('\'', "''");
            let script = format!("Dismount-DiskImage -ImagePath '{}' -ErrorAction SilentlyContinue | Out-Null", escaped);
            let _ = run_powershell(&script);
        }
    }
}

fn run_hidden(program: &str, args: &[&str]) -> Result<(i32, String, String), String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .output()
        .map_err(|e| format!("Falha ao executar {}: {}", program, e))?;
    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    Ok((code, stdout, stderr))
}

pub fn run_powershell(script: &str) -> Result<(i32, String, String), String> {
    run_hidden(
        "powershell.exe",
        &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script],
    )
}

pub fn is_running_as_admin() -> bool {
    let Ok((code, out, _)) = run_powershell(
        "([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)",
    ) else {
        return false;
    };
    code == 0 && out.trim().eq_ignore_ascii_case("True")
}

pub fn restart_as_admin() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("Caminho do executavel invalido: {}", e))?;
    let escaped = exe.to_string_lossy().replace('\'', "''");
    let script = format!("Start-Process -FilePath '{}' -Verb RunAs", escaped);
    let (code, _, err) = run_powershell(&script)?;
    if code != 0 {
        return Err(format!("Nao foi possivel elevar como Administrador: {}", err.trim()));
    }
    Ok(())
}

pub fn find_oscdimg() -> Option<PathBuf> {
    let candidates = [
        r"C:\Program Files (x86)\Windows Kits\10\Assessment and Deployment Kit\Deployment Tools\amd64\Oscdimg\oscdimg.exe",
        r"C:\Program Files\Windows Kits\10\Assessment and Deployment Kit\Deployment Tools\amd64\Oscdimg\oscdimg.exe",
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.exists() {
            return Some(p);
        }
    }
    if let Ok((0, out, _)) = run_powershell("(Get-Command oscdimg.exe -ErrorAction SilentlyContinue).Source") {
        let trimmed = out.trim();
        if !trimmed.is_empty() && Path::new(trimmed).exists() {
            return Some(PathBuf::from(trimmed));
        }
    }
    None
}

fn mount_iso_readonly(iso_path: &str, tracker: &Arc<Mutex<MountTracker>>) -> Result<String, String> {
    let escaped = iso_path.replace('\'', "''");
    let script = format!(
        "$m = Mount-DiskImage -ImagePath '{}' -StorageType ISO -Access ReadOnly -PassThru -ErrorAction Stop; $v = $m | Get-Volume; Write-Output ($v.DriveLetter)",
        escaped
    );
    if let Ok(mut guard) = tracker.lock() {
        guard.track_iso(iso_path);
    }
    let (code, out, err) = run_powershell(&script)?;
    if code != 0 {
        let _ = dismount_iso(iso_path, tracker);
        return Err(format!("Erro ao montar ISO somente leitura: {}", err.trim()));
    }
    let letter = out.lines().last().unwrap_or("").trim().trim_end_matches(':');
    if letter.len() != 1 || !letter.chars().all(|c| c.is_ascii_alphabetic()) {
        let _ = dismount_iso(iso_path, tracker);
        return Err(format!("Letra de unidade invalida ao montar ISO: '{}'", out.trim()));
    }
    Ok(format!("{}:", letter))
}

fn dismount_iso(iso_path: &str, tracker: &Arc<Mutex<MountTracker>>) -> Result<(), String> {
    let escaped = iso_path.replace('\'', "''");
    let script = format!("Dismount-DiskImage -ImagePath '{}' -ErrorAction SilentlyContinue | Out-Null", escaped);
    let _ = run_powershell(&script);
    if let Ok(mut guard) = tracker.lock() {
        guard.untrack_iso(iso_path);
    }
    Ok(())
}

/// Le as edicoes (indices) diretamente do XML embutido no final do install.wim / install.esd
/// em modo 100% somente leitura, sem exigir elevacao ou DISM.
pub fn parse_wim_editions_readonly(wim_path: &Path) -> Result<Vec<WimEdition>, String> {
    let mut file = fs::File::open(wim_path)
        .map_err(|e| format!("Falha ao abrir {}: {}", wim_path.display(), e))?;
    let file_len = file
        .metadata()
        .map_err(|e| format!("Falha ao ler tamanho de {}: {}", wim_path.display(), e))?
        .len();

    let tail_size: u64 = file_len.min(2 * 1024 * 1024);
    file.seek(SeekFrom::Start(file_len - tail_size))
        .map_err(|e| format!("Falha ao posicionar leitura do WIM: {}", e))?;

    let mut buf = Vec::with_capacity(usize::try_from(tail_size).unwrap_or(2 * 1024 * 1024));
    file.read_to_end(&mut buf)
        .map_err(|e| format!("Falha ao ler cabecalho XML do WIM: {}", e))?;

    let needle: [u8; 10] = [b'<', 0, b'W', 0, b'I', 0, b'M', 0, b'>', 0];
    let end_needle: [u8; 12] = [b'<', 0, b'/', 0, b'W', 0, b'I', 0, b'M', 0, b'>', 0];

    let start_pos = buf
        .windows(needle.len())
        .rposition(|w| w == needle)
        .ok_or_else(|| "Manifesto XML <WIM> nao encontrado no arquivo de imagem.".to_string())?;
    let end_rel = buf[start_pos..]
        .windows(end_needle.len())
        .position(|w| w == end_needle)
        .ok_or_else(|| "Fim do manifesto XML </WIM> nao encontrado.".to_string())?;

    let xml_slice = &buf[start_pos..start_pos + end_rel + end_needle.len()];
    let u16_words: Vec<u16> = xml_slice
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let xml_str = String::from_utf16_lossy(&u16_words);

    let mut editions = Vec::new();
    let mut cursor = 0usize;
    while let Some(img_start_rel) = xml_str[cursor..].find("<IMAGE INDEX=\"") {
        let img_start = cursor + img_start_rel;
        let Some(img_end_rel) = xml_str[img_start..].find("</IMAGE>") else {
            break;
        };
        let block = &xml_str[img_start..img_start + img_end_rel];
        let idx_str = block
            .strip_prefix("<IMAGE INDEX=\"")
            .and_then(|s| s.split('"').next())
            .unwrap_or("0");
        let index: u32 = idx_str.parse().unwrap_or(0);

        let name = extract_xml_tag(block, "NAME")
            .or_else(|| extract_xml_tag(block, "DISPLAYNAME"))
            .unwrap_or_else(|| format!("Edicao {}", index));
        let desc = extract_xml_tag(block, "DESCRIPTION")
            .or_else(|| extract_xml_tag(block, "DISPLAYDESCRIPTION"))
            .unwrap_or_default();
        let total_bytes: u64 = extract_xml_tag(block, "TOTALBYTES")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let size_gb = (total_bytes as f64) / (1024.0 * 1024.0 * 1024.0);

        if index > 0 {
            editions.push(WimEdition {
                index,
                name,
                description: desc,
                size_gb,
            });
        }
        cursor = img_start + img_end_rel + "</IMAGE>".len();
    }

    if editions.is_empty() {
        return Err("Nenhuma edicao encontrada no manifesto do WIM/ESD.".to_string());
    }
    Ok(editions)
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].trim().to_string())
}

pub fn inspect_iso_readonly(
    iso_path: &str,
    tracker: &Arc<Mutex<MountTracker>>,
) -> Result<IsoInspection, String> {
    let iso_meta = fs::metadata(iso_path)
        .map_err(|e| format!("ISO nao encontrada ou inacessivel: {}", e))?;
    let iso_size_gb = (iso_meta.len() as f64) / (1024.0 * 1024.0 * 1024.0);

    let drive = mount_iso_readonly(iso_path, tracker)?;
    let result = (|| -> Result<IsoInspection, String> {
        let drive_root = Path::new(&drive).join("");
        let wim_path = drive_root.join("sources").join("install.wim");
        let esd_path = drive_root.join("sources").join("install.esd");

        let (img_path, image_file_rel, is_esd) = if wim_path.exists() {
            (wim_path, r"sources\install.wim".to_string(), false)
        } else if esd_path.exists() {
            (esd_path, r"sources\install.esd".to_string(), true)
        } else {
            return Err("Arquivo install.wim ou install.esd nao encontrado na ISO.".to_string());
        };

        let editions = parse_wim_editions_readonly(&img_path)?;
        let sxs_dir = drive_root.join("sources").join("sxs");
        let has_sxs_netfx3 = sxs_dir.exists()
            && fs::read_dir(&sxs_dir)
                .map(|rd| {
                    rd.flatten().any(|e| {
                        e.file_name()
                            .to_string_lossy()
                            .to_ascii_lowercase()
                            .contains("netfx3")
                    })
                })
                .unwrap_or(false);

        let has_bios_boot = drive_root.join("boot").join("etfsboot.com").exists();
        let has_uefi_boot = drive_root
            .join("efi")
            .join("microsoft")
            .join("boot")
            .join("efisys.bin")
            .exists();

        Ok(IsoInspection {
            iso_path: iso_path.to_string(),
            iso_size_gb,
            image_file_rel,
            is_esd,
            has_sxs_netfx3,
            has_bios_boot,
            has_uefi_boot,
            editions,
        })
    })();

    let _ = dismount_iso(iso_path, tracker);
    result
}

pub fn build_custom_iso<F>(
    cfg: &BuildConfig,
    tracker: &Arc<Mutex<MountTracker>>,
    mut on_progress: F,
) -> Result<String, String>
where
    F: FnMut(f32, &str),
{
    if cfg.source_iso_path.trim().is_empty() || !Path::new(&cfg.source_iso_path).exists() {
        return Err("Selecione uma ISO original do Windows 11 valida.".to_string());
    }
    if cfg.work_dir.trim().is_empty() {
        return Err("Informe a pasta de trabalho.".to_string());
    }
    if cfg.output_iso_path.trim().is_empty() {
        return Err("Informe o local e nome da nova ISO.".to_string());
    }

    let oscdimg = find_oscdimg().ok_or_else(|| {
        "oscdimg.exe nao encontrado. Instale o Windows ADK (Ferramentas de Implantacao).".to_string()
    })?;

    let src_iso_canonical = Path::new(&cfg.source_iso_path);
    let out_iso_path = Path::new(&cfg.output_iso_path);
    if src_iso_canonical == out_iso_path {
        return Err("A nova ISO nao pode ter o mesmo caminho da ISO original.".to_string());
    }

    let work_path = Path::new(&cfg.work_dir);
    on_progress(0.05, "Preparando pasta de trabalho...");
    if work_path.exists() {
        // Limpa pasta de trabalho anterior antes de copiar da ISO original somente leitura
        fs::remove_dir_all(work_path)
            .map_err(|e| format!("Falha ao limpar pasta de trabalho {}: {}", work_path.display(), e))?;
    }
    fs::create_dir_all(work_path)
        .map_err(|e| format!("Falha ao criar pasta de trabalho {}: {}", work_path.display(), e))?;

    on_progress(0.10, "Montando ISO original (somente leitura)...");
    let drive = mount_iso_readonly(&cfg.source_iso_path, tracker)?;

    // Copia tudo da ISO montada para a pasta de trabalho usando robocopy (rapido e seguro)
    on_progress(0.18, "Copiando arquivos da ISO original para a pasta de trabalho...");
    let copy_res = (|| -> Result<(), String> {
        let drive_src = format!(r"{}\", drive);
        let (code, _out, err) = run_hidden(
            "robocopy.exe",
            &[
                &drive_src,
                &cfg.work_dir,
                "/E",
                "/COPY:DAT",
                "/R:2",
                "/W:2",
                "/NP",
                "/NFL",
                "/NDL",
            ],
        )?;
        // Robocopy retorna codigos 0..7 em caso de sucesso
        if code > 7 {
            return Err(format!("Falha ao copiar arquivos da ISO (robocopy codigo {}): {}", code, err));
        }
        // Remove atributo ReadOnly apenas na copia de trabalho
        let _ = run_hidden("attrib.exe", &["-R", "/S", "/D", &format!(r"{}\*", cfg.work_dir)]);
        Ok(())
    })();

    let _ = dismount_iso(&cfg.source_iso_path, tracker);
    copy_res?;

    let sources_dir = work_path.join("sources");
    let wim_path = sources_dir.join("install.wim");
    let esd_path = sources_dir.join("install.esd");

    let (active_img_path, active_is_esd) = if wim_path.exists() {
        (wim_path.clone(), false)
    } else if esd_path.exists() {
        (esd_path.clone(), true)
    } else {
        return Err("install.wim ou install.esd nao encontrado na copia de trabalho.".to_string());
    };

    // Verifica se precisa exportar edicao especifica ou converter para ESD
    let editions = parse_wim_editions_readonly(&active_img_path)?;
    let need_export = (cfg.keep_only_selected_edition && editions.len() > 1) || (cfg.compress_to_esd && !active_is_esd);

    if need_export {
        if !is_running_as_admin() {
            return Err("Exportar edicao especifica via DISM exige executar o PlumaISO como Administrador. Clique em 'Reiniciar como Admin' no topo.".to_string());
        }
        on_progress(
            0.38,
            if cfg.compress_to_esd {
                "Exportando edicao selecionada e compactando para ESD (pode levar alguns minutos)..."
            } else {
                "Exportando somente a edicao selecionada no install.wim..."
            },
        );

        let target_ext = if cfg.compress_to_esd { "esd" } else { "wim" };
        let compress_flag = if cfg.compress_to_esd { "/Compress:recovery" } else { "/Compress:max" };
        let temp_export = sources_dir.join(format!("install_export.{}", target_ext));
        if temp_export.exists() {
            let _ = fs::remove_file(&temp_export);
        }

        let (code, out, err) = run_hidden(
            "dism.exe",
            &[
                "/Export-Image",
                &format!("/SourceImageFile:{}", active_img_path.display()),
                &format!("/SourceIndex:{}", cfg.selected_edition_index),
                &format!("/DestinationImageFile:{}", temp_export.display()),
                compress_flag,
                "/CheckIntegrity",
            ],
        )?;
        if code != 0 || !temp_export.exists() {
            return Err(format!(
                "DISM /Export-Image falhou (codigo {}): {} {}",
                code,
                out.trim(),
                err.trim()
            ));
        }
        if wim_path.exists() {
            fs::remove_file(&wim_path).map_err(|e| format!("Falha ao remover install.wim antigo: {}", e))?;
        }
        if esd_path.exists() {
            fs::remove_file(&esd_path).map_err(|e| format!("Falha ao remover install.esd antigo: {}", e))?;
        }
        let final_img = sources_dir.join(format!("install.{}", target_ext));
        fs::rename(&temp_export, &final_img)
            .map_err(|e| format!("Falha ao renomear imagem exportada: {}", e))?;
    }

    // Cria pasta $OEM$\$$\Setup\Scripts e gera Instalar.ps1 + autounattend.xml
    on_progress(0.60, "Aplicando $OEM$, Instalar.ps1 e autounattend.xml...");
    let oem_scripts = sources_dir.join("$OEM$").join("$$").join("Setup").join("Scripts");
    fs::create_dir_all(&oem_scripts)
        .map_err(|e| format!("Falha ao criar pasta $OEM$: {}", e))?;

    // Copia pacotes NetFx3 offline da propria ISO para $OEM$\...\sxs se habilitado
    if cfg.is_opt_enabled("feat_netfx3") {
        let src_sxs = sources_dir.join("sxs");
        if src_sxs.exists() {
            let dst_sxs = oem_scripts.join("sxs");
            fs::create_dir_all(&dst_sxs)
                .map_err(|e| format!("Falha ao criar pasta sxs: {}", e))?;
            if let Ok(entries) = fs::read_dir(&src_sxs) {
                for entry in entries.flatten() {
                    let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    if fname.contains("netfx3") && fname.ends_with(".cab") {
                        let _ = fs::copy(entry.path(), dst_sxs.join(entry.file_name()));
                    }
                }
            }
        }
    }

    // Copia instaladores selecionados, GlarySoft.reg e pasta US da pasta de origem configurada
    if !cfg.installers_source_dir.trim().is_empty() {
        let inst_src = Path::new(&cfg.installers_source_dir);
        if inst_src.exists() {
            for inst in cfg.installers.iter().filter(|i| i.enabled) {
                let f_src = inst_src.join(inst.filename);
                if f_src.exists() {
                    let _ = fs::copy(&f_src, oem_scripts.join(inst.filename));
                }
                // DirectX precisa dos .cab/.dll auxiliares da mesma pasta
                if inst.id == "inst_dx" {
                    if let Ok(rd) = fs::read_dir(inst_src) {
                        for item in rd.flatten() {
                            let n = item.file_name().to_string_lossy().to_ascii_lowercase();
                            if n.ends_with(".cab") || n == "dsetup.dll" || n == "dsetup32.dll" {
                                let _ = fs::copy(item.path(), oem_scripts.join(item.file_name()));
                            }
                        }
                    }
                }
            }
            if cfg.is_opt_enabled("oem_glary_us") {
                let reg_src = inst_src.join("GlarySoft.reg");
                if reg_src.exists() {
                    let _ = fs::copy(&reg_src, oem_scripts.join("GlarySoft.reg"));
                }
                let us_src = inst_src.join("US");
                if us_src.exists() {
                    let us_dst = oem_scripts.join("US");
                    let _ = run_hidden(
                        "robocopy.exe",
                        &[
                            &us_src.to_string_lossy(),
                            &us_dst.to_string_lossy(),
                            "/E",
                            "/COPY:DAT",
                            "/R:1",
                            "/W:1",
                            "/NP",
                            "/NFL",
                            "/NDL",
                        ],
                    );
                }
            }
        }
    }

    // Escreve Instalar.ps1 e autounattend.xml
    let ps1_content = generate_instalar_ps1(cfg);
    fs::write(oem_scripts.join("Instalar.ps1"), ps1_content.as_bytes())
        .map_err(|e| format!("Falha ao gravar Instalar.ps1: {}", e))?;

    let xml_content = generate_autounattend_xml(cfg);
    fs::write(work_path.join("autounattend.xml"), xml_content.as_bytes())
        .map_err(|e| format!("Falha ao gravar autounattend.xml: {}", e))?;

    // Gera a nova ISO para arquivo temporario primeiro
    on_progress(0.75, "Gerando nova ISO bootavel (BIOS + UEFI) com oscdimg...");
    if let Some(parent) = out_iso_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Falha ao criar pasta de destino da ISO: {}", e))?;
    }
    let tmp_iso = out_iso_path.with_extension("tmp.iso");
    if tmp_iso.exists() {
        let _ = fs::remove_file(&tmp_iso);
    }

    let etfs = work_path.join("boot").join("etfsboot.com");
    let efisys = work_path.join("efi").join("microsoft").join("boot").join("efisys.bin");
    let bootdata = format!(
        "-bootdata:2#p0,e,b{}#pEF,e,b{}",
        etfs.display(),
        efisys.display()
    );

    let (osc_code, osc_out, osc_err) = run_hidden(
        &oscdimg.to_string_lossy(),
        &[
            "-m",
            "-o",
            "-u2",
            "-udfver102",
            "-lWIN11_PLUMA",
            &bootdata,
            &cfg.work_dir,
            &tmp_iso.to_string_lossy(),
        ],
    )?;

    if osc_code != 0 || !tmp_iso.exists() {
        if tmp_iso.exists() {
            let _ = fs::remove_file(&tmp_iso);
        }
        return Err(format!(
            "oscdimg falhou (codigo {}): {} {}",
            osc_code,
            osc_out.trim(),
            osc_err.trim()
        ));
    }

    // Validacao real da ISO gerada antes de mover para o caminho final
    on_progress(0.92, "Validando ISO gerada (boot, indices, $OEM$ e autounattend)...");
    let validation = validate_generated_iso(&tmp_iso.to_string_lossy(), tracker);
    if let Err(e) = validation {
        let _ = fs::remove_file(&tmp_iso);
        return Err(format!("ISO gerada falhou na validacao final: {}", e));
    }

    if out_iso_path.exists() {
        fs::remove_file(out_iso_path)
            .map_err(|e| format!("Falha ao substituir ISO anterior: {}", e))?;
    }
    fs::rename(&tmp_iso, out_iso_path)
        .map_err(|e| format!("Falha ao finalizar arquivo ISO: {}", e))?;

    let final_gb = fs::metadata(out_iso_path)
        .map(|m| (m.len() as f64) / (1024.0 * 1024.0 * 1024.0))
        .unwrap_or(0.0);

    on_progress(1.0, "Concluido!");
    Ok(format!(
        "ISO gerada e validada com sucesso: {} ({:.2} GB)",
        out_iso_path.display(),
        final_gb
    ))
}

fn validate_generated_iso(
    iso_path: &str,
    tracker: &Arc<Mutex<MountTracker>>,
) -> Result<(), String> {
    let size = fs::metadata(iso_path)
        .map_err(|e| format!("ISO ausente: {}", e))?
        .len();
    if size < 1024 * 1024 * 1024 {
        return Err(format!("Tamanho da ISO incoerente ({} bytes).", size));
    }

    let drive = mount_iso_readonly(iso_path, tracker)?;
    let check = (|| -> Result<(), String> {
        let root = Path::new(&drive).join("");
        let must_exist = [
            root.join("boot").join("etfsboot.com"),
            root.join("efi").join("microsoft").join("boot").join("efisys.bin"),
            root.join("autounattend.xml"),
            root.join("sources").join("$OEM$").join("$$").join("Setup").join("Scripts").join("Instalar.ps1"),
        ];
        for p in &must_exist {
            if !p.exists() {
                return Err(format!("Item obrigatorio ausente na ISO gerada: {}", p.display()));
            }
        }
        let wim = root.join("sources").join("install.wim");
        let esd = root.join("sources").join("install.esd");
        let img = if wim.exists() {
            wim
        } else if esd.exists() {
            esd
        } else {
            return Err("Imagem install.wim/install.esd ausente na ISO gerada.".to_string());
        };
        let eds = parse_wim_editions_readonly(&img)?;
        if eds.is_empty() {
            return Err("Nenhuma edicao encontrada na ISO gerada.".to_string());
        }
        Ok(())
    })();

    let _ = dismount_iso(iso_path, tracker);
    check
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Teste real com a ISO de 8.13 GB nos Downloads"]
    fn real_iso_inspect_and_build_readonly_test() {
        let user_profile = std::env::var("USERPROFILE").expect("USERPROFILE");
        let real_iso = format!(
            r"{}\Downloads\Windows11_Client_x64_pt-br_26300_9457.iso",
            user_profile
        );
        assert!(Path::new(&real_iso).exists(), "ISO real nao encontrada: {}", real_iso);

        let tracker = Arc::new(Mutex::new(MountTracker::default()));
        let info = inspect_iso_readonly(&real_iso, &tracker).expect("inspect_iso_readonly falhou");
        println!(
            "INSPECAO OK: {:.2} GB | {} | sxs={} | BIOS={} | UEFI={} | Edicoes={}",
            info.iso_size_gb,
            info.image_file_rel,
            info.has_sxs_netfx3,
            info.has_bios_boot,
            info.has_uefi_boot,
            info.editions.len()
        );
        for ed in &info.editions {
            println!("  [{}] {} ({:.2} GB)", ed.index, ed.name, ed.size_gb);
        }
        assert!(!info.editions.is_empty());
        assert!(info.has_bios_boot && info.has_uefi_boot);

        let mut cfg = BuildConfig::default();
        cfg.source_iso_path = real_iso.clone();
        cfg.work_dir = r"C:\PlumaISO_TestWork".to_string();
        cfg.output_iso_path = r"C:\PlumaISO_TestOut\Win11_PlumaISO_Test.iso".to_string();
        // Sem elevacao Admin, mantemos todas as edicoes no teste automatizado (DISM export requer Admin)
        if !is_running_as_admin() {
            cfg.keep_only_selected_edition = false;
        }
        if let Some(pro) = info.editions.iter().find(|e| e.name.eq_ignore_ascii_case("Windows 11 Pro")) {
            cfg.selected_edition_index = pro.index;
        }

        let res = build_custom_iso(&cfg, &tracker, |pct, msg| {
            println!("[{:.0}%] {}", pct * 100.0, msg);
        })
        .expect("build_custom_iso falhou");
        println!("BUILD RESULT: {}", res);

        if let Ok(mut g) = tracker.lock() {
            g.dismount_all();
        }
        assert!(Path::new(&cfg.output_iso_path).exists());
    }
}
