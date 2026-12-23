use crate::appbar::{Appbar, Edge};
use crate::autohide::{AutoHide, Target};
use crate::config::{DockSettings, GlassSettings};
use crate::glass::{GlassWindow, Shape};
use crate::placement::{self, DockLayout, Geometry};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow,
};

pub const DOCK_GLASS_PAD: f64 = 28.0;
pub const DOCK_RADIUS_RATIO: f64 = 0.36;
pub const DOCK_END_MARGIN: f64 = 12.0;
pub const LABEL_GLASS_PAD: f64 = 14.0;
pub const VERTICAL_LABEL_ROOM: u32 = 130;
pub const LABEL_RADIUS: f64 = 11.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelBox {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

pub fn label_screen_rect(face: RECT, offset: (i32, i32), label: LabelBox, scale: f64, pad: i32) -> RECT {
    let left = face.left + offset.0 + (label.left * scale).round() as i32;
    let top = face.top + offset.1 + (label.top * scale).round() as i32;
    RECT {
        left: left - pad,
        top: top - pad,
        right: left + (label.width * scale).round() as i32 + pad,
        bottom: top + (label.height * scale).round() as i32 + pad,
    }
}

pub fn max_length_css(work_length_px: i32, scale: f64, side_margin_css: u32) -> f64 {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    (work_length_px as f64 / scale - 2.0 * (DOCK_END_MARGIN + side_margin_css as f64)).max(120.0)
}

pub fn work_length(work: windows::Win32::Foundation::RECT, edge: Edge) -> i32 {
    match edge {
        Edge::Left | Edge::Right => work.bottom - work.top,
        _ => work.right - work.left,
    }
}

pub fn edge_for(settings: &DockSettings) -> Edge {
    match settings.position.as_str() {
        "left" => Edge::Left,
        "right" => Edge::Right,
        _ => Edge::Bottom,
    }
}

pub const GROW_MS: u64 = 240;
const GROW_STEP_MS: u64 = 16;

pub fn ease_out(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn lerp_rect(from: RECT, to: RECT, t: f64) -> RECT {
    let mix = |a: i32, b: i32| (a as f64 + (b - a) as f64 * t).round() as i32;
    RECT {
        left: mix(from.left, to.left),
        top: mix(from.top, to.top),
        right: mix(from.right, to.right),
        bottom: mix(from.bottom, to.bottom),
    }
}

pub fn grows_along_the_edge(from: RECT, to: RECT, edge: Edge) -> bool {
    if from == to {
        return false;
    }
    match edge {
        Edge::Left | Edge::Right => from.left == to.left && from.right == to.right,
        _ => from.top == to.top && from.bottom == to.bottom,
    }
}

struct GrowAnimation {
    stop: Arc<AtomicBool>,
    shown: Arc<Mutex<RECT>>,
}

impl Drop for GrowAnimation {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub struct Dock {
    pub shelf: GlassWindow,
    label: GlassWindow,
    label_visible: bool,
    face: isize,
    appbar: Appbar,
    autohide: Option<AutoHide>,
    pub geometry: Arc<Mutex<Geometry>>,
    offset: Arc<AtomicI32>,
    pub hold: Arc<AtomicBool>,
    pub visible: bool,
    edge: Edge,
    extent: (i32, i32, i32),
    final_rect: Option<RECT>,
    grow: Option<GrowAnimation>,
    edge_at_last_layout: Edge,
}

impl Dock {
    pub fn new(shelf: GlassWindow, label: GlassWindow, face: isize) -> Dock {
        let appbar = Appbar::new(shelf.handle(), Edge::Bottom);
        Dock {
            shelf,
            label,
            label_visible: false,
            face,
            appbar,
            autohide: None,
            geometry: Arc::new(Mutex::new(Geometry::default())),
            offset: Arc::new(AtomicI32::new(0)),
            hold: Arc::new(AtomicBool::new(false)),
            visible: true,
            edge: Edge::Bottom,
            extent: (0, 0, 0),
            final_rect: None,
            grow: None,
            edge_at_last_layout: Edge::Bottom,
        }
    }

    pub fn relayout(&mut self, settings: &DockSettings, glass: &GlassSettings, length_css: f64, scale: f64) {
        if length_css <= 0.0 {
            return;
        }
        if !self.visible {
            self.appbar.release();
            return;
        }
        let px = |v: f64| (v * scale).round() as i32;
        let edge = edge_for(settings);
        if edge != self.edge {
            self.appbar.release();
            self.appbar = Appbar::new(self.shelf.handle(), edge);
            self.autohide = None;
            self.edge = edge;
        }
        let length = px(length_css);
        let thickness = px(settings.shelf_height() as f64);
        let margin = px(settings.margin as f64);
        let monitor = placement::primary_monitor();

        let reserve = settings.reserve_work_area && !settings.auto_hide;
        let edge_position = if reserve {
            let rect = self.appbar.reserve(monitor.full, thickness + margin * 2);
            match edge {
                Edge::Bottom => rect.bottom - margin,
                Edge::Left => rect.left + margin,
                Edge::Right => rect.right - margin,
                Edge::Top => rect.top + margin,
            }
        } else {
            self.appbar.release();
            match edge {
                Edge::Bottom => monitor.work.bottom - margin,
                Edge::Left => monitor.work.left + margin,
                Edge::Right => monitor.work.right - margin,
                Edge::Top => monitor.work.top + margin,
            }
        };

        let vertical_edge = matches!(edge, Edge::Left | Edge::Right);
        let layout = DockLayout {
            edge,
            edge_position,
            length,
            thickness,
            headroom: px((settings.headroom() + if vertical_edge { VERTICAL_LABEL_ROOM } else { 0 }) as f64),
            side: px(settings.side_margin() as f64),
            pad: px(DOCK_GLASS_PAD),
        };
        let computed = placement::compute_dock(&monitor, &layout);
        *self.geometry.lock().unwrap() = computed;
        self.label.set_settings(glass.clone());
        self.shelf.set_settings(glass.clone());
        self.shelf.set_shape(Shape {
            radius: (thickness as f64 * DOCK_RADIUS_RATIO) as f32,
            pad: px(DOCK_GLASS_PAD),
            tint_strength: 0.55,
            veil: false,
        });

        if settings.auto_hide {
            if self.autohide.is_none() {
                self.autohide = Some(AutoHide::start(Target {
                    face: self.face,
                    shelf: self.shelf.hwnd,
                    geometry: self.geometry.clone(),
                    offset: self.offset.clone(),
                    edge,
                    hold: self.hold.clone(),
                    glass: self.shelf.remote(),
                    full_opacity: 255,
                    reveal_delay_ms: settings.auto_hide_delay_ms,
                }));
            }
        } else {
            self.autohide = None;
            self.offset.store(0, Ordering::Relaxed);
            self.shelf.set_opacity(255);
        }
        self.extent = (0, 0, 0);
        let offset = self.offset.load(Ordering::Relaxed);
        let wanted = placement::grown_glass_rect(&computed, edge, 0, 0, 0, offset);
        let previous = self.final_rect.replace(wanted);
        let running = self.grow.is_some();
        let animate = !settings.auto_hide
            && previous.is_some_and(|from| grows_along_the_edge(from, wanted, edge))
            && edge == self.edge_at_last_layout;
        self.edge_at_last_layout = edge;
        if animate {
            let from = self.grow.as_ref().map(|g| *g.shown.lock().unwrap()).or(previous).unwrap_or(wanted);
            self.shelf.set_target(from);
            placement::apply(self.face, self.shelf.hwnd, &computed, edge, offset);
            self.start_grow(from, wanted);
        } else if running && previous == Some(wanted) {
            placement::apply(self.face, self.shelf.hwnd, &computed, edge, offset);
        } else {
            self.grow = None;
            self.shelf.clear_target();
            placement::apply(self.face, self.shelf.hwnd, &computed, edge, offset);
            self.shelf.nudge();
        }
    }

    fn start_grow(&mut self, from: RECT, to: RECT) {
        let stop = Arc::new(AtomicBool::new(false));
        let shown = Arc::new(Mutex::new(from));
        let remote = self.shelf.remote();
        let flag = stop.clone();
        let current = shown.clone();
        std::thread::spawn(move || {
            let started = std::time::Instant::now();
            loop {
                std::thread::sleep(std::time::Duration::from_millis(GROW_STEP_MS));
                if flag.load(Ordering::Relaxed) {
                    return;
                }
                let t = started.elapsed().as_millis() as f64 / GROW_MS as f64;
                let rect = lerp_rect(from, to, ease_out(t));
                *current.lock().unwrap() = rect;
                remote.set_target(rect);
                if t >= 1.0 {
                    break;
                }
            }
            if !flag.load(Ordering::Relaxed) {
                remote.clear_target();
            }
        });
        self.grow = Some(GrowAnimation { stop, shown });
    }

    pub fn set_extent(&mut self, before_css: f64, after_css: f64, rise_css: f64, scale: f64) {
        let before = (before_css * scale).round() as i32;
        let after = (after_css * scale).round() as i32;
        let rise = (rise_css * scale).round() as i32;
        if (before, after, rise) == self.extent {
            return;
        }
        self.extent = (before, after, rise);
        self.grow = None;
        let geometry = *self.geometry.lock().unwrap();
        let offset = self.offset.load(Ordering::Relaxed);
        if before <= 0 && after <= 0 && rise <= 0 {
            self.shelf.clear_target();
            placement::apply(self.face, self.shelf.hwnd, &geometry, self.edge, offset);
            self.shelf.nudge();
        } else {
            self.shelf.set_target(placement::grown_glass_rect(&geometry, self.edge, before, after, rise, offset));
        }
    }

    pub fn set_label(&mut self, label: Option<LabelBox>, scale: f64) {
        let Some(label) = label else {
            self.hide_label();
            return;
        };
        if !self.visible {
            return;
        }
        let geometry = *self.geometry.lock().unwrap();
        let offset = self.offset.load(Ordering::Relaxed);
        let offset = if matches!(self.edge, Edge::Left | Edge::Right) { (offset, 0) } else { (0, offset) };
        let pad = (LABEL_GLASS_PAD * scale).round() as i32;
        self.label.set_shape(Shape { radius: (LABEL_RADIUS * scale) as f32, pad, tint_strength: 0.7, veil: false });
        self.label.set_target(label_screen_rect(geometry.face, offset, label, scale, pad));
        unsafe {
            let _ = SetWindowPos(
                self.label.handle(),
                Some(HWND(self.face as *mut std::ffi::c_void)),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        if !self.label_visible {
            self.label_visible = true;
            self.label.set_opacity(255);
            self.label.begin_reveal();
        }
        self.label.nudge();
    }

    pub fn hide_label(&mut self) {
        if !self.label_visible {
            return;
        }
        self.label_visible = false;
        self.label.set_opacity(0);
        unsafe {
            let _ = ShowWindow(self.label.handle(), SW_HIDE);
        }
    }

    pub fn hide(&mut self) {
        self.hide_label();
        self.visible = false;
        self.autohide = None;
        self.appbar.release();
        unsafe {
            let _ = ShowWindow(HWND(self.face as *mut std::ffi::c_void), SW_HIDE);
            let _ = ShowWindow(self.shelf.handle(), SW_HIDE);
        }
    }

    pub fn release(&mut self) {
        self.appbar.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grow_easing_starts_slow_to_stop_and_ends_exactly() {
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert!(ease_out(0.5) > 0.8);
        assert_eq!(ease_out(2.0), 1.0);
    }

    #[test]
    fn rect_lerp_hits_both_ends_and_the_midpoint() {
        let a = RECT { left: 100, top: 10, right: 300, bottom: 90 };
        let b = RECT { left: 80, top: 10, right: 340, bottom: 90 };
        assert_eq!(lerp_rect(a, b, 0.0), a);
        assert_eq!(lerp_rect(a, b, 1.0), b);
        assert_eq!(lerp_rect(a, b, 0.5), RECT { left: 90, top: 10, right: 320, bottom: 90 });
    }

    #[test]
    fn only_length_changes_are_animated() {
        let a = RECT { left: 100, top: 10, right: 300, bottom: 90 };
        let longer = RECT { left: 80, top: 10, right: 320, bottom: 90 };
        let thicker = RECT { left: 100, top: 0, right: 300, bottom: 90 };
        assert!(grows_along_the_edge(a, longer, Edge::Bottom));
        assert!(!grows_along_the_edge(a, a, Edge::Bottom));
        assert!(!grows_along_the_edge(a, thicker, Edge::Bottom));
        assert!(!grows_along_the_edge(a, longer, Edge::Left));
    }
    use windows::Win32::Foundation::RECT;

    #[test]
    fn label_rect_is_face_relative_scaled_and_padded() {
        let face = RECT { left: 100, top: 900, right: 600, bottom: 1000 };
        let label = LabelBox { left: 50.0, top: 10.0, width: 80.0, height: 24.0 };
        let rect = label_screen_rect(face, (0, 0), label, 1.5, 21);
        assert_eq!((rect.left, rect.top), (100 + 75 - 21, 900 + 15 - 21));
        assert_eq!((rect.right, rect.bottom), (100 + 75 + 120 + 21, 900 + 15 + 36 + 21));
    }

    #[test]
    fn label_rect_follows_autohide_offset() {
        let face = RECT { left: 0, top: 900, right: 500, bottom: 1000 };
        let label = LabelBox { left: 10.0, top: 10.0, width: 40.0, height: 20.0 };
        let shown = label_screen_rect(face, (0, 0), label, 1.0, 0);
        let hidden = label_screen_rect(face, (0, 30), label, 1.0, 0);
        assert_eq!(hidden.top - shown.top, 30);
    }

    #[test]
    fn max_length_leaves_room_for_margins_and_magnification() {
        assert_eq!(max_length_css(1920, 1.0, 37), 1920.0 - 2.0 * (12.0 + 37.0));
    }

    #[test]
    fn max_length_follows_dpi_scale() {
        let css = max_length_css(2880, 1.5, 37);
        assert_eq!(css, 2880.0 / 1.5 - 98.0);
    }

    #[test]
    fn narrow_monitor_never_drops_below_a_usable_minimum() {
        assert_eq!(max_length_css(100, 1.0, 40), 120.0);
    }

    #[test]
    fn work_length_uses_the_axis_of_the_edge() {
        let work = RECT { left: 48, top: 0, right: 1920, bottom: 1080 };
        assert_eq!(work_length(work, Edge::Bottom), 1872);
        assert_eq!(work_length(work, Edge::Left), 1080);
        assert_eq!(work_length(work, Edge::Right), 1080);
    }
}
