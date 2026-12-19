//! 起動のときの指定(`--page`)と、ほかのものを開く操作。

use std::path::{Path, PathBuf};

/// 設定画面のページ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Usage,
    Appearance,
    Input,
    Conversion,
    Dictionaries,
    UserWords,
    Learning,
    Update,
    About,
}

impl Page {
    pub const ALL: [Page; 10] = [
        Page::Home,
        Page::Usage,
        Page::Appearance,
        Page::Input,
        Page::Conversion,
        Page::Dictionaries,
        Page::UserWords,
        Page::Learning,
        Page::Update,
        Page::About,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Page::Home => "ホーム",
            Page::Usage => "使い方",
            Page::Appearance => "見た目",
            Page::Input => "入力",
            Page::Conversion => "変換",
            Page::Dictionaries => "辞書パック",
            Page::UserWords => "ユーザー辞書",
            Page::Learning => "学習",
            Page::Update => "更新",
            Page::About => "KinaMoci について",
        }
    }
}

/// 引数から、最初に開くページを読む。指定がない・知らない名前なら `None`(いつものページ)。
pub fn page_from_args(mut args: impl Iterator<Item = String>) -> Option<Page> {
    args.find(|a| a == "--page")?;
    match args.next()?.as_str() {
        "usage" => Some(Page::Usage),
        "about" => Some(Page::About),
        // 以下は、ページごとに開いて確かめるための名前
        "home" => Some(Page::Home),
        "appearance" => Some(Page::Appearance),
        "input" => Some(Page::Input),
        "conversion" => Some(Page::Conversion),
        "dictionaries" => Some(Page::Dictionaries),
        "user-words" => Some(Page::UserWords),
        "learning" => Some(Page::Learning),
        "update" => Some(Page::Update),
        _ => None,
    }
}

/// 復旧のスクリプト。インストール先(`…\KinaMoci\<ハッシュ>\` の隣の `recovery\`)にあるときだけ。
pub fn recovery_script() -> Option<PathBuf> {
    recovery_next_to(&std::env::current_exe().ok()?).filter(|script| script.is_file())
}

fn recovery_next_to(exe: &Path) -> Option<PathBuf> {
    let root = exe.parent()?.parent()?;
    Some(root.join("recovery").join("recover.cmd"))
}

/// エクスプローラーでダブルクリックしたのと同じように開く(スクリプトは、新しいコンソールの窓で動く)。
/// 開けなくても、設定画面はそのまま使える。
pub fn run_like_a_double_click(path: &Path) {
    let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(args: &[&str]) -> Option<Page> {
        page_from_args(args.iter().map(ToString::to_string))
    }

    #[test]
    fn the_page_is_read_from_the_arguments() {
        assert_eq!(page(&["--page", "usage"]), Some(Page::Usage));
        assert_eq!(page(&["--page", "about"]), Some(Page::About));
        assert_eq!(page(&[]), None);
        assert_eq!(page(&["--page"]), None);
        assert_eq!(page(&["--page", "no-such"]), None);
        assert_eq!(page(&["usage"]), None);
    }

    #[test]
    fn the_recovery_script_is_beside_the_version_folder() {
        let exe = Path::new("root")
            .join("abc123")
            .join("kinamoci-settings.exe");
        assert_eq!(
            recovery_next_to(&exe),
            Some(Path::new("root").join("recovery").join("recover.cmd"))
        );
    }
}
