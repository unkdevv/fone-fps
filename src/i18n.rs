//! Textos da interface em português e inglês.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Pt,
    En,
}

impl Lang {
    /// Idioma do Windows: português se a interface do sistema estiver em português, senão inglês.
    pub fn system() -> Self {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        let id = unsafe { GetUserDefaultUILanguage() };
        if id & 0x3ff == 0x16 { Lang::Pt } else { Lang::En }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Pt => "pt",
            Lang::En => "en",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s {
            "pt" => Some(Lang::Pt),
            "en" => Some(Lang::En),
            _ => None,
        }
    }

    pub fn t(self) -> &'static Tr {
        match self {
            Lang::Pt => &PT,
            Lang::En => &EN,
        }
    }
}

pub struct Tr {
    pub output: &'static str,
    pub windows_default: &'static str,
    pub auto_output: &'static str,
    pub hotkey: &'static str,
    pub press_key: &'static str,
    pub hotkey_busy: &'static str,

    pub apo_active: &'static str,
    pub apo_missing: &'static str,
    pub apo_inactive: &'static str,
    pub download: &'static str,
    pub set_up: &'static str,

    pub side_test: &'static str,
    pub noise: &'static str,
    pub footsteps: &'static str,
    pub beep: &'static str,
    pub volume: &'static str,
    pub left: &'static str,
    pub center: &'static str,
    pub right: &'static str,
    pub left_swapped: &'static str,
    pub right_swapped: &'static str,
    pub ear_l: &'static str,
    pub ear_r: &'static str,
    pub swap_note_on: &'static str,
    pub swap_note_pending: &'static str,

    pub spatial_test: &'static str,
    pub sweep: &'static str,
    pub orbit: &'static str,
    pub stop: &'static str,
    pub front: &'static str,
    pub back: &'static str,
    pub l: &'static str,
    pub r: &'static str,
    pub radar_hint: &'static str,

    pub swap: &'static str,
    pub swapped: &'static str,
    pub normal: &'static str,
    pub click_to_swap: &'static str,
    pub click_to_undo: &'static str,
    pub cue: &'static str,

    pub eq: &'static str,
    pub balance: &'static str,
    pub bal_left: &'static str,
    pub bal_right: &'static str,
    pub bal_left_swapped: &'static str,
    pub bal_right_swapped: &'static str,
    pub bal_even: &'static str,
    pub st_balance: &'static str,
    pub reset_eq: &'static str,
    pub open_selector: &'static str,
    pub open_folder: &'static str,

    pub st_test_out: &'static str,
    pub st_swap_on: &'static str,
    pub st_swap_off: &'static str,
    pub st_preset: &'static str,
    pub st_eq: &'static str,
    pub st_eq_reset: &'static str,
    pub st_pending: &'static str,
    pub st_not_installed: &'static str,
    pub st_restarting: &'static str,
    pub st_hotkey: &'static str,

    pub err_denied: &'static str,
    pub err_no_selector: &'static str,
    pub err_elevation: &'static str,
    pub err_write: &'static str,
    pub err_audio: &'static str,

    pub m_install_title: &'static str,
    pub m_install_body: &'static str,
    pub m_setup_title: &'static str,
    pub m_setup_body: &'static str,
    pub m_found: &'static str,
    pub m_running: &'static str,
    pub m_failed: &'static str,
    pub m_no_headset: &'static str,
    pub m_manual: &'static str,
    pub m_done_auto: &'static str,
    pub m_opened: &'static str,
    pub m_done_title: &'static str,
    pub m_done_on: &'static str,
    pub m_done_body: &'static str,
    pub m_restart_audio: &'static str,
    pub later: &'static str,
    pub close: &'static str,
}

