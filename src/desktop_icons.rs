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
    #[serde(default)]
    pub origin: [i32; 2],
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
        let work = icon_area();
        layout.origin = [work[0], work[1]];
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

pub fn shifted(saved: &Layout, work: [i32; 4]) -> Vec<IconPosition> {
    let (dx, dy) = (work[0] - saved.origin[0], work[1] - saved.origin[1]);
    saved.icons.iter().map(|icon| IconPosition { name: icon.name.clone(), x: icon.x + dx, y: icon.y + dy }).collect()
}

fn find_list_view() -> Option<windows::Win32::Foundation::HWND> {
    find_list_and_view().map(|(list, _)| list)
}

fn find_list_and_view() -> Option<(windows::Win32::Foundation::HWND, windows::Win32::Foundation::HWND)> {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, FindWindowW};
    use windows::core::w;
    unsafe {
        let mut hosts = Vec::new();
        if let Ok(progman) = FindWindowW(w!("Progman"), None) {
            hosts.push(progman);
        }
        let mut previous = None;
        while let Ok(worker) = FindWindowExW(None, previous, w!("WorkerW"), None) {
            hosts.push(worker);
            previous = Some(worker);
        }
        for host in hosts {
            if let Ok(view) = FindWindowExW(Some(host), None, w!("SHELLDLL_DefView"), None)
                && let Ok(list) = FindWindowExW(Some(view), None, w!("SysListView32"), None)
            {
                return Some((list, view));
            }
        }
        None
    }
}

pub fn list_shift(shell_area: [i32; 4], monitor: [i32; 4], tray_hidden_by_window: bool) -> [i32; 2] {
    if !tray_hidden_by_window {
        return [0, 0];
    }
    [(monitor[0] - shell_area[0]).min(0), (monitor[1] - shell_area[1]).min(0)]
}

pub fn shifted_list_rect(view: [i32; 4], shift: [i32; 2]) -> [i32; 4] {
    [view[0] + shift[0], view[1] + shift[1], view[2], view[3]]
}

fn place_list_view(shift: [i32; 2]) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SetWindowPos,
    };
    let Some((list, view)) = find_list_and_view() else { return };
    let mut view_rect = RECT::default();
    let mut list_rect = RECT::default();
    unsafe {
        if GetWindowRect(view, &mut view_rect).is_err() || GetWindowRect(list, &mut list_rect).is_err() {
            return;
        }
        let wanted = shifted_list_rect([view_rect.left, view_rect.top, view_rect.right, view_rect.bottom], shift);
        if [list_rect.left, list_rect.top, list_rect.right, list_rect.bottom] == wanted {
            return;
        }
        let _ = SetWindowPos(
            list,
            None,
            wanted[0],
            wanted[1],
            wanted[2] - wanted[0],
            wanted[3] - wanted[1],
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        );
    }
}

fn apply_list_shift() {
    let monitor = crate::placement::primary_monitor().full;
    let shift = list_shift(
        crate::taskbar::shell_work_area(),
        [monitor.left, monitor.top, monitor.right, monitor.bottom],
        crate::taskbar::hidden_by_window(),
    );
    place_list_view(shift);
}

pub fn clear_list_shift() {
    place_list_view([0, 0]);
}

const DEFAULT_SPACING_X: i32 = 78;

pub fn list_area_for(work: [i32; 4], spacing_x: i32) -> [i32; 4] {
    let inset = if spacing_x > 0 { spacing_x } else { DEFAULT_SPACING_X };
    [work[0] - inset, work[1], work[2], work[3]]
}

