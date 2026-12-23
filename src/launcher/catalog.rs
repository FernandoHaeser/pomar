#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cmd {
    Quit,
    PomarSettings,
    ToggleDock,
    ToggleTheme,
    WifiOn,
    WifiOff,
    BluetoothOn,
    BluetoothOff,
    ReloadConfig,
    ConfigFolder,
    ClearHistory,
}

pub struct CommandEntry {
    pub id: &'static str,
    pub title: &'static str,
    pub keywords: &'static str,
    pub cmd: Cmd,
}

pub const COMMANDS: &[CommandEntry] = &[
    CommandEntry {
        id: "cmd:settings",
        title: "Pomar Settings",
        keywords: "preferences options configuracoes ajustes",
        cmd: Cmd::PomarSettings,
    },
    CommandEntry {
        id: "cmd:dock",
        title: "Show or Hide Dock",
        keywords: "dock hide show esconder mostrar",
        cmd: Cmd::ToggleDock,
    },
    CommandEntry {
        id: "cmd:theme",
        title: "Toggle Dark Mode",
        keywords: "theme appearance dark light tema escuro claro",
        cmd: Cmd::ToggleTheme,
    },
    CommandEntry {
        id: "cmd:wifi-on",
        title: "Turn Wi-Fi On",
        keywords: "wifi wireless network ligar",
        cmd: Cmd::WifiOn,
    },
    CommandEntry {
        id: "cmd:wifi-off",
        title: "Turn Wi-Fi Off",
        keywords: "wifi wireless network desligar",
        cmd: Cmd::WifiOff,
    },
    CommandEntry {
        id: "cmd:bluetooth-on",
        title: "Turn Bluetooth On",
        keywords: "bluetooth ligar",
        cmd: Cmd::BluetoothOn,
    },
    CommandEntry {
        id: "cmd:bluetooth-off",
        title: "Turn Bluetooth Off",
        keywords: "bluetooth desligar",
        cmd: Cmd::BluetoothOff,
    },
    CommandEntry {
        id: "cmd:reload",
        title: "Reload Pomar Config",
        keywords: "refresh recarregar",
        cmd: Cmd::ReloadConfig,
    },
    CommandEntry {
        id: "cmd:folder",
        title: "Open Pomar Config Folder",
        keywords: "config json pasta",
        cmd: Cmd::ConfigFolder,
    },
    CommandEntry {
        id: "cmd:history",
        title: "Clear Launcher History",
        keywords: "privacy recent limpar historico",
        cmd: Cmd::ClearHistory,
    },
    CommandEntry { id: "cmd:quit", title: "Quit Pomar", keywords: "exit close sair fechar", cmd: Cmd::Quit },
];

pub struct SettingPage {
    pub title: &'static str,
    pub uri: &'static str,
    pub keywords: &'static str,
}

