use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let root = manifest_dir.parent().unwrap().to_path_buf();

    let payload = std::env::var("POMAR_PAYLOAD")
        .map(PathBuf::from)
        .unwrap_or_else(|_| root.join("target").join("release").join("pomar.exe"));
    println!("cargo:rerun-if-env-changed=POMAR_PAYLOAD");
    println!("cargo:rerun-if-changed={}", payload.display());
    println!("cargo:rerun-if-env-changed=POMAR_REQUIRE_PAYLOAD");
    let bytes = std::fs::read(&payload).unwrap_or_default();
    if std::env::var("POMAR_REQUIRE_PAYLOAD").is_ok_and(|value| value == "1") {
        let valid = bytes.len() > 100_000 && bytes.starts_with(b"MZ");
        assert!(valid, "payload {} is missing, empty or not an executable; build pomar first", payload.display());
    }
    std::fs::write(out_dir.join("payload.bin"), &bytes).unwrap();

    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let version = manifest
        .lines()
        .find_map(|line| line.strip_prefix("version = \"").and_then(|rest| rest.strip_suffix('"')))
        .unwrap_or("0.0.0")
        .to_string();
    println!("cargo:rustc-env=POMAR_VERSION={version}");
    println!("cargo:rerun-if-changed={}", root.join("Cargo.toml").display());

    println!("cargo:rerun-if-changed=../THIRD-PARTY-NOTICES.txt");
    println!("cargo:rerun-if-changed=assets/installer.rc");
    println!("cargo:rerun-if-changed=assets/installer.manifest");
    println!("cargo:rerun-if-changed=../assets/pomar.ico");
    let _ = embed_resource::compile("assets/installer.rc", embed_resource::NONE);
}
