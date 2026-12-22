use crate::config::LauncherSettings;
use crate::state::UserEvent;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use tao::event_loop::EventLoopProxy;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey, SendInput,
    UnregisterHotKey, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HHOOK, KBDLLHOOKSTRUCT, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_APP, WM_HOTKEY, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN,
    WM_SYSKEYUP,
};

const HOTKEY_ID: i32 = 1;
const WM_REAPPLY: u32 = WM_APP + 7;
const MASK_KEY: u16 = 0xE8;
const OWN_INPUT_MARK: usize = 0x504F_4D52;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub vk: u32,
}

impl Hotkey {
    pub fn parse(text: &str) -> Option<Hotkey> {
        let mut hotkey = Hotkey { ctrl: false, alt: false, shift: false, win: false, vk: 0 };
        for part in text.split('+').map(|p| p.trim().to_lowercase()) {
            match part.as_str() {
                "ctrl" | "control" => hotkey.ctrl = true,
                "alt" | "option" => hotkey.alt = true,
                "shift" => hotkey.shift = true,
                "win" | "windows" | "meta" | "super" | "cmd" => hotkey.win = true,
                "" => return None,
                key => {
                    if hotkey.vk != 0 {
                        return None;
                    }
                    hotkey.vk = key_code(key)?;
                }
            }
        }
        let has_modifier = hotkey.ctrl || hotkey.alt || hotkey.shift || hotkey.win;
        if hotkey.vk == 0 || !has_modifier {
            return None;
        }
        if !hotkey.ctrl && !hotkey.alt && !hotkey.win && hotkey.vk != 0x20 && !(0x70..=0x87).contains(&hotkey.vk) {
            return None;
        }
        Some(hotkey)
    }

    fn modifiers(&self) -> HOT_KEY_MODIFIERS {
        let mut flags = MOD_NOREPEAT;
        if self.ctrl {
            flags |= MOD_CONTROL;
        }
        if self.alt {
            flags |= MOD_ALT;
        }
        if self.shift {
            flags |= MOD_SHIFT;
        }
        if self.win {
            flags |= MOD_WIN;
        }
        flags
    }
}

fn key_code(name: &str) -> Option<u32> {
    match name {
        "space" | "spacebar" => Some(0x20),
        "enter" | "return" => Some(0x0D),
        "tab" => Some(0x09),
        "esc" | "escape" => Some(0x1B),
        "backspace" => Some(0x08),
        _ => {
            let mut chars = name.chars();
            let first = chars.next()?;
            if chars.next().is_none() {
                return match first {
                    'a'..='z' => Some(first.to_ascii_uppercase() as u32),
                    '0'..='9' => Some(first as u32),
                    _ => None,
                };
            }
            let number: u32 = name.strip_prefix('f')?.parse().ok()?;
            (1..=12).contains(&number).then_some(0x6F + number)
        }
    }
}

static SETTINGS: Mutex<Option<LauncherSettings>> = Mutex::new(None);
static PROXY: OnceLock<Mutex<Option<EventLoopProxy<UserEvent>>>> = OnceLock::new();
static WIN_DOWN: AtomicBool = AtomicBool::new(false);
static COMBO: AtomicBool = AtomicBool::new(false);
static SWALLOWED_KEY: AtomicU32 = AtomicU32::new(0);
static THREAD_ID: AtomicU32 = AtomicU32::new(0);

pub struct Hotkeys;

impl Hotkeys {
    pub fn spawn(proxy: EventLoopProxy<UserEvent>, settings: &LauncherSettings) -> Hotkeys {
        *PROXY.get_or_init(|| Mutex::new(None)).lock().unwrap() = Some(proxy);
        *SETTINGS.lock().unwrap() = Some(settings.clone());
        let (ready, wait) = mpsc::channel();
        std::thread::spawn(move || run(ready));
        let _ = wait.recv();
        Hotkeys
    }

    pub fn update(&self, settings: &LauncherSettings) {
        let changed = SETTINGS.lock().unwrap().as_ref() != Some(settings);
        if !changed {
            return;
        }
        *SETTINGS.lock().unwrap() = Some(settings.clone());
        let thread = THREAD_ID.load(Ordering::Relaxed);
        if thread != 0 {
            unsafe {
                let _ = PostThreadMessageW(thread, WM_REAPPLY, WPARAM(0), LPARAM(0));
            }
        }
    }
}

fn notify_toggle() {
    if let Some(slot) = PROXY.get()
        && let Some(proxy) = slot.lock().unwrap().as_ref()
    {
        let _ = proxy.send_event(UserEvent::LauncherToggle);
    }
}

fn run(ready: mpsc::Sender<()>) {
    unsafe {
        let mut msg = MSG::default();
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
        THREAD_ID.store(GetCurrentThreadId(), Ordering::Relaxed);
        let _ = ready.send(());
        let mut hook: Option<HHOOK> = None;
        let mut registered = false;
        apply(&mut hook, &mut registered);
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            match msg.message {
                WM_HOTKEY => notify_toggle(),
                WM_REAPPLY => apply(&mut hook, &mut registered),
                _ => {}
            }
        }
    }
}

