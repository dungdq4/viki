use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};

use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, SYSTEMTIME, WPARAM};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_DELETE, VK_DOWN,
    VK_END, VK_ESCAPE, VK_HOME, VK_INSERT, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN,
    VK_MENU, VK_NEXT, VK_OEM_1, VK_OEM_2, VK_OEM_4, VK_OEM_6, VK_OEM_COMMA, VK_OEM_PERIOD,
    VK_PRIOR, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_SPACE,
    VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, PostThreadMessageW,
    SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT,
    LLKHF_INJECTED, MSG, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN,
    WM_MBUTTONDOWN, WM_QUIT, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN,
};

use crate::engine::{Engine, EngineAction, InputMethod, MacroContext, MacroTable, SharedConfig};

const VIKI_EXTRA_INFO: usize = 0x5649_4B49;
const CF_UNICODETEXT_FMT: u32 = 13;

struct HookThreadState {
    engine: Engine,
    config: Arc<SharedConfig>,
    cached_macros: Arc<MacroTable>,
    notify_ui: Option<Arc<dyn Fn() + Send + Sync>>,
    on_quick_add_macro: Option<Arc<dyn Fn(String) + Send + Sync>>,
    last_epoch: usize,
    last_foreground_hwnd: HWND,
    ctrl_shift_armed: bool,
    swallowed_vks: [bool; 256],
}

impl HookThreadState {
    fn new() -> Self {
        let cfg = Arc::new(SharedConfig::default());
        let macros = cfg.macro_table();
        Self {
            engine: Engine::new(),
            config: cfg,
            cached_macros: macros,
            notify_ui: None,
            on_quick_add_macro: None,
            last_epoch: 0,
            last_foreground_hwnd: null_mut(),
            ctrl_shift_armed: false,
            swallowed_vks: [false; 256],
        }
    }

    #[inline]
    fn sync_epoch_and_window(&mut self) {
        let current_epoch = self.config.epoch();
        if current_epoch != self.last_epoch {
            self.last_epoch = current_epoch;
            self.cached_macros = self.config.macro_table();
            self.engine.reset();
        }

        let fg = unsafe { GetForegroundWindow() };
        if fg != self.last_foreground_hwnd {
            self.last_foreground_hwnd = fg;
            self.engine.reset();
        }
    }
}

thread_local! {
    static HOOK_STATE: RefCell<HookThreadState> = RefCell::new(HookThreadState::new());
}

pub struct WindowsHookManager {
    hook_thread_id: Arc<AtomicU32>,
    join_handle: Option<JoinHandle<()>>,
}

