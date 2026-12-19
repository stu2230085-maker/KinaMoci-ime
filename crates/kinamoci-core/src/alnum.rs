//! 続いた英字・数字・記号(まとまり)の扱いと、その候補。
//!
//! かなにならない英字(全角で読みに残る)と、半角の英数字・記号が続く部分は、途中で区切らず、1 語にする
//! ([`runs`]、`Lattice::isolate_runs`)。候補は、打ったとおりの半角が 1 位([`arrange`])。

use std::ops::Range;

/// まとまりに入る文字か(半角の英数字・記号と、全角の英字)。
pub(crate) fn is_run_char(c: char) -> bool {
    c.is_ascii_graphic() || matches!(c, 'Ａ'..='Ｚ' | 'ａ'..='ｚ')
}

/// 読みの中の、まとまりの範囲(文字の位置)。
pub(crate) fn runs(chars: &[char]) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = Vec::new();
    for (i, &c) in chars.iter().enumerate() {
        if !is_run_char(c) {
            continue;
        }
        match found.last_mut() {
            Some(run) if run.end == i => run.end = i + 1,
            _ => found.push(i..i + 1),
        }
    }
    found
}

/// 全角の英数字・記号を、半角にする。ほかの文字は、そのまま。
pub(crate) fn halfwidth(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '！'..='～' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            _ => c,
        })
        .collect()
}

/// 半角の英数字・記号を、全角にする。ほかの文字は、そのまま。
pub(crate) fn fullwidth(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '!'..='~' => char::from_u32(c as u32 + 0xFEE0).unwrap_or(c),
            _ => c,
        })
        .collect()
}

/// 数か(数字。間に `,` `.` があってもよい)。
pub(crate) fn is_number(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_digit())
        && text.ends_with(|c: char| c.is_ascii_digit())
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ',' | '.'))
}

/// 画面に出す文字列の中の `、` `。` `ー` を、数字や矢印の中だけ、半角の `,` `.` `-` にする
/// (`3。1` → `3.1`、`ー>` → `->`)。文字の数は変えない(カーソルの位置が、そのまま使える)。
pub(crate) fn ascii_in_context(text: &str) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    for i in 0..chars.len() {
        let prev = i.checked_sub(1).map(|p| chars[p]);
        let next = chars.get(i + 1).copied();
        let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        let run = |c: Option<char>| c.is_some_and(is_run_char);
        chars[i] = match chars[i] {
            '、' if digit(prev) && digit(next) => ',',
            '。' if digit(prev) && digit(next) => '.',
            // 英数字・記号にはさまれたもの、矢印、負の数(先頭か記号のあとの `-5`)
            'ー' if (run(prev) && run(next))
                || next == Some('>')
                || prev == Some('<')
                || (prev.is_none() && digit(next)) =>
            {
                '-'
            }
            c => c,
        };
    }
    chars.into_iter().collect()
}

/// 記号の並びと、似た記号。
const SYMBOLS: &[(&str, &[&str])] = &[
    ("->", &["→", "⇒"]),
    ("<-", &["←", "⇐"]),
    ("<->", &["↔", "⇔"]),
    ("=>", &["⇒", "→"]),
    ("<=>", &["⇔", "↔"]),
    ("<=", &["≦", "≤", "⇐"]),
    (">=", &["≧", "≥"]),
    ("!=", &["≠"]),
    ("+-", &["±"]),
    ("(", &["（", "「", "『", "【", "〔"]),
    (")", &["）", "」", "』", "】", "〕"]),
    ("()", &["（）", "「」", "【】"]),
    ("<", &["＜", "〈", "《", "≪"]),
    (">", &["＞", "〉", "》", "≫", "→"]),
    ("*", &["＊", "×", "※", "★", "☆"]),
    ("+", &["＋"]),
    ("=", &["＝", "≒", "≠"]),
    ("#", &["＃", "♯", "№"]),
    ("^", &["＾", "↑"]),
    ("\"", &["”", "“", "〃"]),
    ("'", &["’", "‘", "′"]),
    (":", &["："]),
    (";", &["；"]),
];

const DIGITS: [char; 10] = ['〇', '一', '二', '三', '四', '五', '六', '七', '八', '九'];

