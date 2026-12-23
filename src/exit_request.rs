use crate::state::UserEvent;
use tao::event_loop::EventLoopProxy;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
use windows::core::HSTRING;

pub fn listen(proxy: EventLoopProxy<UserEvent>) {
    let Ok(exe) = std::env::current_exe() else { return };
    let name = crate::exit_name::event_name(&exe.to_string_lossy());
    let handle = unsafe { CreateEventW(None, false, false, &HSTRING::from(name)) };
    let Ok(handle) = handle else { return };
    let raw = handle.0 as isize;
    std::thread::spawn(move || {
        let event = HANDLE(raw as *mut std::ffi::c_void);
        unsafe {
            if WaitForSingleObject(event, INFINITE).0 == 0 {
                let _ = proxy.send_event(UserEvent::Quit);
            }
            let _ = CloseHandle(event);
        }
    });
}
