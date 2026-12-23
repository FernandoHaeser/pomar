use crate::args::Options;
use crate::paths::{self, EXE_NAME, LICENSE_NAME, NOTICES_NAME, UNINSTALLER_NAME};
use crate::{process, registry, shell};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Stop,
    Files,
    Shortcuts,
    Registry,
    Settings,
    Done,
}

impl Step {
    pub fn key(self) -> &'static str {
        match self {
            Step::Stop => "stop",
            Step::Files => "files",
            Step::Shortcuts => "shortcuts",
            Step::Registry => "registry",
            Step::Settings => "settings",
            Step::Done => "done",
        }
    }
}

pub struct Payload<'a> {
    pub exe: &'a [u8],
    pub license: &'a str,
    pub notices: &'a str,
    pub version: &'a str,
}

pub struct Environment {
    pub local_data: Option<PathBuf>,
    pub roaming_config: Option<PathBuf>,
    pub start_menu: Option<PathBuf>,
    pub desktop: Option<PathBuf>,
    pub instance_mutex: String,
    pub setup_lock: String,
}

impl Environment {
    pub fn current() -> Environment {
        Environment {
            local_data: paths::local_data_dir(),
            roaming_config: paths::roaming_config_dir(),
            start_menu: paths::start_menu_shortcut(),
            desktop: paths::desktop_shortcut(),
            instance_mutex: process::INSTANCE_MUTEX.to_string(),
            setup_lock: process::SETUP_LOCK.to_string(),
        }
    }
}

pub fn stop_running(
    environment: &Environment,
    dir: &Path,
    payload_exe: &[u8],
) -> Result<Option<process::OwnerGuard>, String> {
    process::stop_installed(&dir.join(EXE_NAME))?;
    match process::claim_ownership_named(&environment.instance_mutex) {
        Ok(guard) => {
            let files = process::recovery_files_in(environment.local_data.as_deref());
            process::restore_exclusively(payload_exe, &files, &guard)?;
            Ok(Some(guard))
        }
        Err(e) if e == "other_instance_running" => Ok(None),
        Err(e) => Err(e),
    }
}

static WRITE_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn replace_atomically(
    dir: &Path,
    name: &str,
    write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> Result<(), String> {
    let mut last = None;
    for _ in 0..16 {
        let sequence = WRITE_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let temporary = dir.join(format!(".{name}.{}.{sequence}.tmp", std::process::id()));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary) {
            Ok(mut file) => {
                let outcome = write(&mut file).and_then(|_| file.sync_all());
                drop(file);
                let outcome = outcome.and_then(|_| std::fs::rename(&temporary, dir.join(name)));
                if let Err(e) = outcome {
                    let _ = std::fs::remove_file(&temporary);
                    return Err(format!("write {name}: {e}"));
                }
                return Ok(());
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = Some(e),
            Err(e) => return Err(format!("write {name}: {e}")),
        }
    }
    Err(format!("write {name}: {}", last.map(|e| e.to_string()).unwrap_or_default()))
}

pub fn write_files(dir: &Path, payload: &Payload, self_exe: &Path) -> Result<(), String> {
    if payload.exe.is_empty() {
        return Err("payload_missing".into());
    }
    let expected = paths::canonical_key(dir);
    std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    paths::confirm_reserved_target(dir, &expected).map_err(String::from)?;
    let put = |name: &str, bytes: &[u8]| replace_atomically(dir, name, |file| std::io::Write::write_all(file, bytes));
    put(EXE_NAME, payload.exe)?;
    put(LICENSE_NAME, payload.license.as_bytes())?;
    put(NOTICES_NAME, payload.notices.as_bytes())?;
    let uninstaller = dir.join(UNINSTALLER_NAME);
    if !paths::same_location(self_exe, &uninstaller) {
        replace_atomically(dir, UNINSTALLER_NAME, |file| {
            let mut source = std::fs::File::open(self_exe)?;
            std::io::copy(&mut source, file).map(|_| ())
        })?;
    }
    Ok(())
}

const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

#[allow(dead_code)]
#[path = "../../src/config_schema.rs"]
mod config_schema;

fn config_shape_is_valid(value: &serde_json::Value) -> bool {
    value.is_object() && serde_json::from_value::<config_schema::Config>(value.clone()).is_ok()
}

fn read_existing_config(path: &Path) -> Result<Option<(serde_json::Value, String)>, ()> {
    use std::io::Read;
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(()),
    };
    let mut text = String::new();
    file.take(MAX_CONFIG_BYTES + 1).read_to_string(&mut text).map_err(|_| ())?;
    if text.len() as u64 > MAX_CONFIG_BYTES {
        return Err(());
    }
    serde_json::from_str::<config_schema::Config>(&text).map_err(|_| ())?;
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|_| ())?;
    if config_shape_is_valid(&value) { Ok(Some((value, text))) } else { Err(()) }
}

