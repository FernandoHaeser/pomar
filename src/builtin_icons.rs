use base64::Engine;

const ICONS: [(&[&str], &str); 6] = [
    (&["calc", "calculator", "calculatorapp"], include_str!("../assets/icons/calculator.svg")),
    (&["cmd", "wt", "windowsterminal", "powershell", "pwsh"], include_str!("../assets/icons/terminal.svg")),
    (&["notepad"], include_str!("../assets/icons/notepad.svg")),
    (
        &["systemsettings", "ms-settings", "control", "immersivecontrolpanel"],
        include_str!("../assets/icons/settings.svg"),
    ),
    (&["pomar:settings"], include_str!("../assets/icons/pomar.svg")),
    (&["mspaint", "paint"], include_str!("../assets/icons/paint.svg")),
];

pub fn stem(path: &str) -> String {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let stem = name.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(name);
    stem.to_ascii_lowercase()
}

pub fn builtin_icon(path: &str) -> Option<String> {
    let mut stem = stem(path);
    if stem.starts_with("ms-settings") {
        stem = "ms-settings".to_string();
    }
    let (_, svg) = ICONS.iter().find(|(names, _)| names.contains(&stem.as_str()))?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(svg.as_bytes());
    Some(format!("data:image/svg+xml;base64,{encoded}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_apps_get_own_icons_regardless_of_case_and_folder() {
        assert!(builtin_icon("C:\\Windows\\System32\\calc.exe").is_some());
        assert!(builtin_icon("C:\\WINDOWS\\System32\\CMD.EXE").is_some());
        assert!(builtin_icon("%WINDIR%\\notepad.exe").is_some());
        assert!(builtin_icon("C:\\Windows\\ImmersiveControlPanel\\SystemSettings.exe").is_some());
    }

    #[test]
    fn windows_settings_variants_share_the_own_icon() {
        assert_eq!(builtin_icon("ms-settings:display"), builtin_icon("ms-settings:"));
        assert!(builtin_icon("ms-settings:display").is_some());
        assert!(builtin_icon("C:\\Windows\\System32\\control.exe").is_some());
    }

    #[test]
    fn pomar_item_uses_the_brand_symbol() {
        assert!(builtin_icon("pomar:settings").is_some());
    }

    #[test]
    fn unknown_apps_keep_their_own_icon() {
        assert!(builtin_icon("C:\\Program Files\\App\\app.exe").is_none());
        assert!(builtin_icon("C:\\Windows\\explorer.exe").is_none());
    }

    #[test]
    fn stem_handles_missing_extension() {
        assert_eq!(stem("C:\\x\\Tool"), "tool");
        assert_eq!(stem("a/b/c.EXE"), "c");
    }
}
