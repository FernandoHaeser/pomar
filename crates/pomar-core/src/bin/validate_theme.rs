use pomar_core::theme::{MAX_THEME_FILE_BYTES, ThemeError, parse_theme};
use std::io::Read;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut bytes = Vec::new();
    let limit = MAX_THEME_FILE_BYTES + 1;
    if let Err(error) = std::io::stdin().take(limit).read_to_end(&mut bytes) {
        eprintln!("{}: {}", ThemeError::Io(error.to_string()).code(), error);
        return ExitCode::from(2);
    }
    match parse_theme(&bytes) {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}: {}", error.code(), error);
            ExitCode::from(1)
        }
    }
}