impl WindowsHookManager {
    pub fn start(
        config: Arc<SharedConfig>,
        notify_ui: Arc<dyn Fn() + Send + Sync>,
        on_quick_add_macro: Arc<dyn Fn(String) + Send + Sync>,
    ) -> Result<Self, String> {
        let hook_thread_id = Arc::new(AtomicU32::new(0));
        let thread_id_clone = Arc::clone(&hook_thread_id);
        let (init_tx, init_rx) = mpsc::sync_channel::<Result<(), String>>(1);

        let handle = thread::Builder::new()
            .name("viki-win32-hook".to_string())
            .spawn(move || unsafe {
                let tid = GetCurrentThreadId();
                thread_id_clone.store(tid, Ordering::Release);

                HOOK_STATE.with(|cell| {
                    let mut st = cell.borrow_mut();
                    st.last_epoch = config.epoch();
                    st.cached_macros = config.macro_table();
                    st.config = config;
                    st.notify_ui = Some(notify_ui);
                    st.on_quick_add_macro = Some(on_quick_add_macro);
                    st.last_foreground_hwnd = GetForegroundWindow();
                });

                let h_instance = GetModuleHandleW(null_mut());

                let kbd_hook = SetWindowsHookExW(
                    WH_KEYBOARD_LL,
                    Some(low_level_keyboard_proc),
                    h_instance,
                    0,
                );
                if kbd_hook.is_null() {
                    let _ = init_tx.send(Err(
                        "Không thể đăng ký SetWindowsHookExW(WH_KEYBOARD_LL)".to_string(),
                    ));
                    return;
                }

                let mouse_hook = SetWindowsHookExW(
                    WH_MOUSE_LL,
                    Some(low_level_mouse_proc),
                    h_instance,
                    0,
                );
                if mouse_hook.is_null() {
                    let _ = UnhookWindowsHookEx(kbd_hook);
                    let _ = init_tx.send(Err(
                        "Không thể đăng ký SetWindowsHookExW(WH_MOUSE_LL)".to_string(),
                    ));
                    return;
                }

                let _ = init_tx.send(Ok(()));

                let mut msg: MSG = zeroed();
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                let _ = UnhookWindowsHookEx(mouse_hook);
                let _ = UnhookWindowsHookEx(kbd_hook);
            })
            .map_err(|e| format!("Không thể tạo luồng Keyboard Hook: {e}"))?;

        match init_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                hook_thread_id,
                join_handle: Some(handle),
            }),
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(err)
            }
            Err(e) => {
                let _ = handle.join();
                Err(format!("Luồng Hook kết thúc bất thường khi khởi tạo: {e}"))
            }
        }
    }

    pub fn stop(&mut self) {
        let tid = self.hook_thread_id.swap(0, Ordering::AcqRel);
        if tid != 0 {
            unsafe {
                let _ = PostThreadMessageW(tid, WM_QUIT, 0, 0);
            }
        }
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for WindowsHookManager {
    fn drop(&mut self) {
        self.stop();
    }
}

unsafe extern "system" fn low_level_mouse_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if n_code == HC_ACTION as i32 {
        let msg = w_param as u32;
        if matches!(
            msg,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN
        ) {
            HOOK_STATE.with(|cell| {
                if let Ok(mut st) = cell.try_borrow_mut() {
                    st.engine.reset();
                }
            });
        }
    }
    CallNextHookEx(null_mut(), n_code, w_param, l_param)
}

