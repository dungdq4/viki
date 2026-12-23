pub mod buffer;
pub mod english_dict;
pub mod macro_table;
pub mod phonology;

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

pub use buffer::SyllableBuffer;
pub use macro_table::{MacroContext, MacroExpansion, MacroTable, ShortcutHint};
pub use phonology::{Tone, ToneStyle, VowelMark};

/// Kiểu gõ tiếng Việt được hỗ trợ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum InputMethod {
    Telex = 0,
    Vni = 1,
}

impl InputMethod {
    #[inline]
    pub fn from_u8(val: u8) -> Self {
        match val {
            1 => Self::Vni,
            _ => Self::Telex,
        }
    }

    #[inline]
    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Cấu hình dùng chung an toàn đa luồng giữa luồng Keyboard Hook và System Tray UI.
#[derive(Debug)]
pub struct SharedConfig {
    enabled: AtomicBool,
    input_method: AtomicU8,
    modern_tone: AtomicBool,
    macro_enabled: AtomicBool,
    macro_in_english_mode: AtomicBool,
    macro_table: RwLock<Arc<MacroTable>>,
    macro_file_path: PathBuf,
    epoch: AtomicUsize,
}

impl SharedConfig {
    pub fn new(enabled: bool, method: InputMethod, tone_style: ToneStyle) -> Self {
        let macro_path = MacroTable::default_file_path();
        let initial_macros = MacroTable::load_or_create_default(&macro_path);
        Self {
            enabled: AtomicBool::new(enabled),
            input_method: AtomicU8::new(method.as_u8()),
            modern_tone: AtomicBool::new(tone_style == ToneStyle::New),
            macro_enabled: AtomicBool::new(true),
            macro_in_english_mode: AtomicBool::new(false),
            macro_table: RwLock::new(Arc::new(initial_macros)),
            macro_file_path: macro_path,
            epoch: AtomicUsize::new(1),
        }
    }

    #[inline]
    pub fn epoch(&self) -> usize {
        self.epoch.load(Ordering::Acquire)
    }

    #[inline]
    fn bump_epoch(&self) {
        self.epoch.fetch_add(1, Ordering::Release);
    }

    #[inline]
    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Acquire)
    }

    #[inline]
    pub fn set_enabled(&self, val: bool) {
        self.enabled.store(val, Ordering::Release);
        self.bump_epoch();
    }

    #[inline]
    pub fn toggle_enabled(&self) -> bool {
        let next = !self.enabled.fetch_xor(true, Ordering::AcqRel);
        self.bump_epoch();
        next
    }

    #[inline]
    pub fn input_method(&self) -> InputMethod {
        InputMethod::from_u8(self.input_method.load(Ordering::Acquire))
    }

    #[inline]
    pub fn set_input_method(&self, method: InputMethod) {
        self.input_method.store(method.as_u8(), Ordering::Release);
        self.bump_epoch();
    }

    #[inline]
    pub fn tone_style(&self) -> ToneStyle {
        if self.modern_tone.load(Ordering::Acquire) {
            ToneStyle::New
        } else {
            ToneStyle::Old
        }
    }

    #[inline]
    pub fn set_tone_style(&self, style: ToneStyle) {
        self.modern_tone
            .store(style == ToneStyle::New, Ordering::Release);
        self.bump_epoch();
    }

    #[inline]
    pub fn is_macro_enabled(&self) -> bool {
        self.macro_enabled.load(Ordering::Acquire)
    }

    #[inline]
    pub fn toggle_macro_enabled(&self) -> bool {
        let next = !self.macro_enabled.fetch_xor(true, Ordering::AcqRel);
        self.bump_epoch();
        next
    }

    #[inline]
    pub fn is_macro_in_english_mode(&self) -> bool {
        self.macro_in_english_mode.load(Ordering::Acquire)
    }

    #[inline]
    pub fn toggle_macro_in_english_mode(&self) -> bool {
        let next = !self.macro_in_english_mode.fetch_xor(true, Ordering::AcqRel);
        self.bump_epoch();
        next
    }

    pub fn macro_file_path(&self) -> &PathBuf {
        &self.macro_file_path
    }

    /// Lấy bản chụp `Arc<MacroTable>` hiện hành (luồng Hook chỉ gọi hàm này khi `epoch` thay đổi).
    pub fn macro_table(&self) -> Arc<MacroTable> {
        match self.macro_table.read() {
            Ok(guard) => Arc::clone(&guard),
            Err(poisoned) => Arc::clone(&poisoned.into_inner()),
        }
    }

    /// Cập nhật bảng gõ tắt mới và lưu xuống đĩa.
    pub fn update_and_save_macros(&self, table: MacroTable) -> Result<(), String> {
        let res = table.save_to_file(&self.macro_file_path);
        match self.macro_table.write() {
            Ok(mut guard) => *guard = Arc::new(table),
            Err(poisoned) => *poisoned.into_inner() = Arc::new(table),
        }
        self.bump_epoch();
        res
    }

    /// Đọc lại file `macros.txt` từ đĩa (hữu ích khi người dùng sửa bằng Notepad).
    pub fn reload_macros_from_disk(&self) {
        let reloaded = MacroTable::load_or_create_default(&self.macro_file_path);
        match self.macro_table.write() {
            Ok(mut guard) => *guard = Arc::new(reloaded),
            Err(poisoned) => *poisoned.into_inner() = Arc::new(reloaded),
        }
        self.bump_epoch();
    }
}

