use crate::config::LauncherSettings;
use crate::state::UserEvent;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use tao::event_loop::EventLoopProxy;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    SendInput, UnregisterHotKey, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, GetWindowThreadProcessId, HHOOK, KBDLLHOOKSTRUCT, MSG, PM_NOREMOVE, PeekMessageW,
    PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_APP, WM_HOTKEY, WM_KEYDOWN,
    WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};
use windows::core::PWSTR;

const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
const WINEVENT_OUTOFCONTEXT: u32 = 0;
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
static TRACKER: Mutex<WinTracker> = Mutex::new(WinTracker::new());
static LAUNCHER_VISIBLE: AtomicBool = AtomicBool::new(false);
static LAUNCHER_LAST_VISIBLE_MS: AtomicU64 = AtomicU64::new(0);
static SWALLOWED_KEY: AtomicU32 = AtomicU32::new(0);
static THREAD_ID: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinAction {
    Pass,
    SwallowTap,
}

#[derive(Debug, Default)]
pub struct WinTracker {
    held: bool,
    combo: bool,
}

impl WinTracker {
    pub const fn new() -> WinTracker {
        WinTracker { held: false, combo: false }
    }

    pub fn win_down(&mut self) {
        if !self.held {
            self.held = true;
            self.combo = false;
        }
    }

    pub fn win_up(&mut self, modifier_held: bool) -> WinAction {
        let was_held = std::mem::replace(&mut self.held, false);
        if was_held && !self.combo && !modifier_held { WinAction::SwallowTap } else { WinAction::Pass }
    }

    pub fn other_down(&mut self) {
        if self.held {
            self.combo = true;
        }
    }

    pub fn mark_combo(&mut self) {
        self.combo = true;
    }

    pub fn is_held(&self) -> bool {
        self.held
    }

    pub fn reset(&mut self) {
        *self = WinTracker::new();
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn note_launcher_visible(visible: bool) {
    LAUNCHER_VISIBLE.store(visible, Ordering::Relaxed);
    LAUNCHER_LAST_VISIBLE_MS.store(now_ms(), Ordering::Relaxed);
}

pub const START_GRACE_MS: u64 = 600;

pub fn start_menu_should_be_dismissed(visible: bool, last_visible_ms: u64, now: u64, takeover: bool) -> bool {
    takeover && (visible || now.saturating_sub(last_visible_ms) <= START_GRACE_MS)
}

pub fn is_start_host(image: &str) -> bool {
    let name = image.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    matches!(name.as_str(), "searchhost.exe" | "startmenuexperiencehost.exe" | "shellhost.exe" | "searchapp.exe")
}

unsafe extern "system" fn foreground_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    let takeover = SETTINGS.lock().unwrap().as_ref().is_some_and(|s| s.enabled && s.take_over_win_key);
    let visible = LAUNCHER_VISIBLE.load(Ordering::Relaxed);
    let last = LAUNCHER_LAST_VISIBLE_MS.load(Ordering::Relaxed);
    if !start_menu_should_be_dismissed(visible, last, now_ms(), takeover) {
        return;
    }
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 || pid == std::process::id() {
        return;
    }
    if image_of(pid).is_some_and(|image| is_start_host(&image)) {
        crate::log::write("start menu dismissed after launcher toggle");
        send_escape();
    }
}

fn image_of(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 520];
        let mut length = buffer.len() as u32;
        let result =
            QueryFullProcessImageNameW(process, PROCESS_NAME_FORMAT(0), PWSTR(buffer.as_mut_ptr()), &mut length);
        let _ = CloseHandle(process);
        result.ok()?;
        Some(String::from_utf16_lossy(&buffer[..length as usize]))
    }
}

fn send_escape() {
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0x1B), wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: OWN_INPUT_MARK },
        },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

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
        let _foreground = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(foreground_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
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
            TRACKER.lock().unwrap().reset();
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

static INJECTOR: OnceLock<mpsc::Sender<u32>> = OnceLock::new();

fn inject_release(win_vk: u32) {
    let sender = INJECTOR.get_or_init(|| {
        let (sender, receiver) = mpsc::channel::<u32>();
        std::thread::spawn(move || {
            for vk in receiver {
                send_suppressed_win_release(vk);
            }
        });
        sender
    });
    let _ = sender.send(win_vk);
}

fn send_suppressed_win_release(win_vk: u32) {
    let key = |vk: u16, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: OWN_INPUT_MARK },
        },
    };
    let inputs = [
        key(MASK_KEY, KEYBD_EVENT_FLAGS(0)),
        key(MASK_KEY, KEYEVENTF_KEYUP),
        key(win_vk as u16, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY),
    ];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

fn key_held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) as u16 & 0x8000 != 0 }
}

fn is_search_chord(vk: u32) -> bool {
    let win = TRACKER.lock().unwrap().is_held();
    let ctrl = key_held(VK_CONTROL);
    let alt = key_held(VK_MENU);
    let shift = key_held(VK_SHIFT);
    match vk {
        0x53 | 0x51 => win && !ctrl && !alt && !shift,
        0x1B => ctrl && !win && !alt && !shift,
        _ => false,
    }
}

