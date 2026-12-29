use pomar_core::app_map::{
    AppMap, AppMapError, InstalledApp, MatchKind, Resolution, SkipReason, format_report, merge_inventories,
    normalize_name, resolve_apps, summarize,
};
use pomar_core::theme::{IconSource, ThemeApp, read_theme_dir};
use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn shipped_map() -> AppMap {
    AppMap::parse(&fs::read_to_string(repo_root().join("assets/app-map.json")).unwrap()).unwrap()
}

fn map_from(entries: &str) -> AppMap {
    AppMap::parse(&format!("{{\"format_version\":1,\"apps\":[{entries}]}}")).unwrap()
}

fn app(source_id: &str, label: &str, order: u32) -> ThemeApp {
    ThemeApp { label: label.into(), source_id: source_id.into(), order, icon_source: IconSource::Exe }
}

fn installed(titles: &[&str]) -> Vec<InstalledApp> {
    titles
        .iter()
        .enumerate()
        .map(|(index, title)| InstalledApp { id: format!("app:{index}"), title: (*title).into() })
        .collect()
}

#[test]
fn shipped_table_parses_and_covers_the_required_apple_apps() {
    let map = shipped_map();
    for source_id in [
        "com.apple.finder",
        "com.apple.Safari",
        "com.apple.Notes",
        "com.apple.calculator",
        "com.apple.Terminal",
        "com.apple.systempreferences",
        "com.apple.mail",
        "com.apple.iCal",
        "com.apple.Photos",
        "com.apple.Music",
    ] {
        assert!(map.contains(source_id), "missing {source_id}");
    }
    assert!(map.len() >= 40);
}

#[test]
fn shipped_table_has_no_paths_urls_or_executables() {
    let text = fs::read_to_string(repo_root().join("assets/app-map.json")).unwrap();
    for forbidden in ["/", "\\", "://", ".exe", ".lnk", "C:"] {
        assert!(!text.contains(forbidden), "table contains {forbidden}");
    }
}

