use std::cell::RefCell;
use std::fs;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Once};

use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetStockObject,
    InvalidateRect, LineTo, MoveToEx, RoundRect, SelectObject, SetBkColor, SetBkMode, SetTextColor,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER,
    DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FF_DONTCARE, HBRUSH, HDC,
    HFONT, NULL_BRUSH, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Controls::{
    DRAWITEMSTRUCT, EM_GETSEL, EM_REPLACESEL, EM_SETCUEBANNER, EM_SETSEL, MEASUREITEMSTRUCT,
    ODS_SELECTED,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, SetFocus, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME,
    VK_LEFT, VK_MENU, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect,
    GetSystemMetrics, GetWindowTextLengthW, GetWindowTextW, IsWindow, LoadCursorW, LoadIconW,
    MessageBoxW, MoveWindow, RegisterClassW, SendMessageW, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowTextW, ShowWindow, BS_OWNERDRAW, EN_CHANGE, GWLP_WNDPROC, HMENU, IDC_ARROW,
    LBN_DBLCLK, LBN_SELCHANGE, LBS_HASSTRINGS, LBS_NOINTEGRALHEIGHT, LBS_NOTIFY,
    LBS_OWNERDRAWFIXED, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL,
    MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MINMAXINFO, SM_CXSCREEN, SM_CYSCREEN, SW_RESTORE,
    SW_SHOW, WM_CHAR, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX,
    WM_DESTROY, WM_DRAWITEM, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN, WM_KILLFOCUS,
    WM_LBUTTONDOWN, WM_MEASUREITEM, WM_PAINT, WM_SETFOCUS, WM_SETFONT, WM_SIZE, WNDCLASSW,
    WNDPROC, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
    WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_THICKFRAME, WS_VISIBLE, WS_VSCROLL,
};

use crate::engine::{Engine, EngineAction, MacroTable, SharedConfig, ShortcutHint};

/// HWND của cửa sổ Bảng gõ tắt (0 nếu đang đóng), để luồng `WH_KEYBOARD_LL` nhường xử lý
/// gõ tiếng Việt trực tiếp cho `edit_subclass_proc` bên trong cửa sổ này.
static MACRO_WINDOW_HWND: AtomicIsize = AtomicIsize::new(0);

#[inline]
pub fn is_macro_window_hwnd(hwnd: HWND) -> bool {
    let active = MACRO_WINDOW_HWND.load(Ordering::Acquire);
    active != 0 && (hwnd as isize) == active
}

const CLASS_NAME: &str = "VikiFluentMacroStudioClass";

const ID_EDIT_SHORTCUT: usize = 2001;
const ID_EDIT_EXPANSION: usize = 2002;
const ID_BTN_ADD_SAVE: usize = 2003;
const ID_CHIP_DATE: usize = 2004;
const ID_CHIP_TIME: usize = 2005;
const ID_CHIP_CLIPBOARD: usize = 2006;
const ID_CHIP_CURSOR: usize = 2007;
const ID_CHIP_NEWLINE: usize = 2008;
const ID_EDIT_SEARCH: usize = 2009;
const ID_BTN_CLEAR_SEARCH: usize = 2010;
const ID_BTN_DELETE: usize = 2011;
const ID_BTN_IMPORT: usize = 2012;
const ID_BTN_OPEN_FILE: usize = 2013;
const ID_BTN_RELOAD: usize = 2014;
const ID_LISTBOX: usize = 2015;
const ID_BTN_TOGGLE_MACRO: usize = 2016;
const ID_BTN_TOGGLE_EN_MACRO: usize = 2017;

const BN_CLICKED_CODE: u16 = 0;

// Bảng màu Fluent 2 hiện đại (định dạng Win32 COLORREF = 0x00BBGGRR)
#[inline]
const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const COL_BG_APP: COLORREF = rgb(244, 246, 250);
const COL_CARD_WHITE: COLORREF = rgb(255, 255, 255);
const COL_CARD_HEADER: COLORREF = rgb(248, 250, 252);
const COL_ROW_ALT: COLORREF = rgb(250, 251, 253);
const COL_BORDER: COLORREF = rgb(224, 231, 241);
const COL_INPUT_BORDER: COLORREF = rgb(203, 213, 225);

const COL_BRAND_PRIMARY: COLORREF = rgb(225, 29, 72); // #E11D48
const COL_BRAND_ACTIVE: COLORREF = rgb(190, 18, 60); // #BE123C
const COL_BRAND_SOFT_BG: COLORREF = rgb(255, 241, 242); // #FFF1F2
const COL_BRAND_PILL_BORDER: COLORREF = rgb(253, 164, 175);

const COL_TEXT_PRIMARY: COLORREF = rgb(15, 23, 42);
const COL_TEXT_SECONDARY: COLORREF = rgb(100, 116, 139);
const COL_TEXT_MUTED: COLORREF = rgb(148, 163, 184);

const COL_KEYCAP_BG: COLORREF = rgb(241, 245, 249);
const COL_KEYCAP_BORDER: COLORREF = rgb(203, 213, 225);

const COL_CHIP_BG: COLORREF = rgb(241, 245, 249);
const COL_SMART_BADGE_BG: COLORREF = rgb(238, 242, 255);
const COL_SMART_BADGE_FG: COLORREF = rgb(67, 56, 202);

const COL_TOGGLE_ON_GREEN: COLORREF = rgb(16, 185, 129);
const COL_TOGGLE_ON_BLUE: COLORREF = rgb(37, 99, 235);
const COL_TOGGLE_OFF: COLORREF = rgb(203, 213, 225);

const COL_DANGER_FG: COLORREF = rgb(220, 38, 38);
const COL_DANGER_BORDER: COLORREF = rgb(252, 165, 165);
const COL_INFO_BLUE: COLORREF = rgb(37, 99, 235);
const COL_WARN_AMBER: COLORREF = rgb(217, 119, 6);
const COL_SUCCESS_GREEN: COLORREF = rgb(5, 150, 105);

#[derive(Clone)]
struct StatusBanner {
    text: String,
    color: COLORREF,
}

impl Default for StatusBanner {
    fn default() -> Self {
        Self {
            text: "Mẹo: Nhấn Enter để lưu liên tiếp • Gõ từ tắt + Space/Enter/Tab/dấu câu để bung • Shift+Space bỏ qua 1 lần".to_string(),
            color: COL_TEXT_SECONDARY,
        }
    }
}

struct MacroStudioState {
    hwnd: HWND,
    dpi: u32,
    font_title: HFONT,
    font_semibold: HFONT,
    font_regular: HFONT,
    font_small: HFONT,
    white_brush: HBRUSH,

    edit_shortcut: HWND,
    edit_expansion: HWND,
    edit_search: HWND,
    listbox: HWND,

    btn_add_save: HWND,
    btn_toggle_macro: HWND,
    btn_toggle_en: HWND,
    btn_clear_search: HWND,
    btn_delete: HWND,
    btn_import: HWND,
    btn_open_file: HWND,
    btn_reload: HWND,
    chips: [HWND; 5],

    orig_edit_shortcut_proc: WNDPROC,
    orig_edit_expansion_proc: WNDPROC,
    orig_edit_search_proc: WNDPROC,
    orig_listbox_proc: WNDPROC,

    config: Option<Arc<SharedConfig>>,
    notify_tray: Option<Arc<dyn Fn() + Send + Sync>>,
    local_engine: Engine,
    filtered_pairs: Vec<(String, String)>,
    total_count: usize,
    is_updating_existing: bool,
    pending_focus_expansion: bool,
    status: StatusBanner,
}

impl Default for MacroStudioState {
    fn default() -> Self {
        Self {
            hwnd: null_mut(),
            dpi: 96,
            font_title: null_mut(),
            font_semibold: null_mut(),
            font_regular: null_mut(),
            font_small: null_mut(),
            white_brush: null_mut(),
            edit_shortcut: null_mut(),
            edit_expansion: null_mut(),
            edit_search: null_mut(),
            listbox: null_mut(),
            btn_add_save: null_mut(),
            btn_toggle_macro: null_mut(),
            btn_toggle_en: null_mut(),
            btn_clear_search: null_mut(),
            btn_delete: null_mut(),
            btn_import: null_mut(),
            btn_open_file: null_mut(),
            btn_reload: null_mut(),
            chips: [null_mut(); 5],
            orig_edit_shortcut_proc: None,
            orig_edit_expansion_proc: None,
            orig_edit_search_proc: None,
            orig_listbox_proc: None,
            config: None,
            notify_tray: None,
            local_engine: Engine::new(),
            filtered_pairs: Vec::new(),
            total_count: 0,
            is_updating_existing: false,
            pending_focus_expansion: false,
            status: StatusBanner::default(),
        }
    }
}

impl MacroStudioState {
    #[inline]
    fn sc(&self, px: i32) -> i32 {
        ((px as i64 * self.dpi as i64 + 48) / 96) as i32
    }
}

