use super::rank::normalize;
use crate::icons;
use std::collections::{HashMap, HashSet};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_FILES: usize = 80_000;
const MAX_DEPTH: usize = 5;
const SKIPPED_DIRECTORIES: [&str; 8] =
    ["node_modules", "target", "$recycle.bin", "appdata", "__pycache__", "venv", "site-packages", "bin"];

#[derive(Clone, Debug)]
pub struct AppItem {
    pub id: String,
    pub title: String,
    pub launch: String,
    pub icon_source: String,
    pub store: bool,
}

#[derive(Clone, Debug)]
pub struct FileItem {
    pub name: String,
    pub lower: String,
    pub path: String,
    pub dir: bool,
}

#[derive(Default)]
pub struct Index {
    pub apps: Vec<AppItem>,
    pub files: Vec<FileItem>,
    pub apps_ready: bool,
    pub files_ready: bool,
    pub store_loaded_at: Option<Instant>,
    pub apps_loaded_at: Option<Instant>,
    pub files_loaded_at: Option<Instant>,
}

pub type SharedIndex = Arc<RwLock<Index>>;
pub type IconCache = Arc<Mutex<HashMap<String, Option<String>>>>;

pub fn cached_icon(cache: &IconCache, source: &str) -> Option<String> {
    cached_icon_keyed(cache, source, source)
}

pub fn cached_icon_keyed(cache: &IconCache, key: &str, source: &str) -> Option<String> {
    if let Some(found) = cache.lock().unwrap().get(key) {
        return found.clone();
    }
    let icon = icons::icon_data_uri(source);
    cache.lock().unwrap().insert(key.to_string(), icon.clone());
    icon
}

pub fn is_shortcut_file(path: &str) -> bool {
    Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .is_some_and(|ext| ["lnk", "url", "appref-ms"].contains(&ext.as_str()))
}

pub fn file_icon_key(path: &str, dir: bool) -> String {
    if dir {
        return "<folder>".into();
    }
    match Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()) {
        Some(ext) if !["exe", "lnk", "ico", "url", "scr", "msi", "appref-ms"].contains(&ext.as_str()) => {
            format!(".{ext}")
        }
        _ => path.to_string(),
    }
}

fn start_menu_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for variable in ["ProgramData", "APPDATA"] {
        if let Ok(base) = std::env::var(variable) {
            roots.push(PathBuf::from(base).join("Microsoft").join("Windows").join("Start Menu").join("Programs"));
        }
    }
    roots
}

pub fn is_noise_title(title: &str) -> bool {
    let lower = normalize(title);
    ["uninstall", "desinstal", "readme", "release notes", "documentation", "license"]
        .iter()
        .any(|noise| lower.contains(noise))
}

pub fn scan_start_menu() -> Vec<AppItem> {
    let mut found: Vec<AppItem> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for root in start_menu_roots() {
        let mut pending = vec![root];
        while let Some(directory) = pending.pop() {
            let Ok(entries) = std::fs::read_dir(&directory) else { continue };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    pending.push(path);
                    continue;
                }
                let is_link = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
                let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().to_string()) else { continue };
                if !is_link || is_noise_title(&stem) || !seen.insert(normalize(&stem)) {
                    continue;
                }
                let launch = path.to_string_lossy().to_string();
                found.push(AppItem {
                    id: format!("app:{}", normalize(&stem)),
                    title: stem,
                    icon_source: launch.clone(),
                    launch,
                    store: false,
                });
            }
        }
    }
    found
}

pub fn parse_store_apps(json: &str) -> Vec<(String, String)> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let items = match value {
        serde_json::Value::Array(items) => items,
        object @ serde_json::Value::Object(_) => vec![object],
        _ => return Vec::new(),
    };
    items
        .iter()
        .filter_map(|item| {
            let name = item.get("Name")?.as_str()?.trim().to_string();
            let id = item.get("AppID")?.as_str()?.trim().to_string();
            (!name.is_empty() && id.contains('!')).then_some((name, id))
        })
        .collect()
}