unsafe extern "system" fn low_level_keyboard_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if n_code != HC_ACTION as i32 || l_param == 0 {
        return CallNextHookEx(null_mut(), n_code, w_param, l_param);
    }

    let kb = &*(l_param as *const KBDLLHOOKSTRUCT);

    if kb.dwExtraInfo == VIKI_EXTRA_INFO || (kb.flags & LLKHF_INJECTED) != 0 {
        return CallNextHookEx(null_mut(), n_code, w_param, l_param);
    }

    let msg = w_param as u32;
    let is_keydown = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let is_keyup = msg == WM_KEYUP || msg == WM_SYSKEYUP;
    let vk = kb.vkCode as u16;

    let handled = HOOK_STATE.with(|cell| -> bool {
        let Ok(mut st) = cell.try_borrow_mut() else {
            return false;
        };

        st.sync_epoch_and_window();

        let ctrl_down = is_key_pressed(VK_CONTROL)
            || is_key_pressed(VK_LCONTROL)
            || is_key_pressed(VK_RCONTROL);
        let shift_down =
            is_key_pressed(VK_SHIFT) || is_key_pressed(VK_LSHIFT) || is_key_pressed(VK_RSHIFT);
        let alt_down =
            is_key_pressed(VK_MENU) || is_key_pressed(VK_LMENU) || is_key_pressed(VK_RMENU);
        let win_down = is_key_pressed(VK_LWIN) || is_key_pressed(VK_RWIN);

        let is_ctrl_vk = matches!(vk, VK_CONTROL | VK_LCONTROL | VK_RCONTROL);
        let is_shift_vk = matches!(vk, VK_SHIFT | VK_LSHIFT | VK_RSHIFT);

        if is_keydown {
            if (is_ctrl_vk && shift_down || is_shift_vk && ctrl_down) && !alt_down && !win_down {
                st.ctrl_shift_armed = true;
            } else if !is_ctrl_vk && !is_shift_vk {
                st.ctrl_shift_armed = false;
            }
        } else if is_keyup && (is_ctrl_vk || is_shift_vk) && st.ctrl_shift_armed {
            st.ctrl_shift_armed = false;
            st.config.toggle_enabled();
            st.last_epoch = st.config.epoch();
            st.engine.reset();
            if let Some(cb) = &st.notify_ui {
                cb();
            }
            return false;
        }

        if is_keydown && alt_down && !ctrl_down && !win_down && vk == b'Z' as u16 {
            st.ctrl_shift_armed = false;
            st.config.toggle_enabled();
            st.last_epoch = st.config.epoch();
            st.engine.reset();
            mark_swallowed(&mut st.swallowed_vks, vk);
            if let Some(cb) = &st.notify_ui {
                cb();
            }
            return true;
        }

        // Phím tắt toàn cục `Ctrl + Alt + M`: lấy nhanh từ vừa gõ đưa vào Bảng gõ tắt
        if is_keydown && ctrl_down && alt_down && !win_down && vk == b'M' as u16 {
            st.ctrl_shift_armed = false;
            let word = st.engine.latest_word_for_macro().unwrap_or_default();
            st.engine.reset();
            mark_swallowed(&mut st.swallowed_vks, vk);
            if let Some(cb) = &st.on_quick_add_macro {
                cb(word);
            }
            return true;
        }

        if is_keyup {
            if (vk as usize) < st.swallowed_vks.len() && st.swallowed_vks[vk as usize] {
                st.swallowed_vks[vk as usize] = false;
                return true;
            }
            return false;
        }

        if !is_keydown {
            return false;
        }

        let vn_enabled = st.config.is_enabled();
        let macro_active = st.config.is_macro_enabled()
            && (vn_enabled || st.config.is_macro_in_english_mode());

        // Khi đang focus vào cửa sổ Bảng gõ tắt của chính Viki, nhường toàn bộ xử lý gõ tiếng Việt
        // trực tiếp cho `edit_subclass_proc` để tránh xử lý kép và đảm bảo luôn gõ dấu mượt mà.
        if crate::platform::macro_window::is_macro_window_hwnd(st.last_foreground_hwnd) {
            return false;
        }

        if !vn_enabled && !macro_active {
            if !st.engine.is_empty() {
                st.engine.reset();
            }
            return false;
        }

        if ctrl_down || alt_down || win_down {
            if !is_ctrl_vk && !matches!(vk, VK_MENU | VK_LMENU | VK_RMENU | VK_LWIN | VK_RWIN) {
                st.engine.reset();
            }
            return false;
        }

        let method = st.config.input_method();
        let tone_style = st.config.tone_style();

        if vk == VK_BACK {
            let action = if vn_enabled {
                st.engine.on_backspace(method, tone_style)
            } else {
                st.engine.on_backspace_raw()
            };
            match action {
                EngineAction::PassThrough => return false,
                EngineAction::Replace { backspaces, text } => {
                    mark_swallowed(&mut st.swallowed_vks, vk);
                    send_unicode_replacement(backspaces, &text, None, 0);
                    return true;
                }
            }
        }

        // Kích hoạt bung Gõ tắt khi bấm `Space` (`Shift + Space` bỏ qua 1 lần)
        if vk == VK_SPACE {
            if macro_active && !shift_down {
                if try_trigger_macro_with_char(&mut st, vn_enabled, method, Some(' '), None) {
                    mark_swallowed(&mut st.swallowed_vks, vk);
                    return true;
                }
            }
            if vn_enabled {
                st.engine.on_space();
            } else {
                st.engine.reset();
            }
            return false;
        }

        // Kích hoạt bung Gõ tắt khi bấm `Enter` hoặc `Tab`
        if matches!(vk, VK_RETURN | VK_TAB) {
            if macro_active && !shift_down {
                if try_trigger_macro_with_char(&mut st, vn_enabled, method, None, Some(vk)) {
                    mark_swallowed(&mut st.swallowed_vks, vk);
                    return true;
                }
            }
            st.engine.reset();
            return false;
        }

        if is_navigation_or_boundary_vk(vk) {
            st.engine.reset();
            return false;
        }

        if is_shift_vk || vk == VK_CAPITAL {
            return false;
        }

        // 7. Kích hoạt bung Gõ tắt khi gõ dấu câu kết thúc từ (`. , ; : ! ? ) ] }`)
        // Lưu ý: ở chế độ Tiếng Việt Telex, `[`/`{` (`VK_OEM_4`) và `]`/`}` (`VK_OEM_6`) là phím tắt `ơ`/`ư` nên đi vào Core Engine.
        let telex_brackets_active = vn_enabled && method == InputMethod::Telex;
        if let Some(punct_ch) =
            translate_vk_to_trigger_punct(vk, shift_down, telex_brackets_active)
        {
            if macro_active
                && try_trigger_macro_with_char(&mut st, vn_enabled, method, Some(punct_ch), None)
            {
                mark_swallowed(&mut st.swallowed_vks, vk);
                return true;
            }
            st.engine.reset();
            return false;
        }

        let caps_on = (GetKeyState(VK_CAPITAL as i32) & 0x0001) != 0;
        let Some(ch) = translate_vk_to_ascii(vk, shift_down, caps_on, telex_brackets_active) else {
            st.engine.reset();
            return false;
        };

        let action = if vn_enabled {
            st.engine.feed_key(ch, method, tone_style)
        } else {
            let macros = Arc::clone(&st.cached_macros);
            st.engine
                .feed_key_with_macros(ch, false, method, tone_style, Some(&macros))
        };

        match action {
            EngineAction::PassThrough => false,
            EngineAction::Replace { backspaces, text } => {
                mark_swallowed(&mut st.swallowed_vks, vk);
                send_unicode_replacement(backspaces, &text, None, 0);
                true
            }
        }
    });

    if handled {
        1
    } else {
        CallNextHookEx(null_mut(), n_code, w_param, l_param)
    }
}

