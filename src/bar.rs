use crate::appbar::{Appbar, Edge};
use crate::autohide::{AutoHide, Target};
use crate::config::{BarSettings, GlassSettings};
use crate::glass::{GlassWindow, Shape};
use crate::placement::{self, Geometry};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};

pub const BAR_PAD: f64 = 8.0;

pub struct Bar {
    pub glass: GlassWindow,
    appbar: Appbar,
    pub geometry: Arc<Mutex<Geometry>>,
    offset: Arc<AtomicI32>,
    autohide: Option<AutoHide>,
    pub hold: Arc<AtomicBool>,
    face: isize,
}

impl Bar {
    pub fn new(glass: GlassWindow, face: isize) -> Bar {
        let appbar = Appbar::new(glass.handle(), Edge::Top);
        Bar {
            glass,
            appbar,
            geometry: Arc::new(Mutex::new(Geometry::default())),
            offset: Arc::new(AtomicI32::new(0)),
            autohide: None,
            hold: Arc::new(AtomicBool::new(false)),
            face,
        }
    }

    pub fn relayout(&mut self, settings: &BarSettings, glass: &GlassSettings, scale: f64) {
        let px = |v: f64| (v * scale).round() as i32;
        let monitor = placement::primary_monitor();
        let height = px(settings.height as f64);
        if !settings.auto_hide {
            self.autohide = None;
            self.offset.store(0, Ordering::Relaxed);
        }
        let reserve = settings.reserve_work_area && !settings.auto_hide;
        let top = if reserve {
            self.appbar.reserve(monitor.full, height).top
        } else {
            self.appbar.release();
            monitor.full.top
        };
        let geometry = placement::compute_top(&monitor, top, height, px(BAR_PAD));
        *self.geometry.lock().unwrap() = geometry;
        self.glass.set_settings(glass.clone());
        self.glass.set_shape(Shape { radius: 0.0, pad: px(BAR_PAD), tint_strength: 1.0, veil: true });
        if settings.auto_hide {
            if self.autohide.is_none() {
                self.autohide = Some(AutoHide::start(Target {
                    face: self.face,
                    shelf: self.glass.hwnd,
                    geometry: self.geometry.clone(),
                    offset: self.offset.clone(),
                    edge: Edge::Top,
                    hold: self.hold.clone(),
                    glass: self.glass.remote(),
                    full_opacity: (settings.opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
                    reveal_delay_ms: settings.auto_hide_delay_ms,
                }));
            }
        } else {
            self.autohide = None;
            self.offset.store(0, Ordering::Relaxed);
        }
        self.glass.set_opacity((settings.opacity.clamp(0.0, 1.0) * 255.0).round() as u8);
        placement::apply(self.face, self.glass.hwnd, &geometry, Edge::Top, self.offset.load(Ordering::Relaxed));
        self.glass.nudge();
    }

    pub fn release(&mut self) {
        self.appbar.release();
    }

    pub fn hide(&mut self) {
        self.autohide = None;
        self.appbar.release();
        unsafe {
            let _ = ShowWindow(HWND(self.face as *mut std::ffi::c_void), SW_HIDE);
            let _ = ShowWindow(self.glass.handle(), SW_HIDE);
        }
    }
}
