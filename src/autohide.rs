use crate::appbar::Edge;
use crate::glass::GlassRemote;
use crate::placement::{Geometry, apply};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{COLORREF, HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, LWA_ALPHA, SetLayeredWindowAttributes};

const POLL: Duration = Duration::from_millis(16);
const HIDE_DELAY: Duration = Duration::from_millis(500);
const ANIMATION_MS: f32 = 360.0;

pub struct AutoHide {
    stop: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
    face: isize,
}

pub struct Target {
    pub face: isize,
    pub shelf: isize,
    pub geometry: Arc<Mutex<Geometry>>,
    pub offset: Arc<AtomicI32>,
    pub edge: Edge,
    pub hold: Arc<AtomicBool>,
    pub glass: GlassRemote,
    pub full_opacity: u8,
    pub reveal_delay_ms: u32,
}

impl AutoHide {
    pub fn start(target: Target) -> AutoHide {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let face_handle = target.face;
        let worker = std::thread::spawn(move || {
            let Target { face, shelf, geometry, offset, edge, hold, glass, full_opacity, reveal_delay_ms } = target;
            let mut inside_since: Option<Instant> = None;
            let mut last_alpha = 255u8;
            let mut last_inside = Instant::now();
            let mut shown = true;
            let mut from = offset.load(Ordering::Relaxed);
            let mut to = from;
            let mut started = Instant::now();
            while !flag.load(Ordering::Relaxed) {
                std::thread::sleep(POLL);
                let geo = *geometry.lock().unwrap();
                let cursor = cursor_position();
                let inside = hold.load(Ordering::Relaxed) || cursor_in_zone(cursor, &geo, shown, edge);
                if inside {
                    last_inside = Instant::now();
                    inside_since.get_or_insert_with(Instant::now);
                } else {
                    inside_since = None;
                }
                let revealed =
                    inside_since.is_some_and(|since| since.elapsed() >= Duration::from_millis(reveal_delay_ms as u64));
                let want_shown = (inside && (shown || revealed)) || last_inside.elapsed() < HIDE_DELAY && shown;
                let hidden_offset = geo.hidden_offset_for(edge);
                let target = if want_shown { 0 } else { hidden_offset };
                if target != to {
                    from = offset.load(Ordering::Relaxed);
                    to = target;
                    started = Instant::now();
                    shown = want_shown;
                }
                let current = offset.load(Ordering::Relaxed);
                if current != to {
                    let t = (started.elapsed().as_millis() as f32 / ANIMATION_MS).min(1.0);
                    let eased = if t >= 1.0 { 1.0 } else { 1.0 - 2f32.powf(-10.0 * t) };
                    let next = from + ((to - from) as f32 * eased).round() as i32;
                    offset.store(next, Ordering::Relaxed);
                    apply(face, shelf, &geo, edge, next);
                    last_alpha = fade(face, &glass, full_opacity, next, hidden_offset, last_alpha);
                } else if !want_shown && current != hidden_offset {
                    offset.store(hidden_offset, Ordering::Relaxed);
                    apply(face, shelf, &geo, edge, hidden_offset);
                    last_alpha = fade(face, &glass, full_opacity, hidden_offset, hidden_offset, last_alpha);
                }
            }
        });
        AutoHide { stop, worker: Some(worker), face: face_handle }
    }
}

impl Drop for AutoHide {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        unsafe {
            let _ = SetLayeredWindowAttributes(HWND(self.face as *mut std::ffi::c_void), COLORREF(0), 255, LWA_ALPHA);
        }
    }
}

pub fn fade_alpha(offset: i32, hidden_offset: i32) -> u8 {
    if hidden_offset == 0 {
        return 255;
    }
    let progress = (offset as f32 / hidden_offset as f32).clamp(0.0, 1.0);
    let visible = 1.0 - (progress / 0.85).min(1.0);
    (visible * 255.0).round() as u8
}

fn fade(face: isize, glass: &GlassRemote, full_opacity: u8, offset: i32, hidden_offset: i32, last: u8) -> u8 {
    let alpha = fade_alpha(offset, hidden_offset);
    if alpha != last {
        unsafe {
            let _ = SetLayeredWindowAttributes(HWND(face as *mut std::ffi::c_void), COLORREF(0), alpha, LWA_ALPHA);
        }
        glass.set_opacity(((alpha as u32 * full_opacity as u32) / 255) as u8);
    }
    alpha
}

fn cursor_position() -> POINT {
    let mut point = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut point);
    }
    point
}

fn cursor_in_zone(cursor: POINT, geometry: &Geometry, shown: bool, edge: Edge) -> bool {
    match edge {
        Edge::Bottom => {
            if shown {
                let face = geometry.face;
                return cursor.x >= face.left && cursor.x < face.right && cursor.y >= geometry.shelf.top - 40;
            }
            cursor.y >= geometry.monitor.bottom - 2
                && cursor.x >= geometry.shelf.left
                && cursor.x < geometry.shelf.right
        }
        Edge::Left => {
            if shown {
                let face = geometry.face;
                return cursor.y >= face.top && cursor.y < face.bottom && cursor.x <= geometry.shelf.right + 40;
            }
            cursor.x <= geometry.monitor.left + 1 && cursor.y >= geometry.shelf.top && cursor.y < geometry.shelf.bottom
        }
        Edge::Right => {
            if shown {
                let face = geometry.face;
                return cursor.y >= face.top && cursor.y < face.bottom && cursor.x >= geometry.shelf.left - 40;
            }
            cursor.x >= geometry.monitor.right - 2 && cursor.y >= geometry.shelf.top && cursor.y < geometry.shelf.bottom
        }
        Edge::Top => {
            if shown {
                return cursor.x >= geometry.monitor.left
                    && cursor.x < geometry.monitor.right
                    && cursor.y <= geometry.face.bottom + 8;
            }
            cursor.y <= geometry.monitor.top + 1
                && cursor.x >= geometry.monitor.left
                && cursor.x < geometry.monitor.right
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropping_waits_for_the_worker_so_it_cannot_move_the_window_afterwards() {
        let offset = Arc::new(AtomicI32::new(0));
        let hide = AutoHide::start(Target {
            face: 0,
            shelf: 0,
            geometry: Arc::new(Mutex::new(Geometry::default())),
            offset: offset.clone(),
            edge: Edge::Top,
            hold: Arc::new(AtomicBool::new(false)),
            glass: GlassRemote::detached(),
            full_opacity: 255,
            reveal_delay_ms: 0,
        });
        std::thread::sleep(Duration::from_millis(40));
        drop(hide);
        offset.store(77, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(80));
        assert_eq!(offset.load(Ordering::Relaxed), 77);
    }

    #[test]
    fn fade_is_opaque_when_shown_and_gone_before_fully_hidden() {
        assert_eq!(fade_alpha(0, 100), 255);
        assert_eq!(fade_alpha(100, 100), 0);
        assert_eq!(fade_alpha(85, 100), 0);
        assert!(fade_alpha(40, 100) > 0 && fade_alpha(40, 100) < 255);
    }

    #[test]
    fn fade_handles_a_zero_hidden_offset() {
        assert_eq!(fade_alpha(0, 0), 255);
    }

    #[test]
    fn fade_decreases_monotonically_with_the_offset() {
        let mut previous = 255u8;
        for offset in 0..=100 {
            let alpha = fade_alpha(offset, 100);
            assert!(alpha <= previous);
            previous = alpha;
        }
    }
}