/// Thực thi tra cứu & bung gõ tắt kèm biến động OS (`{date}`, `{time}`, `{clipboard}`) và thẻ con trỏ `{|}`.
unsafe fn try_trigger_macro_with_char(
    st: &mut HookThreadState,
    vn_enabled: bool,
    method: InputMethod,
    trailing_char: Option<char>,
    trailing_vk: Option<u16>,
) -> bool {
    let macros = Arc::clone(&st.cached_macros);
    let ctx = if st
        .engine
        .pending_macro_needs_os_context(&macros, vn_enabled, method)
    {
        collect_win32_macro_context()
    } else {
        MacroContext::default()
    };

    let Some((backspaces, mut exp)) =
        st.engine
            .try_expand_macro_rich(&macros, vn_enabled, method, &ctx)
    else {
        return false;
    };

    // Nếu mẫu gõ tắt có chỉ định vị trí con trỏ `{|}` (vd `<div>{|}</div>` hoặc `Kính gửi {|},`):
    // - Khi kích hoạt bằng `Tab` hoặc `Enter`: không chèn thêm `Tab`/`Enter` dư phía sau, đưa thẳng con trỏ vào `{|}` (giống Emmet/Snippet).
    // - Khi kích hoạt bằng `Space` hoặc dấu câu: vẫn chèn ký tự đó và lùi thêm 1 bước để con trỏ nằm đúng tại `{|}`.
    let (final_trailing_vk, cursor_left_steps) = match exp.cursor_back_chars {
        Some(back_steps) => {
            let extra = if let Some(ch) = trailing_char {
                exp.text.push(ch);
                1
            } else {
                0
            };
            (None, back_steps + extra)
        }
        None => {
            if let Some(ch) = trailing_char {
                exp.text.push(ch);
            }
            (trailing_vk, 0)
        }
    };

    send_unicode_replacement(backspaces, &exp.text, final_trailing_vk, cursor_left_steps);
    true
}

/// Thu thập ngày giờ hệ thống (múi giờ địa phương) và văn bản Unicode hiện có trong Clipboard.
unsafe fn collect_win32_macro_context() -> MacroContext {
    let mut st: SYSTEMTIME = zeroed();
    GetLocalTime(&mut st);
    let date = format!("{:02}/{:02}/{:04}", st.wDay, st.wMonth, st.wYear);
    let time = format!("{:02}:{:02}", st.wHour, st.wMinute);
    let clipboard = read_clipboard_unicode_text().unwrap_or_default();
    MacroContext {
        date,
        time,
        clipboard,
    }
}

