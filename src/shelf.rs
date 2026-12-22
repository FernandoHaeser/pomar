use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_BB_BLURREGION, DWM_BB_ENABLE, DWM_BLURBEHIND, DwmEnableBlurBehindWindow,
};
use windows::Win32::Graphics::Gdi::{
    BLACK_BRUSH, CreateRoundRectRgn, DeleteObject, GetStockObject, HBRUSH, HGDIOBJ, SetWindowRgn,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW,
    WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

pub struct Shelf {
    pub hwnd: isize,
}

unsafe extern "system" fn shelf_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

impl Shelf {
    pub fn create() -> Result<Shelf, String> {
        unsafe {
            let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            let class_name = w!("PomarShelf");
            let class = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(shelf_proc),
                hInstance: instance.into(),
                lpszClassName: class_name,
                hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                ..Default::default()
            };
            RegisterClassW(&class);
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class_name,
                w!("Pomar Shelf"),
                WS_POPUP,
                0,
                0,
                200,
                80,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .map_err(|e| e.to_string())?;
            Ok(Shelf { hwnd: hwnd.0 as isize })
        }
    }

    pub fn handle(&self) -> HWND {
        HWND(self.hwnd as *mut c_void)
    }

    pub fn set_round_region(&self, width: i32, height: i32, radius: i32) {
        unsafe {
            let window_region = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2);
            SetWindowRgn(self.handle(), Some(window_region), true);
            let blur_region = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2);
            let blur = DWM_BLURBEHIND {
                dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION,
                fEnable: true.into(),
                hRgnBlur: blur_region,
                fTransitionOnMaximized: false.into(),
            };
            let _ = DwmEnableBlurBehindWindow(self.handle(), &blur);
            let _ = DeleteObject(HGDIOBJ(blur_region.0));
        }
    }
}

impl Drop for Shelf {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.handle());
        }
    }
}
