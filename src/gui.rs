//! Interface Windows do PlumaISO: escura executiva, botoes em pilula,
//! categorias a esquerda, lista no meio, detalhe e risco embaixo.
//! Bandeja ao minimizar, atualizacao bloqueante sem Depois, log so erros.

use crate::core::*;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const VERSAO_COMPLETA: &str = env!("CARGO_PKG_VERSION");
fn versao_curta() -> &'static str {
    VERSAO_COMPLETA.strip_suffix(".0").unwrap_or(VERSAO_COMPLETA)
}
const MANIFESTO: &str =
    "https://github.com/diegovansavis/plumaiso/releases/latest/download/manifest.json";

const ID_ISO: i32 = 100;
const ID_ABRIR_ISO: i32 = 101;
const ID_LER: i32 = 102;
const ID_INDICE: i32 = 103;
const ID_LISTA: i32 = 104;
const ID_MANTER: i32 = 105;
const ID_DESATIVAR: i32 = 106;
const ID_REMOVER: i32 = 107;
const ID_EXPORTAR: i32 = 108;
const ID_PRESET_SALVAR: i32 = 109;
const ID_PRESET_ABRIR: i32 = 110;
const ID_DRIVERS: i32 = 111;
const ID_ATUALIZACOES: i32 = 112;
const ID_OEM: i32 = 113;
const ID_SO_INDICE: i32 = 114;
const ID_DRIVERS_BOOT: i32 = 115;
const ID_SCRIPT: i32 = 116;
const ID_AUTOMATICA: i32 = 117;
const ID_USUARIO: i32 = 118;
const ID_LOG: i32 = 119;
const ID_CAT_BASE: i32 = 200;
const ID_ISO_MOD: i32 = 140;
const ID_ABRIR_MOD: i32 = 141;
const ID_COMPARAR: i32 = 142;
const ID_APLICAR_DIF: i32 = 143;
const ID_ATIVAR: i32 = 144;
const WM_LIDO: u32 = WM_APP + 1;
const WM_TRAY: u32 = WM_APP + 2;
const WM_ATUALIZACAO: u32 = WM_APP + 3;

struct Estado {
    plano: Plano,
    indices: Vec<Indice>,
    categoria: Categoria,
    iso: String,
    iso_modificada: String,
    ocupado: bool,
    foto_original: Option<Foto>,
    foto_modificada: Option<Foto>,
    diferencas: Vec<Diferenca>,
}

static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);
static JANELA: Mutex<isize> = Mutex::new(0);
static ATUALIZACAO_PENDENTE: Mutex<Option<Atualizacao>> = Mutex::new(None);
static ULTIMO_ERRO_ATUALIZACAO: Mutex<String> = Mutex::new(String::new());

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn pasta_dados() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    let p = PathBuf::from(base).join("PlumaISO");
    let _ = std::fs::create_dir_all(&p);
    p
}

fn log_erro(msg: &str) {
    // Log so de erros, com teto, sem caminho de ISO nem dado pessoal.
    let caminho = pasta_dados().join("log-erros.txt");
    let limpo: String = msg.chars().take(500).collect();
    let mut atual = std::fs::read_to_string(&caminho).unwrap_or_default();
    if atual.len() > 64_000 {
        atual = atual.split_off(atual.len() - 32_000);
    }
    atual.push_str(&format!("{limpo}\n"));
    let _ = std::fs::write(caminho, atual);
}

fn limpar_log_se_atualizou() {
    let marcador = pasta_dados().join("versao.txt");
    let anterior = std::fs::read_to_string(&marcador).unwrap_or_default();
    if anterior.trim() != VERSAO_COMPLETA {
        let _ = std::fs::remove_file(pasta_dados().join("log-erros.txt"));
        let _ = std::fs::write(marcador, VERSAO_COMPLETA);
    }
}

unsafe fn texto(hwnd: HWND) -> String {
    let n = GetWindowTextLengthW(hwnd);
    if n <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; n as usize + 1];
    let lido = GetWindowTextW(hwnd, &mut buf);
    String::from_utf16_lossy(&buf[..lido.max(0) as usize])
}

unsafe fn controle(hwnd: HWND, id: i32) -> HWND {
    GetDlgItem(Some(hwnd), id).unwrap_or_default()
}

unsafe fn definir(hwnd: HWND, id: i32, valor: &str) {
    let v = wide(valor);
    let _ = SetWindowTextW(controle(hwnd, id), PCWSTR(v.as_ptr()));
}

unsafe fn marcado(hwnd: HWND, id: i32) -> bool {
    SendMessageW(controle(hwnd, id), BM_GETCHECK, None, None).0 == BST_CHECKED.0 as isize
}

fn fonte(tamanho: i32, peso: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -tamanho * 96 / 72, 0, 0, 0, peso, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0,
            w!("Segoe UI"),
        )
    }
}

unsafe fn criar(
    pai: HWND, classe: PCWSTR, rotulo: &str, estilo: u32,
    x: i32, y: i32, wdt: i32, h: i32, id: i32,
) -> HWND {
    let v = wide(rotulo);
    let c = CreateWindowExW(
        WINDOW_EX_STYLE::default(), classe, PCWSTR(v.as_ptr()),
        WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | estilo),
        x, y, wdt, h, Some(pai),
        Some(HMENU(id as usize as *mut core::ffi::c_void)), None, None,
    )
    .unwrap_or_default();
    let _ = SendMessageW(c, WM_SETFONT, Some(WPARAM(fonte(11, 400).0 as usize)), Some(LPARAM(1)));
    c
}

unsafe fn botao(pai: HWND, rotulo: &str, x: i32, y: i32, wdt: i32, id: i32) {
    criar(pai, w!("BUTTON"), rotulo, BS_OWNERDRAW as u32, x, y, wdt, 40, id);
}

unsafe fn rotulo(pai: HWND, texto_: &str, x: i32, y: i32, wdt: i32, h: i32, id: i32) {
    criar(pai, w!("STATIC"), texto_, 0, x, y, wdt, h, id);
}

unsafe fn campo(pai: HWND, x: i32, y: i32, wdt: i32, id: i32) {
    criar(pai, w!("EDIT"), "", ES_AUTOHSCROLL as u32 | WS_BORDER.0, x, y, wdt, 34, id);
}

