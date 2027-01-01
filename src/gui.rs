//! Interface Windows do PlumaISO: painel profissional escuro na
//! identidade da pluma (marinho + azul), barra lateral de etapas,
//! cartoes das duas ISOs, lista com selos coloridos por acao e botoes
//! grandes Ativar/Desativar/Remover/Manter. Sem copiar o NTLite: o
//! fluxo e o do Diego (original -> modificada -> diferencas -> gerar).
//! Bandeja ao minimizar, atualizacao bloqueante sem Depois, log so erros.

use crate::core::*;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const VERSAO_COMPLETA: &str = env!("CARGO_PKG_VERSION");
fn versao_curta() -> &'static str {
    VERSAO_COMPLETA.strip_suffix(".0").unwrap_or(VERSAO_COMPLETA)
}
const MANIFESTO: &str =
    "https://github.com/diegovansavis/plumaiso/releases/latest/download/manifest.json";

// Paleta (COLORREF e 0x00BBGGRR).
const COR_FUNDO: u32 = 0x0020140D; // #0D1420
const COR_LATERAL: u32 = 0x001B100A; // #0A101B
const COR_CARTAO: u32 = 0x00472A1B; // #1B2A47
const COR_CARTAO2: u32 = 0x005A3522; // #22355A
const COR_BORDA: u32 = 0x0070442E; // #2E4470
const COR_TEXTO: u32 = 0x00FFF7F4; // #F4F7FF
const COR_SUAVE: u32 = 0x00D9B39F; // #9FB3D9
const COR_ACENTO: u32 = 0x00F67C2F; // #2F7CF6
const COR_CEU: u32 = 0x00F8BD38; // #38BDF8
const COR_VERDE: u32 = 0x005EC522; // #22C55E
const COR_AMBAR: u32 = 0x000B9EF5; // #F59E0B
const COR_VERMELHO: u32 = 0x004444EF; // #EF4444
const COR_ROXO: u32 = 0x00F65CA8; // #A85CF6
const COR_NEUTRO: u32 = 0x00554133; // #334155
const COR_CAMPO: u32 = 0x002E1D11; // #111D2E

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
const ID_STATUS: i32 = 130;
const ID_DETALHE: i32 = 131;
const ID_ISO_MOD: i32 = 140;
const ID_ABRIR_MOD: i32 = 141;
const ID_COMPARAR: i32 = 142;
const ID_APLICAR_DIF: i32 = 143;
const ID_ATIVAR: i32 = 144;
const ID_BUSCA: i32 = 145;
const ID_CAT_BASE: i32 = 200;
const EM_SETCUEBANNER: u32 = 0x1501;
const EN_CHANGE: u32 = 0x0300;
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
    filtro: String,
    visiveis: Vec<usize>,
    ultimo_erro: Option<String>,
}

static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);
static JANELA: Mutex<isize> = Mutex::new(0);
static ATUALIZACAO_PENDENTE: Mutex<Option<Atualizacao>> = Mutex::new(None);
static ULTIMO_ERRO_ATUALIZACAO: Mutex<String> = Mutex::new(String::new());
static ESCALA: Mutex<f32> = Mutex::new(1.0);
static HOVER: Mutex<i32> = Mutex::new(0);
static PROGRESSO: AtomicI32 = AtomicI32::new(0);
static FONTES: Mutex<Option<HashMap<(i32, i32), isize>>> = Mutex::new(None);
static PINCEIS: Mutex<Option<HashMap<u32, isize>>> = Mutex::new(None);

fn escala() -> f32 {
    *ESCALA.lock().unwrap()
}

/// Unidade logica -> pixel fisico pelo DPI do monitor. Sem isso o
/// Windows amplia a janela como imagem (borra) ou tudo encolhe.
fn esc(v: i32) -> i32 {
    (v as f32 * escala()).round() as i32
}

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
    let c = controle(hwnd, id);
    let _ = SetWindowTextW(c, PCWSTR(v.as_ptr()));
    // Rotulo transparente nao apaga o texto antigo sozinho: sem
    // repintar pai e controle, titulo/detalhe ficam sobrepostos.
    let _ = InvalidateRect(Some(hwnd), None, true);
    let _ = InvalidateRect(Some(c), None, true);
}

/// Status no rodape e selo no topo, sempre juntos.
unsafe fn definir_status(hwnd: HWND, valor: &str, selo: &str) {
    definir(hwnd, ID_STATUS, valor);
    definir(hwnd, 154, selo);
}

unsafe fn marcado(hwnd: HWND, id: i32) -> bool {
    SendMessageW(controle(hwnd, id), BM_GETCHECK, None, None).0 == BST_CHECKED.0 as isize
}

fn fonte(tamanho: i32, peso: i32) -> HFONT {
    let chave = (esc(tamanho * 2), peso);
    let mut cache = FONTES.lock().unwrap();
    let mapa = cache.get_or_insert_with(HashMap::new);
    if let Some(f) = mapa.get(&chave) {
        return HFONT(*f as *mut core::ffi::c_void);
    }
    let f = unsafe {
        CreateFontW(
            -(esc(tamanho * 2) * 96 / 144), 0, 0, 0, peso, 0, 0, 0,
            DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY, 0, w!("Segoe UI"),
        )
    };
    mapa.insert(chave, f.0 as isize);
    f
}

fn pincel(cor: u32) -> HBRUSH {
    let mut cache = PINCEIS.lock().unwrap();
    let mapa = cache.get_or_insert_with(HashMap::new);
    if let Some(b) = mapa.get(&cor) {
        return HBRUSH(*b as *mut core::ffi::c_void);
    }
    let b = unsafe { CreateSolidBrush(COLORREF(cor)) };
    mapa.insert(cor, b.0 as isize);
    b
}

/// Clareia/escurece um COLORREF por fator (hover e apertado).
fn tom(cor: u32, fator: f32) -> u32 {
    let canal = |c: u32| -> u32 {
        ((c as f32 * fator).round()).clamp(0.0, 255.0) as u32
    };
    canal(cor & 0xff) | (canal((cor >> 8) & 0xff) << 8) | (canal((cor >> 16) & 0xff) << 16)
}

