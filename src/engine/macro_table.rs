use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::phonology::{decompose_char, is_valid_vietnamese_syllable, split_syllable, LetterSlot, Tone};

/// Các cặp viết tắt thông dụng (bao gồm cả mẫu biến thông minh) khởi tạo sẵn lần đầu.
const DEFAULT_MACROS: &[(&str, &str)] = &[
    ("bh", "bây giờ"),
    ("bt", "bình thường"),
    ("chxhcnvn", "Cộng hòa Xã hội Chủ nghĩa Việt Nam"),
    ("dc", "được"),
    ("đc", "được"),
    ("hn", "Hà Nội"),
    ("homnay", "hôm nay ngày {date}"),
    ("kg", "Kính gửi Anh/Chị {|},"),
    ("ko", "không"),
    ("mn", "mọi người"),
    ("ng", "người"),
    ("ntn", "như thế nào"),
    ("tphcm", "Thành phố Hồ Chí Minh"),
    ("trc", "trước"),
    ("vn", "Việt Nam"),
    ("vs", "với"),
];

/// Ngữ cảnh thời gian thực & Clipboard truyền từ tầng OS vào khi bung mẫu viết tắt có biến động.
#[derive(Debug, Clone, Default)]
pub struct MacroContext {
    pub date: String,
    pub time: String,
    pub clipboard: String,
}

/// Kết quả bung một từ viết tắt (bao gồm văn bản cuối cùng và số bước lùi con trỏ nếu dùng `{|}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroExpansion {
    pub text: String,
    pub cursor_back_chars: Option<usize>,
}

/// Phân tích thông minh từ khóa viết tắt khi người dùng đang nhập trên giao diện.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutHint {
    Empty,
    InvalidWhitespace,
    /// Từ tắt đã tồn tại (kèm nội dung cũ) -> bấm Lưu sẽ cập nhật.
    UpdateExisting(String),
    /// Từ tắt trùng âm tiết tiếng Việt phổ biến -> gợi ý cẩn thận tránh bung nhầm.
    VietnameseSyllableCaution,
    /// Từ tắt mới hợp lệ, an toàn.
    ReadyNew,
}

/// Bảng gõ tắt (Abbreviation / Smart Snippet Table) thuần Rust, tra cứu O(1).
#[derive(Debug, Clone, Default)]
pub struct MacroTable {
    entries: HashMap<String, String>,
}

impl MacroTable {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn with_defaults() -> Self {
        let mut table = Self::new();
        for &(k, v) in DEFAULT_MACROS {
            table.insert(k, v);
        }
        table
    }

    #[inline]
    pub fn normalize_key(shortcut: &str) -> String {
        shortcut.trim().chars().flat_map(char::to_lowercase).collect()
    }

    /// Kiểm tra mẫu thay thế có chứa biến thông minh (`{date}`, `{time}`, `{datetime}`, `{clipboard}`, `{|}`) hoặc nhiều dòng (`\n`).
    pub fn has_smart_tokens(template: &str) -> bool {
        template.contains('\n')
            || template.contains("{date}")
            || template.contains("{time}")
            || template.contains("{datetime}")
            || template.contains("{clipboard}")
            || template.contains("{|}")
    }

    /// Kiểm tra mẫu có cần đọc giờ hệ thống / Clipboard từ OS hay không.
    pub fn template_needs_os_context(&self, typed_word: &str) -> bool {
        let key = Self::normalize_key(typed_word);
        self.entries.get(&key).is_some_and(|tpl| tpl.contains('{'))
    }

    /// Thêm hoặc cập nhật một mục viết tắt (hỗ trợ lưu ký hiệu `\n` thành xuống dòng thực).
    pub fn insert(&mut self, shortcut: &str, expansion: &str) -> bool {
        let key = Self::normalize_key(shortcut);
        let trimmed_val = expansion.trim_matches(|c| c == '\r' || c == ' ');
        if key.is_empty() || trimmed_val.is_empty() || key.chars().any(char::is_whitespace) {
            return false;
        }
        let normalized_val = unescape_multiline(trimmed_val);
        if normalized_val.trim().is_empty() {
            return false;
        }
        self.entries.insert(key, normalized_val);
        true
    }

    pub fn remove(&mut self, shortcut: &str) -> bool {
        let key = Self::normalize_key(shortcut);
        self.entries.remove(&key).is_some()
    }

