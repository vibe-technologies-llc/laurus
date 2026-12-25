pub struct EmbeddedFont {
    pub family: &'static str,
    pub copyright: Option<&'static str>,
    pub licence: &'static str,
    pub bytes: &'static [u8],
}

pub const INTER_FONT: EmbeddedFont = EmbeddedFont {
    family: "Inter",
    copyright: None,
    licence: include_str!("../fonts/Inter-LICENSE.txt"),
    bytes: include_bytes!("../fonts/Inter-Regular.ttf"),
};

pub const SIGN_FONTS: [EmbeddedFont; 2] = [
    EmbeddedFont {
        family: "Noto Emoji",
        copyright: Some("Copyright 2013 Google Inc. All Rights Reserved."),
        licence: include_str!("../fonts/NotoEmoji-LICENSE.txt"),
        bytes: epaint_default_fonts::NOTO_EMOJI_REGULAR,
    },
    EmbeddedFont {
        family: "emoji-icon-font",
        copyright: None,
        licence: include_str!("../fonts/EmojiIconFont-LICENSE.txt"),
        bytes: epaint_default_fonts::EMOJI_ICON,
    },
];

pub fn embedded_fonts() -> impl Iterator<Item = &'static EmbeddedFont> {
    std::iter::once(&INTER_FONT).chain(&SIGN_FONTS)
}
