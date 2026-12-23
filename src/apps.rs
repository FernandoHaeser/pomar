use crate::config::{Config, expand_env};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::MAX_PATH;
use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
use windows::Win32::UI::Shell::{IShellItem, IShellLinkW, SHCreateItemFromParsingName, SLGP_RAWPATH, ShellLink};
use windows::core::{HSTRING, Interface};

#[derive(Clone, Debug, PartialEq)]
pub struct PinnedApp {
    pub name: String,
    pub launch_path: String,
    pub args: Option<String>,
    pub exe_key: String,
    pub aumid: Option<String>,
}

pub fn shell_knows(path: &str) -> bool {
    unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(path), None).is_ok() }
}

pub fn window_matches(app: &PinnedApp, aumid: Option<&str>, exe_key: &str) -> bool {
    match (&app.aumid, aumid) {
        (Some(pinned), Some(running)) if pinned.eq_ignore_ascii_case(running) => true,
        _ => same_app(&app.exe_key, exe_key),
    }
}

pub const POMAR_ITEM: &str = "pomar:settings";

pub fn is_pomar_item(path: &str) -> bool {
    path == POMAR_ITEM
}

pub fn normalize(path: &str) -> String {
    path.replace('/', "\\").to_lowercase()
}

pub fn same_app(pinned_key: &str, running_key: &str) -> bool {
    if pinned_key == running_key {
        return true;
    }
    let file_name = |key: &str| key.rsplit('\\').next().unwrap_or("").to_string();
    running_key.contains("\\windowsapps\\") && file_name(pinned_key) == file_name(running_key)
}

pub fn resolve_pinned(config: &Config) -> Vec<PinnedApp> {
    let mut pinned: Vec<PinnedApp> = Vec::new();

    if let Some(folder) = &config.pinned_folder {
        let folder = PathBuf::from(expand_env(folder));
        for path in sorted_entries(&folder) {
            if let Some(app) = from_file(&path)
                && !crate::pins::is_hidden(&config.unpinned, &app.exe_key)
            {
                push_unique(&mut pinned, app);
            }
        }
    }

    for entry in &config.apps {
        let path = expand_env(&entry.path);
        let aumid = entry.aumid.clone().filter(|a| !a.is_empty());
        if !crate::pins::target_exists(&path, aumid.as_deref(), shell_knows) {
            crate::log::write(&format!("skip missing app: {path}"));
            continue;
        }
        let name = entry.name.clone().unwrap_or_else(|| file_stem(Path::new(&path)));
        let exe_key = match &aumid {
            Some(aumid) => crate::pins::aumid_key(aumid),
            None => normalize(&path),
        };
        if crate::pins::is_hidden(&config.unpinned, &exe_key) {
            continue;
        }
        push_unique(
            &mut pinned,
            PinnedApp { name, exe_key, launch_path: path, args: entry.args.clone().filter(|a| !a.is_empty()), aumid },
        );
    }
    if config.show_pomar_item {
        push_unique(
            &mut pinned,
            PinnedApp {
                name: "Pomar".into(),
                exe_key: POMAR_ITEM.into(),
                launch_path: POMAR_ITEM.into(),
                args: None,
                aumid: None,
            },
        );
    }
    apply_order(&mut pinned, &config.pinned_order);
    pinned
}

pub fn apply_order(pinned: &mut [PinnedApp], order: &[String]) {
    if order.is_empty() {
        return;
    }
    let rank = |app: &PinnedApp| order.iter().position(|key| *key == app.exe_key).unwrap_or(usize::MAX);
    pinned.sort_by_key(rank);
}

pub const MAX_ORDER_ENTRIES: usize = 256;

pub fn sanitize_order(raw: Vec<String>) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for key in raw {
        if key.is_empty() || key.len() > 1024 || seen.contains(&key) {
            continue;
        }
        seen.push(key);
        if seen.len() >= MAX_ORDER_ENTRIES {
            break;
        }
    }
    seen
}

