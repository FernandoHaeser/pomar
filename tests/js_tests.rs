use std::process::Command;

#[test]
fn ui_unit_tests_pass_when_node_is_available() {
    let Ok(output) = Command::new("node").args(["--test", "tests"]).output() else { return };
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
}
