use std::collections::BTreeMap;
use std::path::PathBuf;

pub const MAX_OVERRIDE_BYTES: u64 = 1024 * 1024;
pub const MAX_OVERRIDES: usize = 256;
pub const MAX_KEY_CHARS: usize = 512;
pub const MAX_VALUE_CHARS: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverrideKind {
    Png,
    Svg,
    Ico,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverrideError {
    Empty,
    NotAbsolute,
    NotLocal,
    UnsupportedExtension,
    Unreadable,
    NotAFile,
    TooLarge(u64),
    BadContent(OverrideKind),
    Unsupported(OverrideKind),
}

impl std::fmt::Display for OverrideError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OverrideError::Empty => write!(f, "empty path"),
            OverrideError::NotAbsolute => write!(f, "path must be absolute and local (drive letter)"),
            OverrideError::NotLocal => write!(f, "file is on a network location or resolves to one"),
            OverrideError::UnsupportedExtension => write!(f, "extension must be png, svg or ico"),
            OverrideError::Unreadable => write!(f, "file not found or unreadable"),
            OverrideError::NotAFile => write!(f, "not a regular file"),
            OverrideError::TooLarge(size) => write!(f, "{size} bytes exceeds the {MAX_OVERRIDE_BYTES} byte limit"),
            OverrideError::BadContent(kind) => write!(f, "content is not a valid {kind:?} file"),
            OverrideError::Unsupported(kind) => write!(f, "this {kind:?} file uses an unsupported encoding"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileFacts {
    pub is_file: bool,
    pub len: u64,
    pub modified_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedOverride {
    pub path: PathBuf,
    pub kind: OverrideKind,
    pub len: u64,
    pub modified_ms: u64,
}

pub fn override_key(exe_key: &str) -> String {
    exe_key.replace('/', "\\").to_lowercase()
}

pub fn kind_of(path: &str) -> Option<OverrideKind> {
    let name = path.rsplit(['\\', '/']).next()?;
    let (stem, extension) = name.rsplit_once('.')?;
    if stem.is_empty() {
        return None;
    }
    match extension.to_ascii_lowercase().as_str() {
        "png" => Some(OverrideKind::Png),
        "svg" => Some(OverrideKind::Svg),
        "ico" => Some(OverrideKind::Ico),
        _ => None,
    }
}

fn is_local_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/')
}

pub fn sanitize_overrides(raw: BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut clean = BTreeMap::new();
    for (key, value) in raw {
        let key = override_key(key.trim());
        let value = value.trim().to_string();
        let valid_key = !key.is_empty() && key.chars().count() <= MAX_KEY_CHARS && !key.chars().any(char::is_control);
        let valid_value =
            !value.is_empty() && value.chars().count() <= MAX_VALUE_CHARS && !value.chars().any(char::is_control);
        if !valid_key || !valid_value {
            continue;
        }
        clean.entry(key).or_insert(value);
        if clean.len() >= MAX_OVERRIDES {
            break;
        }
    }
    clean
}

pub fn resolve_override(
    raw: &str,
    expand: impl Fn(&str) -> String,
    facts: impl Fn(&str) -> Result<FileFacts, OverrideError>,
) -> Result<ResolvedOverride, OverrideError> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(OverrideError::Empty);
    }
    let expanded = expand(raw);
    if !is_local_absolute(&expanded) {
        return Err(OverrideError::NotAbsolute);
    }
    let kind = kind_of(&expanded).ok_or(OverrideError::UnsupportedExtension)?;
    let found = facts(&expanded)?;
    if !found.is_file {
        return Err(OverrideError::NotAFile);
    }
    if found.len > MAX_OVERRIDE_BYTES {
        return Err(OverrideError::TooLarge(found.len));
    }
    Ok(ResolvedOverride { path: PathBuf::from(expanded), kind, len: found.len, modified_ms: found.modified_ms })
}

pub fn content_matches(kind: OverrideKind, bytes: &[u8]) -> bool {
    match kind {
        OverrideKind::Png => bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
        OverrideKind::Ico => bytes.starts_with(&[0, 0, 1, 0]),
        OverrideKind::Svg => {
            let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).to_ascii_lowercase();
            let head = head.trim_start_matches('\u{feff}').trim_start();
            let tail = String::from_utf8_lossy(&bytes[bytes.len().saturating_sub(256)..]).to_ascii_lowercase();
            let tail = tail.trim_end();
            head.starts_with('<') && head.contains("<svg") && (tail.ends_with("</svg>") || tail.ends_with("/>"))
        }
    }
}

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;
const DRIVE_RAMDISK: u32 = 6;