#[test]
fn table_match_wins_in_name_order_and_is_case_insensitive() {
    let map = map_from(r#"{"source_id":"com.apple.Terminal","windows_names":["Terminal","Windows PowerShell"]}"#);
    let apps = [app("COM.APPLE.TERMINAL", "Terminal", 0)];
    let installs = installed(&["Windows PowerShell", "Terminal"]);
    let resolved = resolve_apps(&map, &apps, &installs);
    assert_eq!(resolved[0].resolution, Resolution::Matched { installed: 1, via: MatchKind::Table });
}

#[test]
fn falls_back_to_the_next_name_when_the_first_is_not_installed() {
    let map = map_from(r#"{"source_id":"com.apple.TextEdit","windows_names":["Bloco de Notas","Notepad"]}"#);
    let resolved = resolve_apps(&map, &[app("com.apple.TextEdit", "TextEdit", 0)], &installed(&["Notepad"]));
    assert_eq!(resolved[0].resolution, Resolution::Matched { installed: 0, via: MatchKind::Table });
}

#[test]
fn names_ignore_case_accents_spaces_and_punctuation() {
    assert_eq!(normalize_name("  Configurações "), "configuracoes");
    assert_eq!(normalize_name("VLC media-player"), "vlcmediaplayer");
    assert_eq!(normalize_name("..."), "");
    let map = map_from(r#"{"source_id":"com.apple.systempreferences","windows_names":["Configurações"]}"#);
    let resolved =
        resolve_apps(&map, &[app("com.apple.systempreferences", "System Settings", 0)], &installed(&["CONFIGURACOES"]));
    assert!(matches!(resolved[0].resolution, Resolution::Matched { .. }));
}

#[test]
fn unknown_app_matches_by_label_name() {
    let map = map_from("");
    let resolved = resolve_apps(&map, &[app("com.example.Thing", "Thing", 0)], &installed(&["Other", "thing"]));
    assert_eq!(resolved[0].resolution, Resolution::Matched { installed: 1, via: MatchKind::Name });
}

#[test]
fn app_without_equivalent_is_skipped_with_the_reason() {
    let map = map_from(r#"{"source_id":"com.apple.launchpad.launcher","windows_names":[]}"#);
    let resolved =
        resolve_apps(&map, &[app("com.apple.launchpad.launcher", "Launchpad", 0)], &installed(&["Launchpad"]));
    assert_eq!(resolved[0].resolution, Resolution::Skipped(SkipReason::NoEquivalent));
}

#[test]
fn app_not_installed_is_skipped_with_the_reason() {
    let map = map_from(r#"{"source_id":"com.spotify.client","windows_names":["Spotify"]}"#);
    let apps = [app("com.spotify.client", "Spotify", 0), app("com.example.Missing", "Missing", 1)];
    let resolved = resolve_apps(&map, &apps, &installed(&["Calculator"]));
    assert_eq!(resolved[0].resolution, Resolution::Skipped(SkipReason::NotInstalled));
    assert_eq!(resolved[1].resolution, Resolution::Skipped(SkipReason::NotInstalled));
}

#[test]
fn table_entry_does_not_fall_back_to_the_label() {
    let map = map_from(r#"{"source_id":"com.apple.Notes","windows_names":["Sticky Notes"]}"#);
    let resolved = resolve_apps(&map, &[app("com.apple.Notes", "Notes", 0)], &installed(&["Notes"]));
    assert_eq!(resolved[0].resolution, Resolution::Skipped(SkipReason::NotInstalled));
}

#[test]
fn two_different_installed_apps_with_the_same_title_are_ambiguous() {
    let map = map_from("");
    let installs = vec![
        InstalledApp { id: "app:a".into(), title: "Code".into() },
        InstalledApp { id: "store:b".into(), title: "Code".into() },
    ];
    let resolved = resolve_apps(&map, &[app("com.example.Code", "Code", 0)], &installs);
    assert_eq!(resolved[0].resolution, Resolution::Skipped(SkipReason::Ambiguous));
    let same_id = vec![
        InstalledApp { id: "app:a".into(), title: "Code".into() },
        InstalledApp { id: "app:a".into(), title: "code".into() },
    ];
    let resolved = resolve_apps(&map, &[app("com.example.Code", "Code", 0)], &same_id);
    assert!(matches!(resolved[0].resolution, Resolution::Matched { installed: 0, .. }));
}

#[test]
fn two_mac_apps_never_claim_the_same_windows_app() {
    let map = map_from(
        r#"{"source_id":"com.apple.Safari","windows_names":["Microsoft Edge"]},
           {"source_id":"com.microsoft.edgemac","windows_names":["Microsoft Edge"]}"#,
    );
    let apps = [app("com.microsoft.edgemac", "Microsoft Edge", 1), app("com.apple.Safari", "Safari", 0)];
    let resolved = resolve_apps(&map, &apps, &installed(&["Microsoft Edge"]));
    assert_eq!(resolved[0].source_id, "com.apple.Safari");
    assert!(matches!(resolved[0].resolution, Resolution::Matched { .. }));
    assert_eq!(resolved[1].resolution, Resolution::Skipped(SkipReason::DuplicateTarget));
}

#[test]
fn bundle_labels_that_look_like_paths_never_match_anything() {
    let map = map_from("");
    let installs = installed(&["evil", "C:\\evil.exe", "Windows"]);
    for label in ["C:\\evil.exe", "..\\..\\Windows", "/etc/passwd", "evil.exe"] {
        let resolved = resolve_apps(&map, &[app("com.example.Evil", label, 0)], &installs);
        if let Resolution::Matched { installed: index, .. } = resolved[0].resolution {
            assert_eq!(normalize_name(&installs[index].title), normalize_name(label));
        }
    }
    let resolved = resolve_apps(&map, &[app("com.example.Evil", "/", 0)], &installs);
    assert_eq!(resolved[0].resolution, Resolution::Skipped(SkipReason::NotInstalled));
}

#[test]
fn results_follow_the_dock_order_and_report_the_hit_rate() {
    let map = shipped_map();
    let apps = [
        app("com.apple.systempreferences", "System Settings", 2),
        app("com.apple.finder", "Finder", 0),
        app("com.apple.apps.launcher", "Apps", 1),
        app("com.example.Missing", "Missing", 3),
    ];
    let installs = installed(&["File Explorer", "Settings"]);
    let resolved = resolve_apps(&map, &apps, &installs);
    assert_eq!(resolved.iter().map(|entry| entry.order).collect::<Vec<_>>(), [0, 1, 2, 3]);
    let summary = summarize(&resolved);
    assert_eq!((summary.matched, summary.total, summary.hit_rate_percent()), (2, 4, 50));
    let report = format_report("Sample", &resolved, &installs);
    assert!(report.contains("Finder (com.apple.finder) -> File Explorer [table]"));
    assert!(report.contains("Apps (com.apple.apps.launcher) -> skipped: no_equivalent"));
    assert!(report.contains("Missing (com.example.Missing) -> skipped: not_installed"));
    assert!(report.ends_with("matched 2 of 4 apps (50%)"));
    assert_eq!(summarize(&[]).hit_rate_percent(), 0);
}

#[test]
fn exported_fixture_bundle_resolves_against_a_windows_like_start_menu() {
    let bundle = read_theme_dir(&repo_root().join("tests/fixtures/theme-export/expected")).unwrap();
    let installs = installed(&["File Explorer", "Microsoft Edge", "Windows Terminal", "Obsidian"]);
    let resolved = resolve_apps(&shipped_map(), &bundle.apps, &installs);
    assert_eq!(summarize(&resolved).matched, 4);
}

#[test]
fn parser_rejects_malformed_tables() {
    let parse = |text: &str| AppMap::parse(text);
    assert_eq!(parse("nope"), Err(AppMapError::InvalidJson));
    assert_eq!(parse(r#"{"format_version":2,"apps":[]}"#), Err(AppMapError::UnsupportedFormatVersion));
    assert_eq!(parse(r#"{"apps":[]}"#), Err(AppMapError::MissingField("$.format_version".into())));
    assert_eq!(parse(r#"{"format_version":1}"#), Err(AppMapError::MissingField("$.apps".into())));
    assert_eq!(parse(r#"{"format_version":1,"apps":[],"extra":1}"#), Err(AppMapError::UnknownField("$.extra".into())));
    assert_eq!(
        parse(r#"{"format_version":1,"apps":[{"source_id":"a.b","windows_names":[],"path":"x"}]}"#),
        Err(AppMapError::UnknownField("$.apps[0].path".into()))
    );
    assert_eq!(
        parse(r#"{"format_version":1,"apps":[{"source_id":"a/b","windows_names":[]}]}"#),
        Err(AppMapError::InvalidValue("$.apps[0].source_id".into()))
    );
    assert_eq!(
        parse(r#"{"format_version":1,"apps":[{"source_id":"a.b","windows_names":["C:\\x.exe"]}]}"#),
        Err(AppMapError::InvalidValue("$.apps[0].windows_names".into()))
    );
    assert_eq!(
        parse(r#"{"format_version":1,"apps":[{"source_id":"a.b","windows_names":["../x"]}]}"#),
        Err(AppMapError::InvalidValue("$.apps[0].windows_names".into()))
    );
    assert_eq!(
        parse(
            r#"{"format_version":1,"apps":[{"source_id":"a.b","windows_names":[]},{"source_id":"A.B","windows_names":[]}]}"#
        ),
        Err(AppMapError::DuplicateSourceId("A.B".into()))
    );
}

fn item(id: &str, title: &str) -> InstalledApp {
    InstalledApp { id: id.into(), title: title.into() }
}

#[test]
fn store_app_with_the_same_title_as_a_shortcut_is_not_added_twice() {
    let start = vec![item("app:calculator", "Calculator"), item("app:notepad", "Notepad")];
    let store =
        vec![item("store:Microsoft.Calculator!App", "calculator"), item("store:Microsoft.Photos!App", "Photos")];
    let merged = merge_inventories(start, store, normalize_name);
    assert_eq!(
        merged.iter().map(|app| app.id.as_str()).collect::<Vec<_>>(),
        ["app:calculator", "app:notepad", "store:Microsoft.Photos!App"]
    );
    let map = map_from(r#"{"source_id":"com.apple.calculator","windows_names":["Calculator"]}"#);
    let resolved = resolve_apps(&map, &[app("com.apple.calculator", "Calculator", 0)], &merged);
    assert_eq!(resolved[0].resolution, Resolution::Matched { installed: 0, via: MatchKind::Table });
}

#[test]
fn without_merging_the_same_app_from_both_inventories_is_ambiguous() {
    let both = vec![item("app:calculator", "Calculator"), item("store:Microsoft.Calculator!App", "Calculator")];
    let map = map_from(r#"{"source_id":"com.apple.calculator","windows_names":["Calculator"]}"#);
    let resolved = resolve_apps(&map, &[app("com.apple.calculator", "Calculator", 0)], &both);
    assert_eq!(resolved[0].resolution, Resolution::Skipped(SkipReason::Ambiguous));
}

#[test]
fn merging_uses_the_given_key_so_callers_keep_their_own_title_rules() {
    let start = vec![item("app:a", "Visual Studio Code")];
    let store = vec![item("store:b", "Visual-Studio-Code")];
    assert_eq!(merge_inventories(start.clone(), store.clone(), normalize_name).len(), 1);
    assert_eq!(merge_inventories(start, store, |title| title.to_lowercase()).len(), 2);
}
