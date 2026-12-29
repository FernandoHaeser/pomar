use pomar_core::cli::{FlagArg, flag_arg};

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|arg| (*arg).to_string()).collect()
}

#[test]
fn absent_flag_is_reported_as_absent() {
    assert_eq!(flag_arg(&args(&[]), "--resolve-theme"), FlagArg::Absent);
    assert_eq!(flag_arg(&args(&["--probe"]), "--resolve-theme"), FlagArg::Absent);
}

#[test]
fn flag_without_a_value_is_missing_not_absent() {
    assert_eq!(flag_arg(&args(&["--resolve-theme"]), "--resolve-theme"), FlagArg::MissingValue);
    assert_eq!(flag_arg(&args(&["--probe", "--resolve-theme"]), "--resolve-theme"), FlagArg::MissingValue);
}

#[test]
fn flag_followed_by_another_flag_is_missing() {
    assert_eq!(flag_arg(&args(&["--resolve-theme", "--force"]), "--resolve-theme"), FlagArg::MissingValue);
}

#[test]
fn flag_with_a_value_returns_it() {
    assert_eq!(
        flag_arg(&args(&["--resolve-theme", "C:\\themes\\mine"]), "--resolve-theme"),
        FlagArg::Value("C:\\themes\\mine".into())
    );
    assert_eq!(
        flag_arg(&args(&["--force", "--resolve-theme", "folder"]), "--resolve-theme"),
        FlagArg::Value("folder".into())
    );
}
