pub fn pick(requested: Option<&str>, system_locale: &str) -> &'static str {
    let candidate = requested.unwrap_or(system_locale).to_ascii_lowercase();
    if candidate.starts_with("pt") { "pt" } else { "en" }
}

pub fn system_locale() -> String {
    use windows::Win32::Globalization::GetUserDefaultLocaleName;
    let mut buffer = [0u16; 85];
    let length = unsafe { GetUserDefaultLocaleName(&mut buffer) };
    if length <= 1 {
        return "en-US".into();
    }
    String::from_utf16_lossy(&buffer[..(length as usize - 1)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portuguese_locales_map_to_pt() {
        assert_eq!(pick(None, "pt-BR"), "pt");
        assert_eq!(pick(None, "pt-PT"), "pt");
        assert_eq!(pick(None, "en-US"), "en");
        assert_eq!(pick(None, "de-DE"), "en");
    }

    #[test]
    fn explicit_request_wins() {
        assert_eq!(pick(Some("pt"), "en-US"), "pt");
        assert_eq!(pick(Some("en"), "pt-BR"), "en");
    }
}
