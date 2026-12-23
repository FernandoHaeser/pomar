use crate::state::{Surface, UserEvent};
use std::borrow::Cow;
use std::ffi::c_void;
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Window, WindowBuilder};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, LWA_ALPHA, SetLayeredWindowAttributes, SetWindowLongPtrW, WS_EX_APPWINDOW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use wry::http::{Response, header::CONTENT_TYPE};
use wry::{WebContext, WebView, WebViewBuilder};

const FILES: [(&str, &str, &str); 23] = [
    ("/dock.html", include_str!("../ui/dock.html"), "text/html; charset=utf-8"),
    ("/bar.html", include_str!("../ui/bar.html"), "text/html; charset=utf-8"),
    ("/popover.html", include_str!("../ui/popover.html"), "text/html; charset=utf-8"),
    ("/settings.html", include_str!("../ui/settings.html"), "text/html; charset=utf-8"),
    ("/menu.html", include_str!("../ui/menu.html"), "text/html; charset=utf-8"),
    ("/menu.css", include_str!("../ui/menu.css"), "text/css; charset=utf-8"),
    ("/menu.js", include_str!("../ui/menu.js"), "text/javascript; charset=utf-8"),
    ("/settings.css", include_str!("../ui/settings.css"), "text/css; charset=utf-8"),
    ("/settings.js", include_str!("../ui/settings.js"), "text/javascript; charset=utf-8"),
    ("/shared.css", include_str!("../ui/shared.css"), "text/css; charset=utf-8"),
    ("/dock.css", include_str!("../ui/dock.css"), "text/css; charset=utf-8"),
    ("/bar.css", include_str!("../ui/bar.css"), "text/css; charset=utf-8"),
    ("/popover.css", include_str!("../ui/popover.css"), "text/css; charset=utf-8"),
    ("/icons.js", include_str!("../ui/icons.js"), "text/javascript; charset=utf-8"),
    ("/dock-geometry.js", include_str!("../ui/dock-geometry.js"), "text/javascript; charset=utf-8"),
    ("/dock.js", include_str!("../ui/dock.js"), "text/javascript; charset=utf-8"),
    ("/bar-routes.js", include_str!("../ui/bar-routes.js"), "text/javascript; charset=utf-8"),
    ("/bar.js", include_str!("../ui/bar.js"), "text/javascript; charset=utf-8"),
    ("/popover.js", include_str!("../ui/popover.js"), "text/javascript; charset=utf-8"),
    ("/launcher.html", include_str!("../ui/launcher.html"), "text/html; charset=utf-8"),
    ("/launcher.css", include_str!("../ui/launcher.css"), "text/css; charset=utf-8"),
    ("/launcher.js", include_str!("../ui/launcher.js"), "text/javascript; charset=utf-8"),
    ("/logo.svg", include_str!("../ui/logo.svg"), "image/svg+xml"),
];

pub fn serve(path: &str) -> Response<Cow<'static, [u8]>> {
    match FILES.iter().find(|(name, _, _)| *name == path) {
        Some((_, body, mime)) => {
            Response::builder().header(CONTENT_TYPE, *mime).body(Cow::Borrowed(body.as_bytes())).unwrap()
        }
        None => Response::builder().status(404).body(Cow::Borrowed(&b""[..])).unwrap(),
    }
}

pub fn make_face(target: &EventLoopWindowTarget<UserEvent>, title: &str) -> Window {
    build_face(target, title, false)
}

pub fn make_interactive_face(target: &EventLoopWindowTarget<UserEvent>, title: &str) -> Window {
    build_face(target, title, true)
}

fn build_face(target: &EventLoopWindowTarget<UserEvent>, title: &str, interactive: bool) -> Window {
    let window = WindowBuilder::new()
        .with_title(title)
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_visible(false)
        .with_skip_taskbar(true)
        .with_undecorated_shadow(false)
        .with_inner_size(tao::dpi::PhysicalSize::new(200u32, 100u32))
        .build(target)
        .expect("window");
    unsafe {
        let hwnd = HWND(window.hwnd() as *mut c_void);
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let extra =
            if interactive { WS_EX_TOOLWINDOW.0 as isize } else { (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize };
        let cleared = style & !(WS_EX_APPWINDOW.0 as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, cleared | extra | WS_EX_LAYERED.0 as isize);
        let _ = SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), 255, LWA_ALPHA);
        crate::glass::register_excluded(hwnd);
    }
    window
}

pub fn is_app_origin(uri: &str) -> bool {
    uri.starts_with("pomar://localhost/") || uri.starts_with("http://pomar.localhost/")
}

pub fn web_context() -> WebContext {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    WebContext::new(Some(std::path::PathBuf::from(base).join("Pomar").join("WebView2")))
}

pub fn make_webview(
    context: &mut WebContext,
    window: &Window,
    surface: Surface,
    page: &str,
    proxy: EventLoopProxy<UserEvent>,
) -> WebView {
    let mut last_error = String::new();
    for _ in 0..40 {
        let ipc_proxy = proxy.clone();
        let drop_proxy = proxy.clone();
        let result = WebViewBuilder::new_with_web_context(context)
            .with_transparent(true)
            .with_background_color((0, 0, 0, 0))
            .with_custom_protocol("pomar".into(), |_id, request| serve(request.uri().path()))
            .with_url(format!("pomar://localhost/{page}"))
            .with_navigation_handler(|url| is_app_origin(&url))
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .with_drag_drop_handler(move |event| {
                if surface == Surface::Dock {
                    match event {
                        wry::DragDropEvent::Enter { .. } => {
                            let _ = drop_proxy.send_event(UserEvent::DockDropHint(true));
                        }
                        wry::DragDropEvent::Leave => {
                            let _ = drop_proxy.send_event(UserEvent::DockDropHint(false));
                        }
                        wry::DragDropEvent::Drop { paths, .. } => {
                            let _ = drop_proxy.send_event(UserEvent::DockDropHint(false));
                            let _ = drop_proxy.send_event(UserEvent::DockDrop(paths));
                        }
                        wry::DragDropEvent::Over { .. } => {}
                        _ => {}
                    }
                }
                true
            })
            .with_ipc_handler(move |request| {
                let origin = request.uri().to_string();
                if !is_app_origin(&origin) {
                    return;
                }
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(request.body()) {
                    let _ = ipc_proxy.send_event(UserEvent::Ipc(surface, value));
                }
            })
            .build(window);
        match result {
            Ok(webview) => return webview,
            Err(e) => {
                last_error = e.to_string();
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }
    }
    crate::log::write(&format!("webview creation failed: {last_error}"));
    panic!("webview: {last_error}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_app_origins_are_trusted() {
        assert!(is_app_origin("pomar://localhost/bar.html"));
        assert!(is_app_origin("http://pomar.localhost/popover.html"));
        assert!(!is_app_origin("https://example.com/"));
        assert!(!is_app_origin("pomar://localhost.evil.com/"));
        assert!(!is_app_origin("about:blank"));
    }

    #[test]
    fn known_files_are_served_and_unknown_is_404() {
        assert_eq!(serve("/bar.js").status(), 200);
        assert_eq!(serve("/dock.html").status(), 200);
        assert_eq!(serve("/../Cargo.toml").status(), 404);
    }
}
