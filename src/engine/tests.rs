use super::{
    Engine, EngineAction, InputMethod, MacroContext, MacroTable, ShortcutHint, Tone, ToneStyle,
    VowelMark,
};

/// Mô phỏng trình soạn thảo Windows nhận sự kiện `PassThrough` / `Replace` (kể cả `\x08` Backspace).
fn simulate_editor(seq: &str, method: InputMethod, style: ToneStyle) -> String {
    let mut engine = Engine::new();
    let mut screen = String::new();

    for ch in seq.chars() {
        let action = if ch == '\x08' {
            engine.on_backspace(method, style)
        } else {
            engine.feed_key(ch, method, style)
        };

        match action {
            EngineAction::PassThrough => {
                if ch == '\x08' {
                    screen.pop();
                } else {
                    screen.push(ch);
                }
            }
            EngineAction::Replace { backspaces, text } => {
                for _ in 0..backspaces {
                    screen.pop();
                }
                screen.push_str(&text);
            }
        }

        if !engine.is_empty() {
            assert!(
                screen.ends_with(engine.displayed()),
                "Màn hình `{screen}` lệch với bộ đệm `{}` tại phím `{ch}`",
                engine.displayed()
            );
        }
    }
    screen
}

fn telex_old(seq: &str) -> String {
    simulate_editor(seq, InputMethod::Telex, ToneStyle::Old)
}

fn telex_new(seq: &str) -> String {
    simulate_editor(seq, InputMethod::Telex, ToneStyle::New)
}

fn vni_old(seq: &str) -> String {
    simulate_editor(seq, InputMethod::Vni, ToneStyle::Old)
}

#[test]
fn test_01_telex_free_order_tieengs() {
    assert_eq!(telex_old("tieengs"), "tiếng");
    assert_eq!(telex_old("tiengse"), "tiếng");
}

#[test]
fn test_02_telex_free_order_nguoiwf() {
    assert_eq!(telex_old("nguoiwf"), "người");
    assert_eq!(telex_old("nguowif"), "người");
    assert_eq!(telex_old("nguwowif"), "người");
}

#[test]
fn test_03_telex_full_sentence_with_punctuation() {
    assert_eq!(
        telex_old("Xin chaof Vieetj Nam, tooi yeeu tieengs Vieetj!"),
        "Xin chào Việt Nam, tôi yêu tiếng Việt!"
    );
}

#[test]
fn test_04_telex_breve_and_circumflex_combinations() {
    assert_eq!(telex_old("hoawcj"), "hoặc");
    assert_eq!(telex_old("xoawns"), "xoắn");
    assert_eq!(telex_old("tuaanf"), "tuần");
    assert_eq!(telex_old("khuaay"), "khuây");
}

#[test]
fn test_05_telex_standalone_w_shorthand() {
    assert_eq!(telex_old("w"), "ư");
    assert_eq!(telex_old("nhwng"), "nhưng");
    assert_eq!(telex_old("thws"), "thứ");
}

#[test]
fn test_06_vni_basic_and_free_order() {
    assert_eq!(vni_old("tie6ng1"), "tiếng");
    assert_eq!(vni_old("tieng61"), "tiếng");
    assert_eq!(vni_old("Vie6t5 Nam"), "Việt Nam");
}

#[test]
fn test_07_vni_horn_breve_and_stroke_d() {
    assert_eq!(vni_old("ngu7o7i2"), "người");
    assert_eq!(vni_old("nguoi72"), "người");
    assert_eq!(vni_old("d9a8k1 la8k1"), "đắk lắk");
    assert_eq!(vni_old("hoa8c5"), "hoặc");
}

#[test]
fn test_08_vni_pure_numbers_and_alphanumeric_tokens() {
    assert_eq!(vni_old("2026"), "2026");
    assert_eq!(vni_old("mp3"), "mp3");
}

#[test]
fn test_09_tone_placement_old_style() {
    assert_eq!(telex_old("oaf"), "oà");
    assert_eq!(telex_old("oas"), "oá");
    assert_eq!(telex_old("uyr"), "uỷ");
    assert_eq!(telex_old("hoaf"), "hoà");
    assert_eq!(telex_old("khoer"), "khoẻ");
    assert_eq!(telex_old("thuyr"), "thuỷ");
}

