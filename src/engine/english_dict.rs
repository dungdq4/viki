use std::sync::OnceLock;

/// Danh sách hơn 13.000 từ tiếng Anh & thuật ngữ kỹ thuật đã lọc trùng âm tiết tiếng Việt Telex.
/// Nhúng trực tiếp vào binary qua `include_str!` (~121 KB), không cần file rời khi phát hành.
const ENGLISH_WORDS_RAW: &str = include_str!("../../assets/english_words.txt");

static ENGLISH_WORDS_CACHE: OnceLock<Vec<&'static str>> = OnceLock::new();

/// Trả về lát cắt từ điển đã sắp xếp tăng dần để tra cứu `binary_search` (`O(log n)`).
#[inline]
pub fn english_words() -> &'static [&'static str] {
    ENGLISH_WORDS_CACHE
        .get_or_init(|| {
            ENGLISH_WORDS_RAW
                .lines()
                .map(str::trim)
                .filter(|w| !w.is_empty())
                .collect()
        })
        .as_slice()
}

/// Kiểm tra không phân biệt hoa/thường xem chuỗi ASCII có nằm trong từ điển tiếng Anh hay không.
/// Thực hiện hoàn toàn trên stack (zero allocation mỗi phím), độ phức tạp `O(log n)`.
#[inline]
pub fn is_english_word(word: &str) -> bool {
    let bytes = word.as_bytes();
    if bytes.len() < 4 || bytes.len() > 24 || !bytes.iter().all(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    let mut lower_buf = [0u8; 24];
    for (dst, &src) in lower_buf[..bytes.len()].iter_mut().zip(bytes.iter()) {
        *dst = src.to_ascii_lowercase();
    }
    // An toàn vì mọi byte đều là ASCII chữ cái.
    let lower = unsafe { std::str::from_utf8_unchecked(&lower_buf[..bytes.len()]) };
    english_words().binary_search(&lower).is_ok()
}
