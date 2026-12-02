//! Icono de la bandeja del sistema con menu "Abrir" / "Salir" (Shell_NotifyIcon).

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};

const WM_APP: u32 = 0x8000;
const TRAY_CALLBACK: u32 = WM_APP + 1;
const WM_CLOSE: u32 = 0x0010;
const WM_NULL: u32 = 0x0000;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_CONTEXTMENU: u32 = 0x007B;

const SW_HIDE: i32 = 0;
const SW_SHOWNORMAL: i32 = 1;

const ID_OPEN: usize = 1001;
const ID_QUIT: usize = 1002;

const TRAY_CLASS: &str = "EnergySwitcherTray";
/// Mensaje registrado en el sistema: lo usa una segunda instancia para pedir
/// que esta muestre la ventana que tiene oculta.
const WAKE_NAME: &str = "EnergySwitcher.ShowWindow.4C1E";
static WAKE_MESSAGE: AtomicU32 = AtomicU32::new(0);

const NIM_ADD: u32 = 0;
const NIM_DELETE: u32 = 2;
const NIF_MESSAGE: u32 = 0x1;
const NIF_ICON: u32 = 0x2;
const NIF_TIP: u32 = 0x4;

const TPM_RETURNCMD: u32 = 0x0100;
const TPM_RIGHTBUTTON: u32 = 0x0002;

static QUIT_REQUESTED: AtomicBool = AtomicBool::new(false);
static WAKE_UI: AtomicBool = AtomicBool::new(false);

pub fn quit_requested() -> bool {
    QUIT_REQUESTED.load(Ordering::SeqCst)
}

/// Consume el aviso de "muestra la ventana" pendiente, para que el hilo de la
/// interfaz lo confirme con los comandos de egui.
pub fn take_wake_request() -> bool {
    WAKE_UI.swap(false, Ordering::SeqCst)
}

fn wake_message() -> u32 {
    let cached = WAKE_MESSAGE.load(Ordering::Relaxed);
    if cached != 0 {
        return cached;
    }
    let id = unsafe { RegisterWindowMessageW(wide(WAKE_NAME).as_ptr()) };
    if id != 0 {
        WAKE_MESSAGE.store(id, Ordering::Relaxed);
    }
    id
}

