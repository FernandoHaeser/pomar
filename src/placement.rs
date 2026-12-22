use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos,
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
}

pub struct MonitorAreas {
    pub full: RECT,
    pub work: RECT,
}

pub fn primary_monitor() -> MonitorAreas {
    unsafe {
        let monitor: HMONITOR = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(monitor, &mut info);
        let work = if crate::taskbar::hidden_by_window() { info.rcMonitor } else { info.rcWork };
        MonitorAreas { full: info.rcMonitor, work }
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
        shelf: RECT {
            left: shelf_left,
            top: shelf_top,
            right: shelf_left + shelf_width,
            bottom: bottom_edge,
        },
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

pub fn apply(face: isize, shelf: isize, geometry: &Geometry, offset_y: i32) {
    let face_hwnd = HWND(face as *mut c_void);
    let shelf_hwnd = HWND(shelf as *mut c_void);
    unsafe {
        let _ = SetWindowPos(
            face_hwnd,
            Some(HWND_TOPMOST),
            geometry.face.left,
            geometry.face.top + offset_y,
            geometry.face.right - geometry.face.left,
            geometry.face.bottom - geometry.face.top,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = SetWindowPos(
            shelf_hwnd,
            Some(face_hwnd),
            geometry.shelf.left - geometry.pad,
            geometry.shelf.top + offset_y - geometry.pad,
            geometry.shelf_width() + geometry.pad * 2,
            geometry.shelf_height() + geometry.pad * 2,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

#[cfg(test)]
mod tests {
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
    fn hidden_offset_pushes_face_below_monitor() {
        let geo = compute(&monitor(), 1070, 600, 72, 60, 10, 24);
        assert_eq!(geo.face.top + geo.hidden_offset(), 1079);
    }
}
