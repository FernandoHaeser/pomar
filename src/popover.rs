use crate::config::GlassSettings;
use crate::glass::{GlassWindow, Shape};
use crate::placement;
use crate::state::UserEvent;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tao::event_loop::EventLoopProxy;
use tao::platform::windows::WindowExtWindows;
use tao::window::Window;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow,
};
use wry::WebView;

pub const POPOVER_PAD: f64 = 30.0;
pub const POPOVER_RADIUS: f64 = 26.0;
pub const FADE_OUT_MS: u64 = 130;

#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    pub view: String,
    pub align_right: bool,
    pub x: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Left,
    Right,
}

#[allow(clippy::too_many_arguments)]
pub fn panel_rect(
    monitor: RECT,
    bar_bottom: i32,
    anchor_x: i32,
    align: Align,
    width: i32,
    height: i32,
    gap: i32,
    margin: i32,
) -> RECT {
    let raw_left = match align {
        Align::Left => anchor_x,
        Align::Right => anchor_x - width,
    };
    let left = raw_left.clamp(monitor.left + margin, (monitor.right - width - margin).max(monitor.left + margin));
    let top = bar_bottom + gap;
    let max_height = (monitor.bottom - top - margin).max(120);
    let height = height.min(max_height);
    RECT { left, top, right: left + width, bottom: top + height }
}

pub struct Popover {
    pub window: Window,
    pub webview: WebView,
    pub glass: GlassWindow,
    pub visible: bool,
    pub view: String,
    pub pending: Option<Pending>,
    pub anchor: (f64, bool),
    pub generation: u32,
    pub rect: Arc<Mutex<RECT>>,
    pub bar_rect: Arc<Mutex<RECT>>,
    dismisser: Option<Arc<AtomicBool>>,
}

impl Popover {
    pub fn new(window: Window, webview: WebView, glass: GlassWindow) -> Popover {
        Popover {
            window,
            webview,
            glass,
            visible: false,
            view: String::new(),
            pending: None,
            anchor: (0.0, true),
            generation: 0,
            rect: Arc::new(Mutex::new(RECT::default())),
            bar_rect: Arc::new(Mutex::new(RECT::default())),
            dismisser: None,
        }
    }

    pub fn face_handle(&self) -> isize {
        self.window.hwnd()
    }

    pub fn place(
        &mut self,
        width_css: f64,
        height_css: f64,
        scale: f64,
        bar_bottom: i32,
        origin_x: i32,
        glass_settings: &GlassSettings,
    ) {
        let px = |v: f64| (v * scale).round() as i32;
        let monitor = placement::primary_monitor().full;
        let (x_css, right) = self.anchor;
        let align = if right { Align::Right } else { Align::Left };
        let rect = panel_rect(
            monitor,
            bar_bottom,
            origin_x + px(x_css),
            align,
            px(width_css),
            px(height_css),
            px(6.0),
            px(8.0),
        );
        *self.rect.lock().unwrap() = rect;
        let pad = px(POPOVER_PAD);
        self.glass.set_settings(glass_settings.clone());
        self.glass.set_shape(Shape { radius: px(POPOVER_RADIUS) as f32, pad, tint_strength: 1.0, veil: false });
        unsafe {
            let face = HWND(self.face_handle() as *mut c_void);
            let _ = SetWindowPos(
                face,
                Some(HWND_TOPMOST),
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = SetWindowPos(
                self.glass.handle(),
                Some(face),
                rect.left - pad,
                rect.top - pad,
                rect.right - rect.left + pad * 2,
                rect.bottom - rect.top + pad * 2,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        self.glass.set_target(windows::Win32::Foundation::RECT {
            left: rect.left - pad,
            top: rect.top - pad,
            right: rect.right + pad,
            bottom: rect.bottom + pad,
        });
    }

    pub fn show(&mut self, proxy: EventLoopProxy<UserEvent>) {
        self.visible = true;
        self.glass.set_opacity(255);
        self.generation = self.generation.wrapping_add(1);
        self.start_dismisser(proxy);
    }

    pub fn begin_hide(&mut self, proxy: EventLoopProxy<UserEvent>) {
        if !self.visible {
            return;
        }
        self.glass.set_opacity(0);
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.stop_dismisser();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(FADE_OUT_MS));
            let _ = proxy.send_event(UserEvent::HidePopover(generation));
        });
    }

    pub fn finish_hide(&mut self, generation: u32) -> bool {
        if generation != self.generation || !self.visible {
            return false;
        }
        unsafe {
            let _ = ShowWindow(HWND(self.face_handle() as *mut c_void), SW_HIDE);
            let _ = ShowWindow(self.glass.handle(), SW_HIDE);
        }
        self.visible = false;
        true
    }

    fn start_dismisser(&mut self, proxy: EventLoopProxy<UserEvent>) {
        self.stop_dismisser();
        let stop = Arc::new(AtomicBool::new(false));
        self.dismisser = Some(stop.clone());
        let popover_rect = self.rect.clone();
        let bar_rect = self.bar_rect.clone();
        std::thread::spawn(move || {
            let mut was_down = true;
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(12));
                let down = unsafe {
                    (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0
                        || (GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16 & 0x8000) != 0
                };
                let escape = unsafe { (GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000) != 0 };
                let mut cursor = POINT::default();
                unsafe {
                    let _ = GetCursorPos(&mut cursor);
                }
                let inside = |rect: RECT| {
                    cursor.x >= rect.left && cursor.x < rect.right && cursor.y >= rect.top && cursor.y < rect.bottom
                };
                let in_panel = inside(*popover_rect.lock().unwrap());
                let in_bar = inside(*bar_rect.lock().unwrap());
                if escape || (down && !was_down && !in_panel && !in_bar) {
                    let _ = proxy.send_event(UserEvent::DismissPopover);
                    break;
                }
                was_down = down;
            }
        });
    }

    fn stop_dismisser(&mut self) {
        if let Some(stop) = self.dismisser.take() {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn right_aligned_panel_ends_at_anchor() {
        let rect = panel_rect(MONITOR, 30, 1700, Align::Right, 360, 500, 6, 8);
        assert_eq!(rect.right, 1700);
        assert_eq!(rect.top, 36);
    }

    #[test]
    fn panel_stays_inside_monitor() {
        let rect = panel_rect(MONITOR, 30, 1990, Align::Right, 360, 500, 6, 8);
        assert_eq!(rect.right, 1912);
        let left = panel_rect(MONITOR, 30, -50, Align::Left, 300, 200, 6, 8);
        assert_eq!(left.left, 8);
    }

    #[test]
    fn tall_panel_is_clamped_to_screen() {
        let rect = panel_rect(MONITOR, 30, 900, Align::Left, 300, 5000, 6, 8);
        assert_eq!(rect.bottom, 1072);
    }
}
