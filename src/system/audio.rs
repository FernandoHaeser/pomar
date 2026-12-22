use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};

fn endpoint() -> Option<IAudioEndpointVolume> {
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()
    }
}

pub struct Volume {
    pub level: f32,
    pub muted: bool,
}

pub fn read() -> Option<Volume> {
    let volume = endpoint()?;
    unsafe {
        let level = volume.GetMasterVolumeLevelScalar().ok()?;
        let muted = volume.GetMute().map(|m| m.as_bool()).unwrap_or(false);
        Some(Volume { level, muted })
    }
}

pub fn set_level(level: f32) -> bool {
    let Some(volume) = endpoint() else { return false };
    unsafe {
        let level = level.clamp(0.0, 1.0);
        let ok = volume.SetMasterVolumeLevelScalar(level, std::ptr::null()).is_ok();
        if level > 0.0 {
            let _ = volume.SetMute(false, std::ptr::null());
        }
        ok
    }
}

pub fn set_muted(muted: bool) -> bool {
    let Some(volume) = endpoint() else { return false };
    unsafe { volume.SetMute(muted, std::ptr::null()).is_ok() }
}

#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Output {
    pub name: String,
    pub default: bool,
}

pub fn outputs() -> Vec<Output> {
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::DEVICE_STATE_ACTIVE;
    use windows::Win32::System::Com::STGM_READ;
    unsafe {
        let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else {
            return Vec::new();
        };
        let default_id = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .ok()
            .and_then(|d| d.GetId().ok())
            .and_then(|id| id.to_string().ok());
        let Ok(devices) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return Vec::new() };
        let count = devices.GetCount().unwrap_or(0);
        let mut list = Vec::new();
        for index in 0..count {
            let Ok(device) = devices.Item(index) else { continue };
            let id = device.GetId().ok().and_then(|id| id.to_string().ok());
            let Ok(store) = device.OpenPropertyStore(STGM_READ) else { continue };
            let Ok(value) = store.GetValue(&PKEY_Device_FriendlyName) else { continue };
            let name = value.to_string();
            if name.is_empty() {
                continue;
            }
            list.push(Output { name, default: id.is_some() && id == default_id });
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outputs_mark_at_most_one_default() {
        unsafe {
            let _ =
                windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let list = outputs();
        assert!(list.iter().filter(|o| o.default).count() <= 1);
    }
}
