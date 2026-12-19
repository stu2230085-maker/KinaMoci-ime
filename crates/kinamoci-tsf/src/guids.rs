//! KinaMoci の TSF の GUID。
//!
//! どれも KinaMoci 専用に作った値で、**変えてはいけない**(変えると、登録済みの別物として扱われる)。

use windows::core::GUID;

/// テキストサービスのクラス ID(COM のクラス)。
pub const CLSID_KINAMOCI: GUID = GUID::from_u128(0x2CAD496E_FA02_4ADF_997C_75CF3CB88486);

/// 言語プロファイル(「日本語 - KinaMoci」)。
pub const GUID_PROFILE: GUID = GUID::from_u128(0xDC28E878_3788_4A7D_83BA_D5D24CA36B83);

/// 入力中(変換前)の文字列の見た目(下線)の ID。
pub const GUID_DISPLAY_ATTRIBUTE_INPUT: GUID =
    GUID::from_u128(0xB84B34BC_7544_4DD5_BF11_0BA1D90875C0);

/// 変換後(候補を選んでいる最中)の文字列の見た目の ID。
pub const GUID_DISPLAY_ATTRIBUTE_CONVERTED: GUID =
    GUID::from_u128(0xB3D5EB27_8050_4757_AB87_ADB64BC65149);

/// 変換中の、選んでいる文節の見た目の ID。
pub const GUID_DISPLAY_ATTRIBUTE_TARGET: GUID =
    GUID::from_u128(0x5E9A2C41_6B0D_4F7E_9C3A_1D8F4B27A6E3);

/// 日本語の言語 ID(LANGID)。
pub const LANGID_JAPANESE: u16 = 0x0411;

/// 言語バーなどに出す名前。
pub const PROFILE_DESCRIPTION: &str = "KinaMoci";

/// COM に登録するときの説明。
pub const CLSID_DESCRIPTION: &str = "KinaMoci Text Service";

/// 半角/全角キー(日本語キーボードでは、`VK_OEM_AUTO` と `VK_OEM_ENLW` が交互に来る)の、予約するキーの ID。
pub const GUID_KEY_HANKAKU_AUTO: GUID = GUID::from_u128(0x686275BB_F77C_432A_ADDD_DFEC993DF9AC);
pub const GUID_KEY_HANKAKU_ENLW: GUID = GUID::from_u128(0x8106082D_200F_430E_88AB_37C6990B4EDD);

/// Alt+半角/全角(英語キーボードの Alt+`)。`VK_KANJI` が Alt つきで来る。
pub const GUID_KEY_ALT_KANJI: GUID = GUID::from_u128(0x45E7C53E_5BEF_473F_B4D4_1BC509A9A023);

/// カタカナひらがなキー(日本語キーボード。`VK_DBE_HIRAGANA` = 0xF2)。日本語をオンにする。Shift つきも。
pub const GUID_KEY_HIRAGANA: GUID = GUID::from_u128(0xD2241B1A_0D4B_4EAC_BAB9_5E6FF7B2B107);
pub const GUID_KEY_SHIFT_HIRAGANA: GUID = GUID::from_u128(0x1BBC10DA_EC77_4565_B091_E0013D36AA93);

/// カタカナのキー(`VK_DBE_KATAKANA` = 0xF1。Shift+カタカナひらがなで来ることがある)。日本語をオンにする。
pub const GUID_KEY_KATAKANA: GUID = GUID::from_u128(0x8D42487D_7295_4105_B95C_66EBE92CA0C1);
pub const GUID_KEY_SHIFT_KATAKANA: GUID = GUID::from_u128(0xEEA091D0_62E9_4972_9B0C_EEAC36560ABC);

/// 英数キー(日本語キーボード。`VK_DBE_ALPHANUMERIC` = 0xF0。Shift つきは CapsLock なので、予約しない)。英語にする。
pub const GUID_KEY_EISU: GUID = GUID::from_u128(0xAEEFC73C_6B6B_4683_A482_E79A2B971937);

/// IME をオン・オフにする専用のキー(`VK_IME_ON` = 0x16、`VK_IME_OFF` = 0x1A。一部のキーボードの「あ」「A」キー)。
pub const GUID_KEY_IME_ON: GUID = GUID::from_u128(0xC63C1FA7_2775_4847_9238_44157D6C30A4);
pub const GUID_KEY_IME_OFF: GUID = GUID::from_u128(0x1DBF3456_6D03_46EB_9875_97D25AD19139);
