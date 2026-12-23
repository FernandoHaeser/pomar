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

fn is_reparse_point(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_attributes() & 0x400 != 0)
}

fn overlaps(a: &Path, b: &Path) -> bool {
    let left = crate::process::normalize(&a.to_string_lossy());
    let right = crate::process::normalize(&b.to_string_lossy());
    let left = left.trim_end_matches('\\');
    let right = right.trim_end_matches('\\');
    left == right || left.starts_with(&format!("{right}\\")) || right.starts_with(&format!("{left}\\"))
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
    if is_reparse_point(&dir) {
        return Err("folder_unsafe");
    }
    if !dir.exists() {
        return Ok(dir);
    }
    if registered.is_some_and(|known| {
        overlaps(known, &dir) && crate::process::same_image(&known.to_string_lossy(), &dir.to_string_lossy())
    }) {
        return Ok(dir);
    }
    let is_empty = std::fs::read_dir(&dir).is_ok_and(|mut entries| entries.next().is_none());
    if is_empty { Ok(dir) } else { Err("folder_not_empty") }
}

pub fn validate_uninstall_target(path: &Path, registered: Option<&Path>) -> Result<PathBuf, &'static str> {
    let dir = validate_install_dir(path)?;
    let proven =
        registered.is_some_and(|known| crate::process::same_image(&known.to_string_lossy(), &dir.to_string_lossy()));
    if !proven {
        return Err("not_installed");
    }
    if is_reparse_point(&dir) {
        return Err("folder_unsafe");
    }
    if !dir.join(UNINSTALLER_NAME).is_file() && !dir.join(EXE_NAME).is_file() {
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
        assert_eq!(std::fs::read(dir.join("LICENSE.txt")).unwrap(), b"theirs");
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
