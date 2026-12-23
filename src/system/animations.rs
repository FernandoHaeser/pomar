use std::ffi::c_void;
use windows::Win32::UI::WindowsAndMessaging::{
    ANIMATIONINFO, SPI_GETANIMATION, SPI_SETANIMATION, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};

fn info(minimized: i32) -> ANIMATIONINFO {
    ANIMATIONINFO { cbSize: std::mem::size_of::<ANIMATIONINFO>() as u32, iMinAnimate: minimized }
}

pub fn minimize_enabled() -> bool {
    let mut current = info(0);
    unsafe {
        let ok = SystemParametersInfoW(
            SPI_GETANIMATION,
            current.cbSize,
            Some(&mut current as *mut ANIMATIONINFO as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        ok.is_ok() && current.iMinAnimate != 0
    }
}

pub fn set_minimize(enabled: bool) -> bool {
    let mut wanted = info(i32::from(enabled));
    unsafe {
        SystemParametersInfoW(
            SPI_SETANIMATION,
            wanted.cbSize,
            Some(&mut wanted as *mut ANIMATIONINFO as *mut c_void),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animation_info_has_the_expected_size_field() {
        assert_eq!(info(1).cbSize as usize, std::mem::size_of::<ANIMATIONINFO>());
        assert_eq!(info(1).iMinAnimate, 1);
    }
}
