use pomar_core::theme::{IconSource, MAX_APPS, MAX_THEME_FILE_BYTES, ThemeError, parse_theme, read_theme_dir};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixtures_root() -> PathBuf {
    repo_root().join("tests/fixtures/theme-bundle")
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "pomar-theme-test-{}-{}",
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

fn minimal_app(index: usize) -> Value {
    json!({ "label": format!("App {index}"), "source_id": format!("app.{index}"), "order": index })
}

fn generated_case(kind: &str) -> Option<(TempDir, Result<(), ThemeError>)> {
    let temp = TempDir::new();
    let theme_path = temp.0.join("theme.json");
    match kind {
        "oversized-theme-file" => {
            let padding = " ".repeat(MAX_THEME_FILE_BYTES as usize);
            fs::write(&theme_path, format!("{{ \"format_version\": 1, \"name\": \"X\" }}{padding}")).unwrap();
        }
        "too-many-apps" => {
            let apps: Vec<Value> = (0..=MAX_APPS).map(minimal_app).collect();
            fs::write(&theme_path, json!({ "format_version": 1, "name": "X", "apps": apps }).to_string()).unwrap();
        }
        "empty-directory" => {}
        "theme-json-is-directory" => fs::create_dir(&theme_path).unwrap(),
        "theme-json-is-fifo" => {
            let status = std::process::Command::new("mkfifo").arg(&theme_path).status();
            assert!(status.is_ok_and(|status| status.success()), "mkfifo failed");
            let (sender, receiver) = std::sync::mpsc::channel();
            let directory = temp.0.clone();
            std::thread::spawn(move || {
                let _ = sender.send(read_theme_dir(&directory).map(|_| ()));
            });
            let result =
                receiver.recv_timeout(std::time::Duration::from_secs(10)).expect("reading a FIFO must not block");
            return Some((temp, result));
        }
        "theme-json-is-junction" => {
            let target = TempDir::new();
            let link_dir = TempDir::new();
            let link = link_dir.0.join("theme.json");
            let status =
                std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&link).arg(&target.0).status();
            assert!(status.is_ok_and(|status| status.success()), "mklink /J failed");
            let result = read_theme_dir(&link_dir.0).map(|_| ());
            return Some((link_dir, result));
        }
        "theme-json-is-dangling-symlink" => {
            let link_dir = TempDir::new();
            #[cfg(unix)]
            std::os::unix::fs::symlink(temp.0.join("missing.json"), link_dir.0.join("theme.json")).unwrap();
            #[cfg(windows)]
            if std::os::windows::fs::symlink_file(temp.0.join("missing.json"), link_dir.0.join("theme.json")).is_err() {
                return None;
            }
            let result = read_theme_dir(&link_dir.0).map(|_| ());
            return Some((link_dir, result));
        }
        "theme-json-is-symlink" => {
            let target = temp.0.join("real.txt");
            fs::write(&target, "{ \"format_version\": 1, \"name\": \"X\" }").unwrap();
            let link_dir = TempDir::new();
            #[cfg(unix)]
            std::os::unix::fs::symlink(&target, link_dir.0.join("theme.json")).unwrap();
            #[cfg(windows)]
            if std::os::windows::fs::symlink_file(&target, link_dir.0.join("theme.json")).is_err() {
                return None;
            }
            let result = read_theme_dir(&link_dir.0).map(|_| ());
            return Some((link_dir, result));
        }
        other => panic!("unknown generated case {other}"),
    }
    let result = read_theme_dir(&temp.0).map(|_| ());
    Some((temp, result))
}