impl Default for SharedConfig {
    fn default() -> Self {
        Self::new(true, InputMethod::Telex, ToneStyle::Old)
    }
}

/// Ảnh chụp cấu trúc âm tiết hiện tại trong bộ đệm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyllableSnapshot {
    pub consonant_start: String,
    pub vowel_cluster: String,
    pub consonant_end: String,
    pub tone: Tone,
    pub marks: Vec<VowelMark>,
}

/// Hành động mà Engine yêu cầu tầng OS Hook thực thi sau mỗi phím bấm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineAction {
    PassThrough,
    Replace { backspaces: usize, text: String },
}

/// Kiểm tra một ký tự dấu câu/khoảng trắng có phải phím kích hoạt bung từ viết tắt hay không.
#[inline]
pub fn is_macro_trigger_char(ch: char) -> bool {
    matches!(
        ch,
        ' ' | '\t' | '\n' | '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}'
    )
}

/// Bộ máy xử lý tiếng Việt trung tâm (Pure Rust, không phụ thuộc hệ điều hành).
#[derive(Debug, Clone, Default)]
pub struct Engine {
    buffer: SyllableBuffer,
}

impl Engine {
    pub fn new() -> Self {
        Self {
            buffer: SyllableBuffer::new(),
        }
    }

    #[inline]
    pub fn feed_key(
        &mut self,
        ch: char,
        method: InputMethod,
        tone_style: ToneStyle,
    ) -> EngineAction {
        self.buffer.feed_key(ch, method, tone_style)
    }

    /// Đưa một ký tự vào Engine kèm hỗ trợ bung gõ tắt khi gặp ký tự ngắt từ (`Space`, dấu câu...).
    pub fn feed_key_with_macros(
        &mut self,
        ch: char,
        vietnamese_enabled: bool,
        method: InputMethod,
        tone_style: ToneStyle,
        macros: Option<&MacroTable>,
    ) -> EngineAction {
        if let Some(table) = macros {
            if is_macro_trigger_char(ch) {
                if let Some((backspaces, mut expanded)) =
                    self.buffer.try_expand_macro(table, vietnamese_enabled, method)
                {
                    expanded.push(ch);
                    return EngineAction::Replace {
                        backspaces,
                        text: expanded,
                    };
                }
                self.buffer.reset();
                return EngineAction::PassThrough;
            }
        }

        if vietnamese_enabled {
            self.buffer.feed_key(ch, method, tone_style)
        } else if macros.is_some() {
            self.buffer.feed_raw_untransformed(ch)
        } else {
            self.buffer.reset();
            EngineAction::PassThrough
        }
    }

    /// Kiểm tra từ đang gõ có cần lấy ngày giờ / Clipboard từ hệ điều hành trước khi bung hay không.
    #[inline]
    pub fn pending_macro_needs_os_context(
        &self,
        macros: &MacroTable,
        vietnamese_enabled: bool,
        method: InputMethod,
    ) -> bool {
        self.buffer
            .pending_macro_needs_os_context(macros, vietnamese_enabled, method)
    }

    /// Mở rộng từ viết tắt kèm biến động (`{date}`, `{time}`, `{clipboard}`) và thẻ con trỏ `{|}`.
    #[inline]
    pub fn try_expand_macro_rich(
        &mut self,
        macros: &MacroTable,
        vietnamese_enabled: bool,
        method: InputMethod,
        ctx: &MacroContext,
    ) -> Option<(usize, MacroExpansion)> {
        self.buffer
            .try_expand_macro_rich(macros, vietnamese_enabled, method, ctx)
    }

    /// Thử mở rộng từ viết tắt đang nằm trong bộ đệm (ngữ cảnh mặc định).
    #[inline]
    pub fn try_expand_macro(
        &mut self,
        macros: &MacroTable,
        vietnamese_enabled: bool,
        method: InputMethod,
    ) -> Option<(usize, String)> {
        self.buffer.try_expand_macro(macros, vietnamese_enabled, method)
    }

    #[inline]
    pub fn on_backspace(&mut self, method: InputMethod, tone_style: ToneStyle) -> EngineAction {
        self.buffer.on_backspace(method, tone_style)
    }

    #[inline]
    pub fn on_backspace_raw(&mut self) -> EngineAction {
        self.buffer.on_backspace_raw()
    }

    #[inline]
    pub fn on_space(&mut self) {
        self.buffer.commit_word_with_space();
    }

    #[inline]
    pub fn reset(&mut self) {
        self.buffer.reset();
    }

    #[inline]
    pub fn displayed(&self) -> &str {
        self.buffer.displayed()
    }

    #[inline]
    pub fn latest_word_for_macro(&self) -> Option<String> {
        self.buffer.latest_word_for_macro()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    pub fn snapshot(&self, method: InputMethod, tone_style: ToneStyle) -> Option<SyllableSnapshot> {
        self.buffer.snapshot(method, tone_style)
    }
}