thread_local! {
    static STUDIO_UI: RefCell<MacroStudioState> = RefCell::new(MacroStudioState::default());
}

static REGISTER_CLASS_ONCE: Once = Once::new();

fn to_wide(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

/// Mở hoặc đưa cửa sổ "Bảng Gõ Tắt Thông Minh - Viki IME" lên tiền cảnh.
pub fn show_macro_manager_window(
    config: Arc<SharedConfig>,
    notify_tray: Option<Arc<dyn Fn() + Send + Sync>>,
) {
    show_macro_manager_with_shortcut(config, notify_tray, None);
}

/// Mở hoặc đưa cửa sổ Bảng Gõ Tắt lên tiền cảnh và điền sẵn từ viết tắt nhanh (nếu có).
pub fn show_macro_manager_with_shortcut(
    config: Arc<SharedConfig>,
    notify_tray: Option<Arc<dyn Fn() + Send + Sync>>,
    prefill_shortcut: Option<&str>,
) {
    unsafe {
        let existing = STUDIO_UI.with(|c| c.borrow().hwnd);
        if !existing.is_null() && IsWindow(existing) != 0 {
            ShowWindow(existing, SW_RESTORE);
            SetForegroundWindow(existing);
            if let Some(word) = prefill_shortcut {
                apply_prefill_shortcut(word);
            }
            return;
        }

        let h_instance = GetModuleHandleW(null_mut());
        let class_wide = to_wide(CLASS_NAME);

        REGISTER_CLASS_ONCE.call_once(|| {
            let app_icon = LoadIconW(h_instance, 1usize as *const u16);
            let bg_brush = CreateSolidBrush(COL_BG_APP);
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(studio_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: h_instance,
                hIcon: app_icon,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: bg_brush,
                lpszMenuName: null(),
                lpszClassName: class_wide.as_ptr(),
            };
            let _ = RegisterClassW(&wc);
        });

        STUDIO_UI.with(|c| {
            let mut st = c.borrow_mut();
            st.config = Some(config);
            st.notify_tray = notify_tray;
            st.status = StatusBanner::default();
        });

        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let init_w = 780.min(screen_w - 40);
        let init_h = 600.min(screen_h - 60);
        let pos_x = ((screen_w - init_w) / 2).max(20);
        let pos_y = ((screen_h - init_h) / 2).max(20);

        let title = to_wide("Bảng Gõ Tắt Thông Minh - Viki IME");
        let hwnd = CreateWindowExW(
            0,
            class_wide.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED
                | WS_CAPTION
                | WS_SYSMENU
                | WS_MINIMIZEBOX
                | WS_MAXIMIZEBOX
                | WS_THICKFRAME
                | WS_CLIPCHILDREN
                | WS_VISIBLE,
            pos_x,
            pos_y,
            init_w,
            init_h,
            null_mut(),
            null_mut(),
            h_instance,
            null(),
        );

        if !hwnd.is_null() {
            // Bật bo góc cửa sổ chuẩn Windows 11
            let corner_pref: u32 = DWMWCP_ROUND as u32;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &corner_pref as *const u32 as *const _,
                size_of::<u32>() as u32,
            );
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            if let Some(word) = prefill_shortcut {
                apply_prefill_shortcut(word);
            }
        }
    }
}

unsafe fn apply_prefill_shortcut(word: &str) {
    let trimmed = word.trim();
    if trimmed.is_empty() {
        return;
    }
    let (edit_shortcut, edit_expansion, cfg_opt) = STUDIO_UI.with(|c| {
        let mut st = c.borrow_mut();
        st.pending_focus_expansion = true;
        (st.edit_shortcut, st.edit_expansion, st.config.clone())
    });
    if edit_shortcut.is_null() || edit_expansion.is_null() {
        return;
    }

    set_control_text(edit_shortcut, trimmed);
    let existing_val = cfg_opt.and_then(|cfg| cfg.macro_table().expand(trimmed));
    match existing_val {
        Some(val) => {
            set_control_text(edit_expansion, &val);
            let len = val.encode_utf16().count() as isize;
            SendMessageW(edit_expansion, EM_SETSEL, 0, len);
        }
        None => {
            set_control_text(edit_expansion, "");
        }
    }
    update_live_shortcut_hint();
    SetFocus(edit_expansion);
}

