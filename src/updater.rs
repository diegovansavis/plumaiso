//! Atualização automática: reconhece sozinha, sem botão Depois.
//! Baixa só o executável novo, confere tamanho e SHA-256 e reabre.

use sha2::{Digest, Sha256};
use std::process::Command;
use std::sync::{Arc, Mutex};

pub const VERSION: &str = "1.0";
const MANIFEST_URL: &str =
    "https://github.com/diegovansavis/plumaiso/releases/latest/download/manifest.json";

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

pub type UpdateSlot = Arc<Mutex<Option<UpdateInfo>>>;

fn version_newer(new: &str, cur: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.trim().trim_start_matches('v').split('.').map(|p| p.parse().unwrap_or(0)).collect()
    };
    let (a, b) = (parse(new), parse(cur));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

fn curl(url: &str) -> Option<Vec<u8>> {
    let out = Command::new("curl.exe")
        .args(["-fsSL", "--max-time", "30", "-A", "PlumaISO-Updater", url])
        .output()
        .ok()?;
    if out.status.success() && !out.stdout.is_empty() {
        Some(out.stdout)
    } else {
        None
    }
}

fn json_str(text: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let i = text.find(&pat)? + pat.len();
    let rest = &text[i..];
    let start = rest.find('"')? + 1;
    let end = rest[start..].find('"')? + start;
    Some(rest[start..end].to_string())
}

fn json_u64(text: &str, key: &str) -> Option<u64> {
    let pat = format!("\"{key}\"");
    let i = text.find(&pat)? + pat.len();
    let rest = &text[i..];
    let digits: String = rest.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// Thread leve: confere ao abrir e a cada 60s; achando versão nova,
/// preenche o slot e a interface bloqueia com "Atualizar agora".
pub fn spawn_checker(slot: UpdateSlot, ctx: egui::Context) {
    std::thread::spawn(move || loop {
        if let Some(raw) = curl(MANIFEST_URL) {
            let text = String::from_utf8_lossy(&raw).into_owned();
            if let (Some(version), Some(url), Some(size), Some(sha256)) = (
                json_str(&text, "version"),
                json_str(&text, "url"),
                json_u64(&text, "size"),
                json_str(&text, "sha256"),
            ) {
                if version_newer(&version, VERSION)
                    && url.starts_with("https://github.com/diegovansavis/plumaiso/releases/download/")
                {
                    if let Ok(mut s) = slot.lock() {
                        *s = Some(UpdateInfo { version, url, size, sha256: sha256.to_lowercase() });
                    }
                    ctx.request_repaint();
                    return;
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(60));
    });
}

pub fn apply(info: &UpdateInfo) -> Result<(), String> {
    let bytes = curl(&info.url).ok_or("Não foi possível baixar a atualização. Confira a internet.")?;
    if bytes.len() as u64 != info.size {
        return Err("Tamanho da atualização não confere.".into());
    }
    if format!("{:x}", Sha256::digest(&bytes)) != info.sha256 {
        return Err("SHA-256 da atualização não confere.".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let new_path = exe.with_extension("exe.new");
    let old_path = exe.with_extension("exe.old");
    std::fs::write(&new_path, &bytes).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&old_path);
    std::fs::rename(&exe, &old_path).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::rename(&new_path, &exe) {
        let _ = std::fs::rename(&old_path, &exe);
        return Err(e.to_string());
    }
    Command::new(&exe).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::version_newer;
    #[test]
    fn versoes() {
        assert!(version_newer("1.1", "1.0"));
        assert!(!version_newer("1.0", "1.0"));
        assert!(!version_newer("1.0", "1.1"));
    }
}
