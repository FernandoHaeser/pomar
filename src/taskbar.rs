use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WAIT_TIMEOUT};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, DETACHED_PROCESS, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, IsWindowVisible, SW_HIDE, SW_SHOWNA, ShowWindow,
};
use windows::core::w;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Saved {
    pub restore_autohide: bool,
    pub owner_pid: u32,
    #[serde(default)]
    pub hidden_by_window: bool,
    #[serde(default)]
    pub original_work: Option<[i32; 4]>,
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

pub fn tray_handle() -> isize {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.map(|hwnd| hwnd.0 as isize).unwrap_or(0)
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Area {
    pub fn array(self) -> [i32; 4] {
        [self.left, self.top, self.right, self.bottom]
    }
}

pub fn reclaim_tray_area(work: Area, monitor: Area, tray: Area) -> Area {
    let mut result = work;
    let width = tray.right - tray.left;
    let height = tray.bottom - tray.top;
    let monitor_width = monitor.right - monitor.left;
    let monitor_height = monitor.bottom - monitor.top;
    let spans_height = height >= monitor_height - 2;
    let spans_width = width >= monitor_width - 2;
    if spans_height && width < monitor_width / 2 {
        if tray.left <= monitor.left + 1 && work.left >= monitor.left + width {
            result.left = work.left - width;
        } else if tray.right >= monitor.right - 1 && work.right <= monitor.right - width {
            result.right = work.right + width;
        }
    } else if spans_width && height < monitor_height / 2 {
        if tray.top <= monitor.top + 1 && work.top >= monitor.top + height {
            result.top = work.top - height;
        } else if tray.bottom >= monitor.bottom - 1 && work.bottom <= monitor.bottom - height {
            result.bottom = work.bottom + height;
        }
    }
    result
}

fn set_work_area(work: [i32; 4]) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_SETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut rect = RECT { left: work[0], top: work[1], right: work[2], bottom: work[3] };
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_SETWORKAREA,
            0,
            Some(&mut rect as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
}

pub fn reclaim_hidden_tray_area() {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    if !hidden_by_window() {
        return;
    }
    let Ok(tray) = (unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }) else { return };
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(tray, &mut rect) }.is_err() {
        return;
    }
    let monitor = crate::placement::primary_monitor().full;
    let work = crate::desktop_icons::work_area();
    let wanted = reclaim_tray_area(
        Area { left: work[0], top: work[1], right: work[2], bottom: work[3] },
        Area { left: monitor.left, top: monitor.top, right: monitor.right, bottom: monitor.bottom },
        Area { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom },
    );
    if wanted.array() != work {
        set_work_area(wanted.array());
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
            reclaim_hidden_tray_area();
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}

pub fn visible_strip(monitor: Area, tray: Area) -> i32 {
    let width = tray.right.min(monitor.right) - tray.left.max(monitor.left);
    let height = tray.bottom.min(monitor.bottom) - tray.top.max(monitor.top);
    if width <= 0 || height <= 0 { 0 } else { width.min(height) }
}

const AUTOHIDE_STRIP_LIMIT: i32 = 6;

fn tray_strip_thickness() -> i32 {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    let Ok(tray) = (unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }) else { return 0 };
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(tray, &mut rect) }.is_err() {
        return 0;
    }
    let monitor = crate::placement::primary_monitor().full;
    visible_strip(
        Area { left: monitor.left, top: monitor.top, right: monitor.right, bottom: monitor.bottom },
        Area { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom },
    )
}

