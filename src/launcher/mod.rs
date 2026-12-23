pub mod calc;
pub mod catalog;
pub mod index;
pub mod rank;
mod winsearch;

use crate::config::LauncherSettings;
use crate::state::UserEvent;
use catalog::{COMMANDS, Cmd, SETTING_PAGES};
use index::{IconCache, SharedIndex, cached_icon, parent_folder};
use rank::{Candidate, Kind, UsageStore};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tao::event_loop::EventLoopProxy;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

const MAX_RESULTS: usize = 7;
const MAX_QUERY: usize = 120;
const APPS_MAX_AGE: Duration = Duration::from_secs(300);
const STORE_MAX_AGE: Duration = Duration::from_secs(1800);
const FILES_MAX_AGE: Duration = Duration::from_secs(900);

pub fn system32(relative: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join(relative)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Open(String),
    Folder(String),
    Url(String),
    Command(Cmd),
    Copy,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub act: Act,
    pub reveal: Option<String>,
    pub remember: bool,
}

#[derive(Clone, Debug)]
struct Item {
    id: String,
    title: String,
    subtitle: String,
    kind: &'static str,
    label: String,
    icon: Option<String>,
    glyph: &'static str,
    copy: Option<String>,
    entry: Entry,
}

impl Item {
    fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id,
            "title": self.title,
            "subtitle": self.subtitle,
            "kind": self.kind,
            "label": self.label,
            "icon": self.icon,
            "glyph": self.glyph,
            "copy": self.copy,
        })
    }
}

pub(crate) enum Msg {
    Query { seq: u64, text: String },
    Refresh,
    WinResults { tag: u64, files: Vec<index::FileItem> },
    WinSearchUnavailable,
}

pub struct Engine {
    tx: mpsc::Sender<Msg>,
    entries: Arc<Mutex<HashMap<String, Entry>>>,
    usage: Arc<Mutex<UsageStore>>,
    usage_path: PathBuf,
    settings: Arc<Mutex<LauncherSettings>>,
}

fn now_seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn usage_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Pomar").join("launcher-usage.json")
}

fn load_usage(path: &PathBuf) -> UsageStore {
    std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

impl Engine {
    pub fn spawn(proxy: EventLoopProxy<UserEvent>, settings: &LauncherSettings) -> Engine {
        let (tx, rx) = mpsc::channel();
        let entries = Arc::new(Mutex::new(HashMap::new()));
        let usage_path = usage_path();
        let usage = Arc::new(Mutex::new(load_usage(&usage_path)));
        let settings = Arc::new(Mutex::new(settings.clone()));
        let worker = Worker {
            index: Arc::new(RwLock::new(index::Index::default())),
            icons: Arc::new(Mutex::new(HashMap::new())),
            entries: entries.clone(),
            usage: usage.clone(),
            settings: settings.clone(),
            proxy,
            refreshing: Arc::new(AtomicBool::new(false)),
            tx: tx.clone(),
        };
        worker.refresh();
        let refresher = tx.clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_secs(120));
                if refresher.send(Msg::Refresh).is_err() {
                    break;
                }
            }
        });
        std::thread::spawn(move || worker.run(rx));
        Engine { tx, entries, usage, usage_path, settings }
    }

    pub fn set_settings(&self, settings: &LauncherSettings) {
        *self.settings.lock().unwrap() = settings.clone();
        let _ = self.tx.send(Msg::Refresh);
    }

    pub fn query(&self, seq: u64, text: &str) {
        let text: String = text.chars().take(MAX_QUERY).collect();
        let _ = self.tx.send(Msg::Query { seq, text });
    }

    pub fn entry(&self, id: &str) -> Option<Entry> {
        self.entries.lock().unwrap().get(id).cloned()
    }

    pub fn record(&self, id: &str) {
        if !self.settings.lock().unwrap().remember_history {
            return;
        }
        let mut usage = self.usage.lock().unwrap();
        usage.record(id, now_seconds());
        save_usage(&self.usage_path, &usage);
    }

    pub fn clear_history(&self) {
        let mut usage = self.usage.lock().unwrap();
        usage.clear();
        save_usage(&self.usage_path, &usage);
    }
}

