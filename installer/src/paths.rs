use std::path::{Component, Path, PathBuf};

pub const APP_NAME: &str = "Pomar";
pub const EXE_NAME: &str = "pomar.exe";
pub const UNINSTALLER_NAME: &str = "uninstall.exe";
pub const LICENSE_NAME: &str = "LICENSE.txt";
pub const NOTICES_NAME: &str = "THIRD-PARTY-NOTICES.txt";

pub fn default_install_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("Programs").join(APP_NAME)
}

pub fn validate_install_dir(path: &Path) -> Result<PathBuf, &'static str> {
    if !path.is_absolute() {
        return Err("path_not_absolute");
    }
    if path.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir)) {
        return Err("path_not_clean");
    }
    if path.to_string_lossy().starts_with("\\\\") {
        return Err("path_not_local");
    }
    let depth = path.components().filter(|c| matches!(c, Component::Normal(_))).count();
    if depth < 2 {
        return Err("path_too_shallow");
    }
    Ok(path.to_path_buf())
}

pub const KNOWN_FILES: [&str; 4] = [EXE_NAME, LICENSE_NAME, NOTICES_NAME, UNINSTALLER_NAME];

pub fn is_reparse_point(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_attributes() & 0x400 != 0)
}

pub fn canonical_key(path: &Path) -> String {
    let mut existing = path.to_path_buf();
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let base = loop {
        if let Ok(canonical) = std::fs::canonicalize(&existing) {
            break canonical;
        }
        match (existing.file_name().map(|n| n.to_owned()), existing.parent().map(Path::to_path_buf)) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                existing = parent;
            }
            _ => break existing,
        }
    };
    let mut full = base;
    for name in rest.iter().rev() {
        full.push(name);
    }
    let text = full.to_string_lossy().replace('/', "\\");
    let text = match text.strip_prefix(r"\\?\UNC\") {
        Some(unc) => format!(r"\\{unc}"),
        None => text.trim_start_matches(r"\\?\").to_string(),
    };
    text.trim_end_matches('\\').to_lowercase()
}

pub fn same_location(a: &Path, b: &Path) -> bool {
    canonical_key(a) == canonical_key(b)
}

pub fn chain_has_redirect(path: &Path) -> bool {
    path.ancestors().any(|ancestor| ancestor.exists() && is_reparse_point(ancestor))
}

fn overlaps(a: &Path, b: &Path) -> bool {
    let left = canonical_key(a);
    let right = canonical_key(b);
    left == right || left.starts_with(&format!("{right}\\")) || right.starts_with(&format!("{left}\\"))
}

pub fn contains_only_known_files(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else { return false };
    for entry in entries {
        let Ok(entry) = entry else { return false };
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let known = KNOWN_FILES.iter().any(|k| k.to_lowercase() == name);
        let regular = entry.file_type().is_ok_and(|t| t.is_file()) && !is_reparse_point(&entry.path());
        if !known || !regular {
            return false;
        }
    }
    true
}

pub fn validate_install_target(
    path: &Path,
    registered: Option<&Path>,
    reserved: &[PathBuf],
) -> Result<PathBuf, &'static str> {
    let dir = validate_install_dir(path)?;
    if reserved.iter().any(|r| overlaps(&dir, r)) {
        return Err("folder_reserved");
    }
    if chain_has_redirect(&dir) {
        return Err("folder_unsafe");
    }
    if !dir.exists() {
        return Ok(dir);
    }
    if !dir.is_dir() {
        return Err("folder_not_empty");
    }
    let is_empty = std::fs::read_dir(&dir).is_ok_and(|mut entries| entries.next().is_none());
    if is_empty {
        return Ok(dir);
    }
    if registered.is_some_and(|known| same_location(known, &dir)) && contains_only_known_files(&dir) {
        return Ok(dir);
    }
    Err("folder_not_empty")
}

pub fn confirm_reserved_target(dir: &Path, expected_key: &str) -> Result<(), &'static str> {
    if chain_has_redirect(dir) || canonical_key(dir) != expected_key {
        return Err("folder_unsafe");
    }
    Ok(())
}

