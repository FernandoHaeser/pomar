#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod appbar;
mod autohide;
mod config;
mod glass;
mod icons;
mod launch;
mod log;
mod menu;
mod placement;
mod running;
mod state;

use appbar::Appbar;
use autohide::AutoHide;
use config::{Config, DockSettings, GlassSettings};
use placement::Geometry;
use state::{Shared, UserEvent};
use std::ffi::c_void;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use glass::{GlassWindow, Shape};
use tao::dpi::PhysicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::WindowBuilder;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use wry::WebViewBuilder;
use wry::http::{Response, header::CONTENT_TYPE};

const INDEX_HTML: &str = include_str!("../ui/index.html");
const DOCK_CSS: &str = include_str!("../ui/dock.css");
const DOCK_JS: &str = include_str!("../ui/dock.js");

fn serve(path: &str) -> Response<std::borrow::Cow<'static, [u8]>> {
    let (body, mime) = match path {
        "/" | "/index.html" => (INDEX_HTML, "text/html; charset=utf-8"),
        "/dock.css" => (DOCK_CSS, "text/css; charset=utf-8"),
        "/dock.js" => (DOCK_JS, "text/javascript; charset=utf-8"),
        _ => {
            return Response::builder()
                .status(404)
                .body(std::borrow::Cow::Borrowed(&b""[..]))
                .unwrap();
        }
    };
    Response::builder()
        .header(CONTENT_TYPE, mime)
        .body(std::borrow::Cow::Borrowed(body.as_bytes()))
        .unwrap()
}

fn cli_config_arg() -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--config" {
            return args.next();
        }
    }
    None
}

fn cli_flag_value(name: &str) -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == name {
            return args.next();
        }
    }
    None
}

fn cli_has(name: &str) -> bool {
    std::env::args().skip(1).any(|arg| arg == name)
}

const GLASS_PAD: f64 = 28.0;

struct Layout {
    css_width: f64,
}

