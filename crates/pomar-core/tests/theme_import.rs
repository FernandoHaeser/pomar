use pomar_core::app_map::{AppMap, InstalledApp, resolve_apps};
use pomar_core::theme::parse_theme;
use pomar_core::theme_import::{
    FALLBACK_SLUG, MAX_SLUG_CHARS, build_plan, create_snapshot, folder_slug, overlay, snapshot_path, theme_sections,
    utc_stamp,
};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "pomar-import-test-{}-{}",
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

fn is_plain_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= MAX_SLUG_CHARS
        && slug.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && !slug.starts_with('-')
        && !slug.ends_with('-')
}

#[test]
fn slug_never_contains_separators_dots_or_drive_letters() {
    let hostile = [
        "../../etc/passwd",
        "..\\..\\Windows",
        "C:\\Windows\\System32",
        "/etc/shadow",
        "\\\\server\\share",
        "..",
        ".",
        "a/../b",
        "name with spaces",
        "CON",
        "trailing. ",
        "\u{202e}rtl",
        "caf\u{e9}",
    ];
    for name in hostile {
        let slug = folder_slug(name);
        assert!(is_plain_slug(&slug), "{name:?} -> {slug:?}");
        assert!(!slug.contains(['/', '\\', '.', ':', ' ']), "{name:?} -> {slug:?}");
    }
}

#[test]
fn slug_falls_back_when_nothing_usable_is_left() {
    assert_eq!(folder_slug(""), FALLBACK_SLUG);
    assert_eq!(folder_slug("..."), FALLBACK_SLUG);
    assert_eq!(folder_slug("../.."), FALLBACK_SLUG);
    assert_eq!(folder_slug("///"), FALLBACK_SLUG);
}

#[test]
fn slug_is_stable_lowercase_and_bounded() {
    assert_eq!(folder_slug("My Dock_2.0"), "my-dock_2-0");
    assert_eq!(folder_slug("My Dock_2.0"), folder_slug("My Dock_2.0"));
    assert_eq!(folder_slug("a/../b"), "a-b");
    let long = folder_slug(&"x".repeat(500));
    assert_eq!(long.len(), MAX_SLUG_CHARS);
}

#[test]
fn stamp_formats_known_instants() {
    assert_eq!(utc_stamp(0), "19700101T000000Z");
    assert_eq!(utc_stamp(951_782_400), "20000229T000000Z");
    assert_eq!(utc_stamp(1_798_545_600), "20261229T120000Z");
    assert_eq!(utc_stamp(1_798_545_600 + 3_661), "20261229T130101Z");
    assert_eq!(utc_stamp(4_102_444_799), "20991231T235959Z");
}

#[test]
fn snapshot_path_stays_next_to_the_config_whatever_the_theme_name() {
    let config = Path::new("/data/Pomar/config.json");
    for name in ["../../x", "/abs/path", "C:\\x", "..", "ok"] {
        let path = snapshot_path(config, "20261229T120000Z", &folder_slug(name), 0);
        assert_eq!(path.parent(), config.parent(), "{name:?} -> {path:?}");
        assert!(!path.file_name().unwrap().to_string_lossy().contains(['/', '\\']));
    }
    let first = snapshot_path(config, "20261229T120000Z", "ok", 0);
    assert_eq!(first, Path::new("/data/Pomar/config.import-20261229T120000Z-ok.json"));
    let again = snapshot_path(config, "20261229T120000Z", "ok", 2);
    assert_eq!(again, Path::new("/data/Pomar/config.import-20261229T120000Z-ok-2.json"));
}

#[test]
fn snapshot_keeps_the_exact_bytes_and_is_never_overwritten() {
    let temp = TempDir::new();
    let config = temp.0.join("config.json");
    let first = create_snapshot(&config, "{\"v\": 1}\n", "20261229T120000Z", "ok").unwrap();
    let second = create_snapshot(&config, "{\"v\": 2}", "20261229T120000Z", "ok").unwrap();
    let third = create_snapshot(&config, "{\"v\": 3}", "20261229T120000Z", "ok").unwrap();
    assert_ne!(first, second);
    assert_ne!(second, third);
    assert_eq!(fs::read_to_string(&first).unwrap(), "{\"v\": 1}\n");
    assert_eq!(fs::read_to_string(&second).unwrap(), "{\"v\": 2}");
    assert_eq!(fs::read_to_string(&third).unwrap(), "{\"v\": 3}");
}

