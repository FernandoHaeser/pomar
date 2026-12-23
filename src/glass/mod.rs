pub mod contrast;

const BACKDROP_REUSE: Duration = Duration::from_millis(450);
const CAPTURE_MARGIN: i32 = 48;
const ACTIVE_INTERVAL_MS: u64 = 330;
const CALM_INTERVAL_MS: u64 = 4000;
const CALM_AFTER_STABLE_CAPTURES: u32 = 3;

struct CachedBackdrop {
    rect: RECT,
    image: Rgb,
    at: Instant,
}
pub mod render;

use crate::config::GlassSettings;
use render::{Quality, Rgb, Style};
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, BitBlt, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HBITMAP, HDC, HGDIOBJ, ReleaseDC, SRCCOPY,
    SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, GetWindowRect, IsWindowVisible, RegisterClassW,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowDisplayAffinity, SetWindowPos, ULW_ALPHA, UpdateLayeredWindow,
    WINDOW_DISPLAY_AFFINITY, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::w;

#[derive(Default)]
pub struct DebugOptions {
    pub capturable: bool,
    pub backdrop: Option<Arc<Backdrop>>,
    pub dump_dir: Option<PathBuf>,
    pub stats: bool,
}

pub struct Backdrop {
    pub image: Rgb,
    pub origin: (i32, i32),
    pub size: (i32, i32),
}

static DEBUG: OnceLock<DebugOptions> = OnceLock::new();

pub fn init_debug(options: DebugOptions) {
    let _ = DEBUG.set(options);
}

pub fn debug() -> &'static DebugOptions {
    DEBUG.get_or_init(DebugOptions::default)
}

pub fn load_backdrop(path: &str, origin: (i32, i32), size: (i32, i32)) -> Option<Backdrop> {
    let file = std::fs::File::open(path).ok()?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buffer).ok()?;
    let channels = info.color_type.samples();
    let mut image = Rgb::new(info.width as usize, info.height as usize);
    for i in 0..(info.width * info.height) as usize {
        let (r, g, b) = if channels >= 3 {
            (buffer[i * channels], buffer[i * channels + 1], buffer[i * channels + 2])
        } else {
            (buffer[i * channels], buffer[i * channels], buffer[i * channels])
        };
        image.data[i * 3] = r as f32 / 255.0;
        image.data[i * 3 + 1] = g as f32 / 255.0;
        image.data[i * 3 + 2] = b as f32 / 255.0;
    }
    Some(Backdrop { image, origin, size })
}

impl Backdrop {
    fn crop(&self, rect: RECT) -> Rgb {
        let width = (rect.right - rect.left).max(1) as usize;
        let height = (rect.bottom - rect.top).max(1) as usize;
        let mut out = Rgb::new(width, height);
        let sx = self.image.width as f32 / self.size.0 as f32;
        let sy = self.image.height as f32 / self.size.1 as f32;
        for y in 0..height {
            for x in 0..width {
                let gx = (rect.left + x as i32 - self.origin.0) as f32 * sx;
                let gy = (rect.top + y as i32 - self.origin.1) as f32 * sy;
                let c = self.image.sample(gx, gy);
                let i = (y * width + x) * 3;
                out.data[i..i + 3].copy_from_slice(&c);
            }
        }
        out
    }
}

struct Control {
    settings: Mutex<GlassSettings>,
    shape: Mutex<Shape>,
    generation: AtomicU32,
    stop: AtomicBool,
    boost_until_ms: AtomicU32,
    opacity: AtomicU32,
    target: Mutex<Option<RECT>>,
    follow: AtomicIsize,
    reveal: AtomicBool,
    waker: Mutex<Option<std::thread::Thread>>,
}

impl Control {
    fn wake(&self) {
        if let Some(thread) = self.waker.lock().unwrap().as_ref() {
            thread.unpark();
        }
    }
}

