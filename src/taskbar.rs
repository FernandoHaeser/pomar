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

pub struct NamedLock(windows::Win32::Foundation::HANDLE);

impl Drop for NamedLock {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Threading::ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

pub fn named_lock(name: &windows::core::HSTRING, timeout_ms: u32) -> Option<NamedLock> {
    use windows::Win32::Foundation::WAIT_OBJECT_0;
    use windows::Win32::System::Threading::CreateMutexW;
    unsafe {
        let handle = CreateMutexW(None, false, name).ok()?;
        let status = WaitForSingleObject(handle, timeout_ms);
        if status == WAIT_OBJECT_0 || status.0 == 0x80 {
            Some(NamedLock(handle))
        } else {
            let _ = CloseHandle(handle);
            None
        }
    }
}

fn record_lock() -> Option<NamedLock> {
    named_lock(&windows::core::HSTRING::from("Local\\PomarRecordLock"), 5000)
}

fn read_record<T: serde::de::DeserializeOwned>(path: &std::path::Path) -> Result<Option<T>, ()> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str::<T>(&text).map(Some).map_err(|_| ()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(()),
    }
}

fn write_atomically(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    let _lock = record_lock().ok_or_else(|| std::io::Error::other("could not lock the recovery records"))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("json.tmp");
    let mut file = std::fs::File::create(&temporary)?;
    std::io::Write::write_all(&mut file, text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&temporary, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temporary);
    })
}

fn write_saved(saved: &Saved) -> std::io::Result<()> {
    let text = serde_json::to_string(saved).map_err(std::io::Error::other)?;
    write_atomically(&state_path(), &text)
}

pub fn clear_saved_if_unchanged(path: &std::path::Path, expected: &Saved) -> bool {
    let Some(_lock) = record_lock() else { return false };
    match read_record::<Saved>(path) {
        Err(()) => false,
        Ok(Some(now)) if now != *expected => false,
        Ok(_) => std::fs::remove_file(path).is_ok(),
    }
}

pub fn remove_guard_if_owned_by(path: &std::path::Path, owner: u32) -> bool {
    let Some(_lock) = record_lock() else { return false };
    match read_record::<WorkGuard>(path) {
        Err(()) => false,
        Ok(Some(now)) if now.owner_pid != owner => false,
        Ok(_) => std::fs::remove_file(path).is_ok(),
    }
}

