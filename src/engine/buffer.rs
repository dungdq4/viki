use super::english_dict::is_english_word;
use super::macro_table::{MacroContext, MacroExpansion, MacroTable};
use super::phonology::{
    compose_consonant, compose_vowel, decompose_char, is_valid_vietnamese_syllable,
    render_syllable, split_syllable, LetterSlot, ParsedSyllable, Tone, ToneStyle, VowelMark,
};
use super::{EngineAction, InputMethod, SyllableSnapshot};

const MAX_BUFFER_LEN: usize = 32;
const MAX_HISTORY_WORDS: usize = 8;

/// Bản chụp từ đã hoàn tất ngay trước dấu cách (`Space`), dùng để khôi phục khi người dùng
/// bấm `Backspace` lùi lại qua dấu cách để bỏ dấu bổ sung.
#[derive(Debug, Clone)]
struct WordHistoryEntry {
    raw_keys: Vec<char>,
    displayed: String,
    bypass_word: bool,
    trailing_spaces: usize,
}

/// Bộ đệm âm tiết hiện tại, quản lý chuỗi phím gốc và kết quả hiển thị Unicode NFC.
#[derive(Debug, Clone, Default)]
pub struct SyllableBuffer {
    raw_keys: Vec<char>,
    displayed: String,
    overflowed: bool,
    bypass_word: bool,
    last_boundary_char: Option<char>,
    history: Vec<WordHistoryEntry>,
}

impl SyllableBuffer {
    pub fn new() -> Self {
        Self {
            raw_keys: Vec::with_capacity(MAX_BUFFER_LEN),
            displayed: String::with_capacity(MAX_BUFFER_LEN * 2),
            overflowed: false,
            bypass_word: false,
            last_boundary_char: None,
            history: Vec::with_capacity(MAX_HISTORY_WORDS),
        }
    }

    #[inline]
    fn clear_current_word(&mut self) {
        self.raw_keys.clear();
        self.displayed.clear();
        self.overflowed = false;
        self.bypass_word = false;
        self.last_boundary_char = None;
    }

    #[inline]
    pub fn reset(&mut self) {
        self.clear_current_word();
        self.history.clear();
    }

    /// Lưu từ hiện tại vào lịch sử khi gặp dấu cách (`Space`), cho phép `Backspace` lùi lại bỏ dấu.
    pub fn commit_word_with_space(&mut self) {
        if !self.raw_keys.is_empty() && !self.overflowed {
            if self.history.len() >= MAX_HISTORY_WORDS {
                self.history.remove(0);
            }
            self.history.push(WordHistoryEntry {
                raw_keys: self.raw_keys.clone(),
                displayed: self.displayed.clone(),
                bypass_word: self.bypass_word,
                trailing_spaces: 1,
            });
        } else if self.raw_keys.is_empty() && !self.overflowed {
            if let Some(last) = self.history.last_mut() {
                last.trailing_spaces = last.trailing_spaces.saturating_add(1);
            }
        }
        self.clear_current_word();
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.raw_keys.is_empty() && !self.overflowed
    }

    #[inline]
    pub fn displayed(&self) -> &str {
        &self.displayed
    }

    /// Lấy từ đang gõ hoặc từ gần nhất trước dấu cách (`Space`) để điền nhanh vào Bảng gõ tắt.
    pub fn latest_word_for_macro(&self) -> Option<String> {
        if !self.displayed.is_empty() {
            Some(self.displayed.clone())
        } else {
            self.history.last().map(|entry| entry.displayed.clone())
        }
    }

    #[inline]
    pub fn is_word_char(ch: char, method: InputMethod) -> bool {
        match method {
            InputMethod::Telex => ch.is_ascii_alphabetic() || matches!(ch, '[' | ']' | '{' | '}'),
            InputMethod::Vni => ch.is_ascii_alphanumeric(),
        }
    }

    pub fn feed_key(&mut self, ch: char, method: InputMethod, tone_style: ToneStyle) -> EngineAction {
        if !Self::is_word_char(ch, method) {
            if ch == ' ' {
                self.commit_word_with_space();
            } else {
                self.reset();
                if !ch.is_whitespace() {
                    self.last_boundary_char = Some(ch);
                }
            }
            return EngineAction::PassThrough;
        }
        // Phát hiện thông minh: nếu ngay trước `]` / `}` là chữ số (vd `arr[0]`, `[2026]`) không có khoảng trắng,
        // giữ nguyên dấu đóng ngoặc thay vì chuyển thành `ư`/`Ư`.
        if method == InputMethod::Telex
            && self.raw_keys.is_empty()
            && matches!(ch, ']' | '}')
            && self.last_boundary_char.is_some_and(|c| c.is_ascii_digit())
        {
            self.last_boundary_char = Some(ch);
            return EngineAction::PassThrough;
        }
        self.last_boundary_char = None;
        if method == InputMethod::Vni && self.raw_keys.is_empty() && ch.is_ascii_digit() {
            return EngineAction::PassThrough;
        }
        if self.overflowed || self.raw_keys.len() >= MAX_BUFFER_LEN {
            self.overflowed = true;
            self.displayed.push(ch);
            return EngineAction::PassThrough;
        }
        if self.bypass_word {
            self.raw_keys.push(ch);
            self.displayed.push(ch);
            return EngineAction::PassThrough;
        }

        let old_displayed = self.displayed.clone();
        self.raw_keys.push(ch);
        let eval = evaluate_raw_keys(&self.raw_keys, method, tone_style);
        self.displayed = eval.rendered;
        if eval.should_bypass {
            self.bypass_word = true;
        }

        compute_minimal_diff(&old_displayed, &self.displayed, Some(ch))
    }