#[derive(Clone)]
pub struct GlassRemote {
    control: Arc<Control>,
}

#[cfg(test)]
impl GlassRemote {
    pub fn detached() -> GlassRemote {
        GlassRemote {
            control: Arc::new(Control {
                settings: Mutex::new(GlassSettings::default()),
                shape: Mutex::new(Shape { radius: 0.0, pad: 0, tint_strength: 1.0, veil: false }),
                generation: AtomicU32::new(1),
                stop: AtomicBool::new(false),
                boost_until_ms: AtomicU32::new(0),
                opacity: AtomicU32::new(255),
                target: Mutex::new(None),
                follow: AtomicIsize::new(0),
                reveal: AtomicBool::new(false),
                waker: Mutex::new(None),
            }),
        }
    }
}

impl GlassRemote {
    pub fn set_opacity(&self, opacity: u8) {
        self.control.opacity.store(opacity as u32, Ordering::Relaxed);
        self.control.boost_until_ms.store(now_ms() + 200, Ordering::Relaxed);
        self.control.wake();
    }

    pub fn set_target(&self, rect: RECT) {
        *self.control.target.lock().unwrap() = Some(rect);
        self.control.generation.fetch_add(1, Ordering::Relaxed);
        self.control.boost_until_ms.store(now_ms() + 500, Ordering::Relaxed);
        self.control.wake();
    }

