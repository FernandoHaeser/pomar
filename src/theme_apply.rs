use crate::config::{self, AppEntry, Config};
use crate::pins::{self, PinList};
use pomar_core::app_map::{AppMap, InstalledApp, resolve_apps};
use pomar_core::theme::read_theme_dir;
use pomar_core::theme_import::{ImportPlan, ThemeSections, build_plan, overlay, utc_stamp};
use std::collections::HashMap;
use std::path::Path;

pub const APP_MAP_JSON: &str = include_str!("../assets/app-map.json");

#[derive(Clone, Debug)]
pub struct Candidate {
    pub id: String,
    pub title: String,
    pub entry: AppEntry,
}

fn section<T: serde::Serialize + serde::de::DeserializeOwned>(
    current: &T,
    patch: &serde_json::Map<String, serde_json::Value>,
    name: &str,
) -> Result<T, String> {
    let mut value = serde_json::to_value(current).map_err(|e| format!("{name} section: {e}"))?;
    overlay(&mut value, patch);
    serde_json::from_value(value).map_err(|e| format!("{name} section: {e}"))
}

pub fn apply_sections(config: &mut Config, sections: &ThemeSections) -> Result<(), String> {
    config.dock = section(&config.dock, &sections.dock, "dock")?.sanitized();
    config.glass = section(&config.glass, &sections.glass, "glass")?.sanitized();
    config.bar = section(&config.bar, &sections.bar, "bar")?.sanitized();
    Ok(())
}

pub fn build_pins(current: &Config, plan: &ImportPlan, candidates: &[Candidate]) -> PinList {
    let by_id: HashMap<&str, &Candidate> =
        candidates.iter().map(|candidate| (candidate.id.as_str(), candidate)).collect();
    let mut list = PinList { apps: Vec::new(), order: Vec::new(), unpinned: current.unpinned.clone() };
    for matched in &plan.matched {
        if let Some(candidate) = by_id.get(matched.target_id.as_str()) {
            pins::pin(&mut list, candidate.entry.clone());
        }
    }
    list.order = list.apps.iter().map(pins::entry_key).collect();
    list
}

pub fn plan_for(folder: &Path, candidates: &[Candidate]) -> Result<ImportPlan, String> {
    let bundle = read_theme_dir(folder).map_err(|error| format!("theme bundle refused: {error}"))?;
    let map = AppMap::parse(APP_MAP_JSON).map_err(|error| format!("app map unusable: {error}"))?;
    let installed: Vec<InstalledApp> = candidates
        .iter()
        .map(|candidate| InstalledApp { id: candidate.id.clone(), title: candidate.title.clone() })
        .collect();
    let resolved = resolve_apps(&map, &bundle.apps, &installed);
    Ok(build_plan(&bundle, &resolved, &installed))
}

type Members = serde_json::Map<String, serde_json::Value>;

fn chosen_members<T: serde::Serialize>(typed: &T, wanted: &Members) -> Members {
    let value = serde_json::to_value(typed).unwrap_or_default();
    wanted.keys().filter_map(|key| value.get(key).map(|member| (key.clone(), member.clone()))).collect()
}

pub struct Prepared {
    plan: ImportPlan,
    original: Option<String>,
    dock: Members,
    glass: Members,
    bar: Members,
    pins: Option<PinList>,
}

impl Prepared {
    pub fn report(&self) -> &str {
        &self.plan.report
    }
}

pub fn prepare(folder: &Path, config_path: &Path, candidates: &[Candidate]) -> Result<Prepared, String> {
    let plan = plan_for(folder, candidates)?;
    let (current, original) = config::load_for_import(config_path)?;
    let mut updated = current.clone();
    apply_sections(&mut updated, &plan.sections)?;
    let pins = (!plan.matched.is_empty()).then(|| build_pins(&current, &plan, candidates));
    Ok(Prepared {
        dock: chosen_members(&updated.dock, &plan.sections.dock),
        glass: chosen_members(&updated.glass, &plan.sections.glass),
        bar: chosen_members(&updated.bar, &plan.sections.bar),
        plan,
        original,
        pins,
    })
}

