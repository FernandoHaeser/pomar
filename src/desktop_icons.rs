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

pub fn layout_from_text(text: &str) -> Option<Layout> {
    serde_json::from_str::<Layout>(text)
        .ok()
        .or_else(|| serde_json::from_str::<Stored>(text).ok().map(|stored| stored.layout))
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
    fn items(&self) -> Result<Vec<(*mut ITEMIDLIST, String)>, ()> {
        let mut found = Vec::new();
        unsafe {
            let Ok(list) = self.view.Items::<IEnumIDList>(SVGIO_ALLVIEW) else { return Err(()) };
            loop {
                let mut pidl = [std::ptr::null_mut::<ITEMIDLIST>()];
                let mut fetched = 0u32;
                if list.Next(&mut pidl, Some(&mut fetched)).is_err() {
                    for (leftover, _) in found.drain(..) {
                        CoTaskMemFree(Some(leftover as *const _));
                    }
                    return Err(());
                }
                if fetched == 0 {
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
                    for (leftover, _) in found.drain(..) {
                        CoTaskMemFree(Some(leftover as *const _));
                    }
                    return Err(());
                }
            }
        }
        Ok(found)
    }
}

pub fn capture() -> Option<Layout> {
    let view = open_view()?;
    unsafe {
        let mut layout = Layout::default();
        let work = icon_area();
        layout.origin = [work[0], work[1]];
        let mut spacing = POINT::default();
        view.view.GetSpacing(&mut spacing).ok()?;
        layout.spacing_x = spacing.x;
        layout.spacing_y = spacing.y;
        let flags = view.view.GetCurrentFolderFlags().ok()?;
        layout.auto_arrange = flags & FWF_AUTOARRANGE.0 as u32 != 0;
        layout.snap_to_grid = flags & FWF_SNAPTOGRID.0 as u32 != 0;
        let mut complete = true;
        for (pidl, name) in view.items().ok()? {
            match view.view.GetItemPosition(pidl) {
                Ok(point) => layout.icons.push(IconPosition { name, x: point.x, y: point.y }),
                Err(_) => complete = false,
            }
            CoTaskMemFree(Some(pidl as *const _));
        }
        complete.then_some(layout)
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restored {
    Unavailable,
    Applied { expected: usize, mismatched: usize },
}

impl Restored {
    pub fn confirmed(self) -> bool {
        matches!(self, Restored::Applied { mismatched: 0, .. })
    }

    pub fn moved(self) -> usize {
        match self {
            Restored::Applied { expected, mismatched } => expected - mismatched,
            Restored::Unavailable => 0,
        }
    }
}

pub type IconSnapshot = Vec<(String, (i32, i32))>;

pub trait Desktop {
    fn flags(&self) -> Option<u32>;
    fn set_flags(&self, mask: u32, value: u32) -> bool;
    fn icons(&self) -> Option<IconSnapshot>;
    fn position(&self, moves: &[(String, i32, i32)]) -> bool;
    fn spacing(&self) -> Option<(i32, i32)>;
}

const POSITION_TOLERANCE: i32 = 2;
const STABLE_READS_REQUIRED: u32 = 5;
const STABLE_READ_ATTEMPTS: u32 = 12;

fn sorted_names(icons: &IconSnapshot) -> Vec<&str> {
    let mut names: Vec<&str> = icons.iter().map(|(name, _)| name.as_str()).collect();
    names.sort_unstable();
    names
}

fn stable_reading<T>(
    mut read: impl FnMut() -> Option<T>,
    same: impl Fn(&T, &T) -> bool,
    attempts: u32,
    pause: std::time::Duration,
) -> Option<T> {
    let mut previous = read()?;
    let mut streak = 1;
    if streak >= STABLE_READS_REQUIRED {
        return Some(previous);
    }
    for _ in 0..attempts {
        std::thread::sleep(pause);
        let next = read()?;
        streak = if same(&previous, &next) { streak + 1 } else { 1 };
        previous = next;
        if streak >= STABLE_READS_REQUIRED {
            return Some(previous);
        }
    }
    None
}

fn half_cells(desktop: &dyn Desktop) -> (i32, i32) {
    match desktop.spacing() {
        Some((x, y)) if x > 0 && y > 0 => (POSITION_TOLERANCE.max(x / 2), POSITION_TOLERANCE.max(y / 2)),
        _ => (POSITION_TOLERANCE, POSITION_TOLERANCE),
    }
}

pub fn positions_hold(desktop: &dyn Desktop, saved: &Layout, targets: &[IconPosition], confirmed: &[String]) -> bool {
    let Some(now) = desktop.icons() else { return false };
    let positions: HashMap<&str, (i32, i32)> = now.iter().map(|(n, p)| (n.as_str(), *p)).collect();
    if confirmed.iter().any(|name| !positions.contains_key(name.as_str())) {
        return false;
    }
    let (tolerance_x, tolerance_y) =
        if saved.snap_to_grid { half_cells(desktop) } else { (POSITION_TOLERANCE, POSITION_TOLERANCE) };
    targets.iter().filter(|t| positions.contains_key(t.name.as_str())).all(|t| {
        let (px, py) = positions[t.name.as_str()];
        (px - t.x).abs() <= tolerance_x && (py - t.y).abs() <= tolerance_y
    })
}

pub fn finalize_outcome(outcome: Restored, confirmed: &[String], holds: impl FnOnce() -> bool) -> Restored {
    match outcome {
        Restored::Applied { expected, mismatched: 0 } if expected > 0 => {
            if confirmed.len() != expected || !holds() {
                downgraded(outcome)
            } else {
                outcome
            }
        }
        other => other,
    }
}

fn downgraded(outcome: Restored) -> Restored {
    match outcome {
        Restored::Applied { expected, mismatched: 0 } => Restored::Applied { expected: expected.max(1), mismatched: 1 },
        other => other,
    }
}

fn stable_capture(pause: std::time::Duration) -> Option<Layout> {
    stable_reading(
        capture,
        |a, b| {
            let mut left: Vec<&str> = a.icons.iter().map(|i| i.name.as_str()).collect();
            let mut right: Vec<&str> = b.icons.iter().map(|i| i.name.as_str()).collect();
            left.sort_unstable();
            right.sort_unstable();
            left == right
        },
        STABLE_READ_ATTEMPTS,
        pause,
    )
}

fn set_flag_with_retries(desktop: &dyn Desktop, mask: u32, value: u32) -> bool {
    for _ in 0..5 {
        if desktop.set_flags(mask, value) && desktop.flags().is_some_and(|now| now & mask == value & mask) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    false
}

#[cfg(test)]
pub fn restore_on(
    desktop: &dyn Desktop,
    saved: &Layout,
    targets: &[IconPosition],
    attempts: u32,
    pause: std::time::Duration,
) -> Restored {
    restore_on_confirming(desktop, saved, targets, attempts, pause).0
}

pub fn restore_on_confirming(
    desktop: &dyn Desktop,
    saved: &Layout,
    targets: &[IconPosition],
    attempts: u32,
    pause: std::time::Duration,
) -> (Restored, Vec<String>) {
    let outcome = restore_on_inner(desktop, saved, targets, attempts, pause);
    let confirmed = match outcome.0 {
        Restored::Applied { mismatched: 0, .. } => outcome.1,
        _ => Vec::new(),
    };
    (outcome.0, confirmed)
}

fn restore_on_inner(
    desktop: &dyn Desktop,
    saved: &Layout,
    targets: &[IconPosition],
    attempts: u32,
    pause: std::time::Duration,
) -> (Restored, Vec<String>) {
    let names = |moves: &[(String, i32, i32)]| moves.iter().map(|(name, _, _)| name.clone()).collect::<Vec<_>>();
    let Some(mut current) = desktop.icons() else { return (Restored::Unavailable, Vec::new()) };
    let Some(flags) = desktop.flags() else { return (Restored::Unavailable, Vec::new()) };
    if targets.iter().any(|t| !current.iter().any(|(name, _)| *name == t.name)) {
        let Some(stable) =
            stable_reading(|| desktop.icons(), |a, b| sorted_names(a) == sorted_names(b), STABLE_READ_ATTEMPTS, pause)
        else {
            return (Restored::Unavailable, Vec::new());
        };
        current = stable;
    }
    let auto = FWF_AUTOARRANGE.0 as u32;
    let snap = FWF_SNAPTOGRID.0 as u32;
    let present: std::collections::HashSet<&str> = current.iter().map(|(name, _)| name.as_str()).collect();
    let moves: Vec<(String, i32, i32)> =
        targets.iter().filter(|t| present.contains(t.name.as_str())).map(|t| (t.name.clone(), t.x, t.y)).collect();
    let failed = |count: usize| Restored::Applied { expected: count.max(1), mismatched: count.max(1) };
    if (current.is_empty() || moves.is_empty()) && !targets.is_empty() {
        return (Restored::Unavailable, Vec::new());
    }
    if saved.auto_arrange {
        if flags & auto == 0 && !set_flag_with_retries(desktop, auto, auto) {
            return (failed(moves.len()), Vec::new());
        }
        return (Restored::Applied { expected: 0, mismatched: 0 }, Vec::new());
    }
    if flags & auto != 0 && !set_flag_with_retries(desktop, auto, 0) {
        return (failed(moves.len()), Vec::new());
    }
    if moves.is_empty() {
        let wanted = if saved.snap_to_grid { snap } else { 0 };
        if flags & snap != wanted && !set_flag_with_retries(desktop, snap, wanted) {
            return (failed(0), Vec::new());
        }
        return (Restored::Applied { expected: 0, mismatched: 0 }, Vec::new());
    }
    if flags & snap != 0 && !set_flag_with_retries(desktop, snap, 0) {
        return (failed(moves.len()), Vec::new());
    }
    let mismatched_after = |desktop: &dyn Desktop, (tolerance_x, tolerance_y): (i32, i32)| -> usize {
        let Some(after) = desktop.icons() else { return moves.len() };
        let positions: HashMap<&str, (i32, i32)> = after.iter().map(|(n, p)| (n.as_str(), *p)).collect();
        moves
            .iter()
            .filter(|(name, x, y)| {
                positions
                    .get(name.as_str())
                    .is_none_or(|(px, py)| (px - x).abs() > tolerance_x || (py - y).abs() > tolerance_y)
            })
            .count()
    };
    let mut mismatched = moves.len();
    for attempt in 0..attempts {
        if desktop.position(&moves) {
            std::thread::sleep(pause);
            mismatched = mismatched_after(desktop, (POSITION_TOLERANCE, POSITION_TOLERANCE));
        }
        if mismatched == 0 {
            break;
        }
        if attempt + 1 < attempts {
            std::thread::sleep(pause);
        }
    }
    if saved.snap_to_grid {
        let exact_before_snap = mismatched == 0;
        let snapped = set_flag_with_retries(desktop, snap, snap);
        if desktop.position(&moves) {
            std::thread::sleep(pause);
        }
        let tolerance = if exact_before_snap { half_cells(desktop) } else { (POSITION_TOLERANCE, POSITION_TOLERANCE) };
        mismatched = mismatched_after(desktop, tolerance);
        if !snapped {
            mismatched = mismatched.max(1);
        }
    }
    let final_flags = desktop.flags();
    let flags_ok = final_flags.is_some_and(|now| now & auto == 0 && (now & snap != 0) == saved.snap_to_grid);
    if !flags_ok {
        mismatched = mismatched.max(1);
    }
    (Restored::Applied { expected: moves.len(), mismatched }, names(&moves))
}

struct ComDesktop {
    view: View,
}

impl Desktop for ComDesktop {
    fn flags(&self) -> Option<u32> {
        unsafe { self.view.view.GetCurrentFolderFlags().ok() }
    }

    fn set_flags(&self, mask: u32, value: u32) -> bool {
        unsafe { self.view.view.SetCurrentFolderFlags(mask, value).is_ok() }
    }

    fn icons(&self) -> Option<IconSnapshot> {
        let items = self.view.items().ok()?;
        let mut found = Vec::new();
        let mut complete = true;
        for (pidl, name) in items {
            unsafe {
                match self.view.view.GetItemPosition(pidl) {
                    Ok(point) => found.push((name, (point.x, point.y))),
                    Err(_) => complete = false,
                }
                CoTaskMemFree(Some(pidl as *const _));
            }
        }
        complete.then_some(found)
    }

    fn spacing(&self) -> Option<(i32, i32)> {
        let mut point = POINT::default();
        unsafe { self.view.view.GetSpacing(&mut point).ok()? };
        Some((point.x, point.y))
    }

    fn position(&self, moves: &[(String, i32, i32)]) -> bool {
        let Ok(items) = self.view.items() else { return false };
        let mut pidls: Vec<*const ITEMIDLIST> = Vec::new();
        let mut points: Vec<POINT> = Vec::new();
        for (pidl, name) in &items {
            if let Some((_, x, y)) = moves.iter().find(|(n, _, _)| n == name) {
                pidls.push(*pidl as *const ITEMIDLIST);
                points.push(POINT { x: *x, y: *y });
            }
        }
        let placed = unsafe {
            self.view
                .view
                .SelectAndPositionItems(
                    pidls.len() as u32,
                    pidls.as_ptr(),
                    Some(points.as_ptr()),
                    SVSI_POSITIONITEM.0 as u32,
                )
                .is_ok()
        };
        for (pidl, _) in items {
            unsafe { CoTaskMemFree(Some(pidl as *const _)) };
        }
        placed
    }
}

pub fn restore_outcome(saved: &Layout) -> Restored {
    restore_confirming(saved).0
}

pub fn restore_confirming(saved: &Layout) -> (Restored, Vec<String>) {
    let Some(view) = open_view() else { return (Restored::Unavailable, Vec::new()) };
    let mut spacing = POINT::default();
    let needs_spacing = saved.spacing_x > 0
        && unsafe { view.view.GetSpacing(&mut spacing) }.is_ok()
        && (spacing.x, spacing.y) != (saved.spacing_x, saved.spacing_y);
    if needs_spacing {
        set_spacing(saved.spacing_x, saved.spacing_y);
    }
    let work = icon_area();
    set_list_area(list_area_for(work, saved.spacing_x));
    let targets = shifted(saved, work);
    let desktop = ComDesktop { view };
    let (mut outcome, confirmed) =
        restore_on_confirming(&desktop, saved, &targets, 3, std::time::Duration::from_millis(300));
    outcome = finalize_outcome(outcome, &confirmed, || true);
    let mut after = POINT::default();
    if needs_spacing
        && unsafe { desktop.view.view.GetSpacing(&mut after) }.is_ok()
        && (after.x, after.y) != (saved.spacing_x, saved.spacing_y)
    {
        set_spacing(saved.spacing_x, saved.spacing_y);
        std::thread::sleep(std::time::Duration::from_millis(300));
        outcome = finalize_outcome(outcome, &confirmed, || positions_hold(&desktop, saved, &targets, &confirmed));
    }
    (outcome, confirmed)
}

pub fn recheck_after_area_change(saved: &Layout, confirmed: &[String]) -> bool {
    let Some(view) = open_view() else { return false };
    let targets = shifted(saved, icon_area());
    positions_hold(&ComDesktop { view }, saved, &targets, confirmed)
}

pub fn restore(saved: &Layout) -> usize {
    restore_outcome(saved).moved()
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
    #[serde(default)]
    pub failed_restores: u32,
}

pub const MAX_FAILED_RESTORES: u32 = 5;

pub fn after_restore(stored: &Stored, outcome: Restored) -> Option<Stored> {
    if outcome.confirmed() {
        return None;
    }
    Some(Stored { failed_restores: stored.failed_restores.saturating_add(1), ..stored.clone() })
}

pub fn retries_exhausted(stored: &Stored) -> bool {
    stored.failed_restores >= MAX_FAILED_RESTORES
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

static OPERATION: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub struct Operation {
    _local: std::sync::MutexGuard<'static, ()>,
    _shared: crate::taskbar::NamedLock,
}

const ICON_LOCK_WAIT_MS: u32 = 40_000;

fn operation() -> Option<Operation> {
    let local = OPERATION.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let shared =
        crate::taskbar::named_lock(&windows::core::HSTRING::from("Local\\PomarIconRecordLock"), ICON_LOCK_WAIT_MS)?;
    Some(Operation { _local: local, _shared: shared })
}

pub fn clear_unless_replaced(path: &std::path::Path, expected: &Stored) -> bool {
    let Some(_lock) =
        crate::taskbar::named_lock(&windows::core::HSTRING::from("Local\\PomarIconRecordLock"), ICON_LOCK_WAIT_MS)
    else {
        return false;
    };
    match std::fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<Stored>(&text) {
            Ok(now) if now.owner_pid == expected.owner_pid => std::fs::remove_file(path).is_ok(),
            _ => false,
        },
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}
static STORE_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn write_stored(stored: &Stored) -> bool {
    use std::io::Write;
    let path = store_path();
    if let Some(parent) = path.parent()
        && std::fs::create_dir_all(parent).is_err()
    {
        return false;
    }
    let Ok(text) = serde_json::to_string(stored) else { return false };
    let sequence = STORE_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temporary = path.with_extension(format!("json.{}.{sequence}.tmp", std::process::id()));
    let Ok(mut file) = std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary) else {
        return false;
    };
    let written = file.write_all(text.as_bytes()).and_then(|_| file.sync_all());
    drop(file);
    if written.is_ok() && std::fs::rename(&temporary, &path).is_ok() {
        return true;
    }
    let _ = std::fs::remove_file(&temporary);
    false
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
        let Some(_operation) = operation() else { return false };
        let mut expected_icons = 0usize;
        if let Some(stale) = read_stored()
            && !process_alive(stale.owner_pid)
        {
            if retries_exhausted(&stale) {
                crate::log::write("the saved desktop icon copy kept failing to restore; it was left untouched");
                return false;
            }
            wait_for_work_area(stale.work_area, 1500);
            expected_icons = stale.layout.icons.len();
            let outcome = restore_outcome(&stale.layout);
            if let Some(kept) = after_restore(&stale, outcome) {
                crate::log::write("desktop icons could not be restored yet; the saved copy was kept");
                write_stored(&kept);
                return false;
            }
            clear();
        }
        match stable_capture(std::time::Duration::from_millis(250)) {
            Some(layout) if layout.icons.is_empty() && expected_icons > 0 => false,
            Some(layout) => write_stored(&Stored {
                owner_pid: std::process::id(),
                work_area: work_area(),
                layout,
                failed_restores: 0,
            }),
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
    let Some(_operation) = operation() else { return 0 };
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
    if read_stored().is_none_or(|now| now.owner_pid != stored.owner_pid) {
        return 0;
    }
    let (mut outcome, confirmed) = restore_confirming(&stored.layout);
    set_list_area(icon_area());
    outcome = finalize_outcome(outcome, &confirmed, || recheck_after_area_change(&stored.layout, &confirmed));
    if read_stored().is_none_or(|now| now.owner_pid != stored.owner_pid) {
        return outcome.moved();
    }
    match after_restore(&stored, outcome) {
        Some(kept) => {
            crate::log::write("desktop icons could not be restored yet; the saved copy was kept");
            write_stored(&kept);
        }
        None => {
            clear_unless_replaced(&store_path(), &stored);
        }
    }
    outcome.moved()
}

pub fn discard() {
    let Some(_operation) = operation() else { return };
    if let Some(stored) = read_stored()
        && stored.owner_pid == std::process::id()
    {
        clear_unless_replaced(&store_path(), &stored);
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
    let (dx, dy) = (current.origin[0] - stored.origin[0], current.origin[1] - stored.origin[1]);
    let mut merged = current.icons;
    for icon in std::mem::take(&mut stored.icons) {
        if !merged.iter().any(|known| known.name == icon.name) {
            merged.push(IconPosition { name: icon.name, x: icon.x + dx, y: icon.y + dy });
        }
    }
    stored.icons = merged;
    stored.origin = current.origin;
}

fn refresh_stored_positions() {
    let Some(_operation) = operation() else { return };
    let Some(mut stored) = read_stored() else { return };
    if stored.owner_pid != std::process::id() {
        return;
    }
    let Some(current) = stable_capture(std::time::Duration::from_millis(250)) else { return };
    if current.icons.is_empty() {
        return;
    }
    merge_positions(&mut stored.layout, current);
    let _ = write_stored(&stored);
}

static KEEPER_STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static KEEPER: std::sync::Mutex<Option<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(None);

pub fn stop_keeper() {
    KEEPER_STOP.store(true, std::sync::atomic::Ordering::Relaxed);
    let handle = KEEPER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
    if let Some(handle) = handle
        && handle.thread().id() != std::thread::current().id()
    {
        let _ = handle.join();
    }
}

pub fn start_keeper(enabled: std::sync::Arc<std::sync::atomic::AtomicBool>) {
    use std::sync::atomic::Ordering;
    KEEPER_STOP.store(false, Ordering::Relaxed);
    let handle = std::thread::spawn(move || {
        let mut handled = work_area();
        let mut previous = handled;
        let mut stable_since = std::time::Instant::now();
        let mut refreshed_at = std::time::Instant::now();
        let mut shell = crate::taskbar::tray_handle();
        let mut restore_failures = 0u32;
        let mut last_restore_failed = false;
        while !KEEPER_STOP.load(Ordering::Relaxed) {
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
            if !last_restore_failed
                && should_refresh(stable_ms, refreshed_at.elapsed().as_millis() as u64, current, handled)
            {
                refreshed_at = std::time::Instant::now();
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                }
                refresh_stored_positions();
            }
            if keeper_step(previous, current, stable_ms, handled) == KeeperStep::Restore {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                }
                let outcome = {
                    let Some(_operation) = operation() else {
                        handled = current;
                        continue;
                    };
                    let stored = read_stored().filter(|stored| stored.owner_pid == std::process::id());
                    match stored {
                        Some(stored) if enabled.load(Ordering::Relaxed) && !KEEPER_STOP.load(Ordering::Relaxed) => {
                            restore_outcome(&stored.layout)
                        }
                        _ => {
                            handled = current;
                            continue;
                        }
                    }
                };
                if outcome.confirmed() {
                    handled = current;
                    restore_failures = 0;
                    last_restore_failed = false;
                } else {
                    restore_failures += 1;
                    last_restore_failed = true;
                    if restore_failures >= MAX_FAILED_RESTORES {
                        crate::log::write("desktop icons could not be restored after the work area changed");
                        handled = current;
                        restore_failures = 0;
                    } else {
                        stable_since = std::time::Instant::now();
                    }
                }
            }
        }
    });
    *KEEPER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(handle);
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORMAL: [i32; 4] = [48, 0, 1920, 1080];
    const RESERVED: [i32; 4] = [48, 28, 1920, 1080];

    use std::cell::RefCell;

    struct FakeDesktop {
        flags: RefCell<u32>,
        icons: RefCell<Option<IconSnapshot>>,
        position_works: bool,
        flag_log: RefCell<Vec<(u32, u32)>>,
        set_flags_works: bool,
        flags_readable: bool,
        snap_shifts_by: i32,
        scripted_listings: RefCell<std::collections::VecDeque<IconSnapshot>>,
        effective_spacing: Option<(i32, i32)>,
    }

    impl FakeDesktop {
        fn new(flags: u32, icons: Option<IconSnapshot>, position_works: bool) -> FakeDesktop {
            FakeDesktop {
                flags: RefCell::new(flags),
                icons: RefCell::new(icons),
                position_works,
                flag_log: RefCell::new(Vec::new()),
                set_flags_works: true,
                flags_readable: true,
                snap_shifts_by: 0,
                scripted_listings: RefCell::new(Default::default()),
                effective_spacing: Some((77, 82)),
            }
        }
    }

    impl Desktop for FakeDesktop {
        fn flags(&self) -> Option<u32> {
            self.flags_readable.then(|| *self.flags.borrow())
        }

        fn set_flags(&self, mask: u32, value: u32) -> bool {
            self.flag_log.borrow_mut().push((mask, value));
            if !self.set_flags_works {
                return false;
            }
            let mut flags = self.flags.borrow_mut();
            *flags = (*flags & !mask) | (value & mask);
            true
        }

        fn icons(&self) -> Option<IconSnapshot> {
            if let Some(next) = self.scripted_listings.borrow_mut().pop_front() {
                return Some(next);
            }
            self.icons.borrow().clone()
        }

        fn spacing(&self) -> Option<(i32, i32)> {
            self.effective_spacing
        }

        fn position(&self, moves: &[(String, i32, i32)]) -> bool {
            if !self.position_works {
                return false;
            }
            let mut icons = self.icons.borrow_mut();
            if let Some(list) = icons.as_mut() {
                let snapped = *self.flags.borrow() & SNAP != 0;
                let shift = if snapped { self.snap_shifts_by } else { 0 };
                for (name, x, y) in moves {
                    if let Some(entry) = list.iter_mut().find(|(n, _)| n == name) {
                        entry.1 = (*x + shift, *y + shift);
                    }
                }
            }
            true
        }
    }

    fn target(name: &str, x: i32, y: i32) -> IconPosition {
        IconPosition { name: name.into(), x, y }
    }

    const SNAP: u32 = FWF_SNAPTOGRID.0 as u32;
    const AUTO: u32 = FWF_AUTOARRANGE.0 as u32;
    const NO_PAUSE: std::time::Duration = std::time::Duration::from_millis(0);

    #[test]
    fn unavailable_explorer_is_not_treated_as_an_empty_desktop() {
        let desktop = FakeDesktop::new(0, None, true);
        let outcome = restore_on(&desktop, &Layout::default(), &[target("a", 1, 1)], 2, NO_PAUSE);
        assert_eq!(outcome, Restored::Unavailable);
        assert!(desktop.flag_log.borrow().is_empty());
        let kept = after_restore(&sample_stored(), outcome);
        assert_eq!(kept.map(|s| s.failed_restores), Some(1));
    }

    #[test]
    fn restore_icons_input_accepts_both_the_bare_layout_and_the_stored_envelope() {
        let layout = Layout { icons: vec![target("a", 3, 4)], spacing_x: 75, spacing_y: 80, ..Default::default() };
        let bare = serde_json::to_string(&layout).unwrap();
        let stored = Stored { layout: layout.clone(), ..sample_stored() };
        let envelope = serde_json::to_string(&stored).unwrap();
        assert_eq!(layout_from_text(&bare), Some(layout.clone()));
        assert_eq!(layout_from_text(&envelope), Some(layout));
        assert_eq!(layout_from_text("{}"), None);
        assert_eq!(layout_from_text("not json"), None);
    }

    fn sample_stored() -> Stored {
        Stored { owner_pid: 1, work_area: [0; 4], layout: Layout::default(), failed_restores: 0 }
    }

    #[test]
    fn auto_arrange_is_never_toggled_for_a_user_who_has_it_off() {
        let desktop = FakeDesktop::new(0, Some(vec![("a".into(), (5, 5))]), true);
        let layout = Layout { auto_arrange: false, ..Default::default() };
        let outcome = restore_on(&desktop, &layout, &[target("a", 100, 100)], 2, NO_PAUSE);
        assert!(outcome.confirmed());
        assert_eq!(*desktop.flags.borrow() & AUTO, 0);
        assert!(desktop.flag_log.borrow().iter().all(|(mask, _)| *mask != AUTO));
    }

    #[test]
    fn auto_arrange_left_on_by_an_interrupted_restore_is_turned_off_and_verified() {
        let desktop = FakeDesktop::new(AUTO, Some(vec![("a".into(), (5, 5))]), true);
        let layout = Layout { auto_arrange: false, ..Default::default() };
        let outcome = restore_on(&desktop, &layout, &[target("a", 100, 100)], 2, NO_PAUSE);
        assert!(outcome.confirmed());
        assert_eq!(*desktop.flags.borrow() & AUTO, 0);
    }

    #[test]
    fn an_empty_listing_with_a_non_empty_saved_layout_is_unavailable_not_zero_targets() {
        let desktop = FakeDesktop::new(0, Some(Vec::new()), true);
        let outcome = restore_on(&desktop, &Layout::default(), &[target("a", 1, 1)], 2, NO_PAUSE);
        assert_eq!(outcome, Restored::Unavailable);
        assert!(after_restore(&sample_stored(), outcome).is_some());
        assert!(desktop.flag_log.borrow().is_empty());
    }

    fn named(names: &[&str]) -> IconSnapshot {
        names.iter().map(|n| (n.to_string(), (5, 5))).collect()
    }

    #[test]
    fn a_partial_listing_does_not_consume_the_layout_before_the_enumeration_settles() {
        let desktop = FakeDesktop::new(0, Some(named(&["a", "b", "c"])), true);
        desktop.scripted_listings.borrow_mut().extend([named(&["c"]), named(&["a", "c"]), named(&["a", "b", "c"])]);
        let targets = [target("a", 100, 100), target("b", 200, 200)];
        let outcome = restore_on(&desktop, &Layout::default(), &targets, 2, NO_PAUSE);
        assert_eq!(outcome, Restored::Applied { expected: 2, mismatched: 0 });
        assert_eq!(desktop.icons.borrow().as_ref().unwrap()[0].1, (100, 100));
    }

    #[test]
    fn an_enumeration_that_never_settles_is_unavailable_and_keeps_the_copy() {
        let desktop = FakeDesktop::new(0, Some(named(&["c"])), true);
        let shifting: Vec<IconSnapshot> = (0..12).map(|n| named(&vec!["x"; n + 1])).collect();
        desktop.scripted_listings.borrow_mut().extend(shifting);
        let outcome = restore_on(&desktop, &Layout::default(), &[target("a", 1, 1)], 2, NO_PAUSE);
        assert_eq!(outcome, Restored::Unavailable);
        assert!(after_restore(&sample_stored(), outcome).is_some());
    }

    #[test]
    fn a_stable_listing_without_a_saved_name_treats_it_as_removed() {
        let desktop = FakeDesktop::new(0, Some(named(&["c"])), true);
        let outcome = restore_on(&desktop, &Layout::default(), &[target("a", 1, 1), target("c", 9, 9)], 2, NO_PAUSE);
        assert_eq!(outcome, Restored::Applied { expected: 1, mismatched: 0 });
    }

    #[test]
    fn a_genuinely_empty_saved_layout_still_succeeds_on_an_empty_desktop() {
        let desktop = FakeDesktop::new(0, Some(Vec::new()), true);
        assert!(restore_on(&desktop, &Layout::default(), &[], 2, NO_PAUSE).confirmed());
    }

    #[test]
    fn snap_to_grid_is_restored_even_when_no_icon_needs_to_move() {
        let desktop = FakeDesktop::new(0, Some(vec![("a".into(), (5, 5))]), true);
        let layout = Layout { snap_to_grid: true, ..Default::default() };
        let outcome = restore_on(&desktop, &layout, &[target("gone", 1, 1), target("a", 5, 5)], 2, NO_PAUSE);
        assert!(outcome.confirmed());
        assert_eq!(*desktop.flags.borrow() & SNAP, SNAP);
    }

    #[test]
    fn snap_to_grid_left_off_by_an_interrupted_attempt_is_turned_back_on() {
        let desktop = FakeDesktop::new(0, Some(vec![("a".into(), (100, 100))]), true);
        let layout = Layout { snap_to_grid: true, ..Default::default() };
        let outcome = restore_on(&desktop, &layout, &[target("a", 100, 100)], 2, NO_PAUSE);
        assert!(outcome.confirmed());
        assert_eq!(*desktop.flags.borrow() & SNAP, SNAP);
    }

    #[test]
    fn a_flag_that_cannot_be_turned_off_makes_the_restore_unconfirmed() {
        let mut desktop = FakeDesktop::new(AUTO, Some(vec![("a".into(), (5, 5))]), true);
        desktop.set_flags_works = false;
        let layout = Layout { auto_arrange: false, ..Default::default() };
        let outcome = restore_on(&desktop, &layout, &[target("a", 100, 100)], 2, NO_PAUSE);
        assert!(!outcome.confirmed());
    }

    #[test]
    fn unreadable_flags_are_unavailable_and_never_replaced_by_defaults() {
        let mut desktop = FakeDesktop::new(0, Some(vec![("a".into(), (5, 5))]), true);
        desktop.flags_readable = false;
        let outcome = restore_on(&desktop, &Layout::default(), &[target("a", 100, 100)], 2, NO_PAUSE);
        assert_eq!(outcome, Restored::Unavailable);
        assert!(desktop.flag_log.borrow().is_empty());
    }

    #[test]
    fn a_desktop_that_really_auto_arranges_is_left_alone() {
        let desktop = FakeDesktop::new(AUTO, Some(vec![("a".into(), (5, 5))]), true);
        let layout = Layout { auto_arrange: true, ..Default::default() };
        let outcome = restore_on(&desktop, &layout, &[target("a", 100, 100)], 2, NO_PAUSE);
        assert!(outcome.confirmed());
        assert!(desktop.flag_log.borrow().is_empty());
    }

    #[test]
    fn snap_to_grid_is_switched_back_on_even_when_positioning_fails() {
        let desktop = FakeDesktop::new(SNAP, Some(vec![("a".into(), (5, 5))]), false);
        let layout = Layout { snap_to_grid: true, ..Default::default() };
        let outcome = restore_on(&desktop, &layout, &[target("a", 100, 100)], 2, NO_PAUSE);
        assert_eq!(outcome, Restored::Applied { expected: 1, mismatched: 1 });
        assert!(!outcome.confirmed());
        assert_eq!(*desktop.flags.borrow() & SNAP, SNAP);
    }

    #[test]
    fn with_snap_to_grid_a_landing_within_half_a_cell_counts_as_restored() {
        let mut desktop = FakeDesktop::new(SNAP, Some(vec![("a".into(), (5, 5))]), true);
        desktop.snap_shifts_by = 10;
        let layout = Layout { snap_to_grid: true, spacing_x: 77, spacing_y: 82, ..Default::default() };
        let outcome = restore_on(&desktop, &layout, &[target("a", 100, 100)], 2, NO_PAUSE);
        assert!(outcome.confirmed());
    }

    #[test]
    fn a_failed_move_that_leaves_the_icon_in_a_neighbouring_cell_is_not_confirmed() {
        let desktop = FakeDesktop::new(SNAP, Some(vec![("a".into(), (1425, 100))]), false);
        let layout = Layout { snap_to_grid: true, spacing_x: 77, spacing_y: 82, ..Default::default() };
        let outcome = restore_on(&desktop, &layout, &[target("a", 1386, 100)], 2, NO_PAUSE);
        assert_eq!(outcome, Restored::Applied { expected: 1, mismatched: 1 });
        assert!(after_restore(&sample_stored(), outcome).is_some());
    }

    #[test]
    fn final_positions_after_snapping_back_are_verified_not_assumed() {
        let mut desktop = FakeDesktop::new(SNAP, Some(vec![("a".into(), (5, 5))]), true);
        desktop.snap_shifts_by = 10;
        desktop.effective_spacing = None;
        let layout = Layout { snap_to_grid: true, ..Default::default() };
        let outcome = restore_on(&desktop, &layout, &[target("a", 100, 100)], 2, NO_PAUSE);
        assert_eq!(outcome, Restored::Applied { expected: 1, mismatched: 1 });
    }

    #[test]
    fn a_correct_landing_followed_by_a_neighbouring_cell_is_not_confirmed() {
        let mut desktop = FakeDesktop::new(SNAP, Some(vec![("a".into(), (5, 5))]), true);
        desktop.snap_shifts_by = 39;
        let layout = Layout { snap_to_grid: true, spacing_x: 77, spacing_y: 82, ..Default::default() };
        let outcome = restore_on(&desktop, &layout, &[target("a", 1386, 100)], 2, NO_PAUSE);
        assert_eq!(outcome, Restored::Applied { expected: 1, mismatched: 1 });
    }

    #[test]
    fn the_effective_grid_decides_the_cell_not_the_saved_spacing() {
        let mut desktop = FakeDesktop::new(SNAP, Some(vec![("a".into(), (5, 5))]), true);
        desktop.snap_shifts_by = 39;
        desktop.effective_spacing = Some((77, 82));
        let layout = Layout { snap_to_grid: true, spacing_x: 200, spacing_y: 200, ..Default::default() };
        let outcome = restore_on(&desktop, &layout, &[target("a", 1386, 100)], 2, NO_PAUSE);
        assert_eq!(outcome, Restored::Applied { expected: 1, mismatched: 1 });
        desktop.snap_shifts_by = 30;
        let outcome = restore_on(&desktop, &layout, &[target("a", 1386, 100)], 2, NO_PAUSE);
        assert!(outcome.confirmed());
    }

    #[test]
    fn positions_that_drift_after_the_verification_are_caught_by_the_final_recheck() {
        let desktop = FakeDesktop::new(SNAP, Some(vec![("a".into(), (1425, 100))]), true);
        let layout = Layout { snap_to_grid: true, spacing_x: 77, spacing_y: 82, ..Default::default() };
        assert!(!positions_hold(&desktop, &layout, &[target("a", 1386, 100)], &[]));
        assert!(positions_hold(&desktop, &layout, &[target("a", 1420, 100)], &[]));
        assert_eq!(
            downgraded(Restored::Applied { expected: 1, mismatched: 0 }),
            Restored::Applied { expected: 1, mismatched: 1 }
        );
    }

    #[test]
    fn a_pause_in_the_enumeration_does_not_turn_missing_names_into_removed_ones() {
        let desktop = FakeDesktop::new(0, Some(named(&["a", "b", "c"])), true);
        desktop.scripted_listings.borrow_mut().extend([
            named(&["c"]),
            named(&["c"]),
            named(&["c"]),
            named(&["a", "b", "c"]),
        ]);
        let targets = [target("a", 100, 100), target("b", 200, 200), target("c", 300, 300)];
        let outcome = restore_on(&desktop, &Layout::default(), &targets, 2, NO_PAUSE);
        assert_eq!(outcome, Restored::Applied { expected: 3, mismatched: 0 });
    }

    #[test]
    fn a_listing_with_none_of_the_saved_names_keeps_the_copy() {
        let desktop = FakeDesktop::new(0, Some(named(&["other"])), true);
        let outcome = restore_on(&desktop, &Layout::default(), &[target("a", 1, 1)], 2, NO_PAUSE);
        assert_eq!(outcome, Restored::Unavailable);
    }

    #[test]
    fn the_refresh_never_forgets_saved_names_that_are_missing_from_a_capture() {
        let mut stored = Layout { icons: vec![target("a", 1, 1), target("b", 2, 2)], ..Default::default() };
        let current =
            Layout { icons: vec![target("b", 20, 20), target("c", 3, 3)], origin: [4, 5], ..Default::default() };
        merge_positions(&mut stored, current);
        let by_name: std::collections::HashMap<&str, (i32, i32)> =
            stored.icons.iter().map(|i| (i.name.as_str(), (i.x, i.y))).collect();
        assert_eq!(by_name["a"], (5, 6));
        assert_eq!(by_name["b"], (20, 20));
        assert_eq!(by_name["c"], (3, 3));
        assert_eq!(stored.origin, [4, 5]);
    }

    #[test]
    fn a_kept_icon_survives_a_top_reservation_and_returns_to_its_original_place() {
        let mut stored = Layout { icons: vec![target("a", 10, 100)], origin: [0, 0], ..Default::default() };
        let during = Layout { icons: vec![target("b", 50, 150)], origin: [0, 30], ..Default::default() };
        merge_positions(&mut stored, during);
        let back =
            Layout { icons: vec![target("a", 10, 130), target("b", 50, 150)], origin: [0, 30], ..Default::default() };
        merge_positions(&mut stored, back);
        assert_eq!(stored.origin, [0, 30]);
        let restored = shifted(&stored, [0, 0, 0, 0]);
        let a = restored.iter().find(|i| i.name == "a").unwrap();
        let b = restored.iter().find(|i| i.name == "b").unwrap();
        assert_eq!((a.x, a.y), (10, 100));
        assert_eq!((b.x, b.y), (50, 120));
        let kept = Layout { icons: vec![target("a", 10, 100)], origin: [0, 0], ..Default::default() };
        let mut moved = kept.clone();
        merge_positions(
            &mut moved,
            Layout { icons: vec![target("b", 50, 150)], origin: [0, 30], ..Default::default() },
        );
        let a_after = moved.icons.iter().find(|i| i.name == "a").unwrap();
        assert_eq!(shifted(&moved, [0, 0, 0, 0]).iter().find(|i| i.name == "a").unwrap().y, 100);
        assert_eq!(a_after.y, 130);
    }

    #[test]
    fn the_confirmed_names_come_from_the_validated_moves_not_from_another_enumeration() {
        let desktop = FakeDesktop::new(0, Some(named(&["a", "b", "c"])), true);
        let targets = [target("a", 100, 100), target("b", 200, 200)];
        let (outcome, confirmed) = restore_on_confirming(&desktop, &Layout::default(), &targets, 2, NO_PAUSE);
        assert_eq!(outcome, Restored::Applied { expected: 2, mismatched: 0 });
        assert_eq!(confirmed, vec!["a".to_string(), "b".to_string()]);
        let failing = FakeDesktop::new(0, Some(named(&["a", "b"])), false);
        let (outcome, confirmed) = restore_on_confirming(&failing, &Layout::default(), &targets, 2, NO_PAUSE);
        assert!(!outcome.confirmed());
        assert!(confirmed.is_empty());
    }

    #[test]
    fn an_incomplete_confirmed_set_never_authorises_deleting_the_copy() {
        let ok = Restored::Applied { expected: 2, mismatched: 0 };
        let both = vec!["a".to_string(), "b".to_string()];
        assert!(finalize_outcome(ok, &both, || true).confirmed());
        assert!(!finalize_outcome(ok, &both, || false).confirmed());
        assert!(!finalize_outcome(ok, &[], || true).confirmed());
        assert!(!finalize_outcome(ok, &["a".to_string()], || true).confirmed());
        let none = Restored::Applied { expected: 0, mismatched: 0 };
        assert!(finalize_outcome(none, &[], || false).confirmed());
    }

    #[test]
    fn every_unreliable_final_reading_keeps_the_stored_file_through_the_whole_decision() {
        let targets = [target("a", 100, 100), target("b", 200, 200)];
        let readings: Vec<IconSnapshot> = vec![
            Vec::new(),
            named(&["c"]),
            vec![("a".into(), (100, 100))],
            vec![("a".into(), (140, 100)), ("b".into(), (200, 240))],
        ];
        for reading in readings {
            let desktop = FakeDesktop::new(0, Some(named(&["a", "b"])), true);
            let (outcome, confirmed) = restore_on_confirming(&desktop, &Layout::default(), &targets, 2, NO_PAUSE);
            assert!(outcome.confirmed());
            desktop.scripted_listings.borrow_mut().push_back(reading);
            let decided = finalize_outcome(outcome, &confirmed, || {
                positions_hold(&desktop, &Layout::default(), &targets, &confirmed)
            });
            assert!(after_restore(&sample_stored(), decided).is_some());
        }
        let desktop = FakeDesktop::new(0, Some(named(&["a", "b"])), true);
        let (outcome, confirmed) = restore_on_confirming(&desktop, &Layout::default(), &targets, 2, NO_PAUSE);
        let decided = finalize_outcome(outcome, &confirmed, || {
            positions_hold(&desktop, &Layout::default(), &targets, &confirmed)
        });
        assert!(after_restore(&sample_stored(), decided).is_none());
    }

    #[test]
    fn the_final_check_requires_every_confirmed_icon_to_reappear_in_place() {
        let layout = Layout::default();
        let targets = [target("a", 100, 100), target("b", 200, 200)];
        let confirmed = vec!["a".to_string(), "b".to_string()];
        let desktop = FakeDesktop::new(0, Some(vec![("a".into(), (100, 100)), ("b".into(), (200, 200))]), true);
        assert!(positions_hold(&desktop, &layout, &targets, &confirmed));
        desktop.scripted_listings.borrow_mut().push_back(Vec::new());
        assert!(!positions_hold(&desktop, &layout, &targets, &confirmed));
        desktop.scripted_listings.borrow_mut().push_back(named(&["c"]));
        assert!(!positions_hold(&desktop, &layout, &targets, &confirmed));
        desktop.scripted_listings.borrow_mut().push_back(vec![("a".into(), (140, 100)), ("b".into(), (200, 240))]);
        assert!(!positions_hold(&desktop, &layout, &targets, &confirmed));
        assert!(positions_hold(&desktop, &layout, &targets, &confirmed));
    }

    #[test]
    fn clearing_the_copy_cannot_interleave_with_a_newer_owners_write() {
        let dir = std::env::temp_dir().join(format!("pomar-icon-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("desktop-icons.json");
        let old = Stored { owner_pid: 10, ..sample_stored() };
        let new = Stored { owner_pid: 20, ..sample_stored() };
        std::fs::write(&path, serde_json::to_string(&old).unwrap()).unwrap();
        let lock =
            crate::taskbar::named_lock(&windows::core::HSTRING::from("Local\\PomarIconRecordLock"), 5000).unwrap();
        let racing = {
            let path = path.clone();
            let old = old.clone();
            std::thread::spawn(move || clear_unless_replaced(&path, &old))
        };
        std::thread::sleep(std::time::Duration::from_millis(300));
        std::fs::write(&path, serde_json::to_string(&new).unwrap()).unwrap();
        drop(lock);
        assert!(!racing.join().unwrap());
        assert!(path.exists());
        assert!(clear_unless_replaced(&path, &new));
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_icons_still_on_the_desktop_are_moved_and_positions_are_verified() {
        let desktop = FakeDesktop::new(SNAP, Some(vec![("a".into(), (5, 5)), ("b".into(), (9, 9))]), true);
        let layout = Layout { snap_to_grid: true, ..Default::default() };
        let outcome = restore_on(&desktop, &layout, &[target("a", 100, 100), target("gone", 1, 1)], 2, NO_PAUSE);
        assert_eq!(outcome, Restored::Applied { expected: 1, mismatched: 0 });
        assert_eq!(desktop.icons.borrow().as_ref().unwrap()[0].1, (100, 100));
        assert_eq!(desktop.icons.borrow().as_ref().unwrap()[1].1, (9, 9));
        assert_eq!(*desktop.flags.borrow() & SNAP, SNAP);
    }

    #[test]
    fn the_saved_copy_is_never_dropped_by_failures_only_by_confirmation() {
        let stored = sample_stored();
        assert!(after_restore(&stored, Restored::Applied { expected: 2, mismatched: 0 }).is_none());
        let unconfirmed = Restored::Applied { expected: 2, mismatched: 1 };
        let kept = after_restore(&stored, unconfirmed).unwrap();
        assert_eq!(kept.failed_restores, 1);
        let exhausted = Stored { failed_restores: MAX_FAILED_RESTORES - 1, ..stored };
        let last = after_restore(&exhausted, unconfirmed).unwrap();
        assert!(retries_exhausted(&last));
        assert_eq!(last.failed_restores, MAX_FAILED_RESTORES);
        assert!(after_restore(&last, Restored::Unavailable).is_some());
    }

    #[test]
    fn writing_the_saved_copy_reports_failure_when_the_folder_is_not_writable() {
        let dir = std::env::temp_dir().join(format!("pomar-icons-blocked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let blocker = dir.join("Pomar");
        std::fs::write(&blocker, b"a file where the folder should be").unwrap();
        let previous = std::env::var("LOCALAPPDATA").ok();
        unsafe { std::env::set_var("LOCALAPPDATA", &dir) };
        let written = write_stored(&sample_stored());
        match previous {
            Some(value) => unsafe { std::env::set_var("LOCALAPPDATA", value) },
            None => unsafe { std::env::remove_var("LOCALAPPDATA") },
        }
        assert!(!written);
        let _ = std::fs::remove_dir_all(&dir);
    }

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
            failed_restores: 2,
        };
        let text = serde_json::to_string(&stored).unwrap();
        assert_eq!(serde_json::from_str::<Stored>(&text).unwrap(), stored);
    }
}