unsafe fn read_clipboard_unicode_text() -> Option<String> {
    if OpenClipboard(null_mut()) == 0 {
        return None;
    }
    let mut result = None;
    let handle: HANDLE = GetClipboardData(CF_UNICODETEXT_FMT);
    if !handle.is_null() {
        let ptr = GlobalLock(handle) as *const u16;
        if !ptr.is_null() {
            // Giới hạn tối đa 4096 ký tự từ Clipboard để đảm bảo an toàn độ trễ cho Hook
            let mut len = 0usize;
            while len < 4096 && *ptr.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let text = String::from_utf16_lossy(slice).replace("\r\n", "\n");
            let _ = GlobalUnlock(handle);
            result = Some(text);
        }
    }
    let _ = CloseClipboard();
    result
}

unsafe fn write_clipboard_unicode_text(text: &str) {
    if OpenClipboard(null_mut()) == 0 {
        return;
    }
    let _ = EmptyClipboard();
    let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = utf16.len() * size_of::<u16>();
    let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
    if !hmem.is_null() {
        let ptr = GlobalLock(hmem) as *mut u16;
        if !ptr.is_null() {
            std::ptr::copy_nonoverlapping(utf16.as_ptr(), ptr, utf16.len());
            let _ = GlobalUnlock(hmem);
            let _ = SetClipboardData(CF_UNICODETEXT_FMT, hmem);
        }
    }
    let _ = CloseClipboard();
}

unsafe fn clear_clipboard() {
    if OpenClipboard(null_mut()) == 0 {
        return;
    }
    let _ = EmptyClipboard();
    let _ = CloseClipboard();
}

#[inline]
fn push_vk_down(inputs: &mut Vec<INPUT>, vk: u16) {
    inputs.push(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: 0,
                time: 0,
                dwExtraInfo: VIKI_EXTRA_INFO,
            },
        },
    });
}

#[inline]
fn push_vk_up(inputs: &mut Vec<INPUT>, vk: u16) {
    inputs.push(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: KEYEVENTF_KEYUP,
                time: 0,
                dwExtraInfo: VIKI_EXTRA_INFO,
            },
        },
    });
}

unsafe fn send_inputs(inputs: &[INPUT]) {
    if !inputs.is_empty() {
        let _ = SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        );
    }
}

#[inline]
fn push_vk_pair_ext(inputs: &mut Vec<INPUT>, vk: u16) {
    inputs.push(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: KEYEVENTF_EXTENDEDKEY,
                time: 0,
                dwExtraInfo: VIKI_EXTRA_INFO,
            },
        },
    });
    inputs.push(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP,
                time: 0,
                dwExtraInfo: VIKI_EXTRA_INFO,
            },
        },
    });
}

#[inline]
fn clean_single_word(raw: &str) -> Option<String> {
    let token = raw.trim();
    if token.is_empty() || token.contains(char::is_whitespace) || token.chars().count() > 32 {
        None
    } else {
        Some(token.to_string())
    }
}

