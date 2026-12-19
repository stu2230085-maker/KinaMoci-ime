//! Windows の仮想キーコードを、`kinamoci_core::session` の [`KeyEvent`] に直す。

use kinamoci_core::session::{Key, KeyEvent, Modifiers};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardLayout, GetKeyboardState, ToUnicodeEx,
};

/// 仮想キーコード(と、キーボードのスキャンコード)から、キーの種類を決める。
/// Shift・Ctrl・Alt・CapsLock など、それだけでは何も入力しないキーと、IME 用のキーは `None`(IME は、何もしない)。
pub fn to_key(vk: u32, scancode: u32) -> Option<Key> {
    Some(match vk {
        0x08 => Key::Backspace,
        0x09 => Key::Tab,
        0x0D => Key::Enter,
        0x1B => Key::Escape,
        0x20 => Key::Space,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        0x23 => Key::End,
        0x24 => Key::Home,
        0x25 => Key::Left,
        0x26 => Key::Up,
        0x27 => Key::Right,
        0x28 => Key::Down,
        0x2E => Key::Delete,
        // F7。Ctrl+F7 は、ユーザー辞書への登録(Ctrl なしは、ほかの文字の出ないキーと同じ)
        0x76 => Key::F7,
        // 半角/全角キー(VK_KANJI)。入力モードの切り替え
        0x19 => Key::ToggleMode,
        // 変換・無変換。ふつうのキーとして届く(実機で確かめた。変換は、予約キーにはできない)
        0x1C => Key::Henkan,
        0x1D => Key::Muhenkan,
        // Shift・Ctrl・Alt(と、左右)・CapsLock・NumLock・ScrollLock・Windows キー、
        // IME 用のキー(かな・半角/全角など)、IME が処理中のキー、SendInput で送った文字
        0x10
        | 0x11
        | 0x12
        | 0x14
        | 0x90
        | 0x91
        | 0x5B
        | 0x5C
        | 0xA0..=0xA5
        | 0x15..=0x18
        | 0x1A
        | 0x1E
        | 0x1F
        | 0xE5
        | 0xE7
        | 0xF0..=0xF5 => return None,
        // 文字が出るキー(数字・英字・テンキー・記号)
        0x30..=0x39 | 0x41..=0x5A | 0x60..=0x6F | 0xBA..=0xC0 | 0xDB..=0xDF | 0xE2 => {
            translate_char(vk, scancode).map_or(Key::Other, Key::Char)
        }
        _ => Key::Other,
    })
}

/// いまのキーボードの状態(Shift・CapsLock)と配列で、このキーから出る1文字。出なければ `None`(デッドキーなど)。
fn translate_char(vk: u32, scancode: u32) -> Option<char> {
    let mut state = [0u8; 256];
    // SAFETY: `state` は 256 バイトの有効な書き込み先
    unsafe { GetKeyboardState(&mut state) }.ok()?;
    // SAFETY: 引数 0 は「呼び出したスレッド」の意味。ポインターは使わない
    let layout = unsafe { GetKeyboardLayout(0) };
    let mut buffer = [0u16; 8];
    // フラグの 0x4(ビット 2)は、キーボードの状態(デッドキーの待ち状態)を変えない指定
    // SAFETY: `state` と `buffer` は有効な領域。`ToUnicodeEx` は、バッファの長さまでしか書かない
    let n = unsafe { ToUnicodeEx(vk, scancode, &state, &mut buffer, 0x4, Some(layout)) };
    if n == 1 {
        char::from_u32(u32::from(buffer[0]))
    } else {
        None
    }
}

/// 修飾キーの、いまの状態。
pub fn modifiers() -> Modifiers {
    let down = |vk: i32| {
        // SAFETY: 数値を渡して、キーの状態を読むだけ
        (unsafe { GetKeyState(vk) } as u16) & 0x8000 != 0
    };
    // VK_SHIFT = 0x10、VK_CONTROL = 0x11、VK_MENU(Alt)= 0x12
    Modifiers {
        ctrl: down(0x11),
        alt: down(0x12),
        shift: down(0x10),
        keypad: false,
    }
}