pub fn validate_uninstall_target(path: &Path, registered: Option<&Path>) -> Result<PathBuf, &'static str> {
    let dir = validate_install_dir(path)?;
    let proven = registered.is_some_and(|known| same_location(known, &dir));
    if !proven {
        return Err("not_installed");
    }
    if chain_has_redirect(&dir) {
        return Err("folder_unsafe");
    }
    let regular = |name: &str| {
        let file = dir.join(name);
        file.is_file() && !is_reparse_point(&file)
    };
    if !regular(UNINSTALLER_NAME) && !regular(EXE_NAME) {
        return Err("not_installed");
    }
    Ok(dir)
}

pub fn reserved_dirs() -> Vec<PathBuf> {
    [local_data_dir(), roaming_config_dir()].into_iter().flatten().collect()
}

pub fn start_menu_shortcut() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|base| {
        PathBuf::from(base).join("Microsoft").join("Windows").join("Start Menu").join("Programs").join("Pomar.lnk")
    })
}

pub fn desktop_shortcut() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|base| PathBuf::from(base).join("Desktop").join("Pomar.lnk"))
}

pub fn roaming_config_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|base| PathBuf::from(base).join(APP_NAME))
}

pub fn local_data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join(APP_NAME))
}

pub fn system_tool(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_normal_absolute_folder() {
        assert!(validate_install_dir(Path::new("C:\\Users\\me\\Apps\\Pomar")).is_ok());
    }

    #[test]
    fn rejects_relative_and_traversal_paths() {
        assert_eq!(validate_install_dir(Path::new("Pomar")), Err("path_not_absolute"));
        assert_eq!(validate_install_dir(Path::new("C:\\Apps\\..\\Windows")), Err("path_not_clean"));
    }

    #[test]
    fn rejects_drive_roots_and_unc() {
        assert_eq!(validate_install_dir(Path::new("C:\\")), Err("path_too_shallow"));
        assert_eq!(validate_install_dir(Path::new("C:\\Apps")), Err("path_too_shallow"));
        assert_eq!(validate_install_dir(Path::new("C:\\Apps\\Pomar")), Ok(PathBuf::from("C:\\Apps\\Pomar")));
        assert_eq!(validate_install_dir(Path::new("\\\\server\\share\\Pomar")), Err("path_not_local"));
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pomar-paths-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn new_and_empty_folders_are_accepted() {
        let fresh = scratch("fresh").join("Apps").join("Pomar");
        assert_eq!(validate_install_target(&fresh, None, &[]), Ok(fresh.clone()));
        std::fs::create_dir_all(&fresh).unwrap();
        assert_eq!(validate_install_target(&fresh, None, &[]), Ok(fresh.clone()));
        let _ = std::fs::remove_dir_all(fresh.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn a_folder_with_other_files_is_refused_unless_it_is_the_registered_install() {
        let root = scratch("foreign");
        let dir = root.join("Apps").join("OtherProduct");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("LICENSE.txt"), b"theirs").unwrap();
        assert_eq!(validate_install_target(&dir, None, &[]), Err("folder_not_empty"));
        assert_eq!(validate_install_target(&dir, Some(&root.join("elsewhere")), &[]), Err("folder_not_empty"));
        assert_eq!(validate_install_target(&dir, Some(&dir), &[]), Ok(dir.clone()));
        std::fs::write(dir.join("notes.txt"), b"mine").unwrap();
        assert_eq!(validate_install_target(&dir, Some(&dir), &[]), Err("folder_not_empty"));
        assert_eq!(std::fs::read(dir.join("LICENSE.txt")).unwrap(), b"theirs");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_stale_registry_key_does_not_allow_a_folder_with_unknown_content() {
        let root = scratch("stale-key");
        let dir = root.join("Apps").join("Pomar");
        std::fs::create_dir_all(dir.join("Documents")).unwrap();
        std::fs::write(dir.join(EXE_NAME), b"x").unwrap();
        assert_eq!(validate_install_target(&dir, Some(&dir), &[]), Err("folder_not_empty"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn path_comparison_is_canonical_for_case_prefix_and_short_names() {
        let root = scratch("canonical");
        let dir = root.join("Long Folder Name").join("Pomar");
        std::fs::create_dir_all(&dir).unwrap();
        let upper = PathBuf::from(dir.to_string_lossy().to_uppercase());
        assert!(same_location(&dir, &upper));
        let verbatim = PathBuf::from(format!(r"\\?\{}", dir.display()));
        assert!(same_location(&dir, &verbatim));
        let short = std::process::Command::new(system_tool("cmd.exe"))
            .args(["/C", "for", "%I", "in"])
            .arg(format!("(\"{}\")", dir.display()))
            .args(["do", "@echo", "%~sI"])
            .output()
            .unwrap();
        let short = String::from_utf8_lossy(&short.stdout).trim().to_string();
        if !short.is_empty() && std::path::Path::new(&short).exists() {
            assert!(same_location(&dir, Path::new(&short)));
        }
        assert!(!same_location(&dir, &root.join("Other")));
        let _ = std::fs::remove_dir_all(root);
    }

    fn make_junction(link: &Path, real: &Path) {
        let status = std::process::Command::new(system_tool("cmd.exe"))
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(real)
            .output()
            .unwrap();
        assert!(status.status.success());
    }

    #[test]
    fn a_junction_in_an_ancestor_is_refused_for_install_and_uninstall() {
        let root = scratch("ancestor-junction");
        let real = root.join("real");
        std::fs::create_dir_all(real.join("Pomar")).unwrap();
        std::fs::write(real.join("Pomar").join(EXE_NAME), b"x").unwrap();
        let link = root.join("link");
        make_junction(&link, &real);
        let through = link.join("Pomar");
        assert_eq!(validate_install_target(&through, Some(&through), &[]), Err("folder_unsafe"));
        assert_eq!(validate_uninstall_target(&through, Some(&through)), Err("folder_unsafe"));
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_known_file_that_is_a_link_makes_the_folder_unknown() {
        let root = scratch("file-link");
        let dir = root.join("Apps").join("Pomar");
        std::fs::create_dir_all(&dir).unwrap();
        let outside = root.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        let link = dir.join(NOTICES_NAME);
        make_junction(&link, &outside);
        assert_eq!(validate_install_target(&dir, Some(&dir), &[]), Err("folder_not_empty"));
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_target_swapped_after_validation_is_detected() {
        let root = scratch("swap");
        let dir = root.join("Apps").join("Pomar");
        std::fs::create_dir_all(&dir).unwrap();
        let key = canonical_key(&dir);
        assert_eq!(confirm_reserved_target(&dir, &key), Ok(()));
        std::fs::remove_dir(&dir).unwrap();
        let other = root.join("Elsewhere");
        std::fs::create_dir_all(&other).unwrap();
        make_junction(&dir, &other);
        assert_eq!(confirm_reserved_target(&dir, &key), Err("folder_unsafe"));
        let _ = std::fs::remove_dir(&dir);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn data_folders_and_their_parents_and_children_are_reserved() {
        let root = scratch("reserved");
        let data = root.join("Local").join("Pomar");
        let reserved = vec![data.clone()];
        assert_eq!(validate_install_target(&data, None, &reserved), Err("folder_reserved"));
        assert_eq!(validate_install_target(&data.join("inner"), None, &reserved), Err("folder_reserved"));
        assert_eq!(validate_install_target(&root.join("Local"), None, &reserved), Err("folder_reserved"));
    }

    #[test]
    fn junctions_are_refused() {
        let root = scratch("junction");
        let real = root.join("real").join("dir");
        std::fs::create_dir_all(&real).unwrap();
        let link = root.join("link").join("Pomar");
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        let status = std::process::Command::new(system_tool("cmd.exe"))
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&real)
            .output()
            .unwrap();
        assert!(status.status.success());
        assert_eq!(validate_install_target(&link, None, &[]), Err("folder_unsafe"));
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn uninstall_needs_the_registered_folder_and_installed_files() {
        let root = scratch("uninstall");
        let dir = root.join("Apps").join("Pomar");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(validate_uninstall_target(&dir, Some(&dir)), Err("not_installed"));
        std::fs::write(dir.join(EXE_NAME), b"x").unwrap();
        assert_eq!(validate_uninstall_target(&dir, None), Err("not_installed"));
        assert_eq!(validate_uninstall_target(&dir, Some(&root.join("other"))), Err("not_installed"));
        assert_eq!(validate_uninstall_target(&dir, Some(&dir)), Ok(dir.clone()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn default_dir_ends_with_pomar() {
        assert!(
            default_install_dir().ends_with("Programs\\Pomar") || default_install_dir().ends_with("Programs/Pomar")
        );
    }
}