/// Lấy từ đang được bôi đen hoặc nằm ngay tại vị trí con trỏ trong ứng dụng đích
/// (gọi từ luồng UI chính, KHÔNG gọi bên trong callback `WH_KEYBOARD_LL`).
/// Tự động sao lưu và khôi phục lại nội dung Clipboard cũ của người dùng.
pub fn capture_word_at_cursor() -> Option<String> {
    unsafe {
        let backup = read_clipboard_unicode_text();

        // Chờ người dùng nhả phím Alt (tối đa ~400ms) và gửi Alt-Up để ứng dụng đích
        // không nhận nhầm tổ hợp tiếp theo thành Ctrl+Alt+C.
        for _ in 0..40 {
            if !is_key_pressed(VK_MENU) && !is_key_pressed(VK_LMENU) && !is_key_pressed(VK_RMENU) {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(10));
        }
        let mut release_mods = Vec::with_capacity(6);
        push_vk_up(&mut release_mods, VK_MENU);
        push_vk_up(&mut release_mods, VK_LMENU);
        push_vk_up(&mut release_mods, VK_RMENU);
        push_vk_up(&mut release_mods, VK_SHIFT);
        push_vk_up(&mut release_mods, VK_LSHIFT);
        push_vk_up(&mut release_mods, VK_RSHIFT);
        send_inputs(&release_mods);
        thread::sleep(std::time::Duration::from_millis(20));

        // 1. Thử copy vùng đang bôi đen (nếu có).
        clear_clipboard();
        let mut copy_inputs = Vec::with_capacity(4);
        push_vk_down(&mut copy_inputs, VK_CONTROL);
        push_vk_pair(&mut copy_inputs, b'C' as u16);
        push_vk_up(&mut copy_inputs, VK_CONTROL);
        send_inputs(&copy_inputs);
        thread::sleep(std::time::Duration::from_millis(75));

        let step1 = read_clipboard_unicode_text().unwrap_or_default();
        let mut result = clean_single_word(&step1);

        // 2. Nếu chưa bôi đen từ nào (hoặc trình soạn thảo như VS Code tự copy cả dòng khi không chọn)
        //    -> chọn đúng 1 từ ngay trước con trỏ bằng Ctrl+Shift+Left (kèm KEYEVENTF_EXTENDEDKEY).
        if result.is_none() {
            clear_clipboard();
            let mut select_copy = Vec::with_capacity(8);
            push_vk_down(&mut select_copy, VK_CONTROL);
            push_vk_down(&mut select_copy, VK_SHIFT);
            push_vk_pair_ext(&mut select_copy, VK_LEFT);
            push_vk_up(&mut select_copy, VK_SHIFT);
            push_vk_pair(&mut select_copy, b'C' as u16);
            push_vk_up(&mut select_copy, VK_CONTROL);
            send_inputs(&select_copy);
            thread::sleep(std::time::Duration::from_millis(80));

            let step2 = read_clipboard_unicode_text().unwrap_or_default();
            result = clean_single_word(&step2);

            // Bỏ vùng chọn để trả lại vị trí con trỏ bình thường trong ứng dụng đích.
            let mut unselect = Vec::with_capacity(2);
            push_vk_pair_ext(&mut unselect, VK_RIGHT);
            send_inputs(&unselect);
        }

        // Khôi phục lại Clipboard cũ của người dùng.
        if let Some(prev) = backup {
            write_clipboard_unicode_text(&prev);
        } else {
            clear_clipboard();
        }

        // Đảm bảo nhả toàn bộ phím bổ trợ (Ctrl/Alt/Shift trái-phải) để không bị kẹt trạng thái
        // khiến người dùng không gõ được tiếng Việt ngay sau khi cửa sổ Bảng gõ tắt mở lên.
        let mut final_release = Vec::with_capacity(9);
        for vk in [
            VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_MENU, VK_LMENU, VK_RMENU, VK_SHIFT,
            VK_LSHIFT, VK_RSHIFT,
        ] {
            push_vk_up(&mut final_release, vk);
        }
        send_inputs(&final_release);

        result
    }
}

#[inline]
fn mark_swallowed(table: &mut [bool; 256], vk: u16) {
    if (vk as usize) < table.len() {
        table[vk as usize] = true;
    }
}

