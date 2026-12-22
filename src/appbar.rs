use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{RegisterWindowMessageW, WM_USER};
use windows::core::w;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Top,
    Bottom,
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
            uEdge: if self.edge == Edge::Top { ABE_TOP } else { ABE_BOTTOM },
            rc: rect,
            ..Default::default()
        }
    }

    pub fn reserve(&mut self, monitor: RECT, height: i32) -> RECT {
        unsafe {
            let mut data = self.data(monitor);
            if !self.registered {
                SHAppBarMessage(ABM_NEW, &mut data);
                self.registered = true;
            }
            let top_edge = self.edge == Edge::Top;
            let mut rect = RECT {
                left: monitor.left,
                right: monitor.right,
                top: if top_edge { monitor.top } else { monitor.bottom - height },
                bottom: if top_edge { monitor.top + height } else { monitor.bottom },
            };
            data.rc = rect;
            SHAppBarMessage(ABM_QUERYPOS, &mut data);
            if top_edge {
                data.rc.bottom = data.rc.top + height;
            } else {
                data.rc.top = data.rc.bottom - height;
            }
            SHAppBarMessage(ABM_SETPOS, &mut data);
            rect = data.rc;
            rect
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

impl Drop for Appbar {
    fn drop(&mut self) {
        self.release();
    }
}
