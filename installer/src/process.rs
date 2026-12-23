use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    EVENT_MODIFY_STATE, OpenEventW, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, SetEvent, WaitForSingleObject,
};
use windows::core::{HSTRING, PWSTR};

#[path = "../../src/exit_name.rs"]
mod exit_name;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const EXIT_WAIT: Duration = Duration::from_secs(20);
const RESTORE_WAIT: Duration = Duration::from_secs(30);

pub fn same_image(a: &str, b: &str) -> bool {
    crate::paths::same_location(Path::new(a), Path::new(b))
}

pub fn image_path(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = vec![0u16; 1024];
        let mut length = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut length);
        let _ = CloseHandle(handle);
        result.ok()?;
        Some(String::from_utf16_lossy(&buffer[..length as usize]))
    }
}

pub fn pids_running_image(exe: &Path) -> Result<Vec<u32>, String> {
    let wanted = exe.to_string_lossy().to_string();
    let mut found = Vec::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return Err("process_check_failed".into());
        };
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        let file_name = exe.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        while more {
            let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase();
            if name == file_name {
                match image_path(entry.th32ProcessID) {
                    Some(path) if same_image(&path, &wanted) => found.push(entry.th32ProcessID),
                    Some(_) => {}
                    None => {
                        let _ = CloseHandle(snapshot);
                        return Err("process_check_failed".into());
                    }
                }
            }
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    Ok(found)
}

pub struct SetupLock(windows::Win32::Foundation::HANDLE);

impl Drop for SetupLock {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub const SETUP_LOCK: &str = "Local\\PomarSetupLock";

pub fn setup_lock() -> Result<SetupLock, String> {
    setup_lock_named(SETUP_LOCK)
}

pub fn setup_lock_named(name: &str) -> Result<SetupLock, String> {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    unsafe {
        let handle = CreateMutexW(None, false, &HSTRING::from(name)).map_err(|_| "setup_busy")?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return Err("setup_busy".into());
        }
        Ok(SetupLock(handle))
    }
}

pub fn setup_lock_waiting(timeout: Duration) -> Result<SetupLock, String> {
    let started = Instant::now();
    loop {
        match setup_lock() {
            Ok(lock) => return Ok(lock),
            Err(e) if started.elapsed() >= timeout => return Err(e),
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

pub const INSTANCE_MUTEX: &str = "Local\\PomarSingleInstance";

pub fn live_owner_named(name: &str) -> Result<bool, String> {
    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    let opened = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &HSTRING::from(name)) };
    match opened {
        Ok(handle) => {
            unsafe {
                let _ = CloseHandle(handle);
            }
            Ok(true)
        }
        Err(e) if e.code() == windows::core::HRESULT::from_win32(ERROR_FILE_NOT_FOUND.0) => Ok(false),
        Err(_) => Err("process_check_failed".into()),
    }
}

pub fn live_owner() -> Result<bool, String> {
    live_owner_named(INSTANCE_MUTEX)
}

pub fn request_exit(exe: &Path) -> bool {
    let name = exit_name::event_name(&exe.to_string_lossy());
    unsafe {
        let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(name)) else { return false };
        let signaled = SetEvent(event).is_ok();
        let _ = CloseHandle(event);
        signaled
    }
}

pub fn wait_for_exit(pids: &[u32], timeout: Duration) -> bool {
    let started = Instant::now();
    for pid in pids {
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, *pid) };
        let Ok(handle) = handle else { continue };
        let remaining = timeout.saturating_sub(started.elapsed());
        let status = unsafe { WaitForSingleObject(handle, remaining.as_millis().min(u128::from(u32::MAX)) as u32) };
        unsafe {
            let _ = CloseHandle(handle);
        }
        if status != WAIT_OBJECT_0 {
            return false;
        }
    }
    true
}

pub fn wait_for_parent(pid: u32, timeout: Duration) -> bool {
    wait_for_exit(&[pid], timeout)
}

pub fn stop_installed(exe: &Path) -> Result<(), String> {
    let pids = pids_running_image(exe)?;
    if pids.is_empty() {
        return Ok(());
    }
    if !request_exit(exe) {
        return Err("app_still_running".into());
    }
    if !wait_for_exit(&pids, EXIT_WAIT) {
        return Err("app_still_running".into());
    }
    Ok(())
}

pub fn recovery_files_in(local: Option<&Path>) -> Vec<PathBuf> {
    let Some(local) = local else { return Vec::new() };
    ["taskbar-state.json", "desktop-icons.json", "work-guard.json"].iter().map(|n| local.join(n)).collect()
}

fn any_exists(files: &[PathBuf]) -> bool {
    files.iter().any(|p| p.exists())
}

pub struct OwnerGuard(windows::Win32::Foundation::HANDLE);

impl Drop for OwnerGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub fn claim_ownership_named(name: &str) -> Result<OwnerGuard, String> {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    unsafe {
        let handle = CreateMutexW(None, true, &HSTRING::from(name)).map_err(|_| "process_check_failed".to_string())?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return Err("other_instance_running".into());
        }
        Ok(OwnerGuard(handle))
    }
}

pub fn claim_ownership() -> Result<OwnerGuard, String> {
    claim_ownership_named(INSTANCE_MUTEX)
}

pub fn restore_exclusively(payload: &[u8], files: &[PathBuf], _guard: &OwnerGuard) -> Result<(), String> {
    restore_files_with_embedded(payload, files)
}

