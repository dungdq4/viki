/// Thanh điệu tiếng Việt (6 thanh).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    None = 0, // Ngang
    Acute = 1, // Sắc (s / 1)
    Grave = 2, // Huyền (f / 2)
    Hook = 3,  // Hỏi (r / 3)
    Tilde = 4, // Ngã (x / 4)
    Dot = 5,   // Nặng (j / 5)
}

/// Dấu phụ trên nguyên âm tiếng Việt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VowelMark {
    #[default]
    None,
    Circumflex, // Mũ (^): â, ê, ô
    Breve,      // Trăng (˘): ă
    Horn,       // Móc (ʼ): ơ, ư
}

/// Quy tắc đặt dấu thanh tiếng Việt trên cụm `oa, oe, uy` ở âm tiết mở.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToneStyle {
    /// Kiểu cũ (truyền thống UniKey): `oà`, `oá`, `oẻ`, `uỷ`, `uý`, `hoà`, `thuỷ`.
    #[default]
    Old,
    /// Kiểu mới (hiện đại): `òa`, `óa`, `ỏe`, `ủy`, `úy`, `hòa`, `thủy`.
    New,
}

/// Một đơn vị chữ cái đã phân tích trong âm tiết.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LetterSlot {
    pub base: char,
    pub upper: bool,
    pub mark: VowelMark,
    pub d_stroke: bool,
    pub explicit_horn: bool,
}

impl LetterSlot {
    #[inline]
    pub fn new(ch: char) -> Self {
        Self {
            base: ch.to_ascii_lowercase(),
            upper: ch.is_ascii_uppercase(),
            mark: VowelMark::None,
            d_stroke: false,
            explicit_horn: false,
        }
    }

    #[inline]
    pub fn is_vowel(&self) -> bool {
        matches!(self.base, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
    }

    #[inline]
    pub fn canonical_char(&self) -> char {
        if self.base == 'd' && self.d_stroke {
            return 'đ';
        }
        compose_vowel(self.base, self.mark, Tone::None, false)
    }
}

/// Cấu trúc âm tiết tiếng Việt sau khi tách thành 3 thành phần: phụ âm đầu, cụm nguyên âm, phụ âm cuối.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSyllable {
    pub start_slots: Vec<LetterSlot>,
    pub vowel_slots: Vec<LetterSlot>,
    pub end_slots: Vec<LetterSlot>,
    pub tone: Tone,
}

impl ParsedSyllable {
    pub fn consonant_start_lower(&self) -> String {
        self.start_slots.iter().map(LetterSlot::canonical_char).collect()
    }

    pub fn vowel_cluster_lower(&self) -> String {
        self.vowel_slots.iter().map(LetterSlot::canonical_char).collect()
    }

    pub fn consonant_end_lower(&self) -> String {
        self.end_slots.iter().map(LetterSlot::canonical_char).collect()
    }
}

