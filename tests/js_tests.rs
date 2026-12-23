use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::Command;

fn test_files() -> Vec<PathBuf> {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&directory)
        .expect("tests directory is readable")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| [".test.js", ".test.mjs", ".test.cjs"].iter().any(|suffix| name.ends_with(suffix)))
        })
        .collect();
    files.sort();
    files
}

#[test]
fn third_party_notices_cover_the_core_dependencies() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("THIRD-PARTY-NOTICES.txt");
    let text = std::fs::read_to_string(path)
        .expect("THIRD-PARTY-NOTICES.txt exists; run scripts/generate-third-party-notices.py");
    for component in ["windows ", "wry ", "tao ", "serde_json ", "webview2-com ", "png "] {
        assert!(text.contains(component), "missing {component}");
    }
    assert!(text.contains("Copyright (c) 2021 Bill Avery"));
    assert!(text.contains("WebView2LoaderStatic"));
    assert!(text.contains("Copyright (C) Microsoft Corporation"));
    assert!(text.contains("Apache License"));
    assert!(text.contains("MIT"));
}

fn node_required() -> bool {
    std::env::var("POMAR_REQUIRE_NODE").is_ok_and(|value| value == "1")
}

#[test]
fn ui_unit_tests_pass() {
    let files = test_files();
    assert!(!files.is_empty(), "no *.test.js, *.test.mjs or *.test.cjs files found in tests/");
    let output = match Command::new("node").arg("--test").args(&files).output() {
        Ok(output) => output,
        Err(e) if e.kind() == ErrorKind::NotFound && !node_required() => return,
        Err(e) => panic!("could not run node: {e}"),
    };
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
