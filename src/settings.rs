//! Preferências do app (idioma, atalho, bipe) em %APPDATA%\FoneFPS\settings.ini.

use std::fs;
use std::path::PathBuf;

use crate::hotkey;
use crate::i18n::Lang;

pub struct Settings {
    pub lang: Lang,
    pub hotkey_vk: u32,
    pub cue: bool,
    /// Saída do teste: "auto" (o fone), "default" (padrão do Windows) ou o ID da saída.
    pub output: String,
}

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("FoneFPS").join("settings.ini"))
}

impl Settings {
    pub fn load() -> Self {
        let mut s = Self {
            lang: Lang::system(),
            hotkey_vk: hotkey::DEFAULT_VK,
            cue: true,
            output: "auto".into(),
        };
        let Some(text) = path().and_then(|p| fs::read_to_string(p).ok()) else {
            return s;
        };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match (k.trim(), v.trim()) {
                ("lang", v) => s.lang = Lang::from_code(v).unwrap_or(s.lang),
                ("hotkey", "none") => s.hotkey_vk = 0,
                ("hotkey", v) => s.hotkey_vk = hotkey::vk_from_name(v).unwrap_or(s.hotkey_vk),
                ("cue", v) => s.cue = v != "0",
                ("output", v) if !v.is_empty() => s.output = v.to_string(),
                _ => {}
            }
        }
        s
    }

    pub fn save(&self) {
        let Some(p) = path() else { return };
        if let Some(dir) = p.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let key = if self.hotkey_vk == 0 { "none" } else { hotkey::name(self.hotkey_vk) };
        let _ = fs::write(
            p,
            format!(
                "lang={}\nhotkey={}\ncue={}\noutput={}\n",
                self.lang.code(),
                key,
                self.cue as u8,
                self.output
            ),
        );
    }
}