pub fn drive_type_is_local(drive_type: u32) -> bool {
    matches!(drive_type, DRIVE_REMOVABLE | DRIVE_FIXED | DRIVE_RAMDISK)
}

pub fn local_drive_of_final_path(final_path: &str) -> Option<char> {
    let rest = final_path.strip_prefix("\\\\?\\")?;
    let bytes = rest.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\' {
        Some(bytes[0].to_ascii_uppercase() as char)
    } else {
        None
    }
}

pub fn mime_type(kind: OverrideKind) -> &'static str {
    match kind {
        OverrideKind::Png => "image/png",
        OverrideKind::Svg => "image/svg+xml",
        OverrideKind::Ico => "image/x-icon",
    }
}

pub fn cache_key(icon_path: &str, applied: Option<&ResolvedOverride>) -> String {
    match applied {
        None => icon_path.to_string(),
        Some(over) => {
            format!("{icon_path}\u{1}{}\u{1}{}\u{1}{}", over.path.display(), over.len, over.modified_ms)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(len: u64) -> impl Fn(&str) -> Result<FileFacts, OverrideError> {
        move |_| Ok(FileFacts { is_file: true, len, modified_ms: 7 })
    }

    fn same(text: &str) -> String {
        text.to_string()
    }

    #[test]
    fn accepts_png_svg_and_ico_case_insensitively() {
        for (name, kind) in [
            ("C:\\icons\\a.png", OverrideKind::Png),
            ("C:\\icons\\a.SVG", OverrideKind::Svg),
            ("D:/icons/a.Ico", OverrideKind::Ico),
        ] {
            assert_eq!(resolve_override(name, same, facts(10)).unwrap().kind, kind);
        }
    }

    #[test]
    fn rejects_other_extensions_and_hidden_names() {
        for name in ["C:\\a.exe", "C:\\a.lnk", "C:\\a.png.exe", "C:\\a", "C:\\.png", "C:\\dir.png\\a"] {
            assert_eq!(resolve_override(name, same, facts(10)), Err(OverrideError::UnsupportedExtension), "{name}");
        }
    }

    #[test]
    fn rejects_relative_unc_and_device_paths() {
        for name in ["a.png", "..\\a.png", "\\\\server\\share\\a.png", "\\\\?\\C:\\a.png", "\\a.png", "C:a.png"] {
            assert_eq!(resolve_override(name, same, facts(10)), Err(OverrideError::NotAbsolute), "{name}");
        }
    }

    #[test]
    fn a_remote_origin_reported_by_the_filesystem_layer_is_rejected() {
        assert_eq!(resolve_override("Z:\\a.png", same, |_| Err(OverrideError::NotLocal)), Err(OverrideError::NotLocal));
    }

    #[test]
    fn rejects_empty_and_blank_values() {
        assert_eq!(resolve_override("  ", same, facts(1)), Err(OverrideError::Empty));
    }

    #[test]
    fn rejects_missing_directory_and_oversized_files() {
        assert_eq!(
            resolve_override("C:\\a.png", same, |_| Err(OverrideError::Unreadable)),
            Err(OverrideError::Unreadable)
        );
        let directory = |_: &str| Ok(FileFacts { is_file: false, len: 0, modified_ms: 0 });
        assert_eq!(resolve_override("C:\\a.png", same, directory), Err(OverrideError::NotAFile));
        assert_eq!(resolve_override("C:\\a.png", same, facts(MAX_OVERRIDE_BYTES)).unwrap().len, MAX_OVERRIDE_BYTES);
        assert_eq!(
            resolve_override("C:\\a.png", same, facts(MAX_OVERRIDE_BYTES + 1)),
            Err(OverrideError::TooLarge(MAX_OVERRIDE_BYTES + 1))
        );
    }

    #[test]
    fn expansion_runs_before_validation_and_never_executes_anything() {
        let expand = |text: &str| text.replace("%ICONS%", "C:\\Users\\x\\Icons");
        let resolved = resolve_override("%ICONS%\\chrome.png", expand, facts(5)).unwrap();
        assert_eq!(resolved.path, PathBuf::from("C:\\Users\\x\\Icons\\chrome.png"));
        assert_eq!(resolve_override("%UNKNOWN%\\chrome.png", same, facts(5)), Err(OverrideError::NotAbsolute));
    }

    #[test]
    fn content_signatures_are_checked() {
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];
        assert!(content_matches(OverrideKind::Png, &png));
        assert!(!content_matches(OverrideKind::Png, b"GIF89a"));
        assert!(content_matches(OverrideKind::Ico, &[0, 0, 1, 0, 1, 0]));
        assert!(!content_matches(OverrideKind::Ico, &png));
        assert!(content_matches(OverrideKind::Svg, b"\xef\xbb\xbf  <?xml version=\"1.0\"?><SVG xmlns=\"x\"/>"));
        assert!(!content_matches(OverrideKind::Svg, b"MZ<svg"));
        assert!(!content_matches(OverrideKind::Svg, b""));
    }

    #[test]
    fn cache_key_changes_with_override_path_size_and_modification() {
        let base =
            ResolvedOverride { path: PathBuf::from("C:\\a.png"), kind: OverrideKind::Png, len: 5, modified_ms: 1 };
        let plain = cache_key("C:\\app.exe", None);
        let first = cache_key("C:\\app.exe", Some(&base));
        let other_path =
            cache_key("C:\\app.exe", Some(&ResolvedOverride { path: PathBuf::from("C:\\b.png"), ..base.clone() }));
        let edited = cache_key("C:\\app.exe", Some(&ResolvedOverride { modified_ms: 2, ..base.clone() }));
        let resized = cache_key("C:\\app.exe", Some(&ResolvedOverride { len: 6, ..base.clone() }));
        let keys = [plain, first, other_path, edited, resized];
        for (i, a) in keys.iter().enumerate() {
            for b in &keys[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }

    #[test]
    fn sanitize_normalizes_keys_drops_invalid_entries_and_caps_the_count() {
        let mut raw = BTreeMap::new();
        raw.insert(" C:/Apps/Chrome.EXE ".to_string(), " C:\\i\\c.png ".to_string());
        raw.insert("".to_string(), "C:\\i.png".to_string());
        raw.insert("key".to_string(), "  ".to_string());
        raw.insert("ctrl\u{7}".to_string(), "C:\\i.png".to_string());
        let clean = sanitize_overrides(raw);
        assert_eq!(clean.len(), 1);
        assert_eq!(clean.get("c:\\apps\\chrome.exe").map(String::as_str), Some("C:\\i\\c.png"));

        let many: BTreeMap<String, String> =
            (0..MAX_OVERRIDES + 50).map(|i| (format!("k{i}"), "C:\\a.png".into())).collect();
        assert_eq!(sanitize_overrides(many).len(), MAX_OVERRIDES);
    }

    #[test]
    fn override_key_matches_the_pinned_key_normalization() {
        assert_eq!(override_key("C:/Windows/Notepad.exe"), "c:\\windows\\notepad.exe");
        assert_eq!(override_key("aumid:Microsoft.Foo!App"), "aumid:microsoft.foo!app");
    }

    #[test]
    fn svg_files_must_be_closed_documents() {
        assert!(content_matches(OverrideKind::Svg, b"<svg xmlns=\"x\"><path/></svg>\n"));
        assert!(content_matches(OverrideKind::Svg, b"<svg xmlns=\"x\"/>"));
        assert!(!content_matches(OverrideKind::Svg, b"<svg xmlns=\"x\"><path d=\"M0 0"));
        assert!(!content_matches(OverrideKind::Svg, b"<svg"));
    }

    #[test]
    fn only_dos_final_paths_on_local_drives_are_accepted() {
        assert_eq!(local_drive_of_final_path("\\\\?\\c:\\icons\\a.png"), Some('C'));
        assert_eq!(local_drive_of_final_path("\\\\?\\UNC\\server\\share\\a.png"), None);
        assert_eq!(local_drive_of_final_path("\\\\server\\share\\a.png"), None);
        assert_eq!(local_drive_of_final_path("\\\\?\\Volume{1234}\\a.png"), None);
        assert_eq!(local_drive_of_final_path("C:\\a.png"), None);
    }

    #[test]
    fn network_and_unknown_drive_types_are_not_local() {
        assert!(drive_type_is_local(3));
        assert!(drive_type_is_local(2));
        assert!(drive_type_is_local(6));
        assert!(!drive_type_is_local(4));
        assert!(!drive_type_is_local(5));
        assert!(!drive_type_is_local(0));
        assert!(!drive_type_is_local(1));
    }
}
