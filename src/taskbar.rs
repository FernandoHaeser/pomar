use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WAIT_TIMEOUT};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, DETACHED_PROCESS, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage};
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, FindWindowW, IsWindowVisible, SW_HIDE, SW_SHOWNA, ShowWindow};
use windows::core::w;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Saved {
    pub restore_autohide: bool,
    pub owner_pid: u32,
    #[serde(default)]
    pub hidden_by_window: bool,
}

static KEEP_HIDDEN: AtomicBool = AtomicBool::new(false);

pub fn hidden_by_window() -> bool {
    KEEP_HIDDEN.load(Ordering::Relaxed)
}

#[derive(PartialEq, Debug)]
pub enum Plan {
    Restore(bool),
    Hide { restore_autohide: bool },
    Nothing,
}

pub fn plan_begin(current_autohide: bool, saved: Option<Saved>, owner_alive: bool) -> Vec<Plan> {
    let mut steps = Vec::new();
    let mut effective = current_autohide;
    if let Some(saved) = saved {
        if !owner_alive {
            steps.push(Plan::Restore(saved.restore_autohide));
            effective = saved.restore_autohide;
        } else {
            return vec![Plan::Nothing];
        }
    }
    if effective {
        steps.push(Plan::Nothing);
    } else {
        steps.push(Plan::Hide { restore_autohide: false });
    }
    steps
}

fn state_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Pomar").join("taskbar-state.json")
}

fn read_saved() -> Option<Saved> {
    let text = std::fs::read_to_string(state_path()).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_saved(saved: &Saved) {
    let path = state_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(saved) {
        let _ = std::fs::write(path, text);
    }
}

fn clear_saved() {
    let _ = std::fs::remove_file(state_path());
}

fn data() -> APPBARDATA {
    let tray = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.unwrap_or(HWND(std::ptr::null_mut()));
    APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: tray, ..Default::default() }
}

pub fn autohide_enabled() -> bool {
    unsafe {
        let mut data = data();
        let state = SHAppBarMessage(ABM_GETSTATE, &mut data) as u32;
        state & ABS_AUTOHIDE != 0
    }
}

fn set_autohide(on: bool) {
    unsafe {
        let mut data = data();
        data.lParam = LPARAM(if on { ABS_AUTOHIDE as isize } else { 0 });
        SHAppBarMessage(ABM_SETSTATE, &mut data);
    }
}

fn tray_windows() -> Vec<HWND> {
    let mut found = Vec::new();
    unsafe {
        if let Ok(main) = FindWindowW(w!("Shell_TrayWnd"), None) {
            found.push(main);
        }
        let mut previous: Option<HWND> = None;
        while let Ok(next) = FindWindowExW(None, previous, w!("Shell_SecondaryTrayWnd"), None) {
            found.push(next);
            previous = Some(next);
        }
    }
    found
}

pub fn tray_visible() -> bool {
    tray_windows().iter().any(|hwnd| unsafe { IsWindowVisible(*hwnd).as_bool() })
}

fn set_tray_visible(visible: bool) {
    for hwnd in tray_windows() {
        unsafe {
            let _ = ShowWindow(hwnd, if visible { SW_SHOWNA } else { SW_HIDE });
        }
    }
}

