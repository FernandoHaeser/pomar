use crate::apps::{normalize, same_app};
use crate::config::AppEntry;

pub const AUMID_PREFIX: &str = "aumid:";
pub const MAX_PINS: usize = 128;
pub const MAX_HIDDEN: usize = 256;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PinList {
    pub apps: Vec<AppEntry>,
    pub order: Vec<String>,
    pub unpinned: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinOutcome {
    Added,
    AlreadyPinned,
    Full,
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpinOutcome {
    RemovedEntry,
    HiddenFolderEntry,
    Unknown,
}

pub fn aumid_key(aumid: &str) -> String {
    format!("{AUMID_PREFIX}{}", aumid.to_lowercase())
}

pub fn entry_key(entry: &AppEntry) -> String {
    match entry.aumid.as_deref().filter(|a| !a.is_empty()) {
        Some(aumid) => aumid_key(aumid),
        None => normalize(&crate::config::expand_env(&entry.path)),
    }
}

pub fn app_folder_path(aumid: &str) -> String {
    format!("shell:AppsFolder\\{aumid}")
}

fn same_key(a: &str, b: &str) -> bool {
    a == b || (!a.starts_with(AUMID_PREFIX) && !b.starts_with(AUMID_PREFIX) && (same_app(a, b) || same_app(b, a)))
}

fn position_of(list: &PinList, key: &str) -> Option<usize> {
    list.apps.iter().position(|entry| same_key(&entry_key(entry), key))
}

fn sane(entry: &AppEntry) -> bool {
    let path_ok = !entry.path.trim().is_empty() && entry.path.len() <= 1024;
    let aumid_ok = entry.aumid.as_deref().is_none_or(|a| !a.trim().is_empty() && a.len() <= 256);
    path_ok && aumid_ok && entry.args.as_deref().is_none_or(|a| a.len() <= 2048)
}

pub fn pin(list: &mut PinList, entry: AppEntry) -> PinOutcome {
    if !sane(&entry) {
        return PinOutcome::Rejected;
    }
    let key = entry_key(&entry);
    list.unpinned.retain(|hidden| !same_key(hidden, &key));
    if position_of(list, &key).is_some() {
        return PinOutcome::AlreadyPinned;
    }
    if list.apps.len() >= MAX_PINS {
        return PinOutcome::Full;
    }
    list.apps.push(entry);
    if !list.order.is_empty() && !list.order.contains(&key) {
        list.order.push(key);
    }
    PinOutcome::Added
}

pub fn unpin(list: &mut PinList, key: &str) -> UnpinOutcome {
    list.order.retain(|existing| !same_key(existing, key));
    if let Some(at) = position_of(list, key) {
        list.apps.remove(at);
        return UnpinOutcome::RemovedEntry;
    }
    if key.is_empty() || key.len() > 1024 {
        return UnpinOutcome::Unknown;
    }
    if !list.unpinned.iter().any(|hidden| same_key(hidden, key)) && list.unpinned.len() < MAX_HIDDEN {
        list.unpinned.push(key.to_string());
    }
    UnpinOutcome::HiddenFolderEntry
}

pub fn is_hidden(list_unpinned: &[String], key: &str) -> bool {
    list_unpinned.iter().any(|hidden| same_key(hidden, key))
}

pub fn target_exists(path: &str, aumid: Option<&str>, shell_knows: impl Fn(&str) -> bool) -> bool {
    if crate::apps::is_pomar_item(path) {
        return true;
    }
    if std::path::Path::new(path).exists() {
        return true;
    }
    aumid.is_some_and(|id| shell_knows(&app_folder_path(id)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str) -> AppEntry {
        AppEntry { name: Some(path.into()), path: path.into(), args: None, aumid: None }
    }

    fn packaged(path: &str, aumid: &str) -> AppEntry {
        AppEntry { aumid: Some(aumid.into()), ..entry(path) }
    }

    fn keys(list: &PinList) -> Vec<String> {
        list.apps.iter().map(entry_key).collect()
    }

    #[test]
    fn environment_variables_in_paths_do_not_change_the_identity() {
        let expanded = crate::config::expand_env("%WINDIR%\\System32\\cmd.exe");
        let mut list = PinList::default();
        pin(&mut list, entry("%WINDIR%\\System32\\cmd.exe"));
        assert_eq!(unpin(&mut list, &normalize(&expanded)), UnpinOutcome::RemovedEntry);
        assert!(list.apps.is_empty() && list.unpinned.is_empty());
    }

    #[test]
    fn pinning_appends_and_deduplicates_ignoring_case_and_slashes() {
        let mut list = PinList::default();
        assert_eq!(pin(&mut list, entry("C:\\Tools\\a.exe")), PinOutcome::Added);
        assert_eq!(pin(&mut list, entry("c:/tools/A.EXE")), PinOutcome::AlreadyPinned);
        assert_eq!(list.apps.len(), 1);
    }

    #[test]
    fn packaged_alias_does_not_duplicate_the_plain_path() {
        let mut list = PinList::default();
        pin(&mut list, entry("c:\\windows\\notepad.exe"));
        let alias = entry("c:\\program files\\windowsapps\\x\\notepad.exe");
        assert_eq!(pin(&mut list, alias), PinOutcome::AlreadyPinned);
    }

    #[test]
    fn aumid_identity_wins_over_a_changing_install_path() {
        let mut list = PinList::default();
        assert_eq!(pin(&mut list, packaged("c:\\windowsapps\\v1\\app.exe", "Vendor.App_abc!App")), PinOutcome::Added);
        let updated = packaged("c:\\windowsapps\\v2\\app.exe", "vendor.app_ABC!app");
        assert_eq!(pin(&mut list, updated), PinOutcome::AlreadyPinned);
        assert_eq!(keys(&list), ["aumid:vendor.app_abc!app"]);
    }

    #[test]
    fn unpinning_removes_the_entry_and_its_order_slot() {
        let mut list = PinList::default();
        pin(&mut list, entry("c:\\a.exe"));
        pin(&mut list, entry("c:\\b.exe"));
        list.order = vec!["c:\\b.exe".into(), "c:\\a.exe".into()];
        assert_eq!(unpin(&mut list, "c:\\a.exe"), UnpinOutcome::RemovedEntry);
        assert_eq!(keys(&list), ["c:\\b.exe"]);
        assert_eq!(list.order, ["c:\\b.exe"]);
        assert!(list.unpinned.is_empty());
    }

    #[test]
    fn unpinning_an_unknown_key_hides_it_once() {
        let mut list = PinList::default();
        assert_eq!(unpin(&mut list, "c:\\folder\\x.exe"), UnpinOutcome::HiddenFolderEntry);
        assert_eq!(unpin(&mut list, "c:\\folder\\x.exe"), UnpinOutcome::HiddenFolderEntry);
        assert_eq!(list.unpinned, ["c:\\folder\\x.exe"]);
        assert!(is_hidden(&list.unpinned, "c:\\folder\\x.exe"));
    }

    #[test]
    fn pinning_again_clears_the_hidden_mark() {
        let mut list = PinList::default();
        unpin(&mut list, "c:\\folder\\x.exe");
        assert_eq!(pin(&mut list, entry("c:\\folder\\x.exe")), PinOutcome::Added);
        assert!(list.unpinned.is_empty());
    }

    #[test]
    fn new_pins_join_the_end_of_an_existing_order_only() {
        let mut list = PinList { order: vec!["c:\\a.exe".into()], ..Default::default() };
        pin(&mut list, entry("c:\\b.exe"));
        assert_eq!(list.order, ["c:\\a.exe", "c:\\b.exe"]);
        let mut empty = PinList::default();
        pin(&mut empty, entry("c:\\b.exe"));
        assert!(empty.order.is_empty());
    }

    #[test]
    fn invalid_entries_and_overflow_are_rejected() {
        let mut list = PinList::default();
        assert_eq!(pin(&mut list, entry("  ")), PinOutcome::Rejected);
        assert_eq!(pin(&mut list, packaged("c:\\a.exe", "")), PinOutcome::Rejected);
        for index in 0..MAX_PINS {
            pin(&mut list, entry(&format!("c:\\{index}.exe")));
        }
        assert_eq!(pin(&mut list, entry("c:\\extra.exe")), PinOutcome::Full);
    }

    #[test]
    fn removed_app_is_missing_unless_the_shell_still_knows_its_id() {
        assert!(!target_exists("c:\\definitely\\gone.exe", None, |_| true));
        assert!(!target_exists("c:\\definitely\\gone.exe", Some("A!B"), |_| false));
        assert!(target_exists("c:\\definitely\\gone.exe", Some("A!B"), |path| path == "shell:AppsFolder\\A!B"));
        assert!(target_exists(crate::apps::POMAR_ITEM, None, |_| false));
    }
}
