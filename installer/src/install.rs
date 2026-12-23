use crate::args::Options;
use crate::paths::{self, EXE_NAME, LICENSE_NAME, UNINSTALLER_NAME};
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
    pub version: &'a str,
}

pub fn stop_running(dir: &Path, payload_exe: &[u8]) -> Result<(), String> {
    process::stop_installed(&dir.join(EXE_NAME))?;
    process::restore_with_embedded(payload_exe)
}

pub fn write_files(dir: &Path, payload: &Payload, self_exe: &Path) -> Result<(), String> {
    if payload.exe.is_empty() {
        return Err("payload_missing".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    std::fs::write(dir.join(EXE_NAME), payload.exe).map_err(|e| format!("write {EXE_NAME}: {e}"))?;
    std::fs::write(dir.join(LICENSE_NAME), payload.license).map_err(|e| format!("write {LICENSE_NAME}: {e}"))?;
    let uninstaller = dir.join(UNINSTALLER_NAME);
    if self_exe != uninstaller {
        std::fs::copy(self_exe, &uninstaller).map_err(|e| format!("write {UNINSTALLER_NAME}: {e}"))?;
    }
    Ok(())
}

pub fn merge_hide_taskbar(config_path: &Path, hide: bool) -> Result<(), String> {
    let mut root: serde_json::Value = std::fs::read_to_string(config_path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .filter(|value: &serde_json::Value| value.is_object())
        .unwrap_or_else(|| serde_json::json!({}));
    root.as_object_mut().expect("object").insert("hide_windows_taskbar".into(), hide.into());
    if let Some(parent) = config_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    std::fs::write(config_path, text).map_err(|e| e.to_string())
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

pub fn run_install(
    dir: &Path,
    options: &Options,
    payload: &Payload,
    self_exe: &Path,
    report: &mut dyn FnMut(Step, u8),
) -> Result<(), String> {
    report(Step::Stop, 5);
    stop_running(dir, payload.exe)?;

    report(Step::Files, 20);
    write_files(dir, payload, self_exe)?;

    report(Step::Shortcuts, 50);
    let exe = dir.join(EXE_NAME);
    if let Some(link) = paths::start_menu_shortcut() {
        shell::create_shortcut(&link, &exe, dir, "Pomar")?;
    }
    if options.desktop_shortcut
        && let Some(link) = paths::desktop_shortcut()
    {
        shell::create_shortcut(&link, &exe, dir, "Pomar")?;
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

pub fn remove_installed_files(dir: &Path) {
    for name in [EXE_NAME, LICENSE_NAME, UNINSTALLER_NAME] {
        let _ = std::fs::remove_file(dir.join(name));
    }
    let _ = std::fs::remove_dir(dir);
}

pub fn run_uninstall(
    dir: &Path,
    remove_settings: bool,
    payload_exe: &[u8],
    report: &mut dyn FnMut(Step, u8),
) -> Result<(), String> {
    if !dir.join(UNINSTALLER_NAME).exists() && !dir.join(EXE_NAME).exists() {
        return Err("not_installed".into());
    }
    report(Step::Stop, 10);
    stop_running(dir, payload_exe)?;

    report(Step::Shortcuts, 35);
    if let Some(link) = paths::start_menu_shortcut() {
        let _ = std::fs::remove_file(link);
    }
    if let Some(link) = paths::desktop_shortcut() {
        let _ = std::fs::remove_file(link);
    }

    report(Step::Registry, 55);
    let exe = dir.join(EXE_NAME).to_string_lossy().to_string();
    if registry::get_string(registry::RUN_KEY, paths::APP_NAME).is_some_and(|value| value.contains(&exe)) {
        registry::delete_value(registry::RUN_KEY, paths::APP_NAME);
    }
    registry::delete_key(registry::UNINSTALL_KEY);

    report(Step::Files, 75);
    remove_installed_files(dir);
    if let Some(local) = paths::local_data_dir() {
        let _ = std::fs::remove_dir_all(local);
    }

    report(Step::Settings, 90);
    if remove_settings && let Some(config) = paths::roaming_config_dir() {
        let _ = std::fs::remove_dir_all(config);
    }

    report(Step::Done, 100);
    Ok(())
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
        let payload = Payload { exe: b"app-bytes", license: "license text", version: "1.2.3" };
        write_files(&target, &payload, &fake_self).unwrap();
        assert_eq!(std::fs::read(target.join(EXE_NAME)).unwrap(), b"app-bytes");
        assert_eq!(std::fs::read_to_string(target.join(LICENSE_NAME)).unwrap(), "license text");
        assert_eq!(std::fs::read(target.join(UNINSTALLER_NAME)).unwrap(), b"installer-bytes");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn empty_payload_is_rejected() {
        let root = temp_dir("empty");
        let payload = Payload { exe: b"", license: "", version: "0" };
        assert_eq!(write_files(&root.join("app"), &payload, &root.join("x.exe")), Err("payload_missing".into()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn hide_taskbar_merge_keeps_other_keys() {
        let root = temp_dir("config");
        let config = root.join("config.json");
        std::fs::write(&config, r#"{"dock":{"icon_size":70},"apps":[]}"#).unwrap();
        merge_hide_taskbar(&config, false).unwrap();
        let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
        assert_eq!(saved["hide_windows_taskbar"], false);
        assert_eq!(saved["dock"]["icon_size"], 70);
        let fresh = root.join("new").join("config.json");
        merge_hide_taskbar(&fresh, true).unwrap();
        let created: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&fresh).unwrap()).unwrap();
        assert_eq!(created["hide_windows_taskbar"], true);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn remove_installed_files_only_removes_known_files() {
        let root = temp_dir("remove");
        std::fs::write(root.join(EXE_NAME), b"a").unwrap();
        std::fs::write(root.join(UNINSTALLER_NAME), b"b").unwrap();
        std::fs::write(root.join("user-notes.txt"), b"keep me").unwrap();
        remove_installed_files(&root);
        assert!(!root.join(EXE_NAME).exists());
        assert!(root.join("user-notes.txt").exists());
        assert!(root.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn uninstall_refuses_a_folder_that_is_not_an_install() {
        let root = temp_dir("notinstalled");
        let mut calls = 0;
        let result = run_uninstall(&root, false, b"", &mut |_, _| calls += 1);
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