    pub fn clear_target(&self) {
        *self.control.target.lock().unwrap() = None;
        self.control.generation.fetch_add(1, Ordering::Relaxed);
        self.control.boost_until_ms.store(now_ms() + 300, Ordering::Relaxed);
        self.control.wake();
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub radius: f32,
    pub pad: i32,
    pub tint_strength: f32,
    pub veil: bool,
}

pub struct GlassWindow {
    pub hwnd: isize,
    control: Arc<Control>,
}

unsafe extern "system" fn glass_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

impl GlassWindow {
    pub fn create(
        name: &'static str,
        settings: GlassSettings,
        shape: Shape,
        on_mode: impl Fn(bool) + Send + 'static,
    ) -> Result<GlassWindow, String> {
        let hwnd = unsafe {
            let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            let class_name = w!("PomarGlass");
            let class = WNDCLASSW {
                lpfnWndProc: Some(glass_proc),
                hInstance: instance.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            RegisterClassW(&class);
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                class_name,
                w!("Pomar Glass"),
                WS_POPUP,
                0,
                0,
                16,
                16,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .map_err(|e| e.to_string())?
        };
        register_excluded(hwnd);
        let control = Arc::new(Control {
            settings: Mutex::new(settings),
            shape: Mutex::new(shape),
            follow: AtomicIsize::new(0),
            generation: AtomicU32::new(1),
            stop: AtomicBool::new(false),
            boost_until_ms: AtomicU32::new(0),
            opacity: AtomicU32::new(255),
            target: Mutex::new(None),
            reveal: AtomicBool::new(false),
            waker: Mutex::new(None),
        });
        let handle = hwnd.0 as isize;
        let thread_control = control.clone();
        let worker = std::thread::spawn(move || run(name, handle, thread_control, Box::new(on_mode)));
        *control.waker.lock().unwrap() = Some(worker.thread().clone());
        Ok(GlassWindow { hwnd: handle, control })
    }

    pub fn handle(&self) -> HWND {
        HWND(self.hwnd as *mut c_void)
    }

    pub fn set_settings(&self, settings: GlassSettings) {
        let mut guard = self.control.settings.lock().unwrap();
        if *guard != settings {
            *guard = settings;
            self.control.generation.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn set_shape(&self, shape: Shape) {
        let mut guard = self.control.shape.lock().unwrap();
        if *guard != shape {
            *guard = shape;
            self.control.generation.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn set_opacity(&self, opacity: u8) {
        self.control.opacity.store(opacity as u32, Ordering::Relaxed);
        self.control.boost_until_ms.store(now_ms() + 300, Ordering::Relaxed);
        self.control.boost_until_ms.store(now_ms() + 400, Ordering::Relaxed);
        self.control.wake();
    }

    pub fn set_target(&self, rect: RECT) {
        *self.control.target.lock().unwrap() = Some(rect);
        self.control.generation.fetch_add(1, Ordering::Relaxed);
        self.control.boost_until_ms.store(now_ms() + 500, Ordering::Relaxed);
        self.control.wake();
    }

    pub fn remote(&self) -> GlassRemote {
        GlassRemote { control: self.control.clone() }
    }

    pub fn follow_window(&self, hwnd: HWND) {
        self.control.follow.store(hwnd.0 as isize, Ordering::Relaxed);
        self.control.wake();
    }

    pub fn clear_target(&self) {
        *self.control.target.lock().unwrap() = None;
        self.control.generation.fetch_add(1, Ordering::Relaxed);
    }

    pub fn begin_reveal(&self) {
        self.control.reveal.store(true, Ordering::Relaxed);
        self.control.wake();
    }

    pub fn nudge(&self) {
        self.control.generation.fetch_add(1, Ordering::Relaxed);
        self.control.boost_until_ms.store(now_ms() + 500, Ordering::Relaxed);
        self.control.wake();
    }
}

impl Drop for GlassWindow {
    fn drop(&mut self) {
        self.control.stop.store(true, Ordering::Relaxed);
        self.control.wake();
        unsafe {
            unregister_excluded(self.handle());
            let _ = DestroyWindow(self.handle());
        }
    }
}

fn now_ms() -> u32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u32
}

struct Surface {
    screen: HDC,
    memory: HDC,
    bitmap: HBITMAP,
    bits: *mut c_void,
    width: i32,
    height: i32,
}

impl Surface {
    fn new(width: i32, height: i32) -> Option<Surface> {
        unsafe {
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            if bits.is_null() {
                return None;
            }
            SelectObject(memory, HGDIOBJ(bitmap.0));
            Some(Surface { screen, memory, bitmap, bits, width, height })
        }
    }

    fn pixels(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.bits as *mut u8, (self.width * self.height * 4) as usize) }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            let _ = DeleteDC(self.memory);
            ReleaseDC(None, self.screen);
        }
    }
}

static EXCLUDED: Mutex<Vec<isize>> = Mutex::new(Vec::new());

pub fn register_excluded(hwnd: HWND) {
    if let Ok(mut list) = EXCLUDED.lock() {
        list.push(hwnd.0 as isize);
    }
}

pub fn unregister_excluded(hwnd: HWND) {
    if let Ok(mut list) = EXCLUDED.lock() {
        list.retain(|h| *h != hwnd.0 as isize);
    }
}

fn set_affinity_all(list: &[isize], affinity: u32) {
    for handle in list {
        unsafe {
            let _ = SetWindowDisplayAffinity(HWND(*handle as *mut c_void), WINDOW_DISPLAY_AFFINITY(affinity));
        }
    }
}

fn capture(surface: &mut Surface, rect: RECT) -> bool {
    let Ok(list) = EXCLUDED.lock() else { return false };
    set_affinity_all(&list, 0x11);
    let ok = unsafe {
        BitBlt(surface.memory, 0, 0, surface.width, surface.height, Some(surface.screen), rect.left, rect.top, SRCCOPY)
            .is_ok()
    };
    set_affinity_all(&list, 0);
    ok
}

fn window_rect(hwnd: HWND) -> Option<RECT> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect).ok()? };
    Some(rect)
}

fn quality_of(settings: &GlassSettings) -> Quality {
    match settings.quality.as_str() {
        "balanced" => Quality::Balanced,
        "simple" => Quality::Simple,
        "flat" => Quality::Flat,
        _ => Quality::High,
    }
}