fn restore_files_with_embedded(payload: &[u8], files: &[PathBuf]) -> Result<(), String> {
    if !any_exists(files) {
        return Ok(());
    }
    if payload.is_empty() {
        return Err("recovery_failed".into());
    }
    let temp = std::env::temp_dir().join(format!(
        "pomar-restore-{}-{}.exe",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let write = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp);
    let mut file = write.map_err(|_| "recovery_failed".to_string())?;
    std::io::Write::write_all(&mut file, payload).map_err(|_| "recovery_failed".to_string())?;
    drop(file);
    let child = Command::new(&temp).args(["--restore-taskbar", "--force"]).creation_flags(CREATE_NO_WINDOW).spawn();
    let outcome = match child {
        Ok(mut child) => {
            let started = Instant::now();
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break Ok(()),
                    Ok(None) if started.elapsed() > RESTORE_WAIT => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break Err("recovery_failed".to_string());
                    }
                    Ok(None) => std::thread::sleep(Duration::from_millis(100)),
                    Err(_) => break Err("recovery_failed".to_string()),
                }
            }
        }
        Err(_) => Err("recovery_failed".to_string()),
    };
    let _ = std::fs::remove_file(&temp);
    outcome?;
    if any_exists(files) { Err("recovery_failed".into()) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_comparison_ignores_case_slashes_and_extended_prefix() {
        assert!(same_image(r"C:\Apps\Pomar\pomar.exe", r"\\?\c:/apps/pomar/POMAR.exe"));
        assert!(!same_image(r"C:\Apps\Pomar\pomar.exe", r"C:\Other\pomar.exe"));
    }

    #[test]
    fn nothing_is_stopped_when_no_process_runs_from_that_path() {
        let missing = std::env::temp_dir().join("pomar-no-such-folder").join("pomar.exe");
        assert_eq!(pids_running_image(&missing), Ok(Vec::new()));
        assert_eq!(stop_installed(&missing), Ok(()));
    }

    #[test]
    fn restore_is_skipped_without_recovery_files_and_refuses_an_empty_payload_with_them() {
        let dir = std::env::temp_dir().join(format!("pomar-recovery-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("taskbar-state.json");
        assert_eq!(restore_files_with_embedded(b"", std::slice::from_ref(&file)), Ok(()));
        std::fs::write(&file, "{}").unwrap();
        assert_eq!(restore_files_with_embedded(b"", std::slice::from_ref(&file)), Err("recovery_failed".into()));
        assert!(file.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    fn test_mutex(tag: &str) -> String {
        format!("Local\\PomarInstallerTest-{}-proc-{tag}", std::process::id())
    }

    #[test]
    fn a_live_owner_is_detected_through_the_named_mutex() {
        use windows::Win32::System::Threading::CreateMutexW;
        let name = test_mutex("live-owner");
        assert_eq!(live_owner_named(&name), Ok(false));
        let mutex = unsafe { CreateMutexW(None, false, &HSTRING::from(name.as_str())) }.unwrap();
        assert_eq!(live_owner_named(&name), Ok(true));
        assert_eq!(claim_ownership_named(&name).err(), Some("other_instance_running".to_string()));
        unsafe {
            let _ = CloseHandle(mutex);
        }
        assert_eq!(live_owner_named(&name), Ok(false));
    }

    #[test]
    fn claimed_ownership_blocks_other_instances_until_released() {
        let name = test_mutex("claimed");
        let guard = claim_ownership_named(&name).unwrap();
        assert_eq!(live_owner_named(&name), Ok(true));
        assert_eq!(claim_ownership_named(&name).err(), Some("other_instance_running".to_string()));
        drop(guard);
        assert_eq!(live_owner_named(&name), Ok(false));
        assert!(claim_ownership_named(&name).is_ok());
    }

    #[test]
    fn exclusive_restore_with_pending_records_and_no_payload_fails_while_holding_the_guard() {
        let name = test_mutex("restore");
        let dir = std::env::temp_dir().join(format!("pomar-exclusive-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let files = recovery_files_in(Some(&dir));
        std::fs::write(&files[0], "{}").unwrap();
        let guard = claim_ownership_named(&name).unwrap();
        assert_eq!(restore_exclusively(b"", &files, &guard), Err("recovery_failed".to_string()));
        assert!(files[0].exists());
        assert_eq!(live_owner_named(&name), Ok(true));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_setup_lock_serializes_install_and_uninstall() {
        let name = test_mutex("setup-lock");
        let first = setup_lock_named(&name).unwrap();
        assert_eq!(setup_lock_named(&name).err(), Some("setup_busy".to_string()));
        drop(first);
        assert!(setup_lock_named(&name).is_ok());
    }

    #[test]
    fn current_test_process_is_found_by_its_own_image_path() {
        let me = std::env::current_exe().unwrap();
        assert!(pids_running_image(&me).unwrap().contains(&std::process::id()));
    }

    #[test]
    fn exit_request_reaches_only_the_event_of_that_exact_path() {
        use windows::Win32::System::Threading::CreateEventW;
        let exe = std::env::temp_dir().join(format!("pomar-evt-{}", std::process::id())).join("pomar.exe");
        let other = std::env::temp_dir().join(format!("pomar-evt-other-{}", std::process::id())).join("pomar.exe");
        let name = exit_name::event_name(&exe.to_string_lossy());
        let event = unsafe { CreateEventW(None, false, false, &HSTRING::from(name)) }.unwrap();
        assert!(!request_exit(&other));
        assert!(request_exit(&exe));
        let status = unsafe { WaitForSingleObject(event, 1000) };
        assert_eq!(status, WAIT_OBJECT_0);
        unsafe {
            let _ = CloseHandle(event);
        }
    }
}