#[test]
fn shared_cases_agree_with_the_node_suite() {
    let cases: Value = serde_json::from_slice(&fs::read(fixtures_root().join("cases.json")).unwrap()).unwrap();
    let cases = cases["cases"].as_array().unwrap();
    assert!(cases.len() > 40);
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let valid = case["valid"].as_bool().unwrap();
        let expected_error = case["error"].as_str();
        let applies = match case["platform"].as_str() {
            None => true,
            Some("posix") => cfg!(unix),
            Some("windows") => cfg!(windows),
            Some(other) => panic!("case {id} has unknown platform {other}"),
        };
        if !applies {
            continue;
        }
        let result = match (case["dir"].as_str(), case["generated"].as_str()) {
            (Some(dir), _) => read_theme_dir(&fixtures_root().join(dir)).map(|_| ()),
            (None, Some(kind)) => match generated_case(kind) {
                Some((_guard, result)) => result,
                None => continue,
            },
            _ => panic!("case {id} has no dir or generated kind"),
        };
        match (valid, result) {
            (true, Ok(())) => {}
            (true, Err(error)) => panic!("case {id} should be valid but failed with {error}"),
            (false, Ok(())) => panic!("case {id} should be rejected"),
            (false, Err(error)) => assert_eq!(Some(error.code()), expected_error, "case {id}: {error}"),
        }
    }
}

#[test]
fn example_bundle_is_valid_and_complete() {
    let bundle = read_theme_dir(&repo_root().join("themes/examples/pomar-default")).unwrap();
    assert_eq!(bundle.name, "Pomar Default");
    assert_eq!(bundle.dock.icon_size, Some(56));
    assert_eq!(bundle.apps.len(), 5);
    assert_eq!(bundle.apps[3].icon_source, IconSource::GlassGlyph);
    assert_eq!(bundle.apps[0].icon_source, IconSource::Exe);
}

#[test]
fn full_fixture_maps_every_field() {
    let bundle = read_theme_dir(&fixtures_root().join("valid/full")).unwrap();
    assert_eq!(bundle.name, "Full Example 1.0");
    assert_eq!(bundle.dock.max_scale, Some(1.8));
    assert_eq!(bundle.dock.position.as_deref(), Some("bottom"));
    assert_eq!(bundle.dock.auto_hide, Some(false));
    assert_eq!(bundle.glass.quality.as_deref(), Some("high"));
    assert_eq!(bundle.glass.frost, Some(1.1));
    assert_eq!(bundle.bar.height, Some(28));
    assert_eq!(bundle.accent.as_deref(), Some("#0a84ff"));
    assert_eq!(bundle.apps[2].label, "Câmera");
    assert_eq!(bundle.apps[2].order, 7);
}

