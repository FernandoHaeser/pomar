use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteKeyW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::core::HSTRING;

pub const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
pub const UNINSTALL_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Pomar";

#[cfg(test)]
fn test_scope() -> String {
    format!("Software\\PomarInstallerTests\\{}-{:?}", std::process::id(), std::thread::current().id())
        .replace(['(', ')'], "")
}

#[cfg(test)]
fn scoped(subkey: &str) -> String {
    format!("{}\\{subkey}", test_scope())
}

#[cfg(not(test))]
fn scoped(subkey: &str) -> String {
    subkey.to_string()
}

#[cfg(test)]
pub fn purge_test_scope() {
    use windows::Win32::System::Registry::RegDeleteTreeW;
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(test_scope()));
    }
}

fn create(subkey: &str) -> Option<HKEY> {
    unsafe {
        let mut key = HKEY::default();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(scoped(subkey)),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        );
        (status == ERROR_SUCCESS).then_some(key)
    }
}

pub fn set_string(subkey: &str, name: &str, value: &str) -> bool {
    let Some(key) = create(subkey) else { return false };
    let wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = unsafe { std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2) };
    let status = unsafe { RegSetValueExW(key, &HSTRING::from(name), None, REG_SZ, Some(bytes)) };
    unsafe {
        let _ = RegCloseKey(key);
    }
    status == ERROR_SUCCESS
}

pub fn set_dword(subkey: &str, name: &str, value: u32) -> bool {
    let Some(key) = create(subkey) else { return false };
    let bytes = value.to_le_bytes();
    let status = unsafe { RegSetValueExW(key, &HSTRING::from(name), None, REG_DWORD, Some(&bytes)) };
    unsafe {
        let _ = RegCloseKey(key);
    }
    status == ERROR_SUCCESS
}

pub fn get_string(subkey: &str, name: &str) -> Option<String> {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(scoped(subkey)), None, KEY_READ, &mut key) != ERROR_SUCCESS {
            return None;
        }
        let name = HSTRING::from(name);
        let mut size = 0u32;
        let probe = RegQueryValueExW(key, &name, None, None, None, Some(&mut size));
        if probe != ERROR_SUCCESS || size == 0 {
            let _ = RegCloseKey(key);
            return None;
        }
        let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
        let status = RegQueryValueExW(key, &name, None, None, Some(buffer.as_mut_ptr() as *mut u8), Some(&mut size));
        let _ = RegCloseKey(key);
        if status != ERROR_SUCCESS {
            return None;
        }
        let length = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..length]))
    }
}

pub fn delete_value(subkey: &str, name: &str) -> bool {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(scoped(subkey)), None, KEY_SET_VALUE, &mut key)
            != ERROR_SUCCESS
        {
            return true;
        }
        let status = RegDeleteValueW(key, &HSTRING::from(name));
        let _ = RegCloseKey(key);
        status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND
    }
}

pub fn delete_key(subkey: &str) -> bool {
    unsafe {
        let status = RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(scoped(subkey)));
        status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND
    }
}
