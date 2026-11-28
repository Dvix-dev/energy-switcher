//! Arranque automatico con Windows mediante HKCU\...\Run.

use std::ffi::c_void;
use std::ptr;

const HKEY_CURRENT_USER: isize = 0x8000_0001;
const KEY_SET_VALUE: u32 = 0x0002;
const REG_SZ: u32 = 1;
const ERROR_SUCCESS: i32 = 0;

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "EnergySwitcher";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn launch_command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    // Arranca minimizada en la bandeja, sin mostrar la ventana.
    Some(format!("\"{}\" --hidden", exe.to_string_lossy()))
}

pub fn set_enabled(enabled: bool) {
    let key = wide(RUN_KEY);
    let name = wide(VALUE_NAME);
    unsafe {
        let mut hkey: isize = 0;
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            0,
            ptr::null_mut(),
            0,
            KEY_SET_VALUE,
            ptr::null(),
            &mut hkey,
            ptr::null_mut(),
        ) != ERROR_SUCCESS
        {
            return;
        }
        if enabled {
            if let Some(command) = launch_command() {
                let data = wide(&command);
                RegSetValueExW(
                    hkey,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    data.as_ptr() as *const u8,
                    (data.len() * 2) as u32,
                );
            }
        } else {
            RegDeleteValueW(hkey, name.as_ptr());
        }
        RegCloseKey(hkey);
    }
}

/// Deja el registro coherente con la configuracion (y con la ruta actual del exe).
pub fn sync(enabled: bool) {
    set_enabled(enabled);
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegCreateKeyExW(
        hkey: isize,
        sub_key: *const u16,
        reserved: u32,
        class: *mut u16,
        options: u32,
        sam: u32,
        security: *const c_void,
        result: *mut isize,
        disposition: *mut u32,
    ) -> i32;
    fn RegSetValueExW(
        hkey: isize,
        value_name: *const u16,
        reserved: u32,
        kind: u32,
        data: *const u8,
        size: u32,
    ) -> i32;
    fn RegDeleteValueW(hkey: isize, value_name: *const u16) -> i32;
    fn RegCloseKey(hkey: isize) -> i32;
}