fn push_unique(list: &mut Vec<PinnedApp>, app: PinnedApp) {
    if !list.iter().any(|existing| existing.exe_key == app.exe_key) {
        list.push(app);
    }
}

fn sorted_entries(folder: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = read
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            matches!(
                p.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref(),
                Some("lnk") | Some("exe")
            )
        })
        .collect();
    files.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    files
}

fn from_file(path: &Path) -> Option<PinnedApp> {
    let is_link = path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("lnk")) == Some(true);
    let launch_path = path.to_string_lossy().to_string();
    let exe_key = if is_link {
        match link_target(path) {
            Some(target) => normalize(&target),
            None => normalize(&launch_path),
        }
    } else {
        normalize(&launch_path)
    };
    Some(PinnedApp { name: file_stem(path), launch_path, args: None, exe_key, aumid: None })
}

fn file_stem(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "App".into())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DroppedKind {
    Executable,
    Shortcut,
    Unsupported,
}

pub fn dropped_kind(path: &Path) -> DroppedKind {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref() {
        Some("exe") if !path.is_dir() => DroppedKind::Executable,
        Some("lnk") if !path.is_dir() => DroppedKind::Shortcut,
        _ => DroppedKind::Unsupported,
    }
}

pub fn entry_from_dropped(path: &Path) -> Option<crate::config::AppEntry> {
    let name = Some(file_stem(path));
    match dropped_kind(path) {
        DroppedKind::Executable => {
            Some(crate::config::AppEntry { name, path: path.to_string_lossy().to_string(), args: None, aumid: None })
        }
        DroppedKind::Shortcut => {
            let (target, args) = link_details(path)?;
            let usable = target.as_ref().filter(|t| Path::new(t).is_file());
            Some(match usable {
                Some(target) => crate::config::AppEntry {
                    name,
                    path: target.clone(),
                    args: args.filter(|a| !a.is_empty()),
                    aumid: None,
                },
                None => {
                    crate::config::AppEntry { name, path: path.to_string_lossy().to_string(), args: None, aumid: None }
                }
            })
        }
        DroppedKind::Unsupported => None,
    }
}

pub fn link_target(path: &Path) -> Option<String> {
    link_details(path).and_then(|(target, _)| target)
}

pub fn link_details(path: &Path) -> Option<(Option<String>, Option<String>)> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(&HSTRING::from(path.as_os_str()), STGM_READ).ok()?;
        let mut buffer = [0u16; MAX_PATH as usize];
        let mut data = WIN32_FIND_DATAW::default();
        link.GetPath(&mut buffer, &mut data, SLGP_RAWPATH.0 as u32).ok()?;
        let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        let raw = String::from_utf16_lossy(&buffer[..len]);
        let target = (!raw.is_empty()).then(|| expand_env(&raw));
        let mut arguments = [0u16; 1024];
        let args = link.GetArguments(&mut arguments).ok().map(|_| {
            let len = arguments.iter().position(|&c| c == 0).unwrap_or(arguments.len());
            String::from_utf16_lossy(&arguments[..len])
        });
        Some((target, args))
    }
}

#[cfg(test)]
mod tests {
    fn app(key: &str) -> PinnedApp {
        PinnedApp { name: key.into(), launch_path: key.into(), args: None, exe_key: key.into(), aumid: None }
    }

    fn keys(list: &[PinnedApp]) -> Vec<&str> {
        list.iter().map(|a| a.exe_key.as_str()).collect()
    }

    #[test]
    fn saved_order_rearranges_pinned_apps_and_keeps_new_ones_last() {
        let mut pinned = vec![app("a"), app("b"), app("c"), app("d")];
        apply_order(&mut pinned, &["c".to_string(), "a".to_string(), "b".to_string()]);
        assert_eq!(keys(&pinned), ["c", "a", "b", "d"]);
    }

