use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    MF_UNCHECKED, PostMessageW, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu,
    WM_NULL,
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
        let chosen =
            TrackPopupMenu(menu, TPM_RETURNCMD | TPM_BOTTOMALIGN | TPM_NONOTIFY, cursor.x, cursor.y, None, owner, None);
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

#[derive(Debug, Clone, PartialEq)]
pub enum DockMenuAction {
    ToggleAutoHide,
    ToggleMagnification,
    Position(&'static str),
    Settings,
}

pub struct DockMenuState {
    pub auto_hide: bool,
    pub magnification: bool,
    pub position: String,
}

const DOCK_AUTO_HIDE: usize = 20;
const DOCK_MAGNIFICATION: usize = 21;
const DOCK_LEFT: usize = 22;
const DOCK_BOTTOM: usize = 23;
const DOCK_RIGHT: usize = 24;
const DOCK_SETTINGS: usize = 25;

pub fn dock_action_for_id(id: usize) -> Option<DockMenuAction> {
    match id {
        DOCK_AUTO_HIDE => Some(DockMenuAction::ToggleAutoHide),
        DOCK_MAGNIFICATION => Some(DockMenuAction::ToggleMagnification),
        DOCK_LEFT => Some(DockMenuAction::Position("left")),
        DOCK_BOTTOM => Some(DockMenuAction::Position("bottom")),
        DOCK_RIGHT => Some(DockMenuAction::Position("right")),
        DOCK_SETTINGS => Some(DockMenuAction::Settings),
        _ => None,
    }
}

pub fn show_dock(owner: HWND, state: &DockMenuState) -> Option<DockMenuAction> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let submenu = CreatePopupMenu().ok()?;
        let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
        let hide_label = if state.auto_hide { w!("Turn Hiding Off") } else { w!("Turn Hiding On") };
        let _ = AppendMenuW(menu, MF_STRING, DOCK_AUTO_HIDE, hide_label);
        let _ = AppendMenuW(menu, MF_STRING | check(state.magnification), DOCK_MAGNIFICATION, w!("Magnification"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(submenu, MF_STRING | check(state.position == "left"), DOCK_LEFT, w!("Left"));
        let _ = AppendMenuW(submenu, MF_STRING | check(state.position == "bottom"), DOCK_BOTTOM, w!("Bottom"));
        let _ = AppendMenuW(submenu, MF_STRING | check(state.position == "right"), DOCK_RIGHT, w!("Right"));
        let _ = AppendMenuW(menu, MF_POPUP, submenu.0 as usize, w!("Position on Screen"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, DOCK_SETTINGS, w!("Dock Settings..."));
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        let _ = SetForegroundWindow(owner);
        let chosen =
            TrackPopupMenu(menu, TPM_RETURNCMD | TPM_BOTTOMALIGN | TPM_NONOTIFY, cursor.x, cursor.y, None, owner, None);
        let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        dock_action_for_id(chosen.0 as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_menu_ids_map_to_actions() {
        assert_eq!(dock_action_for_id(DOCK_AUTO_HIDE), Some(DockMenuAction::ToggleAutoHide));
        assert_eq!(dock_action_for_id(DOCK_LEFT), Some(DockMenuAction::Position("left")));
        assert_eq!(dock_action_for_id(DOCK_RIGHT), Some(DockMenuAction::Position("right")));
        assert_eq!(dock_action_for_id(DOCK_SETTINGS), Some(DockMenuAction::Settings));
        assert_eq!(dock_action_for_id(0), None);
    }
}