unsafe extern "system" fn studio_wnd_proc(
    hwnd: HWND,
    msg: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    match msg {
        // Khi cửa sổ được kích hoạt sau Ctrl+Alt+M, đảm bảo con trỏ luôn nằm ở ô "Nội dung thay thế".
        0x0006 /* WM_ACTIVATE */ => {
            if (w_param & 0xFFFF) != 0 {
                let target = STUDIO_UI.with(|c| {
                    let mut st = c.borrow_mut();
                    if st.pending_focus_expansion {
                        st.pending_focus_expansion = false;
                        st.edit_expansion
                    } else {
                        null_mut()
                    }
                });
                if !target.is_null() {
                    SetFocus(target);
                    return 0;
                }
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        WM_CREATE => {
            MACRO_WINDOW_HWND.store(hwnd as isize, Ordering::Release);
            init_window_controls(hwnd);
            refresh_filtered_list(None);
            layout_controls(hwnd);
            let edit_s = STUDIO_UI.with(|c| c.borrow().edit_shortcut);
            if !edit_s.is_null() {
                let _ = SetFocus(edit_s);
            }
            0
        }
        WM_GETMINMAXINFO => {
            if l_param != 0 {
                let mmi = &mut *(l_param as *mut MINMAXINFO);
                let (min_w, min_h) = STUDIO_UI.with(|c| {
                    let st = c.borrow();
                    (st.sc(680), st.sc(520))
                });
                mmi.ptMinTrackSize.x = min_w;
                mmi.ptMinTrackSize.y = min_h;
            }
            0
        }
        WM_SIZE => {
            layout_controls(hwnd);
            InvalidateRect(hwnd, null(), 1);
            0
        }
        WM_MEASUREITEM => {
            if l_param != 0 {
                let mis = &mut *(l_param as *mut MEASUREITEMSTRUCT);
                if mis.CtlID as usize == ID_LISTBOX {
                    let row_h = STUDIO_UI.with(|c| c.borrow().sc(38));
                    mis.itemHeight = row_h as u32;
                    return 1;
                }
            }
            0
        }
        WM_DRAWITEM => {
            if l_param != 0 {
                let dis = &*(l_param as *const DRAWITEMSTRUCT);
                let ctl_id = dis.CtlID as usize;
                if ctl_id == ID_LISTBOX {
                    draw_macro_list_row(dis);
                    return 1;
                } else {
                    draw_fluent_button(dis);
                    return 1;
                }
            }
            0
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let hdc = w_param as HDC;
            SetBkColor(hdc, COL_CARD_WHITE);
            SetTextColor(hdc, COL_TEXT_PRIMARY);
            STUDIO_UI.with(|c| c.borrow().white_brush as LRESULT)
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint_window_background_and_cards(hwnd);
            0
        }
        WM_COMMAND => {
            let control_id = w_param & 0xFFFF;
            let notify_code = ((w_param >> 16) & 0xFFFF) as u16;
            handle_command(hwnd, control_id, notify_code);
            0
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            MACRO_WINDOW_HWND.store(0, Ordering::Release);
            cleanup_gdi_resources();
            0
        }
        _ => DefWindowProcW(hwnd, msg, w_param, l_param),
    }
}

unsafe fn create_dpi_font(dpi: u32, pt_size: i32, weight: i32) -> HFONT {
    let height = -((pt_size * dpi as i32 + 36) / 72);
    let face = to_wide("Segoe UI");
    CreateFontW(
        height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        (DEFAULT_PITCH | FF_DONTCARE) as u32,
        face.as_ptr(),
    )
}

unsafe fn init_window_controls(hwnd: HWND) {
    let h_inst = GetModuleHandleW(null_mut());
    let raw_dpi = GetDpiForWindow(hwnd);
    let dpi = if raw_dpi == 0 { 96 } else { raw_dpi };

    // Lưu DPI trước khi tạo `LISTBOX` để `WM_MEASUREITEM` tính đúng chiều cao dòng ngay lập tức.
    STUDIO_UI.with(|c| {
        c.borrow_mut().dpi = dpi;
    });

    let font_title = create_dpi_font(dpi, 14, 700);
    let font_semibold = create_dpi_font(dpi, 10, 600);
    let font_regular = create_dpi_font(dpi, 10, 400);
    let font_small = create_dpi_font(dpi, 9, 400);
    let white_brush = CreateSolidBrush(COL_CARD_WHITE);

    let cls_edit = to_wide("EDIT");
    let cls_btn = to_wide("BUTTON");
    let cls_list = to_wide("LISTBOX");

    let mk = |cls: &[u16], text: &str, style: u32, id: usize, font: HFONT| -> HWND {
        let txt = to_wide(text);
        let ctrl = CreateWindowExW(
            0,
            cls.as_ptr(),
            txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            10,
            10,
            hwnd,
            id as HMENU,
            h_inst,
            null(),
        );
        if !ctrl.is_null() && !font.is_null() {
            SendMessageW(ctrl, WM_SETFONT, font as WPARAM, 1);
        }
        ctrl
    };

    let edit_style = WS_TABSTOP | 0x0080; // ES_AUTOHSCROLL
    let edit_shortcut = mk(&cls_edit, "", edit_style, ID_EDIT_SHORTCUT, font_semibold);
    let edit_expansion = mk(&cls_edit, "", edit_style, ID_EDIT_EXPANSION, font_regular);
    let edit_search = mk(&cls_edit, "", edit_style, ID_EDIT_SEARCH, font_regular);

    let cue_short = to_wide("vd: dc, kg, email...");
    let cue_exp = to_wide("vd: Kính gửi Anh/Chị {|}, hoặc hôm nay {date}");
    let cue_search = to_wide("Tìm nhanh theo từ tắt hoặc nội dung (hỗ trợ tìm không dấu)...");
    SendMessageW(edit_shortcut, EM_SETCUEBANNER, 1, cue_short.as_ptr() as LPARAM);
    SendMessageW(edit_expansion, EM_SETCUEBANNER, 1, cue_exp.as_ptr() as LPARAM);
    SendMessageW(edit_search, EM_SETCUEBANNER, 1, cue_search.as_ptr() as LPARAM);

    let btn_style = WS_TABSTOP | BS_OWNERDRAW as u32;
    let btn_toggle_macro = mk(&cls_btn, "Bật gõ tắt", btn_style, ID_BTN_TOGGLE_MACRO, font_small);
    let btn_toggle_en = mk(
        &cls_btn,
        "Cả chế độ E",
        btn_style,
        ID_BTN_TOGGLE_EN_MACRO,
        font_small,
    );
    let btn_add_save = mk(&cls_btn, "+ Thêm mới", btn_style, ID_BTN_ADD_SAVE, font_semibold);

    let chip_defs = [
        (ID_CHIP_DATE, "+ {date}"),
        (ID_CHIP_TIME, "+ {time}"),
        (ID_CHIP_CLIPBOARD, "+ {clipboard}"),
        (ID_CHIP_CURSOR, "+ {|} Con trỏ"),
        (ID_CHIP_NEWLINE, "+ \\n Dòng mới"),
    ];
    let mut chips = [null_mut(); 5];
    for (i, &(cid, label)) in chip_defs.iter().enumerate() {
        chips[i] = mk(&cls_btn, label, BS_OWNERDRAW as u32, cid, font_small);
    }

    let btn_clear_search = mk(&cls_btn, "✕", BS_OWNERDRAW as u32, ID_BTN_CLEAR_SEARCH, font_small);
    let btn_delete = mk(&cls_btn, "Xóa mục", btn_style, ID_BTN_DELETE, font_regular);
    let btn_import = mk(&cls_btn, "Nhập file...", btn_style, ID_BTN_IMPORT, font_regular);
    let btn_open_file = mk(&cls_btn, "Mở macros.txt", btn_style, ID_BTN_OPEN_FILE, font_regular);
    let btn_reload = mk(&cls_btn, "Nạp lại", btn_style, ID_BTN_RELOAD, font_regular);

    let list_style = WS_TABSTOP
        | WS_VSCROLL
        | (LBS_NOTIFY | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT) as u32;
    let listbox = mk(&cls_list, "", list_style, ID_LISTBOX, font_regular);

    // Subclass các ô nhập liệu và danh sách để xử lý phím tắt `Enter`, `Tab`, `Escape`, `Delete` mượt mà
    let orig_s = replace_wndproc(edit_shortcut, edit_subclass_proc);
    let orig_e = replace_wndproc(edit_expansion, edit_subclass_proc);
    let orig_q = replace_wndproc(edit_search, edit_subclass_proc);
    let orig_l = replace_wndproc(listbox, listbox_subclass_proc);

    STUDIO_UI.with(|c| {
        let mut st = c.borrow_mut();
        st.hwnd = hwnd;
        st.dpi = dpi;
        st.font_title = font_title;
        st.font_semibold = font_semibold;
        st.font_regular = font_regular;
        st.font_small = font_small;
        st.white_brush = white_brush;

        st.edit_shortcut = edit_shortcut;
        st.edit_expansion = edit_expansion;
        st.edit_search = edit_search;
        st.listbox = listbox;

        st.btn_add_save = btn_add_save;
        st.btn_toggle_macro = btn_toggle_macro;
        st.btn_toggle_en = btn_toggle_en;
        st.btn_clear_search = btn_clear_search;
        st.btn_delete = btn_delete;
        st.btn_import = btn_import;
        st.btn_open_file = btn_open_file;
        st.btn_reload = btn_reload;
        st.chips = chips;

        st.orig_edit_shortcut_proc = orig_s;
        st.orig_edit_expansion_proc = orig_e;
        st.orig_edit_search_proc = orig_q;
        st.orig_listbox_proc = orig_l;
    });
}

unsafe fn replace_wndproc(
    ctrl: HWND,
    new_proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
) -> WNDPROC {
    let prev = SetWindowLongPtrW(ctrl, GWLP_WNDPROC, new_proc as usize as isize);
    if prev == 0 {
        None
    } else {
        Some(std::mem::transmute::<isize, unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>(prev))
    }
}

unsafe extern "system" fn edit_subclass_proc(
    hwnd: HWND,
    msg: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    let (parent, edit_s, edit_e, edit_q, orig_proc) = STUDIO_UI.with(|c| {
        let st = c.borrow();
        let orig = if hwnd == st.edit_shortcut {
            st.orig_edit_shortcut_proc
        } else if hwnd == st.edit_expansion {
            st.orig_edit_expansion_proc
        } else {
            st.orig_edit_search_proc
        };
        (st.hwnd, st.edit_shortcut, st.edit_expansion, st.edit_search, orig)
    });

    if msg == WM_KEYDOWN {
        let vk = w_param as u16;
        if vk == VK_RETURN && (hwnd == edit_s || hwnd == edit_e) {
            STUDIO_UI.with(|c| c.borrow_mut().local_engine.reset());
            SendMessageW(parent, WM_COMMAND, ID_BTN_ADD_SAVE, 0);
            return 0;
        }
        if vk == VK_TAB {
            STUDIO_UI.with(|c| c.borrow_mut().local_engine.reset());
            let next = if hwnd == edit_s {
                edit_e
            } else if hwnd == edit_e {
                edit_q
            } else {
                edit_s
            };
            if !next.is_null() {
                let _ = SetFocus(next);
                SendMessageW(next, EM_SETSEL, 0, -1);
            }
            return 0;
        }
        if vk == VK_ESCAPE {
            STUDIO_UI.with(|c| c.borrow_mut().local_engine.reset());
            if hwnd == edit_q && !read_control_text(edit_q).is_empty() {
                set_control_text(edit_q, "");
                return 0;
            }
            set_control_text(edit_s, "");
            set_control_text(edit_e, "");
            let _ = SetFocus(edit_s);
            return 0;
        }

        let ctrl_down = (GetKeyState(VK_CONTROL as i32) & 0x8000u16 as i16) != 0;
        let alt_down = (GetKeyState(VK_MENU as i32) & 0x8000u16 as i16) != 0;
        if ctrl_down || alt_down {
            STUDIO_UI.with(|c| c.borrow_mut().local_engine.reset());
        } else if vk == VK_BACK {
            let cfg_opt = STUDIO_UI.with(|c| c.borrow().config.clone());
            if let Some(cfg) = cfg_opt {
                if cfg.is_enabled() {
                    let action = STUDIO_UI.with(|c| {
                        c.borrow_mut()
                            .local_engine
                            .on_backspace(cfg.input_method(), cfg.tone_style())
                    });
                    if let EngineAction::Replace { backspaces, text } = action {
                        apply_edit_replacement(hwnd, backspaces, &text);
                        return 0;
                    }
                } else {
                    STUDIO_UI.with(|c| c.borrow_mut().local_engine.reset());
                }
            }
        } else if vk == VK_SPACE {
            STUDIO_UI.with(|c| c.borrow_mut().local_engine.on_space());
        } else if matches!(vk, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_DELETE) {
            STUDIO_UI.with(|c| c.borrow_mut().local_engine.reset());
        }
    }

    if matches!(msg, WM_LBUTTONDOWN | WM_SETFOCUS | WM_KILLFOCUS) {
        STUDIO_UI.with(|c| c.borrow_mut().local_engine.reset());
    }

    // Chặn tiếng "ding" của Windows khi nhấn Enter/Tab/Escape trên ô EDIT 1 dòng
    if msg == WM_CHAR && matches!(w_param, 0x0D | 0x09 | 0x1B) {
        return 0;
    }

    // Xử lý gõ tiếng Việt trực tiếp (Telex / VNI) trong mọi ô EDIT của Bảng gõ tắt
    // để không phụ thuộc `SendInput` của `WH_KEYBOARD_LL`.
    if msg == WM_CHAR {
        let ctrl_down = (GetKeyState(VK_CONTROL as i32) & 0x8000u16 as i16) != 0;
        let alt_down = (GetKeyState(VK_MENU as i32) & 0x8000u16 as i16) != 0;
        if !ctrl_down && !alt_down {
            if let Some(ch) = char::from_u32(w_param as u32) {
                if !ch.is_control() && ch != ' ' {
                    let cfg_opt = STUDIO_UI.with(|c| c.borrow().config.clone());
                    if let Some(cfg) = cfg_opt {
                        if cfg.is_enabled() {
                            let action = STUDIO_UI.with(|c| {
                                c.borrow_mut().local_engine.feed_key(
                                    ch,
                                    cfg.input_method(),
                                    cfg.tone_style(),
                                )
                            });
                            if let EngineAction::Replace { backspaces, text } = action {
                                apply_edit_replacement(hwnd, backspaces, &text);
                                return 0;
                            }
                        } else {
                            STUDIO_UI.with(|c| c.borrow_mut().local_engine.reset());
                        }
                    }
                }
            }
        }
    }

    CallWindowProcW(orig_proc, hwnd, msg, w_param, l_param)
}

unsafe fn apply_edit_replacement(edit_hwnd: HWND, backspaces: usize, text: &str) {
    let mut start: u32 = 0;
    let mut end: u32 = 0;
    SendMessageW(
        edit_hwnd,
        EM_GETSEL,
        &mut start as *mut u32 as WPARAM,
        &mut end as *mut u32 as LPARAM,
    );
    let new_start = start.saturating_sub(backspaces as u32);
    SendMessageW(edit_hwnd, EM_SETSEL, new_start as WPARAM, end as LPARAM);
    let wide = to_wide(text);
    SendMessageW(edit_hwnd, EM_REPLACESEL, 1, wide.as_ptr() as LPARAM);
}

unsafe extern "system" fn listbox_subclass_proc(
    hwnd: HWND,
    msg: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    let (parent, orig_proc) = STUDIO_UI.with(|c| {
        let st = c.borrow();
        (st.hwnd, st.orig_listbox_proc)
    });
    if msg == WM_KEYDOWN && (w_param as u16) == VK_DELETE {
        SendMessageW(parent, WM_COMMAND, ID_BTN_DELETE, 0);
        return 0;
    }
    CallWindowProcW(orig_proc, hwnd, msg, w_param, l_param)
}

/// Sắp xếp co giãn linh hoạt (Responsive Layout) cho mọi kích thước cửa sổ và tỷ lệ màn hình HiDPI.
unsafe fn layout_controls(hwnd: HWND) {
    let mut rc: RECT = zeroed();
    GetClientRect(hwnd, &mut rc);
    let cw = rc.right - rc.left;
    let ch = rc.bottom - rc.top;
    if cw <= 100 || ch <= 100 {
        return;
    }

    // Tính toàn bộ tọa độ trong phạm vi mượn ngắn, sau đó mới gọi `MoveWindow` bên ngoài `RefCell`.
    let moves: Vec<(HWND, i32, i32, i32, i32)> = STUDIO_UI.with(|c| {
        let st = c.borrow();
        let mut ops = Vec::with_capacity(16);
        let m = st.sc(16);

        let tog_h = st.sc(28);
        let tog_y = st.sc(15);
        let tog2_w = st.sc(138);
        let tog1_w = st.sc(114);
        let tog2_x = cw - m - tog2_w;
        let tog1_x = tog2_x - st.sc(8) - tog1_w;
        ops.push((st.btn_toggle_macro, tog1_x, tog_y, tog1_w, tog_h));
        ops.push((st.btn_toggle_en, tog2_x, tog_y, tog2_w, tog_h));

        let inner_pad = st.sc(14);
        let row1_input_y = st.sc(86);
        let input_h = st.sc(24);
        let short_x = m + inner_pad + st.sc(6);
        let short_w = st.sc(132);

        let save_w = st.sc(118);
        let save_x = cw - m - inner_pad - save_w;
        let save_h = st.sc(34);
        let save_y = st.sc(81);

        let exp_x = short_x + short_w + st.sc(18);
        let exp_w = (save_x - exp_x - st.sc(16)).max(st.sc(140));

        ops.push((st.edit_shortcut, short_x, row1_input_y, short_w, input_h));
        ops.push((st.edit_expansion, exp_x, row1_input_y, exp_w, input_h));
        ops.push((st.btn_add_save, save_x, save_y, save_w, save_h));

        let chip_y = st.sc(126);
        let chip_h = st.sc(24);
        let mut chip_x = m + inner_pad + st.sc(74);
        let chip_widths = [st.sc(68), st.sc(68), st.sc(92), st.sc(98), st.sc(102)];
        for (i, &ctrl) in st.chips.iter().enumerate() {
            let w = chip_widths[i];
            ops.push((ctrl, chip_x, chip_y, w, chip_h));
            chip_x += w + st.sc(6);
        }

        let bar_y = st.sc(198);
        let bar_h = st.sc(32);

        let reload_w = st.sc(74);
        let open_w = st.sc(108);
        let import_w = st.sc(92);
        let del_w = st.sc(84);
        let gap = st.sc(7);

        let reload_x = cw - m - reload_w;
        let open_x = reload_x - gap - open_w;
        let import_x = open_x - gap - import_w;
        let del_x = import_x - gap - del_w;

        let search_card_w = (del_x - m - st.sc(12)).max(st.sc(160));
        let clear_w = st.sc(24);
        ops.push((
            st.edit_search,
            m + st.sc(32),
            bar_y + st.sc(6),
            search_card_w - st.sc(62),
            st.sc(20),
        ));
        ops.push((
            st.btn_clear_search,
            m + search_card_w - clear_w - st.sc(5),
            bar_y + st.sc(4),
            clear_w,
            st.sc(24),
        ));

        ops.push((st.btn_delete, del_x, bar_y, del_w, bar_h));
        ops.push((st.btn_import, import_x, bar_y, import_w, bar_h));
        ops.push((st.btn_open_file, open_x, bar_y, open_w, bar_h));
        ops.push((st.btn_reload, reload_x, bar_y, reload_w, bar_h));

        let table_top = st.sc(242);
        let header_h = st.sc(34);
        let list_top = table_top + header_h;
        let list_h = (ch - m - list_top - st.sc(4)).max(st.sc(80));
        ops.push((
            st.listbox,
            m + st.sc(2),
            list_top,
            cw - m * 2 - st.sc(4),
            list_h,
        ));
        ops
    });

    for (ctrl, x, y, w, h) in moves {
        if !ctrl.is_null() {
            let _ = MoveWindow(ctrl, x, y, w, h, 1);
        }
    }
}

unsafe fn draw_round_box(hdc: HDC, rc: RECT, radius: i32, fill: COLORREF, border: COLORREF) {
    let brush = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_b = SelectObject(hdc, brush as _);
    let old_p = SelectObject(hdc, pen as _);
    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius, radius);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush as _);
    DeleteObject(pen as _);
}

