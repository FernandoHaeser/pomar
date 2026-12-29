use crate::launcher::index;
use pomar_core::app_map::{AppMap, InstalledApp, format_report, resolve_apps};
use pomar_core::theme::read_theme_dir;
use std::path::Path;

const APP_MAP_JSON: &str = include_str!("../assets/app-map.json");

fn installed_apps() -> Vec<InstalledApp> {
    let mut apps = index::scan_start_menu();
    apps.extend(index::load_store_apps());
    apps.into_iter().map(|app| InstalledApp { id: app.id, title: app.title }).collect()
}

pub fn report(folder: &Path) -> String {
    let bundle = match read_theme_dir(folder) {
        Ok(bundle) => bundle,
        Err(error) => return format!("theme bundle refused: {error}"),
    };
    let map = match AppMap::parse(APP_MAP_JSON) {
        Ok(map) => map,
        Err(error) => return format!("app map unusable: {error}"),
    };
    let installed = installed_apps();
    let resolved = resolve_apps(&map, &bundle.apps, &installed);
    format_report(&bundle.name, &resolved, &installed)
}
