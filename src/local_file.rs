use crate::icon_source::{self, FileFacts, OverrideError};
use std::fs::File;
use std::io::Read;
use std::os::windows::io::AsRawHandle;
use std::time::SystemTime;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{GETFINALPATHNAMEBYHANDLE_FLAGS, GetDriveTypeW, GetFinalPathNameByHandleW};
use windows::core::HSTRING;

fn final_path(file: &File) -> Option<String> {
    let handle = HANDLE(file.as_raw_handle());
    let mut buffer = vec![0u16; 1024];
    loop {
        let written = unsafe { GetFinalPathNameByHandleW(handle, &mut buffer, GETFINALPATHNAMEBYHANDLE_FLAGS(0)) };
        if written == 0 {
            return None;
        }
        if (written as usize) < buffer.len() {
            return Some(String::from_utf16_lossy(&buffer[..written as usize]));
        }
        if written as usize > 32768 {
            return None;
        }
        buffer.resize(written as usize + 1, 0);
    }
}

fn confirm_local(file: &File) -> Result<(), OverrideError> {
    let resolved = final_path(file).ok_or(OverrideError::NotLocal)?;
    let drive = icon_source::local_drive_of_final_path(&resolved).ok_or(OverrideError::NotLocal)?;
    let root = HSTRING::from(format!("{drive}:\\"));
    if icon_source::drive_type_is_local(unsafe { GetDriveTypeW(&root) }) {
        Ok(())
    } else {
        Err(OverrideError::NotLocal)
    }
}

pub fn open_local(path: &str) -> Result<File, OverrideError> {
    let file = File::open(path).map_err(|_| OverrideError::Unreadable)?;
    confirm_local(&file)?;
    Ok(file)
}

pub fn facts(path: &str) -> Result<FileFacts, OverrideError> {
    let file = open_local(path)?;
    let metadata = file.metadata().map_err(|_| OverrideError::Unreadable)?;
    let modified_ms = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0);
    Ok(FileFacts { is_file: metadata.is_file(), len: metadata.len(), modified_ms })
}

pub fn read_limited(path: &str) -> Result<Vec<u8>, OverrideError> {
    let file = open_local(path)?;
    let mut bytes = Vec::new();
    file.take(icon_source::MAX_OVERRIDE_BYTES + 1).read_to_end(&mut bytes).map_err(|_| OverrideError::Unreadable)?;
    if bytes.len() as u64 > icon_source::MAX_OVERRIDE_BYTES {
        return Err(OverrideError::TooLarge(bytes.len() as u64));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("pomar-local-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_regular_file_on_a_local_drive_is_readable_and_limited() {
        let dir = scratch("regular");
        let path = dir.join("a.png");
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(read_limited(&path.to_string_lossy()).unwrap(), b"abc");
        assert_eq!(facts(&path.to_string_lossy()).unwrap().len, 3);
        let big = dir.join("big.png");
        std::fs::write(&big, vec![0u8; icon_source::MAX_OVERRIDE_BYTES as usize + 1]).unwrap();
        assert!(matches!(read_limited(&big.to_string_lossy()), Err(OverrideError::TooLarge(_))));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_missing_file_is_unreadable() {
        assert_eq!(read_limited("C:\\pomar-does-not-exist\\a.png"), Err(OverrideError::Unreadable));
    }
}