unsafe fn draw_text_line(
    hdc: HDC,
    text: &str,
    mut rc: RECT,
    font: HFONT,
    color: COLORREF,
    flags: u32,
) {
    let old_f = SelectObject(hdc, font as _);
    SetBkMode(hdc, TRANSPARENT as i32);
    SetTextColor(hdc, color);
    let wide = to_wide(text);
    DrawTextW(
        hdc,
        wide.as_ptr(),
        (wide.len() - 1) as i32,
        &mut rc,
        DT_SINGLELINE | DT_NOPREFIX | flags,
    );
    SelectObject(hdc, old_f);
}

/// Vẽ nền cửa sổ Fluent 2 bằng Double-Buffering chống nhấp nháy hoàn toàn.
unsafe fn paint_window_background_and_cards(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let screen_dc = BeginPaint(hwnd, &mut ps);

    let mut rc: RECT = zeroed();
    GetClientRect(hwnd, &mut rc);
    let cw = (rc.right - rc.left).max(1);
    let ch = (rc.bottom - rc.top).max(1);

    let mem_dc = CreateCompatibleDC(screen_dc);
    let mem_bmp = CreateCompatibleBitmap(screen_dc, cw, ch);
    let old_bmp = SelectObject(mem_dc, mem_bmp as _);

    let bg_brush = CreateSolidBrush(COL_BG_APP);
    FillRect(mem_dc, &rc, bg_brush);
    DeleteObject(bg_brush as _);

    STUDIO_UI.with(|c| {
        let st = c.borrow();
        let m = st.sc(16);
        let rad = st.sc(10);

        // 1. Tiêu đề Header & Huy hiệu đếm số lượng từ tắt
        draw_text_line(
            mem_dc,
            "Bảng Gõ Tắt Thông Minh",
            RECT {
                left: m,
                top: st.sc(12),
                right: st.sc(280),
                bottom: st.sc(44),
            },
            st.font_title,
            COL_TEXT_PRIMARY,
            DT_LEFT | DT_VCENTER,
        );

        let count_label = if st.filtered_pairs.len() == st.total_count {
            format!("{} mục", st.total_count)
        } else {
            format!("{} / {} mục", st.filtered_pairs.len(), st.total_count)
        };
        let badge_rc = RECT {
            left: m + st.sc(235),
            top: st.sc(17),
            right: m + st.sc(322),
            bottom: st.sc(41),
        };
        draw_round_box(
            mem_dc,
            badge_rc,
            st.sc(12),
            COL_BRAND_SOFT_BG,
            COL_BRAND_PILL_BORDER,
        );
        draw_text_line(
            mem_dc,
            &count_label,
            badge_rc,
            st.font_small,
            COL_BRAND_ACTIVE,
            DT_CENTER | DT_VCENTER,
        );

        // 2. Thẻ Soạn thảo (Editor Card)
        let editor_card = RECT {
            left: m,
            top: st.sc(54),
            right: cw - m,
            bottom: st.sc(186),
        };
        draw_round_box(mem_dc, editor_card, rad, COL_CARD_WHITE, COL_BORDER);

        let inner_pad = st.sc(14);
        let short_box_left = m + inner_pad;
        let short_box_w = st.sc(144);
        let save_w = st.sc(118);
        let save_x = cw - m - inner_pad - save_w;
        let exp_box_left = short_box_left + short_box_w + st.sc(10);
        let exp_box_right = (save_x - st.sc(12)).max(exp_box_left + st.sc(120));

        draw_text_line(
            mem_dc,
            "TỪ VIẾT TẮT",
            RECT {
                left: short_box_left + st.sc(2),
                top: st.sc(62),
                right: short_box_left + short_box_w,
                bottom: st.sc(80),
            },
            st.font_small,
            COL_TEXT_SECONDARY,
            DT_LEFT | DT_VCENTER,
        );
        draw_text_line(
            mem_dc,
            "NỘI DUNG THAY THẾ (TỰ KHỚP CHỮ HOA / THƯỜNG)",
            RECT {
                left: exp_box_left + st.sc(2),
                top: st.sc(62),
                right: exp_box_right,
                bottom: st.sc(80),
            },
            st.font_small,
            COL_TEXT_SECONDARY,
            DT_LEFT | DT_VCENTER,
        );

        // Khung viền phẳng hiện đại bao quanh 2 ô EDIT
        draw_round_box(
            mem_dc,
            RECT {
                left: short_box_left,
                top: st.sc(81),
                right: short_box_left + short_box_w,
                bottom: st.sc(115),
            },
            st.sc(7),
            COL_CARD_WHITE,
            COL_INPUT_BORDER,
        );
        draw_round_box(
            mem_dc,
            RECT {
                left: exp_box_left,
                top: st.sc(81),
                right: exp_box_right,
                bottom: st.sc(115),
            },
            st.sc(7),
            COL_CARD_WHITE,
            COL_INPUT_BORDER,
        );

        // Nhãn "Chèn biến:"
        draw_text_line(
            mem_dc,
            "Chèn biến:",
            RECT {
                left: short_box_left + st.sc(2),
                top: st.sc(126),
                right: short_box_left + st.sc(72),
                bottom: st.sc(150),
            },
            st.font_small,
            COL_TEXT_SECONDARY,
            DT_LEFT | DT_VCENTER,
        );

        // Thanh trạng thái & gợi ý thông minh dưới chân Editor Card
        draw_text_line(
            mem_dc,
            &st.status.text,
            RECT {
                left: short_box_left + st.sc(2),
                top: st.sc(156),
                right: cw - m - inner_pad,
                bottom: st.sc(180),
            },
            st.font_small,
            st.status.color,
            DT_LEFT | DT_VCENTER | DT_END_ELLIPSIS,
        );

        // 3. Khung viền ô Tìm kiếm nhanh
        let del_x = cw
            - m
            - st.sc(74)
            - st.sc(7)
            - st.sc(108)
            - st.sc(7)
            - st.sc(92)
            - st.sc(7)
            - st.sc(84);
        let search_w = (del_x - m - st.sc(12)).max(st.sc(160));
        let search_rc = RECT {
            left: m,
            top: st.sc(198),
            right: m + search_w,
            bottom: st.sc(230),
        };
        draw_round_box(mem_dc, search_rc, st.sc(8), COL_CARD_WHITE, COL_INPUT_BORDER);
        draw_text_line(
            mem_dc,
            "🔍",
            RECT {
                left: m + st.sc(9),
                top: st.sc(198),
                right: m + st.sc(30),
                bottom: st.sc(230),
            },
            st.font_regular,
            COL_TEXT_MUTED,
            DT_LEFT | DT_VCENTER,
        );

        // 4. Thẻ Bảng Danh sách (Table Card + Header cột)
        let table_card = RECT {
            left: m,
            top: st.sc(242),
            right: cw - m,
            bottom: ch - m,
        };
        draw_round_box(mem_dc, table_card, rad, COL_CARD_WHITE, COL_BORDER);

        let hdr_bottom = st.sc(242) + st.sc(34);
        let hdr_brush = CreateSolidBrush(COL_CARD_HEADER);
        let hdr_rc = RECT {
            left: m + st.sc(2),
            top: st.sc(244),
            right: cw - m - st.sc(2),
            bottom: hdr_bottom,
        };
        FillRect(mem_dc, &hdr_rc, hdr_brush);
        DeleteObject(hdr_brush as _);

        let sep_pen = CreatePen(PS_SOLID, 1, COL_BORDER);
        let old_p = SelectObject(mem_dc, sep_pen as _);
        MoveToEx(mem_dc, m + 1, hdr_bottom, null_mut());
        LineTo(mem_dc, cw - m - 1, hdr_bottom);
        SelectObject(mem_dc, old_p);
        DeleteObject(sep_pen as _);

        let col1_w = st.sc(145);
        let col3_w = st.sc(96);
        draw_text_line(
            mem_dc,
            "TỪ VIẾT TẮT",
            RECT {
                left: m + st.sc(18),
                top: st.sc(244),
                right: m + col1_w,
                bottom: hdr_bottom,
            },
            st.font_small,
            COL_TEXT_SECONDARY,
            DT_LEFT | DT_VCENTER,
        );
        draw_text_line(
            mem_dc,
            "NỘI DUNG MỞ RỘNG",
            RECT {
                left: m + col1_w + st.sc(8),
                top: st.sc(244),
                right: cw - m - col3_w,
                bottom: hdr_bottom,
            },
            st.font_small,
            COL_TEXT_SECONDARY,
            DT_LEFT | DT_VCENTER,
        );
        draw_text_line(
            mem_dc,
            "LOẠI MẪU",
            RECT {
                left: cw - m - col3_w,
                top: st.sc(244),
                right: cw - m - st.sc(18),
                bottom: hdr_bottom,
            },
            st.font_small,
            COL_TEXT_SECONDARY,
            DT_CENTER | DT_VCENTER,
        );
    });

    BitBlt(screen_dc, 0, 0, cw, ch, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp as _);
    DeleteDC(mem_dc);
    EndPaint(hwnd, &ps);
}

