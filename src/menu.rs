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

#[derive(Debug, Clone, PartialEq)]
pub enum MenuKind {
    Item(Option<String>),
    Dock,
    Tray,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MenuChoice {
    Open,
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

pub fn item_menu(on_item: bool) -> Vec<MenuItem> {
    let mut items = Vec::new();
    if on_item {
        items.push(MenuItem::action("open", "Open"));
        items.push(MenuItem::separator());
    }
    items.push(MenuItem::action("reload", "Reload config"));
    items.push(MenuItem::action("folder", "Open config folder"));
    items.push(MenuItem::separator());
    items.push(MenuItem::action("quit", "Quit Pomar"));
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
        for items in [item_menu(true), item_menu(false), dock, tray_menu(true, false)] {
            for id in actionable_ids(&items) {
                assert!(choice_for_id(id).is_some(), "{id}");
            }
        }
        assert_eq!(choice_for_id("nope"), None);
    }

    #[test]
    fn item_menu_only_offers_open_on_an_item() {
        assert!(actionable_ids(&item_menu(true)).contains(&"open"));
        assert!(!actionable_ids(&item_menu(false)).contains(&"open"));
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
