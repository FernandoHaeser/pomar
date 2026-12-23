use crate::appbar::Edge;
use std::ffi::c_void;
use windows::Win32::Foundation::POINT;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongW, HWND_TOPMOST, SET_WINDOW_POS_FLAGS, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SetWindowPos, WS_EX_TOPMOST,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct Geometry {
    pub shelf: RECT,
    pub face: RECT,
    pub monitor: RECT,
    pub pad: i32,
}

impl Geometry {
    pub fn shelf_width(&self) -> i32 {
        self.shelf.right - self.shelf.left
    }

    pub fn shelf_height(&self) -> i32 {
        self.shelf.bottom - self.shelf.top
    }

    pub fn hidden_offset(&self) -> i32 {
        (self.monitor.bottom - 1) - self.face.top
    }

    pub fn hidden_offset_top(&self) -> i32 {
        -(self.face.bottom - self.monitor.top - 1)
    }

    pub fn hidden_offset_left(&self) -> i32 {
        -(self.face.right - self.monitor.left - 1)
    }

    pub fn hidden_offset_right(&self) -> i32 {
        (self.monitor.right - 1) - self.face.left
    }

    pub fn hidden_offset_for(&self, edge: Edge) -> i32 {
        match edge {
            Edge::Bottom => self.hidden_offset(),
            Edge::Top => self.hidden_offset_top(),
            Edge::Left => self.hidden_offset_left(),
            Edge::Right => self.hidden_offset_right(),
        }
    }
}

pub struct MonitorAreas {
    pub full: RECT,
    pub work: RECT,
}

pub fn primary_monitor() -> MonitorAreas {
    unsafe {
        let monitor: HMONITOR = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut info);
        let work = if crate::taskbar::hidden_by_window() { info.rcMonitor } else { info.rcWork };
        MonitorAreas { full: info.rcMonitor, work }
    }
}

pub fn dpi_to_scale(dpi: u32) -> f64 {
    if dpi == 0 { 1.0 } else { dpi as f64 / 96.0 }
}

pub fn monitor_scale() -> f64 {
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let (mut x, mut y) = (0u32, 0u32);
        match GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) {
            Ok(()) => dpi_to_scale(x),
            Err(_) => 1.0,
        }
    }
}

pub struct DockLayout {
    pub edge: Edge,
    pub edge_position: i32,
    pub length: i32,
    pub thickness: i32,
    pub headroom: i32,
    pub side: i32,
    pub pad: i32,
}

pub fn compute_dock(monitor: &MonitorAreas, layout: &DockLayout) -> Geometry {
    let DockLayout { edge, edge_position, length, thickness, headroom, side, pad } = *layout;
    match edge {
        Edge::Bottom | Edge::Top => compute(monitor, edge_position, length, thickness, headroom, side, pad),
        Edge::Left | Edge::Right => {
            let center = (monitor.work.top + monitor.work.bottom) / 2;
            let top = center - length / 2;
            let (left, right) = if edge == Edge::Left {
                (edge_position, edge_position + thickness)
            } else {
                (edge_position - thickness, edge_position)
            };
            let shelf = RECT { left, top, right, bottom: top + length };
            let face = if edge == Edge::Left {
                RECT { left, top: top - side, right: right + headroom, bottom: shelf.bottom + side }
            } else {
                RECT { left: left - headroom, top: top - side, right, bottom: shelf.bottom + side }
            };
            Geometry { shelf, face, monitor: monitor.full, pad }
        }
    }
}

pub fn compute(
    monitor: &MonitorAreas,
    bottom_edge: i32,
    shelf_width: i32,
    shelf_height: i32,
    headroom: i32,
    side: i32,
    pad: i32,
) -> Geometry {
    let center = (monitor.work.left + monitor.work.right) / 2;
    let shelf_left = center - shelf_width / 2;
    let shelf_top = bottom_edge - shelf_height;
    Geometry {
        shelf: RECT { left: shelf_left, top: shelf_top, right: shelf_left + shelf_width, bottom: bottom_edge },
        face: RECT {
            left: shelf_left - side,
            top: shelf_top - headroom,
            right: shelf_left + shelf_width + side,
            bottom: bottom_edge,
        },
        monitor: monitor.full,
        pad,
    }
}

