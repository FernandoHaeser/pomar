use crate::system::registry;

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "Pomar";

pub fn command_for(exe: &str) -> String {
    format!("\"{exe}\"")
}

pub fn is_enabled() -> bool {
    registry::read_string(RUN_KEY, VALUE_NAME).is_some()
}

pub fn set_enabled(enabled: bool) -> bool {
    if enabled {
        match std::env::current_exe() {
            Ok(exe) => registry::write_string(RUN_KEY, VALUE_NAME, &command_for(&exe.to_string_lossy())),
            Err(_) => false,
        }
    } else {
        registry::delete_value(RUN_KEY, VALUE_NAME)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_quotes_paths_with_spaces() {
        assert_eq!(command_for("C:\\Program Files\\Pomar\\pomar.exe"), "\"C:\\Program Files\\Pomar\\pomar.exe\"");
    }
}