unsafe fn check(pai: HWND, texto_: &str, x: i32, y: i32, wdt: i32, id: i32, valor: bool) {
    let c = criar(pai, w!("BUTTON"), texto_, BS_AUTOCHECKBOX as u32, x, y, wdt, 28, id);
    let _ = SendMessageW(
        c, BM_SETCHECK,
        Some(WPARAM(if valor { BST_CHECKED.0 } else { BST_UNCHECKED.0 } as usize)), None,
    );
}

fn categorias() -> [Categoria; 7] {
    [
        Categoria::Aplicativo, Categoria::Recurso, Categoria::Capacidade,
        Categoria::Pacote, Categoria::Servico, Categoria::Ajuste, Categoria::Comparacao,
    ]
}

unsafe fn atualizar_lista(hwnd: HWND) {
    let lista = controle(hwnd, ID_LISTA);
    let _ = SendMessageW(lista, LB_RESETCONTENT, None, None);
    let estado = ESTADO.lock().unwrap();
    if let Some(e) = estado.as_ref() {
        if e.categoria == Categoria::Comparacao {
            for d in &e.diferencas {
                let v = wide(&format!("[{}] {} — original: {} | modificada: {}", d.tipo.rotulo(), d.nome, d.original, d.modificada));
                let _ = SendMessageW(lista, LB_ADDSTRING, None, Some(LPARAM(v.as_ptr() as isize)));
            }
            definir(hwnd, 130, &format!("{} diferença(s) entre a ISO original e a modificada. Clique em Aplicar diferenças para repetir na original.", e.diferencas.len()));
            return;
        }
        for item in e.plano.itens.iter().filter(|i| i.categoria == e.categoria) {
            let marca = match item.acao {
                Acao::Manter => "● Manter   ",
                Acao::Desativar => "◐ Desativar",
                Acao::Remover => "○ Remover  ",
                Acao::Ativar => "◑ Ativar   ",
            };
            let v = wide(&format!("{marca}  {}  [{}]", item.nome, item.estado));
            let _ = SendMessageW(lista, LB_ADDSTRING, None, Some(LPARAM(v.as_ptr() as isize)));
        }
        definir(hwnd, 130, &e.plano.resumo());
    }
}

unsafe fn detalhe_selecionado(hwnd: HWND) {
    let lista = controle(hwnd, ID_LISTA);
    let sel = SendMessageW(lista, LB_GETCURSEL, None, None).0;
    if sel < 0 {
        return;
    }
    let estado = ESTADO.lock().unwrap();
    if let Some(e) = estado.as_ref() {
        if e.categoria == Categoria::Comparacao {
            if let Some(d) = e.diferencas.get(sel as usize) {
                definir(hwnd, 131, &format!("[{}] {}\n{}: original = {} | modificada = {}\nAo aplicar: {}", d.tipo.rotulo(), d.nome, d.categoria.rotulo(), d.original, d.modificada, d.acao.rotulo()));
            }
            return;
        }
        let itens: Vec<&Item> = e.plano.itens.iter().filter(|i| i.categoria == e.categoria).collect();
        if let Some(item) = itens.get(sel as usize) {
            definir(
                hwnd, 131,
                &format!("{}\n{}\nRisco: {}", item.nome, item.detalhe, item.risco),
            );
        }
    }
}

unsafe fn aplicar_acao(hwnd: HWND, acao: Acao) {
    let lista = controle(hwnd, ID_LISTA);
    let sel = SendMessageW(lista, LB_GETCURSEL, None, None).0;
    if sel < 0 {
        return;
    }
    {
        let mut estado = ESTADO.lock().unwrap();
        if let Some(e) = estado.as_mut() {
            let categoria = e.categoria;
            let mut vistos = 0usize;
            for item in e.plano.itens.iter_mut().filter(|i| i.categoria == categoria) {
                if vistos == sel as usize {
                    if acao == Acao::Remover && !item.permite_remover {
                        definir(hwnd, 131, "Este item não pode ser removido com segurança; use Desativar.");
                        return;
                    }
                    item.acao = acao;
                    break;
                }
                vistos += 1;
            }
        }
    }
    atualizar_lista(hwnd);
    let _ = SendMessageW(lista, LB_SETCURSEL, Some(WPARAM(sel as usize)), None);
    detalhe_selecionado(hwnd);
}

fn ps(script: &str) -> Result<String, String> {
    let saida = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script])
        .output()
        .map_err(|e| e.to_string())?;
    let texto = String::from_utf8_lossy(&saida.stdout).to_string();
    if saida.status.success() {
        Ok(texto)
    } else {
        Err(format!("{}\n{}", texto, String::from_utf8_lossy(&saida.stderr)))
    }
}

fn parte_saida(saida: &str, nome: &str) -> String {
    let marca = format!("==={nome}===");
    let Some(inicio) = saida.find(&marca) else { return String::new() };
    let resto = &saida[inicio + marca.len()..];
    match resto.find("===") {
        Some(fim) => resto[..fim].to_string(),
        None => resto.to_string(),
    }
}

fn montar_iso(iso: &str) -> String {
    iso.replace('\'', "''")
}

/// Le so os indices (edicoes) da ISO, somente leitura.
fn ler_indices_iso(iso: &str) -> Result<Vec<Indice>, String> {
    let iso_esc = montar_iso(iso);
    let script = format!(
        r#"$ErrorActionPreference='Stop'
$img = Mount-DiskImage -ImagePath '{iso_esc}' -PassThru -Access ReadOnly
try {{
  $letra = ($img | Get-Volume).DriveLetter
  $arq = "$letra`:\sources\install.wim"
  if (-not (Test-Path $arq)) {{ $arq = "$letra`:\sources\install.esd" }}
  if (-not (Test-Path $arq)) {{ throw 'install.wim/esd nao encontrado' }}
  dism /Get-WimInfo /WimFile:$arq
}} finally {{ Dismount-DiskImage -ImagePath '{iso_esc}' | Out-Null }}
"#
    );
    let indices = ler_indices(&ps(&script)?);
    if indices.is_empty() {
        return Err("Não achei índices nessa ISO. Confira se é ISO do Windows.".into());
    }
    Ok(indices)
}