fn save_usage(path: &PathBuf, usage: &UsageStore) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(usage) {
        let _ = std::fs::write(path, json);
    }
}

struct Worker {
    index: SharedIndex,
    icons: IconCache,
    entries: Arc<Mutex<HashMap<String, Entry>>>,
    usage: Arc<Mutex<UsageStore>>,
    settings: Arc<Mutex<LauncherSettings>>,
    proxy: EventLoopProxy<UserEvent>,
    refreshing: Arc<AtomicBool>,
    tx: mpsc::Sender<Msg>,
}

struct Pending {
    seq: u64,
    text: String,
    tag: u64,
}

impl Worker {
    fn refresh(&self) {
        if self.refreshing.swap(true, Ordering::SeqCst) {
            return;
        }
        let index = self.index.clone();
        let icons = self.icons.clone();
        let flag = self.refreshing.clone();
        let search_files = self.settings.lock().unwrap().search_files;
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            let (apps_stale, store_stale, files_stale) = {
                let guard = index.read().unwrap();
                (
                    index::index_is_stale(guard.apps_loaded_at, APPS_MAX_AGE),
                    index::index_is_stale(guard.store_loaded_at, STORE_MAX_AGE),
                    index::index_is_stale(guard.files_loaded_at, FILES_MAX_AGE),
                )
            };
            if store_stale {
                index::refresh_apps(&index, &icons, false);
                index::refresh_apps(&index, &icons, true);
            } else if apps_stale {
                index::refresh_apps(&index, &icons, false);
            }
            if search_files && files_stale {
                index::refresh_files(&index);
            }
            flag.store(false, Ordering::SeqCst);
        });
    }

    fn run(self, rx: mpsc::Receiver<Msg>) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let mut windows_search: Option<winsearch::WinSearch> = None;
        let mut windows_search_failed = false;
        let mut tag_counter = 0u64;
        let mut current: Option<Pending> = None;
        let mut in_flight: Option<u64> = None;
        let mut queued: Option<Pending> = None;
        while let Ok(message) = rx.recv() {
            let mut latest = message;
            while let Ok(next) = rx.try_recv() {
                if matches!(next, Msg::Query { .. }) || matches!(latest, Msg::Refresh) {
                    latest = next;
                }
            }
            match latest {
                Msg::Refresh => self.refresh(),
                Msg::WinSearchUnavailable => {
                    in_flight = None;
                    queued = None;
                    windows_search_failed = true;
                    windows_search = None;
                }
                Msg::WinResults { tag, files } => {
                    if in_flight == Some(tag) {
                        in_flight = None;
                        if let Some(next) = queued.take()
                            && let Some(service) = windows_search.as_mut()
                            && service.query(next.tag, &next.text)
                        {
                            in_flight = Some(next.tag);
                            current = Some(next);
                        }
                    }
                    if let Some(pending) = current.as_ref().filter(|p| p.tag == tag)
                        && !files.is_empty()
                    {
                        let items = self.search(&pending.text, &files);
                        self.publish(pending.seq, &pending.text, items);
                    }
                }
                Msg::Query { seq, text } => {
                    let items = self.search(&text, &[]);
                    self.publish(seq, &text, items);
                    let wanted = self.settings.lock().unwrap().search_files && text.trim().chars().count() >= 3;
                    if wanted && !windows_search_failed {
                        if windows_search.is_none() {
                            windows_search = winsearch::WinSearch::start(self.tx.clone());
                            windows_search_failed = windows_search.is_none();
                        }
                        tag_counter += 1;
                        let next = Pending { seq, text: text.trim().to_string(), tag: tag_counter };
                        if in_flight.is_some() {
                            queued = Some(next);
                        } else if let Some(service) = windows_search.as_mut()
                            && service.query(next.tag, &next.text)
                        {
                            in_flight = Some(next.tag);
                            current = Some(next);
                        }
                    }
                }
            }
        }
    }

    fn publish(&self, seq: u64, text: &str, items: Vec<Item>) {
        let mut map = HashMap::new();
        let mut json_items = Vec::with_capacity(items.len());
        for item in &items {
            map.insert(item.id.clone(), item.entry.clone());
            json_items.push(item.json());
        }
        *self.entries.lock().unwrap() = map;
        let payload = serde_json::json!({ "seq": seq, "query": text, "items": json_items }).to_string();
        let _ = self.proxy.send_event(UserEvent::LauncherResults(payload));
    }

    fn app_item(&self, app: &index::AppItem) -> Item {
        Item {
            id: app.id.clone(),
            title: app.title.clone(),
            subtitle: if app.store { "Store app".into() } else { String::new() },
            kind: "app",
            label: Kind::App.label().into(),
            icon: cached_icon(&self.icons, &app.icon_source),
            glyph: "app",
            copy: None,
            entry: Entry { act: Act::Open(app.launch.clone()), reveal: reveal_target(app), remember: true },
        }
    }

    fn file_item(&self, file: &index::FileItem) -> Item {
        Item {
            id: format!("file:{}", file.path),
            title: file.name.clone(),
            subtitle: parent_folder(&file.path),
            kind: if file.dir { "folder" } else { "file" },
            label: if file.dir { Kind::Folder } else { Kind::File }.label().into(),
            icon: None,
            glyph: if file.dir { "folder" } else { "file" },
            copy: None,
            entry: Entry {
                act: if file.dir { Act::Folder(file.path.clone()) } else { Act::Open(file.path.clone()) },
                reveal: Some(file.path.clone()),
                remember: true,
            },
        }
    }

    fn command_item(command: &catalog::CommandEntry) -> Item {
        Item {
            id: command.id.into(),
            title: command.title.into(),
            subtitle: String::new(),
            kind: "command",
            label: Kind::Command.label().into(),
            icon: None,
            glyph: "command",
            copy: None,
            entry: Entry { act: Act::Command(command.cmd), reveal: None, remember: true },
        }
    }

    fn setting_item(page: &catalog::SettingPage) -> Item {
        Item {
            id: format!("setting:{}", page.uri),
            title: page.title.into(),
            subtitle: String::new(),
            kind: "setting",
            label: Kind::Setting.label().into(),
            icon: None,
            glyph: "setting",
            copy: None,
            entry: Entry { act: Act::Open(page.uri.into()), reveal: None, remember: true },
        }
    }

    fn resolve_history(&self, id: &str) -> Option<Item> {
        if let Some(path) = id.strip_prefix("file:") {
            let location = std::path::Path::new(path);
            if !location.exists() {
                return None;
            }
            let name = location.file_name()?.to_string_lossy().to_string();
            let file =
                index::FileItem { lower: rank::normalize(&name), name, path: path.to_string(), dir: location.is_dir() };
            return Some(self.file_item(&file));
        }
        if let Some(command) = COMMANDS.iter().find(|c| c.id == id) {
            return Some(Self::command_item(command));
        }
        if let Some(uri) = id.strip_prefix("setting:") {
            return SETTING_PAGES.iter().find(|p| p.uri == uri).map(Self::setting_item);
        }
        let guard = self.index.read().unwrap();
        guard.apps.iter().find(|a| a.id == id).map(|a| self.app_item(a))
    }

    fn search(&self, text: &str, extra: &[index::FileItem]) -> Vec<Item> {
        let query = text.trim();
        let settings = self.settings.lock().unwrap().clone();
        let now = now_seconds();
        if query.is_empty() {
            if !settings.remember_history {
                return Vec::new();
            }
            let recent = self.usage.lock().unwrap().recent(MAX_RESULTS + 3);
            return recent.iter().filter_map(|id| self.resolve_history(id)).take(MAX_RESULTS).collect();
        }
        let usage = ranking_usage(settings.remember_history, &self.usage.lock().unwrap());
        let mut items: Vec<Item> = Vec::new();
        if let Some(result) = calc::evaluate(query) {
            items.push(Item {
                id: "calc".into(),
                title: result.display,
                subtitle: result.detail,
                kind: "calc",
                label: "Calculator".into(),
                icon: None,
                glyph: "calc",
                copy: Some(result.copy),
                entry: Entry { act: Act::Copy, reveal: None, remember: false },
            });
        }
        let (apps, files) = {
            let guard = self.index.read().unwrap();
            let files = if settings.search_files { index::search_files(&guard.files, query, 12) } else { Vec::new() };
            (guard.apps.clone(), files)
        };
        let mut files = files;
        for item in extra {
            if !files.iter().any(|f| f.path.eq_ignore_ascii_case(&item.path)) {
                files.push(item.clone());
            }
        }
        let mut candidates: Vec<Candidate> = apps
            .iter()
            .map(|a| Candidate { id: a.id.clone(), title: a.title.clone(), keywords: String::new(), kind: Kind::App })
            .collect();
        candidates.extend(COMMANDS.iter().map(|c| Candidate {
            id: c.id.into(),
            title: c.title.into(),
            keywords: c.keywords.into(),
            kind: Kind::Command,
        }));
        candidates.extend(SETTING_PAGES.iter().map(|p| Candidate {
            id: format!("setting:{}", p.uri),
            title: p.title.into(),
            keywords: p.keywords.into(),
            kind: Kind::Setting,
        }));
        candidates.extend(files.iter().map(|f| Candidate {
            id: format!("file:{}", f.path),
            title: f.name.clone(),
            keywords: String::new(),
            kind: if f.dir { Kind::Folder } else { Kind::File },
        }));
        let room = MAX_RESULTS.saturating_sub(items.len());
        let ranked = rank::rank(query, candidates.iter(), &usage, now, room);
        for scored in ranked {
            let item = if let Some(app) = apps.iter().find(|a| a.id == scored.id) {
                Some(self.app_item(app))
            } else if let Some(command) = COMMANDS.iter().find(|c| c.id == scored.id) {
                Some(Self::command_item(command))
            } else if let Some(page) =
                scored.id.strip_prefix("setting:").and_then(|u| SETTING_PAGES.iter().find(|p| p.uri == u))
            {
                Some(Self::setting_item(page))
            } else {
                files.iter().find(|f| format!("file:{}", f.path) == scored.id).map(|f| self.file_item(f))
            };
            items.extend(item);
        }
        items.push(Item {
            id: "web".into(),
            title: format!("Search the web for \u{201c}{query}\u{201d}"),
            subtitle: String::new(),
            kind: "web",
            label: "Web".into(),
            icon: None,
            glyph: "web",
            copy: None,
            entry: Entry { act: Act::Url(catalog::web_search_url(query)), reveal: None, remember: false },
        });
        items
    }
}

fn reveal_target(app: &index::AppItem) -> Option<String> {
    (!app.store).then(|| app.launch.clone())
}

fn ranking_usage(remember_history: bool, stored: &rank::UsageStore) -> rank::UsageStore {
    if remember_history { stored.clone() } else { rank::UsageStore::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_history_does_not_influence_ranking_when_history_is_off() {
        let mut stored = rank::UsageStore::default();
        stored.record("app:x", 100);
        assert!(!ranking_usage(true, &stored).recent(5).is_empty());
        assert!(ranking_usage(false, &stored).recent(5).is_empty());
    }

    #[test]
    fn reveal_is_only_available_for_shortcut_apps() {
        let shortcut = index::AppItem {
            id: "app:x".into(),
            title: "X".into(),
            launch: "C:\\x.lnk".into(),
            icon_source: "C:\\x.lnk".into(),
            store: false,
        };
        let store = index::AppItem { store: true, ..shortcut.clone() };
        assert_eq!(reveal_target(&shortcut).as_deref(), Some("C:\\x.lnk"));
        assert!(reveal_target(&store).is_none());
    }
}
