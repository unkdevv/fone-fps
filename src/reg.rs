//! Leitura do registro do Windows (só leitura, HKLM), direto pela API — sem abrir processos.

use std::ffi::c_void;

type Hkey = *mut c_void;
const HKLM: Hkey = 0x8000_0002u32 as i32 as isize as Hkey;
const KEY_READ: u32 = 0x20019;
const KEY_WOW64_64KEY: u32 = 0x0100;
const REG_SZ: u32 = 1;
const REG_EXPAND_SZ: u32 = 2;
const REG_DWORD: u32 = 4;
const REG_MULTI_SZ: u32 = 7;

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(key: Hkey, sub: *const u16, opts: u32, sam: u32, out: *mut Hkey) -> i32;
    fn RegCloseKey(key: Hkey) -> i32;
    fn RegEnumKeyExW(
        key: Hkey,
        index: u32,
        name: *mut u16,
        name_len: *mut u32,
        reserved: *mut u32,
        class: *mut u16,
        class_len: *mut u32,
        time: *mut c_void,
    ) -> i32;
    fn RegEnumValueW(
        key: Hkey,
        index: u32,
        name: *mut u16,
        name_len: *mut u32,
        reserved: *mut u32,
        kind: *mut u32,
        data: *mut u8,
        data_len: *mut u32,
    ) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub struct Key(Hkey);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

pub enum Value {
    Str(String),
    Dword(u32),
    Other,
}

impl Key {
    pub fn open_hklm(path: &str) -> Option<Key> {
        let mut h: Hkey = std::ptr::null_mut();
        let p = wide(path);
        let r = unsafe { RegOpenKeyExW(HKLM, p.as_ptr(), 0, KEY_READ | KEY_WOW64_64KEY, &mut h) };
        (r == 0).then_some(Key(h))
    }

    pub fn subkeys(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut buf = [0u16; 256];
        for i in 0.. {
            let mut len = buf.len() as u32;
            let r = unsafe {
                RegEnumKeyExW(
                    self.0,
                    i,
                    buf.as_mut_ptr(),
                    &mut len,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if r != 0 {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        out
    }

    /// Todos os valores da chave: (nome, valor).
    pub fn values(&self) -> Vec<(String, Value)> {
        let mut out = Vec::new();
        let mut name = [0u16; 512];
        let mut data = vec![0u8; 8192];
        for i in 0.. {
            let mut name_len = name.len() as u32;
            let mut data_len = data.len() as u32;
            let mut kind = 0u32;
            let r = unsafe {
                RegEnumValueW(
                    self.0,
                    i,
                    name.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null_mut(),
                    &mut kind,
                    data.as_mut_ptr(),
                    &mut data_len,
                )
            };
            if r == 234 {
                continue; // ERROR_MORE_DATA: valor grande demais, não interessa aqui
            }
            if r != 0 {
                break;
            }
            let n = String::from_utf16_lossy(&name[..name_len as usize]);
            let bytes = &data[..data_len as usize];
            let v = match kind {
                REG_SZ | REG_EXPAND_SZ | REG_MULTI_SZ => {
                    let w: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                    let s = String::from_utf16_lossy(&w);
                    Value::Str(s.trim_end_matches('\0').replace('\0', ";"))
                }
                REG_DWORD if bytes.len() >= 4 => Value::Dword(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])),
                _ => Value::Other,
            };
            out.push((n, v));
        }
        out
    }

    pub fn string(&self, name: &str) -> Option<String> {
        self.values().into_iter().find_map(|(n, v)| match v {
            Value::Str(s) if n.eq_ignore_ascii_case(name) => Some(s),
            _ => None,
        })
    }

    pub fn dword(&self, name: &str) -> Option<u32> {
        self.values().into_iter().find_map(|(n, v)| match v {
            Value::Dword(d) if n.eq_ignore_ascii_case(name) => Some(d),
            _ => None,
        })
    }
}