pub fn load_store_apps() -> Vec<AppItem> {
    let output = Command::new(crate::launcher::system32("WindowsPowerShell\\v1.0\\powershell.exe"))
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-StartApps | Where-Object { $_.AppID -like '*!*' } | Select-Object Name,AppID | ConvertTo-Json -Compress",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let Ok(output) = output else { return Vec::new() };
    let text = String::from_utf8_lossy(&output.stdout);
    parse_store_apps(text.trim())
        .into_iter()
        .filter(|(name, _)| !is_noise_title(name))
        .map(|(name, id)| {
            let target = format!("shell:AppsFolder\\{id}");
            AppItem { id: format!("store:{id}"), title: name, icon_source: target.clone(), launch: target, store: true }
        })
        .collect()
}

pub fn refresh_apps(index: &SharedIndex, icons: &IconCache, include_store: bool) {
    let mut apps = scan_start_menu();
    let known: HashSet<String> = apps.iter().map(|a| normalize(&a.title)).collect();
    let previous_store: Vec<AppItem> = index.read().unwrap().apps.iter().filter(|a| a.store).cloned().collect();
    let store = if include_store { load_store_apps() } else { previous_store };
    for item in store {
        if !known.contains(&normalize(&item.title)) {
            apps.push(item);
        }
    }
    apps.sort_by_key(|a| normalize(&a.title));
    {
        let mut guard = index.write().unwrap();
        guard.apps = apps.clone();
        guard.apps_ready = true;
        guard.apps_loaded_at = Some(Instant::now());
        if include_store {
            guard.store_loaded_at = Some(Instant::now());
        }
    }
    for app in &apps {
        cached_icon(icons, &app.icon_source);
    }
}

pub fn file_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut bases = Vec::new();
    if let Ok(profile) = std::env::var("USERPROFILE") {
        bases.push(PathBuf::from(profile));
    }
    for variable in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
        if let Ok(path) = std::env::var(variable) {
            bases.push(PathBuf::from(path));
        }
    }
    for base in bases {
        for name in ["Desktop", "Documents", "Downloads", "Pictures", "Videos", "Music"] {
            let path = base.join(name);
            if path.is_dir() && !roots.contains(&path) {
                roots.push(path);
            }
        }
    }
    roots
}

pub fn should_skip_directory(name: &str) -> bool {
    name.starts_with('.') || SKIPPED_DIRECTORIES.contains(&name.to_lowercase().as_str())
}

