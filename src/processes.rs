//! Listado de procesos en ejecucion mediante ToolHelp32 (kernel32.dll).

use std::ffi::c_void;

const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;

#[repr(C)]
struct ProcessEntry32W {
    dw_size: u32,
    cnt_usage: u32,
    th32_process_id: u32,
    th32_default_heap_id: usize,
    th32_module_id: u32,
    cnt_threads: u32,
    th32_parent_process_id: u32,
    pc_pri_class_base: i32,
    dw_flags: u32,
    sz_exe_file: [u16; 260],
}

/// Nombres de ejecutable de todos los procesos activos.
pub fn snapshot() -> Vec<String> {
    let mut names = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap as isize == -1 {
            return names;
        }
        let mut entry: ProcessEntry32W = std::mem::zeroed();
        entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let len = entry
                    .sz_exe_file
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.sz_exe_file.len());
                if len > 0 {
                    names.push(String::from_utf16_lossy(&entry.sz_exe_file[..len]));
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    names
}

/// Nombre normalizado para comparar: minusculas, sin ruta y sin `.exe`.
pub fn normalize(name: &str) -> String {
    let trimmed = name.trim().trim_matches('"').to_ascii_lowercase();
    let base = trimmed
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(trimmed.as_str())
        .trim_end()
        .to_string();
    base.strip_suffix(".exe").unwrap_or(&base).trim().to_string()
}

/// Conjunto normalizado de procesos en ejecucion; `None` si la consulta falla.
pub fn running_set() -> Option<std::collections::HashSet<String>> {
    let names = snapshot();
    if names.is_empty() {
        return None;
    }
    Some(names.iter().map(|n| normalize(n)).collect())
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> *mut c_void;
    fn Process32FirstW(snapshot: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
    fn Process32NextW(snapshot: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
}
