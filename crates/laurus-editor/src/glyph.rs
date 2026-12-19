macro_rules! glyphs {
    ($($name:ident = $glyph:literal;)*) => {
        $(pub const $name: &str = $glyph;)*

        #[cfg(test)]
        const ALL: &[&str] = &[$($glyph,)*];
    };
}

glyphs! {
    SCENE = "🗀";
    MODEL = "📦";
    SOUND = "🔊";
    SCRIPT = "🖹";
    VIEW = "🎥";
    LAMP = "💡";
    WALKER = "🚶";
    SOLID = "◻";
    PLAIN = "○";
    PANEL = "▣";
    WORDS = "🔤";
    BUTTON = "👆";
    PICTURE = "🖼";
    WHOLE = "🌐";
    OPEN = "⏷";
    SHUT = "⏵";
    REMOVE = "🗙";
    AGAIN = "⟳";
    PLAY = "▶";
    STOP = "⏹";
    PAUSE = "⏸";
    MARKS = "◎";
    UNSAVED = "•";
    MORE = "…";
}

#[cfg(test)]
mod tests {
    use egui::{Context, FontId, RawInput};

    use super::ALL;

    #[test]
    fn the_fonts_have_every_glyph_that_is_shown() {
        let context = Context::default();
        let mut missing = Vec::new();

        let mut output = context.run_ui(RawInput::default(), |ui| {
            ui.fonts_mut(|fonts| {
                missing = ALL
                    .iter()
                    .filter(|glyph| !fonts.has_glyphs(&FontId::proportional(13.0), glyph))
                    .collect();
            });
        });

        output.textures_delta.clear();

        assert!(missing.is_empty(), "{missing:?}");
    }
}