#[cfg(unix)]
#[test]
fn snapshot_never_follows_a_planted_link() {
    let temp = TempDir::new();
    let config = temp.0.join("config.json");
    let victim = temp.0.join("victim.txt");
    fs::write(&victim, "keep").unwrap();
    std::os::unix::fs::symlink(&victim, snapshot_path(&config, "20261229T120000Z", "ok", 0)).unwrap();
    let created = create_snapshot(&config, "new", "20261229T120000Z", "ok").unwrap();
    assert_eq!(fs::read_to_string(&victim).unwrap(), "keep");
    assert_eq!(fs::read_to_string(created).unwrap(), "new");
}

const THEME: &str = r#"{
  "format_version": 1,
  "name": "Sample Dock",
  "dock": { "icon_size": 64, "max_scale": 1.8, "position": "left", "magnify": false },
  "glass": { "quality": "high", "blur": 20 },
  "bar": { "height": 30, "opacity": 0.5 },
  "apps": [
    { "label": "Finder", "source_id": "com.apple.finder", "order": 0 },
    { "label": "Notes", "source_id": "com.apple.Notes", "order": 1 },
    { "label": "Launchpad", "source_id": "com.apple.launchpad", "order": 2 }
  ]
}"#;

const MAP: &str = r#"{
  "format_version": 1,
  "apps": [
    { "source_id": "com.apple.finder", "windows_names": ["File Explorer"] },
    { "source_id": "com.apple.Notes", "windows_names": ["Sticky Notes"] },
    { "source_id": "com.apple.launchpad", "windows_names": [] }
  ]
}"#;

#[test]
fn sections_carry_only_the_fields_the_bundle_sets() {
    let bundle = parse_theme(THEME.as_bytes()).unwrap();
    let sections = theme_sections(&bundle);
    assert_eq!(
        serde_json::Value::Object(sections.dock.clone()),
        json!({ "icon_size": 64, "max_scale": 1.8, "position": "left", "magnify": false })
    );
    assert_eq!(serde_json::Value::Object(sections.glass.clone()), json!({ "quality": "high", "blur": 20.0 }));
    assert_eq!(serde_json::Value::Object(sections.bar.clone()), json!({ "height": 30, "opacity": 0.5 }));
}

#[test]
fn overlay_replaces_only_the_given_keys() {
    let mut target = json!({ "icon_size": 56, "margin": 10 });
    overlay(&mut target, json!({ "icon_size": 64 }).as_object().unwrap());
    assert_eq!(target, json!({ "icon_size": 64, "margin": 10 }));
}

#[test]
fn plan_lists_mapped_and_skipped_apps_with_the_reason_and_the_values() {
    let bundle = parse_theme(THEME.as_bytes()).unwrap();
    let map = AppMap::parse(MAP).unwrap();
    let installed = vec![InstalledApp { id: "app:fileexplorer".into(), title: "File Explorer".into() }];
    let resolved = resolve_apps(&map, &bundle.apps, &installed);
    let plan = build_plan(&bundle, &resolved, &installed);
    assert_eq!(plan.slug, "sample-dock");
    assert_eq!(plan.matched.len(), 1);
    assert_eq!(plan.matched[0].target_id, "app:fileexplorer");
    assert!(plan.report.contains("theme: Sample Dock"));
    assert!(plan.report.contains("dock: {"));
    assert!(plan.report.contains("\"icon_size\":64"));
    assert!(plan.report.contains("glass: {"));
    assert!(plan.report.contains("bar: {"));
    assert!(plan.report.contains("Finder (com.apple.finder) -> File Explorer [table]"));
    assert!(plan.report.contains("Notes (com.apple.Notes) -> skipped: not_installed"));
    assert!(plan.report.contains("Launchpad (com.apple.launchpad) -> skipped: no_equivalent"));
    assert!(plan.report.contains("matched 1 of 3 apps (33%)"));
}

#[test]
fn plan_with_nothing_matched_says_the_dock_apps_stay() {
    let bundle = parse_theme(THEME.as_bytes()).unwrap();
    let map = AppMap::parse(MAP).unwrap();
    let resolved = resolve_apps(&map, &bundle.apps, &[]);
    let plan = build_plan(&bundle, &resolved, &[]);
    assert!(plan.matched.is_empty());
    assert!(plan.report.contains("stay as they are"));
}

#[test]
fn building_the_plan_twice_gives_the_same_plan() {
    let bundle = parse_theme(THEME.as_bytes()).unwrap();
    let map = AppMap::parse(MAP).unwrap();
    let installed = vec![InstalledApp { id: "app:fileexplorer".into(), title: "File Explorer".into() }];
    let resolved = resolve_apps(&map, &bundle.apps, &installed);
    assert_eq!(build_plan(&bundle, &resolved, &installed), build_plan(&bundle, &resolved, &installed));
}
