use std::io::Cursor;
use std::sync::Arc;

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::engine::{InputMethod, SharedConfig, ToneStyle};

const ICON_V_BYTES: &[u8] = include_bytes!("../assets/icon_v.png");
const ICON_E_BYTES: &[u8] = include_bytes!("../assets/icon_e.png");

/// Hành động phản hồi từ tầng System Tray về vòng lặp chính.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayCommand {
    None,
    OpenMacroManager,
    AutostartError(String),
    Exit,
}

/// Bộ điều khiển biểu tượng khay hệ thống (System Tray) và Context Menu.
pub struct SystemTrayController {
    tray_icon: TrayIcon,
    icon_v: Icon,
    icon_e: Icon,
    item_telex: CheckMenuItem,
    item_vni: CheckMenuItem,
    item_modern_tone: CheckMenuItem,
    item_macro_enabled: CheckMenuItem,
    item_macro_in_en: CheckMenuItem,
    item_autostart: CheckMenuItem,
    open_macro_id: MenuId,
    exit_id: MenuId,
}

impl SystemTrayController {
    pub fn new(config: &Arc<SharedConfig>) -> Result<Self, String> {
        let icon_v = decode_png_icon(ICON_V_BYTES)?;
        let icon_e = decode_png_icon(ICON_E_BYTES)?;

        let is_telex = config.input_method() == InputMethod::Telex;
        let is_modern = config.tone_style() == ToneStyle::New;
        let autostart_on = is_windows_autostart_enabled();

        let item_telex = CheckMenuItem::new("Kiểu gõ Telex", true, is_telex, None);
        let item_vni = CheckMenuItem::new("Kiểu gõ VNI", true, !is_telex, None);
        let item_modern_tone =
            CheckMenuItem::new("Đặt dấu kiểu mới (òa, úy)", true, is_modern, None);

        let item_macro_enabled =
            CheckMenuItem::new("Bật gõ tắt (Macro)", true, config.is_macro_enabled(), None);
        let item_macro_in_en = CheckMenuItem::new(
            "Gõ tắt cả khi tắt tiếng Việt (E)",
            true,
            config.is_macro_in_english_mode(),
            None,
        );
        let item_open_macro = MenuItem::new("Bảng gõ tắt... (Ctrl+Alt+M)", true, None);
        let open_macro_id = item_open_macro.id().clone();

        let item_autostart =
            CheckMenuItem::new("Khởi động cùng Windows", true, autostart_on, None);

        let item_exit = MenuItem::new("Thoát", true, None);
        let exit_id = item_exit.id().clone();

        let menu = Menu::new();
        menu.append(&item_telex)
            .map_err(|e| format!("Lỗi thêm menu Telex: {e}"))?;
        menu.append(&item_vni)
            .map_err(|e| format!("Lỗi thêm menu VNI: {e}"))?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|e| format!("Lỗi thêm separator: {e}"))?;
        menu.append(&item_modern_tone)
            .map_err(|e| format!("Lỗi thêm menu quy tắc dấu: {e}"))?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|e| format!("Lỗi thêm separator: {e}"))?;
        menu.append(&item_macro_enabled)
            .map_err(|e| format!("Lỗi thêm menu bật gõ tắt: {e}"))?;
        menu.append(&item_macro_in_en)
            .map_err(|e| format!("Lỗi thêm menu gõ tắt chế độ E: {e}"))?;
        menu.append(&item_open_macro)
            .map_err(|e| format!("Lỗi thêm menu Bảng gõ tắt: {e}"))?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|e| format!("Lỗi thêm separator: {e}"))?;
        menu.append(&item_autostart)
            .map_err(|e| format!("Lỗi thêm menu Khởi động cùng Windows: {e}"))?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|e| format!("Lỗi thêm separator: {e}"))?;
        menu.append(&item_exit)
            .map_err(|e| format!("Lỗi thêm menu Thoát: {e}"))?;

        let initial_icon = if config.is_enabled() {
            icon_v.clone()
        } else {
            icon_e.clone()
        };

        let tray_icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip(build_tooltip(config))
            .with_icon(initial_icon)
            .build()
            .map_err(|e| format!("Không thể khởi tạo biểu tượng System Tray: {e}"))?;

        Ok(Self {
            tray_icon,
            icon_v,
            icon_e,
            item_telex,
            item_vni,
            item_modern_tone,
            item_macro_enabled,
            item_macro_in_en,
            item_autostart,
            open_macro_id,
            exit_id,
        })
    }

    pub fn handle_tray_event(&self, event: TrayIconEvent, config: &Arc<SharedConfig>) {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            config.toggle_enabled();
            self.sync_visual_state(config);
        }
    }

    pub fn handle_menu_event(&self, event: MenuEvent, config: &Arc<SharedConfig>) -> TrayCommand {
        if event.id == self.exit_id {
            return TrayCommand::Exit;
        }
        if event.id == self.open_macro_id {
            return TrayCommand::OpenMacroManager;
        }

        if event.id == *self.item_telex.id() {
            config.set_input_method(InputMethod::Telex);
            self.sync_visual_state(config);
        } else if event.id == *self.item_vni.id() {
            config.set_input_method(InputMethod::Vni);
            self.sync_visual_state(config);
        } else if event.id == *self.item_modern_tone.id() {
            let next_style = if config.tone_style() == ToneStyle::New {
                ToneStyle::Old
            } else {
                ToneStyle::New
            };
            config.set_tone_style(next_style);
            self.sync_visual_state(config);
        } else if event.id == *self.item_macro_enabled.id() {
            config.toggle_macro_enabled();
            self.sync_visual_state(config);
        } else if event.id == *self.item_macro_in_en.id() {
            config.toggle_macro_in_english_mode();
            self.sync_visual_state(config);
        } else if event.id == *self.item_autostart.id() {
            let desired = !is_windows_autostart_enabled();
            if let Err(err) = set_windows_autostart(desired) {
                self.item_autostart
                    .set_checked(is_windows_autostart_enabled());
                return TrayCommand::AutostartError(err);
            }
            self.item_autostart
                .set_checked(is_windows_autostart_enabled());
        }

        TrayCommand::None
    }

    pub fn sync_visual_state(&self, config: &Arc<SharedConfig>) {
        let enabled = config.is_enabled();
        let method = config.input_method();
        let modern = config.tone_style() == ToneStyle::New;

        let target_icon = if enabled {
            self.icon_v.clone()
        } else {
            self.icon_e.clone()
        };
        let _ = self.tray_icon.set_icon(Some(target_icon));
        let _ = self.tray_icon.set_tooltip(Some(build_tooltip(config)));

        self.item_telex.set_checked(method == InputMethod::Telex);
        self.item_vni.set_checked(method == InputMethod::Vni);
        self.item_modern_tone.set_checked(modern);
        self.item_macro_enabled
            .set_checked(config.is_macro_enabled());
        self.item_macro_in_en
            .set_checked(config.is_macro_in_english_mode());
        self.item_autostart
            .set_checked(is_windows_autostart_enabled());
    }
}

