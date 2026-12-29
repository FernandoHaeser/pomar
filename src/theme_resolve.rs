use crate::launcher::{index, rank};
use pomar_core::app_map::{AppMap, InstalledApp, format_report, merge_inventories, resolve_apps};
use pomar_core::theme::read_theme_dir;
use std::path::Path;

const APP_MAP_JSON: &str = include_str!("../assets/app-map.json");

fn to_installed(apps: Vec<index::AppItem>) -> Vec<InstalledApp> {
    apps.into_iter().map(|app| InstalledApp { id: app.id, title: app.title }).collect()
}

fn installed_apps() -> Vec<InstalledApp> {
    merge_inventories(to_installed(index::scan_start_menu()), to_installed(index::load_store_apps()), rank::normalize)
}

pub fn report(folder: &Path) -> Result<String, String> {
    let bundle = read_theme_dir(folder).map_err(|error| format!("theme bundle refused: {error}"))?;
    let map = AppMap::parse(APP_MAP_JSON).map_err(|error| format!("app map unusable: {error}"))?;
    let installed = installed_apps();
    let resolved = resolve_apps(&map, &bundle.apps, &installed);
    Ok(format_report(&bundle.name, &resolved, &installed))
}