unsafe fn criar(
    pai: HWND, classe: PCWSTR, rotulo: &str, estilo: u32, id: i32,
) -> HWND {
    let v = wide(rotulo);
    let c = CreateWindowExW(
        WINDOW_EX_STYLE::default(), classe, PCWSTR(v.as_ptr()),
        WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | estilo),
        0, 0, 10, 10, Some(pai),
        Some(HMENU(id as usize as *mut core::ffi::c_void)), None, None,
    )
    .unwrap_or_default();
    let _ = SendMessageW(c, WM_SETFONT, Some(WPARAM(fonte(11, 400).0 as usize)), Some(LPARAM(1)));
    c
}

unsafe fn botao(pai: HWND, rotulo: &str, id: i32) {
    criar(pai, w!("BUTTON"), rotulo, BS_OWNERDRAW as u32, id);
}

unsafe fn rotulo(pai: HWND, texto_: &str, id: i32) {
    criar(pai, w!("STATIC"), texto_, 0u32, id);
}

unsafe fn rotulo_fonte(pai: HWND, texto_: &str, id: i32, tamanho: i32, peso: i32) {
    let c = criar(pai, w!("STATIC"), texto_, 0u32, id);
    let _ = SendMessageW(c, WM_SETFONT, Some(WPARAM(fonte(tamanho, peso).0 as usize)), Some(LPARAM(1)));
}

unsafe fn campo(pai: HWND, id: i32) {
    criar(pai, w!("EDIT"), "", ES_AUTOHSCROLL as u32 | WS_BORDER.0, id);
}

unsafe fn check(pai: HWND, texto_: &str, id: i32, valor: bool) {
    let c = criar(pai, w!("BUTTON"), texto_, BS_AUTOCHECKBOX as u32, id);
    let _ = SendMessageW(
        c, BM_SETCHECK,
        Some(WPARAM(if valor { BST_CHECKED.0 } else { BST_UNCHECKED.0 } as usize)), None,
    );
}

fn categorias() -> [Categoria; 7] {
    [
        Categoria::Comparacao, Categoria::Aplicativo, Categoria::Recurso,
        Categoria::Capacidade, Categoria::Pacote, Categoria::Servico,
        Categoria::Ajuste,
    ]
}

fn cor_acao(acao: Acao) -> u32 {
    match acao {
        Acao::Ativar => COR_VERDE,
        Acao::Desativar => COR_AMBAR,
        Acao::Remover => COR_VERMELHO,
        Acao::Manter => COR_NEUTRO,
    }
}

fn cor_diferenca(tipo: TipoDiferenca) -> u32 {
    match tipo {
        TipoDiferenca::Removido => COR_VERMELHO,
        TipoDiferenca::Desativado => COR_AMBAR,
        TipoDiferenca::Ativado => COR_VERDE,
        TipoDiferenca::Modificado => COR_ROXO,
        TipoDiferenca::Adicionado => COR_CEU,
    }
}

unsafe fn atualizar_contagens(hwnd: HWND) {
    let (contagens, ativa) = {
        let estado = ESTADO.lock().unwrap();
        match estado.as_ref() {
            Some(e) => {
                let mut v = Vec::new();
                for cat in categorias() {
                    let n = if cat == Categoria::Comparacao {
                        e.diferencas.len()
                    } else {
                        e.plano.itens.iter().filter(|i| i.categoria == cat).count()
                    };
                    v.push(n);
                }
                (v, e.categoria)
            }
            None => return,
        }
    };
    for (i, cat) in categorias().iter().enumerate() {
        let texto_nav = if contagens[i] > 0 {
            format!("{}   ({})", cat.rotulo(), contagens[i])
        } else {
            cat.rotulo().to_string()
        };
        definir(hwnd, ID_CAT_BASE + i as i32, &texto_nav);
        let _ = InvalidateRect(Some(controle(hwnd, ID_CAT_BASE + i as i32)), None, true);
    }
    definir(hwnd, 152, ativa.rotulo());
    definir(hwnd, 153, match ativa {
        Categoria::Comparacao => "O que a ISO modificada mudou em relação à original",
        Categoria::Aplicativo => "Aplicativos que já vêm no Windows",
        Categoria::Recurso => "Recursos do Windows: ligue ou desligue",
        Categoria::Capacidade => "Componentes opcionais do Windows",
        Categoria::Pacote => "Pacotes e atualizações integradas",
        Categoria::Servico => "Serviços que rodam em segundo plano",
        Categoria::Ajuste => "Ajustes conhecidos: telemetria, Recall, Widgets e mais",
    });
}

unsafe fn atualizar_lista(hwnd: HWND) {
    // Coleta fora da trava: desenhar a lista tambem le o estado, e
    // segurar a trava ao adicionar itens travaria a janela.
    let (linhas, visiveis, resumo, categoria) = {
        let estado = ESTADO.lock().unwrap();
        match estado.as_ref() {
            Some(e) => {
                let filtro = e.filtro.to_lowercase();
                let mut linhas = Vec::new();
                let mut visiveis = Vec::new();
                if e.categoria == Categoria::Comparacao {
                    for (i, d) in e.diferencas.iter().enumerate() {
                        if !filtro.is_empty() && !d.nome.to_lowercase().contains(&filtro) {
                            continue;
                        }
                        visiveis.push(i);
                        linhas.push(format!("[{}] {}", d.tipo.rotulo(), d.nome));
                    }
                } else {
                    for (i, item) in e.plano.itens.iter().enumerate() {
                        if item.categoria != e.categoria {
                            continue;
                        }
                        if !filtro.is_empty() && !item.nome.to_lowercase().contains(&filtro) {
                            continue;
                        }
                        visiveis.push(i);
                        linhas.push(format!("[{}] {}", item.acao.rotulo(), item.nome));
                    }
                }
                (linhas, visiveis, e.plano.resumo(), e.categoria)
            }
            None => return,
        }
    };
    if let Some(e) = ESTADO.lock().unwrap().as_mut() {
        e.visiveis = visiveis;
    }
    let lista = controle(hwnd, ID_LISTA);
    let _ = SendMessageW(lista, LB_RESETCONTENT, None, None);
    for linha in &linhas {
        let v = wide(linha);
        let _ = SendMessageW(lista, LB_ADDSTRING, None, Some(LPARAM(v.as_ptr() as isize)));
    }
    if linhas.is_empty() {
        definir(hwnd, ID_DETALHE, match categoria {
            Categoria::Comparacao => "Nenhuma diferença aqui ainda.\nEscolha a ISO original e a modificada nos cartões acima e clique em Comparar ISOs. Nada dentro das ISOs é alterado.",
            _ => "Nada nesta categoria ainda.\nClique em Ler imagem para ler a ISO original, ou compare com a modificada.",
        });
    } else {
        definir(hwnd, ID_DETALHE, &format!("{resumo}\nClique num item para ver o detalhe e o risco. Dois cliques trocam a ação."));
    }
    atualizar_contagens(hwnd);
}