/// 位取りのある漢数字(`123` → `百二十三`)。0 で始まる数と、京を超える数は `None`。
fn kanji_number(digits: &str) -> Option<String> {
    if digits == "0" {
        return Some("〇".to_string());
    }
    if digits.starts_with('0') || digits.len() > 20 {
        return None;
    }
    let values: Vec<usize> = digits.bytes().map(|b| usize::from(b - b'0')).collect();
    let mut out = String::new();
    // 下から 4 桁ずつの組(万・億・兆・京)を、上の組から読む
    let groups: Vec<&[usize]> = values.rchunks(4).collect();
    for (index, group) in groups.iter().enumerate().rev() {
        if group.iter().all(|&d| d == 0) {
            continue;
        }
        for (offset, &d) in group.iter().enumerate() {
            let place = group.len() - 1 - offset;
            if d == 0 {
                continue;
            }
            // 十・百・千の前の「一」は書かない
            if d > 1 || place == 0 {
                out.push(DIGITS[d]);
            }
            out.push_str(["", "十", "百", "千"][place]);
        }
        out.push_str(["", "万", "億", "兆", "京"][index]);
    }
    Some(out)
}

/// 打ったとおりの半角の文字列 `typed` の候補。先頭は `typed`。
pub(crate) fn variants(typed: &str) -> Vec<String> {
    let mut list = vec![typed.to_string()];
    if is_number(typed) {
        list.push(fullwidth(typed));
        if typed.chars().all(|c| c.is_ascii_digit()) {
            list.extend(kanji_number(typed));
            list.push(
                typed
                    .bytes()
                    .map(|b| DIGITS[usize::from(b - b'0')])
                    .collect(),
            );
        }
    } else if typed.chars().any(|c| c.is_ascii_alphabetic()) {
        let mut capitalized = typed.to_string();
        if let Some(first) = capitalized.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        list.extend([
            fullwidth(typed),
            capitalized,
            typed.to_ascii_uppercase(),
            typed.to_ascii_lowercase(),
        ]);
    } else {
        if let Some((_, similar)) = SYMBOLS.iter().find(|(from, _)| *from == typed) {
            list.extend(similar.iter().map(|s| s.to_string()));
        }
        list.push(fullwidth(typed));
    }
    unique(list)
}

fn unique(list: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(list.len());
    for item in list {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

/// `candidate` が、打ったとおりの半角 `typed` で始まるなら、その後ろ。英字の大文字・小文字は区別しない
/// (辞書の英単語の表記 `Spotify` は、打った `s` で始まるとみなす)。
fn after_typed<'a>(candidate: &'a str, typed: &str) -> Option<&'a str> {
    let head = candidate.get(..typed.len())?;
    head.eq_ignore_ascii_case(typed)
        .then(|| &candidate[typed.len()..])
}

/// [`arrange`] の先頭を決めるのに、1 位 `best` のほかの候補が要るか。
/// 要るのは、後ろに語が続くまとまりで、1 位が半角のまとまりで始まらないときだけ。
pub(crate) fn needs_candidates(reading: &str, best: &str) -> bool {
    let prefix: String = reading.chars().take_while(|&c| is_run_char(c)).collect();
    prefix.len() < reading.len() && after_typed(best, &halfwidth(&prefix)).is_none()
}

