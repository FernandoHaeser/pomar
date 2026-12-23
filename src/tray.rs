use crate::state::{TrayAction, UserEvent};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use tao::event_loop::EventLoopProxy;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetMessageW, HICON, IMAGE_ICON, LR_DEFAULTCOLOR,
    LoadImageW, MSG, RegisterClassW, RegisterWindowMessageW, TranslateMessage, WM_APP, WM_LBUTTONUP, WM_RBUTTONUP,
    WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{PCWSTR, w};

const CALLBACK: u32 = WM_APP + 1;
const ICON_ID: u32 = 1;

static PROXY: OnceLock<Mutex<EventLoopProxy<UserEvent>>> = OnceLock::new();
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static TASKBAR_CREATED: AtomicIsize = AtomicIsize::new(0);
pub static DOCK_VISIBLE: AtomicBool = AtomicBool::new(true);

fn send(action: TrayAction) {
    if let Some(proxy) = PROXY.get() {
        let _ = proxy.lock().unwrap().send_event(UserEvent::Tray(action));
    }
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ICON_ID,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: CALLBACK,
        ..Default::default()
    };
    unsafe {
        let module = GetModuleHandleW(None).unwrap_or_default();
        let small = windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
            windows::Win32::UI::WindowsAndMessaging::SM_CXSMICON,
        )
        .max(16);
        if let Ok(handle) = LoadImageW(
            Some(module.into()),
            PCWSTR(std::ptr::dangling::<u16>()),
            IMAGE_ICON,
            small,
            small,
            LR_DEFAULTCOLOR,
        ) {
            data.hIcon = HICON(handle.0);
        }
    }
    let tip: Vec<u16> = "Pomar".encode_utf16().collect();
    data.szTip[..tip.len()].copy_from_slice(&tip);
    data
}

fn show_menu(_hwnd: HWND) {
    let mut cursor = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut cursor);
    }
    if let Some(proxy) = PROXY.get() {
        let _ =
            proxy.lock().unwrap().send_event(UserEvent::OpenMenu(crate::menu::MenuKind::Tray, (cursor.x, cursor.y)));
    }
}

unsafe extern "system" fn tray_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == CALLBACK {
        match (lparam.0 & 0xFFFF) as u32 {
            WM_LBUTTONUP => send(TrayAction::Settings),
            WM_RBUTTONUP => show_menu(hwnd),
            _ => {}
        }
        return LRESULT(0);
    }
    let created = TASKBAR_CREATED.load(Ordering::Relaxed) as u32;
    if created != 0 && msg == created {
        let data = icon_data(hwnd);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
        }
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

pub fn spawn(proxy: EventLoopProxy<UserEvent>) {
    let _ = PROXY.set(Mutex::new(proxy));
    std::thread::spawn(|| unsafe {
        let module = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW {
            lpfnWndProc: Some(tray_proc),
            hInstance: module.into(),
            lpszClassName: w!("PomarTray"),
            ..Default::default()
        };
        RegisterClassW(&class);
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")) as isize, Ordering::Relaxed);
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("PomarTray"),
            w!("Pomar Tray"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module.into()),
            None,
        ) else {
            return;
        };
        WINDOW.store(hwnd.0 as isize, Ordering::Relaxed);
        let data = icon_data(hwnd);
        let _ = Shell_NotifyIconW(NIM_ADD, &data);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    });
}

pub fn remove() {
    let raw = WINDOW.load(Ordering::Relaxed);
    if raw == 0 {
        return;
    }
    let data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: HWND(raw as *mut std::ffi::c_void),
        uID: ICON_ID,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
    }
}
