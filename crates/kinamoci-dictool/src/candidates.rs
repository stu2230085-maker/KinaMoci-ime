//! Mozc の記号・絵文字・顔文字・単漢字・異体字のデータから、候補に足す表(`data/candidates/*.tsv`)を作る
//! (`import-candidates`)。
//!
//! できる表は `kinamoci-core` に埋め込む(`candidate_data`)。1 行が「見出し(読み。異体字は元の字)・タブ・候補(タブ区切り)」で、
//! 見出しの UTF-8 のバイト順に並べる(読み込まずに、二分探索で引くため)。
//!
//! 取り込まないもの:
//! - 読みが、かな(と `ー・、。「」〜`)だけでない見出し(英字や記号の見出しは、まとまりの候補が別にある)
//! - 記号のうち、変体仮名・ヒエログリフと、濁点・半濁点を結合文字で付けたかな(文字の絵がない環境が多い)
//! - 新しすぎる絵文字([`MAX_EMOJI_VERSION`] より後)

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

/// 取り込む絵文字の版の上限(メジャー, マイナー)。これより新しいと、Windows 10 で四角になることがある。
pub const MAX_EMOJI_VERSION: (u32, u32) = (13, 0);

/// 見出し → 候補(出す順)。
type Table = BTreeMap<String, Vec<String>>;

/// 作った表ごとの、(ファイル名, 見出しの数, 候補の数)。
pub type Report = Vec<(&'static str, usize, usize)>;

/// `source`(`scripts/fetch/mozc.sh` の出力先)のデータから、`out_dir` に表を書く。
pub fn import(source: &Path, out_dir: &Path) -> Result<Report, Box<dyn Error>> {
    let read = |path: &str| {
        fs::read_to_string(source.join("src/data").join(path)).map_err(|e| format!("{path}: {e}"))
    };
    let tables = [
        ("symbols.tsv", symbols(&read("symbol/symbol.tsv")?)),
        ("emoji.tsv", emoji(&read("emoji/emoji_data.tsv")?)),
        ("emoticons.tsv", emoticons(&read("emoticon/emoticon.tsv")?)),
        (
            "single_kanji.tsv",
            single_kanji(&read("single_kanji/single_kanji.tsv")?),
        ),
        (
            "variants.tsv",
            variants(&read("single_kanji/variant_rule.txt")?),
        ),
    ];
    fs::create_dir_all(out_dir)?;
    let mut report = Report::new();
    for (name, table) in tables {
        fs::write(out_dir.join(name), render(&table))?;
        report.push((name, table.len(), table.values().map(Vec::len).sum()));
    }
    Ok(report)
}

/// 表を TSV にする。`BTreeMap` の順は、見出しのバイト順。
fn render(table: &Table) -> String {
    let mut out = String::from(
        "# kinamoci-dictool import-candidates が Mozc のデータから作った(手で直さない)。Copyright 2010-2018, Google Inc. BSD-3-Clause(THIRD-PARTY-NOTICES.md)\n",
    );
    for (key, items) in table {
        out.push_str(key);
        for item in items {
            out.push('\t');
            out.push_str(item);
        }
        out.push('\n');
    }
    out
}

fn add(table: &mut Table, key: &str, item: &str) {
    if !key.chars().all(is_reading_char) || key.is_empty() || item.trim().is_empty() {
        return;
    }
    let items = table.entry(key.to_string()).or_default();
    if !items.iter().any(|i| i == item) {
        items.push(item.to_string());
    }
}

fn is_reading_char(c: char) -> bool {
    matches!(
        c,
        'ぁ'..='ゖ' | 'ー' | '・' | '、' | '。' | '「' | '」' | '〜'
    )
}

/// `symbol.tsv`: 品詞・文字・読み(空白区切り)・説明…。1 行目は見出し。
fn symbols(text: &str) -> Table {
    let mut table = Table::new();
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split('\t').collect();
        let (Some(pos), Some(symbol), Some(readings)) =
            (fields.first(), fields.get(1), fields.get(2))
        else {
            continue;
        };
        if pos.starts_with('#') || symbol.chars().any(is_unrendered) {
            continue;
        }
        // 部首の読みは「，」でも区切ってある
        for reading in readings.split([' ', '，']) {
            add(&mut table, reading, symbol);
        }
    }
    table
}

/// 文字の絵がない環境が多い字(変体仮名、ヒエログリフ、結合文字の濁点・半濁点)。
fn is_unrendered(c: char) -> bool {
    matches!(c, '\u{1B000}'..='\u{1B16F}' | '\u{13000}'..='\u{1345F}' | '\u{3099}' | '\u{309A}')
}