fn clear_saved() {
    let Some(_lock) = record_lock() else { return };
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

fn all_trays_visible() -> bool {
    let windows = tray_windows();
    !windows.is_empty() && windows.iter().all(|hwnd| unsafe { IsWindowVisible(*hwnd).as_bool() })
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

fn set_work_area(work: [i32; 4]) -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_SETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut rect = RECT { left: work[0], top: work[1], right: work[2], bottom: work[3] };
    unsafe {
        SystemParametersInfoW(
            SPI_SETWORKAREA,
            0,
            Some(&mut rect as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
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
    if wanted.array() != work && !set_work_area(wanted.array()) {
        crate::log::write("could not restore the work area");
    }
}

static KEEPER: std::sync::Mutex<Option<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(None);

pub fn stop_thread(flag: &AtomicBool, slot: &std::sync::Mutex<Option<std::thread::JoinHandle<()>>>) {
    flag.store(false, Ordering::Relaxed);
    let handle = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
    if let Some(handle) = handle
        && handle.thread().id() != std::thread::current().id()
    {
        let _ = handle.join();
    }
}

fn stop_keeper() {
    stop_thread(&KEEP_HIDDEN, &KEEPER);
}

fn start_keeper() {
    if KEEP_HIDDEN.swap(true, Ordering::Relaxed) {
        return;
    }
    let handle = std::thread::spawn(|| {
        while KEEP_HIDDEN.load(Ordering::Relaxed) {
            for hwnd in tray_windows() {
                unsafe {
                    if IsWindowVisible(hwnd).as_bool() {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                }
            }
            if !spawn_watchdog() {
                crate::log::write("the taskbar watchdog is gone and could not be restarted; restoring the taskbar");
                KEEP_HIDDEN.store(false, Ordering::Relaxed);
                restore_taskbar_now();
                break;
            }
            reclaim_hidden_tray_area();
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
    *KEEPER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(handle);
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

fn force_clean_work_area() -> bool {
    let wanted = clean_work_area();
    for _ in 0..6 {
        if crate::desktop_icons::work_area() == wanted {
            return true;
        }
        if !set_work_area(wanted) {
            crate::log::write("SPI_SETWORKAREA failed while cleaning the work area");
        }
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    crate::desktop_icons::work_area() == wanted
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

pub fn arm_work_guard() -> bool {
    let Ok(text) = serde_json::to_string(&WorkGuard { owner_pid: std::process::id() }) else { return false };
    if let Err(e) = write_atomically(&guard_path(), &text) {
        crate::log::write(&format!("could not record the work area guard: {e}"));
        return false;
    }
    if !spawn_watchdog() {
        let _ = std::fs::remove_file(guard_path());
        return false;
    }
    true
}

fn release_work_guard(only_owner: Option<u32>) -> bool {
    let Some(guard) = read_guard() else { return false };
    if only_owner.is_some_and(|pid| pid != guard.owner_pid) {
        return false;
    }
    if !force_clean_work_area() {
        crate::log::write("could not verify the work area; the guard was kept");
        return false;
    }
    remove_guard_if_owned_by(&guard_path(), guard.owner_pid);
    true
}

const RESTORE_ATTEMPTS: u32 = 10;
const RESTORE_PAUSE: std::time::Duration = std::time::Duration::from_millis(150);

pub trait Shell {
    fn set_autohide(&self, on: bool);
    fn autohide(&self) -> Option<bool>;
    fn set_tray_visible(&self, visible: bool);
    fn tray_visible(&self) -> bool;
    fn clean_work_area(&self) -> bool;
}

struct RealShell;

impl Shell for RealShell {
    fn set_autohide(&self, on: bool) {
        set_autohide(on);
    }

    fn autohide(&self) -> Option<bool> {
        let first = tray_handle();
        std::thread::sleep(std::time::Duration::from_millis(60));
        let second = tray_handle();
        if first == 0 || first != second {
            return None;
        }
        Some(autohide_enabled())
    }

    fn set_tray_visible(&self, visible: bool) {
        set_tray_visible(visible);
    }

    fn tray_visible(&self) -> bool {
        all_trays_visible()
    }

    fn clean_work_area(&self) -> bool {
        force_clean_work_area()
    }
}

pub fn restore_shell(shell: &dyn Shell, saved: &Saved, attempts: u32, pause: std::time::Duration) -> bool {
    for attempt in 0..attempts {
        let mut work_ok = true;
        if shell.autohide().is_some_and(|current| current != saved.restore_autohide) {
            shell.set_autohide(saved.restore_autohide);
        }
        if !shell.tray_visible() {
            shell.set_tray_visible(true);
        }
        if saved.hidden_by_window && !shell.clean_work_area() {
            work_ok = false;
        }
        let autohide_ok = shell.autohide() == Some(saved.restore_autohide);
        let tray_ok = shell.tray_visible();
        if autohide_ok && tray_ok && work_ok {
            return true;
        }
        if attempt + 1 < attempts {
            std::thread::sleep(pause);
        }
    }
    false
}

fn restore_taskbar_now() {
    if let Some(saved) = read_saved() {
        let restored = restore_shell(&RealShell, &saved, RESTORE_ATTEMPTS, RESTORE_PAUSE);
        if restored {
            clear_saved();
        }
    }
}

fn apply_restore(saved: &Saved) -> bool {
    stop_keeper();
    if restore_shell(&RealShell, saved, RESTORE_ATTEMPTS, RESTORE_PAUSE) {
        clear_saved_if_unchanged(&state_path(), saved);
        true
    } else {
        crate::log::write("could not verify the taskbar restoration; the recovery record was kept");
        false
    }
}

pub fn hide_sequence(
    shell: &dyn Shell,
    record: Saved,
    write: &mut dyn FnMut(&Saved) -> bool,
    spawn_guard: &mut dyn FnMut() -> bool,
    took_effect: &mut dyn FnMut() -> bool,
    clear: &mut dyn FnMut(),
    start_keeper: &mut dyn FnMut(),
) -> bool {
    let mut record = record;
    if !write(&record) {
        return false;
    }
    if !spawn_guard() {
        if restore_shell(shell, &record, RESTORE_ATTEMPTS, RESTORE_PAUSE) {
            clear();
        }
        return false;
    }
    shell.set_autohide(true);
    if took_effect() {
        return true;
    }
    let before_window_flag = record;
    record.hidden_by_window = true;
    if !write(&record) {
        if restore_shell(shell, &before_window_flag, RESTORE_ATTEMPTS, RESTORE_PAUSE) {
            clear();
        }
        return false;
    }
    shell.set_tray_visible(false);
    start_keeper();
    true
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
                if let Some(saved) = saved
                    && !apply_restore(&saved)
                {
                    return false;
                }
            }
            Plan::Hide { restore_autohide } => {
                stop_keeper();
                let record = Saved {
                    restore_autohide,
                    owner_pid: std::process::id(),
                    hidden_by_window: false,
                    original_work: None,
                };
                hidden = hide_sequence(
                    &RealShell,
                    record,
                    &mut |saved| match write_saved(saved) {
                        Ok(()) => true,
                        Err(e) => {
                            crate::log::write(&format!("could not record the taskbar state: {e}"));
                            false
                        }
                    },
                    &mut spawn_watchdog,
                    &mut autohide_took_effect,
                    &mut clear_saved,
                    &mut start_keeper,
                );
            }
            Plan::Nothing => {}
        }
    }
    hidden
}

pub fn reapply_hide() -> bool {
    stop_keeper();
    let Some(saved) = read_saved().filter(|saved| saved.owner_pid == std::process::id()) else { return hide() };
    let record = Saved { hidden_by_window: false, ..saved };
    hide_sequence(
        &RealShell,
        record,
        &mut |saved| write_saved(saved).is_ok(),
        &mut spawn_watchdog,
        &mut autohide_took_effect,
        &mut clear_saved,
        &mut start_keeper,
    )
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
        repaired = apply_restore(&saved);
    }
    if let Some(guard) = read_guard()
        && !process_alive(guard.owner_pid)
    {
        repaired |= release_work_guard(Some(guard.owner_pid));
    }
    repaired
}

static WATCHDOG: std::sync::Mutex<Option<std::process::Child>> = std::sync::Mutex::new(None);

fn ready_event_name(parent_pid: u32) -> windows::core::HSTRING {
    windows::core::HSTRING::from(format!("Local\\PomarWatchdogReady-{parent_pid}"))
}

pub fn ensure_watchdog(
    slot: &mut Option<std::process::Child>,
    launch: &mut dyn FnMut() -> Option<std::process::Child>,
    ready: &mut dyn FnMut(&mut std::process::Child) -> bool,
) -> bool {
    if let Some(child) = slot.as_mut() {
        if matches!(child.try_wait(), Ok(None)) {
            return true;
        }
        *slot = None;
    }
    let Some(mut child) = launch() else { return false };
    if ready(&mut child) && matches!(child.try_wait(), Ok(None)) {
        *slot = Some(child);
        return true;
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}

pub fn wait_for_signal(
    event: windows::Win32::Foundation::HANDLE,
    child: &mut std::process::Child,
    timeout: std::time::Duration,
) -> bool {
    use windows::Win32::Foundation::WAIT_OBJECT_0;
    let started = std::time::Instant::now();
    while started.elapsed() < timeout {
        if unsafe { WaitForSingleObject(event, 50) } == WAIT_OBJECT_0 {
            return true;
        }
        if !matches!(child.try_wait(), Ok(None)) {
            return false;
        }
    }
    false
}

fn spawn_watchdog() -> bool {
    use std::os::windows::process::CommandExt;
    use windows::Win32::System::Threading::CreateEventW;
    let mut slot = WATCHDOG.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Ok(exe) = std::env::current_exe() else { return false };
    let pid = std::process::id();
    let Ok(event) = (unsafe { CreateEventW(None, true, false, &ready_event_name(pid)) }) else { return false };
    let mut launch = || match std::process::Command::new(&exe)
        .arg("--taskbar-watchdog")
        .arg(pid.to_string())
        .creation_flags(CREATE_NO_WINDOW.0 | DETACHED_PROCESS.0)
        .spawn()
    {
        Ok(child) => Some(child),
        Err(e) => {
            crate::log::write(&format!("could not start the taskbar watchdog: {e}"));
            None
        }
    };
    let mut ready = |child: &mut std::process::Child| {
        let confirmed = wait_for_signal(event, child, std::time::Duration::from_secs(5));
        if !confirmed {
            crate::log::write("the taskbar watchdog did not confirm that it is watching this process");
        }
        confirmed
    };
    let result = ensure_watchdog(&mut slot, &mut launch, &mut ready);
    unsafe {
        let _ = CloseHandle(event);
    }
    result
}

pub fn watchdog(parent_pid: u32) {
    use windows::Win32::Foundation::ERROR_INVALID_PARAMETER;
    use windows::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, SetEvent};
    let handle = match unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, parent_pid) } {
        Ok(handle) => handle,
        Err(e) if e.code() == windows::core::HRESULT::from_win32(ERROR_INVALID_PARAMETER.0) => {
            recover_after_exit(parent_pid);
            return;
        }
        Err(_) => return,
    };
    let signaled = unsafe {
        match OpenEventW(EVENT_MODIFY_STATE, false, &ready_event_name(parent_pid)) {
            Ok(event) => {
                let ok = SetEvent(event).is_ok();
                let _ = CloseHandle(event);
                ok
            }
            Err(_) => false,
        }
    };
    if !signaled {
        unsafe {
            let _ = CloseHandle(handle);
        }
        return;
    }
    unsafe {
        WaitForSingleObject(handle, u32::MAX);
        let _ = CloseHandle(handle);
    }
    recover_after_exit(parent_pid);
}

fn recover_after_exit(parent_pid: u32) {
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

    fn cmd(args: &[&str]) -> Option<std::process::Child> {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        std::process::Command::new(format!("{root}\\System32\\cmd.exe")).args(args).spawn().ok()
    }

    #[test]
    fn a_watchdog_that_never_confirms_is_killed_and_not_remembered() {
        let mut slot = None;
        let mut launch = || cmd(&["/C", "ping", "-n", "30", "127.0.0.1", ">nul"]);
        let mut never = |_: &mut std::process::Child| false;
        assert!(!ensure_watchdog(&mut slot, &mut launch, &mut never));
        assert!(slot.is_none());
    }

    #[test]
    fn a_watchdog_that_dies_after_confirming_is_replaced_instead_of_trusted() {
        let mut slot = None;
        let mut launch = || cmd(&["/C", "exit", "0"]);
        let mut wait_then_confirm = |child: &mut std::process::Child| {
            let _ = child.wait();
            true
        };
        assert!(!ensure_watchdog(&mut slot, &mut launch, &mut wait_then_confirm));
        let mut confirm = |_: &mut std::process::Child| true;
        let mut launch_long = || cmd(&["/C", "ping", "-n", "30", "127.0.0.1", ">nul"]);
        assert!(ensure_watchdog(&mut slot, &mut launch_long, &mut confirm));
        let first = slot.as_ref().map(|c| c.id());
        let mut unexpected = || -> Option<std::process::Child> { panic!("a living watchdog must be reused") };
        assert!(ensure_watchdog(&mut slot, &mut unexpected, &mut confirm));
        assert_eq!(slot.as_ref().map(|c| c.id()), first);
        if let Some(child) = slot.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let mut relaunch = || cmd(&["/C", "ping", "-n", "30", "127.0.0.1", ">nul"]);
        assert!(ensure_watchdog(&mut slot, &mut relaunch, &mut confirm));
        if let Some(child) = slot.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    #[test]
    fn the_signal_wait_requires_the_event_and_a_living_child() {
        use windows::Win32::System::Threading::{CreateEventW, SetEvent};
        let event = unsafe { CreateEventW(None, true, false, None) }.unwrap();
        let mut child = cmd(&["/C", "ping", "-n", "30", "127.0.0.1", ">nul"]).unwrap();
        assert!(!wait_for_signal(event, &mut child, std::time::Duration::from_millis(200)));
        unsafe {
            let _ = SetEvent(event);
        }
        assert!(wait_for_signal(event, &mut child, std::time::Duration::from_millis(200)));
        let _ = child.kill();
        let _ = child.wait();
        unsafe {
            let _ = CloseHandle(event);
        }
    }

    use std::cell::RefCell;

    struct FakeShell {
        autohide: RefCell<bool>,
        tray: RefCell<bool>,
        autohide_applies_after: RefCell<u32>,
        log: RefCell<Vec<String>>,
        cleaned: RefCell<u32>,
        unavailable_reads: RefCell<u32>,
        ignore_turning_off: bool,
        work_clean: RefCell<bool>,
        tray_locked: RefCell<bool>,
    }

    impl FakeShell {
        fn new(autohide: bool, tray: bool, delay: u32) -> FakeShell {
            FakeShell {
                autohide: RefCell::new(autohide),
                tray: RefCell::new(tray),
                autohide_applies_after: RefCell::new(delay),
                log: RefCell::new(Vec::new()),
                cleaned: RefCell::new(0),
                unavailable_reads: RefCell::new(0),
                ignore_turning_off: false,
                work_clean: RefCell::new(true),
                tray_locked: RefCell::new(false),
            }
        }
    }

    impl Shell for FakeShell {
        fn set_autohide(&self, on: bool) {
            self.log.borrow_mut().push(format!("autohide={on}"));
            let mut delay = self.autohide_applies_after.borrow_mut();
            if *delay > 0 {
                *delay -= 1;
            } else if self.ignore_turning_off && !on {
            } else {
                *self.autohide.borrow_mut() = on;
            }
        }

        fn autohide(&self) -> Option<bool> {
            let mut unavailable = self.unavailable_reads.borrow_mut();
            if *unavailable > 0 {
                *unavailable -= 1;
                return None;
            }
            Some(*self.autohide.borrow())
        }

        fn set_tray_visible(&self, visible: bool) {
            self.log.borrow_mut().push(format!("tray={visible}"));
            if *self.tray_locked.borrow() {
                return;
            }
            *self.tray.borrow_mut() = visible;
        }

        fn tray_visible(&self) -> bool {
            *self.tray.borrow()
        }

        fn clean_work_area(&self) -> bool {
            *self.cleaned.borrow_mut() += 1;
            *self.work_clean.borrow()
        }
    }

    fn record(hidden_by_window: bool, restore_autohide: bool) -> Saved {
        Saved { restore_autohide, owner_pid: 1, hidden_by_window, original_work: None }
    }

    const NO_PAUSE: std::time::Duration = std::time::Duration::from_millis(0);

    #[test]
    fn restoring_a_window_hidden_taskbar_also_restores_autohide_independently() {
        let shell = FakeShell::new(true, false, 0);
        assert!(restore_shell(&shell, &record(true, false), 3, NO_PAUSE));
        assert_eq!(shell.autohide(), Some(false));
        assert!(shell.tray_visible());
        assert!(*shell.cleaned.borrow() >= 1);
    }

    #[test]
    fn restoring_leaves_a_visible_tray_alone() {
        let shell = FakeShell::new(true, true, 0);
        assert!(restore_shell(&shell, &record(false, false), 3, NO_PAUSE));
        assert!(!shell.log.borrow().iter().any(|entry| entry.starts_with("tray=")));
    }

    #[test]
    fn a_tray_hidden_by_the_old_thread_is_shown_even_when_the_record_says_it_was_not() {
        let shell = FakeShell::new(false, false, 0);
        assert!(restore_shell(&shell, &record(false, false), 3, NO_PAUSE));
        assert!(shell.tray_visible());
        assert!(shell.log.borrow().iter().any(|entry| entry == "tray=true"));
    }

    #[test]
    fn restoration_is_not_confirmed_while_a_tray_cannot_be_shown() {
        let shell = FakeShell::new(false, false, 0);
        *shell.tray_locked.borrow_mut() = true;
        assert!(!restore_shell(&shell, &record(false, false), 3, NO_PAUSE));
    }

    #[test]
    fn comparing_and_deleting_the_record_cannot_interleave_with_a_newer_owners_write() {
        let dir = std::env::temp_dir().join(format!("pomar-record-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("taskbar-state.json");
        let old = Saved { restore_autohide: false, owner_pid: 10, hidden_by_window: false, original_work: None };
        let new = Saved { owner_pid: 20, ..old };
        std::fs::write(&path, serde_json::to_string(&old).unwrap()).unwrap();
        let lock = record_lock().unwrap();
        let racing = {
            let path = path.clone();
            std::thread::spawn(move || clear_saved_if_unchanged(&path, &old))
        };
        std::thread::sleep(std::time::Duration::from_millis(300));
        std::fs::write(&path, serde_json::to_string(&new).unwrap()).unwrap();
        drop(lock);
        assert!(!racing.join().unwrap());
        assert!(path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unreadable_record_is_never_deleted_by_the_compare_and_clear_helpers() {
        let dir = std::env::temp_dir().join(format!("pomar-unreadable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let old = Saved { restore_autohide: false, owner_pid: 10, hidden_by_window: false, original_work: None };
        let path = dir.join("taskbar-state.json");
        std::fs::write(&path, "{ half written").unwrap();
        assert!(!clear_saved_if_unchanged(&path, &old));
        assert!(path.exists());
        let guard = dir.join("work-guard.json");
        std::fs::write(&guard, "[]").unwrap();
        assert!(!remove_guard_if_owned_by(&guard, 10));
        assert!(guard.exists());
        let locked = {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::remove_file(&path).unwrap();
            std::fs::write(&path, serde_json::to_string(&old).unwrap()).unwrap();
            std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap()
        };
        assert!(!clear_saved_if_unchanged(&path, &old));
        drop(locked);
        assert!(clear_saved_if_unchanged(&path, &old));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stale_watchdog_does_not_clear_a_record_written_by_a_newer_owner() {
        let dir = std::env::temp_dir().join(format!("pomar-generation-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("taskbar-state.json");
        let old = Saved { restore_autohide: false, owner_pid: 10, hidden_by_window: false, original_work: None };
        let new = Saved { owner_pid: 20, ..old };
        std::fs::write(&path, serde_json::to_string(&new).unwrap()).unwrap();
        assert!(!clear_saved_if_unchanged(&path, &old));
        assert!(path.exists());
        assert!(clear_saved_if_unchanged(&path, &new));
        assert!(!path.exists());
        let guard = dir.join("work-guard.json");
        std::fs::write(&guard, serde_json::to_string(&WorkGuard { owner_pid: 20 }).unwrap()).unwrap();
        assert!(!remove_guard_if_owned_by(&guard, 10));
        assert!(guard.exists());
        assert!(remove_guard_if_owned_by(&guard, 20));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_late_autohide_change_is_retried_until_it_takes_effect() {
        let shell = FakeShell::new(true, true, 2);
        assert!(restore_shell(&shell, &record(false, false), 5, NO_PAUSE));
        assert_eq!(shell.autohide(), Some(false));
    }

    #[test]
    fn restoration_reports_failure_when_the_shell_never_cooperates() {
        let shell = FakeShell::new(true, true, 100);
        assert!(!restore_shell(&shell, &record(false, false), 3, NO_PAUSE));
    }

    #[test]
    fn hide_does_not_touch_the_shell_when_the_record_cannot_be_written() {
        let shell = FakeShell::new(false, true, 0);
        let hidden = hide_sequence(
            &shell,
            record(false, false),
            &mut |_| false,
            &mut || true,
            &mut || true,
            &mut || {},
            &mut || {},
        );
        assert!(!hidden);
        assert!(shell.log.borrow().is_empty());
    }

    #[test]
    fn hide_does_not_touch_the_shell_when_the_watchdog_cannot_start() {
        let shell = FakeShell::new(false, true, 0);
        let mut cleared = false;
        let hidden = hide_sequence(
            &shell,
            record(false, false),
            &mut |_| true,
            &mut || false,
            &mut || true,
            &mut || cleared = true,
            &mut || {},
        );
        assert!(!hidden);
        assert!(cleared);
        assert!(shell.log.borrow().is_empty());
    }

    #[test]
    fn a_reapply_without_a_watchdog_shows_the_hidden_tray_before_dropping_the_record() {
        let shell = FakeShell::new(false, false, 0);
        let mut cleared = false;
        let hidden = hide_sequence(
            &shell,
            record(false, false),
            &mut |_| true,
            &mut || false,
            &mut || true,
            &mut || cleared = true,
            &mut || {},
        );
        assert!(!hidden);
        assert!(*shell.tray.borrow());
        assert!(cleared);
    }

    #[test]
    fn a_reapply_without_a_watchdog_keeps_the_record_when_the_tray_cannot_be_shown() {
        let shell = FakeShell::new(false, false, 0);
        *shell.tray_locked.borrow_mut() = true;
        let mut cleared = false;
        let hidden = hide_sequence(
            &shell,
            record(false, false),
            &mut |_| true,
            &mut || false,
            &mut || true,
            &mut || cleared = true,
            &mut || {},
        );
        assert!(!hidden);
        assert!(!cleared);
    }

    #[test]
    fn late_autohide_failure_records_the_window_flag_before_hiding_the_window() {
        let shell = FakeShell::new(false, true, 0);
        let writes = RefCell::new(Vec::new());
        let hidden = hide_sequence(
            &shell,
            record(false, false),
            &mut |saved| {
                writes.borrow_mut().push((saved.hidden_by_window, shell.log.borrow().clone()));
                true
            },
            &mut || true,
            &mut || false,
            &mut || {},
            &mut || {},
        );
        assert!(hidden);
        let writes = writes.borrow();
        assert_eq!(writes.len(), 2);
        assert_eq!(writes[0], (false, Vec::new()));
        assert_eq!(writes[1], (true, vec!["autohide=true".to_string()]));
        assert_eq!(shell.log.borrow().last().map(String::as_str), Some("tray=false"));
    }

    #[test]
    fn failing_to_record_the_window_flag_undoes_the_autohide_change() {
        let shell = FakeShell::new(false, true, 0);
        let calls = RefCell::new(0);
        let mut cleared = false;
        let hidden = hide_sequence(
            &shell,
            record(false, false),
            &mut |_| {
                *calls.borrow_mut() += 1;
                *calls.borrow() == 1
            },
            &mut || true,
            &mut || false,
            &mut || cleared = true,
            &mut || {},
        );
        assert!(!hidden);
        assert!(cleared);
        assert_eq!(shell.autohide(), Some(false));
        assert!(shell.tray_visible());
    }

    #[test]
    fn an_unavailable_shell_state_is_never_read_as_visible_or_zero() {
        let shell = FakeShell::new(true, true, 0);
        *shell.unavailable_reads.borrow_mut() = 1000;
        assert!(!restore_shell(&shell, &record(false, false), 3, NO_PAUSE));
        assert!(shell.log.borrow().is_empty());
        *shell.unavailable_reads.borrow_mut() = 2;
        assert!(restore_shell(&shell, &record(false, false), 5, NO_PAUSE));
        assert_eq!(shell.autohide(), Some(false));
    }

    #[test]
    fn restoration_fails_while_the_work_area_cannot_be_cleaned() {
        let shell = FakeShell::new(true, false, 0);
        *shell.work_clean.borrow_mut() = false;
        assert!(!restore_shell(&shell, &record(true, false), 3, NO_PAUSE));
        assert_eq!(*shell.cleaned.borrow(), 3);
        *shell.work_clean.borrow_mut() = true;
        assert!(restore_shell(&shell, &record(true, false), 3, NO_PAUSE));
    }

    #[test]
    fn a_hide_can_be_reapplied_from_the_existing_record_after_the_shell_restarted() {
        let shell = FakeShell::new(false, true, 0);
        let mut writes = 0;
        let hidden = hide_sequence(
            &shell,
            record(false, true),
            &mut |saved| {
                writes += 1;
                saved.restore_autohide
            },
            &mut || true,
            &mut || true,
            &mut || {},
            &mut || {},
        );
        assert!(hidden);
        assert_eq!(writes, 1);
        assert_eq!(shell.autohide(), Some(true));
    }

    #[test]
    fn a_rollback_that_cannot_be_confirmed_keeps_the_recovery_record() {
        let mut shell = FakeShell::new(false, true, 0);
        shell.ignore_turning_off = true;
        let calls = RefCell::new(0);
        let mut cleared = false;
        let hidden = hide_sequence(
            &shell,
            record(false, false),
            &mut |_| {
                *calls.borrow_mut() += 1;
                *calls.borrow() == 1
            },
            &mut || true,
            &mut || false,
            &mut || cleared = true,
            &mut || {},
        );
        assert!(!hidden);
        assert!(!cleared);
    }

    #[test]
    fn stopping_the_keeper_waits_for_its_thread_before_returning() {
        use std::sync::Arc;
        use std::sync::atomic::AtomicBool;
        let flag = Arc::new(AtomicBool::new(true));
        let finished = Arc::new(AtomicBool::new(false));
        let slot = std::sync::Mutex::new(None);
        let (thread_flag, thread_finished) = (flag.clone(), finished.clone());
        *slot.lock().unwrap() = Some(std::thread::spawn(move || {
            while thread_flag.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
            thread_finished.store(true, Ordering::Relaxed);
        }));
        stop_thread(&flag, &slot);
        assert!(finished.load(Ordering::Relaxed));
    }

    #[test]
    fn atomic_write_leaves_no_temporary_file_and_replaces_the_old_content() {
        let dir = std::env::temp_dir().join(format!("pomar-atomic-{}", std::process::id()));
        let path = dir.join("state.json");
        write_atomically(&path, "one").unwrap();
        write_atomically(&path, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "two");
        assert!(!path.with_extension("json.tmp").exists());
        let _ = std::fs::remove_dir_all(dir);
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
