use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, RegCloseKey,
    RegCreateKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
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