    pub fn get(&self, shortcut: &str) -> Option<&str> {
        let key = Self::normalize_key(shortcut);
        self.entries.get(&key).map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Xuất danh sách `(từ_tắt, nội_dung_dạng_hiển_thị_1_dòng)` đã sắp xếp A-Z.
    pub fn sorted_entries(&self) -> Vec<(String, String)> {
        let mut list: Vec<(String, String)> = self
            .entries
            .iter()
            .map(|(k, v)| (k.clone(), escape_multiline(v)))
            .collect();
        list.sort_by(|a, b| a.0.cmp(&b.0));
        list
    }

    /// Tìm kiếm tức thời không phân biệt chữ Hoa/Thường và không phân biệt dấu tiếng Việt.
    pub fn filter_entries(&self, query: &str) -> Vec<(String, String)> {
        let all = self.sorted_entries();
        let q_trim = query.trim();
        if q_trim.is_empty() {
            return all;
        }
        let q_folded = fold_vietnamese_for_search(q_trim);
        all.into_iter()
            .filter(|(k, v)| {
                fold_vietnamese_for_search(k).contains(&q_folded)
                    || fold_vietnamese_for_search(v).contains(&q_folded)
            })
            .collect()
    }

    /// Phân tích từ khóa để đưa ra gợi ý thông minh trên giao diện quản lý gõ tắt.
    pub fn analyze_shortcut(&self, shortcut: &str) -> ShortcutHint {
        let trimmed = shortcut.trim();
        if trimmed.is_empty() {
            return ShortcutHint::Empty;
        }
        if trimmed.chars().any(char::is_whitespace) {
            return ShortcutHint::InvalidWhitespace;
        }
        let key = Self::normalize_key(trimmed);
        if let Some(existing) = self.entries.get(&key) {
            return ShortcutHint::UpdateExisting(escape_multiline(existing));
        }

        // Kiểm tra nếu từ viết tắt có chứa nguyên âm và tạo thành âm tiết tiếng Việt hợp lệ (vd: `anh`, `co`, `la`, `em`)
        // ngoại trừ từ khóa `"ko"` vốn rất phổ biến cho `"không"`.
        if key != "ko" && looks_like_real_vietnamese_word(&key) {
            return ShortcutHint::VietnameseSyllableCaution;
        }

        ShortcutHint::ReadyNew
    }

    /// Tra cứu đơn giản trả về chuỗi văn bản (dùng ngữ cảnh mặc định, tương thích ngược).
    pub fn expand(&self, typed_word: &str) -> Option<String> {
        self.expand_rich(typed_word, &MacroContext::default())
            .map(|res| res.text)
    }

    /// Tra cứu đầy đủ kèm biến động (`{date}`, `{time}`, `{datetime}`, `{clipboard}`) và tính vị trí con trỏ `{|}`.
    pub fn expand_rich(&self, typed_word: &str, ctx: &MacroContext) -> Option<MacroExpansion> {
        if typed_word.is_empty() {
            return None;
        }
        let key = Self::normalize_key(typed_word);
        let raw_template = self.entries.get(&key)?;

        // 1. Áp dụng Smart Case lên mẫu trước khi thay biến động (để nội dung Clipboard không bị đổi hoa/thường ngoài ý muốn).
        let cased_template = apply_smart_case(typed_word, raw_template);

        // 2. Thay thế các biến động `{date}`, `{time}`, `{datetime}`, `{clipboard}`.
        let substituted = substitute_dynamic_vars(&cased_template, ctx);

        // 3. Xử lý thẻ đặt con trỏ thông minh `{|}` (nếu có).
        if let Some((before, after)) = substituted.split_once("{|}") {
            let clean_after = after.replace("{|}", "");
            let cursor_back = clean_after.chars().count();
            let mut full = String::with_capacity(before.len() + clean_after.len());
            full.push_str(before);
            full.push_str(&clean_after);
            Some(MacroExpansion {
                text: full,
                cursor_back_chars: Some(cursor_back),
            })
        } else {
            Some(MacroExpansion {
                text: substituted,
                cursor_back_chars: None,
            })
        }
    }

    /// Đọc bảng gõ tắt từ văn bản (hỗ trợ cả định dạng `key=value` của Viki và `key:value` của UniKey).
    pub fn parse_text(content: &str) -> Self {
        let mut table = Self::new();
        let _ = table.import_from_text(content);
        table
    }

    /// Nhập gộp thêm danh sách từ tắt từ nội dung văn bản (UniKey `ukmacro.txt` hoặc Viki `macros.txt`).
    /// Trả về số lượng mục đã nhập thành công.
    pub fn import_from_text(&mut self, content: &str) -> usize {
        let mut count = 0usize;
        for (line_idx, raw_line) in content.lines().enumerate() {
            let line = if line_idx == 0 {
                raw_line.trim_start_matches('\u{feff}').trim()
            } else {
                raw_line.trim()
            };
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            // Hỗ trợ `key=value` (Viki) hoặc `key:value` (UniKey ukmacro.txt)
            let pair = match (line.find('='), line.find(':')) {
                (Some(eq_idx), Some(col_idx)) => {
                    let sep = eq_idx.min(col_idx);
                    Some((&line[..sep], &line[sep + 1..]))
                }
                (Some(eq_idx), None) => Some((&line[..eq_idx], &line[eq_idx + 1..])),
                (None, Some(col_idx)) => Some((&line[..col_idx], &line[col_idx + 1..])),
                (None, None) => None,
            };

            if let Some((k, v)) = pair {
                if self.insert(k, v) {
                    count += 1;
                }
            }
        }
        count
    }

    pub fn to_text(&self) -> String {
        let mut out = String::from(
            "# Bảng gõ tắt Viki IME (Định dạng: tu_viet_tat=noi_dung_thay_the)\n\
             # Biến thông minh: {date}, {time}, {datetime}, {clipboard}, {|} (vị trí con trỏ), \\n (xuống dòng).\n\n",
        );
        for (k, v) in self.sorted_entries() {
            out.push_str(&k);
            out.push('=');
            out.push_str(&v);
            out.push('\n');
        }
        out
    }

    pub fn default_file_path() -> PathBuf {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let mut p = PathBuf::from(appdata);
            p.push("Viki");
            p.push("macros.txt");
            return p;
        }
        PathBuf::from("macros.txt")
    }