static HOOK_NANOS_TOTAL: AtomicU64 = AtomicU64::new(0);
static HOOK_NANOS_MAX: AtomicU64 = AtomicU64::new(0);
static HOOK_CALLS: AtomicU64 = AtomicU64::new(0);

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let started = std::time::Instant::now();
    let result = unsafe { handle_key(code, wparam, lparam) };
    if crate::glass::debug().stats {
        let nanos = started.elapsed().as_nanos() as u64;
        HOOK_NANOS_TOTAL.fetch_add(nanos, Ordering::Relaxed);
        HOOK_NANOS_MAX.fetch_max(nanos, Ordering::Relaxed);
        let calls = HOOK_CALLS.fetch_add(1, Ordering::Relaxed) + 1;
        if calls.is_multiple_of(200) {
            crate::log::write(&format!(
                "keyboard hook: {calls} events, mean {:.1} us, max {:.1} us",
                HOOK_NANOS_TOTAL.load(Ordering::Relaxed) as f64 / calls as f64 / 1000.0,
                HOOK_NANOS_MAX.load(Ordering::Relaxed) as f64 / 1000.0
            ));
        }
    }
    result
}

unsafe fn handle_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if info.dwExtraInfo != OWN_INPUT_MARK {
            let message = wparam.0 as u32;
            let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
            let up = message == WM_KEYUP || message == WM_SYSKEYUP;
            let is_win = info.vkCode == VK_LWIN.0 as u32 || info.vkCode == VK_RWIN.0 as u32;
            if is_win {
                if down {
                    TRACKER.lock().unwrap().win_down();
                } else if up {
                    let action = TRACKER.lock().unwrap().win_up(modifier_held());
                    if action == WinAction::SwallowTap {
                        inject_release(info.vkCode);
                        notify_toggle();
                        return LRESULT(1);
                    }
                }
            } else if up && SWALLOWED_KEY.load(Ordering::Relaxed) == info.vkCode {
                SWALLOWED_KEY.store(0, Ordering::Relaxed);
                return LRESULT(1);
            } else if down && is_search_chord(info.vkCode) {
                TRACKER.lock().unwrap().mark_combo();
                SWALLOWED_KEY.store(info.vkCode, Ordering::Relaxed);
                notify_toggle();
                return LRESULT(1);
            } else if down {
                TRACKER.lock().unwrap().other_down();
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_menu_is_dismissed_only_around_the_launcher_and_with_takeover() {
        assert!(start_menu_should_be_dismissed(true, 0, 10_000, true));
        assert!(start_menu_should_be_dismissed(false, 9_700, 10_000, true));
        assert!(!start_menu_should_be_dismissed(false, 1_000, 10_000, true));
        assert!(!start_menu_should_be_dismissed(true, 0, 10_000, false));
    }

    #[test]
    fn start_hosts_are_recognised_by_image_name() {
        assert!(is_start_host("C:\\Windows\\SystemApps\\MicrosoftWindows.Client.CBS_cw5n1h2txyewy\\SearchHost.exe"));
        assert!(is_start_host("C:/Windows/SystemApps/StartMenuExperienceHost.exe"));
        assert!(!is_start_host("C:\\Program Files\\Orca\\Orca.exe"));
    }

    #[test]
    fn lone_win_tap_is_swallowed_once() {
        let mut tracker = WinTracker::new();
        tracker.win_down();
        assert_eq!(tracker.win_up(false), WinAction::SwallowTap);
        assert_eq!(tracker.win_up(false), WinAction::Pass);
    }

    #[test]
    fn second_tap_toggles_again() {
        let mut tracker = WinTracker::new();
        for _ in 0..3 {
            tracker.win_down();
            assert_eq!(tracker.win_up(false), WinAction::SwallowTap);
        }
    }

    #[test]
    fn held_win_with_auto_repeat_is_one_tap() {
        let mut tracker = WinTracker::new();
        tracker.win_down();
        tracker.win_down();
        tracker.win_down();
        assert_eq!(tracker.win_up(false), WinAction::SwallowTap);
    }

    #[test]
    fn combos_never_trigger_the_launcher() {
        let mut tracker = WinTracker::new();
        tracker.win_down();
        tracker.other_down();
        assert_eq!(tracker.win_up(false), WinAction::Pass);
        tracker.win_down();
        assert_eq!(tracker.win_up(false), WinAction::SwallowTap);
    }

    #[test]
    fn win_with_modifier_is_not_a_tap() {
        let mut tracker = WinTracker::new();
        tracker.win_down();
        assert_eq!(tracker.win_up(true), WinAction::Pass);
    }

    #[test]
    fn key_without_win_does_not_poison_the_next_tap() {
        let mut tracker = WinTracker::new();
        tracker.other_down();
        tracker.win_down();
        assert_eq!(tracker.win_up(false), WinAction::SwallowTap);
    }

    #[test]
    fn chord_marks_combo_and_reset_clears_state() {
        let mut tracker = WinTracker::new();
        tracker.win_down();
        tracker.mark_combo();
        assert_eq!(tracker.win_up(false), WinAction::Pass);
        tracker.win_down();
        tracker.reset();
        assert!(!tracker.is_held());
    }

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
