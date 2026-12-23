use serde::Serialize;

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct MenuItem {
    pub id: String,
    pub label: String,
    pub checked: bool,
    pub separator: bool,
    pub header: bool,
}

impl MenuItem {
    fn action(id: &str, label: &str) -> MenuItem {
        MenuItem { id: id.into(), label: label.into(), checked: false, separator: false, header: false }
    }

    fn toggle(id: &str, label: &str, checked: bool) -> MenuItem {
        MenuItem { checked, ..MenuItem::action(id, label) }
    }

    fn separator() -> MenuItem {
        MenuItem { separator: true, ..MenuItem::action("", "") }
    }

    fn header(label: &str) -> MenuItem {
        MenuItem { header: true, ..MenuItem::action("", label) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    Portuguese,
}

const PRIMARY_LANGUAGE_PORTUGUESE: u16 = 0x16;

pub fn language_from_lang_id(lang_id: u16) -> Language {
    if lang_id & 0x3ff == PRIMARY_LANGUAGE_PORTUGUESE { Language::Portuguese } else { Language::English }
}

pub fn resolve_language(setting: &str) -> Language {
    match setting.to_lowercase().as_str() {
        "pt" | "pt-br" | "pt-pt" => Language::Portuguese,
        "en" | "en-us" | "en-gb" => Language::English,
        _ => system_language(),
    }
}

pub fn system_language() -> Language {
    language_from_lang_id(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() })
}

struct ItemLabels {
    open: &'static str,
    keep: &'static str,
    remove: &'static str,
    reload: &'static str,
    folder: &'static str,
    quit: &'static str,
}

fn item_labels(language: Language) -> ItemLabels {
    match language {
        Language::English => ItemLabels {
            open: "Open",
            keep: "Keep in Dock",
            remove: "Remove from Dock",
            reload: "Reload config",
            folder: "Open config folder",
            quit: "Quit Pomar",
        },
        Language::Portuguese => ItemLabels {
            open: "Abrir",
            keep: "Manter no dock",
            remove: "Remover do dock",
            reload: "Recarregar configuração",
            folder: "Abrir pasta de configuração",
            quit: "Sair do Pomar",
        },
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MenuKind {
    Item(Option<String>),
    Dock,
    Tray,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MenuChoice {
    Open,
    Pin,
    Unpin,
    Reload,
    OpenConfigFolder,
    Quit,
    ToggleAutoHide,
    ToggleMagnification,
    Position(&'static str),
    Settings,
    ToggleDock,
    ToggleAutostart,
}

pub struct DockMenuState {
    pub auto_hide: bool,
    pub magnification: bool,
    pub position: String,
}

pub fn item_menu(on_item: bool, pinned: Option<bool>, language: Language) -> Vec<MenuItem> {
    let labels = item_labels(language);
    let mut items = Vec::new();
    if on_item {
        items.push(MenuItem::action("open", labels.open));
        match pinned {
            Some(true) => items.push(MenuItem::action("unpin", labels.remove)),
            Some(false) => items.push(MenuItem::action("pin", labels.keep)),
            None => {}
        }
        items.push(MenuItem::separator());
    }
    items.push(MenuItem::action("reload", labels.reload));
    items.push(MenuItem::action("folder", labels.folder));
    items.push(MenuItem::separator());
    items.push(MenuItem::action("quit", labels.quit));
    items
}

pub fn dock_menu(state: &DockMenuState) -> Vec<MenuItem> {
    vec![
        MenuItem::toggle("dock.auto_hide", "Automatically hide and show", state.auto_hide),
        MenuItem::toggle("dock.magnification", "Magnification", state.magnification),
        MenuItem::separator(),
        MenuItem::header("Position on screen"),
        MenuItem::toggle("dock.position.left", "Left", state.position == "left"),
        MenuItem::toggle("dock.position.bottom", "Bottom", state.position == "bottom"),
        MenuItem::toggle("dock.position.right", "Right", state.position == "right"),
        MenuItem::separator(),
        MenuItem::action("settings", "Dock settings..."),
    ]
}

pub fn tray_menu(dock_visible: bool, autostart: bool) -> Vec<MenuItem> {
    vec![
        MenuItem::action("settings", "Settings..."),
        MenuItem::toggle("tray.dock", "Show dock", dock_visible),
        MenuItem::toggle("tray.autostart", "Start with Windows", autostart),
        MenuItem::action("folder", "Open config folder"),
        MenuItem::separator(),
        MenuItem::action("quit", "Quit Pomar"),
    ]
}

pub fn choice_for_id(id: &str) -> Option<MenuChoice> {
    match id {
        "open" => Some(MenuChoice::Open),
        "pin" => Some(MenuChoice::Pin),
        "unpin" => Some(MenuChoice::Unpin),
        "reload" => Some(MenuChoice::Reload),
        "folder" => Some(MenuChoice::OpenConfigFolder),
        "quit" => Some(MenuChoice::Quit),
        "settings" => Some(MenuChoice::Settings),
        "dock.auto_hide" => Some(MenuChoice::ToggleAutoHide),
        "dock.magnification" => Some(MenuChoice::ToggleMagnification),
        "dock.position.left" => Some(MenuChoice::Position("left")),
        "dock.position.bottom" => Some(MenuChoice::Position("bottom")),
        "dock.position.right" => Some(MenuChoice::Position("right")),
        "tray.dock" => Some(MenuChoice::ToggleDock),
        "tray.autostart" => Some(MenuChoice::ToggleAutostart),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actionable_ids(items: &[MenuItem]) -> Vec<&str> {
        items.iter().filter(|i| !i.separator && !i.header).map(|i| i.id.as_str()).collect()
    }

    #[test]
    fn every_actionable_entry_maps_to_a_choice() {
        let dock = dock_menu(&DockMenuState { auto_hide: false, magnification: true, position: "bottom".into() });
        let item_menus = [
            item_menu(true, Some(true), Language::English),
            item_menu(true, Some(false), Language::Portuguese),
            item_menu(true, None, Language::English),
            item_menu(false, None, Language::English),
        ];
        for items in item_menus.into_iter().chain([dock, tray_menu(true, false)]) {
            for id in actionable_ids(&items) {
                assert!(choice_for_id(id).is_some(), "{id}");
            }
        }
        assert_eq!(choice_for_id("nope"), None);
    }

    #[test]
    fn item_menu_only_offers_open_on_an_item() {
        assert!(actionable_ids(&item_menu(true, None, Language::English)).contains(&"open"));
        assert!(!actionable_ids(&item_menu(false, None, Language::English)).contains(&"open"));
    }

    #[test]
    fn pin_entry_alternates_with_the_pinned_state() {
        let ids = |pinned| {
            actionable_ids(&item_menu(true, pinned, Language::English))
                .into_iter()
                .map(String::from)
                .collect::<Vec<_>>()
        };
        assert!(ids(Some(false)).contains(&"pin".to_string()) && !ids(Some(false)).contains(&"unpin".to_string()));
        assert!(ids(Some(true)).contains(&"unpin".to_string()) && !ids(Some(true)).contains(&"pin".to_string()));
        assert!(!ids(None).contains(&"pin".to_string()) && !ids(None).contains(&"unpin".to_string()));
        assert!(!actionable_ids(&item_menu(false, Some(true), Language::English)).contains(&"unpin"));
    }

    #[test]
    fn pin_labels_follow_the_language() {
        let label = |language, id: &str| {
            item_menu(true, Some(id == "unpin"), language).into_iter().find(|i| i.id == id).unwrap().label
        };
        assert_eq!(label(Language::English, "pin"), "Keep in Dock");
        assert_eq!(label(Language::English, "unpin"), "Remove from Dock");
        assert_eq!(label(Language::Portuguese, "pin"), "Manter no dock");
        assert_eq!(label(Language::Portuguese, "unpin"), "Remover do dock");
    }

    #[test]
    fn explicit_language_setting_overrides_the_system() {
        assert_eq!(resolve_language("pt-BR"), Language::Portuguese);
        assert_eq!(resolve_language("EN"), Language::English);
    }

    #[test]
    fn portuguese_ui_languages_select_portuguese() {
        assert_eq!(language_from_lang_id(0x0416), Language::Portuguese);
        assert_eq!(language_from_lang_id(0x0816), Language::Portuguese);
        assert_eq!(language_from_lang_id(0x0409), Language::English);
        assert_eq!(language_from_lang_id(0), Language::English);
    }

    #[test]
    fn dock_menu_checks_only_the_current_position() {
        let items = dock_menu(&DockMenuState { auto_hide: true, magnification: false, position: "left".into() });
        let checked: Vec<&str> = items.iter().filter(|i| i.checked).map(|i| i.id.as_str()).collect();
        assert_eq!(checked, vec!["dock.auto_hide", "dock.position.left"]);
    }

    #[test]
    fn tray_menu_reflects_toggle_state() {
        let items = tray_menu(false, true);
        let dock = items.iter().find(|i| i.id == "tray.dock").unwrap();
        let autostart = items.iter().find(|i| i.id == "tray.autostart").unwrap();
        assert!(!dock.checked && autostart.checked);
    }
}
