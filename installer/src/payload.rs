pub static POMAR_EXE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.bin"));
pub const LICENSE: &str = include_str!("../../LICENSE");
pub const NOTICES: &str = include_str!("../../THIRD-PARTY-NOTICES.txt");
pub const VERSION: &str = env!("POMAR_VERSION");
