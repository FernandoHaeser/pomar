use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const QUERY_DEADLINE: Duration = Duration::from_secs(8);

fn powershell_path() -> std::path::PathBuf {
    crate::launcher::system32("WindowsPowerShell\\v1.0\\powershell.exe")
}

pub fn run_with_deadline(mut command: Command, deadline: Duration) -> Option<String> {
    let mut child = command.stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::null()).spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(_) => return None,
        }
    };
    let text = reader.join().ok()?;
    if !status.success() {
        return None;
    }
    Some(text.trim().to_string())
}

fn powershell(script: &str) -> Option<String> {
    let mut command = Command::new(powershell_path());
    command
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW);
    run_with_deadline(command, QUERY_DEADLINE)
}

pub fn read() -> Option<u8> {
    let text = powershell(
        "(Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightness -ErrorAction Stop | Select-Object -First 1).CurrentBrightness",
    )?;
    parse_level(&text)
}

pub fn set(level: u8) -> bool {
    let level = level.min(100);
    let script = format!(
        "$m = Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightnessMethods -ErrorAction Stop | Select-Object -First 1; Invoke-CimMethod -InputObject $m -MethodName WmiSetBrightness -Arguments @{{Timeout=1; Brightness={level}}} | Out-Null"
    );
    powershell(&script).is_some()
}

pub fn parse_level(text: &str) -> Option<u8> {
    text.lines().next()?.trim().parse::<u8>().ok().filter(|v| *v <= 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn powershell_is_resolved_by_absolute_path() {
        let path = powershell_path();
        assert!(path.is_absolute());
        assert!(path.ends_with("WindowsPowerShell\\v1.0\\powershell.exe"));
    }

    #[test]
    fn a_hung_query_is_killed_at_the_deadline() {
        let mut command = Command::new(crate::launcher::system32("cmd.exe"));
        command.args(["/C", "ping", "-n", "8", "127.0.0.1"]).creation_flags(CREATE_NO_WINDOW);
        let started = Instant::now();
        assert_eq!(run_with_deadline(command, Duration::from_millis(400)), None);
        assert!(started.elapsed() < Duration::from_secs(4));
    }

    #[test]
    fn a_quick_query_returns_its_output() {
        let mut command = Command::new(crate::launcher::system32("cmd.exe"));
        command.args(["/C", "echo", "42"]).creation_flags(CREATE_NO_WINDOW);
        assert_eq!(run_with_deadline(command, Duration::from_secs(5)), Some("42".to_string()));
    }

    #[test]
    fn parses_valid_levels_only() {
        assert_eq!(parse_level("73\r\n"), Some(73));
        assert_eq!(parse_level(""), None);
        assert_eq!(parse_level("abc"), None);
        assert_eq!(parse_level("250"), None);
    }
}
