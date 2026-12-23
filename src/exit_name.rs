pub fn event_name(exe_path: &str) -> String {
    let normalized = exe_path.replace('/', "\\").to_lowercase();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in normalized.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("Local\\PomarExit-{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_ignores_case_and_slash_style() {
        assert_eq!(event_name("C:/Apps/Pomar/pomar.exe"), event_name("c:\\apps\\pomar\\POMAR.EXE"));
    }

    #[test]
    fn different_folders_get_different_names() {
        assert_ne!(event_name("C:\\A\\pomar.exe"), event_name("C:\\B\\pomar.exe"));
    }

    #[test]
    fn name_lives_in_the_session_namespace() {
        assert!(event_name("C:\\A\\pomar.exe").starts_with("Local\\PomarExit-"));
    }
}
