use serde::Deserialize;
use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};
use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::Path;

const DUPLICATE_KEY_MARKER: &str = "pomar-duplicate-json-key";
#[cfg(windows)]
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

pub const FORMAT_VERSION: i64 = 1;
pub const THEME_FILE_NAME: &str = "theme.json";
pub const MAX_THEME_FILE_BYTES: u64 = 64 * 1024;
pub const MAX_APPS: usize = 64;
pub const MAX_NAME_CHARS: usize = 48;
pub const MAX_LABEL_CHARS: usize = 64;
pub const MAX_SOURCE_ID_CHARS: usize = 128;
pub const MAX_ORDER: i64 = 255;

const TOP_LEVEL_FIELDS: &[&str] = &["format_version", "name", "dock", "glass", "bar", "apps", "accent"];
const DOCK_FIELDS: &[&str] = &[
    "icon_size",
    "max_scale",
    "magnify_radius",
    "margin",
    "position",
    "auto_hide",
    "auto_hide_delay_ms",
    "magnify",
    "show_indicators",
];
const GLASS_FIELDS: &[&str] = &["quality", "mode", "intensity", "blur", "frost"];
const BAR_FIELDS: &[&str] = &["enabled", "height", "opacity"];
const APP_FIELDS: &[&str] = &["label", "source_id", "order", "icon_source"];
const DOCK_POSITIONS: &[&str] = &["bottom", "left", "right"];
const GLASS_QUALITIES: &[&str] = &["auto", "high", "balanced", "simple", "flat"];
const GLASS_MODES: &[&str] = &["auto", "light", "dark"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeError {
    Io(String),
    NotDirectory,
    LinkedDirectory,
    MissingThemeFile,
    UnexpectedEntry(String),
    NotRegularFile,
    FileTooLarge,
    InvalidJson,
    DuplicateKey,
    UnsupportedFormatVersion,
    UnknownField(String),
    MissingField(String),
    InvalidValue(String),
    TooManyApps,
    DuplicateOrder(u32),
    DuplicateSourceId(String),
}

impl ThemeError {
    pub fn code(&self) -> &'static str {
        match self {
            ThemeError::Io(_) => "io",
            ThemeError::NotDirectory => "not_directory",
            ThemeError::LinkedDirectory => "linked_directory",
            ThemeError::MissingThemeFile => "missing_theme_file",
            ThemeError::UnexpectedEntry(_) => "unexpected_entry",
            ThemeError::NotRegularFile => "not_regular_file",
            ThemeError::FileTooLarge => "file_too_large",
            ThemeError::InvalidJson => "invalid_json",
            ThemeError::DuplicateKey => "duplicate_key",
            ThemeError::UnsupportedFormatVersion => "unsupported_format_version",
            ThemeError::UnknownField(_) => "unknown_field",
            ThemeError::MissingField(_) => "missing_field",
            ThemeError::InvalidValue(_) => "invalid_value",
            ThemeError::TooManyApps => "too_many_apps",
            ThemeError::DuplicateOrder(_) => "duplicate_order",
            ThemeError::DuplicateSourceId(_) => "duplicate_source_id",
        }
    }
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ThemeError::Io(message) => write!(f, "could not read the theme bundle: {message}"),
            ThemeError::NotDirectory => write!(f, "the theme bundle must be a folder"),
            ThemeError::LinkedDirectory => {
                write!(f, "the theme bundle folder must not be a symbolic link or a junction")
            }
            ThemeError::MissingThemeFile => write!(f, "the folder has no {THEME_FILE_NAME}"),
            ThemeError::UnexpectedEntry(name) => {
                write!(f, "the folder must contain only {THEME_FILE_NAME}, found \"{name}\"")
            }
            ThemeError::NotRegularFile => write!(f, "{THEME_FILE_NAME} must be a regular file"),
            ThemeError::FileTooLarge => {
                write!(f, "{THEME_FILE_NAME} is larger than {MAX_THEME_FILE_BYTES} bytes")
            }
            ThemeError::InvalidJson => write!(f, "{THEME_FILE_NAME} is not valid UTF-8 JSON"),
            ThemeError::DuplicateKey => write!(f, "{THEME_FILE_NAME} repeats a member name in the same object"),
            ThemeError::UnsupportedFormatVersion => {
                write!(f, "unsupported format_version, expected {FORMAT_VERSION}")
            }
            ThemeError::UnknownField(path) => write!(f, "field not allowed in a theme bundle: {path}"),
            ThemeError::MissingField(path) => write!(f, "required field is missing: {path}"),
            ThemeError::InvalidValue(path) => write!(f, "invalid value: {path}"),
            ThemeError::TooManyApps => write!(f, "more than {MAX_APPS} apps"),
            ThemeError::DuplicateOrder(order) => write!(f, "two apps share order {order}"),
            ThemeError::DuplicateSourceId(id) => write!(f, "two apps share source_id \"{id}\""),
        }
    }
}