fn start_keeper() {
    if KEEP_HIDDEN.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(|| {
        while KEEP_HIDDEN.load(Ordering::Relaxed) {
            for hwnd in tray_windows() {
                unsafe {
                    if IsWindowVisible(hwnd).as_bool() {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}

fn work_area_signature() -> (i32, i32, i32, i32) {
    let work = crate::placement::primary_monitor().work;
    (work.left, work.top, work.right, work.bottom)
}

fn autohide_took_effect(before: (i32, i32, i32, i32)) -> bool {
    for _ in 0..24 {
        if work_area_signature() != before {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    false
}

fn apply_restore(saved: &Saved) {
    KEEP_HIDDEN.store(false, Ordering::Relaxed);
    if saved.hidden_by_window {
        set_tray_visible(true);
    } else {
        set_autohide(saved.restore_autohide);
    }
    clear_saved();
}

fn process_alive(pid: u32) -> bool {
    if pid == std::process::id() {
        return true;
    }
    unsafe {
        match OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            Ok(handle) => {
                let alive = WaitForSingleObject(handle, 0) == WAIT_TIMEOUT;
                let _ = CloseHandle(handle);
                alive
            }
            Err(_) => false,
        }
    }
}

pub fn hide() -> bool {
    let saved = read_saved();
    let owner_alive = saved.map(|s| process_alive(s.owner_pid)).unwrap_or(false);
    let mut hidden = false;
    for step in plan_begin(autohide_enabled(), saved, owner_alive) {
        match step {
            Plan::Restore(_) => {
                if let Some(saved) = saved {
                    apply_restore(&saved);
                }
            }
            Plan::Hide { restore_autohide } => {
                let mut record = Saved { restore_autohide, owner_pid: std::process::id(), hidden_by_window: false };
                write_saved(&record);
                spawn_watchdog();
                let before = work_area_signature();
                set_autohide(true);
                if !autohide_took_effect(before) {
                    record.hidden_by_window = true;
                    write_saved(&record);
                    set_tray_visible(false);
                    start_keeper();
                }
                hidden = true;
            }
            Plan::Nothing => {}
        }
    }
    hidden
}

pub fn restore() {
    if let Some(saved) = read_saved() {
        apply_restore(&saved);
    }
}

pub fn restore_if_stuck() -> bool {
    match read_saved() {
        Some(saved) if !process_alive(saved.owner_pid) => {
            apply_restore(&saved);
            true
        }
        _ => false,
    }
}

fn spawn_watchdog() {
    use std::os::windows::process::CommandExt;
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe)
            .arg("--taskbar-watchdog")
            .arg(std::process::id().to_string())
            .creation_flags(CREATE_NO_WINDOW.0 | DETACHED_PROCESS.0)
            .spawn();
    }
}

pub fn watchdog(parent_pid: u32) {
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, parent_pid) {
            WaitForSingleObject(handle, u32::MAX);
            let _ = CloseHandle(handle);
        }
    }
    if let Some(saved) = read_saved() {
        if saved.owner_pid == parent_pid {
            apply_restore(&saved);
        }
    }
}

pub fn install_panic_restore() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore();
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_when_visible_and_no_saved_state() {
        assert_eq!(plan_begin(false, None, false), vec![Plan::Hide { restore_autohide: false }]);
    }

    #[test]
    fn does_nothing_when_user_already_autohides() {
        assert_eq!(plan_begin(true, None, false), vec![Plan::Nothing]);
    }

    #[test]
    fn stuck_state_from_dead_owner_is_restored_before_hiding() {
        let saved = Saved { restore_autohide: false, owner_pid: 1, hidden_by_window: false };
        assert_eq!(
            plan_begin(true, Some(saved), false),
            vec![Plan::Restore(false), Plan::Hide { restore_autohide: false }]
        );
    }

    #[test]
    fn stuck_state_keeps_users_original_autohide() {
        let saved = Saved { restore_autohide: true, owner_pid: 1, hidden_by_window: false };
        assert_eq!(plan_begin(true, Some(saved), false), vec![Plan::Restore(true), Plan::Nothing]);
    }

    #[test]
    fn live_owner_is_left_alone() {
        let saved = Saved { restore_autohide: false, owner_pid: 1, hidden_by_window: false };
        assert_eq!(plan_begin(true, Some(saved), true), vec![Plan::Nothing]);
    }

    #[test]
    fn saved_state_round_trips() {
        let saved = Saved { restore_autohide: true, owner_pid: 42, hidden_by_window: true };
        let text = serde_json::to_string(&saved).unwrap();
        assert_eq!(serde_json::from_str::<Saved>(&text).unwrap(), saved);
    }
}