pub static PT: Tr = Tr {
    output: "Saída do teste",
    windows_default: "Padrão do Windows",
    auto_output: "Automático",
    hotkey: "Atalho",
    press_key: "Aperte uma tecla…",
    hotkey_busy: "já está em uso por outro programa. Escolha outra tecla.",

    apo_active: "Equalizer APO ativo em",
    apo_missing: "Inverter e EQ precisam do Equalizer APO (grátis).",
    apo_inactive: "O Equalizer APO não está ativo em {dev}, a saída em uso. Inverter, EQ e volume por lado não mudam nada nela.",
    download: "Baixar",
    set_up: "Ativar",

    side_test: "Teste de lado",
    noise: "Ruído",
    footsteps: "Passos",
    beep: "Bipe",
    volume: "Volume",
    left: "ESQUERDO",
    center: "CENTRO",
    right: "DIREITO",
    left_swapped: "ESQUERDO\ntoca na direita",
    right_swapped: "DIREITO\ntoca na esquerda",
    ear_l: "Ouvido E",
    ear_r: "Ouvido D",
    swap_note_on: "Fone invertido: o lado esquerdo toca no ouvido direito.",
    swap_note_pending: "Inverter está ligado, mas só vale depois de ativar o Equalizer APO.",

    spatial_test: "Teste 3D",
    sweep: "Varredura E–D",
    orbit: "Giro 360°",
    stop: "Parar",
    front: "FRENTE",
    back: "TRÁS",
    l: "E",
    r: "D",
    radar_hint: "Clique para mover o som",

    swap: "Inverter lados",
    swapped: "INVERTIDO",
    normal: "NORMAL",
    click_to_swap: "clique ou aperte {key} para inverter",
    click_to_undo: "clique ou aperte {key} para desfazer",
    cue: "Bipe ao usar o atalho",

    eq: "EQ para FPS",
    balance: "Volume por lado",
    bal_left: "Esquerdo",
    bal_right: "Direito",
    bal_left_swapped: "Esquerdo (toca na direita)",
    bal_right_swapped: "Direito (toca na esquerda)",
    bal_even: "Igualar",
    st_balance: "Volume por lado ajustado.",
    reset_eq: "Restaurar EQ",
    open_selector: "Escolher fone",
    open_folder: "Pasta de config",

    st_test_out: "Teste saindo em",
    st_swap_on: "Lados invertidos.",
    st_swap_off: "Lados normais.",
    st_preset: "Preset",
    st_eq: "EQ ajustado.",
    st_eq_reset: "EQ restaurado.",
    st_pending: "Salvo. Falta ativar o Equalizer APO no seu fone.",
    st_not_installed: "Salvo. Instale o Equalizer APO para valer.",
    st_restarting: "Reiniciando o áudio do Windows…",
    st_hotkey: "Atalho",

    err_denied: "Permissão de administrador negada.",
    err_no_selector: "Não achei o DeviceSelector do Equalizer APO.",
    err_elevation: "Não deu para abrir como administrador",
    err_write: "Não deu para salvar a configuração",
    err_audio: "Erro de áudio",

    m_install_title: "Instale o Equalizer APO",
    m_install_body: "Inverter e EQ funcionam pelo Equalizer APO, que é grátis. Os testes funcionam sem ele.",
    m_setup_title: "Ative o Equalizer APO na saída que você usa",
    m_setup_body: "Inverter, EQ e volume por lado funcionam pelo Equalizer APO. O Fone FPS liga ele sozinho, é só aceitar o aviso do Windows.",
    m_found: "Vai ativar em",
    m_running: "Ativando… a janela do Equalizer APO abre e fecha sozinha.",
    m_failed: "Não deu para marcar sozinho. Marque o seu fone na janela do Equalizer APO e clique em OK.",
    m_no_headset: "Não encontrei a saída em uso. Escolha à mão.",
    m_manual: "Escolher à mão",
    m_done_auto: "Já está valendo. Se não mudar nada, reinicie o PC.",
    m_opened: "Janela do Equalizer APO aberta.",
    m_done_title: "Pronto!",
    m_done_on: "Ativo em",
    m_done_body: "Reinicie o áudio do Windows para valer agora. Se nada mudar, reinicie o PC.",
    m_restart_audio: "Reiniciar áudio",
    later: "Depois",
    close: "Fechar",
};

