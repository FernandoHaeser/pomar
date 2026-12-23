use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

pub struct Battery {
    pub percent: u8,
    pub charging: bool,
    pub plugged: bool,
}

pub fn read() -> Option<Battery> {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status).ok()? };
    if status.BatteryFlag == 128 || status.BatteryLifePercent > 100 {
        return None;
    }
    Some(Battery {
        percent: status.BatteryLifePercent,
        charging: status.BatteryFlag & 8 != 0,
        plugged: status.ACLineStatus == 1,
    })
}
