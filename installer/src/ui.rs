use std::borrow::Cow;
use wry::http::{Response, header::CONTENT_TYPE};

const FILES: [(&str, &str, &str); 5] = [
    ("/index.html", include_str!("../ui/index.html"), "text/html; charset=utf-8"),
    ("/style.css", include_str!("../ui/style.css"), "text/css; charset=utf-8"),
    ("/app.js", include_str!("../ui/app.js"), "text/javascript; charset=utf-8"),
    ("/strings.js", include_str!("../ui/strings.js"), "text/javascript; charset=utf-8"),
    ("/symbol.svg", include_str!("../../branding/logo/symbol-dark.svg"), "image/svg+xml"),
];

pub fn serve(path: &str) -> Response<Cow<'static, [u8]>> {
    match FILES.iter().find(|(name, _, _)| *name == path) {
        Some((_, body, mime)) => {
            Response::builder().header(CONTENT_TYPE, *mime).body(Cow::Borrowed(body.as_bytes())).unwrap()
        }
        None => Response::builder().status(404).body(Cow::Borrowed(&b""[..])).unwrap(),
    }
}

pub fn is_app_origin(uri: &str) -> bool {
    uri.starts_with("setup://localhost/") || uri.starts_with("http://setup.localhost/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_embedded_files_only() {
        assert_eq!(serve("/index.html").status(), 200);
        assert_eq!(serve("/symbol.svg").status(), 200);
        assert_eq!(serve("/../Cargo.toml").status(), 404);
    }

    #[test]
    fn only_own_origin_is_trusted() {
        assert!(is_app_origin("setup://localhost/index.html"));
        assert!(is_app_origin("http://setup.localhost/app.js"));
        assert!(!is_app_origin("https://example.com"));
        assert!(!is_app_origin("setup://localhost.evil.com/"));
    }
}