/// Vẽ từng nút bấm Owner-Drawn theo phong cách Fluent Pill / Rounded Button.
unsafe fn draw_fluent_button(dis: &DRAWITEMSTRUCT) {
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let w = (rc.right - rc.left).max(1);
    let h = (rc.bottom - rc.top).max(1);

    let mem_dc = CreateCompatibleDC(hdc);
    let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
    let old_bmp = SelectObject(mem_dc, mem_bmp as _);
    let local_rc = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };

    let ctl_id = dis.CtlID as usize;
    let pressed = (dis.itemState & (ODS_SELECTED as u32)) != 0;
    let label = read_control_text(dis.hwndItem);
    let edit_search_hwnd = STUDIO_UI.with(|c| c.borrow().edit_search);
    let has_search_query = if ctl_id == ID_BTN_CLEAR_SEARCH {
        !read_control_text(edit_search_hwnd).is_empty()
    } else {
        false
    };

    STUDIO_UI.with(|c| {
        let st = c.borrow();
        let is_inside_card = matches!(
            ctl_id,
            ID_BTN_ADD_SAVE
                | ID_CHIP_DATE
                | ID_CHIP_TIME
                | ID_CHIP_CLIPBOARD
                | ID_CHIP_CURSOR
                | ID_CHIP_NEWLINE
                | ID_BTN_CLEAR_SEARCH
        );
        let parent_bg = if is_inside_card {
            COL_CARD_WHITE
        } else {
            COL_BG_APP
        };
        let bg_clear = CreateSolidBrush(parent_bg);
        FillRect(mem_dc, &local_rc, bg_clear);
        DeleteObject(bg_clear as _);

        match ctl_id {
            ID_BTN_ADD_SAVE => {
                let fill = if pressed {
                    COL_BRAND_ACTIVE
                } else if st.is_updating_existing {
                    COL_INFO_BLUE
                } else {
                    COL_BRAND_PRIMARY
                };
                draw_round_box(mem_dc, local_rc, st.sc(8), fill, fill);
                draw_text_line(
                    mem_dc,
                    &label,
                    local_rc,
                    st.font_semibold,
                    COL_CARD_WHITE,
                    DT_CENTER | DT_VCENTER,
                );
            }
            ID_BTN_TOGGLE_MACRO | ID_BTN_TOGGLE_EN_MACRO => {
                let is_on = st.config.as_ref().is_some_and(|cfg| {
                    if ctl_id == ID_BTN_TOGGLE_MACRO {
                        cfg.is_macro_enabled()
                    } else {
                        cfg.is_macro_in_english_mode()
                    }
                });
                let pill_fill = if is_on {
                    if ctl_id == ID_BTN_TOGGLE_MACRO {
                        COL_TOGGLE_ON_GREEN
                    } else {
                        COL_TOGGLE_ON_BLUE
                    }
                } else {
                    COL_TOGGLE_OFF
                };
                draw_round_box(mem_dc, local_rc, h, pill_fill, pill_fill);

                // Vẽ nút tròn gạt trái/phải bên trong Pill Switch
                let knob_d = h - st.sc(8);
                let knob_x = if is_on {
                    w - knob_d - st.sc(4)
                } else {
                    st.sc(4)
                };
                let knob_rc = RECT {
                    left: knob_x,
                    top: st.sc(4),
                    right: knob_x + knob_d,
                    bottom: st.sc(4) + knob_d,
                };
                draw_round_box(mem_dc, knob_rc, knob_d, COL_CARD_WHITE, COL_CARD_WHITE);

                let txt_rc = if is_on {
                    RECT {
                        left: st.sc(10),
                        top: 0,
                        right: knob_x - st.sc(2),
                        bottom: h,
                    }
                } else {
                    RECT {
                        left: knob_x + knob_d + st.sc(4),
                        top: 0,
                        right: w - st.sc(6),
                        bottom: h,
                    }
                };
                let fg = if is_on {
                    COL_CARD_WHITE
                } else {
                    COL_TEXT_PRIMARY
                };
                draw_text_line(
                    mem_dc,
                    &label,
                    txt_rc,
                    st.font_small,
                    fg,
                    DT_CENTER | DT_VCENTER,
                );
            }
            ID_CHIP_DATE
            | ID_CHIP_TIME
            | ID_CHIP_CLIPBOARD
            | ID_CHIP_CURSOR
            | ID_CHIP_NEWLINE => {
                let fill = if pressed {
                    COL_SMART_BADGE_BG
                } else {
                    COL_CHIP_BG
                };
                draw_round_box(mem_dc, local_rc, h, fill, COL_BORDER);
                draw_text_line(
                    mem_dc,
                    &label,
                    local_rc,
                    st.font_small,
                    COL_SMART_BADGE_FG,
                    DT_CENTER | DT_VCENTER,
                );
            }
            ID_BTN_CLEAR_SEARCH => {
                if has_search_query {
                    draw_round_box(mem_dc, local_rc, h, COL_CHIP_BG, COL_CHIP_BG);
                    draw_text_line(
                        mem_dc,
                        "✕",
                        local_rc,
                        st.font_small,
                        COL_TEXT_SECONDARY,
                        DT_CENTER | DT_VCENTER,
                    );
                }
            }
            ID_BTN_DELETE => {
                let fill = if pressed {
                    COL_BRAND_SOFT_BG
                } else {
                    COL_CARD_WHITE
                };
                draw_round_box(mem_dc, local_rc, st.sc(7), fill, COL_DANGER_BORDER);
                draw_text_line(
                    mem_dc,
                    &label,
                    local_rc,
                    st.font_regular,
                    COL_DANGER_FG,
                    DT_CENTER | DT_VCENTER,
                );
            }
            _ => {
                let fill = if pressed {
                    COL_CHIP_BG
                } else {
                    COL_CARD_WHITE
                };
                draw_round_box(mem_dc, local_rc, st.sc(7), fill, COL_INPUT_BORDER);
                draw_text_line(
                    mem_dc,
                    &label,
                    local_rc,
                    st.font_regular,
                    COL_TEXT_PRIMARY,
                    DT_CENTER | DT_VCENTER,
                );
            }
        }
    });

    BitBlt(hdc, rc.left, rc.top, w, h, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp as _);
    DeleteDC(mem_dc);
}