pub fn commit(prepared: &Prepared, config_path: &Path, now_unix_seconds: u64) -> Result<String, String> {
    let stamp = utc_stamp(now_unix_seconds);
    let write = config::ThemeWrite {
        expected_original: prepared.original.as_deref(),
        dock: &prepared.dock,
        glass: &prepared.glass,
        bar: &prepared.bar,
        pins: prepared.pins.as_ref(),
        stamp: &stamp,
        slug: &prepared.plan.slug,
    };
    let snapshot = config::save_theme_import(config_path, &write)
        .map_err(|error| format!("import failed, nothing was applied: {error}"))?;
    let mut lines = vec![prepared.plan.report.clone(), format!("applied to {}", config_path.display())];
    match snapshot {
        Some(path) => {
            lines.push(format!("snapshot of the previous config: {}", path.display()));
            lines.push(format!("restore: copy {} over {}", path.display(), config_path.display()));
        }
        None => lines.push("there was no previous config, so no snapshot was needed".to_string()),
    }
    Ok(lines.join("\n"))
}

pub fn import(
    folder: &Path,
    config_path: &Path,
    dry_run: bool,
    candidates: &[Candidate],
    now_unix_seconds: u64,
) -> Result<String, String> {
    let prepared = prepare(folder, config_path, candidates)?;
    if dry_run {
        return Ok(format!("{}\ndry run: no file was changed", prepared.report()));
    }
    commit(&prepared, config_path, now_unix_seconds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            static COUNTER: AtomicU32 = AtomicU32::new(0);
            let path = std::env::temp_dir().join(format!(
                "pomar-import-{}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::SeqCst)
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Scratch(path)
        }

        fn config(&self) -> PathBuf {
            self.0.join("config.json")
        }

        fn bundle(&self, theme_json: &str) -> PathBuf {
            let folder = self.0.join("bundle");
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("theme.json"), theme_json).unwrap();
            folder
        }

        fn files(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(&self.0)
                .unwrap()
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .filter(|name| name != "bundle")
                .collect();
            names.sort();
            names
        }

        fn snapshots(&self) -> Vec<PathBuf> {
            self.files()
                .into_iter()
                .filter(|name| name.starts_with("config.import-"))
                .map(|name| self.0.join(name))
                .collect()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const NOW: u64 = 1_798_545_600;

    const THEME: &str = r#"{
      "format_version": 1,
      "name": "Sample Dock",
      "dock": { "icon_size": 72, "max_scale": 1.8, "position": "left", "magnify": false },
      "glass": { "quality": "high", "blur": 20 },
      "bar": { "height": 30, "opacity": 0.5 },
      "apps": [
        { "label": "Finder", "source_id": "com.apple.finder", "order": 0 },
        { "label": "Notes", "source_id": "com.apple.Notes", "order": 1 },
        { "label": "Launchpad", "source_id": "com.apple.launchpad.launcher", "order": 2 }
      ]
    }"#;

    fn candidate(id: &str, title: &str, path: &str) -> Candidate {
        Candidate {
            id: id.into(),
            title: title.into(),
            entry: AppEntry { name: Some(title.into()), path: path.into(), args: None, aumid: None },
        }
    }

    fn installed() -> Vec<Candidate> {
        vec![
            candidate("app:fileexplorer", "File Explorer", "C:\\Windows\\explorer.exe"),
            candidate("app:stickynotes", "Sticky Notes", "C:\\Pinned\\Sticky Notes.lnk"),
        ]
    }

    fn seed_config(scratch: &Scratch) -> String {
        let mut config = Config::default();
        config.dock.icon_size = 40;
        config.hide_windows_taskbar = false;
        let mut root = serde_json::to_value(&config).unwrap();
        root["custom"] = serde_json::json!(7);
        let text = serde_json::to_string_pretty(&root).unwrap();
        fs::write(scratch.config(), &text).unwrap();
        text
    }

    fn hash(path: &Path) -> Vec<u8> {
        fs::read(path).unwrap()
    }

    #[test]
    fn dry_run_prints_the_plan_and_changes_no_file() {
        let scratch = Scratch::new();
        seed_config(&scratch);
        let folder = scratch.bundle(THEME);
        let before = hash(&scratch.config());
        let files_before = scratch.files();
        let text = import(&folder, &scratch.config(), true, &installed(), NOW).unwrap();
        assert_eq!(hash(&scratch.config()), before);
        assert_eq!(scratch.files(), files_before);
        assert!(text.contains("\"icon_size\":72"));
        assert!(text.contains("Finder (com.apple.finder) -> File Explorer [table]"));
        assert!(text.contains("Notes (com.apple.Notes) -> Sticky Notes [table]"));
        assert!(text.contains("Launchpad (com.apple.launchpad.launcher) -> skipped: no_equivalent"));
        assert!(text.contains("dry run: no file was changed"));
    }

    #[test]
    fn dry_run_does_not_create_the_config_or_its_folder() {
        let scratch = Scratch::new();
        let folder = scratch.bundle(THEME);
        let config = scratch.0.join("missing").join("config.json");
        import(&folder, &config, true, &installed(), NOW).unwrap();
        assert!(!config.exists());
        assert!(!scratch.0.join("missing").exists());
    }

    #[test]
    fn dry_run_does_not_migrate_a_legacy_config_on_disk() {
        let scratch = Scratch::new();
        fs::write(scratch.config(), r#"{"dock":{"reserve_work_area":true}}"#).unwrap();
        let before = hash(&scratch.config());
        import(&scratch.bundle(THEME), &scratch.config(), true, &installed(), NOW).unwrap();
        assert_eq!(hash(&scratch.config()), before);
        assert!(!scratch.config().with_extension("json.bak").exists());
    }

    #[test]
    fn import_writes_sanitized_values_apps_order_and_keeps_unknown_keys() {
        let scratch = Scratch::new();
        seed_config(&scratch);
        let text = import(&scratch.bundle(THEME), &scratch.config(), false, &installed(), NOW).unwrap();
        let saved = config::load(&scratch.config()).unwrap();
        assert_eq!(saved.dock.icon_size, 72);
        assert_eq!(saved.dock.max_scale, 1.8);
        assert_eq!(saved.dock.position, "left");
        assert!(!saved.dock.magnify);
        assert_eq!(saved.glass.quality, "high");
        assert_eq!(saved.glass.blur, 20.0);
        assert_eq!(saved.bar.height, 30);
        assert_eq!(saved.bar.opacity, 0.5);
        assert_eq!(saved.apps.len(), 2);
        assert_eq!(saved.apps[0].path, "C:\\Windows\\explorer.exe");
        assert_eq!(saved.apps[1].path, "C:\\Pinned\\Sticky Notes.lnk");
        assert_eq!(saved.pinned_order, ["c:\\windows\\explorer.exe", "c:\\pinned\\sticky notes.lnk"]);
        assert!(!saved.hide_windows_taskbar);
        let raw: serde_json::Value = serde_json::from_str(&fs::read_to_string(scratch.config()).unwrap()).unwrap();
        assert_eq!(raw["custom"], 7);
        assert!(text.contains("snapshot of the previous config:"));
        assert!(text.contains("restore: copy"));
    }

    #[test]
    fn import_keeps_a_snapshot_of_the_previous_config_and_the_bak() {
        let scratch = Scratch::new();
        let original = seed_config(&scratch);
        import(&scratch.bundle(THEME), &scratch.config(), false, &installed(), NOW).unwrap();
        let snapshots = scratch.snapshots();
        assert_eq!(snapshots.len(), 1);
        let name = snapshots[0].file_name().unwrap().to_string_lossy().to_string();
        assert_eq!(name, "config.import-20261229T120000Z-sample-dock.json");
        assert_eq!(fs::read_to_string(&snapshots[0]).unwrap(), original);
        assert_eq!(fs::read_to_string(scratch.config().with_extension("json.bak")).unwrap(), original);
    }

    #[test]
    fn copying_the_snapshot_back_restores_the_previous_config() {
        let scratch = Scratch::new();
        let original = seed_config(&scratch);
        import(&scratch.bundle(THEME), &scratch.config(), false, &installed(), NOW).unwrap();
        assert_ne!(fs::read_to_string(scratch.config()).unwrap(), original);
        fs::copy(&scratch.snapshots()[0], scratch.config()).unwrap();
        assert_eq!(fs::read_to_string(scratch.config()).unwrap(), original);
        assert_eq!(config::load(&scratch.config()).unwrap().dock.icon_size, 40);
    }

    #[test]
    fn every_import_gets_its_own_snapshot_even_in_the_same_second() {
        let scratch = Scratch::new();
        seed_config(&scratch);
        let folder = scratch.bundle(THEME);
        import(&folder, &scratch.config(), false, &installed(), NOW).unwrap();
        let after_first = fs::read_to_string(scratch.config()).unwrap();
        let first_snapshot = scratch.snapshots()[0].clone();
        let first_snapshot_text = fs::read_to_string(&first_snapshot).unwrap();
        import(&folder, &scratch.config(), false, &installed(), NOW).unwrap();
        let snapshots = scratch.snapshots();
        assert_eq!(snapshots.len(), 2);
        assert_eq!(fs::read_to_string(&first_snapshot).unwrap(), first_snapshot_text);
        let second = snapshots.iter().find(|path| **path != first_snapshot).unwrap();
        assert_eq!(fs::read_to_string(second).unwrap(), after_first);
    }

    #[test]
    fn importing_the_same_bundle_twice_gives_the_same_config() {
        let scratch = Scratch::new();
        seed_config(&scratch);
        let folder = scratch.bundle(THEME);
        import(&folder, &scratch.config(), false, &installed(), NOW).unwrap();
        let once_bytes = hash(&scratch.config());
        let once = config::load(&scratch.config()).unwrap();
        import(&folder, &scratch.config(), false, &installed(), NOW + 5).unwrap();
        assert_eq!(hash(&scratch.config()), once_bytes);
        assert_eq!(config::load(&scratch.config()).unwrap(), once);
    }

    #[test]
    fn a_missing_config_is_created_without_a_snapshot() {
        let scratch = Scratch::new();
        let text = import(&scratch.bundle(THEME), &scratch.config(), false, &installed(), NOW).unwrap();
        assert!(scratch.snapshots().is_empty());
        assert_eq!(config::load(&scratch.config()).unwrap().dock.icon_size, 72);
        assert!(text.contains("no previous config"));
    }

    #[test]
    fn out_of_range_values_never_reach_the_file_and_the_bundle_is_refused_first() {
        let scratch = Scratch::new();
        let original = seed_config(&scratch);
        let folder = scratch.bundle(r#"{"format_version":1,"name":"X","dock":{"icon_size":9999},"apps":[]}"#);
        let error = import(&folder, &scratch.config(), false, &installed(), NOW).unwrap_err();
        assert!(error.starts_with("theme bundle refused:"), "{error}");
        assert_eq!(fs::read_to_string(scratch.config()).unwrap(), original);
        assert!(scratch.snapshots().is_empty());
    }

    #[test]
    fn a_path_field_is_refused_with_a_message_before_any_write() {
        let scratch = Scratch::new();
        let original = seed_config(&scratch);
        let folder = scratch.bundle(
            r#"{"format_version":1,"name":"X","apps":[{"label":"A","source_id":"a.b","order":0,"path":"C:\\evil.exe"}]}"#,
        );
        for dry_run in [true, false] {
            let error = import(&folder, &scratch.config(), dry_run, &installed(), NOW).unwrap_err();
            assert!(error.starts_with("theme bundle refused:"), "{error}");
            assert!(error.contains("not allowed"), "{error}");
            assert!(error.contains("path"), "{error}");
        }
        assert_eq!(fs::read_to_string(scratch.config()).unwrap(), original);
        assert_eq!(scratch.files(), ["config.json"]);
    }

    #[test]
    fn extra_files_and_oversize_theme_files_are_refused_before_any_write() {
        let scratch = Scratch::new();
        let original = seed_config(&scratch);
        let folder = scratch.bundle(THEME);
        fs::write(folder.join("icon.png"), b"x").unwrap();
        let error = import(&folder, &scratch.config(), false, &installed(), NOW).unwrap_err();
        assert!(error.starts_with("theme bundle refused:"), "{error}");
        let huge = format!("{{\"format_version\":1,\"name\":\"X\"}}{}", " ".repeat(70_000));
        let folder = scratch.bundle(&huge);
        let error = import(&folder, &scratch.config(), false, &installed(), NOW).unwrap_err();
        assert!(error.contains("larger than"), "{error}");
        assert_eq!(fs::read_to_string(scratch.config()).unwrap(), original);
        assert_eq!(scratch.files(), ["config.json"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_theme_file_is_refused_before_any_write() {
        let scratch = Scratch::new();
        let original = seed_config(&scratch);
        let real = scratch.0.join("real-theme.json");
        fs::write(&real, THEME).unwrap();
        let folder = scratch.0.join("bundle");
        fs::create_dir_all(&folder).unwrap();
        std::os::unix::fs::symlink(&real, folder.join("theme.json")).unwrap();
        let error = import(&folder, &scratch.config(), false, &installed(), NOW).unwrap_err();
        assert!(error.starts_with("theme bundle refused:"), "{error}");
        assert_eq!(fs::read_to_string(scratch.config()).unwrap(), original);
        assert_eq!(scratch.files(), ["config.json", "real-theme.json"]);
    }

    #[test]
    fn an_invalid_current_config_is_never_overwritten() {
        let scratch = Scratch::new();
        fs::write(scratch.config(), "{ broken").unwrap();
        let error = import(&scratch.bundle(THEME), &scratch.config(), false, &installed(), NOW).unwrap_err();
        assert!(error.contains("parse"), "{error}");
        assert_eq!(fs::read_to_string(scratch.config()).unwrap(), "{ broken");
        assert!(scratch.snapshots().is_empty());
    }

    #[test]
    fn nothing_matched_leaves_the_dock_apps_alone() {
        let scratch = Scratch::new();
        seed_config(&scratch);
        let before = config::load(&scratch.config()).unwrap();
        import(&scratch.bundle(THEME), &scratch.config(), false, &[], NOW).unwrap();
        let after = config::load(&scratch.config()).unwrap();
        assert_eq!(after.apps, before.apps);
        assert_eq!(after.pinned_order, before.pinned_order);
        assert_eq!(after.dock.icon_size, 72);
    }

    #[test]
    fn imported_apps_are_unhidden_and_the_rest_of_the_hidden_list_stays() {
        let scratch = Scratch::new();
        let seed =
            Config { unpinned: vec!["c:\\windows\\explorer.exe".into(), "c:\\other.exe".into()], ..Config::default() };
        fs::write(scratch.config(), serde_json::to_string(&seed).unwrap()).unwrap();
        import(&scratch.bundle(THEME), &scratch.config(), false, &installed(), NOW).unwrap();
        assert_eq!(config::load(&scratch.config()).unwrap().unpinned, ["c:\\other.exe"]);
    }

    #[test]
    fn a_theme_name_cannot_steer_the_snapshot_out_of_the_config_folder() {
        let scratch = Scratch::new();
        seed_config(&scratch);
        let folder = scratch.bundle(r#"{"format_version":1,"name":"a..b","bar":{"height":30}}"#);
        import(&folder, &scratch.config(), false, &installed(), NOW).unwrap();
        let snapshots = scratch.snapshots();
        assert_eq!(snapshots.len(), 1);
        assert_eq!(snapshots[0].parent().unwrap(), scratch.0);
        assert!(snapshots[0].file_name().unwrap().to_string_lossy().ends_with("-a-b.json"));
    }

    fn edit_config(scratch: &Scratch, change: impl FnOnce(&mut serde_json::Value)) {
        let mut root: serde_json::Value = serde_json::from_str(&fs::read_to_string(scratch.config()).unwrap()).unwrap();
        change(&mut root);
        fs::write(scratch.config(), serde_json::to_string_pretty(&root).unwrap()).unwrap();
    }

    #[test]
    fn an_edit_between_plan_and_save_is_detected_and_never_reverted() {
        let scratch = Scratch::new();
        seed_config(&scratch);
        let folder = scratch.bundle(THEME);
        let prepared = prepare(&folder, &scratch.config(), &installed()).unwrap();
        edit_config(&scratch, |root| {
            root["dock"]["margin"] = serde_json::json!(77);
            root["unpinned"] = serde_json::json!(["c:\\hidden-by-the-user.exe"]);
        });
        let edited = fs::read_to_string(scratch.config()).unwrap();
        let error = commit(&prepared, &scratch.config(), NOW).unwrap_err();
        assert!(error.contains("changed while the import was being prepared"), "{error}");
        assert_eq!(fs::read_to_string(scratch.config()).unwrap(), edited);
        assert!(scratch.snapshots().is_empty());
        assert!(!scratch.config().with_extension("json.bak").exists());
    }

    #[test]
    fn running_the_import_again_after_the_edit_keeps_the_edit() {
        let scratch = Scratch::new();
        seed_config(&scratch);
        let folder = scratch.bundle(THEME);
        let prepared = prepare(&folder, &scratch.config(), &installed()).unwrap();
        edit_config(&scratch, |root| {
            root["dock"]["margin"] = serde_json::json!(77);
            root["unpinned"] = serde_json::json!(["c:\\hidden-by-the-user.exe"]);
        });
        assert!(commit(&prepared, &scratch.config(), NOW).is_err());
        import(&folder, &scratch.config(), false, &installed(), NOW).unwrap();
        let saved = config::load(&scratch.config()).unwrap();
        assert_eq!(saved.dock.margin, 77);
        assert_eq!(saved.unpinned, ["c:\\hidden-by-the-user.exe"]);
        assert_eq!(saved.dock.icon_size, 72);
    }

    #[test]
    fn a_config_created_between_plan_and_save_is_not_overwritten() {
        let scratch = Scratch::new();
        let folder = scratch.bundle(THEME);
        let prepared = prepare(&folder, &scratch.config(), &installed()).unwrap();
        fs::write(scratch.config(), r#"{"language":"pt"}"#).unwrap();
        assert!(commit(&prepared, &scratch.config(), NOW).is_err());
        assert_eq!(fs::read_to_string(scratch.config()).unwrap(), r#"{"language":"pt"}"#);
    }

    #[test]
    fn unknown_members_inside_sections_survive_and_only_bundle_fields_change() {
        let scratch = Scratch::new();
        fs::write(
            scratch.config(),
            serde_json::json!({
                "dock": { "icon_size": 40, "margin": 33, "future_flag": true, "nested": { "keep": [1, 2] } },
                "glass": { "blur": 9.0, "experimental": "x" },
                "bar": { "height": 26, "extra": { "deep": 1 } },
                "custom": 7
            })
            .to_string(),
        )
        .unwrap();
        let folder =
            scratch.bundle(r#"{"format_version":1,"name":"Small","dock":{"icon_size":64},"bar":{"opacity":0.5}}"#);
        import(&folder, &scratch.config(), false, &installed(), NOW).unwrap();
        let raw: serde_json::Value = serde_json::from_str(&fs::read_to_string(scratch.config()).unwrap()).unwrap();
        assert_eq!(raw["dock"]["icon_size"], 64);
        assert_eq!(raw["dock"]["margin"], 33);
        assert_eq!(raw["dock"]["future_flag"], true);
        assert_eq!(raw["dock"]["nested"]["keep"], serde_json::json!([1, 2]));
        assert_eq!(raw["glass"], serde_json::json!({ "blur": 9.0, "experimental": "x" }));
        assert_eq!(raw["bar"]["height"], 26);
        assert_eq!(raw["bar"]["opacity"], 0.5);
        assert_eq!(raw["bar"]["extra"]["deep"], 1);
        assert_eq!(raw["custom"], 7);
    }

    #[test]
    fn a_section_the_bundle_does_not_touch_is_not_created() {
        let scratch = Scratch::new();
        fs::write(scratch.config(), r#"{"custom":1}"#).unwrap();
        let folder = scratch.bundle(r#"{"format_version":1,"name":"Bar only","bar":{"height":30}}"#);
        import(&folder, &scratch.config(), false, &[], NOW).unwrap();
        let raw: serde_json::Value = serde_json::from_str(&fs::read_to_string(scratch.config()).unwrap()).unwrap();
        assert!(raw.get("dock").is_none() && raw.get("glass").is_none() && raw.get("apps").is_none());
        assert_eq!(raw["bar"], serde_json::json!({ "height": 30 }));
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_bundle_folder_is_refused_before_any_write() {
        let scratch = Scratch::new();
        let original = seed_config(&scratch);
        let real = scratch.bundle(THEME);
        let link = scratch.0.join("linked-bundle");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        for dry_run in [true, false] {
            let error = import(&link, &scratch.config(), dry_run, &installed(), NOW).unwrap_err();
            assert!(error.starts_with("theme bundle refused:"), "{error}");
            assert!(error.contains("symbolic link or a junction"), "{error}");
        }
        assert_eq!(fs::read_to_string(scratch.config()).unwrap(), original);
        assert!(scratch.snapshots().is_empty());
    }
}
