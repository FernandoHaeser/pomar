use crate::config::AppEntry;
use crate::launcher::{index, rank};
use crate::pins::app_folder_path;
use crate::theme_apply::{APP_MAP_JSON, Candidate};
use pomar_core::app_map::{AppMap, InstalledApp, format_report, merge_inventories, resolve_apps};
use pomar_core::theme::read_theme_dir;
use std::path::Path;

const STORE_ID_PREFIX: &str = "store:";

fn to_installed(apps: Vec<index::AppItem>) -> Vec<InstalledApp> {
    apps.into_iter().map(|app| InstalledApp { id: app.id, title: app.title }).collect()
}

fn installed_apps() -> Vec<InstalledApp> {
    merge_inventories(to_installed(index::scan_start_menu()), to_installed(index::load_store_apps()), rank::normalize)
}

fn to_candidate(app: index::AppItem) -> Candidate {
    let aumid = app.id.strip_prefix(STORE_ID_PREFIX).map(str::to_string);
    let path = match &aumid {
        Some(aumid) => app_folder_path(aumid),
        None => app.launch.clone(),
    };
    Candidate {
        id: app.id,
        title: app.title.clone(),
        entry: AppEntry { name: Some(app.title), path, args: None, aumid },
    }
}

fn candidates() -> Vec<Candidate> {
    let start_menu = index::scan_start_menu();
    let known: std::collections::HashSet<String> = start_menu.iter().map(|app| rank::normalize(&app.title)).collect();
    let store = index::load_store_apps().into_iter().filter(|app| !known.contains(&rank::normalize(&app.title)));
    start_menu.into_iter().chain(store).map(to_candidate).collect()
}

pub fn report(folder: &Path) -> Result<String, String> {
    let bundle = read_theme_dir(folder).map_err(|error| format!("theme bundle refused: {error}"))?;
    let map = AppMap::parse(APP_MAP_JSON).map_err(|error| format!("app map unusable: {error}"))?;
    let installed = installed_apps();
    let resolved = resolve_apps(&map, &bundle.apps, &installed);
    Ok(format_report(&bundle.name, &resolved, &installed))
}

pub fn import(folder: &Path, config_path: &Path, dry_run: bool) -> Result<String, String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .map_err(|error| format!("system clock is before 1970: {error}"))?;
    crate::theme_apply::import(folder, config_path, dry_run, &candidates(), now)
}