/// 読みがまとまりで始まる文節の候補を、並べ直す。ほかの文節は、そのまま。
///
/// - まとまりだけの文節: [`variants`](打ったとおりの半角が先頭)のあとに、辞書の候補
/// - 後ろに語が続く文節(`100えん`): 半角のままの 1 位(`100円`)→ 辞書の候補 → 全角・漢数字などに替えたもの
pub(crate) fn arrange(reading: &str, candidates: Vec<String>) -> Vec<String> {
    let prefix: String = reading.chars().take_while(|&c| is_run_char(c)).collect();
    if prefix.is_empty() {
        return candidates;
    }
    let typed = halfwidth(&prefix);
    let rest = &reading[prefix.len()..];
    if rest.is_empty() {
        let mut list = variants(&typed);
        list.extend(candidates);
        return unique(list);
    }
    let (first, suffix) = candidates
        .iter()
        .find_map(|c| Some((c.clone(), after_typed(c, &typed)?.to_string())))
        .unwrap_or_else(|| (format!("{typed}{rest}"), rest.to_string()));
    let mut list = vec![first];
    list.extend(candidates);
    list.extend(
        variants(&typed)
            .into_iter()
            .skip(1)
            .map(|v| format!("{v}{suffix}")),
    );
    unique(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_are_consecutive_letters_digits_and_symbols() {
        let chars: Vec<char> = "あｃｔｒｌ+1を->".chars().collect();
        assert_eq!(runs(&chars), vec![1..7, 8..10]);
    }

    #[test]
    fn a_dictionary_word_that_starts_with_the_typed_letters_stays_first() {
        // `ｓぽちｆｙで` の 1 位 `Spotifyで` は、打った `s` で始まる(大文字・小文字は問わない)
        let candidates = vec!["Spotifyで".to_string(), "sポチfyで".to_string()];
        assert!(!needs_candidates("ｓぽちｆｙで", "Spotifyで"));
        assert_eq!(arrange("ｓぽちｆｙで", candidates)[0], "Spotifyで");
        // 打った英字で始まらない 1 位は、これまでどおり後ろ
        let candidates = vec!["百円".to_string(), "100円".to_string()];
        assert_eq!(arrange("100えん", candidates)[0], "100円");
    }

    #[test]
    fn letters_offer_half_full_capitalized_and_upper() {
        assert_eq!(variants("ctrl"), ["ctrl", "ｃｔｒｌ", "Ctrl", "CTRL"]);
        assert_eq!(variants("Rust"), ["Rust", "Ｒｕｓｔ", "RUST", "rust"]);
    }

    #[test]
    fn numbers_offer_fullwidth_and_kanji() {
        assert_eq!(variants("123"), ["123", "１２３", "百二十三", "一二三"]);
        assert_eq!(variants("3"), ["3", "３", "三"]);
        assert_eq!(variants("007"), ["007", "００７", "〇〇七"]);
        assert_eq!(variants("3.14"), ["3.14", "３．１４"]);
    }

    #[test]
    fn kanji_numbers_use_places() {
        let cases = [
            ("0", "〇"),
            ("10", "十"),
            ("111", "百十一"),
            ("1000", "千"),
            ("10000", "一万"),
            ("20260", "二万二百六十"),
            ("100000000", "一億"),
            ("100000001", "一億一"),
        ];
        for (digits, kanji) in cases {
            assert_eq!(kanji_number(digits).as_deref(), Some(kanji), "{digits}");
        }
        assert_eq!(kanji_number("123456789012345678901"), None);
    }

    #[test]
    fn symbols_offer_similar_ones_and_fullwidth() {
        assert_eq!(variants("->"), ["->", "→", "⇒", "－＞"]);
        assert_eq!(variants("%"), ["%", "％"]);
    }

    #[test]
    fn punctuation_is_ascii_only_inside_numbers_and_arrows() {
        let cases = [
            ("3。14", "3.14"),
            ("1、000", "1,000"),
            ("090ー1234", "090-1234"),
            ("ー>", "->"),
            ("<ー", "<-"),
            ("<ー>", "<->"),
            ("ー5", "-5"),
            ("ｃｔｒｌーｃ", "ｃｔｒｌ-ｃ"),
            // 普段の句読点と長音は、そのまま
            ("3。", "3。"),
            ("3、あ", "3、あ"),
            ("こーひー。", "こーひー。"),
            ("らー5", "らー5"),
        ];
        for (from, to) in cases {
            assert_eq!(ascii_in_context(from), to, "{from}");
        }
    }

    #[test]
    fn a_number_followed_by_a_word_keeps_the_halfwidth_first() {
        let list = arrange("100えん", vec!["100園".into(), "百円".into()]);
        assert_eq!(list[0], "100園");
        assert!(list.contains(&"１００園".to_string()));
        let list = arrange("3がつ", vec!["三月".into(), "3月".into()]);
        assert_eq!(list, ["3月", "三月", "３月"]);
    }
}
