//! 更新の通道(Stable / Beta / Alpha)と、版の名前の読み方。

use semver::Version;

/// どの版まで知らせるか。設定の `update.channel`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Channel {
    /// 正式な版だけ(既定)
    #[default]
    Stable,
    /// 正式な版と `-beta.N`
    Beta,
    /// 正式な版と `-beta.N` と `-alpha.N`
    Alpha,
}

impl Channel {
    /// 設定の文字(`stable`・`beta`・`alpha`)から。ほかの文字なら `None`
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "stable" => Some(Self::Stable),
            "beta" => Some(Self::Beta),
            "alpha" => Some(Self::Alpha),
            _ => None,
        }
    }

    /// 設定に書く文字
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Beta => "beta",
            Self::Alpha => "alpha",
        }
    }

    /// この通道で、その版を知らせてよいか。
    /// 先行版の印は `alpha.N` と `beta.N`(N は数)だけを認め、ほかの印の版は、どの通道でも知らせない
    pub fn accepts(self, version: &Version) -> bool {
        match Stage::of(version) {
            Some(Stage::Stable) => true,
            Some(Stage::Beta) => matches!(self, Self::Beta | Self::Alpha),
            Some(Stage::Alpha) => self == Self::Alpha,
            None => false,
        }
    }
}

/// 版の段階
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Stable,
    Beta,
    Alpha,
}

impl Stage {
    /// 版の印から段階を読む。決まりの外の印(`rc.1`、`beta` だけ、ビルドの印つき)なら `None`
    pub fn of(version: &Version) -> Option<Self> {
        if !version.build.is_empty() {
            return None;
        }
        let pre = version.pre.as_str();
        if pre.is_empty() {
            return Some(Self::Stable);
        }
        let (label, number) = pre.split_once('.')?;
        if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        match label {
            "beta" => Some(Self::Beta),
            "alpha" => Some(Self::Alpha),
            _ => None,
        }
    }
}

/// タグ(`v0.6.0`・`v0.6.0-beta.1`)から版を読む。`v` のないタグや、読めないタグは `None`
pub fn version_from_tag(tag: &str) -> Option<Version> {
    let v = Version::parse(tag.strip_prefix('v')?).ok()?;
    Stage::of(&v).map(|_| v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn 先行版の順は_alpha_beta_正式() {
        assert!(v("0.6.0-alpha.3") < v("0.6.0-beta.1"));
        assert!(v("0.6.0-beta.2") < v("0.6.0"));
        assert!(v("0.6.0-alpha.9") < v("0.6.0-alpha.10"));
        assert!(v("0.5.1") < v("0.6.0-alpha.1"));
    }

    #[test]
    fn 通道ごとに知らせる版() {
        let stable = v("0.6.0");
        let beta = v("0.6.0-beta.1");
        let alpha = v("0.6.0-alpha.1");
        assert!(Channel::Stable.accepts(&stable));
        assert!(!Channel::Stable.accepts(&beta));
        assert!(!Channel::Stable.accepts(&alpha));
        assert!(Channel::Beta.accepts(&beta));
        assert!(!Channel::Beta.accepts(&alpha));
        assert!(Channel::Alpha.accepts(&alpha));
        assert!(Channel::Alpha.accepts(&beta));
        assert!(Channel::Alpha.accepts(&stable));
    }

    #[test]
    fn 決まりの外の印は知らせない() {
        for s in [
            "0.6.0-rc.1",
            "0.6.0-beta",
            "0.6.0-beta.x",
            "0.6.0-beta.1.2",
            "0.6.0+build.1",
        ] {
            assert!(!Channel::Alpha.accepts(&v(s)), "{s}");
        }
    }

    #[test]
    fn タグから版を読む() {
        assert_eq!(version_from_tag("v0.6.0-beta.2"), Some(v("0.6.0-beta.2")));
        assert_eq!(version_from_tag("0.6.0"), None);
        assert_eq!(version_from_tag("v0.6"), None);
        assert_eq!(version_from_tag("v0.6.0-rc.1"), None);
    }

    #[test]
    fn 設定の文字() {
        for c in [Channel::Stable, Channel::Beta, Channel::Alpha] {
            assert_eq!(Channel::parse(c.as_str()), Some(c));
        }
        assert_eq!(Channel::parse("Stable"), None);
        assert_eq!(Channel::default(), Channel::Stable);
    }
}
