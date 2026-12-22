use crate::config::DockSettings;
use std::ffi::c_void;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_SYSTEMBACKDROP_TYPE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BLACK_BRUSH, CreateRoundRectRgn, GetStockObject, HBRUSH, SetWindowRgn,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW,
    WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, s, w};

const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;
const DWMSBT_TRANSIENTWINDOW: i32 = 3;

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttributeData {
    attribute: u32,
    data: *mut c_void,
    size: usize,
}

type SetWindowCompositionAttribute =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttributeData) -> i32;

pub struct Shelf {
    pub hwnd: isize,
}

unsafe extern "system" fn shelf_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

impl Shelf {
    pub fn create(settings: &DockSettings) -> Result<Shelf, String> {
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
            let shelf = Shelf { hwnd: hwnd.0 as isize };
            shelf.apply_effect(settings);
            Ok(shelf)
        }
    }

    pub fn handle(&self) -> HWND {
        HWND(self.hwnd as *mut c_void)
    }

    pub fn apply_effect(&self, settings: &DockSettings) {
        let (r, g, b, a) = settings.tint_rgba();
        let gradient = ((a as u32) << 24) | ((b as u32) << 16) | ((g as u32) << 8) | r as u32;
        unsafe {
            let user32 = GetModuleHandleW(w!("user32.dll")).ok();
            let function = user32.and_then(|m| GetProcAddress(m, s!("SetWindowCompositionAttribute")));
            let mut applied = false;
            if let Some(function) = function {
                let set: SetWindowCompositionAttribute = std::mem::transmute(function);
                let mut policy = AccentPolicy {
                    accent_state: ACCENT_ENABLE_ACRYLICBLURBEHIND,
                    accent_flags: 2,
                    gradient_color: gradient,
                    animation_id: 0,
                };
                let mut data = WindowCompositionAttributeData {
                    attribute: WCA_ACCENT_POLICY,
                    data: &mut policy as *mut _ as *mut c_void,
                    size: std::mem::size_of::<AccentPolicy>(),
                };
                applied = set(self.handle(), &mut data) != 0;
            }
            if !applied {
                let backdrop = DWMSBT_TRANSIENTWINDOW;
                let _ = DwmSetWindowAttribute(
                    self.handle(),
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    &backdrop as *const _ as *const c_void,
                    std::mem::size_of::<i32>() as u32,
                );
            }
        }
    }

    pub fn set_round_region(&self, width: i32, height: i32, radius: i32) {
        unsafe {
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2);
            SetWindowRgn(self.handle(), Some(region), true);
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

#[allow(dead_code)]
fn unused(_: COLORREF, _: PCWSTR) {}