#[test]
fn minimal_bundle_leaves_every_optional_section_empty() {
    let bundle = parse_theme(br#"{ "format_version": 1, "name": "Minimal" }"#).unwrap();
    assert_eq!(bundle.dock, Default::default());
    assert_eq!(bundle.glass, Default::default());
    assert_eq!(bundle.bar, Default::default());
    assert!(bundle.apps.is_empty());
    assert!(bundle.accent.is_none());
}

fn parse_value(value: Value) -> Result<(), ThemeError> {
    parse_theme(value.to_string().as_bytes()).map(|_| ())
}

fn app_with(source_id: &str, label: &str) -> Value {
    json!({ "format_version": 1, "name": "X", "apps": [{ "label": label, "source_id": source_id, "order": 0 }] })
}

#[test]
fn source_id_rejects_traversal_separators_and_schemes() {
    for hostile in [
        "..",
        "../evil",
        "..\\evil",
        "a/b",
        "a\\b",
        "C:",
        "C:\\x.exe",
        "a:b",
        "https://evil.example/x",
        "file:///etc/passwd",
        "\\\\server\\share",
        "-leading",
        ".leading",
        "a b",
        "a\u{0}b",
        "",
    ] {
        let error = parse_value(app_with(hostile, "Label")).expect_err(hostile);
        assert_eq!(error.code(), "invalid_value", "{hostile:?}");
    }
}

#[test]
fn name_rejects_traversal_separators_and_control_characters() {
    for hostile in ["..", "../x", "..\\x", "a/b", "a\\b", "C:x", ".hidden", " leading", "tab\tname", "nul\u{0}", ""] {
        let error = parse_value(json!({ "format_version": 1, "name": hostile })).expect_err(hostile);
        assert_eq!(error.code(), "invalid_value", "{hostile:?}");
    }
}

#[test]
fn label_rejects_paths_markup_and_control_characters() {
    for hostile in ["a/b", "a\\b", "<b>", "x>", "line\nbreak", "tab\there", "nul\u{0}", "del\u{7f}", ""] {
        let error = parse_value(app_with("a", hostile)).expect_err(hostile);
        assert_eq!(error.code(), "invalid_value", "{hostile:?}");
    }
}

#[test]
fn length_limits_are_counted_in_characters() {
    assert!(parse_value(app_with("a", &"é".repeat(64))).is_ok());
    assert!(parse_value(app_with("a", &"é".repeat(65))).is_err());
    assert!(parse_value(app_with(&"a".repeat(128), "L")).is_ok());
    assert!(parse_value(app_with(&"a".repeat(129), "L")).is_err());
    assert!(parse_value(json!({ "format_version": 1, "name": "a".repeat(48) })).is_ok());
    assert!(parse_value(json!({ "format_version": 1, "name": "a".repeat(49) })).is_err());
}

#[test]
fn apps_limit_allows_exactly_the_maximum() {
    let at_limit: Vec<Value> = (0..MAX_APPS).map(minimal_app).collect();
    assert!(parse_value(json!({ "format_version": 1, "name": "X", "apps": at_limit })).is_ok());
    let over_limit: Vec<Value> = (0..=MAX_APPS).map(minimal_app).collect();
    let error = parse_value(json!({ "format_version": 1, "name": "X", "apps": over_limit })).unwrap_err();
    assert_eq!(error, ThemeError::TooManyApps);
}

#[test]
fn parse_rejects_oversized_input_before_parsing() {
    let bytes = vec![b' '; MAX_THEME_FILE_BYTES as usize + 1];
    assert_eq!(parse_theme(&bytes).unwrap_err(), ThemeError::FileTooLarge);
}

#[test]
fn file_size_is_limited_while_reading_not_only_by_metadata() {
    let temp = TempDir::new();
    let mut content = String::from("{ \"format_version\": 1, \"name\": \"X\" }");
    content.push_str(&" ".repeat(MAX_THEME_FILE_BYTES as usize));
    fs::write(temp.0.join("theme.json"), content).unwrap();
    assert_eq!(read_theme_dir(&temp.0).unwrap_err(), ThemeError::FileTooLarge);
}

#[test]
fn file_exactly_at_the_limit_is_accepted() {
    let temp = TempDir::new();
    let head = "{ \"format_version\": 1, \"name\": \"X\" }";
    let content = format!("{head}{}", " ".repeat(MAX_THEME_FILE_BYTES as usize - head.len()));
    assert_eq!(content.len() as u64, MAX_THEME_FILE_BYTES);
    fs::write(temp.0.join("theme.json"), content).unwrap();
    assert!(read_theme_dir(&temp.0).is_ok());
}

#[test]
fn directory_reading_rejects_anything_but_theme_json() {
    let temp = TempDir::new();
    fs::write(temp.0.join("theme.json"), r#"{ "format_version": 1, "name": "X" }"#).unwrap();
    for name in ["theme.json.bak", "theme.json.txt", "icon.png", ".hidden", "icons"] {
        let extra = temp.0.join(name);
        fs::write(&extra, "x").unwrap();
        let error = read_theme_dir(&temp.0).unwrap_err();
        assert_eq!(error.code(), "unexpected_entry", "{name}");
        fs::remove_file(&extra).unwrap();
    }
    assert!(read_theme_dir(&temp.0).is_ok());
}

#[test]
fn missing_and_non_directory_roots_are_reported() {
    let temp = TempDir::new();
    assert_eq!(read_theme_dir(&temp.0.join("absent")).unwrap_err().code(), "io");
    let file = temp.0.join("file.txt");
    fs::write(&file, "x").unwrap();
    assert_eq!(read_theme_dir(&file).unwrap_err(), ThemeError::NotDirectory);
}

#[test]
fn invalid_utf8_and_bom_are_invalid_json() {
    assert_eq!(parse_theme(&[0xff, 0xfe, 0x7b]).unwrap_err(), ThemeError::InvalidJson);
    let mut with_bom = vec![0xef, 0xbb, 0xbf];
    with_bom.extend_from_slice(br#"{ "format_version": 1, "name": "X" }"#);
    assert_eq!(parse_theme(&with_bom).unwrap_err(), ThemeError::InvalidJson);
}

#[test]
fn unknown_fields_report_their_path() {
    let error = parse_value(json!({ "format_version": 1, "name": "X", "dock": { "path": "C:\\x.exe" } })).unwrap_err();
    assert_eq!(error, ThemeError::UnknownField("dock.path".into()));
    let error = parse_value(json!({
        "format_version": 1, "name": "X",
        "apps": [{ "label": "A", "source_id": "a", "order": 0, "path": "C:\\x.exe" }]
    }))
    .unwrap_err();
    assert_eq!(error, ThemeError::UnknownField("apps[0].path".into()));
}

#[test]
fn integers_accept_whole_floats_and_reject_fractions() {
    assert!(parse_value(json!({ "format_version": 1.0, "name": "X", "dock": { "icon_size": 56.0 } })).is_ok());
    assert!(parse_value(json!({ "format_version": 1, "name": "X", "dock": { "icon_size": 56.5 } })).is_err());
    assert!(parse_value(json!({ "format_version": 1, "name": "X", "dock": { "icon_size": true } })).is_err());
}

#[test]
fn numeric_boundaries_are_inclusive() {
    assert!(parse_value(json!({ "format_version": 1, "name": "X", "dock": { "icon_size": 23 } })).is_err());
    assert!(parse_value(json!({ "format_version": 1, "name": "X", "dock": { "icon_size": 24 } })).is_ok());
    assert!(parse_value(json!({ "format_version": 1, "name": "X", "dock": { "icon_size": 128 } })).is_ok());
    assert!(parse_value(json!({ "format_version": 1, "name": "X", "dock": { "icon_size": 129 } })).is_err());
    assert!(parse_value(json!({ "format_version": 1, "name": "X", "glass": { "frost": 0.29 } })).is_err());
    assert!(parse_value(json!({ "format_version": 1, "name": "X", "glass": { "frost": 1.81 } })).is_err());
}

#[test]
fn duplicate_member_names_are_rejected_at_every_depth() {
    for raw in [
        r#"{"format_version":2,"format_version":1,"name":"X"}"#,
        r#"{"format_version":1,"name":"X","dock":{"path":"C:/evil"},"dock":{}}"#,
        r#"{"format_version":1,"name":"X","format\u005fversion":1}"#,
        r#"{"format_version":1,"name":"X","apps":[{"label":"A","source_id":"a","order":0,"order":1}]}"#,
        r#"{"format_version":1,"name":"X","dock":{"icon_size":56,"icon_size":56}}"#,
    ] {
        assert_eq!(parse_theme(raw.as_bytes()).unwrap_err(), ThemeError::DuplicateKey, "{raw}");
    }
}

#[test]
fn labels_reject_every_control_and_bidi_character() {
    let forbidden: Vec<char> = ('\u{0}'..='\u{1f}')
        .chain('\u{7f}'..='\u{9f}')
        .chain(['\u{61c}', '\u{200e}', '\u{200f}', '\u{2028}', '\u{2029}'])
        .chain('\u{202a}'..='\u{202e}')
        .chain('\u{2066}'..='\u{2069}')
        .collect();
    for character in forbidden {
        let label = format!("a{character}b");
        let error = parse_value(app_with("a", &label)).expect_err("control character accepted");
        assert_eq!(error.code(), "invalid_value", "U+{:04X}", character as u32);
    }
    for allowed in ['\u{a0}', '\u{e9}', '\u{200b}', '\u{4e2d}'] {
        assert!(parse_value(app_with("a", &format!("a{allowed}b"))).is_ok(), "U+{:04X}", allowed as u32);
    }
}

#[cfg(unix)]
#[test]
fn a_symlink_swapped_in_for_theme_json_is_never_followed() {
    let temp = TempDir::new();
    let outside = TempDir::new();
    let real = outside.0.join("real.json");
    fs::write(&real, r#"{ "format_version": 1, "name": "Outside" }"#).unwrap();
    std::os::unix::fs::symlink(&real, temp.0.join("theme.json")).unwrap();
    assert_eq!(read_theme_dir(&temp.0).unwrap_err(), ThemeError::NotRegularFile);
}