unsafe fn detalhe_selecionado(hwnd: HWND) {
    let lista = controle(hwnd, ID_LISTA);
    let sel = SendMessageW(lista, LB_GETCURSEL, None, None).0;
    if sel < 0 {
        return;
    }
    let estado = ESTADO.lock().unwrap();
    if let Some(e) = estado.as_ref() {
        let Some(&indice) = e.visiveis.get(sel as usize) else { return };
        if e.categoria == Categoria::Comparacao {
            if let Some(d) = e.diferencas.get(indice) {
                definir(hwnd, ID_DETALHE, &format!(
                    "[{}] {}\n{}: original = {}  →  modificada = {}   ·   Ao aplicar: {}",
                    d.tipo.rotulo(), d.nome, d.categoria.rotulo(), d.original, d.modificada, d.acao.rotulo()
                ));
            }
            return;
        }
        if let Some(item) = e.plano.itens.get(indice) {
            definir(hwnd, ID_DETALHE, &format!(
                "{}   [{}]\n{}\nRisco: {}",
                item.nome, item.estado, item.detalhe, item.risco
            ));
        }
    }
}

unsafe fn aplicar_acao(hwnd: HWND, acao: Acao) {
    let lista = controle(hwnd, ID_LISTA);
    let sel = SendMessageW(lista, LB_GETCURSEL, None, None).0;
    if sel < 0 {
        definir_status(hwnd, "Clique num item da lista primeiro, depois escolha Ativar, Desativar, Remover ou Manter.", "Pronto");
        return;
    }
    {
        let mut estado = ESTADO.lock().unwrap();
        if let Some(e) = estado.as_mut() {
            if e.categoria == Categoria::Comparacao {
                drop(estado);
                definir_status(hwnd, "Na Comparação, clique em Aplicar diferenças para repetir tudo na ISO original.", "Pronto");
                return;
            }
            let Some(&indice) = e.visiveis.get(sel as usize) else { return };
            if let Some(item) = e.plano.itens.get_mut(indice) {
                if acao == Acao::Remover && !item.permite_remover {
                    drop(estado);
                    definir(hwnd, ID_DETALHE, "Este item não pode ser removido com segurança; use Desativar.");
                    return;
                }
                item.acao = acao;
            }
        }
    }
    atualizar_lista(hwnd);
    let _ = SendMessageW(lista, LB_SETCURSEL, Some(WPARAM(sel as usize)), None);
    detalhe_selecionado(hwnd);
}

fn ps(script: &str) -> Result<String, String> {
    // Console em UTF-8: sem isso o DISM em portugues devolve acento
    // quebrado ("Índice" ilegivel) e a leitura acha zero indices.
    let script_utf8 = format!(
        "[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); $OutputEncoding=[Console]::OutputEncoding; {script}"
    );
    let saida = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script_utf8])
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
  dism /English /Get-WimInfo /WimFile:$arq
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
    dism /English /Image:'{mount_esc}' /Get-ProvisionedAppxPackages
    Write-Output '===RECURSOS==='
    dism /English /Image:'{mount_esc}' /Get-Features
    Write-Output '===CAPACIDADES==='
    dism /English /Image:'{mount_esc}' /Get-Capabilities
    Write-Output '===PACOTES==='
    dism /English /Image:'{mount_esc}' /Get-Packages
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
    let lidos = itens.len();
    itens.extend(ajustes_padrao());
    if lidos == 0 {
        return Err("DISM nao devolveu aplicativos, recursos, componentes, pacotes nem servicos dessa ISO. Nada foi comparado.".into());
    }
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
    definir_status(hwnd, "Exportando ISO nova... isso demora. A ISO original não é alterada.", "Gerando ISO");
    progresso(hwnd, true);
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
            definir_status(hwnd, &msg, "Pronto");
            progresso(hwnd, false);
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
    definir_status(hwnd, "Baixando a atualização e conferindo o arquivo novo...", "Atualizando");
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
    definir_status(hwnd, "Lendo a ISO original primeiro (somente leitura), depois a modificada...", "Comparando");
    progresso(hwnd, true);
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
                    e.ultimo_erro = None;
                    e.indices = original.indices.clone();
                    e.plano.indice = indice_preferido(&original.indices);
                    // Categorias mostram a ISO original lida, nao vazio.
                    e.plano.itens = original.itens.clone();
                    e.foto_original = Some(original);
                    e.foto_modificada = Some(modificada);
                    e.diferencas = difs;
                    e.categoria = Categoria::Comparacao;
                }
                Err(erro) => {
                    log_erro(&format!("Comparacao falhou: {}", erro.chars().take(300).collect::<String>()));
                    e.ultimo_erro = Some(erro);
                    e.diferencas.clear();
                }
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
    definir(hwnd, ID_DETALHE, "Diferenças aplicadas no plano da ISO original. Confira as categorias e clique em Exportar ISO nova quando quiser gerar.");
    definir_status(hwnd, "Diferenças aplicadas. Confira e clique em Exportar ISO nova.", "Pronto");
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


/// Geometria da janela em pixels fisicos, a partir do tamanho atual:
/// barra lateral fixa, cartoes no topo, lista flexivel no meio e
/// integracao/rodape ancorados embaixo. Redimensionar nao quebra nada.
struct Geo {
    w: i32,
    h: i32,
    lateral: i32,
    main_x: i32,
    main_w: i32,
    cartoes_y: i32,
    cartoes_h: i32,
    cartao_w: i32,
    edicao_y: i32,
    lista_y: i32,
    lista_h: i32,
    detalhe_y: i32,
    acoes_y: i32,
    integ_y: i32,
    integ_h: i32,
    rodape_y: i32,
}