    #[test]
    fn empty_order_leaves_the_default_arrangement() {
        let mut pinned = vec![app("a"), app("b")];
        apply_order(&mut pinned, &[]);
        assert_eq!(keys(&pinned), ["a", "b"]);
    }

    #[test]
    fn order_ignores_entries_for_apps_that_no_longer_exist() {
        let mut pinned = vec![app("a"), app("b")];
        apply_order(&mut pinned, &["gone".to_string(), "b".to_string(), "a".to_string()]);
        assert_eq!(keys(&pinned), ["b", "a"]);
    }

    #[test]
    fn sanitize_order_drops_empty_duplicate_and_oversized_entries() {
        let long = "x".repeat(2000);
        let cleaned = sanitize_order(vec!["a".into(), "".into(), "a".into(), long, "b".into()]);
        assert_eq!(cleaned, ["a", "b"]);
        let many: Vec<String> = (0..1000).map(|i| i.to_string()).collect();
        assert_eq!(sanitize_order(many).len(), MAX_ORDER_ENTRIES);
    }

    use super::*;

    #[test]
    fn normalize_is_case_and_slash_insensitive() {
        assert_eq!(normalize("C:/Windows/Notepad.EXE"), "c:\\windows\\notepad.exe");
    }

    #[test]
    fn store_alias_matches_by_file_name() {
        assert!(same_app("c:\\windows\\notepad.exe", "c:\\program files\\windowsapps\\x\\notepad.exe"));
        assert!(!same_app("c:\\windows\\notepad.exe", "c:\\tools\\notepad.exe"));
        assert!(!same_app("c:\\windows\\calc.exe", "c:\\program files\\windowsapps\\x\\notepad.exe"));
    }

    #[test]
    fn running_window_matches_by_aumid_before_path() {
        let app = PinnedApp {
            name: "Calc".into(),
            launch_path: "shell:AppsFolder\\X".into(),
            args: None,
            exe_key: "aumid:x!app".into(),
            aumid: Some("X!App".into()),
        };
        assert!(window_matches(&app, Some("x!APP"), "c:\\windowsapps\\v9\\calc.exe"));
        assert!(!window_matches(&app, Some("other"), "c:\\windowsapps\\v9\\calc.exe"));
        assert!(!window_matches(&app, None, "c:\\windowsapps\\v9\\calc.exe"));
    }

    #[test]
    fn only_executables_and_shortcuts_can_be_dropped() {
        assert_eq!(dropped_kind(Path::new("C:\\x\\App.EXE")), DroppedKind::Executable);
        assert_eq!(dropped_kind(Path::new("C:\\x\\App.lnk")), DroppedKind::Shortcut);
        assert_eq!(dropped_kind(Path::new("C:\\x\\notes.txt")), DroppedKind::Unsupported);
        assert_eq!(dropped_kind(Path::new("C:\\x\\folder")), DroppedKind::Unsupported);
        assert!(entry_from_dropped(Path::new("C:\\x\\notes.txt")).is_none());
    }

    #[test]
    fn dropped_executable_becomes_an_entry_named_after_the_file() {
        let entry = entry_from_dropped(Path::new("C:\\tools\\Fancy.exe")).unwrap();
        assert_eq!(entry.name.as_deref(), Some("Fancy"));
        assert_eq!(entry.path, "C:\\tools\\Fancy.exe");
        assert!(entry.args.is_none() && entry.aumid.is_none());
    }

    #[test]
    fn duplicates_are_dropped() {
        let app = |p: &str| PinnedApp {
            name: "x".into(),
            launch_path: p.into(),
            args: None,
            exe_key: normalize(p),
            aumid: None,
        };
        let mut list = Vec::new();
        push_unique(&mut list, app("C:\\a.exe"));
        push_unique(&mut list, app("c:\\A.exe"));
        assert_eq!(list.len(), 1);
    }
}