    pub fn load_or_create_default(path: &Path) -> Self {
        if let Ok(content) = fs::read_to_string(path) {
            return Self::parse_text(&content);
        }
        let default_table = Self::with_defaults();
        let _ = default_table.save_to_file(path);
        default_table
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Không thể tạo thư mục cấu hình: {e}"))?;
            }
        }
        fs::write(path, self.to_text())
            .map_err(|e| format!("Không thể ghi file bảng gõ tắt: {e}"))
    }
}

fn unescape_multiline(s: &str) -> String {
    s.replace("\r\n", "\n").replace("\\n", "\n")
}

pub fn escape_multiline(s: &str) -> String {
    s.replace('\r', "").replace('\n', "\\n")
}

fn substitute_dynamic_vars(template: &str, ctx: &MacroContext) -> String {
    if !template.contains('{') {
        return template.to_string();
    }
    let datetime = if ctx.date.is_empty() && ctx.time.is_empty() {
        String::new()
    } else if ctx.time.is_empty() {
        ctx.date.clone()
    } else if ctx.date.is_empty() {
        ctx.time.clone()
    } else {
        format!("{} {}", ctx.date, ctx.time)
    };

    // Bảo toàn thẻ `{|}` không bị đổi chữ hoa khi người dùng gõ IN HOA
    template
        .replace("{DATE}", "{date}")
        .replace("{TIME}", "{time}")
        .replace("{DATETIME}", "{datetime}")
        .replace("{CLIPBOARD}", "{clipboard}")
        .replace("{date}", &ctx.date)
        .replace("{time}", &ctx.time)
        .replace("{datetime}", &datetime)
        .replace("{clipboard}", &ctx.clipboard)
}

fn apply_smart_case(typed: &str, template: &str) -> String {
    let alpha_chars: Vec<char> = typed.chars().filter(|c| c.is_alphabetic()).collect();
    if alpha_chars.is_empty() {
        return template.to_string();
    }

    let all_upper = alpha_chars.iter().all(|c| c.is_uppercase());
    if all_upper && alpha_chars.len() >= 2 {
        return template.chars().flat_map(char::to_uppercase).collect();
    }

    let first_upper = alpha_chars[0].is_uppercase();
    let rest_lower = alpha_chars[1..].iter().all(|c| c.is_lowercase());
    if first_upper && rest_lower {
        let mut chars = template.chars();
        if let Some(first) = chars.next() {
            let mut out: String = first.to_uppercase().collect();
            out.push_str(chars.as_str());
            return out;
        }
    }

    template.to_string()
}

/// Bỏ dấu tiếng Việt để phục vụ ô tìm kiếm thông minh không dấu (vd gõ `thanh pho` khớp `Thành phố`).
pub fn fold_vietnamese_for_search(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if let Some((slot, _)) = decompose_char(ch) {
            out.push(slot.base);
        } else {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
        }
    }
    out
}

/// Phát hiện từ viết tắt có nguy cơ trùng với âm tiết tiếng Việt hoàn chỉnh (có nguyên âm).
fn looks_like_real_vietnamese_word(key: &str) -> bool {
    let mut slots = Vec::with_capacity(key.len());
    let mut detected_tone = Tone::None;
    for ch in key.chars() {
        let Some((slot, tone)) = decompose_char(ch) else {
            return false;
        };
        if tone != Tone::None {
            detected_tone = tone;
        }
        slots.push(LetterSlot {
            upper: false,
            ..slot
        });
    }
    let Some(parsed) = split_syllable(&slots, detected_tone) else {
        return false;
    };
    if parsed.vowel_slots.is_empty() {
        return false;
    }
    // Các cụm trung gian chưa hoàn chỉnh (`ie`, `uo`, `uye`) không phải từ đơn độc lập
    let v = parsed.vowel_cluster_lower();
    if matches!(v.as_str(), "ie" | "uo" | "uye") {
        return false;
    }
    is_valid_vietnamese_syllable(&parsed)
}
