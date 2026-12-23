use super::Msg;
use super::index::FileItem;
use super::rank::normalize;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::Sender;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const SCRIPT: &str = r#"param([string]$Profile)
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
try {
  $connection = New-Object -ComObject ADODB.Connection
  $connection.Open("Provider=Search.CollatorDSO;Extended Properties='Application=Windows';")
} catch {
  [Console]::Out.WriteLine("X")
  exit 0
}
[Console]::Out.WriteLine("READY")
$scope = "file:" + $Profile.Replace("'", "''")
while ($true) {
  $line = [Console]::In.ReadLine()
  if ($null -eq $line) { break }
  $parts = $line.Split("`t", 2)
  if ($parts.Length -lt 2) { continue }
  $tag = $parts[0]
  $text = [regex]::Replace($parts[1], "[^\p{L}\p{N} ._-]", "")
  if ($text.Length -lt 2) { [Console]::Out.WriteLine("E`t$tag"); continue }
  $sql = "SELECT TOP 12 System.ItemPathDisplay, System.ItemType FROM SystemIndex WHERE SCOPE='$scope' AND System.FileName LIKE '%$text%' AND System.ItemPathDisplay NOT LIKE '%\AppData\%' AND System.ItemPathDisplay NOT LIKE '%\.%' AND System.ItemPathDisplay NOT LIKE '%\node_modules\%' AND System.ItemPathDisplay NOT LIKE '%\target\%' ORDER BY System.Search.Rank DESC"
  try {
    $recordset = New-Object -ComObject ADODB.Recordset
    $recordset.Open($sql, $connection)
    while (-not $recordset.EOF) {
      [Console]::Out.WriteLine("R`t$tag`t" + $recordset.Fields.Item(0).Value + "`t" + $recordset.Fields.Item(1).Value)
      $recordset.MoveNext()
    }
    $recordset.Close()
  } catch {}
  [Console]::Out.WriteLine("E`t$tag")
}
"#;

pub struct WinSearch {
    child: Child,
    stdin: ChildStdin,
}

pub fn sanitize_query(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '.' | '_' | '-'))
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn parse_result_line(line: &str) -> Option<(u64, String, bool)> {
    let mut parts = line.splitn(4, '\t');
    if parts.next()? != "R" {
        return None;
    }
    let tag = parts.next()?.parse().ok()?;
    let path = parts.next()?.trim().to_string();
    let kind = parts.next().unwrap_or("").trim().to_lowercase();
    if path.is_empty() {
        return None;
    }
    let is_dir = kind == "directory" || kind.is_empty() && !path.contains('.');
    Some((tag, path, is_dir))
}

fn script_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Pomar").join("winsearch.ps1")
}

impl WinSearch {
    pub fn start(tx: Sender<Msg>) -> Option<WinSearch> {
        let profile = std::env::var("USERPROFILE").ok()?;
        let path = script_path();
        std::fs::create_dir_all(path.parent()?).ok()?;
        std::fs::write(&path, SCRIPT).ok()?;
        let mut child = Command::new(super::system32("WindowsPowerShell\\v1.0\\powershell.exe"))
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&path)
            .arg(profile)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .ok()?;
        let stdin = child.stdin.take()?;
        let stdout = child.stdout.take()?;
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            let mut pending: std::collections::HashMap<u64, Vec<FileItem>> = std::collections::HashMap::new();
            for line in reader.lines().map_while(Result::ok) {
                if line == "X" {
                    let _ = tx.send(Msg::WinSearchUnavailable);
                    break;
                }
                if let Some(rest) = line.strip_prefix("E\t") {
                    if let Ok(tag) = rest.trim().parse::<u64>() {
                        let files = pending.remove(&tag).unwrap_or_default();
                        let _ = tx.send(Msg::WinResults { tag, files });
                    }
                } else if let Some((tag, path, dir)) = parse_result_line(&line) {
                    let name = std::path::Path::new(&path)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.clone());
                    pending.entry(tag).or_default().push(FileItem { lower: normalize(&name), name, path, dir });
                }
            }
        });
        Some(WinSearch { child, stdin })
    }

    pub fn query(&mut self, tag: u64, text: &str) -> bool {
        let clean = sanitize_query(text);
        if clean.chars().count() < 3 {
            return false;
        }
        writeln!(self.stdin, "{tag}\t{clean}").and_then(|_| self.stdin.flush()).is_ok()
    }
}

impl Drop for WinSearch {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_is_stripped_of_sql_and_wildcard_characters() {
        assert_eq!(sanitize_query("report'; DROP --"), "report DROP --");
        assert_eq!(sanitize_query("50%_[a]"), "50_a");
        assert_eq!(sanitize_query("  caf\u{e9} 2024.txt "), "caf\u{e9} 2024.txt");
    }

    #[test]
    fn result_lines_are_parsed_with_type() {
        let line = "R\t7\tC:\\Users\\a\\Docs\\plan.docx\t.docx";
        assert_eq!(parse_result_line(line), Some((7, "C:\\Users\\a\\Docs\\plan.docx".into(), false)));
        let folder = "R\t9\tC:\\Users\\a\\Docs\tDirectory";
        assert_eq!(parse_result_line(folder), Some((9, "C:\\Users\\a\\Docs".into(), true)));
        assert!(parse_result_line("E\t7").is_none());
        assert!(parse_result_line("R\tx\tp\tt").is_none());
    }
}
