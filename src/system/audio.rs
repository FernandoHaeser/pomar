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
