use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::core::HSTRING;

pub fn read_dword(subkey: &str, name: &str) -> Option<u32> {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(subkey), None, KEY_READ, &mut key) != ERROR_SUCCESS {
            return None;
        }
        let mut value: u32 = 0;
        let mut size = 4u32;
        let mut kind = REG_DWORD;
        let status = RegQueryValueExW(
            key,
            &HSTRING::from(name),
            None,
            Some(&mut kind),
            Some(&mut value as *mut u32 as *mut u8),
            Some(&mut size),
        );
        let _ = RegCloseKey(key);
        (status == ERROR_SUCCESS && kind == REG_DWORD).then_some(value)
    }
}

pub fn write_dword(subkey: &str, name: &str, value: u32) -> bool {
    unsafe {
        let mut key = HKEY::default();
        let created = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(subkey),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        );
        if created != ERROR_SUCCESS {
            return false;
        }
        let bytes = value.to_le_bytes();
        let status = RegSetValueExW(key, &HSTRING::from(name), None, REG_DWORD, Some(&bytes));
        let _ = RegCloseKey(key);
        status == ERROR_SUCCESS
    }
}

pub fn read_string(subkey: &str, name: &str) -> Option<String> {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(subkey), None, KEY_READ, &mut key) != ERROR_SUCCESS {
            return None;
        }
        let mut size = 0u32;
        let name = HSTRING::from(name);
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

pub fn write_string(subkey: &str, name: &str, value: &str) -> bool {
    unsafe {
        let mut key = HKEY::default();
        let created = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(subkey),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        );
        if created != ERROR_SUCCESS {
            return false;
        }
        let wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
        let status = RegSetValueExW(key, &HSTRING::from(name), None, REG_SZ, Some(bytes));
        let _ = RegCloseKey(key);
        status == ERROR_SUCCESS
    }
}

pub fn delete_value(subkey: &str, name: &str) -> bool {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(subkey), None, KEY_SET_VALUE, &mut key) != ERROR_SUCCESS {
            return true;
        }
        let status = RegDeleteValueW(key, &HSTRING::from(name));
        let _ = RegCloseKey(key);
        status == ERROR_SUCCESS || status == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND
    }
}
