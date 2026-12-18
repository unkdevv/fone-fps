//! Atalho global (funciona com o jogo em primeiro plano) via RegisterHotKey.
//! Uma thread dormindo em GetMessageW: não gasta CPU enquanto ninguém aperta a tecla.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, mpsc};

#[repr(C)]
struct Msg {
    hwnd: *mut c_void,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: [i32; 2],
    private: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterHotKey(hwnd: *mut c_void, id: i32, mods: u32, vk: u32) -> i32;
    fn UnregisterHotKey(hwnd: *mut c_void, id: i32) -> i32;
    fn GetMessageW(msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32) -> i32;
    fn PeekMessageW(msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32, remove: u32) -> i32;
    fn PostThreadMessageW(thread: u32, msg: u32, wparam: usize, lparam: isize) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThreadId() -> u32;
}

const WM_HOTKEY: u32 = 0x0312;
const WM_APP: u32 = 0x8000;
const MOD_NOREPEAT: u32 = 0x4000;
const ID: i32 = 1;

pub struct Hotkey {
    thread: u32,
    vk: Arc<AtomicU32>,
    ok: Arc<AtomicBool>,
}

impl Hotkey {
    /// `vk` = código virtual da tecla (0 = nenhum atalho).
    pub fn spawn(vk: u32, on_press: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let vk_now = Arc::new(AtomicU32::new(vk));
        let ok = Arc::new(AtomicBool::new(false));
        let (vk2, ok2) = (vk_now.clone(), ok.clone());
        std::thread::spawn(move || unsafe {
            let mut msg: Msg = std::mem::zeroed();
            // cria a fila de mensagens da thread antes de avisar o id dela
            PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, 0);
            let _ = tx.send(GetCurrentThreadId());
            let register = |vk: u32| {
                UnregisterHotKey(std::ptr::null_mut(), ID);
                let good = vk == 0 || RegisterHotKey(std::ptr::null_mut(), ID, MOD_NOREPEAT, vk) != 0;
                ok2.store(good, Ordering::Relaxed);
            };
            register(vk);
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                match msg.message {
                    WM_HOTKEY => on_press(),
                    WM_APP => {
                        let vk = msg.wparam as u32;
                        vk2.store(vk, Ordering::Relaxed);
                        register(vk);
                    }
                    _ => {}
                }
            }
        });
        let thread = rx.recv().unwrap_or(0);
        // espera o primeiro registro para `ok()` já ser confiável
        std::thread::sleep(std::time::Duration::from_millis(20));
        Self { thread, vk: vk_now, ok }
    }

    /// Troca a tecla. Use 0 para pausar o atalho (por exemplo, enquanto escolhe a nova tecla).
    pub fn set(&self, vk: u32) {
        unsafe {
            PostThreadMessageW(self.thread, WM_APP, vk as usize, 0);
        }
    }

    pub fn ok(&self) -> bool {
        self.ok.load(Ordering::Relaxed)
    }

    pub fn vk(&self) -> u32 {
        self.vk.load(Ordering::Relaxed)
    }
}

/// Teclas aceitas como atalho: F1–F12 e o bloco Insert/Home/End/PgUp/PgDn.
/// Letras e números ficam de fora para não atrapalhar o chat do jogo.
pub const KEYS: &[(eframe::egui::Key, u32, &str)] = {
    use eframe::egui::Key::*;
    &[
        (F1, 0x70, "F1"),
        (F2, 0x71, "F2"),
        (F3, 0x72, "F3"),
        (F4, 0x73, "F4"),
        (F5, 0x74, "F5"),
        (F6, 0x75, "F6"),
        (F7, 0x76, "F7"),
        (F8, 0x77, "F8"),
        (F9, 0x78, "F9"),
        (F10, 0x79, "F10"),
        (F11, 0x7A, "F11"),
        (F12, 0x7B, "F12"),
        (Insert, 0x2D, "Insert"),
        (Home, 0x24, "Home"),
        (End, 0x23, "End"),
        (PageUp, 0x21, "PgUp"),
        (PageDown, 0x22, "PgDn"),
    ]
};

pub const DEFAULT_VK: u32 = 0x77; // F8

pub fn name(vk: u32) -> &'static str {
    KEYS.iter().find(|k| k.1 == vk).map(|k| k.2).unwrap_or("—")
}

pub fn vk_from_name(s: &str) -> Option<u32> {
    KEYS.iter().find(|k| k.2.eq_ignore_ascii_case(s)).map(|k| k.1)
}