impl std::error::Error for ThemeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconSource {
    #[default]
    Exe,
    GlassGlyph,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DockTheme {
    pub icon_size: Option<u32>,
    pub max_scale: Option<f64>,
    pub magnify_radius: Option<f64>,
    pub margin: Option<u32>,
    pub position: Option<String>,
    pub auto_hide: Option<bool>,
    pub auto_hide_delay_ms: Option<u32>,
    pub magnify: Option<bool>,
    pub show_indicators: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct GlassTheme {
    pub quality: Option<String>,
    pub mode: Option<String>,
    pub intensity: Option<f64>,
    pub blur: Option<f64>,
    pub frost: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BarTheme {
    pub enabled: Option<bool>,
    pub height: Option<u32>,
    pub opacity: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeApp {
    pub label: String,
    pub source_id: String,
    pub order: u32,
    pub icon_source: IconSource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThemeBundle {
    pub name: String,
    pub dock: DockTheme,
    pub glass: GlassTheme,
    pub bar: BarTheme,
    pub apps: Vec<ThemeApp>,
    pub accent: Option<String>,
}

fn refuse_linked_directory(dir: &Path) -> Result<(), ThemeError> {
    let exact: std::path::PathBuf = dir.components().collect();
    let metadata = fs::symlink_metadata(&exact).map_err(|error| ThemeError::Io(error.kind().to_string()))?;
    let mut linked = metadata.file_type().is_symlink();
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        linked |= metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0;
    }
    if linked { Err(ThemeError::LinkedDirectory) } else { Ok(()) }
}

pub fn read_theme_dir(dir: &Path) -> Result<ThemeBundle, ThemeError> {
    refuse_linked_directory(dir)?;
    let metadata = fs::metadata(dir).map_err(|error| ThemeError::Io(error.kind().to_string()))?;
    if !metadata.is_dir() {
        return Err(ThemeError::NotDirectory);
    }
    let mut has_theme_file = false;
    for entry in fs::read_dir(dir).map_err(|error| ThemeError::Io(error.kind().to_string()))? {
        let entry = entry.map_err(|error| ThemeError::Io(error.kind().to_string()))?;
        if entry.file_name() == THEME_FILE_NAME {
            has_theme_file = true;
        } else {
            let name: String = entry.file_name().to_string_lossy().chars().take(MAX_LABEL_CHARS).collect();
            return Err(ThemeError::UnexpectedEntry(name));
        }
    }
    if !has_theme_file {
        return Err(ThemeError::MissingThemeFile);
    }
    let path = dir.join(THEME_FILE_NAME);
    let file = open_theme_file(&path).map_err(|error| classify_open_error(&path, &error))?;
    let metadata = file.metadata().map_err(|error| ThemeError::Io(error.kind().to_string()))?;
    if !is_plain_file(&metadata) {
        return Err(ThemeError::NotRegularFile);
    }
    if metadata.len() > MAX_THEME_FILE_BYTES {
        return Err(ThemeError::FileTooLarge);
    }
    let mut bytes = Vec::new();
    file.take(MAX_THEME_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| ThemeError::Io(error.kind().to_string()))?;
    if bytes.len() as u64 > MAX_THEME_FILE_BYTES {
        return Err(ThemeError::FileTooLarge);
    }
    parse_theme(&bytes)
}

fn open_theme_file(path: &Path) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    options.open(path)
}

fn classify_open_error(path: &Path, error: &std::io::Error) -> ThemeError {
    match fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.file_type().is_file() => ThemeError::NotRegularFile,
        _ => ThemeError::Io(error.kind().to_string()),
    }
}

fn is_plain_file(metadata: &fs::Metadata) -> bool {
    if !metadata.file_type().is_file() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return false;
        }
    }
    true
}

