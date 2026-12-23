use super::registry::{read_dword, write_dword};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
};
use windows::core::w;

const PERSONALIZE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
const NOTIFICATIONS: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\PushNotifications";

pub fn is_dark() -> bool {
    read_dword(PERSONALIZE, "AppsUseLightTheme").map(|v| v == 0).unwrap_or(false)
}

pub fn set_dark(dark: bool) -> bool {
    let value = if dark { 0 } else { 1 };
    let apps = write_dword(PERSONALIZE, "AppsUseLightTheme", value);
    let system = write_dword(PERSONALIZE, "SystemUsesLightTheme", value);
    broadcast_theme_change();
    apps && system
}

fn broadcast_theme_change() {
    unsafe {
        let mut result = 0usize;
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("ImmersiveColorSet").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            200,
            Some(&mut result),
        );
    }
}

pub fn notifications_muted() -> bool {
    read_dword(NOTIFICATIONS, "ToastEnabled").map(|v| v == 0).unwrap_or(false)
}

pub fn set_notifications_muted(muted: bool) -> bool {
    write_dword(NOTIFICATIONS, "ToastEnabled", if muted { 0 } else { 1 })
}
