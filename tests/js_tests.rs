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
fn ui_unit_tests_pass_when_node_is_available() {
    let files = test_files();
    assert!(!files.is_empty(), "no *.test.js, *.test.mjs or *.test.cjs files found in tests/");
    let output = match Command::new("node").arg("--test").args(&files).output() {
        Ok(output) => output,
        Err(e) if e.kind() == ErrorKind::NotFound => return,
        Err(e) => panic!("could not run node: {e}"),
    };
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