/// Vẽ từng dòng trong Bảng gõ tắt dạng Thẻ 3 cột (Keycap Shortcut | Nội dung | Nhãn thông minh).
unsafe fn draw_macro_list_row(dis: &DRAWITEMSTRUCT) {
    if dis.itemID == u32::MAX {
        return;
    }
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let w = (rc.right - rc.left).max(1);
    let h = (rc.bottom - rc.top).max(1);

    let mem_dc = CreateCompatibleDC(hdc);
    let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
    let old_bmp = SelectObject(mem_dc, mem_bmp as _);
    let local_rc = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };

    let idx = dis.itemID as usize;
    let selected = (dis.itemState & (ODS_SELECTED as u32)) != 0;

    STUDIO_UI.with(|c| {
        let st = c.borrow();
        let row_bg = if selected {
            COL_BRAND_SOFT_BG
        } else if idx % 2 == 1 {
            COL_ROW_ALT
        } else {
            COL_CARD_WHITE
        };
        let bg_brush = CreateSolidBrush(row_bg);
        FillRect(mem_dc, &local_rc, bg_brush);
        DeleteObject(bg_brush as _);

        // Thanh chỉ thị dọc màu đỏ thương hiệu bên trái khi dòng được chọn
        if selected {
            let acc_brush = CreateSolidBrush(COL_BRAND_PRIMARY);
            let acc_rc = RECT {
                left: 0,
                top: st.sc(5),
                right: st.sc(4),
                bottom: h - st.sc(5),
            };
            FillRect(mem_dc, &acc_rc, acc_brush);
            DeleteObject(acc_brush as _);
        }

        let Some((ref key, ref val)) = st.filtered_pairs.get(idx) else {
            return;
        };

        let col1_w = st.sc(145);
        let col3_w = st.sc(92);

        // Cột 1: Keycap Badge bao quanh từ viết tắt
        let key_chars = key.chars().count().min(14) as i32;
        let pill_w = (st.sc(24) + key_chars * st.sc(8)).clamp(st.sc(44), col1_w - st.sc(20));
        let pill_rc = RECT {
            left: st.sc(14),
            top: st.sc(6),
            right: st.sc(14) + pill_w,
            bottom: h - st.sc(6),
        };
        let (pill_bg, pill_border, pill_fg) = if selected {
            (COL_CARD_WHITE, COL_BRAND_PILL_BORDER, COL_BRAND_ACTIVE)
        } else {
            (COL_KEYCAP_BG, COL_KEYCAP_BORDER, COL_TEXT_PRIMARY)
        };
        draw_round_box(mem_dc, pill_rc, st.sc(6), pill_bg, pill_border);
        draw_text_line(
            mem_dc,
            key,
            RECT {
                left: pill_rc.left + st.sc(6),
                top: pill_rc.top,
                right: pill_rc.right - st.sc(6),
                bottom: pill_rc.bottom,
            },
            st.font_semibold,
            pill_fg,
            DT_CENTER | DT_VCENTER | DT_END_ELLIPSIS,
        );

        // Cột 2: Nội dung mở rộng (hiển thị ký hiệu `\n` thành ` ↵ ` trực quan)
        let pretty_val = val.replace("\\n", " ↵ ");
        draw_text_line(
            mem_dc,
            &pretty_val,
            RECT {
                left: col1_w + st.sc(6),
                top: 0,
                right: w - col3_w - st.sc(8),
                bottom: h,
            },
            st.font_regular,
            COL_TEXT_PRIMARY,
            DT_LEFT | DT_VCENTER | DT_END_ELLIPSIS,
        );

        // Cột 3: Nhãn phân loại "⚡ Động" hoặc "Văn bản"
        let is_smart = MacroTable::has_smart_tokens(val) || val.contains("\\n");
        let tag_rc = RECT {
            left: w - col3_w + st.sc(8),
            top: st.sc(8),
            right: w - st.sc(12),
            bottom: h - st.sc(8),
        };
        if is_smart {
            draw_round_box(
                mem_dc,
                tag_rc,
                st.sc(10),
                COL_SMART_BADGE_BG,
                COL_SMART_BADGE_BG,
            );
            draw_text_line(
                mem_dc,
                "⚡ Động",
                tag_rc,
                st.font_small,
                COL_SMART_BADGE_FG,
                DT_CENTER | DT_VCENTER,
            );
        } else {
            draw_text_line(
                mem_dc,
                "Văn bản",
                tag_rc,
                st.font_small,
                COL_TEXT_MUTED,
                DT_CENTER | DT_VCENTER,
            );
        }

        let _ = GetStockObject(NULL_BRUSH as i32);
    });

    BitBlt(hdc, rc.left, rc.top, w, h, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp as _);
    DeleteDC(mem_dc);
}

