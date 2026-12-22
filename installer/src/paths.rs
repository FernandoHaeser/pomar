use std::path::{Component, Path, PathBuf};

pub const APP_NAME: &str = "Pomar";
pub const EXE_NAME: &str = "pomar.exe";
pub const UNINSTALLER_NAME: &str = "uninstall.exe";
pub const LICENSE_NAME: &str = "LICENSE.txt";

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

    #[test]
    fn default_dir_ends_with_pomar() {
        assert!(
            default_install_dir().ends_with("Programs\\Pomar") || default_install_dir().ends_with("Programs/Pomar")
        );
    }
}
