use crate::app_map::{InstalledApp, MatchKind, Resolution, Resolved, summarize};
use crate::theme::ThemeBundle;
use serde_json::{Map, Number, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const MAX_SLUG_CHARS: usize = 32;
pub const FALLBACK_SLUG: &str = "theme";
const MAX_SNAPSHOT_ATTEMPTS: u32 = 1000;

pub fn folder_slug(name: &str) -> String {
    let mut slug = String::new();
    for character in name.chars() {
        let mapped =
            if character.is_ascii_alphanumeric() || character == '_' { character.to_ascii_lowercase() } else { '-' };
        if mapped == '-' && (slug.is_empty() || slug.ends_with('-')) {
            continue;
        }
        slug.push(mapped);
        if slug.len() == MAX_SLUG_CHARS {
            break;
        }
    }
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() { FALLBACK_SLUG.to_string() } else { trimmed.to_string() }
}

fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let shifted = days_since_epoch + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month as u32, day as u32)
}

pub fn utc_stamp(unix_seconds: u64) -> String {
    let (year, month, day) = civil_from_days((unix_seconds / 86_400) as i64);
    let seconds_of_day = unix_seconds % 86_400;
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        seconds_of_day / 3600,
        seconds_of_day % 3600 / 60,
        seconds_of_day % 60
    )
}

pub fn snapshot_path(config_path: &Path, stamp: &str, slug: &str, attempt: u32) -> PathBuf {
    let suffix = if attempt == 0 { String::new() } else { format!("-{attempt}") };
    config_path.with_extension(format!("import-{stamp}-{slug}{suffix}.json"))
}

pub fn create_snapshot(config_path: &Path, original: &str, stamp: &str, slug: &str) -> std::io::Result<PathBuf> {
    for attempt in 0..MAX_SNAPSHOT_ATTEMPTS {
        let path = snapshot_path(config_path, stamp, slug, attempt);
        let mut file = match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        };
        let written = file.write_all(original.as_bytes()).and_then(|_| file.sync_all());
        drop(file);
        return match written {
            Ok(()) => Ok(path),
            Err(error) => {
                let _ = fs::remove_file(&path);
                Err(error)
            }
        };
    }
    Err(std::io::Error::other("could not reserve a snapshot name"))
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ThemeSections {
    pub dock: Map<String, Value>,
    pub glass: Map<String, Value>,
    pub bar: Map<String, Value>,
}

fn put<T: Into<Value>>(section: &mut Map<String, Value>, key: &str, value: Option<T>) {
    if let Some(value) = value {
        section.insert(key.to_string(), value.into());
    }
}

fn put_number(section: &mut Map<String, Value>, key: &str, value: Option<f64>) {
    if let Some(number) = value.and_then(Number::from_f64) {
        section.insert(key.to_string(), Value::Number(number));
    }
}

pub fn theme_sections(bundle: &ThemeBundle) -> ThemeSections {
    let mut sections = ThemeSections::default();
    let dock = &bundle.dock;
    put(&mut sections.dock, "icon_size", dock.icon_size);
    put_number(&mut sections.dock, "max_scale", dock.max_scale);
    put_number(&mut sections.dock, "magnify_radius", dock.magnify_radius);
    put(&mut sections.dock, "margin", dock.margin);
    put(&mut sections.dock, "position", dock.position.clone());
    put(&mut sections.dock, "auto_hide", dock.auto_hide);
    put(&mut sections.dock, "auto_hide_delay_ms", dock.auto_hide_delay_ms);
    put(&mut sections.dock, "magnify", dock.magnify);
    put(&mut sections.dock, "show_indicators", dock.show_indicators);
    let glass = &bundle.glass;
    put(&mut sections.glass, "quality", glass.quality.clone());
    put(&mut sections.glass, "mode", glass.mode.clone());
    put_number(&mut sections.glass, "intensity", glass.intensity);
    put_number(&mut sections.glass, "blur", glass.blur);
    put_number(&mut sections.glass, "frost", glass.frost);
    let bar = &bundle.bar;
    put(&mut sections.bar, "enabled", bar.enabled);
    put(&mut sections.bar, "height", bar.height);
    put_number(&mut sections.bar, "opacity", bar.opacity);
    sections
}

pub fn overlay(target: &mut Value, patch: &Map<String, Value>) {
    if let Some(object) = target.as_object_mut() {
        for (key, value) in patch {
            object.insert(key.clone(), value.clone());
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchedApp {
    pub order: u32,
    pub label: String,
    pub source_id: String,
    pub target_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportPlan {
    pub name: String,
    pub slug: String,
    pub sections: ThemeSections,
    pub matched: Vec<MatchedApp>,
    pub report: String,
}

pub fn build_plan(bundle: &ThemeBundle, resolved: &[Resolved], installed: &[InstalledApp]) -> ImportPlan {
    let matched = resolved
        .iter()
        .filter_map(|entry| match entry.resolution {
            Resolution::Matched { installed: index, .. } => Some(MatchedApp {
                order: entry.order,
                label: entry.label.clone(),
                source_id: entry.source_id.clone(),
                target_id: installed[index].id.clone(),
            }),
            Resolution::Skipped(_) => None,
        })
        .collect();
    let sections = theme_sections(bundle);
    let report = format_plan_report(&bundle.name, &sections, resolved, installed);
    ImportPlan { name: bundle.name.clone(), slug: folder_slug(&bundle.name), sections, matched, report }
}

fn format_section(name: &str, section: &Map<String, Value>) -> String {
    if section.is_empty() {
        format!("{name}: unchanged")
    } else {
        format!("{name}: {}", Value::Object(section.clone()))
    }
}

fn format_plan_report(
    name: &str,
    sections: &ThemeSections,
    resolved: &[Resolved],
    installed: &[InstalledApp],
) -> String {
    let mut lines = vec![format!("theme: {name}")];
    lines.push(format_section("dock", &sections.dock));
    lines.push(format_section("glass", &sections.glass));
    lines.push(format_section("bar", &sections.bar));
    lines.push("apps:".to_string());
    for entry in resolved {
        lines.push(match entry.resolution {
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
        });
    }
    let summary = summarize(resolved);
    lines.push(format!("matched {} of {} apps ({}%)", summary.matched, summary.total, summary.hit_rate_percent()));
    if summary.matched == 0 {
        lines.push("no app matched: the apps already in the dock stay as they are".to_string());
    } else {
        lines.push("the matched apps replace the pinned apps of the dock, in this order".to_string());
    }
    lines.join("\n")
}