/// Pide a otra instancia ya en marcha que muestre su ventana. Devuelve `true` si
/// encontro su ventana de bandeja y le entrego el aviso.
pub fn wake_existing_instance() -> bool {
    let message = wake_message();
    if message == 0 {
        return false;
    }
    unsafe {
        let hwnd = FindWindowW(wide(TRAY_CLASS).as_ptr(), ptr::null());
        if hwnd == 0 {
            return false;
        }
        PostMessageW(hwnd, message, 0, 0) != 0
    }
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Msg {
    hwnd: isize,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: Point,
    private: u32,
}

#[repr(C)]
struct WndClassW {
    style: u32,
    wnd_proc: Option<unsafe extern "system" fn(isize, u32, usize, isize) -> isize>,
    cls_extra: i32,
    wnd_extra: i32,
    instance: isize,
    icon: isize,
    cursor: isize,
    background: isize,
    menu_name: *const u16,
    class_name: *const u16,
}

#[repr(C)]
struct NotifyIconDataW {
    cb_size: u32,
    hwnd: isize,
    uid: u32,
    flags: u32,
    callback_message: u32,
    hicon: isize,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    timeout_or_version: u32,
    info_title: [u16; 64],
    info_flags: u32,
    guid_item: [u8; 16],
    balloon_icon: isize,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

static MAIN_WINDOW: AtomicIsize = AtomicIsize::new(0);

const WINDOW_TITLE: &str = "Energy Switcher";

unsafe extern "system" fn find_main_window(hwnd: isize, lparam: isize) -> i32 {
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid != GetCurrentProcessId() {
        return 1;
    }
    let mut buffer = [0u16; 128];
    let len = GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32);
    if len <= 0 {
        return 1;
    }
    if String::from_utf16_lossy(&buffer[..len as usize]) == WINDOW_TITLE {
        *(lparam as *mut isize) = hwnd;
        return 0;
    }
    1
}

/// Localiza la ventana principal enumerando las ventanas de este proceso.
fn main_window() -> Option<isize> {
    let cached = MAIN_WINDOW.load(Ordering::Relaxed);
    if cached != 0 && unsafe { IsWindow(cached) } != 0 {
        return Some(cached);
    }
    let mut found: isize = 0;
    unsafe {
        EnumWindows(
            Some(find_main_window),
            &mut found as *mut isize as isize,
        );
    }
    if found == 0 {
        None
    } else {
        MAIN_WINDOW.store(found, Ordering::Relaxed);
        Some(found)
    }
}

/// Oculta la ventana principal sin cerrar el proceso.
pub fn hide_main_window() {
    if let Some(hwnd) = main_window() {
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

fn show_main_window() {
    if let Some(hwnd) = main_window() {
        unsafe {
            ShowWindow(hwnd, SW_SHOWNORMAL);
            SetForegroundWindow(hwnd);
            InvalidateRect(hwnd, ptr::null(), 1);
        }
    }
}

unsafe fn show_menu(hwnd: isize) {
    let menu = CreatePopupMenu();
    if menu == 0 {
        return;
    }
    let open = wide("Abrir Energy Switcher");
    let quit = wide("Salir");
    AppendMenuW(menu, 0, ID_OPEN, open.as_ptr());
    AppendMenuW(menu, 0, ID_QUIT, quit.as_ptr());

    let mut point = Point { x: 0, y: 0 };
    GetCursorPos(&mut point);
    SetForegroundWindow(hwnd);

    let command = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        point.x,
        point.y,
        0,
        hwnd,
        ptr::null(),
    );
    DestroyMenu(menu);

    match command as usize {
        ID_OPEN => show_main_window(),
        ID_QUIT => {
            QUIT_REQUESTED.store(true, Ordering::SeqCst);
            if let Some(window) = main_window() {
                PostMessageW(window, WM_CLOSE, 0, 0);
            }
        }
        _ => {}
    }
    // Necesario para que el menu se cierre al hacer clic fuera.
    PostMessageW(hwnd, WM_NULL, 0, 0);
}

unsafe extern "system" fn wnd_proc(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize {
    if msg == wake_message() {
        show_main_window();
        WAKE_UI.store(true, Ordering::SeqCst);
        return 0;
    }
    if msg == TRAY_CALLBACK {
        match lparam as u32 {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                show_main_window();
                return 0;
            }
            WM_RBUTTONUP | WM_CONTEXTMENU => {
                show_menu(hwnd);
                return 0;
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Crea el icono de bandeja en su propio hilo con su bomba de mensajes.
pub fn spawn() {
    std::thread::spawn(|| unsafe {
        let instance = GetModuleHandleW(ptr::null());
        let class_name = wide(TRAY_CLASS);
        let class = WndClassW {
            style: 0,
            wnd_proc: Some(wnd_proc),
            cls_extra: 0,
            wnd_extra: 0,
            instance,
            icon: 0,
            cursor: 0,
            background: 0,
            menu_name: ptr::null(),
            class_name: class_name.as_ptr(),
        };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            class_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            instance,
            ptr::null_mut(),
        );
        if hwnd == 0 {
            return;
        }

        // El icono de la bandeja es el del propio ejecutable.
        let mut exe = [0u16; 512];
        let len = GetModuleFileNameW(0, exe.as_mut_ptr(), 512) as usize;
        let mut large: isize = 0;
        let mut small: isize = 0;
        if len > 0 && len < exe.len() {
            ExtractIconExW(exe.as_ptr(), 0, &mut large, &mut small, 1);
        }

        let mut data: NotifyIconDataW = std::mem::zeroed();
        data.cb_size = std::mem::size_of::<NotifyIconDataW>() as u32;
        data.hwnd = hwnd;
        data.uid = 1;
        data.flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.callback_message = TRAY_CALLBACK;
        let mut hicon = if large != 0 { large } else { small };
        if hicon == 0 {
            // Reserva: icono generico de aplicacion si el exe no llevara icono.
            hicon = LoadIconW(0, 32512 as *const u16);
        }
        data.hicon = hicon;
        for (slot, code) in data.tip.iter_mut().zip(wide("Energy Switcher")) {
            *slot = code;
        }
        Shell_NotifyIconW(NIM_ADD, &data);

        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Shell_NotifyIconW(NIM_DELETE, &data);
    });
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassW(class: *const WndClassW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: isize,
        menu: isize,
        instance: isize,
        param: *mut c_void,
    ) -> isize;
    fn DefWindowProcW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn CreatePopupMenu() -> isize;
    fn AppendMenuW(menu: isize, flags: u32, id: usize, text: *const u16) -> i32;
    fn DestroyMenu(menu: isize) -> i32;
    fn TrackPopupMenu(
        menu: isize,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: isize,
        rect: *const c_void,
    ) -> u32;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn SetForegroundWindow(hwnd: isize) -> i32;
    fn PostMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> i32;
    fn ShowWindow(hwnd: isize, command: i32) -> i32;
    fn IsWindow(hwnd: isize) -> i32;
    fn EnumWindows(
        callback: Option<unsafe extern "system" fn(isize, isize) -> i32>,
        lparam: isize,
    ) -> i32;
    fn GetWindowTextW(hwnd: isize, buffer: *mut u16, size: i32) -> i32;
    fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
    fn InvalidateRect(hwnd: isize, rect: *const c_void, erase: i32) -> i32;
    fn LoadIconW(instance: isize, name: *const u16) -> isize;
    fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
    fn RegisterWindowMessageW(name: *const u16) -> u32;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn Shell_NotifyIconW(message: u32, data: *const NotifyIconDataW) -> i32;
    fn ExtractIconExW(
        file: *const u16,
        index: i32,
        large: *mut isize,
        small: *mut isize,
        count: u32,
    ) -> u32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> isize;
    fn GetCurrentProcessId() -> u32;
    fn GetModuleFileNameW(module: isize, buffer: *mut u16, size: u32) -> u32;
}