struct StrictValue(Value);

struct StrictVisitor;

impl<'de> Deserialize<'de> for StrictValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(StrictVisitor).map(StrictValue)
    }
}

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("any JSON value")
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Value, E> {
        Ok(Value::Number(value.into()))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Value, E> {
        Ok(Value::Number(value.into()))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Value, E> {
        Number::from_f64(value).map(Value::Number).ok_or_else(|| E::custom("number out of range"))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Value, E> {
        Ok(Value::String(value.to_owned()))
    }

    fn visit_string<E: de::Error>(self, value: String) -> Result<Value, E> {
        Ok(Value::String(value))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(StrictValue(item)) = seq.next_element()? {
            items.push(item);
        }
        Ok(Value::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        let mut map = Map::new();
        while let Some(key) = access.next_key::<String>()? {
            if map.contains_key(&key) {
                return Err(de::Error::custom(DUPLICATE_KEY_MARKER));
            }
            let StrictValue(value) = access.next_value()?;
            map.insert(key, value);
        }
        Ok(Value::Object(map))
    }
}

pub fn parse_theme(bytes: &[u8]) -> Result<ThemeBundle, ThemeError> {
    if bytes.len() as u64 > MAX_THEME_FILE_BYTES {
        return Err(ThemeError::FileTooLarge);
    }
    let StrictValue(value) = serde_json::from_slice(bytes).map_err(|error: serde_json::Error| {
        if error.to_string().contains(DUPLICATE_KEY_MARKER) {
            ThemeError::DuplicateKey
        } else {
            ThemeError::InvalidJson
        }
    })?;
    let root = object(&value, "$", TOP_LEVEL_FIELDS)?;
    match root.get("format_version") {
        None => return Err(ThemeError::MissingField("format_version".into())),
        Some(version) if as_integer(version) == Some(FORMAT_VERSION) => {}
        Some(_) => return Err(ThemeError::UnsupportedFormatVersion),
    }
    let name = required_string(root, "name", "name")?;
    check_name(name, "name")?;
    let dock = match root.get("dock") {
        Some(value) => parse_dock(value)?,
        None => DockTheme::default(),
    };
    let glass = match root.get("glass") {
        Some(value) => parse_glass(value)?,
        None => GlassTheme::default(),
    };
    let bar = match root.get("bar") {
        Some(value) => parse_bar(value)?,
        None => BarTheme::default(),
    };
    let apps = match root.get("apps") {
        Some(value) => parse_apps(value)?,
        None => Vec::new(),
    };
    let accent = match root.get("accent") {
        Some(value) => Some(parse_accent(value)?),
        None => None,
    };
    Ok(ThemeBundle { name: name.to_string(), dock, glass, bar, apps, accent })
}

fn object<'a>(value: &'a Value, path: &str, allowed: &[&str]) -> Result<&'a Map<String, Value>, ThemeError> {
    let map = value.as_object().ok_or_else(|| ThemeError::InvalidValue(path.to_string()))?;
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(ThemeError::UnknownField(join_path(path, key)));
        }
    }
    Ok(map)
}

fn join_path(parent: &str, key: &str) -> String {
    if parent == "$" { key.to_string() } else { format!("{parent}.{key}") }
}