fn autohide_took_effect() -> bool {
    for _ in 0..24 {
        if autohide_enabled() && tray_strip_thickness() <= AUTOHIDE_STRIP_LIMIT {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    false
}

pub fn subtract_tray_area(monitor: Area, tray: Area) -> Area {
    let mut result = monitor;
    let width = tray.right - tray.left;
    let height = tray.bottom - tray.top;
    let monitor_width = monitor.right - monitor.left;
    let monitor_height = monitor.bottom - monitor.top;
    let spans_height = height >= monitor_height - 2;
    let spans_width = width >= monitor_width - 2;
    if spans_height && width < monitor_width / 2 {
        if tray.left <= monitor.left + 1 {
            result.left = monitor.left + width;
        } else if tray.right >= monitor.right - 1 {
            result.right = monitor.right - width;
        }
    } else if spans_width && height < monitor_height / 2 {
        if tray.top <= monitor.top + 1 {
            result.top = monitor.top + height;
        } else if tray.bottom >= monitor.bottom - 1 {
            result.bottom = monitor.bottom - height;
        }
    }
    result
}

pub fn shell_work_area() -> [i32; 4] {
    area_below_tray(hidden_by_window())
}

fn clean_work_area() -> [i32; 4] {
    area_below_tray(false)
}

fn area_below_tray(ignore_visibility: bool) -> [i32; 4] {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    let monitor = crate::placement::primary_monitor().full;
    let full = Area { left: monitor.left, top: monitor.top, right: monitor.right, bottom: monitor.bottom };
    if autohide_enabled() {
        return full.array();
    }
    let Ok(tray) = (unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }) else { return full.array() };
    let mut rect = RECT::default();
    if (ignore_visibility || unsafe { IsWindowVisible(tray) }.as_bool())
        && unsafe { GetWindowRect(tray, &mut rect) }.is_ok()
    {
        return subtract_tray_area(
            full,
            Area { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom },
        )
        .array();
    }
    full.array()
}

fn force_clean_work_area() {
    let wanted = clean_work_area();
    for _ in 0..6 {
        if crate::desktop_icons::work_area() == wanted {
            return;
        }
        set_work_area(wanted);
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
struct WorkGuard {
    owner_pid: u32,
}

fn guard_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Pomar").join("work-guard.json")
}

fn read_guard() -> Option<WorkGuard> {
    serde_json::from_str(&std::fs::read_to_string(guard_path()).ok()?).ok()
}

pub fn arm_work_guard() {
    let path = guard_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(&WorkGuard { owner_pid: std::process::id() }) {
        let _ = std::fs::write(path, text);
    }
    spawn_watchdog();
}

fn release_work_guard(only_owner: Option<u32>) -> bool {
    let Some(guard) = read_guard() else { return false };
    if only_owner.is_some_and(|pid| pid != guard.owner_pid) {
        return false;
    }
    force_clean_work_area();
    let _ = std::fs::remove_file(guard_path());
    true
}

fn apply_restore(saved: &Saved) {
    KEEP_HIDDEN.store(false, Ordering::Relaxed);
    if saved.hidden_by_window {
        set_tray_visible(true);
        force_clean_work_area();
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
                let mut record = Saved {
                    restore_autohide,
                    owner_pid: std::process::id(),
                    hidden_by_window: false,
                    original_work: None,
                };
                write_saved(&record);
                spawn_watchdog();
                set_autohide(true);
                if !autohide_took_effect() {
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

pub fn finish() {
    restore();
    release_work_guard(None);
}

pub fn restore_if_stuck() -> bool {
    let mut repaired = false;
    if let Some(saved) = read_saved()
        && !process_alive(saved.owner_pid)
    {
        apply_restore(&saved);
        repaired = true;
    }
    if let Some(guard) = read_guard()
        && !process_alive(guard.owner_pid)
    {
        repaired |= release_work_guard(Some(guard.owner_pid));
    }
    repaired
}

static WATCHDOG_SPAWNED: AtomicBool = AtomicBool::new(false);

fn spawn_watchdog() {
    use std::os::windows::process::CommandExt;
    if WATCHDOG_SPAWNED.swap(true, Ordering::Relaxed) {
        return;
    }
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
    if let Some(saved) = read_saved()
        && saved.owner_pid == parent_pid
    {
        apply_restore(&saved);
    }
    release_work_guard(Some(parent_pid));
}

pub fn install_panic_restore() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        finish();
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
        let saved = Saved { restore_autohide: false, owner_pid: 1, hidden_by_window: false, original_work: None };
        assert_eq!(
            plan_begin(true, Some(saved), false),
            vec![Plan::Restore(false), Plan::Hide { restore_autohide: false }]
        );
    }

    #[test]
    fn stuck_state_keeps_users_original_autohide() {
        let saved = Saved { restore_autohide: true, owner_pid: 1, hidden_by_window: false, original_work: None };
        assert_eq!(plan_begin(true, Some(saved), false), vec![Plan::Restore(true), Plan::Nothing]);
    }

    #[test]
    fn live_owner_is_left_alone() {
        let saved = Saved { restore_autohide: false, owner_pid: 1, hidden_by_window: false, original_work: None };
        assert_eq!(plan_begin(true, Some(saved), true), vec![Plan::Nothing]);
    }

    const MONITOR: Area = Area { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn hidden_left_taskbar_strip_returns_to_the_work_area() {
        let tray = Area { left: 0, top: 0, right: 48, bottom: 1080 };
        let work = Area { left: 48, top: 28, right: 1920, bottom: 1080 };
        assert_eq!(reclaim_tray_area(work, MONITOR, tray), Area { left: 0, top: 28, right: 1920, bottom: 1080 });
    }

    #[test]
    fn hidden_bottom_taskbar_returns_below_the_dock_reservation() {
        let tray = Area { left: 0, top: 1032, right: 1920, bottom: 1080 };
        let work = Area { left: 0, top: 28, right: 1920, bottom: 1032 };
        assert_eq!(reclaim_tray_area(work, MONITOR, tray).bottom, 1080);
    }

    #[test]
    fn right_and_top_taskbars_are_reclaimed() {
        let right = Area { left: 1872, top: 0, right: 1920, bottom: 1080 };
        assert_eq!(reclaim_tray_area(Area { left: 0, top: 0, right: 1872, bottom: 1080 }, MONITOR, right).right, 1920);
        let top = Area { left: 0, top: 0, right: 1920, bottom: 48 };
        assert_eq!(reclaim_tray_area(Area { left: 0, top: 48, right: 1920, bottom: 1080 }, MONITOR, top).top, 0);
    }

    #[test]
    fn reclaim_is_a_no_op_when_the_work_area_is_already_free() {
        let tray = Area { left: 0, top: 0, right: 48, bottom: 1080 };
        let free = Area { left: 0, top: 28, right: 1920, bottom: 1080 };
        assert_eq!(reclaim_tray_area(free, MONITOR, tray), free);
    }

    #[test]
    fn subtracting_the_tray_ignores_reservations_left_by_other_bars() {
        let left = Area { left: 0, top: 0, right: 48, bottom: 1080 };
        assert_eq!(subtract_tray_area(MONITOR, left), Area { left: 48, top: 0, right: 1920, bottom: 1080 });
        let bottom = Area { left: 0, top: 1032, right: 1920, bottom: 1080 };
        assert_eq!(subtract_tray_area(MONITOR, bottom).bottom, 1032);
        let right = Area { left: 1872, top: 0, right: 1920, bottom: 1080 };
        assert_eq!(subtract_tray_area(MONITOR, right).right, 1872);
        let top = Area { left: 0, top: 0, right: 1920, bottom: 48 };
        assert_eq!(subtract_tray_area(MONITOR, top).top, 48);
    }

    #[test]
    fn subtracting_then_reclaiming_returns_the_full_monitor() {
        let tray = Area { left: 0, top: 0, right: 48, bottom: 1080 };
        let work = subtract_tray_area(MONITOR, tray);
        assert_eq!(reclaim_tray_area(work, MONITOR, tray), MONITOR);
    }

    #[test]
    fn autohidden_tray_leaves_only_a_sliver_on_the_monitor() {
        let sliver = Area { left: 0, top: 1078, right: 1920, bottom: 1128 };
        assert_eq!(visible_strip(MONITOR, sliver), 2);
        let shown = Area { left: 0, top: 1032, right: 1920, bottom: 1080 };
        assert_eq!(visible_strip(MONITOR, shown), 48);
        let gone = Area { left: 0, top: 1080, right: 1920, bottom: 1128 };
        assert_eq!(visible_strip(MONITOR, gone), 0);
    }

    #[test]
    fn saved_state_round_trips() {
        let saved = Saved {
            restore_autohide: true,
            owner_pid: 42,
            hidden_by_window: true,
            original_work: Some([48, 0, 1920, 1080]),
        };
        let text = serde_json::to_string(&saved).unwrap();
        assert_eq!(serde_json::from_str::<Saved>(&text).unwrap(), saved);
    }
}