#[test]
fn test_10_tone_placement_new_style() {
    assert_eq!(telex_new("oaf"), "òa");
    assert_eq!(telex_new("oas"), "óa");
    assert_eq!(telex_new("uyr"), "ủy");
    assert_eq!(telex_new("uys"), "úy");
    assert_eq!(telex_new("hoaf"), "hòa");
    assert_eq!(telex_new("khoer"), "khỏe");
    assert_eq!(telex_new("thuyr"), "thủy");
}

#[test]
fn test_11_tone_placement_closed_syllables_and_triphthongs() {
    assert_eq!(telex_old("toans"), "toán");
    assert_eq!(telex_new("toans"), "toán");
    assert_eq!(telex_new("khoets"), "khoét");
    assert_eq!(telex_new("suyts"), "suýt");
    assert_eq!(telex_old("ngoaif"), "ngoài");
    assert_eq!(telex_new("khuyur"), "khuỷu");
}

#[test]
fn test_12_telex_repeat_circumflex_undo() {
    assert_eq!(telex_old("aa"), "â");
    assert_eq!(telex_old("aaa"), "aa");
    assert_eq!(telex_old("eee"), "ee");
    assert_eq!(telex_old("xooong"), "xoong");
}

#[test]
fn test_13_telex_repeat_tone_undo() {
    assert_eq!(telex_old("as"), "á");
    assert_eq!(telex_old("ass"), "as");
    assert_eq!(telex_old("aff"), "af");
}

#[test]
fn test_14_telex_repeat_d_and_w_undo() {
    assert_eq!(telex_old("dd"), "đ");
    assert_eq!(telex_old("ddd"), "dd");
    assert_eq!(telex_old("aww"), "aw");
    assert_eq!(telex_old("uoww"), "uow");
    assert_eq!(telex_old("ww"), "w");
}

#[test]
fn test_15_vni_repeat_key_undo() {
    assert_eq!(vni_old("a66"), "a6");
    assert_eq!(vni_old("a11"), "a1");
    assert_eq!(vni_old("d99"), "d9");
    assert_eq!(vni_old("a88"), "a8");
}

#[test]
fn test_16_tone_override_and_clear_tone_z_0() {
    assert_eq!(telex_old("tasf"), "tà");
    assert_eq!(telex_old("tasz"), "ta");
    assert_eq!(vni_old("ta12"), "tà");
    assert_eq!(vni_old("ta10"), "ta");
}

#[test]
fn test_17_english_word_test_preserved() {
    assert_eq!(telex_old("test"), "test");
    assert_eq!(telex_old("tets"), "tét");
    assert_eq!(telex_old("teest"), "tết");
}

#[test]
fn test_18_english_word_issue_preserved() {
    assert_eq!(telex_old("issue"), "issue");
}

#[test]
fn test_19_english_word_windows_preserved() {
    assert_eq!(telex_old("windows"), "windows");
}

#[test]
fn test_20_english_programming_keywords_preserved() {
    for word in [
        "rust", "view", "new", "work", "world", "select", "delete", "offer", "error", "system",
        "function", "struct", "class", "string", "build", "left", "text", "port",
    ] {
        assert_eq!(telex_old(word), word, "Từ tiếng Anh `{word}` không được bị biến dạng");
    }
}

#[test]
fn test_21_cluster_dd_and_free_order_d() {
    assert_eq!(telex_old("ddi"), "đi");
    assert_eq!(telex_old("dangd"), "đang");
    assert_eq!(telex_old("dduowngf"), "đường");
}

#[test]
fn test_22_cluster_ngh() {
    assert_eq!(telex_old("nghiax"), "nghĩa");
    assert_eq!(telex_old("nghieeng"), "nghiêng");
    assert_eq!(telex_old("ngheof"), "nghèo");
}

#[test]
fn test_23_cluster_gi_disambiguation() {
    assert_eq!(telex_old("gif"), "gì");
    assert_eq!(telex_old("ginf"), "gìn");
    assert_eq!(telex_old("giaf"), "già");
    assert_eq!(telex_old("gifa"), "già");
    assert_eq!(telex_old("giuwax"), "giữa");
    assert_eq!(telex_old("giuowngf"), "giường");
}

