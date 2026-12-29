use std::io::Write;
use std::process::{Command, Stdio};

fn run_validator(input: &[u8]) -> (Option<i32>, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_validate_theme"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let output = child.wait_with_output().unwrap();
    (output.status.code(), String::from_utf8_lossy(&output.stderr).into_owned())
}

#[test]
fn accepts_a_valid_bundle() {
    let (code, stderr) = run_validator(br#"{"format_version":1,"name":"Ok","apps":[]}"#);
    assert_eq!(code, Some(0), "{stderr}");
}

#[test]
fn rejects_an_invalid_bundle_with_the_error_code() {
    let (code, stderr) = run_validator(
        br#"{"format_version":1,"name":"Ok","apps":[{"label":"A","source_id":"a.b","order":0,"path":"x"}]}"#,
    );
    assert_eq!(code, Some(1));
    assert!(stderr.starts_with("unknown_field:"), "{stderr}");
}

#[test]
fn rejects_malformed_and_oversized_input() {
    assert_eq!(run_validator(b"nope").0, Some(1));
    let padding = " ".repeat(70_000);
    let (code, stderr) = run_validator(format!("{{\"format_version\":1,\"name\":\"X\"}}{padding}").as_bytes());
    assert_eq!(code, Some(1));
    assert!(stderr.starts_with("file_too_large:"), "{stderr}");
}
