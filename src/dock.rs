use crate::appbar::{Appbar, Edge};
use crate::autohide::{AutoHide, Target};
use crate::config::{DockSettings, GlassSettings};
use crate::glass::{GlassWindow, Shape};
use crate::placement::{self, DockLayout, Geometry};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};

pub const DOCK_GLASS_PAD: f64 = 28.0;
pub const DOCK_RADIUS_RATIO: f64 = 0.36;
pub const DOCK_END_MARGIN: f64 = 12.0;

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

pub struct Dock {
    pub shelf: GlassWindow,
    face: isize,
    appbar: Appbar,
    autohide: Option<AutoHide>,
    pub geometry: Arc<Mutex<Geometry>>,
    offset: Arc<AtomicI32>,
    pub hold: Arc<AtomicBool>,
    pub visible: bool,
    edge: Edge,
    extent: (i32, i32),
}

impl Dock {
    pub fn new(shelf: GlassWindow, face: isize) -> Dock {
        let appbar = Appbar::new(shelf.handle(), Edge::Bottom);
        Dock {
            shelf,
            face,
            appbar,
            autohide: None,
            geometry: Arc::new(Mutex::new(Geometry::default())),
            offset: Arc::new(AtomicI32::new(0)),
            hold: Arc::new(AtomicBool::new(false)),
            visible: true,
            edge: Edge::Bottom,
            extent: (0, 0),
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

        let layout = DockLayout {
            edge,
            edge_position,
            length,
            thickness,
            headroom: px(settings.headroom() as f64),
            side: px(settings.side_margin() as f64),
            pad: px(DOCK_GLASS_PAD),
        };
        let computed = placement::compute_dock(&monitor, &layout);
        *self.geometry.lock().unwrap() = computed;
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
        }
        self.extent = (0, 0);
        self.shelf.clear_target();
        placement::apply(self.face, self.shelf.hwnd, &computed, edge, self.offset.load(Ordering::Relaxed));
        self.shelf.nudge();
    }

    pub fn set_extent(&mut self, before_css: f64, after_css: f64, scale: f64) {
        let before = (before_css * scale).round() as i32;
        let after = (after_css * scale).round() as i32;
        if before == self.extent.0 && after == self.extent.1 {
            return;
        }
        self.extent = (before, after);
        let geometry = *self.geometry.lock().unwrap();
        let offset = self.offset.load(Ordering::Relaxed);
        if before <= 0 && after <= 0 {
            self.shelf.clear_target();
            placement::apply(self.face, self.shelf.hwnd, &geometry, self.edge, offset);
            self.shelf.nudge();
        } else {
            self.shelf.set_target(placement::grown_glass_rect(&geometry, self.edge, before, after, offset));
        }
    }

    pub fn hide(&mut self) {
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
    use windows::Win32::Foundation::RECT;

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
