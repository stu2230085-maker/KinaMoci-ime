//! サインインのときの確かめ(設定画面の `--check-update`)と、設定画面の中での確かめの流れ。
//!
//! つなぐ(リリースの一覧を読む)のと、知らせる(Windows の通知)のは、呼ぶ側が渡す。
//! ここは、記録(`update-state.json`)を読んで、1 日 1 回・同じ版は 1 回の決まりを守るだけ。

use std::path::Path;

use crate::{Candidate, State, UpdateError};

/// 確かめた結果(ログやテスト用)
#[derive(Debug)]
pub enum Outcome {
    /// 前の確かめから 1 日たっていない。つながなかった
    NotDue,
    /// 新しい版はなかった
    UpToDate,
    /// 新しい版はあったが、もう知らせた・「あとで」を押した版だった
    AlreadyNotified,
    /// 知らせた
    Notified(Candidate),
    /// 知らせられなかった(打っている最中が続いた・通知を出せなかった)。
    /// 確かめた時刻は書かないので、次のサインインで、また確かめて知らせる
    NotShown(Candidate),
    /// 一覧を読めなかった。確かめた時刻は書かないので、次のサインインで、また確かめる
    Failed(UpdateError),
}

/// 記録を読み、確かめてよければ `check` でつなぎ、知らせてよい版なら `notify` で知らせて、記録を書く。
///
/// - `now`: 今の UNIX 時刻(秒)
/// - `check`: リリースの一覧を読み、知らせる版を選ぶ([`crate::check`])
/// - `notify`: 知らせる。出せたら `true`
///
/// 記録は、知らせたあとに読み直してから書く。知らせている間に、通知の「あとで」が
/// 別のプロセス(`--link`)から書かれることがあり、前に読んだ記録で上書きすると消えてしまうため。
///
/// 記録を書けなくても、結果はそのまま返す(次のサインインで、もう一度確かめるだけ)
pub fn run(
    state_path: &Path,
    now: u64,
    check: impl FnOnce() -> Result<Option<Candidate>, UpdateError>,
    notify: impl FnOnce(&Candidate) -> bool,
) -> Outcome {
    let state = State::load(state_path);
    if !state.check_due(now) {
        return Outcome::NotDue;
    }
    let found = match check() {
        Ok(found) => found,
        Err(e) => return Outcome::Failed(e),
    };
    let outcome = match found.clone() {
        None => Outcome::UpToDate,
        Some(c) if !state.should_notify(&c.version) => Outcome::AlreadyNotified,
        Some(c) if notify(&c) => Outcome::Notified(c),
        // 何も書かない。次のサインインで、また確かめる
        Some(c) => return Outcome::NotShown(c),
    };
    let mut state = State::load(state_path);
    state.mark_checked(now, found);
    if let Outcome::Notified(c) = &outcome {
        state.mark_notified(&c.version);
    }
    let _ = state.save(state_path);
    outcome
}

