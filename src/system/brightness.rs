use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn powershell(script: &str) -> Option<String> {
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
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
    fn parses_valid_levels_only() {
        assert_eq!(parse_level("73\r\n"), Some(73));
        assert_eq!(parse_level(""), None);
        assert_eq!(parse_level("abc"), None);
        assert_eq!(parse_level("250"), None);
    }
}