/// `emoji_data.tsv`: コードポイント・絵文字・読み(空白区切り)・英語名・日本語名・説明・版(`E0.6`)。
/// つないで作る絵文字と国旗は、ほかの絵文字の後ろにする。
fn emoji(text: &str) -> Table {
    let rows: Vec<(&str, &str)> = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            let version = emoji_version(fields.get(6)?)?;
            (version <= MAX_EMOJI_VERSION).then_some((*fields.get(1)?, *fields.get(2)?))
        })
        .collect();
    let joined = |emoji: &str| {
        emoji.chars().any(
            |c| matches!(c, '\u{200D}' | '\u{1F1E6}'..='\u{1F1FF}' | '\u{E0020}'..='\u{E007F}'),
        )
    };
    let mut table = Table::new();
    for wanted in [false, true] {
        for (emoji, readings) in rows.iter().filter(|(e, _)| joined(e) == wanted) {
            for reading in readings.split(' ') {
                add(&mut table, reading, emoji);
            }
        }
    }
    table
}

fn emoji_version(text: &str) -> Option<(u32, u32)> {
    let (major, minor) = text.trim().strip_prefix('E')?.split_once('.')?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// `emoticon.tsv`: 顔文字・読み(空白区切り)・分類。1 行目は見出し。
fn emoticons(text: &str) -> Table {
    let mut table = Table::new();
    for line in text.lines().skip(1) {
        let mut fields = line.split('\t');
        if let (Some(face), Some(readings)) = (fields.next(), fields.next()) {
            for reading in readings.split(' ') {
                add(&mut table, reading, face);
            }
        }
    }
    table
}

/// `single_kanji.tsv`: 読み・漢字(区切りなし)。
fn single_kanji(text: &str) -> Table {
    let mut table = Table::new();
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        if let Some((reading, kanji)) = line.split_once('\t') {
            for c in kanji.chars() {
                add(&mut table, reading, c.encode_utf8(&mut [0; 4]));
            }
        }
    }
    table
}

/// `variant_rule.txt`: 種類の名前の行のあとに、「異体字・タブ・よく使う字」の行が続く。よく使う字から引けるようにする。
fn variants(text: &str) -> Table {
    let mut table = Table::new();
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        if let Some((variant, common)) = line.split_once('\t') {
            let items = table.entry(common.trim().to_string()).or_default();
            if !items.iter().any(|i| i == variant) {
                items.push(variant.to_string());
            }
        }
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items<'a>(table: &'a Table, key: &str) -> Vec<&'a str> {
        table
            .get(key)
            .map(|v| v.iter().map(String::as_str).collect())
            .unwrap_or_default()
    }

    #[test]
    fn symbols_are_indexed_by_kana_readings_only() {
        let t = symbols(
            "POS\tCHAR\tReading\n記号\t→\tみぎ やじるし ->\t右矢印\n記号\t←\tやじるし\n# Hentaigana\n記号\t𛂇\tに\n記号\tに゙\tに\n記号\t攴\tぶしゅ ぼくづくり，ぼくにょう\n",
        );
        assert_eq!(items(&t, "やじるし"), ["→", "←"]);
        assert_eq!(items(&t, "ぼくにょう"), ["攴"]);
        assert!(!t.contains_key("->"));
        assert!(!t.contains_key("に"));
    }

    #[test]
    fn new_emoji_are_left_out_and_joined_ones_come_last() {
        let t = emoji(
            "# x\n1\t🐈‍⬛\tねこ\t\tくろねこ\t\tE13.0\n2\t🐱\tねこ いぬ?\t\tネコ\t\tE0.6\n3\t🫏\tろば\t\tロバ\t\tE15.0\n",
        );
        assert_eq!(items(&t, "ねこ"), ["🐱", "🐈‍⬛"]);
        assert!(!t.contains_key("ろば"));
    }

    #[test]
    fn variants_are_found_from_the_common_character() {
        let t = variants("# x\n異体字\n# y\n髙\t高\n\n旧字体\n學\t学\n\n俗字\n斈\t学\n");
        assert_eq!(items(&t, "高"), ["髙"]);
        assert_eq!(items(&t, "学"), ["學", "斈"]);
        assert_eq!(t.len(), 2);
    }

    #[test]
    fn faces_keep_their_spaces_and_kanji_are_split() {
        let t = emoticons("\tkeys\tcategories\nm(_ _)m\tぺこり ごめん\tSADNESS\n");
        assert_eq!(items(&t, "ごめん"), ["m(_ _)m"]);
        let k = single_kanji("あお\t青碧\nびん(表外)\t憫\n");
        assert_eq!(items(&k, "あお"), ["青", "碧"]);
        assert_eq!(k.len(), 1);
        assert!(render(&k).ends_with("あお\t青\t碧\n"));
    }
}