#[inline]
unsafe fn is_key_pressed(vk: u16) -> bool {
    (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0
}

#[inline]
fn is_navigation_or_boundary_vk(vk: u16) -> bool {
    matches!(
        vk,
        VK_ESCAPE
            | VK_LEFT
            | VK_RIGHT
            | VK_UP
            | VK_DOWN
            | VK_HOME
            | VK_END
            | VK_PRIOR
            | VK_NEXT
            | VK_DELETE
            | VK_INSERT
    ) || (0x70..=0x87).contains(&vk)
}

#[inline]
fn translate_vk_to_trigger_punct(
    vk: u16,
    shift_down: bool,
    telex_brackets_active: bool,
) -> Option<char> {
    match (vk, shift_down) {
        (VK_OEM_COMMA, false) => Some(','),
        (VK_OEM_PERIOD, false) => Some('.'),
        (VK_OEM_1, false) => Some(';'),
        (VK_OEM_1, true) => Some(':'),
        (VK_OEM_2, true) => Some('?'),
        (0x31, true) => Some('!'),
        (0x30, true) => Some(')'),
        (VK_OEM_6, false) if !telex_brackets_active => Some(']'),
        (VK_OEM_6, true) if !telex_brackets_active => Some('}'),
        _ => None,
    }
}

#[inline]
fn translate_vk_to_ascii(
    vk: u16,
    shift_down: bool,
    caps_lock: bool,
    telex_brackets_active: bool,
) -> Option<char> {
    if (0x41..=0x5A).contains(&vk) {
        let is_upper = shift_down ^ caps_lock;
        let base = (vk as u8) - b'A';
        let ascii = if is_upper { b'A' + base } else { b'a' + base };
        return Some(ascii as char);
    }
    if (0x30..=0x39).contains(&vk) && !shift_down {
        return Some((vk as u8) as char);
    }
    if telex_brackets_active {
        let is_upper = shift_down ^ caps_lock;
        if vk == VK_OEM_4 {
            return Some(if is_upper { '{' } else { '[' });
        }
        if vk == VK_OEM_6 {
            return Some(if is_upper { '}' } else { ']' });
        }
    }
    None
}

#[inline]
fn push_vk_pair(inputs: &mut Vec<INPUT>, vk: u16) {
    inputs.push(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: 0,
                time: 0,
                dwExtraInfo: VIKI_EXTRA_INFO,
            },
        },
    });
    inputs.push(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: KEYEVENTF_KEYUP,
                time: 0,
                dwExtraInfo: VIKI_EXTRA_INFO,
            },
        },
    });
}

/// Phát nguyên tử lô `VK_BACK` + chuỗi UTF-16 (hỗ trợ `\n` qua `Shift+Enter` an toàn cho ứng dụng chat)
/// + phím ảo kết thúc tùy chọn (`VK_RETURN`/`VK_TAB`) + dịch lùi con trỏ `VK_LEFT` vào vị trí `{|}`.
unsafe fn send_unicode_replacement(
    backspaces: usize,
    text: &str,
    trailing_vk: Option<u16>,
    cursor_left_steps: usize,
) {
    let mut inputs: Vec<INPUT> =
        Vec::with_capacity((backspaces + text.len() + cursor_left_steps + 4) * 2);

    for _ in 0..backspaces {
        push_vk_pair(&mut inputs, VK_BACK);
    }

    for ch in text.chars() {
        if ch == '\n' {
            // Phát `Shift + Enter` để xuống dòng an toàn trong mọi ô chat (Zalo, Messenger, Discord, Teams)
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_SHIFT,
                        wScan: 0,
                        dwFlags: 0,
                        time: 0,
                        dwExtraInfo: VIKI_EXTRA_INFO,
                    },
                },
            });
            push_vk_pair(&mut inputs, VK_RETURN);
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_SHIFT,
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: VIKI_EXTRA_INFO,
                    },
                },
            });
            continue;
        }

        let mut utf16_buf = [0u16; 2];
        for &code_unit in ch.encode_utf16(&mut utf16_buf).iter() {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: 0,
                        wScan: code_unit,
                        dwFlags: KEYEVENTF_UNICODE,
                        time: 0,
                        dwExtraInfo: VIKI_EXTRA_INFO,
                    },
                },
            });
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: 0,
                        wScan: code_unit,
                        dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: VIKI_EXTRA_INFO,
                    },
                },
            });
        }
    }

    if let Some(vk) = trailing_vk {
        push_vk_pair(&mut inputs, vk);
    }

    for _ in 0..cursor_left_steps {
        push_vk_pair(&mut inputs, VK_LEFT);
    }

    if !inputs.is_empty() {
        let _ = SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        );
    }
}