#[test]
fn test_24_cluster_qu_disambiguation() {
    assert_eq!(telex_old("quar"), "quả");
    assert_eq!(telex_new("quar"), "quả");
    assert_eq!(telex_old("quys"), "quý");
    assert_eq!(telex_new("quys"), "quý");
    assert_eq!(telex_old("quoocs"), "quốc");
    assert_eq!(telex_old("quyeenf"), "quyền");
    assert_eq!(telex_old("quynhf"), "quỳnh");
}

#[test]
fn test_25_cluster_uo_horn_uow_vs_huo_thuo() {
    assert_eq!(telex_old("uow"), "ươ");
    assert_eq!(telex_old("uowcs"), "ước");
    assert_eq!(telex_old("ruouwj"), "rượu");
    assert_eq!(telex_old("huowu"), "hươu");
    assert_eq!(telex_old("huow"), "huơ");
    assert_eq!(telex_old("khuow"), "khuơ");
    assert_eq!(telex_old("thuowr"), "thuở");
    assert_eq!(vni_old("thuo73"), "thuở");
    assert_eq!(telex_old("thuowngr"), "thưởng");
    assert_eq!(telex_old("huowng"), "hương");
    assert_eq!(telex_old("quowr"), "quở");
}

#[test]
fn test_26_cluster_uu_and_ui_with_horn() {
    assert_eq!(telex_old("luuw"), "lưu");
    assert_eq!(telex_old("cuuws"), "cứu");
    assert_eq!(telex_old("guiwr"), "gửi");
    assert_eq!(telex_old("cuawr"), "cửa");
}

#[test]
fn test_27_case_preservation_upper_and_title() {
    assert_eq!(telex_old("TIEENGS VIEETJ"), "TIẾNG VIỆT");
    assert_eq!(telex_old("DDaawks Lawks"), "Đắk Lắk");
    assert_eq!(telex_old("UOWCS MOW"), "ƯỚC MƠ");
}

#[test]
fn test_28_backspace_editing_and_tone_repositioning() {
    assert_eq!(telex_old("tieengs\x08f"), "tiền");
    assert_eq!(telex_new("toans\x08"), "tóa");
}

#[test]
fn test_29_syllable_snapshot_structure() {
    let mut engine = Engine::new();
    for ch in "nghieengs".chars() {
        engine.feed_key(ch, InputMethod::Telex, ToneStyle::Old);
    }
    let snap = engine
        .snapshot(InputMethod::Telex, ToneStyle::Old)
        .expect("Phải trích xuất được snapshot cho âm tiết hợp lệ");
    assert_eq!(snap.consonant_start, "ngh");
    assert_eq!(snap.vowel_cluster, "iê");
    assert_eq!(snap.consonant_end, "ng");
    assert_eq!(snap.tone, Tone::Acute);
    assert_eq!(snap.marks, vec![VowelMark::None, VowelMark::Circumflex]);
}

#[test]
fn test_30_sub_millisecond_keystroke_latency() {
    let mut engine = Engine::new();
    let sample = "tieengs Vieetj nguoiwf thuowngr nghiax ";
    let iterations = 500;
    let total_keys = sample.chars().count() * iterations;

    let start = std::time::Instant::now();
    for _ in 0..iterations {
        for ch in sample.chars() {
            let _ = engine.feed_key(ch, InputMethod::Telex, ToneStyle::New);
        }
    }
    let avg_nanos = start.elapsed().as_nanos() / (total_keys as u128);
    assert!(avg_nanos < 1_000_000, "Độ trễ trung bình mỗi phím quá cao: {avg_nanos} ns");
}