unsafe fn geometria(hwnd: HWND) -> Geo {
    let mut r = RECT::default();
    let _ = GetClientRect(hwnd, &mut r);
    let (w, h) = (r.right.max(esc(900)), r.bottom.max(esc(640)));
    let lateral = esc(252);
    let main_x = lateral;
    let main_w = w - lateral;
    let cartoes_y = esc(78);
    let cartoes_h = esc(128);
    let edicao_y = cartoes_y + cartoes_h + esc(12);
    let lista_y = edicao_y + esc(44);
    let rodape_y = h - esc(38);
    let integ_h = esc(118);
    let integ_y = rodape_y - esc(12) - integ_h;
    let acoes_y = integ_y - esc(12) - esc(50);
    let detalhe_y = acoes_y - esc(10) - esc(68);
    let lista_h = (detalhe_y - esc(10) - lista_y).max(esc(90));
    Geo {
        w, h, lateral, main_x, main_w, cartoes_y, cartoes_h,
        cartao_w: (main_w - esc(40) - esc(14)) / 2,
        edicao_y, lista_y, lista_h, detalhe_y, acoes_y,
        integ_y, integ_h, rodape_y,
    }
}

unsafe fn mover(hwnd: HWND, id: i32, x: i32, y: i32, w: i32, h: i32) {
    let _ = MoveWindow(controle(hwnd, id), x, y, w, h, true);
}

unsafe fn layout(hwnd: HWND) {
    let g = geometria(hwnd);
    let m = esc(20);
    // Barra lateral: marca, etapas e gerar.
    mover(hwnd, 120, m, esc(18), g.lateral - esc(36), esc(38));
    mover(hwnd, 150, m, esc(56), g.lateral - esc(36), esc(22));
    mover(hwnd, 151, m, esc(96), g.lateral - esc(36), esc(20));
    for i in 0..7 {
        mover(hwnd, ID_CAT_BASE + i, esc(14), esc(122) + i * esc(52), g.lateral - esc(28), esc(44));
    }
    mover(hwnd, ID_EXPORTAR, esc(14), g.h - esc(182), g.lateral - esc(28), esc(56));
    mover(hwnd, ID_PRESET_SALVAR, esc(14), g.h - esc(114), (g.lateral - esc(36)) / 2, esc(40));
    mover(hwnd, ID_PRESET_ABRIR, esc(14) + (g.lateral - esc(36)) / 2 + esc(8), g.h - esc(114), (g.lateral - esc(36)) / 2, esc(40));
    mover(hwnd, ID_LOG, esc(14), g.h - esc(62), g.lateral - esc(28), esc(36));
    // Cabecalho da area principal.
    mover(hwnd, 152, g.main_x + m, esc(12), esc(420), esc(34));
    mover(hwnd, 153, g.main_x + m, esc(46), esc(640), esc(22));
    mover(hwnd, 154, g.w - m - esc(190), esc(20), esc(190), esc(26));
    // Cartoes das ISOs.
    let x1 = g.main_x + m;
    let x2 = x1 + g.cartao_w + esc(14);
    for (x, rot, campo_id, abrir, acao) in [
        (x1, 121, ID_ISO, ID_ABRIR_ISO, ID_LER),
        (x2, 127, ID_ISO_MOD, ID_ABRIR_MOD, ID_COMPARAR),
    ] {
        mover(hwnd, rot, x + esc(16), g.cartoes_y + esc(12), g.cartao_w - esc(32), esc(24));
        mover(hwnd, campo_id, x + esc(16), g.cartoes_y + esc(40), g.cartao_w - esc(32), esc(36));
        let bw = (g.cartao_w - esc(40)) / 2;
        mover(hwnd, abrir, x + esc(16), g.cartoes_y + esc(84), bw, esc(36));
        mover(hwnd, acao, x + esc(24) + bw, g.cartoes_y + esc(84), bw, esc(36));
    }
    // Edicao e busca.
    mover(hwnd, 122, x1, g.edicao_y + esc(8), esc(70), esc(24));
    mover(hwnd, ID_INDICE, x1 + esc(74), g.edicao_y, esc(380), esc(340));
    mover(hwnd, ID_SO_INDICE, x1 + esc(466), g.edicao_y + esc(6), esc(230), esc(28));
    mover(hwnd, ID_BUSCA, g.w - m - esc(280), g.edicao_y, esc(280), esc(36));
    // Lista, detalhe e acoes.
    mover(hwnd, ID_LISTA, x1, g.lista_y, g.main_w - esc(40), g.lista_h);
    mover(hwnd, ID_DETALHE, x1 + esc(16), g.detalhe_y + esc(10), g.main_w - esc(72), esc(52));
    let bw = esc(150);
    for (i, id) in [ID_ATIVAR, ID_DESATIVAR, ID_REMOVER, ID_MANTER].iter().enumerate() {
        mover(hwnd, *id, x1 + i as i32 * (bw + esc(10)), g.acoes_y, bw, esc(50));
    }
    let aplicar_x = x1 + 4 * (bw + esc(10));
    mover(hwnd, ID_APLICAR_DIF, aplicar_x, g.acoes_y, g.w - m - aplicar_x, esc(50));
    // Integracao: tres colunas.
    mover(hwnd, 155, x1 + esc(16), g.integ_y + esc(10), esc(420), esc(22));
    let col_w = (g.main_w - esc(40) - esc(32) - esc(28)) / 3;
    let colunas = [
        (124, ID_DRIVERS, ID_DRIVERS_BOOT),
        (125, ID_ATUALIZACOES, ID_SCRIPT),
        (126, ID_OEM, ID_AUTOMATICA),
    ];
    for (i, (rot, campo_id, chk)) in colunas.iter().enumerate() {
        let x = x1 + esc(16) + i as i32 * (col_w + esc(14));
        mover(hwnd, *rot, x, g.integ_y + esc(36), col_w, esc(20));
        mover(hwnd, *campo_id, x, g.integ_y + esc(56), col_w, esc(32));
        mover(hwnd, *chk, x, g.integ_y + esc(92), col_w - esc(110), esc(24));
    }
    let x3 = x1 + esc(16) + 2 * (col_w + esc(14));
    mover(hwnd, ID_USUARIO, x3 + col_w - esc(104), g.integ_y + esc(90), esc(104), esc(28));
    // Rodape de status.
    mover(hwnd, ID_STATUS, x1, g.rodape_y + esc(9), g.main_w - esc(40), esc(22));
    let _ = InvalidateRect(Some(hwnd), None, true);
}