fn degrade(q: Quality) -> Quality {
    match q {
        Quality::High => Quality::Balanced,
        Quality::Balanced => Quality::Simple,
        other => other,
    }
}

const THEME_POLL: Duration = Duration::from_millis(400);

fn resolve_dark(mode: &str, windows_dark: bool) -> bool {
    match mode {
        "dark" => true,
        "light" => false,
        _ => windows_dark,
    }
}

fn desired_rect(control: &Control, hwnd: HWND) -> Option<RECT> {
    let target = *control.target.lock().unwrap();
    let followed = match control.follow.load(Ordering::Relaxed) {
        0 => None,
        handle => window_rect(HWND(handle as *mut c_void)).map(|rect| {
            let pad = control.shape.lock().unwrap().pad;
            RECT { left: rect.left - pad, top: rect.top - pad, right: rect.right + pad, bottom: rect.bottom + pad }
        }),
    };
    target.or(followed).or_else(|| window_rect(hwnd))
}

fn run(name: &'static str, handle: isize, control: Arc<Control>, on_mode: Box<dyn Fn(bool) + Send>) {
    let hwnd = HWND(handle as *mut c_void);
    let mut capture_surface: Option<Surface> = None;
    let mut layer_surface: Option<Surface> = None;
    let mut last_hash = 0u64;
    let mut stable_captures = 0u32;
    let mut last_rect = RECT::default();
    let mut last_generation = 0u32;
    let mut dark;
    let mut announced: Option<bool> = None;
    let mut windows_dark = crate::system::theme::is_dark();
    let mut windows_theme_checked = Instant::now();
    let mut adaptive: Option<(bool, f32)> = None;
    let mut adaptive_settled = true;
    let mut auto_quality: Option<Quality> = None;
    let mut ema_ms = 0.0f32;
    let mut ema_samples = 0u32;
    let mut frames = 0u32;
    let mut stats_started = Instant::now();
    let mut stats_busy = Duration::ZERO;
    let mut dump_counter = 0u32;
    let mut cache: Option<CachedBackdrop> = None;
    let mut shown_opacity = 255.0f32;
    let mut last_opacity_sent = -1i32;
    let mut last_tick = Instant::now();

    while !control.stop.load(Ordering::Relaxed) {
        let boosted = now_ms() < control.boost_until_ms.load(Ordering::Relaxed);
        let interval = if boosted {
            16
        } else if stable_captures >= CALM_AFTER_STABLE_CAPTURES && adaptive_settled {
            CALM_INTERVAL_MS
        } else {
            ACTIVE_INTERVAL_MS
        };
        let waiting_since = Instant::now();
        let generation_at_wait = control.generation.load(Ordering::Relaxed);
        loop {
            let remaining = Duration::from_millis(interval).saturating_sub(waiting_since.elapsed());
            if remaining.is_zero() {
                break;
            }
            std::thread::park_timeout(remaining.min(THEME_POLL));
            if control.stop.load(Ordering::Relaxed)
                || control.generation.load(Ordering::Relaxed) != generation_at_wait
                || now_ms() < control.boost_until_ms.load(Ordering::Relaxed)
                || control.reveal.load(Ordering::Relaxed)
                || crate::system::theme::is_dark() != windows_dark
            {
                break;
            }
        }
        let tick_elapsed = last_tick.elapsed();
        last_tick = Instant::now();
        let revealing = control.reveal.load(Ordering::Relaxed);
        if !revealing && !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            continue;
        }
        let Some(rect) = desired_rect(&control, hwnd) else { continue };
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width < 8 || height < 8 || width > 8192 || height > 4096 {
            continue;
        }
        let settings = control.settings.lock().unwrap().clone();
        let shape = *control.shape.lock().unwrap();
        let generation = control.generation.load(Ordering::Relaxed);
        let rect_changed = (rect.left, rect.top, rect.right, rect.bottom)
            != (last_rect.left, last_rect.top, last_rect.right, last_rect.bottom);
        if rect_changed {
            control.boost_until_ms.store(now_ms() + 250, Ordering::Relaxed);
        }
        if generation != last_generation {
            auto_quality = None;
        }
        let target_opacity = control.opacity.load(Ordering::Relaxed) as f32;
        let fading = (shown_opacity - target_opacity).abs() > 0.5;
        if fading {
            let step = 255.0 * tick_elapsed.as_secs_f32().clamp(0.004, 0.05) / 0.12;
            shown_opacity = if shown_opacity < target_opacity {
                (shown_opacity + step).min(target_opacity)
            } else {
                (shown_opacity - step).max(target_opacity)
            };
        }
        let started = Instant::now();
        let mut quality = quality_of(&settings);
        if settings.quality == "auto" {
            quality = auto_quality.unwrap_or(Quality::High);
        }

        let backdrop_image: Rgb;
        let mut capture_ms = 0.0f32;
        let mut hash = 0u64;
        if quality == Quality::Flat {
            backdrop_image = Rgb::filled(width as usize, height as usize, [0.5, 0.5, 0.5]);
        } else if let Some(source) = debug().backdrop.as_ref() {
            backdrop_image = source.crop(rect);
        } else {
            let reusable = cache.as_ref().filter(|c| {
                (debug().capturable || (boosted && c.at.elapsed() < BACKDROP_REUSE))
                    && c.rect.left <= rect.left
                    && c.rect.top <= rect.top
                    && c.rect.right >= rect.right
                    && c.rect.bottom >= rect.bottom
            });
            if let Some(cached) = reusable {
                backdrop_image = cached.image.subimage(
                    (rect.left - cached.rect.left) as usize,
                    (rect.top - cached.rect.top) as usize,
                    width as usize,
                    height as usize,
                );
            } else {
                let wide = RECT {
                    left: rect.left - CAPTURE_MARGIN,
                    top: rect.top - CAPTURE_MARGIN,
                    right: rect.right + CAPTURE_MARGIN,
                    bottom: rect.bottom + CAPTURE_MARGIN,
                };
                let (wide_width, wide_height) = (wide.right - wide.left, wide.bottom - wide.top);
                if capture_surface.as_ref().map(|s| (s.width, s.height)) != Some((wide_width, wide_height)) {
                    capture_surface = Surface::new(wide_width, wide_height);
                }
                let Some(surface) = capture_surface.as_mut() else { continue };
                let capture_started = Instant::now();
                if !capture(surface, wide) {
                    continue;
                }
                capture_ms = capture_started.elapsed().as_secs_f32() * 1000.0;
                hash = render::hash_sampled(surface.pixels());
                if let Some(dir) = debug().dump_dir.as_ref() {
                    dump_counter += 1;
                    if dump_counter % 6 == 1 {
                        let mut opaque = surface.pixels().to_vec();
                        for px in opaque.chunks_mut(4) {
                            px[3] = 255;
                        }
                        dump_png(dir, &format!("{name}-backdrop"), wide_width as u32, wide_height as u32, &opaque);
                    }
                }
                let mut image = Rgb::from_bgra(surface.pixels(), wide_width as usize, wide_height as usize);
                let (vx, vy, vw, vh) = unsafe {
                    (
                        GetSystemMetrics(SM_XVIRTUALSCREEN),
                        GetSystemMetrics(SM_YVIRTUALSCREEN),
                        GetSystemMetrics(SM_CXVIRTUALSCREEN),
                        GetSystemMetrics(SM_CYVIRTUALSCREEN),
                    )
                };
                render::extend_edges(
                    &mut image,
                    vx - wide.left,
                    vy - wide.top,
                    vx + vw - wide.left,
                    vy + vh - wide.top,
                );
                backdrop_image =
                    image.subimage(CAPTURE_MARGIN as usize, CAPTURE_MARGIN as usize, width as usize, height as usize);
                cache = Some(CachedBackdrop { rect: wide, image, at: Instant::now() });
            }
        }
        if hash != 0 {
            if hash == last_hash {
                stable_captures = stable_captures.saturating_add(1);
            } else {
                stable_captures = 0;
            }
        }
        let mut theme_changed = false;
        if windows_theme_checked.elapsed() > THEME_POLL {
            windows_theme_checked = Instant::now();
            let now_dark = crate::system::theme::is_dark();
            if now_dark != windows_dark {
                windows_dark = now_dark;
                theme_changed = true;
            }
        }
        if hash != 0
            && !theme_changed
            && adaptive_settled
            && hash == last_hash
            && !rect_changed
            && generation == last_generation
            && !fading
            && !revealing
            && last_opacity_sent == shown_opacity as i32
        {
            continue;
        }
        last_hash = hash;
        last_rect = rect;
        last_generation = generation;
        last_opacity_sent = shown_opacity as i32;

        let pad = shape.pad.max(0) as usize;
        dark = resolve_dark(&settings.mode, windows_dark);
        if announced != Some(dark) {
            announced = Some(dark);
            on_mode(dark);
        }

        let half = quality != Quality::Flat && backdrop_image.width >= 64;
        let blur_radius = ((settings.blur * if half { 0.2 } else { 0.4 }).round() as usize).max(1);
        let passes = if quality == Quality::Simple { 2 } else { 3 };
        let blurred = if quality == Quality::Flat {
            backdrop_image
        } else if half {
            render::blur(&render::downsample2(&backdrop_image), blur_radius, passes)
        } else {
            render::blur(&backdrop_image, blur_radius, passes)
        };
        let inv_scale = if half { 0.5 } else { 1.0 };
        let scaled_pad = (pad as f32 * inv_scale) as usize;
        let worst = blurred.extreme_color(
            scaled_pad,
            scaled_pad,
            blurred.width.saturating_sub(scaled_pad),
            blurred.height.saturating_sub(scaled_pad),
            dark,
        );
        let base_alpha = match (shape.veil, dark) {
            (true, true) => 0.14,
            (true, false) => 0.10,
            (false, true) => 0.22 * shape.tint_strength,
            (false, false) => 0.14 * shape.tint_strength,
        };
        let base_alpha = (base_alpha * settings.frost).min(contrast::MAX_TINT_ALPHA);
        let wanted = contrast::min_tint_alpha(worst, dark, base_alpha);
        let adaptive_alpha =
            contrast::smooth(adaptive.filter(|(was_dark, _)| *was_dark == dark).map(|(_, a)| a), wanted, 0.35);
        adaptive = Some((dark, adaptive_alpha));
        adaptive_settled = (adaptive_alpha - wanted).abs() < 0.002;
        let required = contrast::required_alpha(worst, dark);
        let fade = if target_opacity > 0.5 { (shown_opacity / target_opacity).min(1.0) } else { 0.0 };
        let user_fraction = if target_opacity > 0.5 { target_opacity / 255.0 } else { 0.0 };
        let blend_opacity = (contrast::legible_opacity(user_fraction, required, adaptive_alpha) * 255.0 * fade)
            .max(shown_opacity.min(target_opacity));
        let style = Style {
            frost: settings.frost,
            min_tint_alpha: adaptive_alpha,
            quality,
            intensity: settings.intensity,
            blur: settings.blur,
            radius: shape.radius,
            pad: shape.pad,
            tint_strength: shape.tint_strength,
            dark,
            veil: shape.veil,
        };
        if layer_surface.as_ref().map(|s| (s.width, s.height)) != Some((width, height)) {
            layer_surface = Surface::new(width, height);
        }
        let Some(layer) = layer_surface.as_mut() else { continue };
        render::render(&blurred, inv_scale, (width as usize, height as usize), &style, layer.pixels());
        let latest = desired_rect(&control, hwnd).unwrap_or(rect);
        if latest.right - latest.left != width || latest.bottom - latest.top != height {
            last_rect = RECT::default();
            control.boost_until_ms.store(now_ms() + 250, Ordering::Relaxed);
            control.wake();
            continue;
        }
        unsafe {
            let size = SIZE { cx: width, cy: height };
            let source = POINT { x: 0, y: 0 };
            let destination = POINT { x: latest.left, y: latest.top };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: blend_opacity.round().clamp(0.0, 255.0) as u8,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                hwnd,
                Some(layer.screen),
                Some(&destination),
                Some(&size),
                Some(layer.memory),
                Some(&source),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            if revealing {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                control.reveal.store(false, Ordering::Relaxed);
            }
        }

        let elapsed = started.elapsed();
        if let Some(dir) = debug().dump_dir.as_ref() {
            dump_counter += 1;
            if dump_counter % 6 == 1 {
                dump_png(dir, name, width as u32, height as u32, layer.pixels());
            }
        }
        let ms = elapsed.as_secs_f32() * 1000.0;
        let shade_ms = (ms - capture_ms).max(0.0);
        ema_ms = if ema_ms == 0.0 { shade_ms } else { ema_ms * 0.8 + shade_ms * 0.2 };
        ema_samples += 1;
        if settings.quality == "auto" && ema_samples >= 8 && ema_ms > settings.frame_budget_ms {
            let next = degrade(quality);
            if next != quality {
                auto_quality = Some(next);
                ema_ms = 0.0;
                ema_samples = 0;
            }
        }
        frames += 1;
        if debug().stats && frames <= 6 {
            crate::log::write(&format!(
                "glass[{name}] frame {width}x{height} took {ms:.2} ms, capture {capture_ms:.2} ms ({quality:?})"
            ));
        }
        stats_busy += elapsed;
        if debug().stats && stats_started.elapsed() >= Duration::from_secs(10) {
            let wall = stats_started.elapsed().as_secs_f32();
            crate::log::write(&format!(
                "glass[{name}] {frames} frames in {wall:.1}s, avg {:.2} ms, busy {:.2}% of one core, quality {:?}",
                stats_busy.as_secs_f32() * 1000.0 / frames.max(1) as f32,
                stats_busy.as_secs_f32() / wall * 100.0,
                quality
            ));
            frames = 0;
            stats_busy = Duration::ZERO;
            stats_started = Instant::now();
        }
    }
}

