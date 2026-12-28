use std::collections::BTreeSet;

use egui::{
    Area, Atoms, FontId, Frame, Id as Salt, Key, Modifiers, Order, PointerButton, Rect, Response,
    RichText, ScrollArea, Sense, Ui, pos2, vec2,
};
use laurus_runtime::{Lack, Language, MadeUp, settings::name_of_a_language};

use crate::{
    files::OfAVoice,
    look::{self, Marked},
    speaking::Speaking,
};

const ROWS_OFFERED: f32 = 8.0;
const MOST_OFFERED: usize = 200;
const LABEL_SHARE: f32 = 0.5;
const FILES_NAMED: usize = 5;
const LACKS_NAMED: usize = 12;
const A_VOICE_IN_ANOTHER_LANGUAGE: &str =
    "line.de.ogg beside line.ogg is heard for it where the voices are in German";
const WHAT_IS_LONGER_SHOWS: &str = "The words of the language the project is made in, a third longer and between brackets: what has no accents is in no table, and what lacks its last bracket does not fit";
const WHAT_IS_TURNED_SHOWS: &str = "The words of the language the project is made in, each read from the right, to see how the interface is mirrored";
const STEPS: [(Key, isize); 2] = [(Key::ArrowDown, 1), (Key::ArrowUp, -1)];

#[derive(Clone, Copy, Default)]
struct PointedOut(Option<usize>);

fn is_an_isolate(letter: char) -> bool {
    ('\u{2066}'..='\u{2069}').contains(&letter)
}

fn has_the_letters_of(ui: &Ui, says: &str) -> bool {
    let seen: String = says
        .chars()
        .filter(|letter| !is_an_isolate(*letter) && !letter.is_whitespace())
        .collect();
    let font = FontId::proportional(look::BODY);

    ui.fonts_mut(|fonts| fonts.has_glyphs(&font, &seen))
}

fn lacks_of(lacks: &[Lack]) -> Option<String> {
    lacks.iter().find_map(|lack| match lack {
        Lack::Nowhere => Some("No table of words says this key".to_owned()),

        Lack::SaidIn { language, instead } => Some(format!(
            "Not said in {}, shown in {}",
            name_of_a_language(language),
            name_of_a_language(instead)
        )),

        Lack::Ungiven { .. } | Lack::MakesNoSense | Lack::Mark { .. } | Lack::NoColours => None,
    })
}

pub fn what_a_key_says(
    ui: &mut Ui,
    speaking: &Speaking,
    key: &str,
    (given, is_marked): (&str, bool),
    label: f32,
) {
    let answer = speaking.says_as(key, given, is_marked);
    let across = ui.available_width();
    let beside_the_label = |ui: &mut Ui| {
        let (row, response) = ui.allocate_exact_size(vec2(across, look::CONTROL), Sense::hover());

        (row.with_min_x(row.left() + label + look::GAP), response)
    };

    if let Some(says) = &answer.says {
        let (within, response) = beside_the_label(ui);

        look::named(ui, &response, says);
        writes(ui, speaking, within, says);
        response.on_hover_text(format!(
            "What {key} says in {}",
            name_of_a_language(speaking.spoken())
        ));
    }

    if let Some(lacks) = lacks_of(&answer.lacks) {
        let (within, response) = beside_the_label(ui);

        if look::name(ui, within, &lacks, look::WARNING) {
            response.on_hover_text(lacks);
        }
    }
}

pub fn what_egui_cannot_write(ui: &mut Ui, speaking: &mut Speaking, says: &str) {
    if says.is_empty() || has_the_letters_of(ui, says) {
        return;
    }

    let across = vec2(ui.available_width(), look::CONTROL);
    let (row, response) = ui.allocate_exact_size(across, Sense::hover());

    look::named(ui, &response, says);
    speaking.wants_drawn(says);
    writes(ui, speaking, row, says);
}

fn writes(ui: &Ui, speaking: &Speaking, within: Rect, says: &str) {
    if has_the_letters_of(ui, says) {
        look::name(ui, within, says, look::DIM);

        return;
    }

    let Some(drawn) = speaking.drawn(says) else {
        return;
    };

    let pixels_a_point = ui.pixels_per_point();
    let size = drawn.texture.resolution_vec2() / pixels_a_point;
    let left = if drawn.runs_left {
        within.right() - size.x
    } else {
        within.left()
    };

    let at = [left, within.center().y - size.y * 0.5]
        .map(|part| (part * pixels_a_point).round() / pixels_a_point);

    ui.painter_at(within).image(
        drawn.texture.id(),
        Rect::from_min_size(pos2(at[0], at[1]), size),
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        look::DIM,
    );
}

