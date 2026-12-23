use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, MAX_PATH};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GetClassNameW, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, PWSTR};

#[derive(Clone, Debug)]
pub struct RunningWindow {
    pub hwnd: isize,
    pub exe_path: String,
    pub exe_key: String,
    pub aumid: Option<String>,
    pub title: String,
}

const IGNORED_CLASSES: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];
const IGNORED_EXES: [&str; 1] = ["applicationframehost.exe"];

pub fn list(own_pid: u32) -> Vec<RunningWindow> {
    let mut windows: Vec<RunningWindow> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut windows as *mut _ as isize));
    }
    windows.retain(|w| {
        let name = w.exe_key.rsplit('\\').next().unwrap_or("");
        !IGNORED_EXES.contains(&name)
    });
    let _ = own_pid;
    windows
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let windows = unsafe { &mut *(lparam.0 as *mut Vec<RunningWindow>) };
    if let Some(window) = unsafe { inspect(hwnd) } {
        windows.push(window);
    }
    BOOL(1)
}

unsafe fn inspect(hwnd: HWND) -> Option<RunningWindow> {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return None;
        }
        let has_owner = GetWindow(hwnd, GW_OWNER).map(|h| !h.0.is_null()).unwrap_or(false);
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        let is_tool = ex_style & WS_EX_TOOLWINDOW.0 != 0;
        let is_app = ex_style & WS_EX_APPWINDOW.0 != 0;
        if (has_owner && !is_app) || (is_tool && !is_app) {
            return None;
        }
        if GetWindowTextLengthW(hwnd) == 0 {
            return None;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut _ as *mut _,
            std::mem::size_of::<u32>() as u32,
        );
        if cloaked != 0 {
            return None;
        }
        let mut class = [0u16; 128];
        let len = GetClassNameW(hwnd, &mut class) as usize;
        let class = String::from_utf16_lossy(&class[..len]);
        if IGNORED_CLASSES.contains(&class.as_str()) {
            return None;
        }
        let exe_path = process_path(hwnd)?;
        let host = crate::apps::normalize(&exe_path);
        let hosted = IGNORED_EXES.contains(&host.rsplit('\\').next().unwrap_or(""));
        let packaged = host.contains("\\windowsapps\\");
        let aumid = if hosted || packaged { window_aumid(hwnd) } else { None };
        let title = window_title(hwnd);
        if hosted {
            let aumid = aumid?;
            return Some(RunningWindow {
                hwnd: hwnd.0 as isize,
                exe_key: crate::pins::aumid_key(&aumid),
                exe_path: crate::pins::app_folder_path(&aumid),
                aumid: Some(aumid),
                title,
            });
        }
        Some(RunningWindow { hwnd: hwnd.0 as isize, exe_key: host, exe_path, aumid, title })
    }
}

unsafe fn window_title(hwnd: HWND) -> String {
    let mut buffer = [0u16; 256];
    let len = unsafe { GetWindowTextW(hwnd, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..len.min(buffer.len())])
}

unsafe fn window_aumid(hwnd: HWND) -> Option<String> {
    unsafe { window_property_aumid(hwnd).or_else(|| process_aumid(hwnd)) }
}

unsafe fn process_aumid(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 256];
        let mut length = buffer.len() as u32;
        let status = GetApplicationUserModelId(process, &mut length, Some(PWSTR(buffer.as_mut_ptr())));
        let _ = CloseHandle(process);
        if status.0 != 0 || length < 2 {
            return None;
        }
        Some(String::from_utf16_lossy(&buffer[..(length as usize - 1).min(buffer.len())]))
    }
}

unsafe fn window_property_aumid(hwnd: HWND) -> Option<String> {
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
        let mut value = store.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let text = PropVariantToStringAlloc(&value).ok();
        let result = text.as_ref().and_then(|pwstr| pwstr.to_string().ok()).filter(|id| !id.is_empty());
        if let Some(pwstr) = text {
            CoTaskMemFree(Some(pwstr.0 as *const _));
        }
        let _ = PropVariantClear(&mut value);
        result
    }
}

unsafe fn process_path(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; MAX_PATH as usize * 2];
        let mut size = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut size);
        let _ = CloseHandle(process);
        result.ok()?;
        Some(String::from_utf16_lossy(&buffer[..size as usize]))
    }
}