fn set_list_area(area: [i32; 4]) {
    use windows::Win32::Foundation::{CloseHandle, LPARAM, WPARAM};
    use windows::Win32::System::Diagnostics::Debug::WriteProcessMemory;
    use windows::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx,
    };
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_VM_OPERATION, PROCESS_VM_WRITE};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, SMTO_ABORTIFHUNG, SendMessageTimeoutW};
    const LVM_SETWORKAREAS: u32 = 0x1041;
    let Some(list) = find_list_view() else { return };
    let send = |count: usize, rect: isize| unsafe {
        let _ = SendMessageTimeoutW(list, LVM_SETWORKAREAS, WPARAM(count), LPARAM(rect), SMTO_ABORTIFHUNG, 500, None);
    };
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(list, Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_VM_OPERATION | PROCESS_VM_WRITE, false, pid) else { return };
        let remote = VirtualAllocEx(process, None, 16, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        if !remote.is_null() {
            let bytes: Vec<u8> = area.iter().flat_map(|v| v.to_le_bytes()).collect();
            if WriteProcessMemory(process, remote, bytes.as_ptr().cast(), bytes.len(), None).is_ok() {
                send(1, remote as isize);
            }
            let _ = VirtualFreeEx(process, remote, 0, MEM_RELEASE);
        }
        let _ = CloseHandle(process);
    }
}

pub fn get_list_area() -> Option<(isize, Vec<[i32; 4]>)> {
    use windows::Win32::Foundation::{CloseHandle, LPARAM, WPARAM};
    use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx,
    };
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_VM_OPERATION, PROCESS_VM_READ};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, SMTO_ABORTIFHUNG, SendMessageTimeoutW};
    const LVM_GETNUMBEROFWORKAREAS: u32 = 0x1049;
    const LVM_GETWORKAREAS: u32 = 0x1046;
    let list = find_list_view()?;
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(list, Some(&mut pid));
        let process = OpenProcess(PROCESS_VM_OPERATION | PROCESS_VM_READ, false, pid).ok()?;
        let mut count = 0u32;
        let remote_count = VirtualAllocEx(process, None, 64, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        let _ = SendMessageTimeoutW(
            list,
            LVM_GETNUMBEROFWORKAREAS,
            WPARAM(0),
            LPARAM(remote_count as isize),
            SMTO_ABORTIFHUNG,
            500,
            None,
        );
        let _ = ReadProcessMemory(process, remote_count, (&mut count as *mut u32).cast(), 4, None);
        let remote = VirtualAllocEx(process, None, 512, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        let _ = SendMessageTimeoutW(
            list,
            LVM_GETWORKAREAS,
            WPARAM(count as usize),
            LPARAM(remote as isize),
            SMTO_ABORTIFHUNG,
            500,
            None,
        );
        let mut raw = vec![0i32; 4 * count.min(8) as usize];
        let _ = ReadProcessMemory(process, remote, raw.as_mut_ptr().cast(), raw.len() * 4, None);
        let _ = VirtualFreeEx(process, remote, 0, MEM_RELEASE);
        let _ = VirtualFreeEx(process, remote_count, 0, MEM_RELEASE);
        let _ = CloseHandle(process);
        Some((count as isize, raw.chunks(4).map(|c| [c[0], c[1], c[2], c[3]]).collect()))
    }
}

fn set_spacing(x: i32, y: i32) {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{SMTO_ABORTIFHUNG, SendMessageTimeoutW};
    const LVM_SETICONSPACING: u32 = 0x1035;
    if let Some(list) = find_list_view() {
        let packed = ((y as u32 & 0xFFFF) << 16) | (x as u32 & 0xFFFF);
        unsafe {
            let _ = SendMessageTimeoutW(
                list,
                LVM_SETICONSPACING,
                WPARAM(0),
                LPARAM(packed as isize),
                SMTO_ABORTIFHUNG,
                500,
                None,
            );
        }
    }
}