fn offered<'a>(speaking: &'a Speaking, typed: &str, held: &str) -> Vec<&'a str> {
    let sought = if typed == held { "" } else { typed };
    let mut offered: Vec<&str> = speaking
        .speech
        .keys()
        .into_iter()
        .filter(|key| key.contains(sought) && *key != typed)
        .collect();

    offered.sort_by_key(|key| !key.starts_with(sought));
    offered.truncate(MOST_OFFERED);

    offered
}

pub struct Keys<'a> {
    offered: Vec<&'a str>,
    pointed_out: Option<usize>,
    salt: Salt,
}

impl<'a> Keys<'a> {
    pub fn offered(
        ui: &Ui,
        speaking: &'a Speaking,
        field: Salt,
        (typed, held): (&str, &str),
    ) -> Option<Self> {
        let salt = field.with("offered");

        if !look::is_typed_in(ui, field) {
            ui.data_mut(|data| data.remove_temp::<PointedOut>(salt));

            return None;
        }

        let offered = offered(speaking, typed, held);
        let last = offered.len().checked_sub(1)?;
        let PointedOut(before) = ui.data(|data| data.get_temp(salt)).unwrap_or_default();

        let pointed_out = STEPS.into_iter().fold(before, |at, (key, step)| {
            if !ui.input_mut(|input| input.consume_key(Modifiers::NONE, key)) {
                return at;
            }

            Some(match at {
                Some(at) => at.saturating_add_signed(step).min(last),
                None if step > 0 => 0,
                None => last,
            })
        });
        let pointed_out = pointed_out.map(|at| at.min(last));

        ui.data_mut(|data| data.insert_temp(salt, PointedOut(pointed_out)));

        Some(Self {
            offered,
            pointed_out,
            salt,
        })
    }

    pub fn taken(
        self,
        ui: &Ui,
        speaking: &Speaking,
        typed_in: &Response,
        is_marked: bool,
    ) -> Option<String> {
        let is_given = ui.input(|input| input.key_pressed(Key::Enter));

        if is_given && let Some(at) = self.pointed_out {
            return self.offered.get(at).map(|key| (*key).to_owned());
        }

        let mut taken = None;
        let room = typed_in.rect;

        Area::new(self.salt)
            .order(Order::Foreground)
            .fixed_pos(room.left_bottom() + vec2(0.0, look::TIGHT))
            .constrain(true)
            .show(ui.ctx(), |ui| {
                Frame::menu(ui.style()).show(ui, |ui| {
                    ui.set_width(look::MENU);
                    ui.spacing_mut().item_spacing.y = 0.0;

                    ScrollArea::vertical()
                        .max_height(look::ROW * ROWS_OFFERED)
                        .show_rows(ui, look::ROW, self.offered.len(), |ui, rows| {
                            for at in rows {
                                let is_pointed_out = self.pointed_out == Some(at);

                                if row(ui, speaking, self.offered[at], is_pointed_out, is_marked) {
                                    taken = Some(self.offered[at].to_owned());
                                }
                            }
                        });
                });
            });

        taken
    }
}

fn row(ui: &mut Ui, speaking: &Speaking, key: &str, is_pointed_out: bool, is_marked: bool) -> bool {
    let room = vec2(ui.available_width(), look::ROW);
    let (rect, response) = ui.allocate_exact_size(room, Sense::CLICK);
    let inner = rect.shrink2(vec2(look::PAD, 0.0));
    let label = inner.with_max_x(inner.left() + inner.width() * LABEL_SHARE);
    let marked = if is_pointed_out {
        Marked::Chosen
    } else {
        Marked::Not
    };

    look::named(ui, &response, key);
    look::band(ui, &response, marked);
    look::name(ui, label, key, look::TEXT);

    if let Some(says) = speaking.says_as(key, "", is_marked).says
        && has_the_letters_of(ui, &says)
    {
        let detail = inner.with_min_x(label.right() + look::GAP);

        look::name(ui, detail, &says, look::DIM);
    }

    response.is_pointer_button_down_on()
        && ui.input(|input| input.pointer.button_pressed(PointerButton::Primary))
}

fn said_of_what_is_lacking(lacking: &[String]) -> String {
    let mut lines: Vec<String> = lacking.iter().take(LACKS_NAMED).cloned().collect();

    if let Some(more) = lacking
        .len()
        .checked_sub(LACKS_NAMED)
        .filter(|more| *more > 0)
    {
        lines.push(format!("and {more} more, which laurus words tells"));
    }

    lines.join("\n")
}