/// Bảng tra cứu Unicode dựng sẵn (NFC) duy nhất cho 12 nguyên âm × 6 thanh điệu (thường & hoa).
const VOWEL_NFC_TABLE: &[(char, VowelMark, [char; 6], [char; 6])] = &[
    ('a', VowelMark::None, ['a', 'á', 'à', 'ả', 'ã', 'ạ'], ['A', 'Á', 'À', 'Ả', 'Ã', 'Ạ']),
    ('a', VowelMark::Breve, ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'], ['Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ']),
    ('a', VowelMark::Circumflex, ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'], ['Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ']),
    ('e', VowelMark::None, ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'], ['E', 'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ']),
    ('e', VowelMark::Circumflex, ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'], ['Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ']),
    ('i', VowelMark::None, ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'], ['I', 'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị']),
    ('o', VowelMark::None, ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'], ['O', 'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ']),
    ('o', VowelMark::Circumflex, ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'], ['Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ']),
    ('o', VowelMark::Horn, ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'], ['Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ']),
    ('u', VowelMark::None, ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'], ['U', 'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ']),
    ('u', VowelMark::Horn, ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'], ['Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự']),
    ('y', VowelMark::None, ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'], ['Y', 'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ']),
];

const ALL_TONES: [Tone; 6] = [
    Tone::None,
    Tone::Acute,
    Tone::Grave,
    Tone::Hook,
    Tone::Tilde,
    Tone::Dot,
];

/// Dựng ký tự nguyên âm Unicode NFC.
#[inline]
pub fn compose_vowel(base: char, mark: VowelMark, tone: Tone, upper: bool) -> char {
    let idx = tone as usize;
    for &(b, m, ref lower_tbl, ref upper_tbl) in VOWEL_NFC_TABLE {
        if b == base && m == mark {
            return if upper { upper_tbl[idx] } else { lower_tbl[idx] };
        }
    }
    for &(b, m, ref lower_tbl, ref upper_tbl) in VOWEL_NFC_TABLE {
        if b == base && m == VowelMark::None {
            return if upper { upper_tbl[idx] } else { lower_tbl[idx] };
        }
    }
    if upper { base.to_ascii_uppercase() } else { base }
}

#[inline]
pub fn compose_consonant(slot: &LetterSlot) -> char {
    if slot.base == 'd' && slot.d_stroke {
        if slot.upper { 'Đ' } else { 'đ' }
    } else if slot.upper {
        slot.base.to_ascii_uppercase()
    } else {
        slot.base
    }
}

/// Phân rã ngược một ký tự Unicode NFC tiếng Việt thành `(LetterSlot, Tone)` phục vụ `Backspace`.
pub fn decompose_char(ch: char) -> Option<(LetterSlot, Tone)> {
    if ch == 'đ' || ch == 'Đ' {
        let mut slot = LetterSlot::new('d');
        slot.upper = ch == 'Đ';
        slot.d_stroke = true;
        return Some((slot, Tone::None));
    }
    if ch.is_ascii_alphabetic() {
        return Some((LetterSlot::new(ch), Tone::None));
    }
    for &(base, mark, ref lower_tbl, ref upper_tbl) in VOWEL_NFC_TABLE {
        for (idx, &c) in lower_tbl.iter().enumerate() {
            if c == ch {
                return Some((
                    LetterSlot {
                        base,
                        upper: false,
                        mark,
                        d_stroke: false,
                        explicit_horn: mark == VowelMark::Horn && base == 'u',
                    },
                    ALL_TONES[idx],
                ));
            }
        }
        for (idx, &c) in upper_tbl.iter().enumerate() {
            if c == ch {
                return Some((
                    LetterSlot {
                        base,
                        upper: true,
                        mark,
                        d_stroke: false,
                        explicit_horn: mark == VowelMark::Horn && base == 'u',
                    },
                    ALL_TONES[idx],
                ));
            }
        }
    }
    None
}

/// Tách danh sách `LetterSlot` thành `(consonant_start, vowel_cluster, consonant_end)`.
/// Trả về `None` nếu có hơn 1 cụm nguyên âm rời nhau (từ đa âm tiết tiếng nước ngoài).
pub fn split_syllable(slots: &[LetterSlot], tone: Tone) -> Option<ParsedSyllable> {
    if slots.is_empty() {
        return Some(ParsedSyllable {
            start_slots: Vec::new(),
            vowel_slots: Vec::new(),
            end_slots: Vec::new(),
            tone,
        });
    }

    let len = slots.len();
    let mut idx = 0;

    if slots[0].base == 'q' && len >= 2 && slots[1].base == 'u' && slots[1].mark == VowelMark::None {
        // `u` sau `q` luôn thuộc phụ âm đầu `qu` (`quả`, `quý`, `quơ`, `quốc`).
        idx = 2;
    } else if slots[0].base == 'g'
        && len >= 3
        && slots[1].base == 'i'
        && slots[1].mark == VowelMark::None
        && slots[2].is_vowel()
    {
        // `gi` + nguyên âm (`già`, `giữa`, `giường`) -> phụ âm đầu `gi`; ngược lại (`gì`, `gìn`) -> `g` + `i`.
        idx = 2;
    } else {
        while idx < len && !slots[idx].is_vowel() {
            idx += 1;
        }
    }

    let start_slots = slots[..idx].to_vec();
    let vowel_start = idx;
    while idx < len && slots[idx].is_vowel() {
        idx += 1;
    }
    let mut vowel_slots = slots[vowel_start..idx].to_vec();

    let end_start = idx;
    while idx < len {
        if slots[idx].is_vowel() {
            return None;
        }
        idx += 1;
    }
    let end_slots = slots[end_start..].to_vec();

    normalize_uo_cluster(&start_slots, &mut vowel_slots, &end_slots);

    Some(ParsedSyllable {
        start_slots,
        vowel_slots,
        end_slots,
        tone,
    })
}

/// Chuẩn hóa dấu móc trên cụm `uo`: giữ `uơ` cho âm tiết mở `huơ, khuơ, thuở`; còn lại đồng bộ thành `ươ`.
fn normalize_uo_cluster(
    start_slots: &[LetterSlot],
    vowel_slots: &mut [LetterSlot],
    end_slots: &[LetterSlot],
) {
    if vowel_slots.len() >= 2 && vowel_slots[0].base == 'u' && vowel_slots[1].base == 'o' {
        let u_horned = vowel_slots[0].mark == VowelMark::Horn;
        let o_horned = vowel_slots[1].mark == VowelMark::Horn;
        if u_horned || o_horned {
            let start_str: String = start_slots.iter().map(LetterSlot::canonical_char).collect();
            let is_open_huo = vowel_slots.len() == 2
                && end_slots.is_empty()
                && matches!(start_str.as_str(), "h" | "kh" | "th")
                && !vowel_slots[0].explicit_horn;

            if is_open_huo {
                vowel_slots[0].mark = VowelMark::None;
                vowel_slots[1].mark = VowelMark::Horn;
            } else if o_horned || vowel_slots.len() == 3 || !end_slots.is_empty() {
                vowel_slots[0].mark = VowelMark::Horn;
                vowel_slots[1].mark = VowelMark::Horn;
            }
        }
    }
}

/// Kiểm tra cấu trúc âm tiết tiếng Việt hợp lệ để tránh làm biến dạng từ tiếng Anh.
pub fn is_valid_vietnamese_syllable(parsed: &ParsedSyllable) -> bool {
    let start = parsed.consonant_start_lower();
    let vowels = parsed.vowel_cluster_lower();
    let end = parsed.consonant_end_lower();

    const VALID_INITIALS: &[&str] = &[
        "", "b", "c", "ch", "d", "đ", "g", "gh", "gi", "h", "k", "kh", "l", "m", "n", "ng",
        "ngh", "nh", "p", "ph", "q", "qu", "r", "s", "t", "th", "tr", "v", "x",
    ];
    if !VALID_INITIALS.contains(&start.as_str()) {
        return false;
    }

    if vowels.is_empty() {
        return parsed.tone == Tone::None && end.is_empty();
    }
    if start == "q" {
        return false;
    }

    let first_vowel = parsed.vowel_slots[0].base;
    if matches!(start.as_str(), "gh" | "ngh") && !matches!(first_vowel, 'e' | 'i') {
        return false;
    }
    if start == "c" && matches!(first_vowel, 'e' | 'i' | 'y') {
        return false;
    }

    const VALID_FINALS: &[&str] = &["", "c", "ch", "k", "m", "n", "ng", "nh", "p", "t"];
    if !VALID_FINALS.contains(&end.as_str()) || (end == "k" && vowels != "ă") {
        return false;
    }

    // Phụ âm cuối tắc vô thanh (`c, ch, k, p, t`) không đi với thanh Huyền, Hỏi, Ngã.
    if matches!(end.as_str(), "c" | "ch" | "k" | "p" | "t")
        && matches!(parsed.tone, Tone::Grave | Tone::Hook | Tone::Tilde)
    {
        return false;
    }

    if end.is_empty() {
        const VALID_OPEN: &[&str] = &[
            "a", "ă", "â", "e", "ê", "i", "o", "ô", "ơ", "u", "ư", "y",
            "ai", "ao", "au", "âu", "ay", "ây", "eo", "êu", "ia", "iê", "iu", "oa", "oă", "oe",
            "oi", "ôi", "ơi", "ua", "uâ", "uê", "ui", "uô", "uơ", "ưa", "ưi", "ươ", "ưu", "uy",
            "yê", "iêu", "yêu", "oai", "oay", "oeo", "uây", "uôi", "ươi", "ươu", "uya", "uyu",
            "ie", "uo", "uye",
        ];
        if !VALID_OPEN.contains(&vowels.as_str()) {
            return false;
        }
        if vowels == "uơ" && !matches!(start.as_str(), "h" | "kh" | "th") {
            return false;
        }
        if matches!(vowels.as_str(), "ie" | "uo" | "uye") && parsed.tone != Tone::None {
            return false;
        }
        true
    } else {
        match vowels.as_str() {
            "a" | "e" | "ê" | "i" | "o" | "ô" | "ơ" | "u" | "ư" => true,
            "ă" => matches!(end.as_str(), "c" | "k" | "m" | "n" | "ng" | "p" | "t"),
            "â" | "iê" | "uô" | "ươ" | "oă" => {
                matches!(end.as_str(), "c" | "m" | "n" | "ng" | "p" | "t")
            }
            "y" => start == "qu" && matches!(end.as_str(), "ch" | "n" | "nh" | "p" | "t"),
            "yê" => matches!(end.as_str(), "m" | "n" | "ng" | "t"),
            "oa" => matches!(end.as_str(), "c" | "ch" | "m" | "n" | "ng" | "nh" | "p" | "t"),
            "oe" => matches!(end.as_str(), "m" | "n" | "p" | "t"),
            "uâ" => matches!(end.as_str(), "n" | "ng" | "t"),
            "uê" => matches!(end.as_str(), "ch" | "nh"),
            "uy" => matches!(end.as_str(), "ch" | "n" | "nh" | "p" | "t"),
            "uyê" => matches!(end.as_str(), "n" | "t"),
            "oo" => matches!(end.as_str(), "c" | "ng"),
            "ie" | "uo" | "uye" if parsed.tone == Tone::None => true,
            _ => false,
        }
    }
}

/// Xác định chỉ số nguyên âm (trong `vowel_slots`) nhận dấu thanh điệu theo kiểu cũ hoặc kiểu mới.
pub fn find_tone_position(parsed: &ParsedSyllable, style: ToneStyle) -> Option<usize> {
    let v = &parsed.vowel_slots;
    if v.is_empty() {
        return None;
    }
    if v.len() == 1 {
        return Some(0);
    }

    let mut marked = [0usize; 3];
    let mut count = 0usize;
    for (i, slot) in v.iter().enumerate() {
        if slot.mark != VowelMark::None && count < 3 {
            marked[count] = i;
            count += 1;
        }
    }
    if count == 1 {
        return Some(marked[0]);
    }
    if count >= 2 {
        for &idx in &marked[..count] {
            if v[idx].base == 'o' && v[idx].mark == VowelMark::Horn {
                return Some(idx);
            }
        }
        return Some(marked[count - 1]);
    }

    if v.len() == 3 || !parsed.end_slots.is_empty() {
        return Some(1);
    }

    if matches!((v[0].base, v[1].base), ('o', 'a') | ('o', 'e') | ('u', 'y')) {
        return match style {
            ToneStyle::Old => Some(1), // oà, oá, uỷ
            ToneStyle::New => Some(0), // òa, óa, ủy
        };
    }

    Some(0)
}

/// Kết xuất `ParsedSyllable` thành chuỗi Unicode NFC.
pub fn render_syllable(parsed: &ParsedSyllable, style: ToneStyle) -> String {
    let mut out = String::with_capacity(
        (parsed.start_slots.len() + parsed.vowel_slots.len() + parsed.end_slots.len()) * 2,
    );
    for slot in &parsed.start_slots {
        out.push(compose_consonant(slot));
    }
    let tone_pos = if parsed.tone != Tone::None {
        find_tone_position(parsed, style)
    } else {
        None
    };
    for (i, slot) in parsed.vowel_slots.iter().enumerate() {
        let t = if tone_pos == Some(i) { parsed.tone } else { Tone::None };
        out.push(compose_vowel(slot.base, slot.mark, t, slot.upper));
    }
    for slot in &parsed.end_slots {
        out.push(compose_consonant(slot));
    }
    out
}