pub const SETTING_PAGES: &[SettingPage] = &[
    SettingPage { title: "Wi-Fi", uri: "ms-settings:network-wifi", keywords: "wireless network internet rede" },
    SettingPage { title: "Bluetooth & devices", uri: "ms-settings:bluetooth", keywords: "pair dispositivos pareados" },
    SettingPage { title: "Network & internet", uri: "ms-settings:network", keywords: "ethernet vpn proxy rede" },
    SettingPage { title: "Airplane mode", uri: "ms-settings:network-airplanemode", keywords: "modo aviao" },
    SettingPage {
        title: "Display",
        uri: "ms-settings:display",
        keywords: "screen resolution scale brightness night light tela resolucao brilho",
    },
    SettingPage { title: "Sound", uri: "ms-settings:sound", keywords: "volume audio speakers microphone som" },
    SettingPage { title: "Notifications", uri: "ms-settings:notifications", keywords: "notificacoes alerts" },
    SettingPage {
        title: "Focus",
        uri: "ms-settings:quietmomentshome",
        keywords: "do not disturb nao perturbe concentracao",
    },
    SettingPage {
        title: "Power & battery",
        uri: "ms-settings:powersleep",
        keywords: "sleep energia bateria suspensao",
    },
    SettingPage { title: "Storage", uri: "ms-settings:storagesense", keywords: "disk space armazenamento disco" },
    SettingPage { title: "Personalization", uri: "ms-settings:personalization", keywords: "personalizacao" },
    SettingPage {
        title: "Background",
        uri: "ms-settings:personalization-background",
        keywords: "wallpaper desktop plano de fundo papel de parede",
    },
    SettingPage { title: "Colors", uri: "ms-settings:colors", keywords: "dark mode theme accent cores tema escuro" },
    SettingPage { title: "Themes", uri: "ms-settings:themes", keywords: "temas" },
    SettingPage { title: "Lock screen", uri: "ms-settings:lockscreen", keywords: "tela de bloqueio" },
    SettingPage { title: "Taskbar", uri: "ms-settings:taskbar", keywords: "barra de tarefas" },
    SettingPage { title: "Start", uri: "ms-settings:personalization-start", keywords: "menu iniciar" },
    SettingPage { title: "Fonts", uri: "ms-settings:fonts", keywords: "fontes tipografia" },
    SettingPage {
        title: "Apps & features",
        uri: "ms-settings:appsfeatures",
        keywords: "uninstall programs aplicativos desinstalar programas",
    },
    SettingPage { title: "Default apps", uri: "ms-settings:defaultapps", keywords: "aplicativos padrao browser" },
    SettingPage { title: "Startup apps", uri: "ms-settings:startupapps", keywords: "autostart inicializacao" },
    SettingPage { title: "Accounts", uri: "ms-settings:yourinfo", keywords: "profile user contas perfil" },
    SettingPage { title: "Sign-in options", uri: "ms-settings:signinoptions", keywords: "password pin hello senha" },
    SettingPage {
        title: "Time & language",
        uri: "ms-settings:dateandtime",
        keywords: "clock date timezone data hora fuso",
    },
    SettingPage { title: "Language & region", uri: "ms-settings:regionlanguage", keywords: "idioma regiao" },
    SettingPage { title: "Typing", uri: "ms-settings:typing", keywords: "keyboard autocorrect teclado digitacao" },
    SettingPage { title: "Mouse", uri: "ms-settings:mousetouchpad", keywords: "pointer cursor mouse ponteiro" },
    SettingPage { title: "Touchpad", uri: "ms-settings:devices-touchpad", keywords: "gestures gestos" },
    SettingPage { title: "Printers & scanners", uri: "ms-settings:printers", keywords: "impressoras" },
    SettingPage { title: "Accessibility", uri: "ms-settings:easeofaccess", keywords: "acessibilidade" },
    SettingPage { title: "Privacy & security", uri: "ms-settings:privacy", keywords: "privacidade seguranca" },
    SettingPage { title: "Location privacy", uri: "ms-settings:privacy-location", keywords: "localizacao" },
    SettingPage { title: "Camera privacy", uri: "ms-settings:privacy-webcam", keywords: "webcam camera" },
    SettingPage { title: "Microphone privacy", uri: "ms-settings:privacy-microphone", keywords: "microfone" },
    SettingPage { title: "Windows Update", uri: "ms-settings:windowsupdate", keywords: "updates atualizacoes" },
    SettingPage {
        title: "Windows Security",
        uri: "windowsdefender:",
        keywords: "antivirus defender firewall seguranca",
    },
    SettingPage { title: "Recovery", uri: "ms-settings:recovery", keywords: "reset pc restaurar" },
    SettingPage {
        title: "About this PC",
        uri: "ms-settings:about",
        keywords: "system info device name sobre computador",
    },
    SettingPage { title: "Multitasking", uri: "ms-settings:multitasking", keywords: "snap windows desktops" },
    SettingPage { title: "Clipboard", uri: "ms-settings:clipboard", keywords: "area de transferencia" },
    SettingPage { title: "Optional features", uri: "ms-settings:optionalfeatures", keywords: "recursos opcionais" },
    SettingPage { title: "Windows Settings", uri: "ms-settings:", keywords: "configuracoes do windows system" },
];

pub fn web_search_url(query: &str) -> String {
    format!("https://duckduckgo.com/?q={}", percent_encode(query))
}

pub fn percent_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => encoded.push(byte as char),
            b' ' => encoded.push('+'),
            other => encoded.push_str(&format!("%{other:02X}")),
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_is_percent_encoded_for_the_web_search() {
        assert_eq!(percent_encode("rust lang"), "rust+lang");
        assert_eq!(percent_encode("a&b=c"), "a%26b%3Dc");
        assert_eq!(percent_encode("caf\u{e9}"), "caf%C3%A9");
        assert_eq!(web_search_url("x y"), "https://duckduckgo.com/?q=x+y");
    }

    #[test]
    fn catalog_ids_are_unique_and_pages_use_known_schemes() {
        let mut ids: Vec<&str> = COMMANDS.iter().map(|c| c.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), COMMANDS.len());
        assert!(SETTING_PAGES.iter().all(|p| p.uri.starts_with("ms-settings:") || p.uri == "windowsdefender:"));
    }
}
