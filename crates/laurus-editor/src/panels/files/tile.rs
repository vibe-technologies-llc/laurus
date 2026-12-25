use egui::{
    Align, Color32, FontId, Rect, Response, StrokeKind, Ui, Vec2,
    emath::GuiRounding as _,
    pos2,
    text::{LayoutJob, TextFormat, TextWrapping},
    vec2,
};

use crate::{
    glyph::Icon,
    look::{self, Marked},
    pictured::Look,
};

const SMALLEST: f32 = 64.0;
const STEP: f32 = 4.0;
const LINE: f32 = 16.0;
const LINES_OF_A_NAME: usize = 2;
const SHARE_OF_AN_ICON: f32 = 0.5;
const LARGEST_ICON: u8 = 3;
const HIGH_OF_A_PICTURE: f32 = 0.75;
const MARK: f32 = 20.0;

pub struct Tile<'a> {
    pub icon: Icon,
    pub name: &'a str,
    pub marked: Marked,
    pub seen_as: Look,
    pub fills: bool,
    pub is_dim: bool,
}

pub fn across(width: f32, wanted: f32) -> (usize, f32) {
    let room = width.max(SMALLEST);
    let columns = ((room + look::GAP) / (wanted + look::GAP)).floor().max(1.0);

    let across = ((room + look::GAP) / columns - look::GAP) / STEP;

    (columns as usize, across.floor().max(1.0) * STEP)
}

fn high_of_a_picture(across: f32) -> f32 {
    ((across - 2.0 * look::SMALL) * HIGH_OF_A_PICTURE).round()
}

pub fn size(across: f32) -> Vec2 {
    let name = LINE * LINES_OF_A_NAME as f32;

    vec2(across, high_of_a_picture(across) + 3.0 * look::SMALL + name)
}

pub fn shows_a_picture(ui: &Ui, room: Rect, texture: egui::TextureId, size: Vec2, fills: bool) {
    let by = room.size() / size;
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

    let (rect, seen) = if fills {
        let times = by.max_elem();
        let shown = room.size() / (size * times);

        (room, Rect::from_center_size(whole.center(), shown))
    } else {
        let rect = Rect::from_center_size(room.center(), size * by.min_elem());

        (rect.round_to_pixels(ui.pixels_per_point()), whole)
    };

    egui::Image::new((texture, size))
        .uv(seen)
        .corner_radius(if fills || rect == room {
            look::ROUND
        } else {
            egui::CornerRadius::ZERO
        })
        .paint_at(ui, rect);
}

fn says_what_it_is(ui: &Ui, picture: Rect, icon: Icon) {
    let mark = Rect::from_min_size(
        picture.left_bottom() + vec2(look::TIGHT, -MARK - look::TIGHT),
        vec2(MARK, MARK),
    );

    ui.painter().rect_filled(mark, look::NESTED, look::GLASS);
    icon.paint(ui.painter(), mark.center(), look::TEXT);
}

fn names(ui: &Ui, within: Rect, name: &str, colour: Color32) -> bool {
    let mut job = LayoutJob::single_section(
        name.to_owned(),
        TextFormat {
            line_height: Some(LINE),
            ..TextFormat::simple(FontId::proportional(look::BODY), colour)
        },
    );

    job.halign = Align::Center;
    job.wrap = TextWrapping {
        max_width: within.width(),
        max_rows: LINES_OF_A_NAME,
        ..TextWrapping::default()
    };

    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let is_cut_short = galley.elided;

    ui.painter().galley(within.center_top(), galley, colour);

    is_cut_short
}

pub fn tile(ui: &Ui, response: &Response, tile: &Tile<'_>) -> bool {
    let Tile {
        icon,
        name,
        marked,
        seen_as,
        fills,
        is_dim,
    } = *tile;
    let rect = response.rect;
    let lifted = response.hovered() || response.is_pointer_button_down_on();
    let is_chosen = marked != Marked::Not;

    let fill = match (is_chosen, lifted) {
        (true, true) => look::CHOSEN.lerp_to_gamma(look::BORDER, 0.5),
        (true, false) => look::CHOSEN,
        (false, true) => look::RAISED,
        (false, false) => Color32::TRANSPARENT,
    };
    let picture = Rect::from_min_size(
        rect.left_top() + Vec2::splat(look::SMALL),
        vec2(
            rect.width() - 2.0 * look::SMALL,
            high_of_a_picture(rect.width()),
        ),
    );
    let named = Rect::from_min_max(
        pos2(picture.left(), picture.bottom() + look::SMALL),
        pos2(picture.right(), rect.bottom()),
    );
    let times = (picture.height() * SHARE_OF_AN_ICON / look::ICON)
        .floor()
        .clamp(1.0, f32::from(LARGEST_ICON)) as u8;
    let (tone, words) = if is_chosen || lifted {
        (look::TEXT, look::BRIGHT)
    } else if is_dim {
        (look::DIM, look::DIM)
    } else {
        (look::QUIET, look::TEXT)
    };

    ui.painter().rect_filled(rect, look::FLOATS, fill);
    ui.painter().rect_filled(picture, look::ROUND, look::INPUT);

    match seen_as {
        Look::Picture { texture, size } => {
            shows_a_picture(ui, picture, texture, size, fills);
            says_what_it_is(ui, picture, icon);
        }

        Look::Icon | Look::Unpictured(_) => {
            icon.paint_times(ui.painter(), picture.center(), tone, times);
        }
    }

    if marked == Marked::Foremost {
        ui.painter().rect_stroke(
            rect,
            look::FLOATS,
            look::hairline(ui.ctx(), look::ACCENT),
            StrokeKind::Inside,
        );
    }

    let is_cut_short = names(ui, named, name, words);

    look::ring(ui, response, rect);

    is_cut_short
}

#[cfg(test)]
mod tests {
    use super::{STEP, across};
    use crate::look;

    #[test]
    fn tiles_fill_the_width_in_whole_steps_and_never_overflow_it() {
        for width in [40.0, 64.0, 200.0, 333.3, 777.0, 1600.0] {
            for wanted in [64.0, 96.0, 160.0] {
                let (columns, across) = across(width, wanted);

                let used = columns as f32 * across + (columns - 1) as f32 * look::GAP;

                assert!(columns >= 1);
                assert_eq!(across % STEP, 0.0, "{width} {wanted}");
                assert!(used <= width.max(64.0) + 1e-3, "{width} {wanted}");
            }
        }
    }
}