    pub fn on_backspace(&mut self, method: InputMethod, tone_style: ToneStyle) -> EngineAction {
        if self.overflowed {
            self.displayed.pop();
            if self.displayed.is_empty() {
                self.overflowed = false;
            }
            return EngineAction::PassThrough;
        }
        if self.bypass_word {
            self.displayed.pop();
            self.raw_keys.pop();
            if self.displayed.is_empty() {
                self.clear_current_word();
            }
            return EngineAction::PassThrough;
        }
        if self.displayed.is_empty() {
            self.raw_keys.clear();
            if let Some(last) = self.history.last_mut() {
                if last.trailing_spaces > 0 {
                    last.trailing_spaces -= 1;
                    if last.trailing_spaces == 0 {
                        if let Some(entry) = self.history.pop() {
                            self.raw_keys = entry.raw_keys;
                            self.displayed = entry.displayed;
                            self.bypass_word = entry.bypass_word;
                        }
                    }
                }
            }
            return EngineAction::PassThrough;
        }

        let old_displayed = self.displayed.clone();
        let mut remaining: Vec<char> = old_displayed.chars().collect();
        remaining.pop();
        if remaining.is_empty() {
            self.clear_current_word();
            return EngineAction::PassThrough;
        }

        self.raw_keys = rebuild_raw_keys_from_chars(&remaining, method);
        self.displayed = evaluate_raw_keys(&self.raw_keys, method, tone_style).rendered;

        let natural_after_bs: String = remaining.into_iter().collect();
        if self.displayed == natural_after_bs {
            EngineAction::PassThrough
        } else {
            compute_minimal_diff(&old_displayed, &self.displayed, None)
        }
    }

    /// Ghi nhận ký tự thô khi đang ở chế độ Tiếng Anh (`E`) nhưng bật "Gõ tắt cả khi tắt tiếng Việt".
    pub fn feed_raw_untransformed(&mut self, ch: char) -> EngineAction {
        if !ch.is_alphanumeric() {
            self.reset();
            return EngineAction::PassThrough;
        }
        if self.overflowed || self.raw_keys.len() >= MAX_BUFFER_LEN {
            self.overflowed = true;
            self.displayed.push(ch);
            return EngineAction::PassThrough;
        }
        self.raw_keys.push(ch);
        self.displayed.push(ch);
        EngineAction::PassThrough
    }

    /// Xử lý `Backspace` khi đang ghi nhận từ thô ở chế độ Tiếng Anh (`E`).
    pub fn on_backspace_raw(&mut self) -> EngineAction {
        self.displayed.pop();
        self.raw_keys.pop();
        if self.displayed.is_empty() {
            self.overflowed = false;
        }
        EngineAction::PassThrough
    }

    /// Kiểm tra từ hiện tại trong bộ đệm có khớp với một mẫu chứa biến động `{...}` cần ngữ cảnh OS hay không.
    pub fn pending_macro_needs_os_context(
        &self,
        macros: &MacroTable,
        vietnamese_enabled: bool,
        method: InputMethod,
    ) -> bool {
        if self.is_empty() || self.overflowed || macros.is_empty() {
            return false;
        }
        if macros.template_needs_os_context(&self.displayed) {
            return true;
        }
        let raw_str: String = self.raw_keys.iter().collect();
        if macros.template_needs_os_context(&raw_str) {
            return true;
        }
        if vietnamese_enabled {
            if let Some(folded) = fold_consonant_d_prefix(&raw_str, method) {
                return macros.template_needs_os_context(&folded);
            }
        }
        false
    }

    /// Mở rộng từ viết tắt kèm biến động (`{date}`, `{time}`, `{clipboard}`) và vị trí con trỏ `{|}`.
    pub fn try_expand_macro_rich(
        &mut self,
        macros: &MacroTable,
        vietnamese_enabled: bool,
        method: InputMethod,
        ctx: &MacroContext,
    ) -> Option<(usize, MacroExpansion)> {
        if self.is_empty() || self.overflowed || macros.is_empty() {
            self.reset();
            return None;
        }

        let backspaces = self.displayed.chars().count();
        let raw_str: String = self.raw_keys.iter().collect();

        let expanded = macros
            .expand_rich(&self.displayed, ctx)
            .or_else(|| macros.expand_rich(&raw_str, ctx))
            .or_else(|| {
                if vietnamese_enabled {
                    fold_consonant_d_prefix(&raw_str, method)
                        .and_then(|folded| macros.expand_rich(&folded, ctx))
                } else {
                    None
                }
            });

        self.reset();
        expanded.map(|exp| (backspaces, exp))
    }

