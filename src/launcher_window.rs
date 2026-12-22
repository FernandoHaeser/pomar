use crate::config::GlassSettings;
use crate::glass::{GlassWindow, Shape};
use crate::placement;
use crate::state::{Surface, UserEvent};
use crate::{launch, ui};
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::platform::windows::WindowExtWindows;
use tao::window::Window;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow,
};
use wry::{WebContext, WebView};

pub const LAUNCHER_PAD: f64 = 30.0;
pub const LAUNCHER_RADIUS: f64 = 26.0;
pub const LAUNCHER_WIDTH: f64 = 680.0;
pub const LAUNCHER_MIN_HEIGHT: f64 = 76.0;
const GLASS_LEAD_MS: u64 = 30;
pub const FADE_MS: u64 = 130;
const BLUR_GRACE: Duration = Duration::from_millis(250);

pub struct LauncherWindow {
    pub window: Window,
    pub webview: WebView,
    pub glass: GlassWindow,
    pub visible: bool,
    generation: u32,
    shown_at: Instant,
    pad: i32,
    top: i32,
    left: i32,
    width: i32,
    scale: f64,
    face_height: i32,
    face_seq: Arc<AtomicU32>,
}

pub fn launcher_origin(
    monitor_left: i32,
    monitor_top: i32,
    monitor_width: i32,
    monitor_height: i32,
    width: i32,
) -> (i32, i32) {
    (monitor_left + (monitor_width - width) / 2, monitor_top + monitor_height * 18 / 100)
}

impl LauncherWindow {
    pub fn create(
        target: &EventLoopWindowTarget<UserEvent>,
        context: &mut WebContext,
        proxy: EventLoopProxy<UserEvent>,
        glass_settings: &GlassSettings,
    ) -> Option<LauncherWindow> {
        let window = ui::make_interactive_face(target, "Pomar Launcher");
        let webview = ui::make_webview(context, &window, Surface::Launcher, "launcher.html", proxy.clone());
        let mode_proxy = proxy;
        let glass = GlassWindow::create(
            "launcher",
            glass_settings.clone(),
            Shape { radius: LAUNCHER_RADIUS as f32, pad: LAUNCHER_PAD as i32, tint_strength: 1.0, veil: false },
            move |dark: bool| {
                let _ = mode_proxy.send_event(UserEvent::GlassMode(Surface::Launcher, dark));
            },
        )
        .ok()?;
        Some(LauncherWindow {
            window,
            webview,
            glass,
            visible: false,
            generation: 0,
            shown_at: Instant::now(),
            pad: LAUNCHER_PAD as i32,
            top: 0,
            left: 0,
            width: 0,
            scale: 1.0,
            face_height: 0,
            face_seq: Arc::new(AtomicU32::new(0)),
        })
    }

    fn place(&mut self, height_css: f64, activate: bool) {
        let height = (height_css * self.scale).round() as i32;
        unsafe {
            let face = HWND(self.window.hwnd() as *mut c_void);
            let flags = if activate { SWP_SHOWWINDOW } else { SWP_SHOWWINDOW | SWP_NOACTIVATE };
            let sequence = self.face_seq.fetch_add(1, Ordering::SeqCst) + 1;
            let growing = !activate && height > self.face_height;
            self.face_height = height;
            if growing {
                let shared = self.face_seq.clone();
                let handle = face.0 as isize;
                let (left, top, width) = (self.left, self.top, self.width);
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(GLASS_LEAD_MS));
                    if shared.load(Ordering::SeqCst) == sequence {
                        let face = HWND(handle as *mut c_void);
                        let _ = SetWindowPos(face, Some(HWND_TOPMOST), left, top, width, height, flags);
                    }
                });
            } else {
                let _ = SetWindowPos(face, Some(HWND_TOPMOST), self.left, self.top, self.width, height, flags);
            }
            let _ = SetWindowPos(self.glass.handle(), Some(face), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        self.glass.set_target(RECT {
            left: self.left - self.pad,
            top: self.top - self.pad,
            right: self.left + self.width + self.pad,
            bottom: self.top + height + self.pad,
        });
    }

    pub fn show(&mut self, scale: f64, glass_settings: &GlassSettings) {
        self.scale = scale;
        let px = |v: f64| (v * scale).round() as i32;
        let monitor = placement::primary_monitor().full;
        self.width = px(LAUNCHER_WIDTH);
        let (left, top) = launcher_origin(
            monitor.left,
            monitor.top,
            monitor.right - monitor.left,
            monitor.bottom - monitor.top,
            self.width,
        );
        self.left = left;
        self.top = top;
        self.pad = px(LAUNCHER_PAD);
        self.glass.set_settings(glass_settings.clone());
        self.glass.set_shape(Shape {
            radius: px(LAUNCHER_RADIUS) as f32,
            pad: self.pad,
            tint_strength: 1.0,
            veil: false,
        });
        self.glass.set_opacity(255);
        self.generation = self.generation.wrapping_add(1);
        self.visible = true;
        self.shown_at = Instant::now();
        self.glass.begin_reveal();
        self.place(LAUNCHER_MIN_HEIGHT, true);
        launch::activate(self.window.hwnd());
        let _ = self.webview.focus();
        let _ = self.webview.evaluate_script("window.pomar && window.pomar.shown()");
    }

    pub fn resize(&mut self, height_css: f64) {
        if self.visible && height_css >= 40.0 {
            self.place(height_css.min(900.0), false);
        }
    }

    pub fn begin_hide(&mut self, proxy: EventLoopProxy<UserEvent>) {
        if !self.visible {
            return;
        }
        self.visible = false;
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let _ = self.webview.evaluate_script("window.pomar && window.pomar.hidden()");
        self.glass.set_opacity(0);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(FADE_MS));
            let _ = proxy.send_event(UserEvent::FinishLauncherHide(generation));
        });
    }

    pub fn finish_hide(&mut self, generation: u32) {
        if generation != self.generation || self.visible {
            return;
        }
        unsafe {
            let _ = ShowWindow(HWND(self.window.hwnd() as *mut c_void), SW_HIDE);
            let _ = ShowWindow(self.glass.handle(), SW_HIDE);
        }
    }

    pub fn blur_should_close(&self) -> bool {
        self.visible && self.shown_at.elapsed() > BLUR_GRACE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_is_centered_horizontally_and_sits_in_the_upper_part() {
        let (left, top) = launcher_origin(0, 0, 1920, 1080, 680);
        assert_eq!(left, 620);
        assert_eq!(top, 194);
        let (left, top) = launcher_origin(1920, 100, 1280, 1000, 680);
        assert_eq!(left, 1920 + 300);
        assert_eq!(top, 100 + 180);
    }
}
