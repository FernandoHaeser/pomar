use windows::Win32::Foundation::{HWND, LPARAM, WPARAM, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, MF_SEPARATOR, MF_STRING, PostMessageW,
    SetForegroundWindow, TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu, WM_NULL,
};
use windows::core::w;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MenuAction {
    Open,
    Reload,
    OpenConfigFolder,
    Quit,
}

const ID_OPEN: usize = 1;
const ID_RELOAD: usize = 2;
const ID_FOLDER: usize = 3;
const ID_QUIT: usize = 4;

pub fn show(owner: HWND, on_item: bool) -> Option<MenuAction> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        if on_item {
            let _ = AppendMenuW(menu, MF_STRING, ID_OPEN, w!("Open"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        }
        let _ = AppendMenuW(menu, MF_STRING, ID_RELOAD, w!("Reload config"));
        let _ = AppendMenuW(menu, MF_STRING, ID_FOLDER, w!("Open config folder"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, ID_QUIT, w!("Quit Pomar"));

        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        let _ = SetForegroundWindow(owner);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_BOTTOMALIGN | TPM_NONOTIFY,
            cursor.x,
            cursor.y,
            None,
            owner,
            None,
        );
        let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        match chosen.0 as usize {
            ID_OPEN => Some(MenuAction::Open),
            ID_RELOAD => Some(MenuAction::Reload),
            ID_FOLDER => Some(MenuAction::OpenConfigFolder),
            ID_QUIT => Some(MenuAction::Quit),
            _ => None,
        }
    }
}
