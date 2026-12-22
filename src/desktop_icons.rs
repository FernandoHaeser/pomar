use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use windows::Win32::Foundation::POINT;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, IServiceProvider,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    FWF_AUTOARRANGE, FWF_SNAPTOGRID, IEnumIDList, IFolderView2, IShellBrowser, IShellFolder, IShellWindows,
    SHGDN_FORPARSING, SHGDN_INFOLDER, SHGDNF, SID_STopLevelBrowser, SVGIO_ALLVIEW, SVSI_POSITIONITEM, SWC_DESKTOP,
    SWFO_NEEDDISPATCH, ShellWindows, StrRetToStrW,
};
use windows::core::Interface;

const CSIDL_DESKTOP: i32 = 0;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct IconPosition {
    pub name: String,
    pub x: i32,
    pub y: i32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Layout {
    pub icons: Vec<IconPosition>,
    pub spacing_x: i32,
    pub spacing_y: i32,
    pub auto_arrange: bool,
    pub snap_to_grid: bool,
}

struct View {
    view: IFolderView2,
    folder: IShellFolder,
}

fn open_view() -> Option<View> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
        let location = VARIANT::from(CSIDL_DESKTOP);
        let empty = VARIANT::default();
        let mut hwnd = 0i32;
        let dispatch = windows.FindWindowSW(&location, &empty, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH).ok()?;
        let provider: IServiceProvider = dispatch.cast().ok()?;
        let browser: IShellBrowser = provider.QueryService(&SID_STopLevelBrowser).ok()?;
        let shell_view = browser.QueryActiveShellView().ok()?;
        let view: IFolderView2 = shell_view.cast().ok()?;
        let folder: IShellFolder = view.GetFolder().ok()?;
        Some(View { view, folder })
    }
}

impl View {
    fn items(&self) -> Vec<(*mut ITEMIDLIST, String)> {
        let mut found = Vec::new();
        unsafe {
            let Ok(list) = self.view.Items::<IEnumIDList>(SVGIO_ALLVIEW) else { return found };
            loop {
                let mut pidl = [std::ptr::null_mut::<ITEMIDLIST>()];
                let mut fetched = 0u32;
                if list.Next(&mut pidl, Some(&mut fetched)).is_err() || fetched == 0 {
                    break;
                }
                let item = pidl[0];
                let mut strret = Default::default();
                let mut text = windows::core::PWSTR::null();
                if self
                    .folder
                    .GetDisplayNameOf(item, SHGDNF(SHGDN_FORPARSING.0 | SHGDN_INFOLDER.0), &mut strret)
                    .is_ok()
                    && StrRetToStrW(&mut strret, Some(item), &mut text).is_ok()
                {
                    let name = text.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(text.0 as *const _));
                    found.push((item, name));
                } else {
                    CoTaskMemFree(Some(item as *const _));
                }
            }
        }
        found
    }
}

pub fn capture() -> Option<Layout> {
    let view = open_view()?;
    unsafe {
        let mut layout = Layout::default();
        let mut spacing = POINT::default();
        if view.view.GetSpacing(&mut spacing).is_ok() {
            layout.spacing_x = spacing.x;
            layout.spacing_y = spacing.y;
        }
        if let Ok(flags) = view.view.GetCurrentFolderFlags() {
            layout.auto_arrange = flags & FWF_AUTOARRANGE.0 as u32 != 0;
            layout.snap_to_grid = flags & FWF_SNAPTOGRID.0 as u32 != 0;
        }
        for (pidl, name) in view.items() {
            if let Ok(point) = view.view.GetItemPosition(pidl) {
                layout.icons.push(IconPosition { name, x: point.x, y: point.y });
            }
            CoTaskMemFree(Some(pidl as *const _));
        }
        Some(layout)
    }
}

pub fn restore(saved: &Layout) -> usize {
    let Some(view) = open_view() else { return 0 };
    let wanted: HashMap<&str, (i32, i32)> = saved.icons.iter().map(|i| (i.name.as_str(), (i.x, i.y))).collect();
    let items = view.items();
    let mut pidls: Vec<*const ITEMIDLIST> = Vec::new();
    let mut points: Vec<POINT> = Vec::new();
    for (pidl, name) in &items {
        if let Some((x, y)) = wanted.get(name.as_str()) {
            pidls.push(*pidl as *const ITEMIDLIST);
            points.push(POINT { x: *x, y: *y });
        }
    }
    let moved = pidls.len();
    if moved > 0 {
        unsafe {
            let _ = view.view.SelectAndPositionItems(
                moved as u32,
                pidls.as_ptr(),
                Some(points.as_ptr()),
                SVSI_POSITIONITEM.0 as u32,
            );
        }
    }
    for (pidl, _) in items {
        unsafe { CoTaskMemFree(Some(pidl as *const _)) };
    }
    moved
}

#[cfg(test)]
pub fn differs(current: &Layout, saved: &Layout) -> bool {
    let positions: HashMap<&str, (i32, i32)> = current.icons.iter().map(|i| (i.name.as_str(), (i.x, i.y))).collect();
    saved.icons.iter().any(|icon| positions.get(icon.name.as_str()).is_some_and(|p| *p != (icon.x, icon.y)))
}

pub fn store_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Pomar").join("desktop-icons.json")
}