fn dump_png(dir: &std::path::Path, name: &str, width: u32, height: u32, bgra_premultiplied: &[u8]) {
    let _ = std::fs::create_dir_all(dir);
    let mut rgba = Vec::with_capacity(bgra_premultiplied.len());
    for px in bgra_premultiplied.chunks(4) {
        let a = px[3] as f32 / 255.0;
        let un = |v: u8| if a > 0.0 { ((v as f32 / a).min(255.0)) as u8 } else { 0 };
        rgba.extend_from_slice(&[un(px[2]), un(px[1]), un(px[0]), px[3]]);
    }
    let path = dir.join(format!("{name}.png"));
    if let Ok(file) = std::fs::File::create(path) {
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        if let Ok(mut writer) = encoder.write_header() {
            let _ = writer.write_image_data(&rgba);
        }
    }
}

#[cfg(test)]
mod theme_tests {
    use super::*;

    #[test]
    fn automatic_mode_follows_the_windows_theme_and_fixed_modes_ignore_it() {
        assert!(resolve_dark("auto", true));
        assert!(!resolve_dark("auto", false));
        assert!(resolve_dark("dark", false));
        assert!(!resolve_dark("light", true));
    }

    #[test]
    fn theme_poll_is_fast_enough_to_feel_live() {
        assert!(THEME_POLL <= Duration::from_millis(500));
    }
}
