use std::collections::BTreeMap;
use std::path::PathBuf;

pub const MAX_OVERRIDE_BYTES: u64 = 1024 * 1024;
pub const MAX_OVERRIDES: usize = 256;
pub const MAX_KEY_CHARS: usize = 512;
pub const MAX_VALUE_CHARS: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverrideKind {
    Png,
    Ico,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverrideError {
    Empty,
    NotAbsolute,
    NotLocal,
    SvgNotSupported,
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
            OverrideError::NotLocal => {
                write!(f, "path is on a network drive or goes through a link, junction or reparse point")
            }
            OverrideError::SvgNotSupported => write!(f, "SVG is not supported yet; use a PNG or ICO file"),
            OverrideError::UnsupportedExtension => write!(f, "extension must be png or ico"),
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

fn has_extension(path: &str, wanted: &str) -> bool {
    path.rsplit(['\\', '/'])
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .is_some_and(|(stem, extension)| !stem.is_empty() && extension.eq_ignore_ascii_case(wanted))
}

pub fn kind_of(path: &str) -> Option<OverrideKind> {
    let name = path.rsplit(['\\', '/']).next()?;
    let (stem, extension) = name.rsplit_once('.')?;
    if stem.is_empty() {
        return None;
    }
    match extension.to_ascii_lowercase().as_str() {
        "png" => Some(OverrideKind::Png),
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
    if has_extension(&expanded, "svg") {
        return Err(OverrideError::SvgNotSupported);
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
    }
}

pub fn is_reparse_attribute(attributes: u32) -> bool {
    attributes & 0x400 != 0
}

pub fn check_local_chain(
    path: &str,
    drive_type: impl Fn(char) -> u32,
    attributes: impl Fn(&str) -> Option<u32>,
) -> Result<(), OverrideError> {
    let drive = path.chars().next().filter(char::is_ascii_alphabetic).ok_or(OverrideError::NotAbsolute)?;
    if !drive_type_is_local(drive_type(drive.to_ascii_uppercase())) {
        return Err(OverrideError::NotLocal);
    }
    let mut current = format!("{}:\\", drive.to_ascii_uppercase());
    let parts: Vec<&str> = path[2..].split(['\\', '/']).filter(|part| !part.is_empty() && *part != ".").collect();
    if parts.is_empty() || parts.iter().any(|part| *part == ".." || part.contains(':')) {
        return Err(OverrideError::NotAbsolute);
    }
    for part in parts {
        if !current.ends_with('\\') {
            current.push('\\');
        }
        current.push_str(part);
        let found = attributes(&current).ok_or(OverrideError::Unreadable)?;
        if is_reparse_attribute(found) {
            return Err(OverrideError::NotLocal);
        }
    }
    Ok(())
}

pub fn failure_backoff(problem: &OverrideError) -> std::time::Duration {
    match problem {
        OverrideError::NotLocal => std::time::Duration::from_secs(60),
        _ => std::time::Duration::from_secs(5),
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
    fn accepts_png_and_ico_case_insensitively() {
        for (name, kind) in [("C:\\icons\\a.png", OverrideKind::Png), ("D:/icons/a.Ico", OverrideKind::Ico)] {
            assert_eq!(resolve_override(name, same, facts(10)).unwrap().kind, kind);
        }
    }

    #[test]
    fn svg_is_refused_with_its_own_message_in_any_case() {
        for name in ["C:\\icons\\a.svg", "C:\\icons\\A.SVG", "D:/icons/a.Svg"] {
            assert_eq!(resolve_override(name, same, facts(10)), Err(OverrideError::SvgNotSupported), "{name}");
        }
        assert_eq!(kind_of("C:\\a.svg"), None);
        assert!(OverrideError::SvgNotSupported.to_string().contains("SVG is not supported"));
        assert_eq!(resolve_override("C:\\.svg", same, facts(10)), Err(OverrideError::UnsupportedExtension));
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

    fn attrs_of(entries: &'static [(&'static str, u32)]) -> impl Fn(&str) -> Option<u32> {
        move |path| entries.iter().find(|(name, _)| name.eq_ignore_ascii_case(path)).map(|(_, a)| *a)
    }

    const DIRECTORY: u32 = 0x10;
    const REPARSE_DIRECTORY: u32 = 0x410;
    const FILE: u32 = 0x20;

    #[test]
    fn a_plain_local_chain_is_accepted() {
        let attrs =
            attrs_of(&[("C:\\icons", DIRECTORY), ("C:\\icons\\sub", DIRECTORY), ("C:\\icons\\sub\\a.png", FILE)]);
        assert_eq!(check_local_chain("c:/icons\\sub/a.png", |_| 3, attrs), Ok(()));
    }

    #[test]
    fn a_remote_or_unknown_drive_is_refused_before_any_component_is_probed() {
        let probed = std::cell::Cell::new(0);
        let attrs = |_: &str| {
            probed.set(probed.get() + 1);
            Some(FILE)
        };
        for kind in [4, 0, 1, 5] {
            assert_eq!(check_local_chain("Z:\\a.png", |_| kind, attrs), Err(OverrideError::NotLocal));
        }
        assert_eq!(probed.get(), 0);
    }

    #[test]
    fn a_junction_or_symlink_anywhere_in_the_chain_is_refused_without_probing_past_it() {
        let probed = std::cell::RefCell::new(Vec::new());
        let attrs = |path: &str| {
            probed.borrow_mut().push(path.to_string());
            Some(if path == "C:\\links" { REPARSE_DIRECTORY } else { DIRECTORY })
        };
        assert_eq!(check_local_chain("C:\\links\\deep\\a.png", |_| 3, attrs), Err(OverrideError::NotLocal));
        assert_eq!(*probed.borrow(), vec!["C:\\links".to_string()]);
        let leaf = attrs_of(&[("C:\\a.png", 0x420)]);
        assert_eq!(check_local_chain("C:\\a.png", |_| 3, leaf), Err(OverrideError::NotLocal));
    }

    #[test]
    fn missing_components_and_escapes_are_refused() {
        assert_eq!(check_local_chain("C:\\gone\\a.png", |_| 3, |_| None), Err(OverrideError::Unreadable));
        for path in ["C:\\a\\..\\b.png", "C:\\a\\b.png:stream", "C:\\", "1:\\a.png"] {
            assert_eq!(check_local_chain(path, |_| 3, |_| Some(FILE)), Err(OverrideError::NotAbsolute), "{path}");
        }
    }

    #[test]
    fn local_failures_back_off_briefly_and_remote_ones_for_longer() {
        assert!(failure_backoff(&OverrideError::NotLocal) > failure_backoff(&OverrideError::Unreadable));
        assert!(failure_backoff(&OverrideError::Unreadable) >= std::time::Duration::from_secs(1));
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