fn indice_preferido(indices: &[Indice]) -> u32 {
    indices
        .iter()
        .find(|i| i.nome.to_lowercase().contains("pro") && !i.nome.to_lowercase().contains("pro for"))
        .or_else(|| indices.first())
        .map(|i| i.numero)
        .unwrap_or(1)
}

/// Foto completa de uma ISO, somente leitura: a ISO nunca e alterada,
/// a imagem monta com /ReadOnly e os hives sao copiados antes de ler.
fn ler_foto(iso: &str) -> Result<Foto, String> {
    let indices = ler_indices_iso(iso)?;
    let indice = indice_preferido(&indices);
    let trabalho = pasta_dados().join("leitura");
    let mount = trabalho.join("mount");
    let hives = trabalho.join("hives");
    let _ = std::fs::create_dir_all(&mount);
    let _ = std::fs::create_dir_all(&hives);
    let iso_esc = montar_iso(iso);
    let mount_esc = mount.to_string_lossy().replace('\'', "''");
    let hives_esc = hives.to_string_lossy().replace('\'', "''");
    let mut sondas = String::new();
    for (rotulo, hive, caminho, valor) in sondas_registro() {
        sondas.push_str(&format!(
            "$v = (Get-ItemProperty 'HKLM:\\PlumaFoto{hive}\\{caminho}' -Name '{valor}' -ErrorAction SilentlyContinue).'{valor}'; if ($null -eq $v) {{ '{rotulo}|(sem valor)' }} else {{ \"{rotulo}|$v\" }}\n"
        ));
    }
    let script = format!(
        r#"$ErrorActionPreference='Stop'
$img = Mount-DiskImage -ImagePath '{iso_esc}' -PassThru -Access ReadOnly
try {{
  $letra = ($img | Get-Volume).DriveLetter
  $arq = "$letra`:\sources\install.wim"
  if (-not (Test-Path $arq)) {{ $arq = "$letra`:\sources\install.esd" }}
  Write-Output '===ARQUIVOS==='
  foreach ($rel in @('autounattend.xml','sources\autounattend.xml','sources\install.wim','sources\install.esd','sources\boot.wim')) {{
    $f = Join-Path "$letra`:\" $rel
    if (Test-Path $f) {{ "$rel ($([math]::Round((Get-Item $f).Length/1MB)) MB)" }}
  }}
  $oem = "$letra`:\sources\`$OEM`$"
  if (Test-Path $oem) {{
    Get-ChildItem $oem -Recurse -File | ForEach-Object {{ 'sources\$OEM$\' + $_.FullName.Substring($oem.Length + 1) }}
  }}
  dism /Mount-Image /ImageFile:$arq /Index:{indice} /MountDir:'{mount_esc}' /ReadOnly | Out-Null
  if ($LASTEXITCODE -ne 0) {{ throw "Montar imagem somente leitura falhou ($LASTEXITCODE)" }}
  try {{
    Write-Output '===APPS==='
    dism /Image:'{mount_esc}' /Get-ProvisionedAppxPackages
    Write-Output '===RECURSOS==='
    dism /Image:'{mount_esc}' /Get-Features
    Write-Output '===CAPACIDADES==='
    dism /Image:'{mount_esc}' /Get-Capabilities
    Write-Output '===PACOTES==='
    dism /Image:'{mount_esc}' /Get-Packages
    Copy-Item '{mount_esc}\Windows\System32\config\SYSTEM' '{hives_esc}\SYSTEM' -Force
    Copy-Item '{mount_esc}\Windows\System32\config\SOFTWARE' '{hives_esc}\SOFTWARE' -Force
    Copy-Item '{mount_esc}\Users\Default\NTUSER.DAT' '{hives_esc}\DEFAULT' -Force
    reg load HKLM\PlumaFotoSYSTEM '{hives_esc}\SYSTEM' | Out-Null
    reg load HKLM\PlumaFotoSOFTWARE '{hives_esc}\SOFTWARE' | Out-Null
    reg load HKLM\PlumaFotoDEFAULT '{hives_esc}\DEFAULT' | Out-Null
    try {{
      Write-Output '===SERVICOS==='
      Get-ChildItem 'HKLM:\PlumaFotoSYSTEM\ControlSet001\Services' | ForEach-Object {{
        $p = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue
        if ($null -ne $p.Start) {{ "$($_.PSChildName)|$($p.Start)|$($p.DisplayName)" }}
      }}
      Write-Output '===REGISTRO==='
{sondas}    }} finally {{
      reg unload HKLM\PlumaFotoDEFAULT 2>$null | Out-Null
      reg unload HKLM\PlumaFotoSOFTWARE 2>$null | Out-Null
      reg unload HKLM\PlumaFotoSYSTEM 2>$null | Out-Null
      Remove-Item '{hives_esc}\SYSTEM','{hives_esc}\SOFTWARE','{hives_esc}\DEFAULT' -Force -ErrorAction SilentlyContinue
    }}
  }} finally {{ dism /Unmount-Image /MountDir:'{mount_esc}' /Discard | Out-Null }}
}} finally {{ Dismount-DiskImage -ImagePath '{iso_esc}' | Out-Null }}
"#
    );
    let saida = ps(&script)?;
    let mut itens = Vec::new();
    itens.extend(ler_apps(&parte_saida(&saida, "APPS")));
    itens.extend(ler_recursos(&parte_saida(&saida, "RECURSOS")));
    itens.extend(ler_capacidades(&parte_saida(&saida, "CAPACIDADES")));
    itens.extend(ler_pacotes(&parte_saida(&saida, "PACOTES")));
    itens.extend(ler_servicos(&parte_saida(&saida, "SERVICOS")));
    itens.extend(ajustes_padrao());
    Ok(Foto {
        indices,
        itens,
        arquivos: ler_arquivos(&parte_saida(&saida, "ARQUIVOS")),
        registro: ler_registro(&parte_saida(&saida, "REGISTRO")),
    })
}

unsafe fn coletar_plano(hwnd: HWND) {
    let mut estado = ESTADO.lock().unwrap();
    if let Some(e) = estado.as_mut() {
        e.iso = texto(controle(hwnd, ID_ISO));
        e.iso_modificada = texto(controle(hwnd, ID_ISO_MOD));
        e.plano.pasta_drivers = texto(controle(hwnd, ID_DRIVERS));
        e.plano.pasta_atualizacoes = texto(controle(hwnd, ID_ATUALIZACOES));
        e.plano.pasta_oem = texto(controle(hwnd, ID_OEM));
        e.plano.manter_so_indice = marcado(hwnd, ID_SO_INDICE);
        e.plano.drivers_no_boot = marcado(hwnd, ID_DRIVERS_BOOT);
        e.plano.usar_script_diego = marcado(hwnd, ID_SCRIPT);
        e.plano.automatica.ativa = marcado(hwnd, ID_AUTOMATICA);
        e.plano.automatica.usuario_local = texto(controle(hwnd, ID_USUARIO));
        let combo = controle(hwnd, ID_INDICE);
        let sel = SendMessageW(combo, CB_GETCURSEL, None, None).0;
        if sel >= 0 {
            if let Some(ind) = e.indices.get(sel as usize) {
                e.plano.indice = ind.numero;
            }
        }
    }
}

unsafe fn escolher_arquivo(hwnd: HWND, filtro: &str, salvar: bool) -> Option<String> {
    let mut arquivo = vec![0u16; 4096];
    let filtro_w = wide(filtro);
    let titulo = wide(if salvar { "Salvar" } else { "Abrir" });
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: PCWSTR(filtro_w.as_ptr()),
        lpstrFile: PWSTR(arquivo.as_mut_ptr()),
        nMaxFile: arquivo.len() as u32,
        lpstrTitle: PCWSTR(titulo.as_ptr()),
        Flags: OFN_PATHMUSTEXIST | if salvar { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST },
        ..Default::default()
    };
    let ok = if salvar { GetSaveFileNameW(&mut ofn) } else { GetOpenFileNameW(&mut ofn) };
    if ok.as_bool() {
        let fim = arquivo.iter().position(|&c| c == 0).unwrap_or(arquivo.len());
        Some(String::from_utf16_lossy(&arquivo[..fim]))
    } else {
        None
    }
}

unsafe fn aviso(hwnd: HWND, titulo: &str, msg: &str) {
    let t = wide(titulo);
    let m = wide(msg);
    let _ = MessageBoxW(Some(hwnd), PCWSTR(m.as_ptr()), PCWSTR(t.as_ptr()), MB_OK | MB_ICONINFORMATION);
}

unsafe fn exportar(hwnd: HWND) {
    coletar_plano(hwnd);
    let (plano, iso) = {
        let estado = ESTADO.lock().unwrap();
        match estado.as_ref() {
            Some(e) => (e.plano.clone(), e.iso.clone()),
            None => return,
        }
    };
    if iso.trim().is_empty() || !std::path::Path::new(&iso).exists() {
        aviso(hwnd, "PlumaISO", "Escolha primeiro a ISO original do Windows.");
        return;
    }
    let Some(destino) = escolher_arquivo(hwnd, "ISO do Windows\0*.iso\0", true) else { return };
    let destino = if destino.to_lowercase().ends_with(".iso") { destino } else { format!("{destino}.iso") };
    let pasta = pasta_dados().join("exportacao");
    let _ = std::fs::create_dir_all(&pasta);
    let trabalho = pasta.join("trabalho");
    let script = script_exportacao(&plano, &iso, &destino, &trabalho.to_string_lossy());
    let _ = std::fs::write(pasta.join("exportar.ps1"), &script);
    if plano.usar_script_diego {
        let _ = std::fs::write(pasta.join("Instalar.ps1"), include_str!("../Assets/Instalar.ps1"));
    }
    if plano.automatica.ativa {
        let _ = std::fs::write(
            pasta.join("autounattend.xml"),
            autounattend(&plano.automatica, plano.usar_script_diego || !plano.pasta_oem.trim().is_empty()),
        );
    }
    definir(hwnd, 130, "Exportando ISO nova... isso demora. A ISO original não é alterada.");
    let janela = hwnd.0 as isize;
    std::thread::spawn(move || {
        let caminho = pasta.join("exportar.ps1");
        let resultado = Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", &caminho.to_string_lossy()])
            .output();
        let msg = match resultado {
            Ok(s) if s.status.success() => format!("ISO nova pronta:\n{destino}"),
            Ok(s) => {
                let erro = String::from_utf8_lossy(&s.stderr).to_string();
                log_erro(&format!("Exportacao falhou: {}", erro.chars().take(300).collect::<String>()));
                "A exportação falhou. Veja o log de erros e confira espaço livre no disco (precisa de uns 30 GB).".to_string()
            }
            Err(e) => {
                log_erro(&format!("Exportacao nao iniciou: {e}"));
                "Não consegui iniciar a exportação.".to_string()
            }
        };
        unsafe {
            let hwnd = HWND(janela as *mut core::ffi::c_void);
            definir(hwnd, 130, &msg);
            aviso(hwnd, "PlumaISO", &msg);
        }
    });
}

fn registrar_erro_atualizacao(msg: &str) {
    // Falha de checagem nao some em silencio, mas tambem nao repete a
    // mesma linha no log a cada 30 segundos.
    let mut ultimo = ULTIMO_ERRO_ATUALIZACAO.lock().unwrap();
    if *ultimo != msg {
        *ultimo = msg.to_string();
        drop(ultimo);
        log_erro(&format!("Atualizacao: {msg}"));
    }
}

fn buscar_manifesto() -> Result<Atualizacao, String> {
    // A 1.0 montava a URL concatenando texto dentro do PowerShell sem
    // parenteses: o "+" virava argumento solto, o comando falhava e o
    // erro era engolido, entao o aviso nunca aparecia. Agora quem busca
    // e o curl.exe do proprio Windows, com cada argumento separado, sem
    // shell no meio; o manifesto e lido como JSON de verdade.
    let carimbo = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let url = format!("{MANIFESTO}?check={carimbo}");
    let saida = Command::new("curl.exe")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--max-time",
            "15",
            "-H",
            "Cache-Control: no-cache",
            "-H",
            "User-Agent: PlumaISO",
            &url,
        ])
        .output()
        .map_err(|e| format!("nao consegui iniciar a checagem: {e}"))?;
    if !saida.status.success() {
        let detalhe = String::from_utf8_lossy(&saida.stderr).trim().to_string();
        return Err(if detalhe.is_empty() {
            format!("checagem falhou ({})", saida.status)
        } else {
            format!("checagem falhou: {detalhe}")
        });
    }
    ler_manifesto_atualizacao(&String::from_utf8_lossy(&saida.stdout))
}