    /// Thử mở rộng từ đang nằm trong bộ đệm theo `MacroTable` (ngữ cảnh mặc định).
    pub fn try_expand_macro(
        &mut self,
        macros: &MacroTable,
        vietnamese_enabled: bool,
        method: InputMethod,
    ) -> Option<(usize, String)> {
        self.try_expand_macro_rich(macros, vietnamese_enabled, method, &MacroContext::default())
            .map(|(bs, exp)| (bs, exp.text))
    }

    pub fn snapshot(&self, method: InputMethod, tone_style: ToneStyle) -> Option<SyllableSnapshot> {
        if self.raw_keys.is_empty() || self.overflowed {
            return None;
        }
        let parsed = evaluate_raw_keys(&self.raw_keys, method, tone_style).parsed?;
        Some(SyllableSnapshot {
            consonant_start: parsed.consonant_start_lower(),
            vowel_cluster: parsed.vowel_cluster_lower(),
            consonant_end: parsed.consonant_end_lower(),
            tone: parsed.tone,
            marks: parsed.vowel_slots.iter().map(|s| s.mark).collect(),
        })
    }
}

struct EvalResult {
    rendered: String,
    parsed: Option<ParsedSyllable>,
    should_bypass: bool,
}

/// Chuyển tiền tố `dd...` (Telex) hoặc `d9...` (VNI) ở các từ viết tắt toàn phụ âm (như `ddc` -> `đc`, `DDH` -> `ĐH`)
/// để khớp tự nhiên với mục `đc`, `đh`, `đt` trong bảng gõ tắt mà vẫn giữ nguyên kiểu chữ Hoa/Thường.
fn fold_consonant_d_prefix(raw: &str, method: InputMethod) -> Option<String> {
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() < 2 || !matches!(chars[0], 'd' | 'D') {
        return None;
    }
    let matched = match method {
        InputMethod::Telex => matches!(chars[1], 'd' | 'D'),
        InputMethod::Vni => chars[1] == '9',
    };
    if !matched {
        return None;
    }
    let mut out = String::with_capacity(raw.len());
    out.push(if chars[0].is_uppercase() { 'Đ' } else { 'đ' });
    for &c in &chars[2..] {
        out.push(c);
    }
    Some(out)
}

fn compute_minimal_diff(old_str: &str, new_str: &str, just_typed: Option<char>) -> EngineAction {
    let old_chars: Vec<char> = old_str.chars().collect();
    let new_chars: Vec<char> = new_str.chars().collect();

    let prefix = old_chars
        .iter()
        .zip(new_chars.iter())
        .take_while(|(a, b)| a == b)
        .count();
    let backspaces = old_chars.len() - prefix;
    let suffix: String = new_chars[prefix..].iter().collect();

    if let Some(ch) = just_typed {
        if backspaces == 0 && suffix.len() == ch.len_utf8() && suffix.starts_with(ch) {
            return EngineAction::PassThrough;
        }
    }
    EngineAction::Replace {
        backspaces,
        text: suffix,
    }
}