pub static EN: Tr = Tr {
    output: "Test output",
    windows_default: "Windows default",
    auto_output: "Automatic",
    hotkey: "Hotkey",
    press_key: "Press a key…",
    hotkey_busy: "is already used by another program. Pick another key.",

    apo_active: "Equalizer APO active on",
    apo_missing: "Swap and EQ need Equalizer APO (free).",
    apo_inactive: "Equalizer APO isn't active on {dev}, the output in use, so swap, EQ and side volume won't affect it.",
    download: "Download",
    set_up: "Set up",

    side_test: "Left / right test",
    noise: "Noise",
    footsteps: "Footsteps",
    beep: "Beep",
    volume: "Volume",
    left: "LEFT",
    center: "CENTER",
    right: "RIGHT",
    left_swapped: "LEFT\nplays right",
    right_swapped: "RIGHT\nplays left",
    ear_l: "L ear",
    ear_r: "R ear",
    swap_note_on: "Swapped: the left side plays in your right ear.",
    swap_note_pending: "Swap is on, but it only works once Equalizer APO is set up.",

    spatial_test: "3D test",
    sweep: "L–R sweep",
    orbit: "360° orbit",
    stop: "Stop",
    front: "FRONT",
    back: "BACK",
    l: "L",
    r: "R",
    radar_hint: "Click to move the sound",

    swap: "Swap left / right",
    swapped: "SWAPPED",
    normal: "NORMAL",
    click_to_swap: "click or press {key} to swap",
    click_to_undo: "click or press {key} to undo",
    cue: "Beep on hotkey",

    eq: "FPS EQ",
    balance: "Left / right volume",
    bal_left: "Left",
    bal_right: "Right",
    bal_left_swapped: "Left (plays right)",
    bal_right_swapped: "Right (plays left)",
    bal_even: "Even out",
    st_balance: "Side volume updated.",
    reset_eq: "Reset EQ",
    open_selector: "Pick headset",
    open_folder: "Config folder",

    st_test_out: "Test sound on",
    st_swap_on: "Channels swapped.",
    st_swap_off: "Channels back to normal.",
    st_preset: "Preset",
    st_eq: "EQ updated.",
    st_eq_reset: "EQ reset.",
    st_pending: "Saved. Equalizer APO isn't active on your headset yet.",
    st_not_installed: "Saved. Install Equalizer APO for it to work.",
    st_restarting: "Restarting Windows audio…",
    st_hotkey: "Hotkey",

    err_denied: "Administrator permission was denied.",
    err_no_selector: "Couldn't find Equalizer APO's DeviceSelector.",
    err_elevation: "Couldn't run as administrator",
    err_write: "Couldn't save the settings",
    err_audio: "Audio error",

    m_install_title: "Install Equalizer APO",
    m_install_body: "Swap and EQ run through Equalizer APO, which is free. The tests work without it.",
    m_setup_title: "Turn on Equalizer APO for the output you use",
    m_setup_body: "Swap, EQ and side volume run through Equalizer APO. Fone FPS turns it on for you; just accept the Windows prompt.",
    m_found: "Will turn it on for",
    m_running: "Setting up… the Equalizer APO window opens and closes by itself.",
    m_failed: "Couldn't tick it automatically. Tick your headset in the Equalizer APO window and click OK.",
    m_no_headset: "Couldn't find the output in use. Pick it by hand.",
    m_manual: "Pick by hand",
    m_done_auto: "It's working now. If nothing changes, restart your PC.",
    m_opened: "Equalizer APO window opened.",
    m_done_title: "All set!",
    m_done_on: "Active on",
    m_done_body: "Restart Windows audio so it works right away. If nothing changes, restart your PC.",
    m_restart_audio: "Restart audio",
    later: "Later",
    close: "Close",
};