#[cfg(windows)]
fn is_windows_autostart_enabled() -> bool {
    crate::platform::autostart::is_autostart_enabled()
}

#[cfg(not(windows))]
fn is_windows_autostart_enabled() -> bool {
    false
}

#[cfg(windows)]
fn set_windows_autostart(enable: bool) -> Result<(), String> {
    crate::platform::autostart::set_autostart_enabled(enable)
}

#[cfg(not(windows))]
fn set_windows_autostart(_enable: bool) -> Result<(), String> {
    Err("Chỉ hỗ trợ trên Windows".to_string())
}

fn build_tooltip(config: &SharedConfig) -> String {
    let mode_str = if config.is_enabled() {
        "Tiếng Việt (V)"
    } else {
        "Tiếng Anh (E)"
    };
    let method_str = match config.input_method() {
        InputMethod::Telex => "Telex",
        InputMethod::Vni => "VNI",
    };
    let macro_str = if config.is_macro_enabled() {
        "Gõ tắt: Bật"
    } else {
        "Gõ tắt: Tắt"
    };
    format!("Viki IME - {mode_str} | {method_str} | {macro_str} (Ctrl+Shift / Alt+Z)")
}

fn decode_png_icon(png_bytes: &[u8]) -> Result<Icon, String> {
    let mut decoder = png::Decoder::new(Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);

    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("Không thể đọc header PNG: {e}"))?;

    let buf_size = reader.output_buffer_size();
    if buf_size == 0 {
        return Err("Kích thước bộ đệm ảnh PNG không hợp lệ".to_string());
    }
    let mut raw_buf = vec![0u8; buf_size];

    let info = reader
        .next_frame(&mut raw_buf)
        .map_err(|e| format!("Không thể giải mã frame PNG: {e}"))?;
    let frame_bytes = &raw_buf[..info.buffer_size()];

    let rgba = match info.color_type {
        png::ColorType::Rgba => frame_bytes.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in frame_bytes.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in frame_bytes.chunks_exact(2) {
                out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &g in frame_bytes {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::Indexed => {
            return Err("Định dạng PNG Indexed chưa được mở rộng sang RGB/RGBA".to_string());
        }
    };

    Icon::from_rgba(rgba, info.width, info.height)
        .map_err(|e| format!("Không thể tạo Tray Icon từ bộ đệm RGBA: {e}"))
}