/// テンキーの数字・記号のキーか(`VK_NUMPAD0`〜`VK_DIVIDE`)。
fn is_keypad(vk: u32) -> bool {
    (0x60..=0x6F).contains(&vk)
}

/// このキーの、IME への入力。`None` なら、IME は何もしない。
pub fn to_event(vk: u32, scancode: u32) -> Option<KeyEvent> {
    let key = to_key(vk, scancode)?;
    let modifiers = Modifiers {
        keypad: is_keypad(vk),
        ..modifiers()
    };
    with_modifiers(key, modifiers)
}

/// Ctrl・Alt つきの変換・無変換には、まだ動きがないので、IME は何もしない(アプリに渡す)。
fn with_modifiers(key: Key, modifiers: Modifiers) -> Option<KeyEvent> {
    let passed = matches!(key, Key::Henkan | Key::Muhenkan) && (modifiers.ctrl || modifiers.alt);
    (!passed).then(|| KeyEvent::with(key, modifiers))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_numpad_digits_and_symbols_are_keypad_keys() {
        for vk in [0x60, 0x69, 0x6A, 0x6E, 0x6F] {
            assert!(is_keypad(vk), "vk = {vk:#x}");
        }
        for vk in [0x30, 0x39, 0x41, 0x5F, 0x70, 0xBD] {
            assert!(!is_keypad(vk), "vk = {vk:#x}");
        }
    }

    #[test]
    fn editing_and_navigation_keys_are_recognized() {
        let cases = [
            (0x08, Key::Backspace),
            (0x09, Key::Tab),
            (0x0D, Key::Enter),
            (0x1B, Key::Escape),
            (0x20, Key::Space),
            (0x21, Key::PageUp),
            (0x22, Key::PageDown),
            (0x23, Key::End),
            (0x24, Key::Home),
            (0x25, Key::Left),
            (0x26, Key::Up),
            (0x27, Key::Right),
            (0x28, Key::Down),
            (0x2E, Key::Delete),
            (0x76, Key::F7),
        ];
        for (vk, key) in cases {
            assert_eq!(to_key(vk, 0), Some(key), "vk = {vk:#x}");
        }
    }

    #[test]
    fn modifier_and_ime_keys_are_left_alone() {
        for vk in [
            0x10, 0x11, 0x12, 0xA0, 0xA3, 0x14, 0x5B, 0x1A, 0x1E, 0x1F, 0xE5,
        ] {
            assert_eq!(to_key(vk, 0), None, "vk = {vk:#x}");
        }
    }

    #[test]
    fn the_half_width_full_width_key_toggles_the_mode() {
        assert_eq!(to_key(0x19, 0), Some(Key::ToggleMode));
        // 隣の IME 用のキー(かななど)は、これまでどおり、何もしない
        for vk in [0x15, 0x16, 0x17, 0x18, 0x1A] {
            assert_eq!(to_key(vk, 0), None, "vk = {vk:#x}");
        }
    }

    #[test]
    fn henkan_and_muhenkan_are_taken_except_with_ctrl_or_alt() {
        assert_eq!(to_key(0x1C, 0), Some(Key::Henkan));
        assert_eq!(to_key(0x1D, 0), Some(Key::Muhenkan));
        let with = |ctrl, alt, shift| Modifiers {
            ctrl,
            alt,
            shift,
            keypad: false,
        };
        for key in [Key::Henkan, Key::Muhenkan] {
            assert!(with_modifiers(key, with(false, false, false)).is_some());
            assert!(with_modifiers(key, with(false, false, true)).is_some());
            assert!(with_modifiers(key, with(true, false, false)).is_none());
            assert!(with_modifiers(key, with(false, true, false)).is_none());
        }
        assert!(with_modifiers(Key::Space, with(true, false, false)).is_some());
    }

    #[test]
    fn function_keys_are_other() {
        // F1、F12
        for vk in [0x70, 0x7B] {
            assert_eq!(to_key(vk, 0), Some(Key::Other), "vk = {vk:#x}");
        }
    }
}
