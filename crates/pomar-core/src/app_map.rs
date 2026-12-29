use crate::theme::ThemeApp;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fmt;

pub const APP_MAP_FORMAT_VERSION: i64 = 1;
pub const MAX_MAP_ENTRIES: usize = 1024;
pub const MAX_NAMES_PER_ENTRY: usize = 16;
pub const MAX_NAME_CHARS: usize = 64;
pub const MAX_SOURCE_ID_CHARS: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppMapError {
    InvalidJson,
    UnsupportedFormatVersion,
    UnknownField(String),
    MissingField(String),
    InvalidValue(String),
    TooManyEntries,
    DuplicateSourceId(String),
}

impl fmt::Display for AppMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppMapError::InvalidJson => write!(f, "the app map is not valid JSON"),
            AppMapError::UnsupportedFormatVersion => {
                write!(f, "unsupported app map format_version, expected {APP_MAP_FORMAT_VERSION}")
            }
            AppMapError::UnknownField(path) => write!(f, "field not allowed in the app map: {path}"),
            AppMapError::MissingField(path) => write!(f, "required field is missing in the app map: {path}"),
            AppMapError::InvalidValue(path) => write!(f, "invalid value in the app map: {path}"),
            AppMapError::TooManyEntries => write!(f, "the app map has more than {MAX_MAP_ENTRIES} entries"),
            AppMapError::DuplicateSourceId(id) => write!(f, "the app map repeats source_id \"{id}\""),
        }
    }
}

