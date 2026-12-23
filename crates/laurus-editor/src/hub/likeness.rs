use egui::{
    Align2, Color32, ColorImage, CornerRadius, Rect, TextStyle, TextureHandle, TextureOptions, Ui,
    epaint::RectShape, pos2,
};

use crate::look;

const OF_WHAT_DOES_NOT_OPEN: f32 = 0.4;

pub enum Likeness {
    Nothing,
    Read(ColorImage),
    Shown(TextureHandle),
}

fn covering(picture: f32, well: f32) -> Rect {
    if picture > well {
        let kept = well / picture;

        Rect::from_min_max(pos2((1.0 - kept) / 2.0, 0.0), pos2((1.0 + kept) / 2.0, 1.0))
    } else {
        let kept = picture / well;

        Rect::from_min_max(pos2(0.0, (1.0 - kept) / 2.0), pos2(1.0, (1.0 + kept) / 2.0))
    }
}

impl Likeness {
    pub fn of(read: Option<ColorImage>) -> Self {
        read.map_or(Self::Nothing, Self::Read)
    }

    fn texture(&mut self, ui: &Ui, named: &str) -> Option<&TextureHandle> {
        if let Self::Read(image) = self {
            let shown = ui
                .ctx()
                .load_texture(named, image.clone(), TextureOptions::LINEAR);

            *self = Self::Shown(shown);
        }

        match self {
            Self::Shown(shown) => Some(shown),
            Self::Nothing | Self::Read(_) => None,
        }
    }

    pub fn show(
        &mut self,
        ui: &Ui,
        (well, round): (Rect, CornerRadius),
        named: &str,
        (instead, opens): (&str, bool),
    ) {
        ui.painter().rect_filled(well, round, look::INPUT);

        let Some(shown) = self.texture(ui, named) else {
            ui.painter().text(
                well.center(),
                Align2::CENTER_CENTER,
                instead,
                TextStyle::Small.resolve(ui.style()),
                look::DIM,
            );

            return;
        };

        let tint = if opens {
            Color32::WHITE
        } else {
            Color32::WHITE.gamma_multiply(OF_WHAT_DOES_NOT_OPEN)
        };
        let [across, down] = shown.resolution().map(|side| side.max(1) as f32);

        let uv = covering(across / down, well.width() / well.height().max(1.0));

        ui.painter()
            .add(RectShape::filled(well, round, tint).with_texture(shown.id(), uv));
    }
}