fn rebuild_raw_keys_from_chars(chars: &[char], method: InputMethod) -> Vec<char> {
    let mut keys = Vec::with_capacity(chars.len() + 4);
    let mut detected_tone = Tone::None;

    for &ch in chars {
        let Some((slot, tone)) = decompose_char(ch) else {
            return chars.to_vec();
        };
        if tone != Tone::None {
            detected_tone = tone;
        }
        keys.push(if slot.upper { slot.base.to_ascii_uppercase() } else { slot.base });

        if slot.base == 'd' && slot.d_stroke {
            keys.push(match method {
                InputMethod::Telex => 'd',
                InputMethod::Vni => '9',
            });
        } else {
            match (slot.mark, method) {
                (VowelMark::None, _) => {}
                (VowelMark::Circumflex, InputMethod::Telex) => keys.push(slot.base),
                (VowelMark::Circumflex, InputMethod::Vni) => keys.push('6'),
                (VowelMark::Breve, InputMethod::Telex) => keys.push('w'),
                (VowelMark::Breve, InputMethod::Vni) => keys.push('8'),
                (VowelMark::Horn, InputMethod::Telex) => keys.push('w'),
                (VowelMark::Horn, InputMethod::Vni) => keys.push('7'),
            }
        }
    }

    if detected_tone != Tone::None {
        let k = match (detected_tone, method) {
            (Tone::Acute, InputMethod::Telex) => 's',
            (Tone::Grave, InputMethod::Telex) => 'f',
            (Tone::Hook, InputMethod::Telex) => 'r',
            (Tone::Tilde, InputMethod::Telex) => 'x',
            (Tone::Dot, InputMethod::Telex) => 'j',
            (Tone::Acute, InputMethod::Vni) => '1',
            (Tone::Grave, InputMethod::Vni) => '2',
            (Tone::Hook, InputMethod::Vni) => '3',
            (Tone::Tilde, InputMethod::Vni) => '4',
            (Tone::Dot, InputMethod::Vni) => '5',
            (Tone::None, _) => unreachable!(),
        };
        keys.push(k);
    }
    keys
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LastModifier {
    None,
    StrokeD,
    Circumflex(char),
    Breve,
    Horn,
    StandaloneW(char),
    BracketO(char),
    BracketU(char),
    Tone(Tone),
    ClearTone,
}

#[derive(Debug, Clone, Copy)]
enum MarkTarget {
    Breve(usize),
    HornSingle(usize),
    HornUo(usize),
}

fn evaluate_raw_keys(raw_keys: &[char], method: InputMethod, tone_style: ToneStyle) -> EvalResult {
    let raw_string: String = raw_keys.iter().collect();
    if raw_keys.is_empty() {
        return EvalResult {
            rendered: raw_string,
            parsed: None,
            should_bypass: false,
        };
    }

    // Bảo vệ các từ tiếng Anh mở đầu bằng `w` + nguyên âm (`windows`, `win`, `was`, `web`, `work`).
    if method == InputMethod::Telex
        && raw_keys.len() >= 2
        && matches!(raw_keys[0], 'w' | 'W')
        && matches!(raw_keys[1].to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
    {
        return EvalResult {
            rendered: raw_string,
            parsed: None,
            should_bypass: true,
        };
    }

    let mut slots: Vec<LetterSlot> = Vec::with_capacity(raw_keys.len());
    let mut literal_tail: Vec<char> = Vec::new();
    let mut tone = Tone::None;

    let (mut esc_d, mut esc_circ, mut esc_w, mut esc_tone) = (false, false, false, false);
    let (mut esc_bracket_o, mut esc_bracket_u) = (false, false);
    let (mut esc_tone_before_vowel, mut any_escaped, mut cleared_tone) = (false, false, false);
    let mut has_transform = false;
    let mut last_mod = LastModifier::None;

    for &ch in raw_keys {
        let lower = ch.to_ascii_lowercase();

        if !literal_tail.is_empty() {
            // Chỉ khôi phục nguyên bản hai phím thanh lặp (như `issue`, `offer`, `error`, `array`)
            // khi nguyên âm xuất hiện NGAY SAU cặp phím đó (`literal_tail.len() == 1`).
            // Nếu người dùng gõ lặp để thoát dấu trước phụ âm (`dasshboard`, `reffresh`),
            // tuyệt đối không tự chèn lại phím bị nhân đôi khi gặp nguyên âm ở âm tiết sau.
            if esc_tone
                && literal_tail.len() == 1
                && matches!(
                    lower,
                    'a' | 'e' | 'i' | 'o' | 'u' | 'y' | '[' | ']' | '{' | '}'
                )
            {
                esc_tone_before_vowel = true;
            }
            literal_tail.push(ch);
            last_mod = LastModifier::None;
            continue;
        }

        match method {
            InputMethod::Telex => {
                // 0. Phím tắt thông minh `[` / `{` -> `ơ` / `Ơ` và `]` / `}` -> `ư` / `Ư` (gõ lặp `[[` -> `[`, `]]` -> `]`).
                if matches!(ch, '[' | '{') && !esc_bracket_o {
                    if let LastModifier::BracketO(orig_ch) = last_mod {
                        if let Some(last_slot) = slots.last_mut() {
                            *last_slot = LetterSlot::new(orig_ch);
                        }
                        esc_bracket_o = true;
                        any_escaped = true;
                        sync_transform_flag(&slots, tone, &mut has_transform);
                        last_mod = LastModifier::None;
                        continue;
                    }
                    let mut o_slot = LetterSlot::new(if ch == '{' { 'O' } else { 'o' });
                    o_slot.mark = VowelMark::Horn;
                    slots.push(o_slot);
                    has_transform = true;
                    last_mod = LastModifier::BracketO(ch);
                    continue;
                }

                if matches!(ch, ']' | '}') && !esc_bracket_u {
                    if let LastModifier::BracketU(orig_ch) = last_mod {
                        if let Some(last_slot) = slots.last_mut() {
                            *last_slot = LetterSlot::new(orig_ch);
                        }
                        esc_bracket_u = true;
                        any_escaped = true;
                        sync_transform_flag(&slots, tone, &mut has_transform);
                        last_mod = LastModifier::None;
                        continue;
                    }
                    let mut u_slot = LetterSlot::new(if ch == '}' { 'U' } else { 'u' });
                    u_slot.mark = VowelMark::Horn;
                    u_slot.explicit_horn = true;
                    slots.push(u_slot);
                    has_transform = true;
                    last_mod = LastModifier::BracketU(ch);
                    continue;
                }

                // 1. `dd` -> `đ`, lặp `ddd` -> `dd`
                if lower == 'd' && !slots.is_empty() && slots[0].base == 'd' && !esc_d {
                    let only_d = slots.len() == 1;
                    if slots[0].d_stroke && last_mod == LastModifier::StrokeD {
                        slots[0].d_stroke = false;
                        esc_d = true;
                        any_escaped = true;
                        if only_d {
                            slots.push(LetterSlot::new(ch));
                        } else {
                            literal_tail.push(ch);
                        }
                        sync_transform_flag(&slots, tone, &mut has_transform);
                        last_mod = LastModifier::None;
                        continue;
                    } else if !slots[0].d_stroke && (only_d || has_nucleus_vowel(&slots)) {
                        slots[0].d_stroke = true;
                        has_transform = true;
                        last_mod = LastModifier::StrokeD;
                        continue;
                    }
                }

                // 2. Dấu mũ `aa/ee/oo` và hoàn tác `aaa/eee/ooo`
                if matches!(lower, 'a' | 'e' | 'o') && !esc_circ {
                    if last_mod == LastModifier::Circumflex(lower) {
                        if let Some(pos) = find_marked_vowel(&slots, lower, VowelMark::Circumflex) {
                            slots[pos].mark = VowelMark::None;
                            esc_circ = true;
                            any_escaped = true;
                            slots.push(LetterSlot::new(ch));
                            sync_transform_flag(&slots, tone, &mut has_transform);
                            last_mod = LastModifier::None;
                            continue;
                        }
                    }
                    if let Some(pos) = find_circumflex_target(&slots, Some(lower)) {
                        slots[pos].mark = VowelMark::Circumflex;
                        has_transform = true;
                        last_mod = LastModifier::Circumflex(lower);
                        continue;
                    }
                }

                // 3. Phím `w` (`ă, ơ, ư, ươ, uơ`, `w` độc lập -> `ư`, hoàn tác `ww`)
                if lower == 'w' && !esc_w {
                    match last_mod {
                        LastModifier::StandaloneW(orig_w) => {
                            if let Some(last_slot) = slots.last_mut() {
                                *last_slot = LetterSlot::new(orig_w);
                            }
                            esc_w = true;
                            any_escaped = true;
                            sync_transform_flag(&slots, tone, &mut has_transform);
                            last_mod = LastModifier::None;
                            continue;
                        }
                        LastModifier::Breve => {
                            if let Some(pos) = find_marked_vowel(&slots, 'a', VowelMark::Breve) {
                                slots[pos].mark = VowelMark::None;
                                esc_w = true;
                                any_escaped = true;
                                literal_tail.push(ch);
                                sync_transform_flag(&slots, tone, &mut has_transform);
                                last_mod = LastModifier::None;
                                continue;
                            }
                        }
                        LastModifier::Horn if find_horn_or_breve_target(&slots, true).is_none() => {
                            clear_all_horns(&mut slots);
                            esc_w = true;
                            any_escaped = true;
                            literal_tail.push(ch);
                            sync_transform_flag(&slots, tone, &mut has_transform);
                            last_mod = LastModifier::None;
                            continue;
                        }
                        _ => {}
                    }

                    if let Some(target) = find_horn_or_breve_target(&slots, true) {
                        apply_mark_target(&mut slots, target, &mut last_mod);
                        has_transform = true;
                        continue;
                    } else if !has_nucleus_vowel(&slots) {
                        let mut u_slot = LetterSlot::new(if ch.is_ascii_uppercase() { 'U' } else { 'u' });
                        u_slot.mark = VowelMark::Horn;
                        u_slot.explicit_horn = true;
                        slots.push(u_slot);
                        has_transform = true;
                        last_mod = LastModifier::StandaloneW(ch);
                        continue;
                    }
                }

                // 4. Thanh điệu Telex (`s, f, r, x, j`) và xóa thanh (`z`)
                if let Some(mapped) = telex_tone(lower) {
                    if has_nucleus_vowel(&slots) && !esc_tone {
                        if tone == mapped {
                            tone = Tone::None;
                            esc_tone = true;
                            any_escaped = true;
                            literal_tail.push(ch);
                            sync_transform_flag(&slots, tone, &mut has_transform);
                            last_mod = LastModifier::None;
                        } else {
                            tone = mapped;
                            has_transform = true;
                            last_mod = LastModifier::Tone(mapped);
                        }
                        continue;
                    }
                } else if lower == 'z' && has_nucleus_vowel(&slots) {
                    if tone != Tone::None {
                        tone = Tone::None;
                        cleared_tone = true;
                        sync_transform_flag(&slots, tone, &mut has_transform);
                        last_mod = LastModifier::ClearTone;
                        continue;
                    } else if last_mod == LastModifier::ClearTone {
                        cleared_tone = false;
                        any_escaped = true;
                        literal_tail.push(ch);
                        last_mod = LastModifier::None;
                        continue;
                    }
                }

                slots.push(LetterSlot::new(ch));
                last_mod = LastModifier::None;
            }

            InputMethod::Vni => {
                if ch.is_ascii_alphabetic() {
                    slots.push(LetterSlot::new(ch));
                    last_mod = LastModifier::None;
                    continue;
                }
                match ch {
                    '1'..='5' => {
                        let mapped = match ch {
                            '1' => Tone::Acute,
                            '2' => Tone::Grave,
                            '3' => Tone::Hook,
                            '4' => Tone::Tilde,
                            _ => Tone::Dot,
                        };
                        if has_nucleus_vowel(&slots) && !esc_tone {
                            if tone == mapped {
                                tone = Tone::None;
                                esc_tone = true;
                                any_escaped = true;
                                literal_tail.push(ch);
                                sync_transform_flag(&slots, tone, &mut has_transform);
                                last_mod = LastModifier::None;
                            } else {
                                tone = mapped;
                                has_transform = true;
                                last_mod = LastModifier::Tone(mapped);
                            }
                        } else {
                            literal_tail.push(ch);
                            last_mod = LastModifier::None;
                        }
                    }
                    '0' => {
                        if tone != Tone::None && has_nucleus_vowel(&slots) {
                            tone = Tone::None;
                            cleared_tone = true;
                            sync_transform_flag(&slots, tone, &mut has_transform);
                            last_mod = LastModifier::ClearTone;
                        } else {
                            literal_tail.push(ch);
                            last_mod = LastModifier::None;
                        }
                    }
                    '6' => {
                        if !esc_circ {
                            if let LastModifier::Circumflex(base) = last_mod {
                                if let Some(pos) = find_marked_vowel(&slots, base, VowelMark::Circumflex) {
                                    slots[pos].mark = VowelMark::None;
                                    esc_circ = true;
                                    any_escaped = true;
                                    literal_tail.push(ch);
                                    sync_transform_flag(&slots, tone, &mut has_transform);
                                    last_mod = LastModifier::None;
                                    continue;
                                }
                            }
                            if let Some(pos) = find_circumflex_target(&slots, None) {
                                let base = slots[pos].base;
                                slots[pos].mark = VowelMark::Circumflex;
                                has_transform = true;
                                last_mod = LastModifier::Circumflex(base);
                                continue;
                            }
                        }
                        literal_tail.push(ch);
                        last_mod = LastModifier::None;
                    }
                    '7' => {
                        if !esc_w {
                            if last_mod == LastModifier::Horn
                                && find_horn_or_breve_target(&slots, false).is_none()
                            {
                                clear_all_horns(&mut slots);
                                esc_w = true;
                                any_escaped = true;
                                literal_tail.push(ch);
                                sync_transform_flag(&slots, tone, &mut has_transform);
                                last_mod = LastModifier::None;
                                continue;
                            }
                            if let Some(target) = find_horn_or_breve_target(&slots, false) {
                                apply_mark_target(&mut slots, target, &mut last_mod);
                                has_transform = true;
                                continue;
                            }
                        }
                        literal_tail.push(ch);
                        last_mod = LastModifier::None;
                    }
                    '8' => {
                        if !esc_w {
                            if last_mod == LastModifier::Breve {
                                if let Some(pos) = find_marked_vowel(&slots, 'a', VowelMark::Breve) {
                                    slots[pos].mark = VowelMark::None;
                                    esc_w = true;
                                    any_escaped = true;
                                    literal_tail.push(ch);
                                    sync_transform_flag(&slots, tone, &mut has_transform);
                                    last_mod = LastModifier::None;
                                    continue;
                                }
                            }
                            if let Some(pos) = find_breve_a_target(&slots) {
                                slots[pos].mark = VowelMark::Breve;
                                has_transform = true;
                                last_mod = LastModifier::Breve;
                                continue;
                            }
                        }
                        literal_tail.push(ch);
                        last_mod = LastModifier::None;
                    }
                    '9' => {
                        if !slots.is_empty() && slots[0].base == 'd' && !esc_d {
                            if slots[0].d_stroke {
                                slots[0].d_stroke = false;
                                esc_d = true;
                                any_escaped = true;
                                literal_tail.push(ch);
                                sync_transform_flag(&slots, tone, &mut has_transform);
                                last_mod = LastModifier::None;
                            } else {
                                slots[0].d_stroke = true;
                                has_transform = true;
                                last_mod = LastModifier::StrokeD;
                            }
                        } else {
                            literal_tail.push(ch);
                            last_mod = LastModifier::None;
                        }
                    }
                    _ => {
                        literal_tail.push(ch);
                        last_mod = LastModifier::None;
                    }
                }
            }
        }
    }

    // Chỉ cho phép từ điển tiếng Anh ghi đè ngay ở nhánh thoát dấu (`any_escaped == true`,
    // ví dụ `password`, `passport`, `offline`) để tuyệt đối không làm hỏng các âm tiết tiếng Việt
    // có dấu mũ hợp lệ như `theem` -> `thêm`, `treen` -> `trên`, `been` -> `bên`, `soong` -> `sông`.
    if method == InputMethod::Telex && any_escaped && is_english_word(&raw_string) {
        return EvalResult {
            rendered: raw_string,
            parsed: None,
            should_bypass: true,
        };
    }

    if esc_tone_before_vowel {
        return EvalResult {
            rendered: raw_string,
            parsed: None,
            should_bypass: true,
        };
    }

    if any_escaped && !literal_tail.is_empty() {
        if esc_d && slots.len() == 1 && slots[0].base == 'd' {
            let mut out = render_plain_slots(&slots);
            out.extend(literal_tail);
            return EvalResult {
                rendered: out,
                parsed: None,
                should_bypass: false,
            };
        }
        if let Some(parsed) = split_syllable(&slots, tone) {
            if is_valid_vietnamese_syllable(&parsed) {
                let mut out = render_syllable(&parsed, tone_style);
                out.extend(literal_tail);
                return EvalResult {
                    rendered: out,
                    parsed: Some(parsed),
                    should_bypass: false,
                };
            }
        }
        return EvalResult {
            rendered: raw_string,
            parsed: None,
            should_bypass: true,
        };
    }

    if !literal_tail.is_empty() {
        if !has_transform {
            let mut out = render_plain_slots(&slots);
            out.extend(literal_tail);
            return EvalResult {
                rendered: out,
                parsed: None,
                should_bypass: false,
            };
        }
        return EvalResult {
            rendered: raw_string,
            parsed: None,
            should_bypass: true,
        };
    }

    if !has_transform && cleared_tone {
        if let Some(parsed) = split_syllable(&slots, tone) {
            if is_valid_vietnamese_syllable(&parsed) {
                return EvalResult {
                    rendered: render_syllable(&parsed, tone_style),
                    parsed: Some(parsed),
                    should_bypass: false,
                };
            }
        }
        return EvalResult {
            rendered: raw_string,
            parsed: None,
            should_bypass: true,
        };
    }

    if !has_transform {
        let out = if any_escaped { render_plain_slots(&slots) } else { raw_string };
        let parsed = split_syllable(&slots, tone);
        let should_bypass = method == InputMethod::Telex
            && !any_escaped
            && parsed
                .as_ref()
                .is_none_or(|p| has_definitive_non_vn_final(&p.end_slots));
        return EvalResult {
            rendered: out,
            parsed,
            should_bypass,
        };
    }

    if method == InputMethod::Telex && is_english_st_pattern(raw_keys, &slots, tone) {
        return EvalResult {
            rendered: raw_string,
            parsed: None,
            should_bypass: true,
        };
    }

    if let Some(parsed) = split_syllable(&slots, tone) {
        if is_valid_vietnamese_syllable(&parsed) {
            return EvalResult {
                rendered: render_syllable(&parsed, tone_style),
                parsed: Some(parsed),
                should_bypass: false,
            };
        }
        let should_bypass = method == InputMethod::Telex
            && (has_definitive_non_vn_final(&parsed.end_slots) || is_english_word(&raw_string));
        return EvalResult {
            rendered: raw_string,
            parsed: None,
            should_bypass,
        };
    }

    EvalResult {
        rendered: raw_string,
        parsed: None,
        should_bypass: method == InputMethod::Telex,
    }
}

/// Kiểm tra cụm phụ âm cuối có chứa ký tự chắc chắn không thể tồn tại ở cuối âm tiết tiếng Việt
/// (ví dụ `h` đứng đơn lẻ trong `dash`/`push`/`hash`, hoặc `b, f, j, l, q, r, s, v, w, x, z`).
fn has_definitive_non_vn_final(end_slots: &[LetterSlot]) -> bool {
    for (i, slot) in end_slots.iter().enumerate() {
        match slot.base {
            'b' | 'f' | 'j' | 'l' | 'q' | 'r' | 's' | 'v' | 'w' | 'x' | 'z' => return true,
            'h' if i == 0 || !matches!(end_slots[i - 1].base, 'c' | 'n') => return true,
            _ => {}
        }
    }
    false
}

#[inline]
fn telex_tone(lower: char) -> Option<Tone> {
    match lower {
        's' => Some(Tone::Acute),
        'f' => Some(Tone::Grave),
        'r' => Some(Tone::Hook),
        'x' => Some(Tone::Tilde),
        'j' => Some(Tone::Dot),
        _ => None,
    }
}

fn is_english_st_pattern(raw_keys: &[char], slots: &[LetterSlot], tone: Tone) -> bool {
    let n = raw_keys.len();
    if tone != Tone::Acute
        || n < 3
        || !matches!(raw_keys[n - 2], 's' | 'S')
        || !matches!(raw_keys[n - 1], 't' | 'T')
        || slots.iter().any(|s| s.d_stroke || s.mark != VowelMark::None)
    {
        return false;
    }
    split_syllable(slots, tone)
        .map(|p| p.vowel_slots.len() == 1 && p.consonant_end_lower() == "t")
        .unwrap_or(false)
}

#[inline]
fn is_qu_medial(slots: &[LetterSlot], idx: usize) -> bool {
    idx == 1 && slots.len() >= 2 && slots[0].base == 'q' && slots[1].base == 'u'
}

#[inline]
fn has_nucleus_vowel(slots: &[LetterSlot]) -> bool {
    slots.iter().enumerate().any(|(idx, s)| s.is_vowel() && !is_qu_medial(slots, idx))
}

fn sync_transform_flag(slots: &[LetterSlot], tone: Tone, flag: &mut bool) {
    *flag = tone != Tone::None || slots.iter().any(|s| s.d_stroke || s.mark != VowelMark::None);
}

fn clear_all_horns(slots: &mut [LetterSlot]) {
    for idx in 0..slots.len() {
        if !is_qu_medial(slots, idx) && slots[idx].mark == VowelMark::Horn {
            slots[idx].mark = VowelMark::None;
            slots[idx].explicit_horn = false;
        }
    }
}

fn apply_mark_target(slots: &mut [LetterSlot], target: MarkTarget, last_mod: &mut LastModifier) {
    match target {
        MarkTarget::Breve(idx) => {
            slots[idx].mark = VowelMark::Breve;
            *last_mod = LastModifier::Breve;
        }
        MarkTarget::HornSingle(idx) => {
            slots[idx].mark = VowelMark::Horn;
            if slots[idx].base == 'u' {
                slots[idx].explicit_horn = true;
            }
            *last_mod = LastModifier::Horn;
        }
        MarkTarget::HornUo(o_idx) => {
            slots[o_idx].mark = VowelMark::Horn;
            *last_mod = LastModifier::Horn;
        }
    }
}

fn render_plain_slots(slots: &[LetterSlot]) -> String {
    let mut out = String::with_capacity(slots.len() * 2);
    for s in slots {
        if s.is_vowel() {
            out.push(compose_vowel(s.base, s.mark, Tone::None, s.upper));
        } else {
            out.push(compose_consonant(s));
        }
    }
    out
}

fn find_marked_vowel(slots: &[LetterSlot], base: char, mark: VowelMark) -> Option<usize> {
    slots
        .iter()
        .enumerate()
        .rev()
        .find(|&(idx, s)| !is_qu_medial(slots, idx) && s.base == base && s.mark == mark)
        .map(|(idx, _)| idx)
}

fn find_breve_a_target(slots: &[LetterSlot]) -> Option<usize> {
    slots
        .iter()
        .enumerate()
        .rev()
        .find(|&(idx, s)| !is_qu_medial(slots, idx) && s.base == 'a' && s.mark != VowelMark::Breve)
        .map(|(idx, _)| idx)
}

fn find_circumflex_target(slots: &[LetterSlot], specific_base: Option<char>) -> Option<usize> {
    for (idx, s) in slots.iter().enumerate().rev() {
        if is_qu_medial(slots, idx) || s.mark == VowelMark::Circumflex {
            continue;
        }
        let base_ok = match specific_base {
            Some(b) => s.base == b,
            None => matches!(s.base, 'a' | 'e' | 'o'),
        };
        if base_ok {
            let trailing_valid = slots[idx + 1..]
                .iter()
                .all(|t| t.is_vowel() || matches!(t.base, 'c' | 'g' | 'h' | 'k' | 'm' | 'n' | 'p' | 't'));
            if trailing_valid {
                return Some(idx);
            }
        }
    }
    None
}

fn find_horn_or_breve_target(slots: &[LetterSlot], allow_breve_a: bool) -> Option<MarkTarget> {
    let vowels: Vec<usize> = slots
        .iter()
        .enumerate()
        .filter(|&(idx, s)| s.is_vowel() && !is_qu_medial(slots, idx))
        .map(|(idx, _)| idx)
        .collect();

    if vowels.is_empty() {
        return None;
    }

    if vowels.len() >= 2 {
        let (i0, i1) = (vowels[0], vowels[1]);
        if slots[i0].base == 'u' && slots[i1].base == 'o' {
            return (slots[i1].mark != VowelMark::Horn).then_some(MarkTarget::HornUo(i1));
        }
        if allow_breve_a && slots[i0].base == 'o' && slots[i1].base == 'a' {
            return (slots[i1].mark != VowelMark::Breve).then_some(MarkTarget::Breve(i1));
        }
        if slots[i0].base == 'u' && slots[i1].base == 'a' {
            let has_final = vowels.last().copied().unwrap_or(0) + 1 < slots.len();
            if !has_final || !allow_breve_a {
                return (slots[i0].mark != VowelMark::Horn).then_some(MarkTarget::HornSingle(i0));
            }
        }
        if slots[i0].base == 'u' && matches!(slots[i1].base, 'u' | 'i') {
            return (slots[i0].mark != VowelMark::Horn).then_some(MarkTarget::HornSingle(i0));
        }
        if slots[i0].base == 'o' && slots[i1].base == 'i' {
            return (slots[i0].mark != VowelMark::Horn).then_some(MarkTarget::HornSingle(i0));
        }
    }

    for &idx in vowels.iter().rev() {
        match slots[idx].base {
            'a' if allow_breve_a && slots[idx].mark != VowelMark::Breve => {
                return Some(MarkTarget::Breve(idx));
            }
            'o' | 'u' if slots[idx].mark != VowelMark::Horn => {
                return Some(MarkTarget::HornSingle(idx));
            }
            _ => {}
        }
    }
    None
}