impl std::error::Error for AppMapError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppMap {
    entries: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApp {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchKind {
    Table,
    Name,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    NoEquivalent,
    NotInstalled,
    Ambiguous,
    DuplicateTarget,
}

impl SkipReason {
    pub fn code(self) -> &'static str {
        match self {
            SkipReason::NoEquivalent => "no_equivalent",
            SkipReason::NotInstalled => "not_installed",
            SkipReason::Ambiguous => "ambiguous",
            SkipReason::DuplicateTarget => "duplicate_target",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    Matched { installed: usize, via: MatchKind },
    Skipped(SkipReason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub source_id: String,
    pub label: String,
    pub order: u32,
    pub resolution: Resolution,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Summary {
    pub total: usize,
    pub matched: usize,
}

impl Summary {
    pub fn hit_rate_percent(&self) -> u32 {
        (self.matched * 100).checked_div(self.total).unwrap_or(0) as u32
    }
}

pub fn normalize_name(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            '\u{e1}' | '\u{e0}' | '\u{e2}' | '\u{e3}' | '\u{e4}' => 'a',
            '\u{e9}' | '\u{ea}' | '\u{e8}' | '\u{eb}' => 'e',
            '\u{ed}' | '\u{ee}' | '\u{ec}' | '\u{ef}' => 'i',
            '\u{f3}' | '\u{f4}' | '\u{f5}' | '\u{f2}' | '\u{f6}' => 'o',
            '\u{fa}' | '\u{f9}' | '\u{fc}' | '\u{fb}' => 'u',
            '\u{e7}' => 'c',
            '\u{f1}' => 'n',
            other => other,
        })
        .filter(|c| c.is_alphanumeric())
        .collect()
}

fn valid_source_id(text: &str) -> bool {
    let mut chars = text.chars();
    let starts_well = chars.next().is_some_and(|c| c.is_ascii_alphanumeric());
    starts_well
        && text.chars().count() <= MAX_SOURCE_ID_CHARS
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn valid_display_name(text: &str) -> bool {
    let count = text.chars().count();
    (1..=MAX_NAME_CHARS).contains(&count)
        && !text.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | '<' | '>' | ':'))
        && !normalize_name(text).is_empty()
}

fn reject_unknown(object: &serde_json::Map<String, Value>, allowed: &[&str], path: &str) -> Result<(), AppMapError> {
    match object.keys().find(|key| !allowed.contains(&key.as_str())) {
        Some(key) => Err(AppMapError::UnknownField(format!("{path}.{key}"))),
        None => Ok(()),
    }
}

impl AppMap {
    pub fn parse(text: &str) -> Result<AppMap, AppMapError> {
        let root: Value = serde_json::from_str(text).map_err(|_| AppMapError::InvalidJson)?;
        let root = root.as_object().ok_or_else(|| AppMapError::InvalidValue("$".into()))?;
        reject_unknown(root, &["format_version", "apps"], "$")?;
        match root.get("format_version") {
            None => return Err(AppMapError::MissingField("$.format_version".into())),
            Some(version) if version.as_i64() == Some(APP_MAP_FORMAT_VERSION) => {}
            Some(_) => return Err(AppMapError::UnsupportedFormatVersion),
        }
        let apps = root
            .get("apps")
            .ok_or_else(|| AppMapError::MissingField("$.apps".into()))?
            .as_array()
            .ok_or_else(|| AppMapError::InvalidValue("$.apps".into()))?;
        if apps.len() > MAX_MAP_ENTRIES {
            return Err(AppMapError::TooManyEntries);
        }
        let mut entries = HashMap::new();
        for (index, app) in apps.iter().enumerate() {
            let path = format!("$.apps[{index}]");
            let object = app.as_object().ok_or_else(|| AppMapError::InvalidValue(path.clone()))?;
            reject_unknown(object, &["source_id", "windows_names"], &path)?;
            let source_id = object
                .get("source_id")
                .ok_or_else(|| AppMapError::MissingField(format!("{path}.source_id")))?
                .as_str()
                .filter(|id| valid_source_id(id))
                .ok_or_else(|| AppMapError::InvalidValue(format!("{path}.source_id")))?;
            let names = object
                .get("windows_names")
                .ok_or_else(|| AppMapError::MissingField(format!("{path}.windows_names")))?
                .as_array()
                .filter(|names| names.len() <= MAX_NAMES_PER_ENTRY)
                .ok_or_else(|| AppMapError::InvalidValue(format!("{path}.windows_names")))?;
            let mut normalized = Vec::new();
            for name in names {
                let name = name
                    .as_str()
                    .filter(|name| valid_display_name(name))
                    .ok_or_else(|| AppMapError::InvalidValue(format!("{path}.windows_names")))?;
                let key = normalize_name(name);
                if !normalized.contains(&key) {
                    normalized.push(key);
                }
            }
            if entries.insert(source_id.to_ascii_lowercase(), normalized).is_some() {
                return Err(AppMapError::DuplicateSourceId(source_id.to_string()));
            }
        }
        Ok(AppMap { entries })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contains(&self, source_id: &str) -> bool {
        self.entries.contains_key(&source_id.to_ascii_lowercase())
    }
}

fn find_installed(installed: &[InstalledApp], normalized_titles: &[String], wanted: &str) -> Result<Option<usize>, ()> {
    let mut found: Option<usize> = None;
    for (index, title) in normalized_titles.iter().enumerate() {
        if title != wanted {
            continue;
        }
        match found {
            None => found = Some(index),
            Some(first) if installed[first].id == installed[index].id => {}
            Some(_) => return Err(()),
        }
    }
    Ok(found)
}

fn resolve_one(map: &AppMap, app: &ThemeApp, installed: &[InstalledApp], normalized_titles: &[String]) -> Resolution {
    if let Some(names) = map.entries.get(&app.source_id.to_ascii_lowercase()) {
        if names.is_empty() {
            return Resolution::Skipped(SkipReason::NoEquivalent);
        }
        for name in names {
            match find_installed(installed, normalized_titles, name) {
                Ok(Some(index)) => return Resolution::Matched { installed: index, via: MatchKind::Table },
                Ok(None) => {}
                Err(()) => return Resolution::Skipped(SkipReason::Ambiguous),
            }
        }
        return Resolution::Skipped(SkipReason::NotInstalled);
    }
    let wanted = normalize_name(&app.label);
    if wanted.is_empty() {
        return Resolution::Skipped(SkipReason::NotInstalled);
    }
    match find_installed(installed, normalized_titles, &wanted) {
        Ok(Some(index)) => Resolution::Matched { installed: index, via: MatchKind::Name },
        Ok(None) => Resolution::Skipped(SkipReason::NotInstalled),
        Err(()) => Resolution::Skipped(SkipReason::Ambiguous),
    }
}

pub fn merge_inventories(
    start_menu: Vec<InstalledApp>,
    store: Vec<InstalledApp>,
    key: impl Fn(&str) -> String,
) -> Vec<InstalledApp> {
    let known: HashSet<String> = start_menu.iter().map(|app| key(&app.title)).collect();
    let mut merged = start_menu;
    merged.extend(store.into_iter().filter(|app| !known.contains(&key(&app.title))));
    merged
}

pub fn resolve_apps(map: &AppMap, apps: &[ThemeApp], installed: &[InstalledApp]) -> Vec<Resolved> {
    let normalized_titles: Vec<String> = installed.iter().map(|app| normalize_name(&app.title)).collect();
    let mut ordered: Vec<&ThemeApp> = apps.iter().collect();
    ordered.sort_by_key(|app| app.order);
    let mut taken: HashSet<String> = HashSet::new();
    ordered
        .into_iter()
        .map(|app| {
            let mut resolution = resolve_one(map, app, installed, &normalized_titles);
            if let Resolution::Matched { installed: index, .. } = resolution
                && !taken.insert(installed[index].id.clone())
            {
                resolution = Resolution::Skipped(SkipReason::DuplicateTarget);
            }
            Resolved { source_id: app.source_id.clone(), label: app.label.clone(), order: app.order, resolution }
        })
        .collect()
}

pub fn summarize(resolved: &[Resolved]) -> Summary {
    let matched = resolved.iter().filter(|entry| matches!(entry.resolution, Resolution::Matched { .. })).count();
    Summary { total: resolved.len(), matched }
}

pub fn format_report(bundle_name: &str, resolved: &[Resolved], installed: &[InstalledApp]) -> String {
    let mut lines = vec![format!("theme: {bundle_name}")];
    for entry in resolved {
        let line = match entry.resolution {
            Resolution::Matched { installed: index, via } => {
                let how = match via {
                    MatchKind::Table => "table",
                    MatchKind::Name => "name",
                };
                format!(
                    "  {:>3} {} ({}) -> {} [{how}]",
                    entry.order, entry.label, entry.source_id, installed[index].title
                )
            }
            Resolution::Skipped(reason) => {
                format!("  {:>3} {} ({}) -> skipped: {}", entry.order, entry.label, entry.source_id, reason.code())
            }
        };
        lines.push(line);
    }
    let summary = summarize(resolved);
    lines.push(format!("matched {} of {} apps ({}%)", summary.matched, summary.total, summary.hit_rate_percent()));
    lines.join("\n")
}