fn main() {
    let config_path = config::config_path(cli_config_arg());
    if let Err(e) = config::ensure_default(&config_path) {
        log::write(&format!("could not create default config: {e}"));
    }
    let initial = config::load(&config_path).unwrap_or_default();

    let monitor_at_start = placement::primary_monitor();
    let backdrop = cli_flag_value("--backdrop").and_then(|path| {
        glass::load_backdrop(
            &path,
            (monitor_at_start.full.left, monitor_at_start.full.top),
            (
                monitor_at_start.full.right - monitor_at_start.full.left,
                monitor_at_start.full.bottom - monitor_at_start.full.top,
            ),
        )
    });
    glass::init_debug(glass::DebugOptions {
        capturable: cli_has("--capturable"),
        backdrop: backdrop.map(Arc::new),
        dump_dir: cli_flag_value("--dump-glass").map(std::path::PathBuf::from),
        stats: cli_has("--stats"),
    });

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Pomar")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_visible(false)
        .with_skip_taskbar(true)
        .with_undecorated_shadow(false)
        .with_inner_size(PhysicalSize::new(400u32, 200u32))
        .build(&event_loop)
        .expect("window");

    let face_handle = window.hwnd();
    unsafe {
        let hwnd = HWND(face_handle as *mut c_void);
        glass::exclude_from_capture(hwnd);
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let extra = (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | extra);
    }

    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::new()
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_custom_protocol("pomar".into(), |_id, request| serve(request.uri().path()))
        .with_url("pomar://localhost/index.html")
        .with_ipc_handler(move |request| {
            let Ok(value) = serde_json::from_str::<serde_json::Value>(request.body()) else {
                return;
            };
            let id = value.get("id").and_then(|v| v.as_str()).map(String::from);
            let event = match value.get("type").and_then(|v| v.as_str()) {
                Some("ready") => UserEvent::Ready,
                Some("layout") => match value.get("width").and_then(|v| v.as_f64()) {
                    Some(width) if width.is_finite() && width > 0.0 => UserEvent::Layout(width),
                    _ => return,
                },
                Some("activate") => match id {
                    Some(id) => UserEvent::Activate(id),
                    None => return,
                },
                Some("contextmenu") => UserEvent::ShowMenu(id),
                _ => return,
            };
            let _ = ipc_proxy.send_event(event);
        })
        .build(&window)
        .expect("webview");

    let mode_proxy = proxy.clone();
    let shelf = GlassWindow::create(
        "dock",
        initial.glass.clone(),
        Shape { radius: 22.0, pad: GLASS_PAD as i32, tint_strength: 0.85 },
        move |dark| {
            let _ = mode_proxy.send_event(UserEvent::GlassMode(dark));
        },
    )
    .expect("glass window");
    let shelf_handle = shelf.hwnd;

    let shared = Arc::new(Shared::default());
    state::spawn(config_path.clone(), proxy.clone(), shared.clone());

    let geometry = Arc::new(Mutex::new(Geometry::default()));
    let offset = Arc::new(AtomicI32::new(0));
    let mut settings: DockSettings = initial.dock.clone();
    let mut glass_settings: GlassSettings = initial.glass.clone();
    let mut layout = Layout { css_width: 0.0 };
    let mut appbar = Appbar::new(shelf.handle());
    let mut autohide: Option<AutoHide> = None;
    let mut last_region: (i32, i32) = (0, 0);

    let relayout = move |settings: &DockSettings,
                    glass_settings: &GlassSettings,
                    layout: &Layout,
                    appbar: &mut Appbar,
                    autohide: &mut Option<AutoHide>,
                    last_region: &mut (i32, i32),
                    scale: f64| {
        if layout.css_width <= 0.0 {
            return;
        }
        let px = |v: f64| (v * scale).round() as i32;
        let shelf_width = px(layout.css_width);
        let shelf_height = px(settings.shelf_height() as f64);
        let margin = px(settings.bottom_margin as f64);
        let headroom = px(settings.headroom() as f64);
        let side = px(settings.side_margin() as f64);
        let monitor = placement::primary_monitor();

        let reserve = settings.reserve_work_area && !settings.auto_hide;
        let bottom_edge = if reserve {
            let rect = appbar.reserve(monitor.full, shelf_height + margin * 2);
            rect.bottom - margin
        } else {
            appbar.release();
            monitor.work.bottom - margin
        };

        let computed = placement::compute(&monitor, bottom_edge, shelf_width, shelf_height, headroom, side, px(GLASS_PAD));
        *geometry.lock().unwrap() = computed;
        shelf.set_settings(glass_settings.clone());
        shelf.set_shape(Shape { radius: px(22.0) as f32, pad: px(GLASS_PAD), tint_strength: 0.85 });
        *last_region = (shelf_width, shelf_height);

        if settings.auto_hide {
            if autohide.is_none() {
                *autohide = Some(AutoHide::start(face_handle, shelf_handle, geometry.clone(), offset.clone()));
            }
        } else {
            *autohide = None;
            offset.store(0, Ordering::Relaxed);
        }
        placement::apply(face_handle, shelf_handle, &computed, offset.load(Ordering::Relaxed));
        shelf.nudge();
    };

    let config_dir = config_path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let menu_owner = HWND(face_handle as *mut c_void);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        let scale = window.scale_factor();
        match event {
            Event::UserEvent(UserEvent::Push(json)) => {
                let _ = webview.evaluate_script(&format!("window.pomar && window.pomar.update({json})"));
            }
            Event::UserEvent(UserEvent::Ready) => {
                let json = shared.latest_json.lock().unwrap().clone();
                if !json.is_empty() {
                    let _ = webview.evaluate_script(&format!("window.pomar && window.pomar.update({json})"));
                }
            }
            Event::UserEvent(UserEvent::GlassMode(dark)) => {
                let mode = if dark { "dark" } else { "light" };
                let _ = webview.evaluate_script(&format!("window.pomar && window.pomar.setMode('{mode}')"));
            }
            Event::UserEvent(UserEvent::Settings(new_settings, new_glass)) => {
                settings = new_settings;
                glass_settings = new_glass;
                relayout(&settings, &glass_settings, &layout, &mut appbar, &mut autohide, &mut last_region, scale);
            }
            Event::UserEvent(UserEvent::Layout(width)) => {
                if (width - layout.css_width).abs() > 0.5 {
                    layout.css_width = width;
                    relayout(&settings, &glass_settings, &layout, &mut appbar, &mut autohide, &mut last_region, scale);
                }
            }
            Event::UserEvent(UserEvent::Activate(id)) => {
                let target = shared.targets.lock().unwrap().get(&id).cloned();
                if let Some(target) = target {
                    match target.hwnd {
                        Some(hwnd) if launch::window_alive(hwnd) => launch::activate(hwnd),
                        _ => launch::open(&target.launch_path, target.args.as_deref()),
                    }
                }
            }
            Event::UserEvent(UserEvent::ShowMenu(id)) => {
                let target = id.and_then(|id| shared.targets.lock().unwrap().get(&id).cloned());
                match menu::show(menu_owner, target.is_some()) {
                    Some(menu::MenuAction::Open) => {
                        if let Some(target) = target {
                            launch::open(&target.launch_path, target.args.as_deref());
                        }
                    }
                    Some(menu::MenuAction::Reload) => {
                        shared.reload.store(true, Ordering::Relaxed);
                    }
                    Some(menu::MenuAction::OpenConfigFolder) => launch::open_folder(&config_dir),
                    Some(menu::MenuAction::Quit) => {
                        appbar.release();
                        *control_flow = ControlFlow::Exit;
                    }
                    None => {}
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                appbar.release();
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}
