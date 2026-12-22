use crate::autostart;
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
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW, GetCursorPos,
    GetMessageW, HICON, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED,
    MSG, PostMessageW, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTALIGN, TrackPopupMenu, TranslateMessage, WM_APP, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP,
    WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{PCWSTR, w};

const CALLBACK: u32 = WM_APP + 1;
const ICON_ID: u32 = 1;
const MENU_SETTINGS: usize = 1;
const MENU_DOCK: usize = 2;
const MENU_FOLDER: usize = 3;
const MENU_AUTOSTART: usize = 4;
const MENU_QUIT: usize = 5;

static PROXY: OnceLock<Mutex<EventLoopProxy<UserEvent>>> = OnceLock::new();
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static TASKBAR_CREATED: AtomicIsize = AtomicIsize::new(0);
pub static DOCK_VISIBLE: AtomicBool = AtomicBool::new(true);

pub fn action_for_menu_id(id: usize) -> Option<TrayAction> {
    match id {
        MENU_SETTINGS => Some(TrayAction::Settings),
        MENU_DOCK => Some(TrayAction::ToggleDock),
        MENU_FOLDER => Some(TrayAction::ConfigFolder),
        MENU_AUTOSTART => Some(TrayAction::ToggleAutostart),
        MENU_QUIT => Some(TrayAction::Quit),
        _ => None,
    }
}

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

fn show_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
        let _ = AppendMenuW(menu, MF_STRING, MENU_SETTINGS, w!("Settings..."));
        let _ = AppendMenuW(menu, MF_STRING | check(DOCK_VISIBLE.load(Ordering::Relaxed)), MENU_DOCK, w!("Show dock"));
        let _ = AppendMenuW(menu, MF_STRING | check(autostart::is_enabled()), MENU_AUTOSTART, w!("Start with Windows"));
        let _ = AppendMenuW(menu, MF_STRING, MENU_FOLDER, w!("Open config folder"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, w!("Quit Pomar"));
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        let _ = SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_BOTTOMALIGN | TPM_RIGHTALIGN | TPM_NONOTIFY,
            cursor.x,
            cursor.y,
            None,
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        if let Some(action) = action_for_menu_id(chosen.0 as usize) {
            send(action);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_map_to_actions() {
        assert_eq!(action_for_menu_id(MENU_SETTINGS), Some(TrayAction::Settings));
        assert_eq!(action_for_menu_id(MENU_DOCK), Some(TrayAction::ToggleDock));
        assert_eq!(action_for_menu_id(MENU_AUTOSTART), Some(TrayAction::ToggleAutostart));
        assert_eq!(action_for_menu_id(MENU_FOLDER), Some(TrayAction::ConfigFolder));
        assert_eq!(action_for_menu_id(MENU_QUIT), Some(TrayAction::Quit));
        assert_eq!(action_for_menu_id(0), None);
        assert_eq!(action_for_menu_id(99), None);
    }
}