pub fn compute_top(monitor: &MonitorAreas, top_edge: i32, height: i32, pad: i32) -> Geometry {
    let rect = RECT { left: monitor.work.left, top: top_edge, right: monitor.work.right, bottom: top_edge + height };
    Geometry { shelf: rect, face: rect, monitor: monitor.full, pad }
}

pub fn grown_glass_rect(geometry: &Geometry, edge: Edge, before: i32, after: i32, rise: i32, offset: i32) -> RECT {
    let pad = geometry.pad;
    let mut rect = RECT {
        left: geometry.shelf.left - pad,
        top: geometry.shelf.top - pad,
        right: geometry.shelf.right + pad,
        bottom: geometry.shelf.bottom + pad,
    };
    let before = before.max(0);
    let after = after.max(0);
    let rise = rise.max(0);
    match edge {
        Edge::Left | Edge::Right => {
            rect.top -= before;
            rect.bottom += after;
            if edge == Edge::Left {
                rect.right += rise;
            } else {
                rect.left -= rise;
            }
            rect.left += offset;
            rect.right += offset;
        }
        _ => {
            rect.left -= before;
            rect.right += after;
            rect.top -= rise;
            rect.top += offset;
            rect.bottom += offset;
        }
    }
    rect
}

pub fn apply(face: isize, shelf: isize, geometry: &Geometry, edge: Edge, offset: i32) {
    let (offset_x, offset_y) = if matches!(edge, Edge::Left | Edge::Right) { (offset, 0) } else { (0, offset) };
    let face_hwnd = HWND(face as *mut c_void);
    let shelf_hwnd = HWND(shelf as *mut c_void);
    let keep_order = if is_topmost(face_hwnd) { SWP_NOZORDER } else { SET_WINDOW_POS_FLAGS(0) };
    unsafe {
        let _ = SetWindowPos(
            face_hwnd,
            Some(HWND_TOPMOST),
            geometry.face.left + offset_x,
            geometry.face.top + offset_y,
            geometry.face.right - geometry.face.left,
            geometry.face.bottom - geometry.face.top,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | keep_order,
        );
        let _ = SetWindowPos(
            shelf_hwnd,
            Some(face_hwnd),
            geometry.shelf.left + offset_x - geometry.pad,
            geometry.shelf.top + offset_y - geometry.pad,
            geometry.shelf_width() + geometry.pad * 2,
            geometry.shelf_height() + geometry.pad * 2,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

fn is_topmost(hwnd: HWND) -> bool {
    unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dpi_maps_to_the_windows_scale_steps() {
        assert_eq!(super::dpi_to_scale(96), 1.0);
        assert_eq!(super::dpi_to_scale(120), 1.25);
        assert_eq!(super::dpi_to_scale(144), 1.5);
        assert_eq!(super::dpi_to_scale(0), 1.0);
    }

    use super::*;

    fn monitor() -> MonitorAreas {
        let full = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        MonitorAreas { full, work: full }
    }

    fn monitor_with_left_taskbar() -> MonitorAreas {
        let full = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        MonitorAreas { full, work: RECT { left: 48, ..full } }
    }

    #[test]
    fn shelf_is_centered_and_face_has_headroom() {
        let geo = compute(&monitor(), 1070, 600, 72, 60, 10, 24);
        assert_eq!(geo.shelf.left, 660);
        assert_eq!(geo.shelf.bottom, 1070);
        assert_eq!(geo.face.top, geo.shelf.top - 60);
        assert_eq!(geo.pad, 24);
    }

    #[test]
    fn top_bar_avoids_left_taskbar() {
        let geo = compute_top(&monitor_with_left_taskbar(), 0, 30, 14);
        assert_eq!((geo.shelf.left, geo.shelf.right), (48, 1920));
    }

    #[test]
    fn top_bar_spans_monitor_and_hides_upward() {
        let geo = compute_top(&monitor(), 0, 30, 14);
        assert_eq!((geo.shelf.left, geo.shelf.right), (0, 1920));
        assert_eq!(geo.shelf_height(), 30);
        assert_eq!(geo.face.bottom + geo.hidden_offset_top(), 1);
    }

    #[test]
    fn grown_glass_rect_extends_only_along_the_main_axis() {
        let geo = compute(&monitor(), 1070, 600, 72, 60, 10, 24);
        let natural = grown_glass_rect(&geo, Edge::Bottom, 0, 0, 0, 0);
        assert_eq!((natural.left, natural.right), (geo.shelf.left - 24, geo.shelf.right + 24));
        let grown = grown_glass_rect(&geo, Edge::Bottom, 12, 18, 0, 0);
        assert_eq!(grown.left, natural.left - 12);
        assert_eq!(grown.right, natural.right + 18);
        assert_eq!((grown.top, grown.bottom), (natural.top, natural.bottom));
        let side = compute_dock(&monitor(), &layout(Edge::Left, 12));
        let grown_side = grown_glass_rect(&side, Edge::Left, 5, 7, 0, 0);
        let natural_side = grown_glass_rect(&side, Edge::Left, 0, 0, 0, 0);
        assert_eq!(grown_side.top, natural_side.top - 5);
        assert_eq!(grown_side.bottom, natural_side.bottom + 7);
        assert_eq!((grown_side.left, grown_side.right), (natural_side.left, natural_side.right));
    }

    #[test]
    fn glass_rises_toward_the_inside_of_the_screen_on_every_edge() {
        let bottom = compute(&monitor(), 1070, 600, 72, 60, 10, 24);
        let natural = grown_glass_rect(&bottom, Edge::Bottom, 0, 0, 0, 0);
        let risen = grown_glass_rect(&bottom, Edge::Bottom, 0, 0, 20, 0);
        assert_eq!((risen.top, risen.bottom), (natural.top - 20, natural.bottom));
        let left = compute_dock(&monitor(), &layout(Edge::Left, 12));
        let natural = grown_glass_rect(&left, Edge::Left, 0, 0, 0, 0);
        let risen = grown_glass_rect(&left, Edge::Left, 0, 0, 20, 0);
        assert_eq!((risen.left, risen.right), (natural.left, natural.right + 20));
        let right = compute_dock(&monitor(), &layout(Edge::Right, 12));
        let natural = grown_glass_rect(&right, Edge::Right, 0, 0, 0, 0);
        let risen = grown_glass_rect(&right, Edge::Right, 0, 0, 20, 0);
        assert_eq!((risen.left, risen.right), (natural.left - 20, natural.right));
    }

    #[test]
    fn grown_glass_rect_follows_the_autohide_offset() {
        let geo = compute(&monitor(), 1070, 600, 72, 60, 10, 24);
        let shifted = grown_glass_rect(&geo, Edge::Bottom, 0, 0, 0, 40);
        let natural = grown_glass_rect(&geo, Edge::Bottom, 0, 0, 0, 0);
        assert_eq!(shifted.top, natural.top + 40);
    }

    fn layout(edge: Edge, edge_position: i32) -> DockLayout {
        DockLayout { edge, edge_position, length: 600, thickness: 84, headroom: 60, side: 10, pad: 24 }
    }

    #[test]
    fn left_dock_is_vertically_centered_with_headroom_to_the_right() {
        let geo = compute_dock(&monitor(), &layout(Edge::Left, 12));
        assert_eq!((geo.shelf.left, geo.shelf.right), (12, 96));
        assert_eq!((geo.shelf.top, geo.shelf.bottom), (240, 840));
        assert_eq!(geo.face.right, 96 + 60);
        assert_eq!(geo.face.left + geo.hidden_offset_left() + (geo.face.right - geo.face.left), 1);
    }

    #[test]
    fn right_dock_mirrors_the_left_one() {
        let geo = compute_dock(&monitor(), &layout(Edge::Right, 1908));
        assert_eq!((geo.shelf.left, geo.shelf.right), (1824, 1908));
        assert_eq!(geo.face.left, 1824 - 60);
        assert_eq!(geo.face.left + geo.hidden_offset_right(), 1919);
    }

    #[test]
    fn bottom_dock_through_compute_dock_matches_compute() {
        let a = compute_dock(&monitor(), &layout(Edge::Bottom, 1070));
        let b = compute(&monitor(), 1070, 600, 84, 60, 10, 24);
        assert_eq!((a.shelf.left, a.shelf.top, a.face.top), (b.shelf.left, b.shelf.top, b.face.top));
    }

    #[test]
    fn hidden_offset_pushes_face_below_monitor() {
        let geo = compute(&monitor(), 1070, 600, 72, 60, 10, 24);
        assert_eq!(geo.face.top + geo.hidden_offset(), 1079);
    }
}