fn simulate_editor_with_macros(
    seq: &str,
    vietnamese_enabled: bool,
    method: InputMethod,
    style: ToneStyle,
    macros: &MacroTable,
) -> String {
    let mut engine = Engine::new();
    let mut screen = String::new();

    for ch in seq.chars() {
        let action = if ch == '\x08' {
            if vietnamese_enabled {
                engine.on_backspace(method, style)
            } else {
                engine.on_backspace_raw()
            }
        } else {
            engine.feed_key_with_macros(ch, vietnamese_enabled, method, style, Some(macros))
        };

        match action {
            EngineAction::PassThrough => {
                if ch == '\x08' {
                    screen.pop();
                } else {
                    screen.push(ch);
                }
            }
            EngineAction::Replace { backspaces, text } => {
                for _ in 0..backspaces {
                    screen.pop();
                }
                screen.push_str(&text);
            }
        }
    }
    screen
}

#[test]
fn test_31_macro_expansion_basic_and_punctuation() {
    let macros = MacroTable::with_defaults();
    assert_eq!(
        simulate_editor_with_macros(
            "ko sao, dc ma! vn.",
            true,
            InputMethod::Telex,
            ToneStyle::Old,
            &macros
        ),
        "không sao, được ma! Việt Nam."
    );
}

#[test]
fn test_32_macro_smart_case_matching() {
    let macros = MacroTable::with_defaults();
    // Chữ thường -> mẫu gốc; Viết hoa chữ đầu -> Hoa đầu; IN HOA toàn bộ -> IN HOA toàn bộ
    assert_eq!(
        simulate_editor_with_macros("ko Ko KO ", true, InputMethod::Telex, ToneStyle::Old, &macros),
        "không Không KHÔNG "
    );
    assert_eq!(
        simulate_editor_with_macros("vn TPHCM ", true, InputMethod::Telex, ToneStyle::Old, &macros),
        "Việt Nam THÀNH PHỐ HỒ CHÍ MINH "
    );
}

#[test]
fn test_33_macro_with_vietnamese_diacritic_shortcut_ddc() {
    let macros = MacroTable::with_defaults();
    // Người dùng gõ `ddc` -> hiển thị `đc` -> bấm Space bung thành `được `, `DDC` -> `ĐƯỢC `
    assert_eq!(
        simulate_editor_with_macros("ddc DDC ", true, InputMethod::Telex, ToneStyle::Old, &macros),
        "được ĐƯỢC "
    );
}

#[test]
fn test_34_macro_in_english_mode_when_enabled() {
    let mut macros = MacroTable::with_defaults();
    macros.insert("btw", "by the way");
    // Chế độ tiếng Anh (`vietnamese_enabled = false`): không bỏ dấu `test`/`windows`, nhưng vẫn bung gõ tắt!
    assert_eq!(
        simulate_editor_with_macros(
            "btw, tieengs ko đổi dấu nhưng vn vẫn bung!",
            false,
            InputMethod::Telex,
            ToneStyle::Old,
            &macros
        ),
        "by the way, tieengs không đổi dấu nhưng Việt Nam vẫn bung!"
    );
}

#[test]
fn test_35_macro_fallback_when_telex_transformed_raw_shortcut() {
    let mut macros = MacroTable::new();
    macros.insert("tes", "testing");
    // Khi gõ `t-e-s`, Telex tạm biến thành `té` (2 ký tự trên màn hình); bấm Space vẫn khớp `tes` và xóa đúng 2 ký tự!
    assert_eq!(
        simulate_editor_with_macros("tes ", true, InputMethod::Telex, ToneStyle::Old, &macros),
        "testing "
    );
}

#[test]
fn test_36_macro_text_parse_and_serialize_roundtrip() {
    let mut table = MacroTable::new();
    assert!(table.insert("email", "dev@example.com"));
    assert!(table.insert("addr", "Quận 1, TP.HCM"));
    assert!(!table.insert("invalid key", "không cho phép khoảng trắng ở key"));

    let serialized = table.to_text();
    let parsed = MacroTable::parse_text(&serialized);
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed.expand("email").as_deref(), Some("dev@example.com"));
    assert_eq!(parsed.expand("ADDR").as_deref(), Some("QUẬN 1, TP.HCM"));
}

