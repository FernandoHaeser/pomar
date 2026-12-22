use crate::appbar::Edge;
use crate::placement::{Geometry, apply};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

const POLL: Duration = Duration::from_millis(16);
const HIDE_DELAY: Duration = Duration::from_millis(500);
const ANIMATION_MS: f32 = 360.0;

pub struct AutoHide {
    stop: Arc<AtomicBool>,
}

pub struct Target {
    pub face: isize,
    pub shelf: isize,
    pub geometry: Arc<Mutex<Geometry>>,
    pub offset: Arc<AtomicI32>,
    pub edge: Edge,
    pub hold: Arc<AtomicBool>,
}

impl AutoHide {
    pub fn start(target: Target) -> AutoHide {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::spawn(move || {
            let Target { face, shelf, geometry, offset, edge, hold } = target;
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
                }
                let want_shown = inside || last_inside.elapsed() < HIDE_DELAY;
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
                } else if !want_shown && current != hidden_offset {
                    offset.store(hidden_offset, Ordering::Relaxed);
                    apply(face, shelf, &geo, edge, hidden_offset);
                }
            }
        });
        AutoHide { stop }
    }
}

impl Drop for AutoHide {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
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
            cursor.x <= geometry.monitor.left + 1
                && cursor.y >= geometry.shelf.top
                && cursor.y < geometry.shelf.bottom
        }
        Edge::Right => {
            if shown {
                let face = geometry.face;
                return cursor.y >= face.top && cursor.y < face.bottom && cursor.x >= geometry.shelf.left - 40;
            }
            cursor.x >= geometry.monitor.right - 2
                && cursor.y >= geometry.shelf.top
                && cursor.y < geometry.shelf.bottom
        }
        Edge::Top => {
            if shown {
                return cursor.x >= geometry.monitor.left
                    && cursor.x < geometry.monitor.right
                    && cursor.y <= geometry.face.bottom + 8;
            }
            cursor.y <= geometry.monitor.top + 1 && cursor.x >= geometry.monitor.left && cursor.x < geometry.monitor.right
        }
    }
}
