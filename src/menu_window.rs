use crate::config::GlassSettings;
use crate::glass::{GlassWindow, Shape};
use crate::menu::{MenuItem, MenuKind};
use crate::placement;
use crate::state::{Surface, UserEvent};
use crate::ui;
use std::ffi::c_void;
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::platform::windows::WindowExtWindows;
use tao::window::Window;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow,
};
use wry::{WebContext, WebView};

pub const MENU_PAD: f64 = 26.0;
pub const MENU_RADIUS: f64 = 14.0;

pub struct MenuWindow {
    pub window: Window,
    pub webview: WebView,
    pub glass: GlassWindow,
    pub visible: bool,
    pub kind: Option<MenuKind>,
    anchor: (i32, i32),
    scale: f64,
    ready: bool,
    pending: Option<String>,
}

pub fn menu_origin(anchor: (i32, i32), size: (i32, i32), area: RECT) -> (i32, i32) {
    let (width, height) = size;
    let mut left = anchor.0;
    if left + width > area.right {
        left = anchor.0 - width;
    }
    left = left.clamp(area.left, (area.right - width).max(area.left));
    let mut top = anchor.1 - height;
    if top < area.top {
        top = anchor.1;
    }
    top = top.clamp(area.top, (area.bottom - height).max(area.top));
    (left, top)
}

impl MenuWindow {
    pub fn create(
        target: &EventLoopWindowTarget<UserEvent>,
        context: &mut WebContext,
        proxy: EventLoopProxy<UserEvent>,
        glass_settings: &GlassSettings,
    ) -> Option<MenuWindow> {
        let window = ui::make_interactive_face(target, "Pomar Menu");
        let webview = ui::make_webview(context, &window, Surface::Menu, "menu.html", proxy.clone());
        let mode_proxy = proxy;
        let glass = GlassWindow::create(
            "menu",
            glass_settings.clone(),
            Shape { radius: MENU_RADIUS as f32, pad: MENU_PAD as i32, tint_strength: 1.0, veil: false },
            move |dark: bool| {
                let _ = mode_proxy.send_event(UserEvent::GlassMode(Surface::Menu, dark));
            },
        )
        .ok()?;
        glass.follow_window(HWND(window.hwnd() as *mut c_void));
        glass.set_opacity(0);
        Some(MenuWindow {
            window,
            webview,
            glass,
            visible: false,
            kind: None,
            anchor: (0, 0),
            scale: 1.0,
            ready: false,
            pending: None,
        })
    }

    pub fn open(
        &mut self,
        kind: MenuKind,
        items: &[MenuItem],
        anchor: (i32, i32),
        scale: f64,
        glass_settings: &GlassSettings,
    ) {
        self.kind = Some(kind);
        self.anchor = anchor;
        self.scale = scale;
        let px = |v: f64| (v * scale).round() as i32;
        self.glass.set_settings(glass_settings.clone());
        self.glass.set_shape(Shape {
            radius: px(MENU_RADIUS) as f32,
            pad: px(MENU_PAD),
            tint_strength: 1.0,
            veil: false,
        });
        if let Ok(json) = serde_json::to_string(items) {
            if self.ready {
                self.send_items(&json);
            } else {
                self.pending = Some(json);
            }
        }
    }

    fn send_items(&self, json: &str) {
        let _ = self.webview.evaluate_script(&format!("window.pomar && window.pomar.show({json})"));
    }

    pub fn mark_ready(&mut self) {
        self.ready = true;
        if let Some(json) = self.pending.take() {
            self.send_items(&json);
        }
    }

    pub fn place(&mut self, width_css: f64, height_css: f64) {
        let px = |v: f64| (v * self.scale).round() as i32;
        let area = placement::primary_monitor().full;
        let (width, height) = (px(width_css), px(height_css));
        let (left, top) = menu_origin(self.anchor, (width, height), area);
        let face = HWND(self.window.hwnd() as *mut c_void);
        self.glass.set_opacity(255);
        unsafe {
            let _ = SetWindowPos(face, Some(HWND_TOPMOST), left, top, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let _ = SetWindowPos(
                self.glass.handle(),
                Some(face),
                left - px(MENU_PAD),
                top - px(MENU_PAD),
                width + px(MENU_PAD) * 2,
                height + px(MENU_PAD) * 2,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        self.glass.begin_reveal();
        self.glass.nudge();
        if !self.visible {
            self.visible = true;
            self.window.set_focus();
            let _ = self.webview.focus();
            let _ = self.webview.evaluate_script("window.pomar && window.pomar.shown()");
        }
    }

    pub fn close(&mut self) -> Option<MenuKind> {
        if !self.visible {
            return None;
        }
        self.visible = false;
        let _ = self.webview.evaluate_script("window.pomar && window.pomar.hidden()");
        self.glass.set_opacity(0);
        unsafe {
            let _ = ShowWindow(HWND(self.window.hwnd() as *mut c_void), SW_HIDE);
            let _ = ShowWindow(self.glass.handle(), SW_HIDE);
        }
        self.kind.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor() -> RECT {
        RECT { left: 0, top: 0, right: 1920, bottom: 1080 }
    }

    #[test]
    fn menu_opens_above_the_cursor_like_a_bottom_aligned_menu() {
        let (left, top) = menu_origin((800, 1000), (220, 180), monitor());
        assert_eq!((left, top), (800, 820));
    }

    #[test]
    fn menu_flips_left_and_down_near_the_edges() {
        let (left, top) = menu_origin((1900, 100), (220, 300), monitor());
        assert_eq!(left, 1680);
        assert_eq!(top, 100);
    }

    #[test]
    fn menu_never_leaves_the_monitor() {
        let (left, top) = menu_origin((-50, 1200), (220, 180), monitor());
        assert!(left >= 0 && top >= 0 && top + 180 <= 1080);
    }
}
