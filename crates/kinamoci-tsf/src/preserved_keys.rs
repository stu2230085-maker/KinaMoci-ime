//! 予約するキー(TSF の「preserved key」)。入力モードを変える IME 用のキーは、これで受け取る。
//!
//! 日本語キーボード(106)の IME 用のキーは、`VK_KANJI` などではなく、専用の番号を送る(実機の kbd106 で確かめた):
//! - 半角/全角: `VK_OEM_AUTO`(0xF3)と `VK_OEM_ENLW`(0xF4)を、交互に送る → 切り替え
//! - カタカナひらがな: `VK_DBE_HIRAGANA`(0xF2)→ 日本語をオン
//! - 英数: `VK_DBE_ALPHANUMERIC`(0xF0)→ 英語(Shift+英数は CapsLock なので、予約しない)
//!
//! ふつうのキーの受け口(`OnKeyDown`)では扱わず(`keys.rs` は無視する)、ここで予約して、`OnPreservedKey` で受け取る。
//! 予約したキーは、入力中でもそうでなくても、アプリには渡らない。

use kinamoci_core::session::Mode;
use windows::Win32::UI::TextServices::{
    ITfKeystrokeMgr, TF_MOD_ALT, TF_MOD_SHIFT, TF_PRESERVEDKEY,
};
use windows::core::GUID;

use crate::com::call;
use crate::guids::{
    GUID_KEY_ALT_KANJI, GUID_KEY_EISU, GUID_KEY_HANKAKU_AUTO, GUID_KEY_HANKAKU_ENLW,
    GUID_KEY_HIRAGANA, GUID_KEY_IME_OFF, GUID_KEY_IME_ON, GUID_KEY_KATAKANA,
    GUID_KEY_SHIFT_HIRAGANA, GUID_KEY_SHIFT_KATAKANA,
};
use crate::log::log;

/// 予約したキーで、することの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// 日本語と英語を切り替える(半角/全角)
    Toggle,
    /// 日本語(ひらがな)にする。すでに日本語なら、何もしない
    On,
    /// 英語(直接入力)にする。すでに英語なら、何もしない
    Off,
}

impl Action {
    /// このキーで、するモード。切り替えなら `None`。
    pub fn target(self) -> Option<Mode> {
        match self {
            Action::Toggle => None,
            Action::On => Some(Mode::Hiragana),
            Action::Off => Some(Mode::Direct),
        }
    }
}

/// 予約するキー(ID、仮想キー、修飾キー、すること)。
const KEYS: [(GUID, u32, u32, Action); 10] = [
    (GUID_KEY_HANKAKU_AUTO, 0xF3, 0, Action::Toggle),
    (GUID_KEY_HANKAKU_ENLW, 0xF4, 0, Action::Toggle),
    (GUID_KEY_ALT_KANJI, 0x19, TF_MOD_ALT, Action::Toggle),
    (GUID_KEY_HIRAGANA, 0xF2, 0, Action::On),
    (GUID_KEY_SHIFT_HIRAGANA, 0xF2, TF_MOD_SHIFT, Action::On),
    (GUID_KEY_KATAKANA, 0xF1, 0, Action::On),
    (GUID_KEY_SHIFT_KATAKANA, 0xF1, TF_MOD_SHIFT, Action::On),
    (GUID_KEY_EISU, 0xF0, 0, Action::Off),
    (GUID_KEY_IME_ON, 0x16, 0, Action::On),
    (GUID_KEY_IME_OFF, 0x1A, 0, Action::Off),
];

/// `guid` のキーで、すること。予約したキーでなければ `None`。
pub fn action(guid: &GUID) -> Option<Action> {
    KEYS.iter()
        .find(|(known, _, _, _)| known == guid)
        .map(|(_, _, _, action)| *action)
}

/// キーを予約する(`Activate`)。失敗しても、入力は続けられるので、ログに書くだけ。
pub fn preserve(keystroke: &ITfKeystrokeMgr, client_id: u32) {
    let description: Vec<u16> = "KinaMoci: input mode".encode_utf16().collect();
    for (guid, vk, modifiers, _) in KEYS {
        let key = TF_PRESERVEDKEY {
            uVKey: vk,
            uModifiers: modifiers,
        };
        if let Err(e) = call!(keystroke.PreserveKey(client_id, &guid, &key, &description)) {
            log!("could not preserve the key {vk:#x}: {e}");
        }
    }
}

/// 予約を取り消す(`Deactivate`)。
pub fn unpreserve(keystroke: &ITfKeystrokeMgr) {
    for (guid, vk, modifiers, _) in KEYS {
        let key = TF_PRESERVEDKEY {
            uVKey: vk,
            uModifiers: modifiers,
        };
        let _ = call!(keystroke.UnpreserveKey(&guid, &key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys_for(action: Action) -> Vec<(u32, u32)> {
        KEYS.iter()
            .filter(|(_, _, _, a)| *a == action)
            .map(|(_, vk, m, _)| (*vk, *m))
            .collect()
    }

    #[test]
    fn the_japanese_keyboards_toggle_key_is_reserved() {
        assert_eq!(
            keys_for(Action::Toggle),
            [(0xF3, 0), (0xF4, 0), (0x19, TF_MOD_ALT)]
        );
        assert_eq!(action(&GUID_KEY_HANKAKU_ENLW), Some(Action::Toggle));
        assert_eq!(action(&GUID::zeroed()), None);
    }

    #[test]
    fn hiragana_turns_japanese_on_and_eisu_turns_it_off() {
        assert_eq!(
            keys_for(Action::On),
            [
                (0xF2, 0),
                (0xF2, TF_MOD_SHIFT),
                (0xF1, 0),
                (0xF1, TF_MOD_SHIFT),
                (0x16, 0)
            ]
        );
        // Shift+英数は CapsLock。予約しない
        assert_eq!(keys_for(Action::Off), [(0xF0, 0), (0x1A, 0)]);
    }

    #[test]
    fn every_key_has_its_own_id() {
        for (i, (a, _, _, _)) in KEYS.iter().enumerate() {
            for (b, _, _, _) in &KEYS[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }

    #[test]
    fn on_and_off_name_their_mode() {
        assert_eq!(Action::On.target(), Some(Mode::Hiragana));
        assert_eq!(Action::Off.target(), Some(Mode::Direct));
        assert_eq!(Action::Toggle.target(), None);
    }

    #[test]
    fn reserved_keys_are_not_ordinary_keys() {
        // 同じキーを、ふつうのキーとしては扱わない(2 回処理しないように)
        for (_, vk, _, _) in KEYS {
            if vk != 0x19 {
                assert_eq!(crate::keys::to_key(vk, 0), None, "vk = {vk:#x}");
            }
        }
    }
}