pub fn clear() {
    let _ = std::fs::remove_file(store_path());
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Stored {
    pub owner_pid: u32,
    pub work_area: [i32; 4],
    pub layout: Layout,
}

pub fn work_area() -> [i32; 4] {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut rect = windows::Win32::Foundation::RECT::default();
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rect as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    [rect.left, rect.top, rect.right, rect.bottom]
}

fn on_sta_thread<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    std::thread::spawn(job).join().ok()
}

fn read_stored() -> Option<Stored> {
    serde_json::from_str(&std::fs::read_to_string(store_path()).ok()?).ok()
}

fn write_stored(stored: &Stored) {
    let path = store_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(stored) {
        let _ = std::fs::write(path, text);
    }
}

fn wait_for_work_area(target: [i32; 4], timeout_ms: u64) -> bool {
    let started = std::time::Instant::now();
    while started.elapsed().as_millis() < timeout_ms as u128 {
        if work_area() == target {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    work_area() == target
}

pub fn process_alive(pid: u32) -> bool {
    use windows::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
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

pub fn begin() -> bool {
    on_sta_thread(|| {
        if let Some(stale) = read_stored()
            && !process_alive(stale.owner_pid)
        {
            wait_for_work_area(stale.work_area, 1500);
            restore(&stale.layout);
        }
        match capture() {
            Some(layout) => {
                write_stored(&Stored { owner_pid: std::process::id(), work_area: work_area(), layout });
                true
            }
            None => false,
        }
    })
    .unwrap_or(false)
}

pub fn finish() {
    let owner = std::process::id();
    let _ = on_sta_thread(move || restore_stored(Some(owner)));
}

pub fn restore_stored(owner: Option<u32>) -> usize {
    let Some(stored) = read_stored() else { return 0 };
    if owner.is_some_and(|pid| pid != stored.owner_pid) {
        return 0;
    }
    wait_for_work_area(stored.work_area, 3000);
    std::thread::sleep(std::time::Duration::from_millis(350));
    let moved = restore(&stored.layout);
    clear();
    moved
}

pub fn discard() {
    if read_stored().is_some_and(|stored| stored.owner_pid == std::process::id()) {
        clear();
    }
}

pub fn restore_after_crash(owner: u32) -> usize {
    on_sta_thread(move || restore_stored(Some(owner))).unwrap_or(0)
}

pub fn restore_any() -> usize {
    on_sta_thread(|| restore_stored(None)).unwrap_or(0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeeperStep {
    Wait,
    Restore,
}

pub fn keeper_step(previous: [i32; 4], current: [i32; 4], stable_ms: u64, handled: [i32; 4]) -> KeeperStep {
    if previous == current && stable_ms >= SETTLE_MS && current != handled {
        KeeperStep::Restore
    } else {
        KeeperStep::Wait
    }
}

const SETTLE_MS: u64 = 700;

pub fn start_keeper(enabled: std::sync::Arc<std::sync::atomic::AtomicBool>) {
    use std::sync::atomic::Ordering;
    std::thread::spawn(move || {
        let mut handled = work_area();
        let mut previous = handled;
        let mut stable_since = std::time::Instant::now();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(200));
            let current = work_area();
            if current != previous {
                previous = current;
                stable_since = std::time::Instant::now();
                continue;
            }
            if !enabled.load(Ordering::Relaxed) {
                handled = current;
                continue;
            }
            let stable_ms = stable_since.elapsed().as_millis() as u64;
            if keeper_step(previous, current, stable_ms, handled) == KeeperStep::Restore {
                handled = current;
                if let Some(stored) = read_stored()
                    && stored.owner_pid == std::process::id()
                {
                    unsafe {
                        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                    }
                    restore(&stored.layout);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORMAL: [i32; 4] = [48, 0, 1920, 1080];
    const RESERVED: [i32; 4] = [48, 28, 1920, 1080];

    #[test]
    fn keeper_waits_until_work_area_settles() {
        assert_eq!(keeper_step(NORMAL, RESERVED, 0, NORMAL), KeeperStep::Wait);
        assert_eq!(keeper_step(RESERVED, RESERVED, 200, NORMAL), KeeperStep::Wait);
        assert_eq!(keeper_step(RESERVED, RESERVED, 800, NORMAL), KeeperStep::Restore);
    }

    #[test]
    fn keeper_restores_once_per_work_area() {
        assert_eq!(keeper_step(RESERVED, RESERVED, 5000, RESERVED), KeeperStep::Wait);
        assert_eq!(keeper_step(NORMAL, NORMAL, 900, RESERVED), KeeperStep::Restore);
    }

    #[test]
    fn differs_detects_moved_icons_only() {
        let saved = Layout {
            icons: vec![IconPosition { name: "a".into(), x: 1, y: 2 }, IconPosition { name: "b".into(), x: 5, y: 6 }],
            ..Default::default()
        };
        let mut current = saved.clone();
        assert!(!differs(&current, &saved));
        current.icons[1].y = 9;
        assert!(differs(&current, &saved));
        current.icons.remove(1);
        assert!(!differs(&current, &saved));
    }

    #[test]
    fn layout_round_trips_through_json() {
        let stored = Stored {
            owner_pid: 7,
            work_area: NORMAL,
            layout: Layout {
                icons: vec![IconPosition { name: "Orca.lnk".into(), x: 71, y: 248 }],
                spacing_x: 78,
                spacing_y: 82,
                auto_arrange: false,
                snap_to_grid: true,
            },
        };
        let text = serde_json::to_string(&stored).unwrap();
        assert_eq!(serde_json::from_str::<Stored>(&text).unwrap(), stored);
    }
}