pub fn languages(ui: &mut Ui, speaking: &mut Speaking) {
    let spoken = speaking.speech.languages_of_the_game();

    if spoken.is_empty() {
        ui.label(RichText::new("No table of words in the project").color(look::DIM));

        return;
    }

    look::choice(ui, &mut speaking.looked_at_in, None, "As it is made").on_hover_text(
        "The language the project is made in, and while playing the one chosen in Settings",
    );
    ui.separator();

    for language in spoken {
        let lacking = speaking
            .lacking
            .get(language)
            .map_or(&[][..], Vec::as_slice);
        let mut named = Atoms::new(name_of_a_language(language));

        if !lacking.is_empty() {
            named.push_right(
                RichText::new(format!("{} lacking", lacking.len())).color(look::WARNING),
            );
        }

        let chosen = look::choice(ui, &mut speaking.looked_at_in, Some(language), named);

        if !lacking.is_empty() {
            chosen.on_hover_text(said_of_what_is_lacking(lacking));
        }
    }

    ui.separator();

    for made_up in MadeUp::ALL {
        look::choice(
            ui,
            &mut speaking.looked_at_in,
            Some(made_up.language()),
            name_of_a_language(made_up.language()),
        )
        .on_hover_text(match made_up {
            MadeUp::LongerAndAccented => WHAT_IS_LONGER_SHOWS,
            MadeUp::TurnedAround => WHAT_IS_TURNED_SHOWS,
        });
    }
}

pub fn voices(ui: &mut Ui, speaking: &mut Speaking) {
    if speaking.voices.is_empty() {
        ui.label(RichText::new("Every voice is in one language").color(look::DIM))
            .on_hover_text(A_VOICE_IN_ANOTHER_LANGUAGE);

        return;
    }

    look::choice(ui, &mut speaking.voiced_in, None, "Like the words").on_hover_text(
        "The language the words are looked at in, and while playing the one chosen in Settings",
    );
    ui.separator();

    for language in &speaking.voices {
        look::choice(
            ui,
            &mut speaking.voiced_in,
            Some(*language),
            name_of_a_language(language),
        );
    }
}