unsafe fn read_control_text(ctrl: HWND) -> String {
    if ctrl.is_null() {
        return String::new();
    }
    let len = GetWindowTextLengthW(ctrl);
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len as usize) + 1];
    let copied = GetWindowTextW(ctrl, buf.as_mut_ptr(), buf.len() as i32);
    if copied <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..copied as usize])
}

unsafe fn set_control_text(ctrl: HWND, text: &str) {
    if !ctrl.is_null() {
        let wide = to_wide(text);
        let _ = SetWindowTextW(ctrl, wide.as_ptr());
    }
}

unsafe fn insert_token_into_expansion(token: &str) {
    let edit_e = STUDIO_UI.with(|c| c.borrow().edit_expansion);
    if !edit_e.is_null() {
        let wide = to_wide(token);
        let _ = SetFocus(edit_e);
        SendMessageW(edit_e, EM_REPLACESEL, 1, wide.as_ptr() as LPARAM);
    }
}

unsafe fn refresh_filtered_list(select_key: Option<&str>) {
    let (listbox, edit_search, btn_clear, hwnd, cfg_opt) = STUDIO_UI.with(|c| {
        let st = c.borrow();
        (
            st.listbox,
            st.edit_search,
            st.btn_clear_search,
            st.hwnd,
            st.config.clone(),
        )
    });
    if listbox.is_null() {
        return;
    }
    let Some(cfg) = cfg_opt else {
        return;
    };

    let query = read_control_text(edit_search);
    let table = cfg.macro_table();
    let total_count = table.len();
    let filtered = table.filter_entries(&query);

    let mut target_sel: Option<usize> = None;
    let keys_to_add: Vec<String> = filtered
        .iter()
        .enumerate()
        .map(|(i, (k, _))| {
            if select_key.is_some_and(|sk| sk == k) {
                target_sel = Some(i);
            }
            k.clone()
        })
        .collect();

    STUDIO_UI.with(|c| {
        let mut st = c.borrow_mut();
        st.total_count = total_count;
        st.filtered_pairs = filtered;
    });

    // Toàn bộ lệnh gửi thông điệp Win32 (có thể kích hoạt WM_MEASUREITEM / WM_DRAWITEM đồng bộ)
    // đều chạy BÊN NGOÀI phạm vi mượn `RefCell`.
    SendMessageW(listbox, LB_RESETCONTENT, 0, 0);
    for k in &keys_to_add {
        let item_w = to_wide(k);
        SendMessageW(listbox, LB_ADDSTRING, 0, item_w.as_ptr() as LPARAM);
    }
    if let Some(sel_idx) = target_sel {
        SendMessageW(listbox, LB_SETCURSEL, sel_idx, 0);
    }
    if !btn_clear.is_null() {
        InvalidateRect(btn_clear, null(), 0);
    }
    if !hwnd.is_null() {
        InvalidateRect(hwnd, null(), 0);
    }
}

unsafe fn update_live_shortcut_hint() {
    let (edit_shortcut, cfg_opt) = STUDIO_UI.with(|c| {
        let st = c.borrow();
        (st.edit_shortcut, st.config.clone())
    });
    let Some(cfg) = cfg_opt else {
        return;
    };
    let typed = read_control_text(edit_shortcut);
    let table = cfg.macro_table();
    let hint = table.analyze_shortcut(&typed);

    let (hwnd, btn_save, label) = STUDIO_UI.with(|c| {
        let mut st = c.borrow_mut();
        match hint {
            ShortcutHint::Empty => {
                st.is_updating_existing = false;
                st.status = StatusBanner::default();
            }
            ShortcutHint::InvalidWhitespace => {
                st.is_updating_existing = false;
                st.status = StatusBanner {
                    text: "⚠ Từ viết tắt không được chứa khoảng trắng (dấu cách).".to_string(),
                    color: COL_DANGER_FG,
                };
            }
            ShortcutHint::UpdateExisting(old_val) => {
                st.is_updating_existing = true;
                st.status = StatusBanner {
                    text: format!(
                        "ℹ Đang chọn từ tắt có sẵn '{}' → '{}' (Nhấn Enter hoặc Cập nhật để lưu thay đổi)",
                        MacroTable::normalize_key(&typed),
                        old_val
                    ),
                    color: COL_INFO_BLUE,
                };
            }
            ShortcutHint::VietnameseSyllableCaution => {
                st.is_updating_existing = false;
                st.status = StatusBanner {
                    text: format!(
                        "⚠ Gợi ý: '{}' là âm tiết tiếng Việt có nghĩa; nên thêm tiền tố/số (vd ';{}' hoặc '{}1') để tránh bung nhầm.",
                        typed.trim(),
                        typed.trim(),
                        typed.trim()
                    ),
                    color: COL_WARN_AMBER,
                };
            }
            ShortcutHint::ReadyNew => {
                st.is_updating_existing = false;
                st.status = StatusBanner {
                    text: format!(
                        "✓ Từ tắt mới '{}' hợp lệ — nhập nội dung thay thế rồi nhấn Enter để thêm.",
                        MacroTable::normalize_key(&typed)
                    ),
                    color: COL_SUCCESS_GREEN,
                };
            }
        }
        let label = if st.is_updating_existing {
            "✓ Cập nhật"
        } else {
            "+ Thêm mới"
        };
        (st.hwnd, st.btn_add_save, label)
    });

    set_control_text(btn_save, label);
    if !btn_save.is_null() {
        InvalidateRect(btn_save, null(), 0);
    }
    if !hwnd.is_null() {
        InvalidateRect(hwnd, null(), 0);
    }
}

unsafe fn prompt_import_macro_file(hwnd: HWND) -> Option<PathBuf> {
    let mut file_buf = [0u16; 520];
    let filter: Vec<u16> = "Tệp bảng gõ tắt (*.txt)\0*.txt\0Mọi tệp (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title = to_wide("Nhập bảng gõ tắt (hỗ trợ cả định dạng Viki và UniKey)");

    let mut ofn: OPENFILENAMEW = zeroed();
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = hwnd;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    if GetOpenFileNameW(&mut ofn) != 0 {
        let end = file_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(file_buf.len());
        Some(PathBuf::from(String::from_utf16_lossy(&file_buf[..end])))
    } else {
        None
    }
}

