//! Acceso nativo a los planes de energia de Windows (powrprof.dll).

use std::ffi::c_void;
use std::ptr;

type Hkey = *mut c_void;

const ACCESS_SCHEME: u32 = 16;
const ERROR_SUCCESS: u32 = 0;

/// GUID de Windows con el mismo diseño en memoria que el tipo `GUID` de Win32.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Guid {
    pub d1: u32,
    pub d2: u16,
    pub d3: u16,
    pub d4: [u8; 8],
}

impl Guid {
    pub fn parse(s: &str) -> Option<Self> {
        let mut hex = [0u8; 32];
        let mut n = 0usize;
        for c in s.chars() {
            if c == '-' || c == '{' || c == '}' || c == ' ' {
                continue;
            }
            let d = c.to_digit(16)? as u8;
            if n == 32 {
                return None;
            }
            hex[n] = d;
            n += 1;
        }
        if n != 32 {
            return None;
        }
        let nib = |i: usize| u32::from(hex[i]);
        let d1 = (nib(0) << 28)
            | (nib(1) << 24)
            | (nib(2) << 20)
            | (nib(3) << 16)
            | (nib(4) << 12)
            | (nib(5) << 8)
            | (nib(6) << 4)
            | nib(7);
        let d2 = ((nib(8) << 12) | (nib(9) << 8) | (nib(10) << 4) | nib(11)) as u16;
        let d3 = ((nib(12) << 12) | (nib(13) << 8) | (nib(14) << 4) | nib(15)) as u16;
        let mut d4 = [0u8; 8];
        for k in 0..8 {
            d4[k] = (hex[16 + 2 * k] << 4) | hex[16 + 2 * k + 1];
        }
        Some(Self { d1, d2, d3, d4 })
    }

    pub fn from_bytes(b: &[u8]) -> Option<Self> {
        if b.len() < 16 {
            return None;
        }
        let d4 = [b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]];
        // En memoria el GUID guarda los tres primeros campos en little-endian.
        Some(Self {
            d1: u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            d2: u16::from_le_bytes([b[4], b[5]]),
            d3: u16::from_le_bytes([b[6], b[7]]),
            d4,
        })
    }
}

impl std::fmt::Display for Guid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:08x}-{:04x}-{:04x}-", self.d1, self.d2, self.d3)?;
        write!(f, "{:02x}{:02x}-", self.d4[0], self.d4[1])?;
        for b in &self.d4[2..] {
            write!(f, "{:02x}", b)?;
        }
        Ok(())
    }
}

pub struct PowerPlan {
    pub guid: Guid,
    pub name: String,
}

/// Enumera los planes de energia que Windows tiene creados.
pub fn list_plans() -> Vec<PowerPlan> {
    let mut plans = Vec::new();
    let mut index = 0u32;
    loop {
        let mut buf = [0u8; 16];
        let mut size = 16u32;
        let rc = unsafe {
            PowerEnumerate(
                ptr::null_mut(),
                ptr::null(),
                ptr::null(),
                ACCESS_SCHEME,
                index,
                buf.as_mut_ptr(),
                &mut size,
            )
        };
        if rc != ERROR_SUCCESS {
            break;
        }
        if let Some(guid) = Guid::from_bytes(&buf) {
            let name = friendly_name(&guid).unwrap_or_else(|| guid.to_string());
            plans.push(PowerPlan { guid, name });
        }
        index += 1;
        if index > 512 {
            break;
        }
    }
    plans
}

/// Nombre visible de un plan concreto.
pub fn plan_name(guid: &Guid) -> Option<String> {
    friendly_name(guid).or_else(|| {
        list_plans()
            .into_iter()
            .find(|p| p.guid == *guid)
            .map(|p| p.name)
    })
}

fn friendly_name(guid: &Guid) -> Option<String> {
    let mut size = 0u32;
    unsafe {
        PowerReadFriendlyName(
            ptr::null_mut(),
            guid,
            ptr::null(),
            ptr::null(),
            ptr::null_mut(),
            &mut size,
        );
    }
    if size == 0 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let mut size2 = size;
    let rc = unsafe {
        PowerReadFriendlyName(
            ptr::null_mut(),
            guid,
            ptr::null(),
            ptr::null(),
            buf.as_mut_ptr(),
            &mut size2,
        )
    };
    if rc != ERROR_SUCCESS {
        return None;
    }
    let chars: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let end = chars.iter().position(|&c| c == 0).unwrap_or(chars.len());
    let name = String::from_utf16_lossy(&chars[..end]).trim().to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

/// Plan activo ahora mismo.
pub fn active_plan() -> Option<Guid> {
    let mut raw: *mut Guid = ptr::null_mut();
    let rc = unsafe { PowerGetActiveScheme(ptr::null_mut(), &mut raw) };
    if rc != ERROR_SUCCESS || raw.is_null() {
        return None;
    }
    let guid = unsafe { *raw };
    unsafe {
        LocalFree(raw as *mut c_void);
    }
    Some(guid)
}

pub fn set_active_plan(guid: &Guid) -> Result<(), u32> {
    let rc = unsafe { PowerSetActiveScheme(ptr::null_mut(), guid) };
    if rc == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(rc)
    }
}

#[link(name = "powrprof")]
unsafe extern "system" {
    fn PowerEnumerate(
        root: Hkey,
        scheme: *const Guid,
        subgroup: *const Guid,
        access: u32,
        index: u32,
        buffer: *mut u8,
        size: *mut u32,
    ) -> u32;
    fn PowerReadFriendlyName(
        root: Hkey,
        scheme: *const Guid,
        subgroup: *const Guid,
        setting: *const Guid,
        buffer: *mut u8,
        size: *mut u32,
    ) -> u32;
    fn PowerGetActiveScheme(root: Hkey, guid: *mut *mut Guid) -> u32;
    fn PowerSetActiveScheme(root: Hkey, guid: *const Guid) -> u32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LocalFree(mem: *mut c_void) -> *mut c_void;
}
