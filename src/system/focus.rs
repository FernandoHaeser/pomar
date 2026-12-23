use windows::Win32::Foundation::{CloseHandle, HWND, MAX_PATH};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, IsWindow, PostMessageW, SC_MAXIMIZE, SC_MINIMIZE,
    SC_RESTORE, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_CLOSE, WM_SYSCOMMAND,
};
use windows::core::PWSTR;

#[derive(Clone, PartialEq, Debug)]
pub struct Foreground {
    pub hwnd: isize,
    pub name: String,
}

const SHELL_CLASSES: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

pub fn current(own_pid: u32) -> Option<Foreground> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == own_pid || pid == 0 {
            return None;
        }
        let mut class = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut class) as usize;
        let class_name = String::from_utf16_lossy(&class[..len]);
        if SHELL_CLASSES.contains(&class_name.as_str()) {
            return Some(Foreground { hwnd: hwnd.0 as isize, name: "Desktop".into() });
        }
        let name = process_display_name(pid).unwrap_or_else(|| "Application".into());
        Some(Foreground { hwnd: hwnd.0 as isize, name })
    }
}

fn process_display_name(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; MAX_PATH as usize];
        let mut length = buffer.len() as u32;
        let ok =
            QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut length).is_ok();
        let _ = CloseHandle(process);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&buffer[..length as usize]);
        Some(file_description(&path).unwrap_or_else(|| display_name_from_path(&path)))
    }
}

fn file_description(path: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    use windows::core::{HSTRING, PCWSTR};
    unsafe {
        let wide = HSTRING::from(path);
        let size = GetFileVersionInfoSizeW(&wide, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&wide, None, size, data.as_mut_ptr() as *mut _).ok()?;
        let mut translation: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut length = 0u32;
        if !VerQueryValueW(
            data.as_ptr() as *const _,
            windows::core::w!("\\VarFileInfo\\Translation"),
            &mut translation,
            &mut length,
        )
        .as_bool()
            || length < 4
        {
            return None;
        }
        let pair = std::slice::from_raw_parts(translation as *const u16, 2);
        let query = HSTRING::from(format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", pair[0], pair[1]));
        let mut value: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut value_length = 0u32;
        if !VerQueryValueW(data.as_ptr() as *const _, PCWSTR(query.as_ptr()), &mut value, &mut value_length).as_bool()
            || value_length == 0
        {
            return None;
        }
        let text = std::slice::from_raw_parts(value as *const u16, value_length as usize);
        let end = text.iter().position(|c| *c == 0).unwrap_or(text.len());
        let name = String::from_utf16_lossy(&text[..end]).trim().to_string();
        if name.is_empty() { None } else { Some(name) }
    }
}

pub fn display_name_from_path(path: &str) -> String {
    let stem = std::path::Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Application".into());
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => stem,
    }
}

const WINDOW_COMMAND_TIMEOUT_MS: u32 = 750;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowCommand {
    Minimize,
    Maximize,
    Restore,
    Close,
}

pub fn command(hwnd: isize, command: WindowCommand) {
    crate::log::write(&format!("window command {command:?} on {hwnd:#x}"));
    let hwnd = HWND(hwnd as *mut std::ffi::c_void);
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return;
        }
        let code = match command {
            WindowCommand::Minimize => SC_MINIMIZE,
            WindowCommand::Maximize => SC_MAXIMIZE,
            WindowCommand::Restore => SC_RESTORE,
            WindowCommand::Close => {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                return;
            }
        };
        let _ = SendMessageTimeoutW(
            hwnd,
            WM_SYSCOMMAND,
            WPARAM(code as usize),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            WINDOW_COMMAND_TIMEOUT_MS,
            None,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_name_capitalizes_stem() {
        assert_eq!(display_name_from_path("C:\\Windows\\notepad.exe"), "Notepad");
        assert_eq!(display_name_from_path("C:\\x\\Code.exe"), "Code");
    }
}