#[test]
fn test_37_macro_dynamic_variables_and_smart_cursor_position() {
    let mut table = MacroTable::new();
    table.insert("now", "Lúc {time} ngày {date}");
    table.insert("clip", "Link: {clipboard}");
    table.insert("tag", "<div>{|}</div>");

    let ctx = MacroContext {
        date: "19/12/2026".to_string(),
        time: "23:15".to_string(),
        clipboard: "https://example.com/AbCd".to_string(),
    };

    let exp_now = table.expand_rich("now", &ctx).expect("Phải bung biến thời gian");
    assert_eq!(exp_now.text, "Lúc 23:15 ngày 19/12/2026");
    assert_eq!(exp_now.cursor_back_chars, None);

    // Gõ IN HOA `CLIP` -> nhãn `LINK:` viết hoa nhưng URL trong Clipboard vẫn giữ nguyên hoa/thường!
    let exp_clip = table.expand_rich("CLIP", &ctx).expect("Phải bung biến clipboard");
    assert_eq!(exp_clip.text, "LINK: https://example.com/AbCd");

    let exp_tag = table.expand_rich("tag", &ctx).expect("Phải tính vị trí con trỏ {|}");
    assert_eq!(exp_tag.text, "<div></div>");
    assert_eq!(exp_tag.cursor_back_chars, Some(6)); // lùi qua `</div>` (6 ký tự)
}

#[test]
fn test_38_macro_accent_insensitive_search_unikey_import_and_hints() {
    let mut table = MacroTable::with_defaults();
    // Tìm kiếm không dấu "thanh pho" khớp "Thành phố Hồ Chí Minh"
    let matches = table.filter_entries("thanh pho");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].0, "tphcm");

    // Nhập định dạng `key:value` của UniKey ukmacro.txt + ký hiệu nhiều dòng `\n`
    let imported = table.import_from_text("chuky:Trân trọng,\\nNguyễn Văn A\nsdt:0901234567");
    assert_eq!(imported, 2);
    assert_eq!(
        table.expand("chuky").as_deref(),
        Some("Trân trọng,\nNguyễn Văn A")
    );

    // Phân tích cảnh báo thông minh khi nhập từ khóa
    assert_eq!(
        table.analyze_shortcut("anh"),
        ShortcutHint::VietnameseSyllableCaution
    );
    assert_eq!(table.analyze_shortcut("brb"), ShortcutHint::ReadyNew);
    assert!(matches!(
        table.analyze_shortcut("vn"),
        ShortcutHint::UpdateExisting(_)
    ));
}

#[test]
fn test_39_telex_smart_brackets_o_horn_and_u_horn() {
    // `[` -> `ơ`, `]` -> `ư`, `{` -> `Ơ`, `}` -> `Ư`
    assert_eq!(telex_old("["), "ơ");
    assert_eq!(telex_old("]"), "ư");
    assert_eq!(telex_old("{"), "Ơ");
    assert_eq!(telex_old("}"), "Ư");

    // Ghép âm tiết tiếng Việt tự nhiên (bao gồm `][` -> `ươ`, `thu[r` -> `thuở`, `qu[` -> `quơ`)
    assert_eq!(telex_old("m[is"), "mới");
    assert_eq!(telex_old("t]f"), "từ");
    assert_eq!(telex_old("nh]ng"), "nhưng");
    assert_eq!(telex_old("ng][if"), "người");
    assert_eq!(telex_old("dd][ngf"), "đường");
    assert_eq!(telex_old("}[cs"), "Ước");
    assert_eq!(telex_old("thu[r"), "thuở");
    assert_eq!(telex_old("qu["), "quơ");

    // Hoàn tác khi gõ lặp phím ngoặc
    assert_eq!(telex_old("[["), "[");
    assert_eq!(telex_old("]]"), "]");
    assert_eq!(telex_old("{{"), "{");
    assert_eq!(telex_old("}}"), "}");
    assert_eq!(telex_old("m[["), "m[");
    assert_eq!(telex_old("t]]"), "t]");

    // Phát hiện thông minh: tự động bảo toàn ngoặc vuông trong cú pháp lập trình
    assert_eq!(telex_old("arr[0]"), "arr[0]");
    assert_eq!(telex_old("vec[i]"), "vec[i]");
    assert_eq!(telex_old("a[i]"), "a[i]");
    assert_eq!(telex_old("x[i]"), "x[i]");

    // Trong chế độ VNI, `[` và `]` không bị biến đổi
    assert_eq!(vni_old("[test]"), "[test]");
}