pub fn restore(saved: &Layout) -> usize {
    let Some(view) = open_view() else { return 0 };
    unsafe {
        let mut spacing = POINT::default();
        if saved.spacing_x > 0
            && view.view.GetSpacing(&mut spacing).is_ok()
            && (spacing.x, spacing.y) != (saved.spacing_x, saved.spacing_y)
        {
            set_spacing(saved.spacing_x, saved.spacing_y);
        }
    }
    let work = icon_area();
    set_list_area(list_area_for(work, saved.spacing_x));
    let targets: HashMap<String, (i32, i32)> = shifted(saved, work).into_iter().map(|i| (i.name, (i.x, i.y))).collect();
    let items = view.items();
    let mut pidls: Vec<*const ITEMIDLIST> = Vec::new();
    let mut points: Vec<POINT> = Vec::new();
    for (pidl, name) in &items {
        if let Some((x, y)) = targets.get(name.as_str()) {
            pidls.push(*pidl as *const ITEMIDLIST);
            points.push(POINT { x: *x, y: *y });
        }
    }
    let moved = pidls.len();
    if moved > 0 {
        unsafe {
            let flags = view.view.GetCurrentFolderFlags().unwrap_or(0);
            let snap = FWF_SNAPTOGRID.0 as u32;
            let auto = FWF_AUTOARRANGE.0 as u32;
            if flags & auto == 0 {
                let _ = view.view.SetCurrentFolderFlags(auto, auto);
                std::thread::sleep(std::time::Duration::from_millis(300));
                let _ = view.view.SetCurrentFolderFlags(auto, 0);
            }
            if flags & snap != 0 {
                let _ = view.view.SetCurrentFolderFlags(snap, 0);
            }
            let _ = view.view.SelectAndPositionItems(
                moved as u32,
                pidls.as_ptr(),
                Some(points.as_ptr()),
                SVSI_POSITIONITEM.0 as u32,
            );
            if flags & snap != 0 {
                let _ = view.view.SetCurrentFolderFlags(snap, snap);
            }
            let mut spacing = POINT::default();
            if saved.spacing_x > 0
                && view.view.GetSpacing(&mut spacing).is_ok()
                && (spacing.x, spacing.y) != (saved.spacing_x, saved.spacing_y)
            {
                set_spacing(saved.spacing_x, saved.spacing_y);
            }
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

pub fn icon_area() -> [i32; 4] {
    let work = work_area();
    let shell = crate::taskbar::shell_work_area();
    [work[0].max(shell[0]), work[1].max(shell[1]), work[2].min(shell[2]), work[3].min(shell[3])]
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
    let owned = read_stored().is_none_or(|stored| owner.is_none_or(|pid| pid == stored.owner_pid));
    if owned {
        clear_list_shift();
    }
    let Some(stored) = read_stored() else { return 0 };
    if owner.is_some_and(|pid| pid != stored.owner_pid) {
        return 0;
    }
    wait_for_work_area(stored.work_area, 3000);
    std::thread::sleep(std::time::Duration::from_millis(350));
    let moved = restore(&stored.layout);
    set_list_area(icon_area());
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

const REFRESH_AFTER_MS: u64 = 3000;
const REFRESH_EVERY_MS: u64 = 2000;

pub fn should_refresh(stable_ms: u64, since_refresh_ms: u64, current: [i32; 4], handled: [i32; 4]) -> bool {
    current == handled && stable_ms >= REFRESH_AFTER_MS && since_refresh_ms >= REFRESH_EVERY_MS
}

pub fn merge_positions(stored: &mut Layout, current: Layout) {
    stored.icons = current.icons;
    stored.origin = current.origin;
}

fn refresh_stored_positions() {
    let Some(mut stored) = read_stored() else { return };
    if stored.owner_pid != std::process::id() {
        return;
    }
    let Some(current) = capture() else { return };
    if current.icons.is_empty() {
        return;
    }
    merge_positions(&mut stored.layout, current);
    write_stored(&stored);
}

pub fn start_keeper(enabled: std::sync::Arc<std::sync::atomic::AtomicBool>) {
    use std::sync::atomic::Ordering;
    std::thread::spawn(move || {
        let mut handled = work_area();
        let mut previous = handled;
        let mut stable_since = std::time::Instant::now();
        let mut refreshed_at = std::time::Instant::now();
        let mut shell = crate::taskbar::tray_handle();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(200));
            let current_shell = crate::taskbar::tray_handle();
            if current_shell != 0 && current_shell != shell {
                shell = current_shell;
                handled = [0; 4];
                stable_since = std::time::Instant::now();
            }
            if enabled.load(Ordering::Relaxed) {
                apply_list_shift();
            } else {
                clear_list_shift();
            }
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
            if should_refresh(stable_ms, refreshed_at.elapsed().as_millis() as u64, current, handled) {
                refreshed_at = std::time::Instant::now();
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                }
                refresh_stored_positions();
            }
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
    fn positions_refresh_only_when_settled_and_already_restored() {
        assert!(should_refresh(3500, 2500, NORMAL, NORMAL));
        assert!(!should_refresh(1000, 2500, NORMAL, NORMAL));
        assert!(!should_refresh(3500, 500, NORMAL, NORMAL));
        assert!(!should_refresh(3500, 2500, RESERVED, NORMAL));
    }

    #[test]
    fn refresh_keeps_the_original_grid_settings() {
        let mut stored =
            Layout { spacing_x: 78, spacing_y: 82, snap_to_grid: true, origin: [48, 0], ..Default::default() };
        let current = Layout {
            icons: vec![IconPosition { name: "a".into(), x: 9, y: 9 }],
            spacing_x: 78,
            spacing_y: 85,
            origin: [48, 28],
            ..Default::default()
        };
        merge_positions(&mut stored, current);
        assert_eq!((stored.spacing_y, stored.origin), (82, [48, 28]));
        assert_eq!(stored.icons.len(), 1);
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
    fn list_area_tracks_the_work_area_origin() {
        assert_eq!(list_area_for([0, 28, 1920, 1080], 78), [-78, 28, 1920, 1080]);
        assert_eq!(list_area_for([48, 0, 1920, 1080], 78), [-30, 0, 1920, 1080]);
        assert_eq!(list_area_for([48, 0, 1920, 1080], 0), [-30, 0, 1920, 1080]);
    }

    #[test]
    fn icons_follow_the_work_area_origin() {
        let saved = Layout {
            icons: vec![IconPosition { name: "a".into(), x: 71, y: 2 }],
            origin: [48, 0],
            ..Default::default()
        };
        let moved = shifted(&saved, [0, 28, 1920, 1080]);
        assert_eq!((moved[0].x, moved[0].y), (23, 30));
        let same = shifted(&saved, [48, 0, 1920, 1080]);
        assert_eq!((same[0].x, same[0].y), (71, 2));
    }

    #[test]
    fn list_shift_follows_the_hidden_tray_strip() {
        let monitor = [0, 0, 1920, 1080];
        assert_eq!(list_shift([48, 0, 1920, 1080], monitor, true), [-48, 0]);
        assert_eq!(list_shift([0, 40, 1920, 1080], monitor, true), [0, -40]);
        assert_eq!(list_shift([0, 0, 1872, 1080], monitor, true), [0, 0]);
        assert_eq!(list_shift([0, 0, 1920, 1040], monitor, true), [0, 0]);
        assert_eq!(list_shift([48, 0, 1920, 1080], monitor, false), [0, 0]);
        assert_eq!(list_shift(monitor, monitor, true), [0, 0]);
    }

    #[test]
    fn shifted_list_view_keeps_its_far_edges() {
        assert_eq!(shifted_list_rect([0, 0, 1920, 1080], [-48, 0]), [-48, 0, 1920, 1080]);
        assert_eq!(shifted_list_rect([0, 0, 1920, 1080], [0, 0]), [0, 0, 1920, 1080]);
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
                origin: [48, 0],
            },
        };
        let text = serde_json::to_string(&stored).unwrap();
        assert_eq!(serde_json::from_str::<Stored>(&text).unwrap(), stored);
    }
}