unsafe fn handle_command(hwnd: HWND, control_id: usize, notify_code: u16) {
    if control_id == ID_EDIT_SHORTCUT && notify_code == EN_CHANGE as u16 {
        update_live_shortcut_hint();
        return;
    }
    if control_id == ID_EDIT_SEARCH && notify_code == EN_CHANGE as u16 {
        refresh_filtered_list(None);
        return;
    }

    if control_id == ID_LISTBOX {
        if notify_code == LBN_SELCHANGE as u16 || notify_code == LBN_DBLCLK as u16 {
            let (listbox, edit_s, edit_e) = STUDIO_UI.with(|c| {
                let st = c.borrow();
                (st.listbox, st.edit_shortcut, st.edit_expansion)
            });
            let sel = SendMessageW(listbox, LB_GETCURSEL, 0, 0);
            let pair = if sel >= 0 {
                STUDIO_UI.with(|c| c.borrow().filtered_pairs.get(sel as usize).cloned())
            } else {
                None
            };
            if let Some((k, v)) = pair {
                set_control_text(edit_s, &k);
                set_control_text(edit_e, &v);
            }
            update_live_shortcut_hint();
            if notify_code == LBN_DBLCLK as u16 && !edit_e.is_null() {
                let _ = SetFocus(edit_e);
                SendMessageW(edit_e, EM_SETSEL, 0, -1);
            }
        }
        return;
    }

    if notify_code != BN_CLICKED_CODE {
        return;
    }

    match control_id {
        ID_CHIP_DATE => insert_token_into_expansion("{date}"),
        ID_CHIP_TIME => insert_token_into_expansion("{time}"),
        ID_CHIP_CLIPBOARD => insert_token_into_expansion("{clipboard}"),
        ID_CHIP_CURSOR => insert_token_into_expansion("{|}"),
        ID_CHIP_NEWLINE => insert_token_into_expansion("\\n"),

        ID_BTN_CLEAR_SEARCH => {
            let edit_q = STUDIO_UI.with(|c| c.borrow().edit_search);
            set_control_text(edit_q, "");
            let _ = SetFocus(edit_q);
        }

        ID_BTN_TOGGLE_MACRO => {
            let (btn, notify) = STUDIO_UI.with(|c| {
                let st = c.borrow();
                if let Some(cfg) = &st.config {
                    cfg.toggle_macro_enabled();
                }
                (st.btn_toggle_macro, st.notify_tray.clone())
            });
            if !btn.is_null() {
                InvalidateRect(btn, null(), 0);
            }
            if let Some(cb) = notify {
                cb();
            }
        }

        ID_BTN_TOGGLE_EN_MACRO => {
            let (btn, notify) = STUDIO_UI.with(|c| {
                let st = c.borrow();
                if let Some(cfg) = &st.config {
                    cfg.toggle_macro_in_english_mode();
                }
                (st.btn_toggle_en, st.notify_tray.clone())
            });
            if !btn.is_null() {
                InvalidateRect(btn, null(), 0);
            }
            if let Some(cb) = notify {
                cb();
            }
        }

        ID_BTN_ADD_SAVE => {
            let (cfg_opt, edit_s, edit_e, btn_save) = STUDIO_UI.with(|c| {
                let st = c.borrow();
                (
                    st.config.clone(),
                    st.edit_shortcut,
                    st.edit_expansion,
                    st.btn_add_save,
                )
            });
            let shortcut = read_control_text(edit_s);
            let expansion = read_control_text(edit_e);

            let Some(cfg) = cfg_opt else { return };
            let mut updated = (*cfg.macro_table()).clone();
            if !updated.insert(&shortcut, &expansion) {
                let msg = to_wide(
                    "Vui lòng nhập 'Từ viết tắt' (không có dấu cách) và 'Nội dung thay thế'.",
                );
                let title = to_wide("Thông tin chưa hợp lệ");
                MessageBoxW(hwnd, msg.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING);
                return;
            }

            let saved_key = MacroTable::normalize_key(&shortcut);
            if let Err(err) = cfg.update_and_save_macros(updated) {
                let msg = to_wide(&err);
                let title = to_wide("Lỗi lưu file gõ tắt");
                MessageBoxW(hwnd, msg.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING);
                return;
            }

            set_control_text(edit_s, "");
            set_control_text(edit_e, "");
            STUDIO_UI.with(|c| {
                let mut st = c.borrow_mut();
                st.is_updating_existing = false;
                st.status = StatusBanner {
                    text: format!(
                        "✓ Đã lưu từ viết tắt '{saved_key}' thành công! Tiếp tục nhập từ mới và nhấn Enter."
                    ),
                    color: COL_SUCCESS_GREEN,
                };
            });
            set_control_text(btn_save, "+ Thêm mới");
            refresh_filtered_list(Some(&saved_key));
            let _ = SetFocus(edit_s);
        }

        ID_BTN_DELETE => {
            let (listbox, cfg_opt, edit_s, edit_e) = STUDIO_UI.with(|c| {
                let st = c.borrow();
                (
                    st.listbox,
                    st.config.clone(),
                    st.edit_shortcut,
                    st.edit_expansion,
                )
            });
            let Some(cfg) = cfg_opt else { return };
            let sel = SendMessageW(listbox, LB_GETCURSEL, 0, 0);
            let selected_key = if sel >= 0 {
                STUDIO_UI.with(|c| {
                    c.borrow()
                        .filtered_pairs
                        .get(sel as usize)
                        .map(|(k, _)| k.clone())
                })
            } else {
                None
            };
            let target_key = selected_key.or_else(|| {
                let typed = read_control_text(edit_s);
                if !typed.trim().is_empty() {
                    Some(typed)
                } else {
                    None
                }
            });

            if let Some(key) = target_key {
                let norm = MacroTable::normalize_key(&key);
                let mut updated = (*cfg.macro_table()).clone();
                if updated.remove(&norm) {
                    let _ = cfg.update_and_save_macros(updated);
                    set_control_text(edit_s, "");
                    set_control_text(edit_e, "");
                    STUDIO_UI.with(|c| {
                        c.borrow_mut().status = StatusBanner {
                            text: format!("✓ Đã xóa mục viết tắt '{norm}'."),
                            color: COL_TEXT_SECONDARY,
                        };
                    });
                    refresh_filtered_list(None);
                }
            }
        }

        ID_BTN_IMPORT => {
            if let Some(import_path) = prompt_import_macro_file(hwnd) {
                match fs::read_to_string(&import_path) {
                    Ok(content) => {
                        let cfg_opt = STUDIO_UI.with(|c| c.borrow().config.clone());
                        if let Some(cfg) = cfg_opt {
                            let mut updated = (*cfg.macro_table()).clone();
                            let count = updated.import_from_text(&content);
                            let _ = cfg.update_and_save_macros(updated);
                            STUDIO_UI.with(|c| {
                                c.borrow_mut().status = StatusBanner {
                                    text: format!(
                                        "✓ Đã nhập gộp thành công {count} mục viết tắt từ tệp ngoài!"
                                    ),
                                    color: COL_SUCCESS_GREEN,
                                };
                            });
                            refresh_filtered_list(None);
                        }
                    }
                    Err(e) => {
                        let msg = to_wide(&format!("Không thể đọc tệp UTF-8: {e}"));
                        let title = to_wide("Lỗi đọc tệp");
                        MessageBoxW(hwnd, msg.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING);
                    }
                }
            }
        }

        ID_BTN_OPEN_FILE => {
            let path_opt = STUDIO_UI.with(|c| {
                c.borrow()
                    .config
                    .as_ref()
                    .map(|cfg| cfg.macro_file_path().clone())
            });
            if let Some(path) = path_opt {
                if !path.exists() {
                    if let Some(cfg) = STUDIO_UI.with(|c| c.borrow().config.clone()) {
                        let _ = cfg.macro_table().save_to_file(&path);
                    }
                }
                let _ = std::process::Command::new("notepad.exe").arg(&path).spawn();
            }
        }

        ID_BTN_RELOAD => {
            let cfg_opt = STUDIO_UI.with(|c| c.borrow().config.clone());
            if let Some(cfg) = cfg_opt {
                cfg.reload_macros_from_disk();
                STUDIO_UI.with(|c| {
                    c.borrow_mut().status = StatusBanner {
                        text: "✓ Đã nạp lại danh sách gõ tắt mới nhất từ macros.txt.".to_string(),
                        color: COL_SUCCESS_GREEN,
                    };
                });
                refresh_filtered_list(None);
                let msg = to_wide("Đã đồng bộ lại danh sách gõ tắt từ tệp macros.txt thành công.");
                let title = to_wide("Viki IME");
                MessageBoxW(
                    hwnd,
                    msg.as_ptr(),
                    title.as_ptr(),
                    MB_OK | MB_ICONINFORMATION,
                );
            }
        }

        _ => {}
    }
}

unsafe fn cleanup_gdi_resources() {
    STUDIO_UI.with(|c| {
        let mut st = c.borrow_mut();
        for font in [
            st.font_title,
            st.font_semibold,
            st.font_regular,
            st.font_small,
        ] {
            if !font.is_null() {
                DeleteObject(font as _);
            }
        }
        if !st.white_brush.is_null() {
            DeleteObject(st.white_brush as _);
        }
        *st = MacroStudioState {
            config: st.config.take(),
            notify_tray: st.notify_tray.take(),
            ..MacroStudioState::default()
        };
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_macro_window_opens_populates_and_closes_cleanly() {
        let cfg = Arc::new(SharedConfig::default());
        show_macro_manager_window(cfg, None);

        let (hwnd, listbox, count) = STUDIO_UI.with(|c| {
            let st = c.borrow();
            (st.hwnd, st.listbox, st.filtered_pairs.len())
        });
        assert!(!hwnd.is_null(), "Cửa sổ Bảng Gõ Tắt phải được tạo thành công");
        assert!(!listbox.is_null(), "Danh sách gõ tắt phải được tạo thành công");
        assert!(count > 0, "Danh sách gõ tắt mặc định phải có dữ liệu");

        unsafe {
            assert_ne!(IsWindow(hwnd), 0);
            // Giả lập chọn dòng đầu tiên (kiểm tra không gây RefCell re-entrancy khi SetWindowTextW kích hoạt EN_CHANGE)
            SendMessageW(listbox, LB_SETCURSEL, 0, 0);
            SendMessageW(
                hwnd,
                WM_COMMAND,
                ID_LISTBOX | ((LBN_SELCHANGE as usize) << 16),
                listbox as LPARAM,
            );
            let _ = DestroyWindow(hwnd);
        }
    }
}