pub fn scan_files(roots: &[PathBuf], limit: usize) -> Vec<FileItem> {
    let mut files = Vec::new();
    for root in roots {
        let mut pending: Vec<(PathBuf, usize)> = vec![(root.clone(), 0)];
        while let Some((directory, depth)) = pending.pop() {
            let Ok(entries) = std::fs::read_dir(&directory) else { continue };
            for entry in entries.flatten() {
                if files.len() >= limit {
                    return files;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') || name.starts_with('~') || name.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let Ok(kind) = entry.file_type() else { continue };
                let dir = kind.is_dir();
                if dir && (should_skip_directory(&name) || depth + 1 >= MAX_DEPTH) {
                    if !should_skip_directory(&name) {
                        files.push(file_item(name, entry.path(), true));
                    }
                    continue;
                }
                if dir {
                    pending.push((entry.path(), depth + 1));
                }
                files.push(file_item(name, entry.path(), dir));
            }
        }
    }
    files
}

fn file_item(name: String, path: PathBuf, dir: bool) -> FileItem {
    FileItem { lower: normalize(&name), name, path: path.to_string_lossy().to_string(), dir }
}

pub fn refresh_files(index: &SharedIndex) {
    let files = scan_files(&file_roots(), MAX_FILES);
    let mut guard = index.write().unwrap();
    guard.files = files;
    guard.files_ready = true;
    guard.files_loaded_at = Some(Instant::now());
}

pub fn search_files(files: &[FileItem], query: &str, limit: usize) -> Vec<FileItem> {
    let normalized = normalize(query);
    let tokens: Vec<&str> = normalized.split_whitespace().collect();
    if tokens.is_empty() || normalized.chars().count() < 2 {
        return Vec::new();
    }
    let mut hits: Vec<(&FileItem, f64)> = files
        .iter()
        .filter(|file| tokens.iter().all(|token| file.lower.contains(token)))
        .filter_map(|file| super::rank::match_score(query, &file.name).map(|score| (file, score)))
        .collect();
    hits.sort_by(|a, b| {
        b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then(a.0.name.len().cmp(&b.0.name.len()))
    });
    hits.into_iter().take(limit).map(|(file, _)| file.clone()).collect()
}

pub fn index_is_stale(loaded: Option<Instant>, max_age: Duration) -> bool {
    loaded.is_none_or(|at| at.elapsed() > max_age)
}

pub fn parent_folder(path: &str) -> String {
    Path::new(path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_files_are_detected_by_extension() {
        assert!(is_shortcut_file("C:\\a\\b.LNK"));
        assert!(is_shortcut_file("C:\\a\\b.url"));
        assert!(!is_shortcut_file("C:\\a\\b.pdf"));
    }

    #[test]
    fn store_json_array_and_single_object_are_parsed() {
        let array = r#"[{"Name":"Calculator","AppID":"Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"},{"Name":"Plain","AppID":"C:\\x.exe"}]"#;
        let apps = parse_store_apps(array);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].0, "Calculator");
        let single = r#"{"Name":"Photos","AppID":"Microsoft.Photos_8wekyb3d8bbwe!App"}"#;
        assert_eq!(parse_store_apps(single).len(), 1);
        assert!(parse_store_apps("not json").is_empty());
        assert!(parse_store_apps("").is_empty());
    }

    #[test]
    fn noise_titles_are_filtered() {
        assert!(is_noise_title("Uninstall Foo"));
        assert!(is_noise_title("Desinstalar Foo"));
        assert!(is_noise_title("Foo Readme"));
        assert!(!is_noise_title("Notepad"));
    }

    #[test]
    fn file_icons_are_cached_per_extension_except_for_executables() {
        assert_eq!(file_icon_key("C:\\a\\Report.PDF", false), ".pdf");
        assert_eq!(file_icon_key("C:\\a\\b", true), "<folder>");
        assert_eq!(file_icon_key("C:\\a\\tool.exe", false), "C:\\a\\tool.exe");
        assert_eq!(file_icon_key("C:\\a\\noext", false), "C:\\a\\noext");
    }

    #[test]
    fn heavy_directories_are_skipped() {
        assert!(should_skip_directory("node_modules"));
        assert!(should_skip_directory(".git"));
        assert!(should_skip_directory("Target"));
        assert!(!should_skip_directory("Projects"));
    }

    #[test]
    fn file_search_requires_all_tokens_and_ranks_prefix_first() {
        let files = vec![
            file_item("budget 2024.xlsx".into(), PathBuf::from("C:\\a\\budget 2024.xlsx"), false),
            file_item("old budget plan.docx".into(), PathBuf::from("C:\\a\\old budget plan.docx"), false),
            file_item("photos".into(), PathBuf::from("C:\\a\\photos"), true),
        ];
        let hits = search_files(&files, "budget", 5);
        assert_eq!(hits[0].name, "budget 2024.xlsx");
        assert_eq!(hits.len(), 2);
        assert_eq!(search_files(&files, "budget plan", 5).len(), 1);
        assert!(search_files(&files, "b", 5).is_empty());
        assert!(search_files(&files, "", 5).is_empty());
    }

    #[test]
    fn scan_walks_nested_directories_and_skips_hidden() {
        let base = std::env::temp_dir().join(format!("pomar-scan-{}", std::process::id()));
        let nested = base.join("one").join("two");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::create_dir_all(base.join("node_modules").join("pkg")).unwrap();
        std::fs::write(nested.join("report.txt"), "x").unwrap();
        std::fs::write(base.join(".hidden"), "x").unwrap();
        std::fs::write(base.join("node_modules").join("pkg").join("skip.js"), "x").unwrap();
        let files = scan_files(std::slice::from_ref(&base), 1000);
        let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
        assert!(names.contains(&"report.txt"));
        assert!(names.contains(&"two"));
        assert!(!names.contains(&".hidden"));
        assert!(!names.contains(&"skip.js"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn scan_respects_limit() {
        let base = std::env::temp_dir().join(format!("pomar-limit-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        for i in 0..10 {
            std::fs::write(base.join(format!("f{i}.txt")), "x").unwrap();
        }
        assert_eq!(scan_files(std::slice::from_ref(&base), 4).len(), 4);
        let _ = std::fs::remove_dir_all(&base);
    }
}