#[test]
fn test_40_english_sh_and_dashboard_bypass_locked() {
    for word in [
        "dashboard", "dash", "hash", "bash", "push", "cash", "wish", "fish", "flash", "crash",
        "english", "refresh", "register", "developer", "localhost", "assert", "response",
        "request", "return", "branch", "switch", "fetch", "tests",
    ] {
        assert_eq!(
            telex_old(word),
            word,
            "Từ tiếng Anh `{word}` không được bị biến dạng hoặc nhảy thêm ký tự"
        );
    }

    // Sau khi gặp `dash` (không thể là âm tiết tiếng Việt), toàn bộ phím sau `b, o, a, r, d`
    // phải đi thẳng `PassThrough` để tránh `SendInput` lặp ký tự trên trình duyệt/Electron.
    let mut engine = Engine::new();
    for ch in "dash".chars() {
        let _ = engine.feed_key(ch, InputMethod::Telex, ToneStyle::Old);
    }
    for ch in "board".chars() {
        let action = engine.feed_key(ch, InputMethod::Telex, ToneStyle::Old);
        assert_eq!(
            action,
            EngineAction::PassThrough,
            "Ký tự `{ch}` sau `dash` phải được PassThrough"
        );
    }
    assert_eq!(engine.displayed(), "dashboard");

    // Xóa lùi (Backspace) trong từ đã khóa raw phải giữ nguyên `PassThrough` và không biến thành `dá`.
    assert_eq!(telex_old("dashboard\x08\x08"), "dashboa");
    assert_eq!(telex_old("dashboard\x08\x08\x08\x08\x08\x08"), "das");
}

#[test]
fn test_41_english_dictionary_integrity_and_lookup() {
    use super::english_dict::{english_words, is_english_word};

    let words = english_words();
    assert!(
        words.len() >= 10_000,
        "Từ điển tiếng Anh phải có ít nhất 10.000 từ (hiện có {})",
        words.len()
    );

    // Đảm bảo từ điển được sắp xếp tăng dần tuyệt đối, chữ thường ASCII và không trùng lặp
    for pair in words.windows(2) {
        assert!(
            pair[0] < pair[1],
            "Từ điển tiếng Anh chưa sắp xếp hoặc bị trùng: `{}` vs `{}`",
            pair[0],
            pair[1]
        );
    }
    for &word in words {
        assert!(
            (4..=24).contains(&word.len()) && word.bytes().all(|b| b.is_ascii_lowercase()),
            "Mục từ điển không hợp lệ: `{word}`"
        );
    }

    assert!(is_english_word("dashboard"));
    assert!(is_english_word("Dashboard"));
    assert!(is_english_word("BROWSER"));
    assert!(is_english_word("architecture"));
    assert!(is_english_word("configuration"));
    assert!(!is_english_word("tieengs"));
    assert!(!is_english_word("this")); // tránh đụng `thí`
    assert!(!is_english_word("as"));   // tránh đụng `á`
    assert!(!is_english_word("mays")); // tránh đụng `máy`
    assert!(!is_english_word("buns")); // tránh đụng `bún`

    for word in [
        "dashboard", "Dashboard", "BROWSER", "container", "function", "interface", "javascript",
        "localhost", "password", "platform", "protocol", "register", "response", "selector",
        "settings", "shutdown", "software", "storage", "unicode", "version", "widget", "windows",
        "architecture", "configuration", "authentication", "authorization",
    ] {
        let lower = word.to_ascii_lowercase();
        if is_english_word(&lower) {
            assert_eq!(telex_old(word), word, "Từ điển phải bảo toàn nguyên dạng `{word}`");
        }
    }
}

