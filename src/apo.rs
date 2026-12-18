//! Integração com o Equalizer APO: inverter L/R e EQ valem para o Windows inteiro (jogos incluídos).
//!
//! O app só escreve o arquivo `fone-fps.txt` na pasta de config do Equalizer APO e
//! acrescenta uma linha `Include: fone-fps.txt` no `config.txt` (uma única vez, com backup).

use std::ffi::{OsStr, c_void};
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::Command;

use crate::reg::{Key, Value};

const OUR_FILE: &str = "fone-fps.txt";
pub const DOWNLOAD_URL: &str = "https://sourceforge.net/projects/equalizerapo/";

pub const BANDS: [u32; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

pub struct Preset {
    /// [português, inglês]
    pub name: [&'static str; 2],
    pub desc: [&'static str; 2],
    pub gains: [f32; 10],
}

pub const PRESETS: &[Preset] = &[
    Preset {
        name: ["Passos", "Footsteps"],
        desc: [
            "Menos grave e mais 2–5 kHz, onde ficam passos e recarga. O preferido para CS2 e Valorant.",
            "Less bass, more 2–5 kHz where footsteps and reloads sit. The go-to for CS2 and Valorant.",
        ],
        gains: [-5.0, -4.0, -3.0, -1.0, 0.0, 1.0, 4.0, 6.0, 3.0, 0.0],
    },
    Preset {
        name: ["Competitivo", "Competitive"],
        desc: [
            "Igual ao Passos, só que mais suave para jogar horas sem cansar.",
            "Like Footsteps, but softer for long sessions.",
        ],
        gains: [-3.0, -2.0, -1.0, 0.0, 0.0, 1.0, 3.0, 4.0, 2.0, 1.0],
    },
    Preset {
        name: ["Anti-explosão", "Anti-explosion"],
        desc: [
            "Corta bem o grave de granadas, tiros e veículos para não abafar os passos.",
            "Cuts the low end of grenades, gunfire and vehicles so they don't bury footsteps.",
        ],
        gains: [-9.0, -7.0, -4.0, -1.0, 0.0, 0.0, 1.0, 2.0, 1.0, 0.0],
    },
    Preset {
        name: ["Clareza", "Clarity"],
        desc: [
            "Mais detalhe nos agudos (8–16 kHz) para perceber melhor a direção.",
            "More top-end detail (8–16 kHz) to place sounds more easily.",
        ],
        gains: [-2.0, -1.0, -1.0, 0.0, 0.0, 0.0, 1.0, 2.0, 4.0, 3.0],
    },
    Preset {
        name: ["Voz", "Voice"],
        desc: [
            "Voz do time mais clara (1–3 kHz).",
            "Clearer team comms (1–3 kHz).",
        ],
        gains: [-4.0, -3.0, -1.0, 0.0, 1.0, 3.0, 3.0, 1.0, 0.0, -1.0],
    },
    Preset {
        name: ["Imersivo", "Immersive"],
        desc: [
            "Mais grave e brilho para jogar por diversão. Não é o melhor para ouvir passos.",
            "More bass and sparkle for casual play. Not the best for footsteps.",
        ],
        gains: [4.0, 3.0, 1.0, 0.0, -1.0, -1.0, 0.0, 2.0, 3.0, 2.0],
    },
];

/// Erros do Equalizer APO; o texto fica a cargo da interface (pt/en).
#[derive(Debug)]
pub enum ApoErr {
    Write(String),
    Denied,
    NoSelector,
    Elevation(isize),
}

#[derive(Clone, PartialEq)]
pub struct ApoState {
    pub swap: bool,
    pub gains: [f32; 10],
    /// Índice em PRESETS, ou None quando é personalizado/padrão.
    pub preset: Option<usize>,
    /// Volume extra de cada lado em dB: [esquerdo, direito]. Segue o conteúdo, não a orelha:
    /// com a inversão ligada, o "esquerdo" é o lado que agora toca no ouvido direito.
    pub bal: [f32; 2],
}

impl Default for ApoState {
    fn default() -> Self {
        Self {
            swap: false,
            gains: [0.0; 10],
            preset: None,
            bal: [0.0; 2],
        }
    }
}

impl ApoState {
    pub fn is_flat(&self) -> bool {
        self.gains.iter().all(|g| g.abs() < 0.01)
    }
}

pub fn install_dir() -> PathBuf {
    let pf = std::env::var("ProgramW6432")
        .or_else(|_| std::env::var("ProgramFiles"))
        .unwrap_or_else(|_| r"C:\Program Files".into());
    PathBuf::from(pf).join("EqualizerAPO")
}

pub fn config_dir() -> PathBuf {
    install_dir().join("config")
}

pub fn is_installed() -> bool {
    install_dir().join("EqualizerAPO.dll").exists()
}

/// Lê o estado salvo na última vez (linha `# fonefps-state ...` do nosso arquivo).
pub fn load() -> ApoState {
    let mut st = ApoState::default();
    let Ok(text) = fs::read_to_string(config_dir().join(OUR_FILE)) else {
        return st;
    };
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("# fonefps-state") else {
            continue;
        };
        for kv in rest.split_whitespace() {
            let Some((k, v)) = kv.split_once('=') else {
                continue;
            };
            match k {
                "swap" => st.swap = v == "1",
                "bal" => {
                    for (i, g) in v.split(',').take(2).enumerate() {
                        st.bal[i] = g.parse().unwrap_or(0.0);
                    }
                }
                "preset" => {}
                "gains" => {
                    for (i, g) in v.split(',').take(10).enumerate() {
                        st.gains[i] = g.parse().unwrap_or(0.0);
                    }
                }
                _ => {}
            }
        }
    }
    // o preset é reconhecido pelos valores, não pelo índice (a lista pode mudar entre versões)
    st.preset = PRESETS.iter().position(|p| p.gains == st.gains);
    st
}

fn render(st: &ApoState) -> String {
    let gains: Vec<String> = st.gains.iter().map(|g| format!("{g:.1}")).collect();
    let mut out = String::new();
    out.push_str("# Gerado pelo Fone FPS - nao edite a mao (use o app)\r\n");
    out.push_str(&format!(
        "# fonefps-state swap={} preset={} gains={} bal={:.1},{:.1}\r\n",
        st.swap as u8,
        st.preset.map(|p| p.to_string()).unwrap_or_else(|| "-".into()),
        gains.join(","),
        st.bal[0],
        st.bal[1],
    ));

    // pré-amp: abaixa o total o quanto o maior reforço do EQ sobe, para não distorcer.
    // O volume por lado não entra aqui: aumentar um lado deixa ele mais alto de verdade
    // (o Windows processa em ponto flutuante e ainda aplica o volume geral depois).
    let eq_boost = st.gains.iter().cloned().fold(0.0f32, f32::max);
    let has_bal = st.bal.iter().any(|b| b.abs() >= 0.05);
    if eq_boost > 0.0 {
        out.push_str(&format!("Preamp: {:.1} dB\r\n", -eq_boost));
    }

    // inverter + volume por lado numa linha só (fatores lineares)
    let lin = |db: f32| 10f32.powf(db / 20.0);
    let (gl, gr) = (lin(st.bal[0]), lin(st.bal[1]));
    if st.swap {
        out.push_str(&format!("Copy: L={gr:.4}*R R={gl:.4}*L\r\n"));
    } else if has_bal {
        out.push_str(&format!("Copy: L={gl:.4}*L R={gr:.4}*R\r\n"));
    }

    if !st.is_flat() {
        let pts: Vec<String> = BANDS
            .iter()
            .zip(st.gains.iter())
            .map(|(f, g)| format!("{f} {g:.1}"))
            .collect();
        out.push_str(&format!("GraphicEQ: {}\r\n", pts.join("; ")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_swap_and_balance() {
        let mut st = ApoState::default();
        assert!(!render(&st).contains("Copy"));
        st.swap = true;
        assert!(render(&st).contains("Copy: L=1.0000*R R=1.0000*L"));
        st.bal = [6.0, 0.0];
        let txt = render(&st);
        // o lado esquerdo (agora no ouvido direito) sobe 6 dB de verdade
        assert!(txt.contains("Copy: L=1.0000*R R=1.9953*L"), "{txt}");
        assert!(!txt.contains("Preamp"), "{txt}");
        st.swap = false;
        assert!(render(&st).contains("Copy: L=1.9953*L R=1.0000*R"));
    }
}

/// Garante que o config.txt do Equalizer APO carrega o nosso arquivo.
fn ensure_include() -> Result<(), ApoErr> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| ApoErr::Write(e.to_string()))?;
    let cfg = dir.join("config.txt");
    let content = fs::read_to_string(&cfg).unwrap_or_default();
    if content
        .to_lowercase()
        .contains(&format!("include: {OUR_FILE}"))
    {
        return Ok(());
    }
    let backup = dir.join("config-backup-fonefps.txt");
    if cfg.exists() && !backup.exists() {
        fs::copy(&cfg, &backup)
            .map_err(|e| ApoErr::Write(e.to_string()))?;
    }
    let mut new = content;
    if !new.is_empty() && !new.ends_with('\n') {
        new.push_str("\r\n");
    }
    new.push_str(&format!(
        "\r\n# --- Fone FPS (inverter L/R + EQ) ---\r\nDevice: all\r\nInclude: {OUR_FILE}\r\n"
    ));
    fs::write(&cfg, new).map_err(|e| ApoErr::Write(e.to_string()))
}

pub fn apply(st: &ApoState) -> Result<(), ApoErr> {
    ensure_include()?;
    fs::write(config_dir().join(OUR_FILE), render(st))
        .map_err(|e| ApoErr::Write(e.to_string()))
}

pub fn open_url(url: &str) {
    let _ = Command::new("explorer").arg(url).spawn();
}

pub fn open_config_folder() {
    let _ = Command::new("explorer").arg(config_dir()).spawn();
}

const RENDER: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render";
const APO_CLSID: &str = "EACD2258-FCAC-4FF4-B36D-419E924A6D79";
const PK_CONNECTOR: &str = "{a45c254e-df1c-4efd-8020-67d146a850e0},2";
const PK_DEVICE: &str = "{b3f8fa53-0004-438e-9003-51a46e139bfc},6";
const PK_FORM_FACTOR: &str = "{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},0";

/// Uma saída de áudio ativa do Windows.
#[derive(Clone)]
pub struct Endpoint {
    /// GUID da saída, ex.: "{6d6861e7-...}" (também aparece no ID do áudio)
    pub guid: String,
    /// Ex.: "Fones de ouvido"
    pub connector: String,
    /// Ex.: "Astro A50 Game"
    pub device: String,
    /// 3 = fone de ouvido, 5 = headset
    pub form_factor: u32,
    /// Equalizer APO já ligado nela
    pub apo: bool,
}

impl Endpoint {
    pub fn label(&self) -> String {
        format!("{} ({})", self.connector, self.device)
    }
}

pub fn endpoints() -> Vec<Endpoint> {
    let Some(root) = Key::open_hklm(RENDER) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for g in root.subkeys() {
        let base = format!(r"{RENDER}\{g}");
        if Key::open_hklm(&base).and_then(|k| k.dword("DeviceState")) != Some(1) {
            continue; // desconectada ou desativada
        }
        let Some(props) = Key::open_hklm(&format!(r"{base}\Properties")) else { continue };
        let apo = Key::open_hklm(&format!(r"{base}\FxProperties")).is_some_and(|fx| {
            fx.values()
                .iter()
                .any(|(_, v)| matches!(v, Value::Str(s) if s.to_ascii_uppercase().contains(APO_CLSID)))
        });
        out.push(Endpoint {
            guid: g.to_ascii_lowercase(),
            connector: props.string(PK_CONNECTOR).unwrap_or_default(),
            device: props.string(PK_DEVICE).unwrap_or_default(),
            form_factor: props.dword(PK_FORM_FACTOR).unwrap_or(0),
            apo,
        });
    }
    out
}

/// O GUID da saída dentro de um ID de áudio ("wasapi:{0.0.0.00000000}.{guid}").
pub fn guid_of(id: &str) -> Option<String> {
    let i = id.rfind(".{")?;
    Some(id[i + 1..].to_ascii_lowercase())
}

/// O que a ativação automática marca: a saída em uso e os fones conectados,
/// só os que ainda não têm o Equalizer APO (assim nada já marcado é desmarcado).
pub fn setup_targets(all: &[Endpoint], output_guid: Option<&str>) -> Vec<Endpoint> {
    all.iter()
        .filter(|e| !e.apo && (Some(e.guid.as_str()) == output_guid || matches!(e.form_factor, 3 | 5)))
        .cloned()
        .collect()
}

const SETUP_SCRIPT: &str = include_str!("apo_setup.ps1");

fn setup_log() -> PathBuf {
    std::env::temp_dir().join("fonefps-apo-setup.log")
}

/// Ativa o Equalizer APO nos fones indicados sem o usuário marcar nada (um aviso de administrador).
pub fn auto_setup(targets: &[Endpoint]) -> Result<(), ApoErr> {
    let script = std::env::temp_dir().join("fonefps-apo-setup.ps1");
    let mut bytes = vec![0xEF, 0xBB, 0xBF]; // BOM: o PowerShell 5 lê acentos certo
    bytes.extend_from_slice(SETUP_SCRIPT.as_bytes());
    fs::write(&script, bytes).map_err(|e| ApoErr::Write(e.to_string()))?;
    let _ = fs::remove_file(setup_log());
    let list: Vec<String> = targets
        .iter()
        .map(|t| format!("{}|{}", t.connector, t.device).replace('"', ""))
        .collect();
    let params = format!(
        "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{}\" -Targets \"{}\" -ApoDir \"{}\" -Log \"{}\"",
        script.display(),
        list.join(";"),
        install_dir().display(),
        setup_log().display()
    );
    run_elevated(OsStr::new("powershell.exe"), &params, None, SW_HIDE)
}

/// Resultado da ativação automática: None enquanto roda, Some(true) ok, Some(false) falhou.
pub fn auto_setup_result() -> Option<bool> {
    let text = fs::read_to_string(setup_log()).ok()?;
    let line = text.lines().rev().find(|l| l.contains("RESULT="))?;
    Some(line.trim_end().ends_with("RESULT=ok"))
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        hwnd: *mut c_void,
        op: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> isize;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetForegroundWindow() -> *mut c_void;
}

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}

/// Roda um programa como administrador. O pedido de permissão (UAC) sai da janela
/// do app, então aparece na frente em vez de ficar piscando escondido na barra de tarefas.
/// `dir` é a pasta de trabalho: os programas do Equalizer APO acham o Qt (pasta `qt`)
/// a partir dela e falham com "no Qt platform plugin" se abertos de outra pasta.
fn run_elevated(file: &OsStr, params: &str, dir: Option<&OsStr>, show: i32) -> Result<(), ApoErr> {
    let op = wide(OsStr::new("runas"));
    let file = wide(file);
    let params = wide(OsStr::new(params));
    let dir = dir.map(wide);
    let r = unsafe {
        ShellExecuteW(
            GetForegroundWindow(),
            op.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr()),
            show,
        )
    };
    match r {
        r if r > 32 => Ok(()),
        5 | 1223 => Err(ApoErr::Denied),
        r => Err(ApoErr::Elevation(r)),
    }
}

const SW_HIDE: i32 = 0;
const SW_SHOWNORMAL: i32 = 1;

/// Abre o seletor de fones do Equalizer APO (pede permissão de administrador).
pub fn open_configurator() -> Result<(), ApoErr> {
    let dir = install_dir();
    let exe = ["DeviceSelector.exe", "Configurator.exe"]
        .iter()
        .map(|n| dir.join(n))
        .find(|p| p.exists())
        .ok_or(ApoErr::NoSelector)?;
    run_elevated(exe.as_os_str(), "", Some(dir.as_os_str()), SW_SHOWNORMAL)
}

/// Reinicia o serviço de áudio do Windows para o Equalizer APO carregar sem reiniciar o PC.
pub fn restart_audio_service() -> Result<(), ApoErr> {
    run_elevated(
        OsStr::new("powershell.exe"),
        "-NoProfile -WindowStyle Hidden -Command Restart-Service -Name Audiosrv -Force",
        None,
        SW_HIDE,
    )
}
