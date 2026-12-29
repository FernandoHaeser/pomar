use pomar_core::theme::{ThemeError, read_theme_dir};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "pomar-linked-dir-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const THEME: &str = r#"{ "format_version": 1, "name": "Linked" }"#;

fn real_bundle() -> TempDir {
    let bundle = TempDir::new();
    fs::write(bundle.0.join("theme.json"), THEME).unwrap();
    bundle
}

#[test]
fn a_plain_bundle_folder_still_reads() {
    let bundle = real_bundle();
    assert_eq!(read_theme_dir(&bundle.0).unwrap().name, "Linked");
}

#[cfg(unix)]
#[test]
fn a_symlinked_bundle_folder_is_refused() {
    let bundle = real_bundle();
    let holder = TempDir::new();
    let link = holder.0.join("link");
    std::os::unix::fs::symlink(&bundle.0, &link).unwrap();
    assert_eq!(read_theme_dir(&link).unwrap_err(), ThemeError::LinkedDirectory);
}

#[cfg(unix)]
#[test]
fn a_trailing_separator_or_dot_does_not_hide_the_link() {
    let bundle = real_bundle();
    let holder = TempDir::new();
    let link = holder.0.join("link");
    std::os::unix::fs::symlink(&bundle.0, &link).unwrap();
    let with_slash = PathBuf::from(format!("{}/", link.display()));
    let with_dot = link.join(".");
    assert_eq!(read_theme_dir(&with_slash).unwrap_err(), ThemeError::LinkedDirectory);
    assert_eq!(read_theme_dir(&with_dot).unwrap_err(), ThemeError::LinkedDirectory);
}

#[cfg(unix)]
#[test]
fn a_dangling_symlink_is_not_reported_as_a_folder() {
    let holder = TempDir::new();
    let link = holder.0.join("link");
    std::os::unix::fs::symlink(holder.0.join("missing"), &link).unwrap();
    assert_eq!(read_theme_dir(&link).unwrap_err(), ThemeError::LinkedDirectory);
}

#[cfg(windows)]
#[test]
fn a_junction_bundle_folder_is_refused() {
    let bundle = real_bundle();
    let holder = TempDir::new();
    let link = holder.0.join("junction");
    let status = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&link).arg(&bundle.0).status();
    assert!(status.is_ok_and(|status| status.success()), "mklink /J failed");
    assert_eq!(read_theme_dir(&link).unwrap_err(), ThemeError::LinkedDirectory);
}

#[test]
fn a_missing_folder_is_still_an_io_error() {
    let holder = TempDir::new();
    assert!(matches!(read_theme_dir(&holder.0.join("nope")), Err(ThemeError::Io(_))));
}