#[test]
fn test_42_escaped_tone_before_consonant_not_doubled() {
    // Khi người dùng gõ lặp phím thanh để thoát dấu trước phụ âm (`ss` + `h`, `ff` + `r`),
    // không được tự khôi phục thành 2 chữ `ss` / `ff` khi gặp nguyên âm ở âm tiết phía sau.
    assert_eq!(telex_old("dasshboard"), "dashboard");
    assert_eq!(telex_old("reffresh"), "refresh");

    // Các từ tiếng Anh thực sự có phụ âm kép đứng NGAY TRƯỚC nguyên âm vẫn phải giữ nguyên.
    for word in ["issue", "offer", "error", "array", "asset", "coffee", "message", "session"] {
        assert_eq!(telex_old(word), word, "Từ tiếng Anh `{word}` phải giữ nguyên phụ âm kép");
    }

    // Sau khi đã thoát dấu `reff`, mọi ký tự sau `resh` phải là PassThrough (không nhảy Replace nữa).
    let mut engine = Engine::new();
    for ch in "reff".chars() {
        let _ = engine.feed_key(ch, InputMethod::Telex, ToneStyle::Old);
    }
    for ch in "resh".chars() {
        let action = engine.feed_key(ch, InputMethod::Telex, ToneStyle::Old);
        assert_eq!(
            action,
            EngineAction::PassThrough,
            "Ký tự `{ch}` sau `reff` phải đi thẳng PassThrough"
        );
    }
    assert_eq!(engine.displayed(), "refresh");
}

#[test]
fn test_43_backspace_across_space_restores_previous_word() {
    // Gõ quên bỏ dấu -> nhấn Space -> Backspace lùi qua dấu cách -> bỏ dấu bổ sung bình thường
    assert_eq!(telex_old("tien \x08es"), "tiến");
    assert_eq!(telex_old("chao \x08f"), "chào");
    assert_eq!(telex_old("duong \x08wdf"), "đường");

    // Xử lý nhiều dấu cách liên tiếp trước khi Backspace
    assert_eq!(telex_old("viet  \x08\x08ej"), "việt");

    // Lùi xuyên qua nhiều từ đã gõ để sửa từ trước đó
    assert_eq!(telex_old("xin chao \x08\x08\x08\x08\x08\x08"), "xin");
}

#[test]
fn test_44_latest_word_for_macro_quick_add() {
    let mut engine = Engine::new();
    assert_eq!(engine.latest_word_for_macro(), None);

    // Đang gõ dở một từ -> lấy chính từ đó
    for ch in "dashboard".chars() {
        let _ = engine.feed_key(ch, InputMethod::Telex, ToneStyle::Old);
    }
    assert_eq!(engine.latest_word_for_macro().as_deref(), Some("dashboard"));

    // Đã bấm Space kết thúc từ -> vẫn lấy được từ gần nhất trong lịch sử
    engine.on_space();
    assert_eq!(engine.latest_word_for_macro().as_deref(), Some("dashboard"));

    // Gõ từ mới có dấu tiếng Việt -> ưu tiên từ đang gõ
    for ch in "chaof".chars() {
        let _ = engine.feed_key(ch, InputMethod::Telex, ToneStyle::Old);
    }
    assert_eq!(engine.latest_word_for_macro().as_deref(), Some("chào"));

    // Sau khi reset hoàn toàn (click chuột / đổi cửa sổ) -> rỗng
    engine.reset();
    assert_eq!(engine.latest_word_for_macro(), None);
}

#[test]
fn test_45_vietnamese_circumflex_words_not_blocked_by_english_dict() {
    // Các từ tiếng Việt hợp lệ có tiền tố trùng từ tiếng Anh (`thee`, `tree`, `been`, `teen`,
    // `queen`, `moon`, `noon`, `soon`, `room`, `root`, `seem`, `seen`) tuyệt đối không bị chặn.
    assert_eq!(telex_old("theem"), "thêm");
    assert_eq!(telex_old("treen"), "trên");
    assert_eq!(telex_old("been"), "bên");
    assert_eq!(telex_old("teen"), "tên");
    assert_eq!(telex_old("queen"), "quên");
    assert_eq!(telex_old("moon"), "môn");
    assert_eq!(telex_old("soong"), "sông");
    assert_eq!(telex_old("noong"), "nông");
    assert_eq!(telex_old("seenh"), "sênh");

    // Các từ tiếng Anh có phụ âm kép (`password`, `passport`, `offline`) vẫn giữ nguyên.
    assert_eq!(telex_old("password"), "password");
}