unsafe fn apply(hook: &mut Option<HHOOK>, registered: &mut bool) {
    let settings = SETTINGS.lock().unwrap().clone().unwrap_or_default();
    unsafe {
        if *registered {
            let _ = UnregisterHotKey(None, HOTKEY_ID);
            *registered = false;
        }
        if settings.enabled
            && let Some(hotkey) = Hotkey::parse(&settings.hotkey)
        {
            match RegisterHotKey(None, HOTKEY_ID, hotkey.modifiers(), hotkey.vk) {
                Ok(()) => {
                    *registered = true;
                    crate::log::write(&format!("launcher hotkey registered: {}", settings.hotkey));
                }
                Err(e) => crate::log::write(&format!("could not register launcher hotkey {}: {e}", settings.hotkey)),
            }
        }
        let want_hook = settings.enabled && settings.take_over_win_key;
        if want_hook && hook.is_none() {
            WIN_DOWN.store(false, Ordering::Relaxed);
            let module = GetModuleHandleW(None).ok();
            match SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), module.map(|m| m.into()), 0) {
                Ok(handle) => *hook = Some(handle),
                Err(e) => crate::log::write(&format!("could not install keyboard hook: {e}")),
            }
        } else if !want_hook && let Some(handle) = hook.take() {
            let _ = UnhookWindowsHookEx(handle);
        }
    }
}

fn modifier_held() -> bool {
    [VK_CONTROL, VK_MENU, VK_SHIFT].iter().any(|key| unsafe { GetAsyncKeyState(key.0 as i32) as u16 & 0x8000 != 0 })
}

fn send_mask_key() {
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(MASK_KEY),
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: OWN_INPUT_MARK,
            },
        },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

fn key_held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) as u16 & 0x8000 != 0 }
}

fn is_search_chord(vk: u32) -> bool {
    let win = WIN_DOWN.load(Ordering::Relaxed);
    let ctrl = key_held(VK_CONTROL);
    let alt = key_held(VK_MENU);
    let shift = key_held(VK_SHIFT);
    match vk {
        0x53 | 0x51 => win && !ctrl && !alt && !shift,
        0x1B => ctrl && !win && !alt && !shift,
        _ => false,
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if info.dwExtraInfo != OWN_INPUT_MARK {
            let message = wparam.0 as u32;
            let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
            let up = message == WM_KEYUP || message == WM_SYSKEYUP;
            let is_win = info.vkCode == VK_LWIN.0 as u32 || info.vkCode == VK_RWIN.0 as u32;
            if is_win {
                if down {
                    if !WIN_DOWN.swap(true, Ordering::Relaxed) {
                        COMBO.store(false, Ordering::Relaxed);
                    }
                } else if up
                    && WIN_DOWN.swap(false, Ordering::Relaxed)
                    && !COMBO.load(Ordering::Relaxed)
                    && !modifier_held()
                {
                    send_mask_key();
                    notify_toggle();
                }
            } else if up && SWALLOWED_KEY.load(Ordering::Relaxed) == info.vkCode {
                SWALLOWED_KEY.store(0, Ordering::Relaxed);
                return LRESULT(1);
            } else if down && is_search_chord(info.vkCode) {
                COMBO.store(true, Ordering::Relaxed);
                SWALLOWED_KEY.store(info.vkCode, Ordering::Relaxed);
                notify_toggle();
                return LRESULT(1);
            } else if down && WIN_DOWN.load(Ordering::Relaxed) {
                COMBO.store(true, Ordering::Relaxed);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_shortcuts() {
        let hotkey = Hotkey::parse("alt+space").unwrap();
        assert!(hotkey.alt && !hotkey.ctrl && !hotkey.win);
        assert_eq!(hotkey.vk, 0x20);
        let hotkey = Hotkey::parse("Ctrl + Shift + K").unwrap();
        assert!(hotkey.ctrl && hotkey.shift);
        assert_eq!(hotkey.vk, 'K' as u32);
        assert_eq!(Hotkey::parse("ctrl+f5").unwrap().vk, 0x74);
        assert_eq!(Hotkey::parse("win+1").unwrap().vk, '1' as u32);
    }

    #[test]
    fn rejects_unsafe_or_malformed_shortcuts() {
        assert!(Hotkey::parse("space").is_none());
        assert!(Hotkey::parse("alt").is_none());
        assert!(Hotkey::parse("alt+").is_none());
        assert!(Hotkey::parse("alt+space+k").is_none());
        assert!(Hotkey::parse("alt+nothing").is_none());
        assert!(Hotkey::parse("shift+k").is_none());
        assert!(Hotkey::parse("ctrl+f13").is_none());
        assert!(Hotkey::parse("").is_none());
    }

    #[test]
    fn modifiers_map_to_flags() {
        let flags = Hotkey::parse("ctrl+alt+x").unwrap().modifiers();
        assert!(flags.0 & MOD_CONTROL.0 != 0 && flags.0 & MOD_ALT.0 != 0);
        assert!(flags.0 & MOD_WIN.0 == 0);
        assert!(flags.0 & MOD_NOREPEAT.0 != 0);
    }

    #[test]
    fn invalid_hotkey_falls_back_to_default() {
        let settings = LauncherSettings { hotkey: "garbage".into(), ..Default::default() }.sanitized();
        assert_eq!(settings.hotkey, "alt+space");
    }
}