fn as_integer(value: &Value) -> Option<i64> {
    let number = value.as_number()?;
    if let Some(integer) = number.as_i64() {
        return Some(integer);
    }
    let float = number.as_f64()?;
    if float.fract() == 0.0 && float.abs() < 1e15 { Some(float as i64) } else { None }
}

fn required_string<'a>(map: &'a Map<String, Value>, key: &str, path: &str) -> Result<&'a str, ThemeError> {
    match map.get(key) {
        None => Err(ThemeError::MissingField(path.to_string())),
        Some(value) => value.as_str().ok_or_else(|| ThemeError::InvalidValue(path.to_string())),
    }
}

fn optional_integer(
    map: &Map<String, Value>,
    key: &str,
    path: &str,
    min: i64,
    max: i64,
) -> Result<Option<u32>, ThemeError> {
    let Some(value) = map.get(key) else { return Ok(None) };
    let field = join_path(path, key);
    let integer = as_integer(value).ok_or_else(|| ThemeError::InvalidValue(field.clone()))?;
    if integer < min || integer > max {
        return Err(ThemeError::InvalidValue(field));
    }
    Ok(Some(integer as u32))
}

fn optional_number(
    map: &Map<String, Value>,
    key: &str,
    path: &str,
    min: f64,
    max: f64,
) -> Result<Option<f64>, ThemeError> {
    let Some(value) = map.get(key) else { return Ok(None) };
    let field = join_path(path, key);
    let number = value.as_number().and_then(|n| n.as_f64()).ok_or_else(|| ThemeError::InvalidValue(field.clone()))?;
    if !number.is_finite() || number < min || number > max {
        return Err(ThemeError::InvalidValue(field));
    }
    Ok(Some(number))
}

fn optional_bool(map: &Map<String, Value>, key: &str, path: &str) -> Result<Option<bool>, ThemeError> {
    let Some(value) = map.get(key) else { return Ok(None) };
    value.as_bool().map(Some).ok_or_else(|| ThemeError::InvalidValue(join_path(path, key)))
}

fn optional_choice(
    map: &Map<String, Value>,
    key: &str,
    path: &str,
    choices: &[&str],
) -> Result<Option<String>, ThemeError> {
    let Some(value) = map.get(key) else { return Ok(None) };
    match value.as_str() {
        Some(text) if choices.contains(&text) => Ok(Some(text.to_string())),
        _ => Err(ThemeError::InvalidValue(join_path(path, key))),
    }
}

fn parse_dock(value: &Value) -> Result<DockTheme, ThemeError> {
    let map = object(value, "dock", DOCK_FIELDS)?;
    Ok(DockTheme {
        icon_size: optional_integer(map, "icon_size", "dock", 24, 128)?,
        max_scale: optional_number(map, "max_scale", "dock", 1.0, 2.5)?,
        magnify_radius: optional_number(map, "magnify_radius", "dock", 40.0, 400.0)?,
        margin: optional_integer(map, "margin", "dock", 0, 200)?,
        position: optional_choice(map, "position", "dock", DOCK_POSITIONS)?,
        auto_hide: optional_bool(map, "auto_hide", "dock")?,
        auto_hide_delay_ms: optional_integer(map, "auto_hide_delay_ms", "dock", 0, 2000)?,
        magnify: optional_bool(map, "magnify", "dock")?,
        show_indicators: optional_bool(map, "show_indicators", "dock")?,
    })
}

fn parse_glass(value: &Value) -> Result<GlassTheme, ThemeError> {
    let map = object(value, "glass", GLASS_FIELDS)?;
    Ok(GlassTheme {
        quality: optional_choice(map, "quality", "glass", GLASS_QUALITIES)?,
        mode: optional_choice(map, "mode", "glass", GLASS_MODES)?,
        intensity: optional_number(map, "intensity", "glass", 0.0, 1.5)?,
        blur: optional_number(map, "blur", "glass", 0.0, 40.0)?,
        frost: optional_number(map, "frost", "glass", 0.3, 1.8)?,
    })
}

