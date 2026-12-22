use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindow, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow,
    ShowWindow,
};
use windows::core::{HSTRING, PCWSTR, w};

pub fn open(path: &str, args: Option<&str>) {
    unsafe {
        let parameters = args.map(HSTRING::from);
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(path),
            parameters.as_ref().map(|p| PCWSTR(p.as_ptr())).unwrap_or(PCWSTR::null()),
            None,
            SW_SHOWNORMAL,
        );
    }
}

pub fn open_folder(path: &std::path::Path) {
    open(&path.to_string_lossy(), None);
}

pub fn window_alive(hwnd: isize) -> bool {
    unsafe { IsWindow(Some(HWND(hwnd as *mut _))).as_bool() }
}

pub fn activate(hwnd: isize) {
    unsafe {
        let target = HWND(hwnd as *mut _);
        if IsIconic(target).as_bool() {
            let _ = ShowWindow(target, SW_RESTORE);
        }
        if std::env::var_os("POMAR_NOATTACH").is_some() {
            let _ = SetForegroundWindow(target);
            return;
        }
        let foreground = GetForegroundWindow();
        let foreground_thread = GetWindowThreadProcessId(foreground, None);
        let current_thread = GetCurrentThreadId();
        let attached = foreground_thread != 0
            && foreground_thread != current_thread
            && AttachThreadInput(current_thread, foreground_thread, true).as_bool();
        let _ = SetForegroundWindow(target);
        if attached {
            let _ = AttachThreadInput(current_thread, foreground_thread, false);
        }
    }
}

pub fn reveal(path: &str) {
    let explorer = std::env::var_os("SystemRoot")
        .map(|root| std::path::PathBuf::from(root).join("explorer.exe"))
        .unwrap_or_else(|| std::path::PathBuf::from("explorer.exe"));
    let _ = std::process::Command::new(explorer).arg(format!("/select,{path}")).spawn();
}

pub fn open_directory(path: &str) {
    if !std::path::Path::new(path).is_dir() {
        return;
    }
    let explorer = std::env::var_os("SystemRoot")
        .map(|root| std::path::PathBuf::from(root).join("explorer.exe"))
        .unwrap_or_else(|| std::path::PathBuf::from("explorer.exe"));
    let mut target = path.trim_end_matches('\\').to_string();
    target.push('\\');
    let _ = std::process::Command::new(explorer).arg(target).spawn();
}
