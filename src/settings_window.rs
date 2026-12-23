use crate::config::GlassSettings;
use crate::glass::{GlassWindow, Shape};
use crate::placement;
use crate::state::{Surface, UserEvent};
use crate::ui;
use std::ffi::c_void;
use tao::dpi::PhysicalPosition;
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::platform::windows::WindowExtWindows;
use tao::window::Window;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow,
};
use wry::{WebContext, WebView};

pub const SETTINGS_PAD: f64 = 30.0;
pub const SETTINGS_RADIUS: f64 = 28.0;
pub const SETTINGS_WIDTH: f64 = 560.0;
pub const SETTINGS_HEIGHT: f64 = 720.0;

pub struct SettingsWindow {
    pub window: Window,
    pub webview: WebView,
    pub glass: GlassWindow,
    pub visible: bool,
    pad: i32,
}

pub fn centered_rect(work: RECT, width: i32, height: i32, margin: i32) -> RECT {
    let height = height.min(work.bottom - work.top - margin * 2).max(200);
    let left = work.left + ((work.right - work.left) - width) / 2;
    let top = work.top + ((work.bottom - work.top) - height) / 2;
    RECT { left, top, right: left + width, bottom: top + height }
}

impl SettingsWindow {
    pub fn create(
        target: &EventLoopWindowTarget<UserEvent>,
        context: &mut WebContext,
        proxy: EventLoopProxy<UserEvent>,
        glass_settings: &GlassSettings,
    ) -> Option<SettingsWindow> {
        let window = ui::make_interactive_face(target, "Pomar Settings");
        let webview = ui::make_webview(context, &window, Surface::Settings, "settings.html", proxy.clone());
        let mode_proxy = proxy;
        let glass = GlassWindow::create(
            "settings",
            glass_settings.clone(),
            Shape { radius: SETTINGS_RADIUS as f32, pad: SETTINGS_PAD as i32, tint_strength: 1.0, veil: false },
            move |dark: bool| {
                let _ = mode_proxy.send_event(UserEvent::GlassMode(Surface::Settings, dark));
            },
        )
        .ok()?;
        glass.follow_window(HWND(window.hwnd() as *mut c_void));
        Some(SettingsWindow { window, webview, glass, visible: false, pad: SETTINGS_PAD as i32 })
    }

    pub fn show(&mut self, scale: f64, glass_settings: &GlassSettings) {
        let px = |v: f64| (v * scale).round() as i32;
        let monitor = placement::primary_monitor();
        let rect = centered_rect(monitor.work, px(SETTINGS_WIDTH), px(SETTINGS_HEIGHT), px(24.0));
        self.pad = px(SETTINGS_PAD);
        self.glass.set_settings(glass_settings.clone());
        self.glass.set_shape(Shape {
            radius: px(SETTINGS_RADIUS) as f32,
            pad: self.pad,
            tint_strength: 1.0,
            veil: false,
        });
        self.glass.set_opacity(255);
        unsafe {
            let face = HWND(self.window.hwnd() as *mut c_void);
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
                rect.left - self.pad,
                rect.top - self.pad,
                rect.right - rect.left + self.pad * 2,
                rect.bottom - rect.top + self.pad * 2,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        self.glass.nudge();
        self.visible = true;
        self.window.set_focus();
        let _ = self.webview.focus();
        let _ = self.webview.evaluate_script("window.pomar && window.pomar.shown()");
    }

    pub fn follow(&self, position: PhysicalPosition<i32>) {
        unsafe {
            let _ = SetWindowPos(
                self.glass.handle(),
                Some(HWND(self.window.hwnd() as *mut c_void)),
                position.x - self.pad,
                position.y - self.pad,
                0,
                0,
                SWP_NOACTIVATE | windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE,
            );
        }
        self.glass.nudge();
    }

    pub fn hide(&mut self) {
        if !self.visible {
            return;
        }
        self.visible = false;
        let _ = self.webview.evaluate_script("window.pomar && window.pomar.hidden()");
        self.glass.set_opacity(0);
    }

    pub fn finish_hide(&mut self) {
        if self.visible {
            return;
        }
        unsafe {
            let _ = ShowWindow(HWND(self.window.hwnd() as *mut c_void), SW_HIDE);
            let _ = ShowWindow(self.glass.handle(), SW_HIDE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_is_centered_in_work_area() {
        let work = RECT { left: 48, top: 0, right: 1920, bottom: 1080 };
        let rect = centered_rect(work, 560, 720, 24);
        assert_eq!(rect.left, 48 + (1872 - 560) / 2);
        assert_eq!(rect.top, 180);
    }

    #[test]
    fn tall_window_is_limited_to_work_area() {
        let work = RECT { left: 0, top: 0, right: 1280, bottom: 600 };
        let rect = centered_rect(work, 560, 900, 24);
        assert_eq!(rect.bottom - rect.top, 552);
    }
}
