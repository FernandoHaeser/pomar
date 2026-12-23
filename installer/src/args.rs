use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub dir: Option<PathBuf>,
    pub startup: bool,
    pub desktop_shortcut: bool,
    pub hide_taskbar: bool,
    pub launch: bool,
    pub remove_settings: bool,
    pub language: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            dir: None,
            startup: true,
            desktop_shortcut: false,
            hide_taskbar: true,
            launch: false,
            remove_settings: false,
            language: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Mode {
    Install,
    Uninstall { from_temp: Option<PathBuf> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Invocation {
    pub mode: Mode,
    pub silent: bool,
    pub options: Options,
    pub parent_pid: Option<u32>,
    pub result_path: Option<PathBuf>,
}

fn flag(arg: &str) -> String {
    arg.trim_start_matches(['/', '-']).to_ascii_lowercase()
}

pub fn parse(args: &[String], running_as_uninstaller: bool) -> Invocation {
    let mut mode = if running_as_uninstaller { Mode::Uninstall { from_temp: None } } else { Mode::Install };
    let mut silent = false;
    let mut options = Options::default();
    let mut parent_pid = None;
    let mut result_path = None;
    let mut index = 0;
    while index < args.len() {
        let raw = &args[index];
        let lowered = flag(raw);
        match lowered.as_str() {
            "s" | "silent" | "quiet" => silent = true,
            "uninstall" => {
                if !matches!(mode, Mode::Uninstall { .. }) {
                    mode = Mode::Uninstall { from_temp: None };
                }
            }
            "from-temp" => {
                if let Some(path) = args.get(index + 1) {
                    mode = Mode::Uninstall { from_temp: Some(PathBuf::from(path)) };
                    index += 1;
                }
            }
            "parent" => {
                parent_pid = args.get(index + 1).and_then(|v| v.parse::<u32>().ok());
                index += 1;
            }
            "result" => {
                result_path = args.get(index + 1).map(PathBuf::from);
                index += 1;
            }
            "nostartup" | "noautostart" => options.startup = false,
            "startup" => options.startup = true,
            "desktop" => options.desktop_shortcut = true,
            "keeptaskbar" => options.hide_taskbar = false,
            "launch" => options.launch = true,
            "removesettings" => options.remove_settings = true,
            _ => {
                if let Some(value) = raw.get(..3).filter(|p| p.eq_ignore_ascii_case("/d=")).map(|_| &raw[3..]) {
                    let trimmed = value.trim_matches('"');
                    if !trimmed.is_empty() {
                        options.dir = Some(PathBuf::from(trimmed));
                    }
                } else if let Some(value) = lowered.strip_prefix("lang=") {
                    options.language = Some(value.to_string());
                }
            }
        }
        index += 1;
    }
    Invocation { mode, silent, options, parent_pid, result_path }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn no_arguments_means_interactive_install_with_defaults() {
        let invocation = parse(&[], false);
        assert_eq!(invocation.mode, Mode::Install);
        assert!(!invocation.silent);
        assert!(invocation.options.startup);
        assert!(invocation.options.hide_taskbar);
        assert!(!invocation.options.desktop_shortcut);
    }

    #[test]
    fn silent_install_flags_are_parsed() {
        let invocation =
            parse(&strings(&["/S", "/NOSTARTUP", "/DESKTOP", "/KEEPTASKBAR", "/LAUNCH", "/D=C:\\Pomar Test"]), false);
        assert!(invocation.silent);
        assert!(!invocation.options.startup);
        assert!(invocation.options.desktop_shortcut);
        assert!(!invocation.options.hide_taskbar);
        assert!(invocation.options.launch);
        assert_eq!(invocation.options.dir, Some(PathBuf::from("C:\\Pomar Test")));
    }

    #[test]
    fn uninstall_modes() {
        assert_eq!(parse(&strings(&["/uninstall"]), false).mode, Mode::Uninstall { from_temp: None });
        assert_eq!(parse(&[], true).mode, Mode::Uninstall { from_temp: None });
        let temp = parse(&strings(&["/uninstall", "/from-temp", "C:\\Apps\\Pomar", "/S"]), false);
        assert_eq!(temp.mode, Mode::Uninstall { from_temp: Some(PathBuf::from("C:\\Apps\\Pomar")) });
        assert!(temp.silent);
    }

    #[test]
    fn parent_and_result_arguments_are_parsed() {
        let invocation = parse(
            &strings(&[
                "/uninstall",
                "/from-temp",
                "C:\\Apps\\Pomar",
                "/S",
                "/parent",
                "42",
                "/result",
                "C:\\t\\r.txt",
            ]),
            false,
        );
        assert_eq!(invocation.parent_pid, Some(42));
        assert_eq!(invocation.result_path, Some(PathBuf::from("C:\\t\\r.txt")));
        assert_eq!(invocation.mode, Mode::Uninstall { from_temp: Some(PathBuf::from("C:\\Apps\\Pomar")) });
    }

    #[test]
    fn language_and_remove_settings() {
        let invocation = parse(&strings(&["/lang=pt", "/REMOVESETTINGS"]), false);
        assert_eq!(invocation.options.language.as_deref(), Some("pt"));
        assert!(invocation.options.remove_settings);
    }

    #[test]
    fn unknown_arguments_are_ignored() {
        let invocation = parse(&strings(&["/weird", "--also"]), false);
        assert_eq!(invocation.mode, Mode::Install);
    }
}
