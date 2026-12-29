#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlagArg {
    Absent,
    MissingValue,
    Value(String),
}

pub fn flag_arg(args: &[String], name: &str) -> FlagArg {
    let Some(position) = args.iter().position(|arg| arg == name) else {
        return FlagArg::Absent;
    };
    match args.get(position + 1) {
        Some(value) if !value.starts_with("--") => FlagArg::Value(value.clone()),
        _ => FlagArg::MissingValue,
    }
}
