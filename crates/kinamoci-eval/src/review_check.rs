//! 送る前の誤変換の知らせ(0.6)の印を測る(`--review`)。
//!
//! 読みを変換し、1 位の文節に印を付けて、正解と比べる。出すのは数だけで、読みや表記は出さない
//! (`--review-show` を付けたときだけ、文ごとに出す。公開のテストセットで調べるときに使う)。
//!
//! - **誤報**: 1 位が正解なのに、印が 1 つ以上付いた文の割合(少ないほど良い)
//! - **拾えた割合**: 1 位が間違っている文のうち、印が 1 つ以上付いた文の割合(多いほど良い)
//! - **当たり**: 付いた印のうち、その文節の表記が正解に含まれないもの(間違った文節に付いた、の目安)の割合

use std::collections::BTreeMap;
use std::time::Instant;

use kinamoci_core::Converter;
use kinamoci_core::review::{ReviewClause, ReviewRule, flagged, review};

use crate::testset::Case;

/// 比べるしきい値(点の差)。
const MARGINS: [f64; 9] = [
    300.0, 500.0, 700.0, 800.0, 900.0, 1000.0, 1200.0, 1500.0, 2000.0,
];

/// 字の種類: 漢字があれば J、なければカタカナがあれば K、ひらがなだけなら H(ほかは A)。
fn script(text: &str) -> char {
    if text
        .chars()
        .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c) || c == '々')
    {
        'J'
    } else if text.chars().any(|c| ('ァ'..='ヺ').contains(&c)) {
        'K'
    } else if text
        .chars()
        .all(|c| ('ぁ'..='ゖ').contains(&c) || c == 'ー')
    {
        'H'
    } else {
        'A'
    }
}

/// 印の種類(1 位と、差の一番小さい候補の字の種類。数えるだけで、表記は出さない)。
fn sort(c: &ReviewClause) -> String {
    let Some((mine, theirs)) = &c.rival else {
        return "-".to_string();
    };
    let mut name = format!("{}→{}", script(mine), script(theirs));
    if *mine != c.surface {
        name.push_str(" 区切り違い");
    }
    name
}

/// 印が、間違った文節に付いたか(その文節の表記が、どの正解にも含まれない)。
fn is_hit(case: &Case, clause: &ReviewClause) -> bool {
    !case
        .expected
        .iter()
        .any(|e| e.contains(clause.surface.as_str()))
}

#[derive(Default)]
struct Count {
    correct: usize,
    correct_flagged: usize,
    wrong: usize,
    wrong_flagged: usize,
    flags: usize,
    hits: usize,
}

fn percent(part: usize, total: usize) -> String {
    if total == 0 {
        "-".to_string()
    } else {
        format!("{:.1}%", part as f64 * 100.0 / total as f64)
    }
}

/// 測って、結果を文字列で返す。
pub fn report(
    converter: &Converter,
    cases: &[Case],
    max_flags: usize,
    show: Option<f64>,
) -> String {
    let default = ReviewRule {
        max_flags,
        ..ReviewRule::default()
    };
    let mut counts: Vec<Count> = MARGINS.iter().map(|_| Count::default()).collect();
    let mut times: Vec<f64> = Vec::new();
    let mut correct_total = 0;
    // 既定のしきい値での、印の種類ごとの数: 種類 → [正しい文の印, 間違った文節の印]
    let mut sorts: BTreeMap<String, [usize; 2]> = BTreeMap::new();
    for case in cases {
        let start = Instant::now();
        let clauses = review(converter, &case.reading);
        times.push(start.elapsed().as_secs_f64() * 1000.0);
        let top: String = clauses.iter().map(|c| c.surface.as_str()).collect();
        let correct = case.expected.contains(&top);
        correct_total += usize::from(correct);
        for i in flagged(&clauses, default) {
            if correct || is_hit(case, &clauses[i]) {
                sorts.entry(sort(&clauses[i])).or_default()[usize::from(!correct)] += 1;
            }
        }
        if let Some(margin) = show {
            let marks = flagged(&clauses, ReviewRule { margin, max_flags });
            let text: Vec<String> = clauses
                .iter()
                .enumerate()
                .map(|(i, c)| match (marks.contains(&i), c.margin) {
                    (true, Some(m)) => format!("[{}:{m:.0}]", c.surface),
                    _ => c.surface.clone(),
                })
                .collect();
            println!(
                "{} {}(正解 {})",
                if correct { "正" } else { "誤" },
                text.join("|"),
                case.expected.join("|")
            );
        }
        for (count, &margin) in counts.iter_mut().zip(&MARGINS) {
            let marks = flagged(&clauses, ReviewRule { margin, max_flags });
            if correct {
                count.correct += 1;
                count.correct_flagged += usize::from(!marks.is_empty());
            } else {
                count.wrong += 1;
                count.wrong_flagged += usize::from(!marks.is_empty());
            }
            count.flags += marks.len();
            count.hits += marks.iter().filter(|&&i| is_hit(case, &clauses[i])).count();
        }
    }
    let mut out = format!(
        "問題 {}、1 位が正解 {}({})、1 文の印は {max_flags} つまで\n",
        cases.len(),
        correct_total,
        percent(correct_total, cases.len())
    );
    out.push_str("しきい値\t誤報\t拾えた割合\t当たり\n");
    for (count, margin) in counts.iter().zip(&MARGINS) {
        out.push_str(&format!(
            "{margin:.0}\t{}\t{}\t{}\n",
            percent(count.correct_flagged, count.correct),
            percent(count.wrong_flagged, count.wrong),
            percent(count.hits, count.flags),
        ));
    }
    out.push_str(&format!(
        "印の種類(既定のしきい値 {:.0}): 種類\t正しい文\t間違った文節\n",
        default.margin
    ));
    for (name, [ok, ng]) in &sorts {
        out.push_str(&format!("{name}\t{ok}\t{ng}\n"));
    }
    times.sort_by(f64::total_cmp);
    if !times.is_empty() {
        let at = |q: f64| times[((times.len() - 1) as f64 * q).round() as usize];
        out.push_str(&format!(
            "見直しの時間(1 文): 中央 {:.1} ms、99% {:.1} ms、最大 {:.1} ms\n",
            at(0.5),
            at(0.99),
            at(1.0)
        ));
    }
    out
}