fn exclusive_temporary(path: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    use std::io::Write;
    for attempt in 0..16u32 {
        let temporary = path.with_extension(format!("json.{}.{attempt}.tmp", std::process::id()));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary) {
            Ok(mut file) => {
                let result = file.write_all(bytes).and_then(|_| file.sync_all());
                drop(file);
                return match result {
                    Ok(()) => Ok(temporary),
                    Err(e) => {
                        let _ = std::fs::remove_file(&temporary);
                        Err(e)
                    }
                };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("could not reserve a temporary file"))
}

pub fn merge_hide_taskbar(config_path: &Path, hide: bool) -> Result<bool, String> {
    let Ok(existing) = read_existing_config(config_path) else { return Ok(false) };
    let (mut root, original) = match existing {
        Some((value, text)) => (value, Some(text)),
        None => (serde_json::json!({}), None),
    };
    root.as_object_mut().expect("object").insert("hide_windows_taskbar".into(), hide.into());
    if let Some(parent) = config_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    if text.len() as u64 > MAX_CONFIG_BYTES {
        return Ok(false);
    }
    let temporary = exclusive_temporary(config_path, text.as_bytes()).map_err(|e| e.to_string())?;
    let finish = || -> Result<bool, String> {
        let current =
            read_existing_config(config_path).map_err(|_| "config changed".to_string())?.map(|(_, text)| text);
        if current != original {
            return Ok(false);
        }
        if let Some(previous) = &original {
            let backup = exclusive_temporary(config_path, previous.as_bytes()).map_err(|e| e.to_string())?;
            std::fs::rename(&backup, config_path.with_extension("json.bak")).map_err(|e| {
                let _ = std::fs::remove_file(&backup);
                e.to_string()
            })?;
        }
        std::fs::rename(&temporary, config_path).map_err(|e| e.to_string())?;
        Ok(true)
    };
    let result = finish();
    if !matches!(result, Ok(true)) {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

pub fn register_uninstaller(dir: &Path, version: &str, estimated_kb: u32) -> bool {
    let exe = dir.join(EXE_NAME);
    let uninstaller = dir.join(UNINSTALLER_NAME);
    let key = registry::UNINSTALL_KEY;
    let uninstall_command = format!("\"{}\" /uninstall", uninstaller.display());
    let quiet_command = format!("\"{}\" /uninstall /S", uninstaller.display());
    [
        registry::set_string(key, "DisplayName", paths::APP_NAME),
        registry::set_string(key, "DisplayVersion", version),
        registry::set_string(key, "Publisher", "Pomar contributors"),
        registry::set_string(key, "InstallLocation", &dir.to_string_lossy()),
        registry::set_string(key, "DisplayIcon", &exe.to_string_lossy()),
        registry::set_string(key, "UninstallString", &uninstall_command),
        registry::set_string(key, "QuietUninstallString", &quiet_command),
        registry::set_string(key, "URLInfoAbout", "https://github.com/FernandoHaeser/pomar"),
        registry::set_dword(key, "NoModify", 1),
        registry::set_dword(key, "NoRepair", 1),
        registry::set_dword(key, "EstimatedSize", estimated_kb),
    ]
    .iter()
    .all(|ok| *ok)
}

#[derive(Default)]
struct Created {
    start_menu: bool,
    desktop: bool,
}

pub fn refuse_other_destination(dir: &Path, registered: Option<&Path>) -> Result<(), String> {
    let Some(known) = registered else { return Ok(()) };
    if paths::same_location(known, dir) {
        return Ok(());
    }
    let mut unknown = false;
    for name in [EXE_NAME, UNINSTALLER_NAME] {
        match executable_presence(&known.join(name)) {
            Presence::Present => return Err("already_installed_elsewhere".into()),
            Presence::Unknown => unknown = true,
            Presence::Absent => {}
        }
    }
    if unknown || !location_is_confirmed_gone(known) {
        return Err("installed_elsewhere_unavailable".into());
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
enum Presence {
    Present,
    Absent,
    Unknown,
}

fn executable_presence(file: &Path) -> Presence {
    match std::fs::symlink_metadata(file) {
        Ok(meta) if meta.is_file() => Presence::Present,
        Ok(_) => Presence::Absent,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Presence::Absent,
        Err(_) => Presence::Unknown,
    }
}

fn location_is_confirmed_gone(known: &Path) -> bool {
    match std::fs::symlink_metadata(known) {
        Ok(_) => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            known.ancestors().last().is_some_and(|root| !root.as_os_str().is_empty() && std::fs::metadata(root).is_ok())
        }
        Err(_) => false,
    }
}

fn shortcut_is_replaceable(link: &Path, exe: &Path, registered_exe: Option<&Path>) -> bool {
    if !link.exists() {
        return true;
    }
    match shell::shortcut_target(link) {
        Some(target) => {
            paths::same_location(&target, exe)
                || registered_exe.is_some_and(|known| paths::same_location(&target, known))
        }
        None => false,
    }
}

fn remove_run_value_for(dir: &Path) -> bool {
    let exe = dir.join(EXE_NAME).to_string_lossy().to_string();
    if registry::get_string(registry::RUN_KEY, paths::APP_NAME).is_some_and(|value| value.contains(&exe)) {
        return registry::delete_value(registry::RUN_KEY, paths::APP_NAME);
    }
    true
}

fn folder_is_new(dir: &Path) -> bool {
    !dir.exists() || std::fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_none())
}

fn roll_back_files(dir: &Path, created: &Created) -> bool {
    if created.start_menu
        && let Some(link) = paths::start_menu_shortcut()
    {
        let _ = std::fs::remove_file(link);
    }
    if created.desktop
        && let Some(link) = paths::desktop_shortcut()
    {
        let _ = std::fs::remove_file(link);
    }
    remove_installed_files(dir, false).is_ok()
}

pub fn run_install(
    dir: &Path,
    options: &Options,
    payload: &Payload,
    self_exe: &Path,
    report: &mut dyn FnMut(Step, u8),
) -> Result<(), String> {
    let _lock = process::setup_lock()?;
    paths::validate_install_target(dir, installed_dir().as_deref(), &paths::reserved_dirs()).map_err(String::from)?;
    refuse_other_destination(dir, installed_dir().as_deref())?;
    let fresh = folder_is_new(dir);
    let expected_key = paths::canonical_key(dir);
    let mut created = Created::default();
    let result = install_steps(dir, options, payload, self_exe, report, &mut created);
    if result.is_err() && fresh && paths::confirm_reserved_target(dir, &expected_key).is_ok() {
        remove_run_value_for(dir);
        if roll_back_files(dir, &created) {
            if installed_dir().is_some_and(|known| paths::same_location(&known, dir)) {
                registry::delete_key(registry::UNINSTALL_KEY);
            }
        } else {
            let estimated_kb = (payload.exe.len() * 2 / 1024) as u32 + 64;
            register_uninstaller(dir, payload.version, estimated_kb);
        }
    }
    result
}

fn install_steps(
    dir: &Path,
    options: &Options,
    payload: &Payload,
    self_exe: &Path,
    report: &mut dyn FnMut(Step, u8),
    created: &mut Created,
) -> Result<(), String> {
    report(Step::Stop, 5);
    let _ownership = stop_running(&Environment::current(), dir, payload.exe)?;

    report(Step::Files, 20);
    write_files(dir, payload, self_exe)?;

    report(Step::Shortcuts, 50);
    let exe = dir.join(EXE_NAME);
    let registered_exe = installed_dir().map(|known| known.join(EXE_NAME));
    if let Some(link) = paths::start_menu_shortcut()
        && shortcut_is_replaceable(&link, &exe, registered_exe.as_deref())
    {
        shell::create_shortcut(&link, &exe, dir, "Pomar")?;
        created.start_menu = true;
    }
    if options.desktop_shortcut
        && let Some(link) = paths::desktop_shortcut()
        && shortcut_is_replaceable(&link, &exe, registered_exe.as_deref())
    {
        shell::create_shortcut(&link, &exe, dir, "Pomar")?;
        created.desktop = true;
    }

    report(Step::Registry, 70);
    let estimated_kb = (payload.exe.len() * 2 / 1024) as u32 + 64;
    if !register_uninstaller(dir, payload.version, estimated_kb) {
        return Err("registry_failed".into());
    }
    if options.startup {
        let command = format!("\"{}\"", exe.display());
        if !registry::set_string(registry::RUN_KEY, paths::APP_NAME, &command) {
            return Err("registry_failed".into());
        }
    } else {
        registry::delete_value(registry::RUN_KEY, paths::APP_NAME);
    }

    report(Step::Settings, 88);
    if let Some(config_dir) = paths::roaming_config_dir() {
        merge_hide_taskbar(&config_dir.join("config.json"), options.hide_taskbar)?;
    }

    report(Step::Done, 100);
    Ok(())
}

const LOCAL_DATA_FILES: [&str; 5] =
    ["pomar.log", "winsearch.ps1", "launcher-usage.json", "airplane.json", "airplane.json.tmp"];
const LOCAL_DATA_DIRS: [&str; 1] = ["WebView2"];
const SETTINGS_FILES: [&str; 3] = ["config.json", "config.json.tmp", "config.json.bak"];

fn remove_known_files(dir: &Path, names: &[&str]) -> bool {
    let mut clean = true;
    for name in names {
        match std::fs::remove_file(dir.join(name)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => clean = false,
        }
    }
    clean
}

pub fn remove_installed_files(dir: &Path, keep_uninstaller: bool) -> Result<(), String> {
    if !remove_known_files(dir, &[EXE_NAME, LICENSE_NAME, NOTICES_NAME]) {
        return Err("files_locked".into());
    }
    if !keep_uninstaller {
        if !remove_known_files(dir, &[UNINSTALLER_NAME]) {
            return Err("files_locked".into());
        }
        let _ = std::fs::remove_dir(dir);
    }
    Ok(())
}

pub fn finalize_files(dir: &Path) -> Result<bool, String> {
    let reinstalled =
        std::fs::read_dir(dir).map_err(|_| "files_locked".to_string())?.filter_map(|entry| entry.ok()).any(|entry| {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            [EXE_NAME, LICENSE_NAME, NOTICES_NAME].iter().any(|known| known.to_lowercase() == name)
        });
    if reinstalled {
        return Ok(false);
    }
    if !remove_known_files(dir, &[UNINSTALLER_NAME]) {
        return Err("files_locked".into());
    }
    let _ = std::fs::remove_dir(dir);
    Ok(true)
}

pub fn finalize_uninstall(dir: &Path) -> Result<(), String> {
    let _lock = process::setup_lock_waiting(std::time::Duration::from_secs(10))?;
    if !installed_dir().is_some_and(|known| paths::same_location(&known, dir)) {
        return Ok(());
    }
    if finalize_files(dir)? && !registry::delete_key(registry::UNINSTALL_KEY) {
        return Err("registry_failed".into());
    }
    Ok(())
}

pub fn remove_local_data(dir: &Path, _ownership: &process::OwnerGuard) -> bool {
    if !dir.exists() {
        return true;
    }
    if paths::chain_has_redirect(dir) {
        return false;
    }
    let mut clean = remove_known_files(dir, &LOCAL_DATA_FILES);
    for name in LOCAL_DATA_DIRS {
        let child = dir.join(name);
        if paths::is_reparse_point(&child) || (child.exists() && std::fs::remove_dir_all(&child).is_err()) {
            clean = false;
        }
    }
    let _ = std::fs::remove_dir(dir);
    clean
}

pub fn remove_settings(dir: &Path) -> bool {
    if !dir.exists() {
        return true;
    }
    if paths::chain_has_redirect(dir) {
        return false;
    }
    let clean = remove_known_files(dir, &SETTINGS_FILES);
    let _ = std::fs::remove_dir(dir);
    clean
}

fn remove_owned_shortcut(link: Option<PathBuf>, exe: &Path) -> bool {
    let Some(link) = link else { return true };
    if !link.exists() {
        return true;
    }
    if shell::shortcut_target(&link).is_some_and(|target| paths::same_location(&target, exe)) {
        return std::fs::remove_file(link).is_ok();
    }
    true
}

pub fn run_uninstall(
    dir: &Path,
    remove_settings: bool,
    payload_exe: &[u8],
    keep_uninstaller: bool,
    report: &mut dyn FnMut(Step, u8),
) -> Result<(), String> {
    uninstall_in(&Environment::current(), dir, remove_settings, payload_exe, keep_uninstaller, report)
}

pub fn uninstall_in(
    environment: &Environment,
    dir: &Path,
    remove_settings: bool,
    payload_exe: &[u8],
    keep_uninstaller: bool,
    report: &mut dyn FnMut(Step, u8),
) -> Result<(), String> {
    let _lock = process::setup_lock_named(&environment.setup_lock)?;
    if !dir.join(UNINSTALLER_NAME).exists() && !dir.join(EXE_NAME).exists() {
        return Err("not_installed".into());
    }
    report(Step::Stop, 10);
    process::stop_installed(&dir.join(EXE_NAME))?;
    let ownership = process::claim_ownership_named(&environment.instance_mutex)?;
    let recovery = process::recovery_files_in(environment.local_data.as_deref());
    process::restore_exclusively(payload_exe, &recovery, &ownership)?;

    report(Step::Shortcuts, 30);
    if !remove_run_value_for(dir) {
        return Err("registry_failed".into());
    }
    let exe = dir.join(EXE_NAME);
    let mut clean = remove_owned_shortcut(environment.start_menu.clone(), &exe);
    clean &= remove_owned_shortcut(environment.desktop.clone(), &exe);

    report(Step::Settings, 50);
    if let Some(local) = &environment.local_data {
        clean &= remove_local_data(local, &ownership);
    }
    if remove_settings && let Some(config) = &environment.roaming_config {
        clean &= self::remove_settings(config);
    }
    if !clean {
        return Err("files_locked".into());
    }

    report(Step::Files, 70);
    remove_installed_files(dir, true)?;

    report(Step::Registry, 88);
    if !keep_uninstaller {
        if !registry::delete_key(registry::UNINSTALL_KEY) {
            return Err("registry_failed".into());
        }
        if !remove_known_files(dir, &[UNINSTALLER_NAME]) {
            return Err("files_locked".into());
        }
        let _ = std::fs::remove_dir(dir);
    }

    report(Step::Done, 100);
    drop(ownership);
    Ok(())
}

pub fn authorize_uninstall(dir: &Path) -> Result<PathBuf, String> {
    paths::validate_uninstall_target(dir, installed_dir().as_deref()).map_err(String::from)
}

pub fn installed_dir() -> Option<PathBuf> {
    registry::get_string(registry::UNINSTALL_KEY, "InstallLocation").map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pomar-installer-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn write_files_copies_payload_license_and_uninstaller() {
        let root = temp_dir("write");
        let fake_self = root.join("setup.exe");
        std::fs::write(&fake_self, b"installer-bytes").unwrap();
        let target = root.join("app");
        let payload = Payload { exe: b"app-bytes", license: "license text", notices: "notices text", version: "1.2.3" };
        write_files(&target, &payload, &fake_self).unwrap();
        assert_eq!(std::fs::read(target.join(EXE_NAME)).unwrap(), b"app-bytes");
        assert_eq!(std::fs::read_to_string(target.join(LICENSE_NAME)).unwrap(), "license text");
        assert_eq!(std::fs::read_to_string(target.join(NOTICES_NAME)).unwrap(), "notices text");
        assert_eq!(std::fs::read(target.join(UNINSTALLER_NAME)).unwrap(), b"installer-bytes");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn empty_payload_is_rejected() {
        let root = temp_dir("empty");
        let payload = Payload { exe: b"", license: "", notices: "", version: "0" };
        assert_eq!(write_files(&root.join("app"), &payload, &root.join("x.exe")), Err("payload_missing".into()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn hide_taskbar_merge_keeps_other_keys() {
        let root = temp_dir("config");
        let config = root.join("config.json");
        std::fs::write(&config, r#"{"dock":{"icon_size":70},"apps":[]}"#).unwrap();
        assert_eq!(merge_hide_taskbar(&config, false), Ok(true));
        let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
        assert_eq!(saved["hide_windows_taskbar"], false);
        assert_eq!(saved["dock"]["icon_size"], 70);
        let fresh = root.join("new").join("config.json");
        assert_eq!(merge_hide_taskbar(&fresh, true), Ok(true));
        let created: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&fresh).unwrap()).unwrap();
        assert_eq!(created["hide_windows_taskbar"], true);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn files_linked_to_other_locations_are_replaced_not_written_through() {
        let root = temp_dir("write-through");
        let dir = root.join("Pomar");
        std::fs::create_dir_all(&dir).unwrap();
        let outside = root.join("outside.txt");
        std::fs::write(&outside, b"someone else").unwrap();
        std::fs::hard_link(&outside, dir.join(NOTICES_NAME)).unwrap();
        let payload = Payload { exe: b"exe", license: "lic", notices: "notices", version: "0" };
        let self_exe = root.join("setup.exe");
        std::fs::write(&self_exe, b"setup").unwrap();
        write_files(&dir, &payload, &self_exe).unwrap();
        assert_eq!(std::fs::read(&outside).unwrap(), b"someone else");
        assert_eq!(std::fs::read(dir.join(NOTICES_NAME)).unwrap(), b"notices");
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert!(names.iter().all(|n| !n.ends_with(".tmp")), "{names:?}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn installing_somewhere_else_is_refused_while_another_install_is_registered() {
        let root = temp_dir("other-destination");
        let first = root.join("A");
        let second = root.join("B");
        std::fs::create_dir_all(&first).unwrap();
        std::fs::write(first.join(EXE_NAME), b"x").unwrap();
        assert_eq!(refuse_other_destination(&second, Some(&first)), Err("already_installed_elsewhere".to_string()));
        assert_eq!(refuse_other_destination(&first, Some(&first)), Ok(()));
        assert_eq!(refuse_other_destination(&second, None), Ok(()));
        std::fs::remove_file(first.join(EXE_NAME)).unwrap();
        assert_eq!(refuse_other_destination(&second, Some(&first)), Ok(()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_executable_that_cannot_be_inspected_is_not_treated_as_absent() {
        let root = temp_dir("presence-unknown");
        let known = root.join("A");
        std::fs::create_dir_all(&known).unwrap();
        let exe = known.join(EXE_NAME);
        std::fs::write(&exe, b"x").unwrap();
        let denied = {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::OpenOptions::new().read(true).share_mode(0).open(&exe).unwrap()
        };
        assert_eq!(executable_presence(&exe), Presence::Present);
        assert_eq!(executable_presence(&known.join("missing.exe")), Presence::Absent);
        assert_eq!(
            refuse_other_destination(&root.join("B"), Some(&known)),
            Err("already_installed_elsewhere".to_string())
        );
        drop(denied);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_unreachable_registered_install_is_not_treated_as_uninstalled() {
        let missing_drive = ('Q'..='Z')
            .map(|letter| PathBuf::from(format!("{letter}:\\")))
            .find(|root| std::fs::metadata(root).is_err());
        let Some(drive) = missing_drive else { return };
        let known = drive.join("Pomar");
        let target = std::env::temp_dir().join("pomar-unavailable-target");
        assert_eq!(refuse_other_destination(&target, Some(&known)), Err("installed_elsewhere_unavailable".to_string()));
    }

    #[test]
    fn only_our_own_or_registered_shortcuts_may_be_replaced() {
        shell::init_com();
        let root = temp_dir("shortcut-ownership");
        let ours = root.join("A").join(EXE_NAME);
        let foreign_target = root.join("other.exe");
        std::fs::create_dir_all(ours.parent().unwrap()).unwrap();
        std::fs::write(&ours, b"x").unwrap();
        std::fs::write(&foreign_target, b"y").unwrap();
        let link = root.join("Pomar.lnk");
        assert!(shortcut_is_replaceable(&link, &ours, None));
        shell::create_shortcut(&link, &foreign_target, &root, "x").unwrap();
        assert!(!shortcut_is_replaceable(&link, &ours, None));
        shell::create_shortcut(&link, &ours, &root, "x").unwrap();
        assert!(shortcut_is_replaceable(&link, &ours, None));
        std::fs::remove_file(&ours).unwrap();
        shell::create_shortcut(&link, &ours, &root, "x").unwrap();
        let elsewhere = root.join("B").join(EXE_NAME);
        assert!(!shortcut_is_replaceable(&link, &elsewhere, None));
        assert!(shortcut_is_replaceable(&link, &elsewhere, Some(&ours)));
        std::fs::remove_file(&foreign_target).unwrap();
        shell::create_shortcut(&link, &foreign_target, &root, "x").unwrap();
        assert!(!shortcut_is_replaceable(&link, &elsewhere, Some(&ours)));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_installer_uses_the_same_full_schema_as_the_app() {
        for bad in [
            r#"{"apps":[{}]}"#,
            r#"{"dock":{"icon_size":"x"}}"#,
            r#"{"language":5}"#,
            r#"{"unpinned":[1]}"#,
            r#"{"apps":[{"name":"X","path":"X.exe"}],"apps":[]}"#,
        ] {
            let root = temp_dir("config-schema");
            let config = root.join("config.json");
            let backup = root.join("config.json.bak");
            std::fs::write(&backup, r#"{"language":"pt"}"#).unwrap();
            std::fs::write(&config, bad).unwrap();
            assert_eq!(merge_hide_taskbar(&config, false), Ok(false), "{bad}");
            assert_eq!(std::fs::read_to_string(&config).unwrap(), bad);
            assert_eq!(std::fs::read_to_string(&backup).unwrap(), r#"{"language":"pt"}"#);
            let _ = std::fs::remove_dir_all(root);
        }
    }

    #[test]
    fn a_valid_config_is_merged_and_the_previous_text_becomes_the_backup() {
        let root = temp_dir("config-valid");
        let config = root.join("config.json");
        let original = r#"{"apps":[{"name":"x","path":"C:\\x.exe"}],"dock":{"icon_size":60}}"#;
        std::fs::write(&config, original).unwrap();
        assert_eq!(merge_hide_taskbar(&config, false), Ok(true));
        assert_eq!(std::fs::read_to_string(root.join("config.json.bak")).unwrap(), original);
        assert!(std::fs::read_to_string(&config).unwrap().contains("\"hide_windows_taskbar\": false"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_wrong_typed_config_is_left_untouched_and_the_backup_is_kept() {
        let root = temp_dir("config-wrong-type");
        let config = root.join("config.json");
        let backup = root.join("config.json.bak");
        std::fs::write(&backup, "{}").unwrap();
        std::fs::write(&config, r#"{"apps": "invalid"}"#).unwrap();
        assert_eq!(merge_hide_taskbar(&config, false), Ok(false));
        assert_eq!(std::fs::read_to_string(&config).unwrap(), r#"{"apps": "invalid"}"#);
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "{}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_invalid_config_is_left_untouched_by_the_installer() {
        let root = temp_dir("config-invalid");
        let config = root.join("config.json");
        std::fs::write(&config, r#"{"dock": {"icon_size": 70"#).unwrap();
        assert_eq!(merge_hide_taskbar(&config, false), Ok(false));
        assert_eq!(std::fs::read_to_string(&config).unwrap(), r#"{"dock": {"icon_size": 70"#);
        let leftovers = std::fs::read_dir(&root).unwrap().filter_map(|e| e.ok()).count();
        assert_eq!(leftovers, 1);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_oversized_config_is_left_untouched_by_the_installer() {
        let root = temp_dir("config-huge");
        let config = root.join("config.json");
        let body = format!("{{}}{}", " ".repeat(MAX_CONFIG_BYTES as usize + 5));
        std::fs::write(&config, &body).unwrap();
        assert_eq!(merge_hide_taskbar(&config, false), Ok(false));
        assert_eq!(std::fs::read_to_string(&config).unwrap(), body);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn remove_installed_files_only_removes_known_files() {
        let root = temp_dir("remove");
        std::fs::write(root.join(EXE_NAME), b"a").unwrap();
        std::fs::write(root.join(UNINSTALLER_NAME), b"b").unwrap();
        std::fs::write(root.join(NOTICES_NAME), b"n").unwrap();
        std::fs::write(root.join("user-notes.txt"), b"keep me").unwrap();
        assert_eq!(remove_installed_files(&root, false), Ok(()));
        assert!(!root.join(NOTICES_NAME).exists());
        assert!(!root.join(EXE_NAME).exists());
        assert!(root.join("user-notes.txt").exists());
        assert!(root.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn locked_files_are_reported_and_the_uninstaller_can_be_kept() {
        let root = temp_dir("locked");
        std::fs::write(root.join(UNINSTALLER_NAME), b"b").unwrap();
        std::fs::write(root.join(EXE_NAME), b"a").unwrap();
        let _held = {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::OpenOptions::new().read(true).share_mode(0).open(root.join(EXE_NAME)).unwrap()
        };
        assert_eq!(remove_installed_files(&root, true), Err("files_locked".into()));
        assert!(root.join(UNINSTALLER_NAME).exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_locked_executable_keeps_the_uninstaller_even_when_it_was_not_asked_to_be_kept() {
        let root = temp_dir("locked-keep-false");
        for name in [UNINSTALLER_NAME, EXE_NAME, LICENSE_NAME, NOTICES_NAME] {
            std::fs::write(root.join(name), b"x").unwrap();
        }
        let _held = {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::OpenOptions::new().read(true).share_mode(0).open(root.join(EXE_NAME)).unwrap()
        };
        assert_eq!(remove_installed_files(&root, false), Err("files_locked".into()));
        assert!(root.join(UNINSTALLER_NAME).exists());
        assert!(root.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn finalizing_removes_only_the_uninstaller_and_never_a_fresh_reinstall() {
        let root = temp_dir("finalize");
        std::fs::write(root.join(UNINSTALLER_NAME), b"u").unwrap();
        std::fs::write(root.join(EXE_NAME), b"new install").unwrap();
        assert_eq!(finalize_files(&root), Ok(false));
        assert!(root.join(EXE_NAME).exists() && root.join(UNINSTALLER_NAME).exists());
        std::fs::remove_file(root.join(EXE_NAME)).unwrap();
        std::fs::write(root.join("mine.txt"), b"user file").unwrap();
        assert_eq!(finalize_files(&root), Ok(true));
        assert!(!root.join(UNINSTALLER_NAME).exists());
        assert!(root.join("mine.txt").exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_locked_uninstaller_makes_finalizing_fail_without_losing_the_file() {
        let root = temp_dir("finalize-locked");
        std::fs::write(root.join(UNINSTALLER_NAME), b"u").unwrap();
        let _held = {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::OpenOptions::new().read(true).share_mode(0).open(root.join(UNINSTALLER_NAME)).unwrap()
        };
        assert_eq!(finalize_files(&root), Err("files_locked".into()));
        assert!(root.join(UNINSTALLER_NAME).exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_failed_fresh_install_is_rolled_back_to_an_empty_folder() {
        let root = temp_dir("rollback");
        let dir = root.join("Pomar");
        let payload = Payload { exe: b"exe", license: "l", notices: "n", version: "0" };
        let self_exe = root.join("setup.exe");
        std::fs::write(&self_exe, b"setup").unwrap();
        write_files(&dir, &payload, &self_exe).unwrap();
        assert!(!folder_is_new(&dir));
        assert!(roll_back_files(&dir, &Created::default()));
        assert!(!dir.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_rollback_blocked_by_a_locked_file_reports_failure_so_the_registry_is_kept() {
        let root = temp_dir("rollback-locked");
        let dir = root.join("Pomar");
        let payload = Payload { exe: b"exe", license: "l", notices: "n", version: "0" };
        let self_exe = root.join("setup.exe");
        std::fs::write(&self_exe, b"setup").unwrap();
        write_files(&dir, &payload, &self_exe).unwrap();
        let _held = {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::OpenOptions::new().read(true).share_mode(0).open(dir.join(EXE_NAME)).unwrap()
        };
        assert!(!roll_back_files(&dir, &Created::default()));
        assert!(dir.join(UNINSTALLER_NAME).exists());
        let _ = std::fs::remove_dir_all(root);
    }

    fn test_environment(root: &Path, tag: &str) -> Environment {
        Environment {
            local_data: Some(root.join("local")),
            roaming_config: Some(root.join("roaming")),
            start_menu: Some(root.join("start").join("Pomar.lnk")),
            desktop: Some(root.join("desktop").join("Pomar.lnk")),
            instance_mutex: format!("Local\\PomarInstallerTest-{}-{tag}", std::process::id()),
            setup_lock: format!("Local\\PomarInstallerTestLock-{}-{tag}", std::process::id()),
        }
    }

    struct RegistryScope;

    impl Drop for RegistryScope {
        fn drop(&mut self) {
            registry::purge_test_scope();
        }
    }

    fn seed_install(root: &Path, environment: &Environment) -> (PathBuf, RegistryScope) {
        let dir = root.join("app");
        std::fs::create_dir_all(&dir).unwrap();
        for name in [EXE_NAME, UNINSTALLER_NAME, LICENSE_NAME, NOTICES_NAME] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let local = environment.local_data.as_ref().unwrap();
        std::fs::create_dir_all(local.join("WebView2").join("EBWebView")).unwrap();
        std::fs::write(local.join("WebView2").join("EBWebView").join("data"), b"x").unwrap();
        std::fs::write(local.join("pomar.log"), b"log").unwrap();
        let roaming = environment.roaming_config.as_ref().unwrap();
        std::fs::create_dir_all(roaming).unwrap();
        std::fs::write(roaming.join("config.json"), b"{}").unwrap();
        assert!(register_uninstaller(&dir, "0", 1));
        assert_eq!(installed_dir(), Some(dir.clone()));
        (dir, RegistryScope)
    }

    #[test]
    fn a_full_uninstall_with_the_webview_folder_present_completes_and_removes_the_key() {
        for keep_uninstaller in [false, true] {
            let root = temp_dir(&format!("uninstall-full-{keep_uninstaller}"));
            let environment = test_environment(&root, &format!("full-{keep_uninstaller}"));
            let (dir, _scope) = seed_install(&root, &environment);
            let result = uninstall_in(&environment, &dir, true, b"", keep_uninstaller, &mut |_, _| {});
            assert_eq!(result, Ok(()), "keep_uninstaller={keep_uninstaller}");
            let local = environment.local_data.as_ref().unwrap();
            assert!(!local.exists());
            assert!(!environment.roaming_config.as_ref().unwrap().join("config.json").exists());
            assert!(!dir.join(EXE_NAME).exists());
            assert_eq!(dir.join(UNINSTALLER_NAME).exists(), keep_uninstaller);
            assert_eq!(installed_dir().is_some(), keep_uninstaller);
            let _ = std::fs::remove_dir_all(root);
        }
    }

    #[test]
    fn a_second_uninstall_after_the_first_completed_reports_not_installed() {
        let root = temp_dir("uninstall-twice");
        let environment = test_environment(&root, "twice");
        let (dir, _scope) = seed_install(&root, &environment);
        assert_eq!(uninstall_in(&environment, &dir, false, b"", false, &mut |_, _| {}), Ok(()));
        assert!(environment.roaming_config.as_ref().unwrap().join("config.json").exists());
        assert_eq!(
            uninstall_in(&environment, &dir, false, b"", false, &mut |_, _| {}),
            Err("not_installed".to_string())
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_failing_cleanup_leaves_the_executables_the_uninstaller_and_the_key_in_place_for_a_retry() {
        let root = temp_dir("uninstall-retry");
        let environment = test_environment(&root, "retry");
        let (dir, _scope) = seed_install(&root, &environment);
        let local = environment.local_data.clone().unwrap();
        let locked = {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::OpenOptions::new().read(true).share_mode(0).open(local.join("pomar.log")).unwrap()
        };
        let first = uninstall_in(&environment, &dir, false, b"", false, &mut |_, _| {});
        assert_eq!(first, Err("files_locked".to_string()));
        for name in [EXE_NAME, UNINSTALLER_NAME, LICENSE_NAME, NOTICES_NAME] {
            assert!(dir.join(name).exists(), "{name}");
        }
        assert_eq!(installed_dir(), Some(dir.clone()));
        drop(locked);
        assert_eq!(uninstall_in(&environment, &dir, false, b"", false, &mut |_, _| {}), Ok(()));
        assert_eq!(installed_dir(), None);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn pending_recovery_records_survive_the_local_cleanup() {
        let root = temp_dir("local-pending");
        for name in ["taskbar-state.json", "work-guard.json", "desktop-icons.json", "pomar.log"] {
            std::fs::write(root.join(name), b"{}").unwrap();
        }
        let guard =
            process::claim_ownership_named(&format!("Local\\PomarInstallerTest-{}-pending", std::process::id()))
                .unwrap();
        let _ = remove_local_data(&root, &guard);
        assert!(!root.join("pomar.log").exists());
        for name in ["taskbar-state.json", "work-guard.json", "desktop-icons.json"] {
            assert!(root.join(name).exists(), "{name} is a pending recovery record");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn uninstall_is_refused_before_any_deletion_while_another_instance_is_alive() {
        let root = temp_dir("uninstall-live-owner");
        let environment = test_environment(&root, "live-owner");
        let (dir, _scope) = seed_install(&root, &environment);
        let other = process::claim_ownership_named(&environment.instance_mutex).unwrap();
        let result = uninstall_in(&environment, &dir, false, b"", false, &mut |_, _| {});
        drop(other);
        assert_eq!(result, Err("other_instance_running".to_string()));
        for name in [EXE_NAME, UNINSTALLER_NAME, LICENSE_NAME, NOTICES_NAME] {
            assert!(dir.join(name).exists(), "{name}");
        }
        assert!(environment.local_data.as_ref().unwrap().join("pomar.log").exists());
        assert_eq!(installed_dir(), Some(dir));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn install_recovery_skips_when_another_instance_owns_the_records_and_holds_the_guard_otherwise() {
        let root = temp_dir("install-ownership");
        let environment = test_environment(&root, "install-ownership");
        let dir = root.join("app");
        std::fs::create_dir_all(&dir).unwrap();
        let local = environment.local_data.clone().unwrap();
        std::fs::create_dir_all(&local).unwrap();
        std::fs::write(local.join("taskbar-state.json"), b"{}").unwrap();
        let other = process::claim_ownership_named(&environment.instance_mutex).unwrap();
        assert!(stop_running(&environment, &dir, b"").unwrap().is_none());
        assert!(local.join("taskbar-state.json").exists());
        drop(other);
        assert_eq!(stop_running(&environment, &dir, b"").err(), Some("recovery_failed".to_string()));
        assert_eq!(process::live_owner_named(&environment.instance_mutex), Ok(false));
        std::fs::remove_file(local.join("taskbar-state.json")).unwrap();
        let guard = stop_running(&environment, &dir, b"").unwrap();
        assert!(guard.is_some());
        assert_eq!(process::live_owner_named(&environment.instance_mutex), Ok(true));
        drop(guard);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn local_data_with_a_redirected_webview_folder_is_reported_not_followed() {
        let root = temp_dir("local-junction");
        let outside = temp_dir("local-junction-outside");
        std::fs::write(outside.join("precious.txt"), b"keep").unwrap();
        let link = root.join("WebView2");
        let made = std::process::Command::new(paths::system_tool("cmd.exe"))
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .output()
            .unwrap();
        assert!(made.status.success());
        let guard =
            process::claim_ownership_named(&format!("Local\\PomarInstallerTest-{}-junction", std::process::id()))
                .unwrap();
        assert!(!remove_local_data(&root, &guard));
        assert!(outside.join("precious.txt").exists());
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(outside);
    }

    #[test]
    fn local_data_removal_keeps_unknown_files_and_does_not_follow_the_webview_link() {
        let root = temp_dir("local");
        std::fs::write(root.join("pomar.log"), b"log").unwrap();
        std::fs::create_dir_all(root.join("WebView2").join("inner")).unwrap();
        std::fs::write(root.join("WebView2").join("inner").join("x"), b"x").unwrap();
        std::fs::write(root.join("precious.txt"), b"keep").unwrap();
        let guard =
            process::claim_ownership_named(&format!("Local\\PomarInstallerTest-{}-plain", std::process::id())).unwrap();
        remove_local_data(&root, &guard);
        assert!(!root.join("pomar.log").exists());
        assert!(!root.join("WebView2").exists());
        assert_eq!(std::fs::read(root.join("precious.txt")).unwrap(), b"keep");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn settings_removal_keeps_the_pinned_shortcuts_folder() {
        let root = temp_dir("settings");
        std::fs::write(root.join("config.json"), b"{}").unwrap();
        std::fs::create_dir_all(root.join("Pinned")).unwrap();
        std::fs::write(root.join("Pinned").join("App.lnk"), b"lnk").unwrap();
        remove_settings(&root);
        assert!(!root.join("config.json").exists());
        assert!(root.join("Pinned").join("App.lnk").exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn uninstall_refuses_a_folder_that_is_not_an_install() {
        let root = temp_dir("notinstalled");
        let mut calls = 0;
        let result = run_uninstall(&root, false, b"", false, &mut |_, _| calls += 1);
        assert_eq!(result, Err("not_installed".into()));
        assert_eq!(calls, 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_preexisting_pomar_exe_in_the_target_is_never_executed_or_touched() {
        let root = temp_dir("sentinel");
        let marker = root.join("ran.txt");
        let sentinel = root.join(EXE_NAME);
        std::fs::write(&sentinel, b"not an executable").unwrap();
        assert_eq!(process::stop_installed(&sentinel), Ok(()));
        assert!(!marker.exists());
        assert_eq!(std::fs::read(&sentinel).unwrap(), b"not an executable");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn step_keys_are_stable() {
        assert_eq!(Step::Files.key(), "files");
        assert_eq!(Step::Done.key(), "done");
    }
}