fn parse_bar(value: &Value) -> Result<BarTheme, ThemeError> {
    let map = object(value, "bar", BAR_FIELDS)?;
    Ok(BarTheme {
        enabled: optional_bool(map, "enabled", "bar")?,
        height: optional_integer(map, "height", "bar", 22, 48)?,
        opacity: optional_number(map, "opacity", "bar", 0.0, 1.0)?,
    })
}

fn parse_accent(value: &Value) -> Result<String, ThemeError> {
    let text = value.as_str().ok_or_else(|| ThemeError::InvalidValue("accent".into()))?;
    let valid = text.len() == 7
        && text.starts_with('#')
        && text[1..].bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if valid { Ok(text.to_string()) } else { Err(ThemeError::InvalidValue("accent".into())) }
}

fn parse_apps(value: &Value) -> Result<Vec<ThemeApp>, ThemeError> {
    let items = value.as_array().ok_or_else(|| ThemeError::InvalidValue("apps".into()))?;
    if items.len() > MAX_APPS {
        return Err(ThemeError::TooManyApps);
    }
    let mut apps = Vec::with_capacity(items.len());
    let mut orders = HashSet::new();
    let mut source_ids = HashSet::new();
    for (index, item) in items.iter().enumerate() {
        let path = format!("apps[{index}]");
        let map = object(item, &path, APP_FIELDS)?;
        let label = required_string(map, "label", &join_path(&path, "label"))?;
        check_label(label, &join_path(&path, "label"))?;
        let source_id = required_string(map, "source_id", &join_path(&path, "source_id"))?;
        check_source_id(source_id, &join_path(&path, "source_id"))?;
        let order = match optional_integer(map, "order", &path, 0, MAX_ORDER)? {
            Some(order) => order,
            None => return Err(ThemeError::MissingField(join_path(&path, "order"))),
        };
        let icon_source = match optional_choice(map, "icon_source", &path, &["exe", "glass_glyph"])? {
            Some(choice) if choice == "glass_glyph" => IconSource::GlassGlyph,
            _ => IconSource::Exe,
        };
        if !orders.insert(order) {
            return Err(ThemeError::DuplicateOrder(order));
        }
        if !source_ids.insert(source_id.to_string()) {
            return Err(ThemeError::DuplicateSourceId(source_id.to_string()));
        }
        apps.push(ThemeApp { label: label.to_string(), source_id: source_id.to_string(), order, icon_source });
    }
    Ok(apps)
}

fn check_name(name: &str, path: &str) -> Result<(), ThemeError> {
    let count = name.chars().count();
    let first_ok = name.chars().next().is_some_and(|c| c.is_ascii_alphanumeric());
    let rest_ok = name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '.' | '_' | '-'));
    if count == 0 || count > MAX_NAME_CHARS || !first_ok || !rest_ok {
        return Err(ThemeError::InvalidValue(path.to_string()));
    }
    Ok(())
}

fn is_forbidden_label_char(c: char) -> bool {
    matches!(
        c,
        '\u{0000}'..='\u{001f}'
            | '\u{007f}'..='\u{009f}'
            | '\u{061c}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
            | '/'
            | '\\'
            | '<'
            | '>'
    )
}

fn check_label(label: &str, path: &str) -> Result<(), ThemeError> {
    let count = label.chars().count();
    if count == 0 || count > MAX_LABEL_CHARS || label.chars().any(is_forbidden_label_char) {
        return Err(ThemeError::InvalidValue(path.to_string()));
    }
    Ok(())
}

fn check_source_id(source_id: &str, path: &str) -> Result<(), ThemeError> {
    let count = source_id.chars().count();
    let first_ok = source_id.chars().next().is_some_and(|c| c.is_ascii_alphanumeric());
    let rest_ok = source_id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if count == 0 || count > MAX_SOURCE_ID_CHARS || !first_ok || !rest_ok {
        return Err(ThemeError::InvalidValue(path.to_string()));
    }
    Ok(())
}