/// Faixa de progresso animada enquanto le/compara/gera, sem travar a tela.
unsafe fn progresso(hwnd: HWND, ligado: bool) {
    if ligado {
        let _ = SetTimer(Some(hwnd), 1, 90, None);
    } else {
        let _ = KillTimer(Some(hwnd), 1);
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

unsafe fn cartao(hdc: HDC, x: i32, y: i32, w: i32, h: i32, cor: u32) {
    let pincel_antigo = SelectObject(hdc, pincel(cor).into());
    let caneta = CreatePen(PS_SOLID, 1, COLORREF(COR_BORDA));
    let caneta_antiga = SelectObject(hdc, caneta.into());
    let raio = esc(18);
    let _ = RoundRect(hdc, x, y, x + w, y + h, raio, raio);
    let _ = SelectObject(hdc, pincel_antigo);
    let _ = SelectObject(hdc, caneta_antiga);
    let _ = DeleteObject(caneta.into());
}

unsafe fn pintar(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let g = geometria(hwnd);
    let fundo = RECT { left: 0, top: 0, right: g.w, bottom: g.h };
    let _ = FillRect(hdc, &fundo, pincel(COR_FUNDO));
    let lateral = RECT { left: 0, top: 0, right: g.lateral, bottom: g.h };
    let _ = FillRect(hdc, &lateral, pincel(COR_LATERAL));
    // Fio de acento entre a barra lateral e a area principal.
    let fio = RECT { left: g.lateral, top: 0, right: g.lateral + esc(2), bottom: g.h };
    let _ = FillRect(hdc, &fio, pincel(COR_ACENTO));
    let m = esc(20);
    let x1 = g.main_x + m;
    cartao(hdc, x1, g.cartoes_y, g.cartao_w, g.cartoes_h, COR_CARTAO);
    cartao(hdc, x1 + g.cartao_w + esc(14), g.cartoes_y, g.cartao_w, g.cartoes_h, COR_CARTAO);
    cartao(hdc, x1, g.detalhe_y, g.main_w - esc(40), esc(68), COR_CARTAO);
    cartao(hdc, x1, g.integ_y, g.main_w - esc(40), g.integ_h, COR_CARTAO);
    let rodape = RECT { left: g.main_x, top: g.rodape_y, right: g.w, bottom: g.h };
    let _ = FillRect(hdc, &rodape, pincel(COR_LATERAL));
    // Selo de estado no topo.
    let selo = RECT { left: g.w - m - esc(200), top: esc(16), right: g.w - m, bottom: esc(50) };
    let pincel_antigo = SelectObject(hdc, pincel(COR_CARTAO2).into());
    let caneta = CreatePen(PS_SOLID, 1, COLORREF(COR_BORDA));
    let caneta_antiga = SelectObject(hdc, caneta.into());
    let _ = RoundRect(hdc, selo.left, selo.top, selo.right, selo.bottom, esc(34), esc(34));
    let _ = SelectObject(hdc, pincel_antigo);
    let _ = SelectObject(hdc, caneta_antiga);
    let _ = DeleteObject(caneta.into());
    // Progresso: bloco que anda na faixa abaixo do cabecalho.
    let ocupado = ESTADO.lock().map(|e| e.as_ref().map(|e| e.ocupado).unwrap_or(false)).unwrap_or(false);
    if ocupado {
        let faixa_y = esc(70);
        let faixa = RECT { left: g.main_x, top: faixa_y, right: g.w, bottom: faixa_y + esc(4) };
        let _ = FillRect(hdc, &faixa, pincel(COR_CARTAO2));
        let largura = esc(180);
        let curso = (g.main_w - largura).max(1);
        let pos = g.main_x + (PROGRESSO.load(Ordering::Relaxed) % curso);
        let bloco = RECT { left: pos, top: faixa_y, right: pos + largura, bottom: faixa_y + esc(4) };
        let _ = FillRect(hdc, &bloco, pincel(COR_CEU));
    }
    let _ = EndPaint(hwnd, &ps);
}

unsafe fn desenhar_botao(di: &DRAWITEMSTRUCT) {
    let id = di.CtlID as i32;
    let r = di.rcItem;
    let apertado = (di.itemState.0 & ODS_SELECTED.0) != 0;
    let desativado = (di.itemState.0 & ODS_DISABLED.0) != 0;
    let hover = *HOVER.lock().unwrap() == id;
    let categoria_ativa = {
        let estado = ESTADO.lock().unwrap();
        estado.as_ref().map(|e| e.categoria)
    };
    let eh_nav = (ID_CAT_BASE..ID_CAT_BASE + 7).contains(&id);
    let nav_ativa = eh_nav
        && categoria_ativa == Some(categorias()[(id - ID_CAT_BASE) as usize]);
    // Fundo atras do botao: lateral ou area principal.
    let atras = if eh_nav || matches!(id, ID_EXPORTAR | ID_PRESET_SALVAR | ID_PRESET_ABRIR | ID_LOG) {
        COR_LATERAL
    } else if matches!(id, ID_ABRIR_ISO | ID_LER | ID_ABRIR_MOD | ID_COMPARAR) {
        COR_CARTAO
    } else {
        COR_FUNDO
    };
    let _ = FillRect(di.hDC, &r, pincel(atras));
    let (mut cor, mut borda) = if nav_ativa {
        (COR_ACENTO, COR_ACENTO)
    } else if eh_nav {
        (if hover { COR_CARTAO } else { COR_LATERAL }, COR_LATERAL)
    } else if matches!(id, ID_LER | ID_COMPARAR | ID_APLICAR_DIF) {
        (COR_ACENTO, COR_ACENTO)
    } else if id == ID_EXPORTAR {
        (COR_VERDE, COR_VERDE)
    } else if id == ID_ATIVAR {
        (tom(COR_VERDE, 0.45), COR_VERDE)
    } else if id == ID_DESATIVAR {
        (tom(COR_AMBAR, 0.45), COR_AMBAR)
    } else if id == ID_REMOVER {
        (tom(COR_VERMELHO, 0.45), COR_VERMELHO)
    } else if id == ID_MANTER {
        (COR_NEUTRO, COR_BORDA)
    } else {
        (COR_CARTAO2, COR_BORDA)
    };
    if hover && !apertado && !desativado {
        cor = tom(cor, 1.18);
    }
    if apertado {
        cor = tom(cor, 0.82);
    }
    if desativado {
        cor = COR_NEUTRO;
        borda = COR_NEUTRO;
    }
    let pincel_antigo = SelectObject(di.hDC, pincel(cor).into());
    let caneta = CreatePen(PS_SOLID, 1, COLORREF(borda));
    let caneta_antiga = SelectObject(di.hDC, caneta.into());
    let raio = (r.bottom - r.top).min(esc(44));
    let _ = RoundRect(di.hDC, r.left, r.top, r.right, r.bottom, raio, raio);
    let _ = SelectObject(di.hDC, pincel_antigo);
    let _ = SelectObject(di.hDC, caneta_antiga);
    let _ = DeleteObject(caneta.into());
    let texto_botao = texto(di.hwndItem);
    let mut v = wide(&texto_botao);
    let fim = v.len().saturating_sub(1);
    let _ = SetBkMode(di.hDC, TRANSPARENT);
    let _ = SetTextColor(di.hDC, COLORREF(if desativado { COR_SUAVE } else { COR_TEXTO }));
    let peso = if nav_ativa || matches!(id, ID_LER | ID_COMPARAR | ID_APLICAR_DIF | ID_EXPORTAR | ID_ATIVAR | ID_DESATIVAR | ID_REMOVER | ID_MANTER) { 700 } else { 600 };
    let fonte_antiga = SelectObject(di.hDC, fonte(11, peso).into());
    let mut area = r;
    if eh_nav {
        area.left += esc(18);
        let _ = DrawTextW(di.hDC, &mut v[..fim], &mut area, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    } else {
        let _ = DrawTextW(di.hDC, &mut v[..fim], &mut area, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }
    let _ = SelectObject(di.hDC, fonte_antiga);
}

unsafe fn desenhar_item_lista(di: &DRAWITEMSTRUCT) {
    if di.itemID == u32::MAX {
        return;
    }
    let r = di.rcItem;
    let selecionado = (di.itemState.0 & ODS_SELECTED.0) != 0;
    let fundo = if selecionado {
        tom(COR_ACENTO, 0.55)
    } else if di.itemID % 2 == 0 {
        COR_CAMPO
    } else {
        tom(COR_CAMPO, 1.25)
    };
    let _ = FillRect(di.hDC, &r, pincel(fundo));
    let (selo, cor_selo, nome, direita) = {
        let estado = ESTADO.lock().unwrap();
        match estado.as_ref() {
            Some(e) => {
                let Some(&indice) = e.visiveis.get(di.itemID as usize) else { return };
                if e.categoria == Categoria::Comparacao {
                    match e.diferencas.get(indice) {
                        Some(d) => (
                            d.tipo.rotulo().to_string(),
                            cor_diferenca(d.tipo),
                            d.nome.clone(),
                            format!("{}  →  {}", d.original, d.modificada),
                        ),
                        None => return,
                    }
                } else {
                    match e.plano.itens.get(indice) {
                        Some(item) => (
                            item.acao.rotulo().to_uppercase(),
                            cor_acao(item.acao),
                            item.nome.clone(),
                            item.estado.clone(),
                        ),
                        None => return,
                    }
                }
            }
            None => return,
        }
    };
    // Selo colorido da acao/diferenca.
    let selo_rect = RECT {
        left: r.left + esc(10),
        top: r.top + esc(6),
        right: r.left + esc(128),
        bottom: r.bottom - esc(6),
    };
    let pincel_antigo = SelectObject(di.hDC, pincel(tom(cor_selo, 0.4)).into());
    let caneta = CreatePen(PS_SOLID, 1, COLORREF(cor_selo));
    let caneta_antiga = SelectObject(di.hDC, caneta.into());
    let _ = RoundRect(di.hDC, selo_rect.left, selo_rect.top, selo_rect.right, selo_rect.bottom, esc(22), esc(22));
    let _ = SelectObject(di.hDC, pincel_antigo);
    let _ = SelectObject(di.hDC, caneta_antiga);
    let _ = DeleteObject(caneta.into());
    let _ = SetBkMode(di.hDC, TRANSPARENT);
    let fonte_antiga = SelectObject(di.hDC, fonte(10, 700).into());
    let _ = SetTextColor(di.hDC, COLORREF(COR_TEXTO));
    let mut v = wide(&selo);
    let fim = v.len().saturating_sub(1);
    let mut area = selo_rect;
    let _ = DrawTextW(di.hDC, &mut v[..fim], &mut area, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    // Nome do item.
    let _ = SelectObject(di.hDC, fonte(11, 600).into());
    let mut v = wide(&nome);
    let fim = v.len().saturating_sub(1);
    let mut area = RECT {
        left: selo_rect.right + esc(14),
        top: r.top,
        right: r.right - esc(320),
        bottom: r.bottom,
    };
    let _ = DrawTextW(di.hDC, &mut v[..fim], &mut area, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    // Estado/diferenca a direita, em cor suave.
    let _ = SelectObject(di.hDC, fonte(10, 400).into());
    let _ = SetTextColor(di.hDC, COLORREF(COR_SUAVE));
    let mut v = wide(&direita);
    let fim = v.len().saturating_sub(1);
    let mut area = RECT {
        left: r.right - esc(310),
        top: r.top,
        right: r.right - esc(12),
        bottom: r.bottom,
    };
    let _ = DrawTextW(di.hDC, &mut v[..fim], &mut area, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    let _ = SelectObject(di.hDC, fonte_antiga);
}

unsafe extern "system" fn proc_janela(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            *JANELA.lock().unwrap() = hwnd.0 as isize;
            let dpi = GetDpiForWindow(hwnd);
            if dpi > 0 {
                *ESCALA.lock().unwrap() = dpi as f32 / 96.0;
            }
            *ESTADO.lock().unwrap() = Some(Estado {
                plano: Plano { itens: ajustes_padrao(), ..Plano::default() },
                indices: Vec::new(),
                categoria: Categoria::Comparacao,
                iso: String::new(),
                iso_modificada: String::new(),
                ocupado: false,
                foto_original: None,
                foto_modificada: None,
                diferencas: Vec::new(),
                filtro: String::new(),
                visiveis: Vec::new(),
            ultimo_erro: None,
            });
            rotulo_fonte(hwnd, &format!("PlumaISO  v{}", versao_curta()), 120, 20, 700);
            rotulo(hwnd, "Editor de ISO do Windows", 150);
            rotulo_fonte(hwnd, "ETAPAS", 151, 10, 700);
            for (i, cat) in categorias().iter().enumerate() {
                botao(hwnd, cat.rotulo(), ID_CAT_BASE + i as i32);
            }
            botao(hwnd, "Gerar ISO nova", ID_EXPORTAR);
            botao(hwnd, "Salvar preset", ID_PRESET_SALVAR);
            botao(hwnd, "Abrir preset", ID_PRESET_ABRIR);
            botao(hwnd, "Log de erros", ID_LOG);
            rotulo_fonte(hwnd, "Comparação", 152, 19, 700);
            rotulo(hwnd, "", 153);
            let selo = criar(hwnd, w!("STATIC"), "Somente leitura", 1u32, 154);
            let _ = SendMessageW(selo, WM_SETFONT, Some(WPARAM(fonte(10, 700).0 as usize)), Some(LPARAM(1)));
            rotulo_fonte(hwnd, "1 · ISO ORIGINAL  —  nunca é alterada", 121, 11, 700);
            campo(hwnd, ID_ISO);
            botao(hwnd, "Abrir ISO", ID_ABRIR_ISO);
            botao(hwnd, "Ler imagem", ID_LER);
            rotulo_fonte(hwnd, "2 · ISO MODIFICADA  —  para comparar", 127, 11, 700);
            campo(hwnd, ID_ISO_MOD);
            botao(hwnd, "Abrir modificada", ID_ABRIR_MOD);
            botao(hwnd, "Comparar ISOs", ID_COMPARAR);
            rotulo_fonte(hwnd, "Edição:", 122, 11, 700);
            criar(hwnd, w!("COMBOBOX"), "", CBS_DROPDOWNLIST as u32 | WS_VSCROLL.0, ID_INDICE);
            check(hwnd, "Só esta edição na ISO nova", ID_SO_INDICE, true);
            campo(hwnd, ID_BUSCA);
            let dica = wide("Buscar na lista...");
            let _ = SendMessageW(controle(hwnd, ID_BUSCA), EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(dica.as_ptr() as isize)));
            criar(
                hwnd, w!("LISTBOX"), "",
                LBS_NOTIFY as u32 | LBS_OWNERDRAWFIXED as u32 | LBS_HASSTRINGS as u32 | WS_VSCROLL.0 | WS_BORDER.0,
                ID_LISTA,
            );
            let _ = SendMessageW(controle(hwnd, ID_LISTA), LB_SETITEMHEIGHT, Some(WPARAM(0)), Some(LPARAM(esc(36) as isize)));
            rotulo(hwnd, "", ID_DETALHE);
            botao(hwnd, "Ativar", ID_ATIVAR);
            botao(hwnd, "Desativar", ID_DESATIVAR);
            botao(hwnd, "Remover", ID_REMOVER);
            botao(hwnd, "Manter", ID_MANTER);
            botao(hwnd, "Aplicar diferenças na original", ID_APLICAR_DIF);
            rotulo_fonte(hwnd, "Integração e instalação automática", 155, 11, 700);
            rotulo(hwnd, "Drivers (.inf, pasta)", 124);
            campo(hwnd, ID_DRIVERS);
            check(hwnd, "Também no boot", ID_DRIVERS_BOOT, true);
            rotulo(hwnd, "Atualizações (.msu/.cab)", 125);
            campo(hwnd, ID_ATUALIZACOES);
            check(hwnd, "Programas do Diego (OEM)", ID_SCRIPT, true);
            rotulo(hwnd, "Pasta OEM extra", 126);
            campo(hwnd, ID_OEM);
            check(hwnd, "Automática, usuário:", ID_AUTOMATICA, false);
            campo(hwnd, ID_USUARIO);
            rotulo(hwnd, "", ID_STATUS);
            layout(hwnd);
            atualizar_lista(hwnd);
            definir_status(
                hwnd,
                "Escolha a ISO original e a modificada e clique em Comparar ISOs. Nada dentro das ISOs é alterado.",
                "Somente leitura",
            );
            verificar_atualizacao(hwnd);
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wp.0 & 0xffff) as i32;
            let aviso_code = ((wp.0 >> 16) & 0xffff) as u32;
            match id {
                ID_BUSCA => {
                    if aviso_code == EN_CHANGE {
                        let busca = texto(controle(hwnd, ID_BUSCA));
                        if let Some(e) = ESTADO.lock().unwrap().as_mut() {
                            e.filtro = busca;
                        }
                        atualizar_lista(hwnd);
                    }
                }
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
                    definir_status(hwnd, "Lendo a imagem com o DISM... pode demorar alguns minutos. A ISO não é alterada.", "Lendo imagem");
                    progresso(hwnd, true);
                    let janela = hwnd.0 as isize;
                    std::thread::spawn(move || {
                        let resultado = ler_foto(&iso);
                        let mut estado = ESTADO.lock().unwrap();
                        if let Some(e) = estado.as_mut() {
                            e.ocupado = false;
                            match resultado {
                                Ok(foto) => {
                                    e.ultimo_erro = None;
                                    e.indices = foto.indices.clone();
                                    e.plano.indice = indice_preferido(&foto.indices);
                                    let itens = foto.itens.clone();
                                    e.foto_original = Some(foto);
                                    let antigas: HashMap<String, Acao> =
                                        e.plano.itens.iter().map(|i| (i.nome.clone(), i.acao)).collect();
                                    e.plano.itens = itens;
                                    for item in e.plano.itens.iter_mut() {
                                        if let Some(a) = antigas.get(&item.nome) {
                                            item.acao = *a;
                                        }
                                    }
                                    if e.categoria == Categoria::Comparacao {
                                        e.categoria = Categoria::Aplicativo;
                                    }
                                }
                                Err(erro) => {
                                    log_erro(&format!("Leitura falhou: {}", erro.chars().take(300).collect::<String>()));
                                    e.ultimo_erro = Some(erro);
                                }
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
                                definir_status(hwnd, "Preset salvo.", "Pronto");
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
                                definir_status(hwnd, "Preset aberto.", "Pronto");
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
                                    if e.categoria == Categoria::Comparacao {
                                        return None;
                                    }
                                    let indice = *e.visiveis.get(sel as usize)?;
                                    e.plano.itens.get(indice).map(|i| i.acao.proxima(i.permite_remover))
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
            progresso(hwnd, false);
            let combo = controle(hwnd, ID_INDICE);
            let _ = SendMessageW(combo, CB_RESETCONTENT, None, None);
            let (indices, preferido) = {
                let estado = ESTADO.lock().unwrap();
                match estado.as_ref() {
                    Some(e) => (e.indices.clone(), e.plano.indice),
                    None => (Vec::new(), 1),
                }
            };
            let mut escolhido = 0usize;
            for (i, ind) in indices.iter().enumerate() {
                let v = wide(&format!("{} - {} ({})", ind.numero, ind.nome, ind.tamanho));
                let _ = SendMessageW(combo, CB_ADDSTRING, None, Some(LPARAM(v.as_ptr() as isize)));
                if ind.numero == preferido {
                    escolhido = i;
                }
            }
            if !indices.is_empty() {
                let _ = SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(escolhido)), None);
            }
            atualizar_lista(hwnd);
            let erro = ESTADO.lock().unwrap().as_ref().and_then(|e| e.ultimo_erro.clone());
            if let Some(erro) = erro {
                definir(hwnd, ID_DETALHE, &format!("Nao consegui ler a ISO.\n{erro}"));
                definir_status(hwnd, "Leitura falhou. Veja o detalhe acima e o Log de erros. Nada dentro das ISOs foi alterado.", "Erro na leitura");
            } else if wp.0 == 1 {
                let n = ESTADO.lock().unwrap().as_ref().map(|e| e.diferencas.len()).unwrap_or(0);
                definir_status(
                    hwnd,
                    &format!("Comparação pronta: {n} diferença(s). Nada dentro das ISOs foi alterado. Clique em Aplicar diferenças para repetir na original."),
                    "Comparação pronta",
                );
            } else {
                definir_status(
                    hwnd,
                    "Imagem lida. Marque Ativar, Desativar, Remover ou Manter e depois Gere a ISO nova.",
                    "Imagem lida",
                );
            }
            LRESULT(0)
        }
        WM_TIMER => {
            PROGRESSO.fetch_add(esc(14), Ordering::Relaxed);
            let g = geometria(hwnd);
            let faixa = RECT { left: g.main_x, top: esc(68), right: g.w, bottom: esc(76) };
            let _ = InvalidateRect(Some(hwnd), Some(&faixa), false);
            LRESULT(0)
        }
        WM_PAINT => {
            pintar(hwnd);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_SIZE => {
            if wp.0 == SIZE_MINIMIZED as usize {
                bandeja(hwnd, true);
                let _ = ShowWindow(hwnd, SW_HIDE);
            } else {
                layout(hwnd);
            }
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            let mmi = &mut *(lp.0 as *mut MINMAXINFO);
            mmi.ptMinTrackSize.x = esc(1080);
            mmi.ptMinTrackSize.y = esc(740);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wp.0 & 0xffff) as u32;
            if dpi > 0 {
                *ESCALA.lock().unwrap() = dpi as f32 / 96.0;
                FONTES.lock().unwrap().take();
            }
            let sugerido = &*(lp.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd, None,
                sugerido.left, sugerido.top,
                sugerido.right - sugerido.left, sugerido.bottom - sugerido.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            layout(hwnd);
            LRESULT(0)
        }
        WM_SETCURSOR => {
            // Hover dos botoes desenhados a mao, com cursor de mao.
            let filho = HWND(wp.0 as *mut core::ffi::c_void);
            let id = if filho == hwnd { 0 } else { GetDlgCtrlID(filho) };
            let anterior = {
                let mut hover = HOVER.lock().unwrap();
                let antigo = *hover;
                *hover = id;
                antigo
            };
            if anterior != id {
                if anterior != 0 {
                    let _ = InvalidateRect(Some(controle(hwnd, anterior)), None, false);
                }
                if id != 0 {
                    let _ = InvalidateRect(Some(controle(hwnd, id)), None, false);
                }
            }
            if id != 0 && (ID_CAT_BASE..ID_CAT_BASE + 7).contains(&id)
                || matches!(id, ID_ABRIR_ISO | ID_LER | ID_ABRIR_MOD | ID_COMPARAR | ID_ATIVAR | ID_DESATIVAR | ID_REMOVER | ID_MANTER | ID_APLICAR_DIF | ID_EXPORTAR | ID_PRESET_SALVAR | ID_PRESET_ABRIR | ID_LOG)
            {
                let _ = SetCursor(Some(LoadCursorW(None, IDC_HAND).unwrap_or_default()));
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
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
            if di.CtlID == ID_LISTA as u32 {
                desenhar_item_lista(di);
            } else {
                desenhar_botao(di);
            }
            LRESULT(1)
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let hdc = HDC(wp.0 as *mut core::ffi::c_void);
            let _ = SetTextColor(hdc, COLORREF(COR_TEXTO));
            let _ = SetBkColor(hdc, COLORREF(COR_CAMPO));
            LRESULT(pincel(COR_CAMPO).0 as isize)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = HDC(wp.0 as *mut core::ffi::c_void);
            let filho = HWND(lp.0 as *mut core::ffi::c_void);
            let id = GetDlgCtrlID(filho);
            let cor = if matches!(id, 150 | 151 | 153 | 124 | 125 | 126 | ID_STATUS) {
                COR_SUAVE
            } else {
                COR_TEXTO
            };
            let _ = SetTextColor(hdc, COLORREF(cor));
            let _ = SetBkMode(hdc, TRANSPARENT);
            LRESULT(GetStockObject(HOLLOW_BRUSH).0 as isize)
        }
        WM_DESTROY => {
            bandeja(hwnd, false);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub fn run() {
    limpar_log_se_atualizou();
    unsafe {
        // DPI por monitor: sem declarar, o Windows amplia a janela como
        // imagem e borra texto e icone em escala 125%/150%.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instancia: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let classe = w!("PlumaISOJanela");
        let _ = RegisterClassExW(&WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc_janela),
            hInstance: instancia,
            hIcon: LoadIconW(Some(instancia), PCWSTR(1usize as *const u16)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: pincel(COR_FUNDO),
            lpszClassName: classe,
            ..Default::default()
        });
        let titulo = wide(&format!("PlumaISO v{}", versao_curta()));
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(), classe, PCWSTR(titulo.as_ptr()),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT, CW_USEDEFAULT, 1340, 900,
            None, None, Some(instancia), None,
        )
        .unwrap_or_default();
        // Janela ja nasce no tamanho certo para a escala do monitor.
        let dpi = GetDpiForWindow(hwnd);
        if dpi > 0 {
            *ESCALA.lock().unwrap() = dpi as f32 / 96.0;
            let _ = SetWindowPos(hwnd, None, 0, 0, esc(1340), esc(900), SWP_NOMOVE | SWP_NOZORDER);
            layout(hwnd);
        }
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