fn verificar_atualizacao(hwnd: HWND) {
    let janela = hwnd.0 as isize;
    std::thread::spawn(move || loop {
        match buscar_manifesto() {
            Ok(manifesto) => {
                if versao_mais_nova(VERSAO_COMPLETA, &manifesto.version) {
                    *ATUALIZACAO_PENDENTE.lock().unwrap() = Some(manifesto);
                    // O aviso abre na janela principal (thread da tela),
                    // nao numa thread escondida atras do programa.
                    unsafe {
                        let _ = PostMessageW(
                            Some(HWND(janela as *mut core::ffi::c_void)),
                            WM_ATUALIZACAO,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                    return;
                }
            }
            Err(erro) => registrar_erro_atualizacao(&erro),
        }
        std::thread::sleep(std::time::Duration::from_secs(30));
    });
}

unsafe fn mostrar_atualizacao(hwnd: HWND) {
    let Some(manifesto) = ATUALIZACAO_PENDENTE.lock().unwrap().take() else {
        return;
    };
    // Se estava minimizado na bandeja, volta para a frente: aviso de
    // atualizacao nao fica escondido.
    bandeja(hwnd, false);
    let _ = ShowWindow(hwnd, SW_RESTORE);
    let _ = SetForegroundWindow(hwnd);
    let titulo = wide("Atualização do PlumaISO");
    let msg = wide(&format!(
        "Versão {} disponível.\n\n{}\n\nClique em OK para atualizar agora. O PlumaISO fecha, troca só o arquivo novo e reabre sozinho na versão nova.",
        manifesto.version, manifesto.notes.trim()
    ));
    // Sem Cancelar e sem Depois: o unico caminho e atualizar agora.
    let _ = MessageBoxW(
        Some(hwnd),
        PCWSTR(msg.as_ptr()),
        PCWSTR(titulo.as_ptr()),
        MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND,
    );
    definir(hwnd, 130, "Baixando a atualização e conferindo o arquivo novo...");
    match atualizar() {
        Ok(()) => {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        Err(erro) => {
            registrar_erro_atualizacao(&erro);
            let titulo = wide("Atualização do PlumaISO");
            let msg = wide(&format!(
                "Não consegui atualizar agora: {erro}\n\nConfira a internet e abra o PlumaISO de novo para tentar outra vez. O programa vai fechar sem atualizar."
            ));
            let _ = MessageBoxW(
                Some(hwnd),
                PCWSTR(msg.as_ptr()),
                PCWSTR(titulo.as_ptr()),
                MB_OK | MB_ICONWARNING | MB_SETFOREGROUND,
            );
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

fn atualizar() -> Result<(), String> {
    // Baixa so arquivos novos do manifesto, confere tamanho e SHA-256
    // antes de fechar; a troca espera este processo sair, guarda copia
    // do exe atual e restaura se a troca falhar, reabrindo o programa.
    let pasta = pasta_dados().join("atualizacao");
    std::fs::create_dir_all(&pasta).map_err(|e| e.to_string())?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let pid = std::process::id();
    let carimbo = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let script = format!(
        r#"$ErrorActionPreference='Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$hdr = @{{'Cache-Control'='no-cache'; 'User-Agent'='PlumaISO'}}
$manifestUrl = '{MANIFESTO}?check={carimbo}'
$m = $null
for ($i = 1; $i -le 3 -and $null -eq $m; $i++) {{
  try {{ $m = Invoke-RestMethod -Uri $manifestUrl -Headers $hdr -TimeoutSec 20 }} catch {{ if ($i -eq 3) {{ throw }}; Start-Sleep -Milliseconds 800 }}
}}
foreach ($f in $m.files) {{
  $dst = Join-Path '{pasta}' $f.name
  $ok = $false
  for ($i = 1; $i -le 3 -and -not $ok; $i++) {{
    try {{
      Invoke-WebRequest -Uri $f.url -OutFile $dst -Headers $hdr -UseBasicParsing -TimeoutSec 60
      if ((Get-Item $dst).Length -ne [int64]$f.size) {{ throw 'tamanho nao conferiu' }}
      if ((Get-FileHash $dst -Algorithm SHA256).Hash.ToLower() -ne ([string]$f.sha256).ToLower()) {{ throw 'integridade nao conferiu' }}
      $ok = $true
    }} catch {{ if ($i -eq 3) {{ throw }}; Start-Sleep -Milliseconds 800 }}
  }}
}}
"#,
        pasta = pasta.to_string_lossy().replace('\'', "''"),
    );
    ps(&script)?;
    let troca = format!(
        r#"$ErrorActionPreference='Stop'
$exe = '{exe}'
$novo = Join-Path '{pasta}' 'plumaiso.exe'
$reserva = Join-Path '{pasta}' 'plumaiso-anterior.exe'
$log = Join-Path '{dados}' 'log-erros.txt'
try {{ Wait-Process -Id {pid} -Timeout 30 -ErrorAction SilentlyContinue }} catch {{}}
try {{
  Copy-Item $exe $reserva -Force
  $trocado = $false
  for ($i = 1; $i -le 20 -and -not $trocado; $i++) {{
    try {{ Copy-Item $novo $exe -Force; $trocado = $true }} catch {{ Start-Sleep -Milliseconds 500 }}
  }}
  if (-not $trocado) {{ throw 'nao consegui trocar o executavel' }}
}} catch {{
  try {{ Add-Content -LiteralPath $log -Value ("Atualizacao: " + $_.Exception.Message) }} catch {{}}
  try {{ if (Test-Path $reserva) {{ Copy-Item $reserva $exe -Force }} }} catch {{}}
}}
Start-Process $exe
"#,
        pasta = pasta.to_string_lossy().replace('\'', "''"),
        dados = pasta_dados().to_string_lossy().replace('\'', "''"),
        exe = exe.to_string_lossy().replace('\'', "''"),
    );
    let caminho = pasta.join("trocar.ps1");
    std::fs::write(&caminho, troca).map_err(|e| e.to_string())?;
    Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File", &caminho.to_string_lossy()])
        .spawn()
        .map_err(|e| format!("nao consegui iniciar a troca do arquivo: {e}"))?;
    Ok(())
}

unsafe fn comparar_isos(hwnd: HWND) {
    coletar_plano(hwnd);
    let (iso, iso_mod) = {
        let mut estado = ESTADO.lock().unwrap();
        match estado.as_mut() {
            Some(e) if !e.ocupado => {
                e.ocupado = true;
                (e.iso.clone(), e.iso_modificada.clone())
            }
            _ => return,
        }
    };
    if iso.trim().is_empty() || iso_mod.trim().is_empty() {
        if let Some(e) = ESTADO.lock().unwrap().as_mut() { e.ocupado = false; }
        aviso(hwnd, "PlumaISO", "Escolha a ISO original e a ISO modificada primeiro.");
        return;
    }
    definir(hwnd, 130, "Lendo a ISO original primeiro (somente leitura), depois a modificada...");
    let janela = hwnd.0 as isize;
    std::thread::spawn(move || {
        let resultado = (|| -> Result<(Foto, Foto, Vec<Diferenca>), String> {
            let original = ler_foto(&iso)?;
            let modificada = ler_foto(&iso_mod)?;
            let difs = comparar(&original, &modificada);
            Ok((original, modificada, difs))
        })();
        let mut estado = ESTADO.lock().unwrap();
        if let Some(e) = estado.as_mut() {
            e.ocupado = false;
            match resultado {
                Ok((original, modificada, difs)) => {
                    e.indices = original.indices.clone();
                    e.plano.indice = indice_preferido(&original.indices);
                    e.foto_original = Some(original);
                    e.foto_modificada = Some(modificada);
                    e.diferencas = difs;
                    e.categoria = Categoria::Comparacao;
                }
                Err(erro) => log_erro(&format!("Comparacao falhou: {}", erro.chars().take(300).collect::<String>())),
            }
        }
        drop(estado);
        unsafe {
            let _ = PostMessageW(Some(HWND(janela as *mut core::ffi::c_void)), WM_LIDO, WPARAM(1), LPARAM(0));
        }
    });
}

unsafe fn aplicar_diferencas_gui(hwnd: HWND) {
    let ok = {
        let mut estado = ESTADO.lock().unwrap();
        match estado.as_mut() {
            Some(e) => match (&e.foto_original, &e.foto_modificada) {
                (Some(original), Some(modificada)) => {
                    let difs = e.diferencas.clone();
                    aplicar_diferencas(&mut e.plano, original, modificada, &difs);
                    e.categoria = Categoria::Aplicativo;
                    true
                }
                _ => false,
            },
            None => false,
        }
    };
    if !ok {
        aviso(hwnd, "PlumaISO", "Compare as ISOs primeiro, depois aplique as diferenças.");
        return;
    }
    // Reflete OEM/automatica detectados nas caixas da tela.
    let (script, automatica, so_indice) = {
        let estado = ESTADO.lock().unwrap();
        estado.as_ref().map(|e| (e.plano.usar_script_diego, e.plano.automatica.ativa, e.plano.manter_so_indice)).unwrap_or((false, false, true))
    };
    for (id, valor) in [(ID_SCRIPT, script), (ID_AUTOMATICA, automatica), (ID_SO_INDICE, so_indice)] {
        let _ = SendMessageW(controle(hwnd, id), BM_SETCHECK, Some(WPARAM(if valor { BST_CHECKED.0 } else { BST_UNCHECKED.0 } as usize)), None);
    }
    atualizar_lista(hwnd);
    definir(hwnd, 131, "Diferenças aplicadas no plano da ISO original. Confira as categorias e clique em Exportar ISO nova quando quiser gerar.");
}

unsafe fn bandeja(hwnd: HWND, adicionar: bool) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: LoadIconW(
            Some(GetModuleHandleW(None).unwrap_or_default().into()),
            PCWSTR(1usize as *const u16),
        )
        .unwrap_or_default(),
        ..Default::default()
    };
    let dica = wide("PlumaISO");
    nid.szTip[..dica.len().min(127)].copy_from_slice(&dica[..dica.len().min(127)]);
    let _ = Shell_NotifyIconW(if adicionar { NIM_ADD } else { NIM_DELETE }, &nid);
}

unsafe extern "system" fn proc_janela(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            *JANELA.lock().unwrap() = hwnd.0 as isize;
            *ESTADO.lock().unwrap() = Some(Estado {
                plano: Plano { itens: ajustes_padrao(), ..Plano::default() },
                indices: Vec::new(),
                categoria: Categoria::Aplicativo,
                iso: String::new(),
                iso_modificada: String::new(),
                ocupado: false,
                foto_original: None,
                foto_modificada: None,
                diferencas: Vec::new(),
            });
            rotulo(hwnd, &format!("PlumaISO  v{}", versao_curta()), 24, 14, 300, 34, 120);
            let titulo = controle(hwnd, 120);
            let _ = SendMessageW(titulo, WM_SETFONT, Some(WPARAM(fonte(20, 700).0 as usize)), Some(LPARAM(1)));
            rotulo(hwnd, "ISO original do Windows (nunca é alterada):", 24, 54, 500, 24, 121);
            campo(hwnd, 24, 80, 700, ID_ISO);
            botao(hwnd, "Abrir ISO", 736, 76, 150, ID_ABRIR_ISO);
            botao(hwnd, "Ler imagem", 898, 76, 170, ID_LER);
            rotulo(hwnd, "ISO modificada (para comparar, também nunca é alterada):", 24, 118, 560, 24, 127);
            campo(hwnd, 24, 142, 700, ID_ISO_MOD);
            botao(hwnd, "Abrir modificada", 736, 138, 150, ID_ABRIR_MOD);
            botao(hwnd, "Comparar ISOs", 898, 138, 170, ID_COMPARAR);
            rotulo(hwnd, "Índice (edição):", 24, 188, 160, 24, 122);
            criar(hwnd, w!("COMBOBOX"), "", CBS_DROPDOWNLIST as u32 | WS_VSCROLL.0, 190, 184, 420, 300, ID_INDICE);
            check(hwnd, "Só este índice na ISO nova", 630, 188, 260, ID_SO_INDICE, true);
            for (i, cat) in categorias().iter().enumerate() {
                botao(hwnd, cat.rotulo(), 24, 224 + i as i32 * 46, 190, ID_CAT_BASE + i as i32);
            }
            criar(hwnd, w!("LISTBOX"), "", LBS_NOTIFY as u32 | WS_VSCROLL.0 | WS_BORDER.0, 230, 224, 838, 240, ID_LISTA);
            botao(hwnd, "Manter", 230, 476, 130, ID_MANTER);
            botao(hwnd, "Desativar", 368, 476, 130, ID_DESATIVAR);
            botao(hwnd, "Remover", 506, 476, 130, ID_REMOVER);
            botao(hwnd, "Ativar", 644, 476, 130, ID_ATIVAR);
            botao(hwnd, "Aplicar diferenças", 782, 476, 286, ID_APLICAR_DIF);
            rotulo(hwnd, "", 230, 526, 838, 64, 131);
            rotulo(hwnd, "Drivers (.inf, pasta):", 24, 604, 190, 24, 124);
            campo(hwnd, 220, 600, 470, ID_DRIVERS);
            check(hwnd, "Drivers também no boot", 706, 604, 250, ID_DRIVERS_BOOT, true);
            rotulo(hwnd, "Atualizações (.msu/.cab):", 24, 644, 190, 24, 125);
            campo(hwnd, 220, 640, 470, ID_ATUALIZACOES);
            check(hwnd, "Programas do Diego (OEM)", 706, 644, 280, ID_SCRIPT, true);
            rotulo(hwnd, "Pasta OEM extra:", 24, 684, 190, 24, 126);
            campo(hwnd, 220, 680, 470, ID_OEM);
            check(hwnd, "Instalação automática", 706, 684, 220, ID_AUTOMATICA, false);
            campo(hwnd, 930, 680, 138, ID_USUARIO);
            definir(hwnd, ID_USUARIO, "");
            rotulo(hwnd, "", 24, 724, 700, 40, 130);
            botao(hwnd, "Salvar preset", 736, 720, 150, ID_PRESET_SALVAR);
            botao(hwnd, "Abrir preset", 898, 720, 170, ID_PRESET_ABRIR);
            botao(hwnd, "Exportar ISO nova", 24, 224 + 7 * 46, 190, ID_EXPORTAR);
            botao(hwnd, "Log de erros", 24, 720, 150, ID_LOG);
            atualizar_lista(hwnd);
            definir(hwnd, 130, "Abra a ISO original e a modificada e clique em Comparar ISOs. Nada dentro das ISOs é alterado.");
            verificar_atualizacao(hwnd);
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wp.0 & 0xffff) as i32;
            let aviso_code = ((wp.0 >> 16) & 0xffff) as u32;
            match id {
                ID_ABRIR_ISO => {
                    if let Some(caminho) = escolher_arquivo(hwnd, "ISO do Windows\0*.iso\0", false) {
                        definir(hwnd, ID_ISO, &caminho);
                    }
                }
                ID_LER => {
                    coletar_plano(hwnd);
                    let iso = {
                        let mut estado = ESTADO.lock().unwrap();
                        match estado.as_mut() {
                            Some(e) if !e.ocupado => {
                                e.ocupado = true;
                                e.iso.clone()
                            }
                            _ => return LRESULT(0),
                        }
                    };
                    if iso.trim().is_empty() {
                        if let Some(e) = ESTADO.lock().unwrap().as_mut() { e.ocupado = false; }
                        aviso(hwnd, "PlumaISO", "Escolha a ISO original primeiro.");
                        return LRESULT(0);
                    }
                    definir(hwnd, 130, "Lendo a imagem com o DISM... pode demorar alguns minutos.");
                    let janela = hwnd.0 as isize;
                    std::thread::spawn(move || {
                        let resultado = ler_foto(&iso);
                        let mut estado = ESTADO.lock().unwrap();
                        if let Some(e) = estado.as_mut() {
                            e.ocupado = false;
                            match resultado {
                                Ok(foto) => {
                                    e.indices = foto.indices.clone();
                                    e.plano.indice = indice_preferido(&foto.indices);
                                    let itens = foto.itens.clone();
                                    e.foto_original = Some(foto);
                                    // Preserva escolhas ja feitas pelo nome.
                                    let antigas: std::collections::HashMap<String, Acao> =
                                        e.plano.itens.iter().map(|i| (i.nome.clone(), i.acao)).collect();
                                    e.plano.itens = itens;
                                    for item in e.plano.itens.iter_mut() {
                                        if let Some(a) = antigas.get(&item.nome) {
                                            item.acao = *a;
                                        }
                                    }
                                }
                                Err(erro) => log_erro(&format!("Leitura falhou: {}", erro.chars().take(300).collect::<String>())),
                            }
                        }
                        drop(estado);
                        unsafe {
                            let _ = PostMessageW(Some(HWND(janela as *mut core::ffi::c_void)), WM_LIDO, WPARAM(0), LPARAM(0));
                        }
                    });
                }
                ID_ABRIR_MOD => {
                    if let Some(caminho) = escolher_arquivo(hwnd, "ISO do Windows\0*.iso\0", false) {
                        definir(hwnd, ID_ISO_MOD, &caminho);
                    }
                }
                ID_COMPARAR => comparar_isos(hwnd),
                ID_APLICAR_DIF => aplicar_diferencas_gui(hwnd),
                ID_ATIVAR => aplicar_acao(hwnd, Acao::Ativar),
                ID_MANTER => aplicar_acao(hwnd, Acao::Manter),
                ID_DESATIVAR => aplicar_acao(hwnd, Acao::Desativar),
                ID_REMOVER => aplicar_acao(hwnd, Acao::Remover),
                ID_EXPORTAR => exportar(hwnd),
                ID_PRESET_SALVAR => {
                    coletar_plano(hwnd);
                    if let Some(caminho) = escolher_arquivo(hwnd, "Preset PlumaISO\0*.json\0", true) {
                        let estado = ESTADO.lock().unwrap();
                        if let Some(e) = estado.as_ref() {
                            if let Ok(json) = serde_json::to_string_pretty(&e.plano) {
                                let _ = std::fs::write(&caminho, json);
                                definir(hwnd, 130, "Preset salvo.");
                            }
                        }
                    }
                }
                ID_PRESET_ABRIR => {
                    if let Some(caminho) = escolher_arquivo(hwnd, "Preset PlumaISO\0*.json\0", false) {
                        match std::fs::read_to_string(&caminho)
                            .ok()
                            .and_then(|t| serde_json::from_str::<Plano>(&t).ok())
                        {
                            Some(plano) => {
                                if let Some(e) = ESTADO.lock().unwrap().as_mut() {
                                    e.plano = plano;
                                }
                                atualizar_lista(hwnd);
                                definir(hwnd, 130, "Preset aberto.");
                            }
                            None => aviso(hwnd, "PlumaISO", "Preset inválido."),
                        }
                    }
                }
                ID_LOG => {
                    let caminho = pasta_dados().join("log-erros.txt");
                    if !caminho.exists() {
                        let _ = std::fs::write(&caminho, "Sem erros registrados.\n");
                    }
                    let _ = Command::new("notepad.exe").arg(caminho).spawn();
                }
                ID_LISTA => {
                    if aviso_code == LBN_DBLCLK {
                        let lista = controle(hwnd, ID_LISTA);
                        let sel = SendMessageW(lista, LB_GETCURSEL, None, None).0;
                        if sel >= 0 {
                            let proxima = {
                                let estado = ESTADO.lock().unwrap();
                                estado.as_ref().and_then(|e| {
                                    e.plano.itens.iter()
                                        .filter(|i| i.categoria == e.categoria)
                                        .nth(sel as usize)
                                        .map(|i| i.acao.proxima(i.permite_remover))
                                })
                            };
                            if let Some(a) = proxima {
                                aplicar_acao(hwnd, a);
                            }
                        }
                    } else {
                        detalhe_selecionado(hwnd);
                    }
                }
                _ if (ID_CAT_BASE..ID_CAT_BASE + 7).contains(&id) => {
                    if let Some(e) = ESTADO.lock().unwrap().as_mut() {
                        e.categoria = categorias()[(id - ID_CAT_BASE) as usize];
                    }
                    atualizar_lista(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_ATUALIZACAO => {
            mostrar_atualizacao(hwnd);
            LRESULT(0)
        }
        WM_LIDO => {
            let combo = controle(hwnd, ID_INDICE);
            let _ = SendMessageW(combo, CB_RESETCONTENT, None, None);
            let estado = ESTADO.lock().unwrap();
            if let Some(e) = estado.as_ref() {
                for ind in &e.indices {
                    let v = wide(&format!("{} - {} ({})", ind.numero, ind.nome, ind.tamanho));
                    let _ = SendMessageW(combo, CB_ADDSTRING, None, Some(LPARAM(v.as_ptr() as isize)));
                }
                if !e.indices.is_empty() {
                    let _ = SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(0)), None);
                }
            }
            drop(estado);
            atualizar_lista(hwnd);
            if wp.0 == 1 {
                let n = ESTADO.lock().unwrap().as_ref().map(|e| e.diferencas.len()).unwrap_or(0);
                definir(hwnd, 130, &format!("Comparação pronta: {n} diferença(s). Nada dentro das ISOs foi alterado. Clique em Aplicar diferenças para repetir na original."));
            } else {
                definir(hwnd, 130, "Imagem lida. Marque Manter, Desativar, Remover ou Ativar e depois Exportar ISO nova.");
            }
            LRESULT(0)
        }
        WM_SIZE => {
            if wp.0 == SIZE_MINIMIZED as usize {
                bandeja(hwnd, true);
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            LRESULT(0)
        }
        WM_TRAY => {
            if lp.0 as u32 == WM_LBUTTONDBLCLK || lp.0 as u32 == WM_LBUTTONUP {
                bandeja(hwnd, false);
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DRAWITEM => {
            let di = &*(lp.0 as *const DRAWITEMSTRUCT);
            desenhar_pilula(di);
            LRESULT(1)
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN => {
            let hdc = HDC(wp.0 as *mut core::ffi::c_void);
            let _ = SetTextColor(hdc, COLORREF(0x00F2F2F2));
            let _ = SetBkColor(hdc, COLORREF(0x002B2118));
            LRESULT(CreateSolidBrush(COLORREF(0x002B2118)).0 as isize)
        }
        WM_DESTROY => {
            bandeja(hwnd, false);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn desenhar_pilula(di: &DRAWITEMSTRUCT) {
    let primario = di.CtlID == ID_EXPORTAR as u32 || di.CtlID == ID_LER as u32 || di.CtlID == ID_COMPARAR as u32 || di.CtlID == ID_APLICAR_DIF as u32;
    let fundo = CreateSolidBrush(COLORREF(0x002B2118));
    let _ = FillRect(di.hDC, &di.rcItem, fundo);
    let cor = if primario { COLORREF(0x00C98A1B) } else { COLORREF(0x004A3826) };
    let pincel = CreateSolidBrush(cor);
    let caneta = CreatePen(PS_SOLID, 1, COLORREF(0x00D9A441));
    let antigo_p = SelectObject(di.hDC, pincel.into());
    let antigo_c = SelectObject(di.hDC, caneta.into());
    let r = di.rcItem;
    let _ = RoundRect(di.hDC, r.left, r.top, r.right, r.bottom, 36, 36);
    let _ = SelectObject(di.hDC, antigo_p);
    let _ = SelectObject(di.hDC, antigo_c);
    let texto_ = texto(di.hwndItem);
    let mut v = wide(&texto_);
    let fim = v.len().saturating_sub(1);
    let _ = SetBkMode(di.hDC, TRANSPARENT);
    let _ = SetTextColor(di.hDC, COLORREF(0x00FFFFFF));
    let mut area = r;
    let _ = DrawTextW(
        di.hDC, &mut v[..fim], &mut area,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
}

pub fn run() {
    limpar_log_se_atualizou();
    unsafe {
        let instancia: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let classe = w!("PlumaISOJanela");
        let _ = RegisterClassExW(&WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc_janela),
            hInstance: instancia,
            hIcon: LoadIconW(Some(instancia), PCWSTR(1usize as *const u16)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: CreateSolidBrush(COLORREF(0x002B2118)),
            lpszClassName: classe,
            ..Default::default()
        });
        let titulo = wide(&format!("PlumaISO v{}", versao_curta()));
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(), classe, PCWSTR(titulo.as_ptr()),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT, CW_USEDEFAULT, 1120, 820,
            None, None, Some(instancia), None,
        )
        .unwrap_or_default();
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