fn named_in_a_row(languages: &[Language]) -> String {
    languages
        .iter()
        .map(|language| name_of_a_language(language))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn what_voices_it_has(of: &OfAVoice) -> String {
    match of {
        OfAVoice::IsHeardFor { file, language } => {
            format!("Heard for {file} in {}", name_of_a_language(language))
        }

        OfAVoice::IsThereIn { there, lacking } if lacking.is_empty() => {
            format!("Also in {}", named_in_a_row(there))
        }

        OfAVoice::IsThereIn { there, lacking } => format!(
            "Also in {}, not in {}",
            named_in_a_row(there),
            named_in_a_row(lacking)
        ),
    }
}

pub fn voices_of_a_file(ui: &mut Ui, (file, of): (&str, &OfAVoice), label: f32) {
    let across = ui.available_width();
    let (row, response) = ui.allocate_exact_size(vec2(across, look::CONTROL), Sense::hover());
    let within = row.with_min_x(row.left() + label + look::GAP);
    let said = what_voices_it_has(of);

    look::named(ui, &response, &said);

    if look::name(ui, within, &said, look::DIM) {
        response.on_hover_text(format!("{file}: {said}"));
    }
}

pub fn said_of_the_voices_lacking(language: Language, files: &BTreeSet<String>) -> String {
    let named = files
        .iter()
        .take(FILES_NAMED)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    let language = name_of_a_language(language);

    match files.len().saturating_sub(FILES_NAMED) {
        0 => format!("Not heard in {language}: {named}"),
        more => format!("Not heard in {language}: {named} and {more} more"),
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, sync::Arc};

    use egui::{ColorImage, Context, RawInput, Shape, TextureOptions};
    use laurus_runtime::{Speech, Tongue, Vocabulary};

    use super::{
        LACKS_NAMED, row, said_of_the_voices_lacking, said_of_what_is_lacking, what_a_key_says,
    };
    use crate::{
        look,
        speaking::{Drawn, Speaking},
    };

    fn speaking(language: Option<&'static str>) -> Speaking {
        let tongue = |language, body| Tongue {
            language,
            of_the_game: vec![Arc::new(
                Vocabulary::read(&format!("laurus = \"words\"\nversion = 1\n{body}"))
                    .expect("words"),
            )],
            of_the_engine: None,
        };
        let speech = Speech::of(
            vec![
                tongue(
                    "en",
                    "title = \"<b>Fruit</b> << fresh\"\nother = \"<c warn>Gold</c>\"\n",
                ),
                tongue("ar", "title = \"<c warn>فاكهة</c>\"\n"),
            ],
            None,
            [].into(),
        )
        .speaking(language);

        let mut speaking = Speaking::default();

        speaking.speech = speech;

        speaking
    }

    fn texts_in(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
        let mut said = Vec::new();

        for shape in shapes {
            match &shape.shape {
                Shape::Text(text) => said.push(text.galley.text().to_owned()),

                Shape::Vec(nested) => {
                    for shape in nested {
                        if let Shape::Text(text) = shape {
                            said.push(text.galley.text().to_owned());
                        }
                    }
                }

                _ => {}
            }
        }

        said
    }

    fn has_a_mesh(shapes: &[egui::epaint::ClippedShape]) -> bool {
        shapes.iter().any(|shape| match &shape.shape {
            Shape::Mesh(_) => true,
            Shape::Vec(nested) => nested.iter().any(|shape| matches!(shape, Shape::Mesh(_))),
            _ => false,
        })
    }

    #[test]
    fn a_key_preview_and_offered_rows_drop_marks_only_where_marked_is_on() {
        let speaking = speaking(None);
        let draw = |is_marked| {
            let context = Context::default();

            look::dressed(&context);

            let mut output = context.run_ui(RawInput::default(), |ui| {
                what_a_key_says(ui, &speaking, "title", ("", is_marked), 80.0);
                row(ui, &speaking, "other", false, is_marked);
            });

            output.textures_delta.clear();

            texts_in(&output.shapes)
        };

        let marked = draw(true);
        let unmarked = draw(false);

        assert!(
            marked.iter().any(|said| said == "Fruit < fresh"),
            "{marked:?}"
        );
        assert!(marked.iter().any(|said| said == "Gold"), "{marked:?}");
        assert!(
            marked.iter().all(|said| !said.contains("<b>")),
            "{marked:?}"
        );
        assert!(
            unmarked.iter().any(|said| said == "<b>Fruit</b> << fresh"),
            "{unmarked:?}"
        );
        assert!(
            unmarked.iter().any(|said| said == "<c warn>Gold</c>"),
            "{unmarked:?}"
        );
    }

    #[test]
    fn a_drawn_picture_preview_looks_up_the_unmarked_words_where_marked_is_on() {
        let context = Context::default();

        look::dressed(&context);

        let mut speaking = speaking(Some("ar"));

        let texture =
            context.load_texture("arabic", ColorImage::example(), TextureOptions::NEAREST);

        speaking.keep_drawn(
            "فاكهة",
            Drawn {
                texture,
                runs_left: true,
            },
        );

        let draw = |is_marked| {
            let mut output = context.run_ui(RawInput::default(), |ui| {
                what_a_key_says(ui, &speaking, "title", ("", is_marked), 80.0);
            });

            output.textures_delta.clear();

            has_a_mesh(&output.shapes)
        };

        assert!(draw(true));
        assert!(!draw(false));
    }

    #[test]
    fn what_a_language_lacks_is_said_a_line_each_and_no_more_than_fit() {
        let lacking = |count: usize| -> Vec<String> {
            (0..count).map(|at| format!("`{at}` is not said")).collect()
        };

        assert_eq!(
            said_of_what_is_lacking(&lacking(2)),
            "`0` is not said\n`1` is not said"
        );
        assert_eq!(
            said_of_what_is_lacking(&lacking(LACKS_NAMED))
                .lines()
                .count(),
            LACKS_NAMED
        );
        assert!(
            said_of_what_is_lacking(&lacking(LACKS_NAMED + 3))
                .ends_with("\nand 3 more, which laurus words tells")
        );
    }

    #[test]
    fn voices_a_language_lacks_are_said_in_one_line_that_stays_short() {
        let files = |count: usize| {
            (0..count)
                .map(|at| format!("{at}.ogg"))
                .collect::<BTreeSet<_>>()
        };

        assert_eq!(
            said_of_the_voices_lacking("de", &files(2)),
            "Not heard in German: 0.ogg, 1.ogg"
        );
        assert_eq!(
            said_of_the_voices_lacking("de", &files(9)),
            "Not heard in German: 0.ogg, 1.ogg, 2.ogg, 3.ogg, 4.ogg and 4 more"
        );
    }
}