/// 設定画面の中で確かめて、記録を書き、書いたあとの記録を返す。Windows の通知は出さない。
/// 1 日 1 回かどうか([`State::check_due`])は、呼ぶ側が先に見る(「確かめる」を押したときは、見ない)。
///
/// 一覧を読めなかったときは、何も書かない。記録を書けなくても、確かめた結果は返す
pub fn refresh(
    state_path: &Path,
    now: u64,
    check: impl FnOnce() -> Result<Option<Candidate>, UpdateError>,
) -> Result<State, UpdateError> {
    let found = check()?;
    let mut state = State::load(state_path);
    state.mark_checked(now, found);
    let _ = state.save(state_path);
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Version;
    use crate::state::CHECK_INTERVAL_SECS;
    use std::cell::Cell;
    use std::path::PathBuf;

    fn temp_state(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("kinamoci-update-bg-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("update-state.json")
    }

    fn candidate(v: &str) -> Candidate {
        Candidate::for_test(v)
    }

    #[test]
    fn 新しい版を一回だけ知らせる() {
        let path = temp_state("once");
        let shown = Cell::new(0);
        let o = run(
            &path,
            1000,
            || Ok(Some(candidate("0.6.0"))),
            |_| {
                shown.set(shown.get() + 1);
                true
            },
        );
        assert!(matches!(o, Outcome::Notified(_)));
        // 1 日たったあとも、同じ版なら知らせない
        let o = run(
            &path,
            1000 + CHECK_INTERVAL_SECS,
            || Ok(Some(candidate("0.6.0"))),
            |_| {
                shown.set(shown.get() + 1);
                true
            },
        );
        assert!(matches!(o, Outcome::AlreadyNotified));
        assert_eq!(shown.get(), 1);
        // 次の版は知らせる
        let o = run(
            &path,
            1000 + 2 * CHECK_INTERVAL_SECS,
            || Ok(Some(candidate("0.6.1"))),
            |_| true,
        );
        assert!(matches!(o, Outcome::Notified(_)));
    }

    #[test]
    fn 一日たつまでつながない() {
        let path = temp_state("due");
        run(&path, 1000, || Ok(None), |_| true);
        let o = run(
            &path,
            1001,
            || panic!("つないではいけない"),
            |_| panic!("知らせてはいけない"),
        );
        assert!(matches!(o, Outcome::NotDue));
    }

    #[test]
    fn 読めなかったら次のサインインでまた確かめる() {
        let path = temp_state("failed");
        let o = run(
            &path,
            1000,
            || Err(UpdateError::Parse("x".into())),
            |_| true,
        );
        assert!(matches!(o, Outcome::Failed(_)));
        let called = Cell::new(false);
        run(
            &path,
            1001,
            || {
                called.set(true);
                Ok(None)
            },
            |_| true,
        );
        assert!(called.get());
    }

    #[test]
    fn 出せなかった通知は次のサインインでまた出す() {
        let path = temp_state("notshown");
        let o = run(&path, 1000, || Ok(Some(candidate("0.6.0"))), |_| false);
        assert!(matches!(o, Outcome::NotShown(_)));
        // 確かめた時刻を書いていないので、1 日たっていなくても、また確かめて知らせる
        assert_eq!(State::load(&path), State::default());
        let o = run(&path, 1001, || Ok(Some(candidate("0.6.0"))), |_| true);
        assert!(matches!(o, Outcome::Notified(_)));
    }

    #[test]
    fn 知らせている間に押されたあとでを残す() {
        let path = temp_state("snooze-while-notifying");
        let version = Version::parse("0.6.0").unwrap();
        let o = run(
            &path,
            1000,
            || Ok(Some(candidate("0.6.0"))),
            |c| {
                // 通知の「あとで」(別のプロセスの `--link`)が、先に記録を書いた
                let mut s = State::load(&path);
                s.snooze(&c.version);
                s.save(&path).unwrap();
                true
            },
        );
        assert!(matches!(o, Outcome::Notified(_)));
        let s = State::load(&path);
        assert!(!s.show_in_settings(&version));
        assert!(!s.should_notify(&version));
        assert_eq!(s.last_check, Some(1000));
    }

    #[test]
    fn あとでを押した版は知らせない() {
        let path = temp_state("snooze");
        let mut s = State::default();
        s.snooze(&Version::parse("0.6.0").unwrap());
        s.save(&path).unwrap();
        let o = run(
            &path,
            1000,
            || Ok(Some(candidate("0.6.0"))),
            |_| panic!("知らせてはいけない"),
        );
        assert!(matches!(o, Outcome::AlreadyNotified));
    }

    #[test]
    fn 知らせた版を設定画面のために残す() {
        let path = temp_state("found");
        run(&path, 1000, || Ok(Some(candidate("0.6.0"))), |_| true);
        assert_eq!(State::load(&path).found, Some(candidate("0.6.0")));
        run(
            &path,
            1000 + CHECK_INTERVAL_SECS,
            || Ok(None),
            |_| panic!("知らせてはいけない"),
        );
        assert_eq!(State::load(&path).found, None);
    }

    #[test]
    fn 設定画面で確かめても_あとでと通知の記録は残る() {
        let path = temp_state("refresh");
        let mut s = State::default();
        s.snooze(&Version::parse("0.6.0").unwrap());
        s.save(&path).unwrap();
        let s = refresh(&path, 1000, || Ok(Some(candidate("0.6.0")))).unwrap();
        assert_eq!(s, State::load(&path));
        assert_eq!(s.last_check, Some(1000));
        assert_eq!(s.found, Some(candidate("0.6.0")));
        assert!(!s.show_in_settings(&Version::parse("0.6.0").unwrap()));
        // 読めなかったときは、前の記録のまま
        assert!(refresh(&path, 2000, || Err(UpdateError::Parse("x".into()))).is_err());
        assert_eq!(State::load(&path), s);
    }
}
