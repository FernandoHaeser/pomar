use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA,
    SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{RegisterWindowMessageW, WM_USER};
use windows::core::w;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

pub struct Appbar {
    hwnd: HWND,
    edge: Edge,
    registered: bool,
}

impl Appbar {
    pub fn new(hwnd: HWND, edge: Edge) -> Appbar {
        Appbar { hwnd, edge, registered: false }
    }

    fn data(&self, rect: RECT) -> APPBARDATA {
        APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: self.hwnd,
            uCallbackMessage: unsafe { RegisterWindowMessageW(w!("PomarAppBar")) }.max(WM_USER),
            uEdge: match self.edge {
                Edge::Top => ABE_TOP,
                Edge::Bottom => ABE_BOTTOM,
                Edge::Left => ABE_LEFT,
                Edge::Right => ABE_RIGHT,
            },
            rc: rect,
            ..Default::default()
        }
    }

    pub fn reserve(&mut self, monitor: RECT, thickness: i32) -> RECT {
        unsafe {
            let mut data = self.data(monitor);
            if !self.registered {
                if !crate::taskbar::arm_work_guard() {
                    crate::log::write("work area guard unavailable; not reserving screen space");
                    return monitor;
                }
                SHAppBarMessage(ABM_NEW, &mut data);
                self.registered = true;
            }
            data.rc = reserve_rect(monitor, self.edge, thickness);
            SHAppBarMessage(ABM_QUERYPOS, &mut data);
            data.rc = clamp_thickness(data.rc, self.edge, thickness);
            SHAppBarMessage(ABM_SETPOS, &mut data);
            data.rc
        }
    }

    pub fn release(&mut self) {
        if self.registered {
            unsafe {
                let mut data = self.data(RECT::default());
                SHAppBarMessage(ABM_REMOVE, &mut data);
            }
            self.registered = false;
        }
    }
}

pub fn reserve_rect(monitor: RECT, edge: Edge, thickness: i32) -> RECT {
    match edge {
        Edge::Top => RECT { bottom: monitor.top + thickness, ..monitor },
        Edge::Bottom => RECT { top: monitor.bottom - thickness, ..monitor },
        Edge::Left => RECT { right: monitor.left + thickness, ..monitor },
        Edge::Right => RECT { left: monitor.right - thickness, ..monitor },
    }
}

pub fn clamp_thickness(mut rect: RECT, edge: Edge, thickness: i32) -> RECT {
    match edge {
        Edge::Top => rect.bottom = rect.top + thickness,
        Edge::Bottom => rect.top = rect.bottom - thickness,
        Edge::Left => rect.right = rect.left + thickness,
        Edge::Right => rect.left = rect.right - thickness,
    }
    rect
}

impl Drop for Appbar {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn reserve_rect_hugs_each_edge() {
        assert_eq!(reserve_rect(MONITOR, Edge::Top, 30).bottom, 30);
        assert_eq!(reserve_rect(MONITOR, Edge::Bottom, 90).top, 990);
        assert_eq!(reserve_rect(MONITOR, Edge::Left, 90).right, 90);
        assert_eq!(reserve_rect(MONITOR, Edge::Right, 90).left, 1830);
    }

    #[test]
    fn clamp_thickness_keeps_requested_size_after_query() {
        let shifted = RECT { left: 48, top: 0, right: 1920, bottom: 1080 };
        let rect = clamp_thickness(shifted, Edge::Left, 90);
        assert_eq!((rect.left, rect.right), (48, 138));
    }
}
