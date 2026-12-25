use std::path::Path;

use egui::{ComboBox, RichText, ScrollArea, Ui};
use laurus_asset::files;
use laurus_runtime::settings::{
    capitalized, languages, name_of_a_language, scripts_written_in, understood,
};
use laurus_scene::Project;

use crate::{
    dialog::labelled,
    files::{Files, Kind},
    glyph::Icon,
    look,
};

const UNLESS_SAID: &str = "en";
const WRITTEN_WITHOUT_A_FONT: [&str; 3] = ["cyrillic", "greek", "latin"];
const WIDTH_OF_A_CHOICE: f32 = 180.0;
const ROWS_OF_FONTS_SEEN: usize = 4;
const ROWS_BESIDE_THE_FONTS: usize = 4;
const HINT_OF_THE_LANGUAGE: &str =
    "What the game is written in. A word another language lacks is said in it.";
const HINT_OF_A_FONT: &str =
    "The letters of this script are drawn from it, wherever the font of the words has none";
pub const LANGUAGE: &str = "Language";
pub const NEW_FONT: &str = "Font for";
const HINT_OF_THE_SUBTITLES: &str = "What is said beneath a film or a sound is written in it, and in the font of the engine without one";
pub const OF_THE_ENGINE: &str = "Write subtitles in the font of the engine";
pub const SUBTITLE_FONT: &str = "Subtitle font";
pub const CHOOSES_A_FONT: &str = "Choose a font";
pub const VOICES: &str = "Voices";
pub const THOSE_OF_THE_FILES: &str = "Those the files have";
const HINT_OF_THE_VOICES: &str = "The voice languages of the game, which an export goes by";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lettering {
    fonts: Vec<String>,
    script: Option<&'static str>,
}

fn spoken(script: &str) -> String {
    capitalized(&script.replace('-', " "))
}

fn scripts_without_a_font(project: &Project) -> Vec<&'static str> {
    let mut scripts: Vec<&'static str> = Vec::new();

    for script in languages()
        .iter()
        .flat_map(|language| scripts_written_in(language))
    {
        if !project.fonts.contains_key(*script) && !scripts.contains(script) {
            scripts.push(script);
        }
    }

    scripts.sort_unstable_by_key(|script| (WRITTEN_WITHOUT_A_FONT.contains(script), *script));
    scripts
}

fn chosen_among<'a>(
    ui: &mut Ui,
    salt: &str,
    shown: RichText,
    choices: impl IntoIterator<Item = (&'a str, String, bool)>,
) -> Option<&'a str> {
    let mut picked = None;

    ComboBox::from_id_salt(salt)
        .icon(look::chevron)
        .width(WIDTH_OF_A_CHOICE)
        .truncate()
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (choice, said, is_on) in choices {
                if look::toggle(ui, is_on, said).clicked() && !is_on {
                    picked = Some(choice);
                }
            }
        });

    picked
}

fn height_of(rows: usize) -> f32 {
    rows as f32 * (look::CONTROL + look::SMALL)
}

impl Lettering {
    pub fn height(project: &Project) -> f32 {
        height_of(ROWS_BESIDE_THE_FONTS + project.fonts.len().min(ROWS_OF_FONTS_SEEN))
    }

    pub fn among(files: &Files, folder: &Path) -> Self {
        Self {
            fonts: files
                .of(Kind::Font)
                .filter(|found| files::is_file(&folder.join(&found.file)))
                .map(|found| found.file.clone())
                .collect(),
            script: None,
        }
    }

    pub fn rows(&mut self, ui: &mut Ui, project: &mut Project) {
        language(ui, project);

        ScrollArea::vertical()
            .id_salt("fonts")
            .max_height(height_of(ROWS_OF_FONTS_SEEN))
            .auto_shrink([false, true])
            .show(ui, |ui| self.fonts_of_scripts(ui, project));

        self.another(ui, project);
        self.of_the_subtitles(ui, project);
    }

    fn font(&self, ui: &mut Ui, salt: &str, file: Option<&str>) -> Option<&str> {
        let is_there = file.is_none_or(|file| self.fonts.iter().any(|font| font == file));
        let shown = RichText::new(file.unwrap_or(CHOOSES_A_FONT)).color(match file {
            Some(_) if is_there => look::TEXT,
            Some(_) => look::WARNING,
            None => look::DIM,
        });

        chosen_among(
            ui,
            salt,
            shown,
            self.fonts
                .iter()
                .map(|font| (font.as_str(), font.clone(), Some(font.as_str()) == file)),
        )
    }

    fn fonts_of_scripts(&self, ui: &mut Ui, project: &mut Project) {
        let mut taken_away = None;

        for (script, file) in &mut project.fonts {
            labelled(ui, &format!("{} font", spoken(script)), |ui| {
                if let Some(font) = self.font(ui, script, Some(file)) {
                    *file = font.to_owned();
                }

                let removes = format!("Leave {} without a font", spoken(script));

                if look::icon_button(ui, Icon::Remove, &removes)
                    .on_hover_text(removes)
                    .clicked()
                {
                    taken_away = Some(script.clone());
                }

                self.says_what_is_missing(ui, file);
            });
        }

        if let Some(script) = taken_away {
            project.fonts.remove(&script);
        }
    }

    fn says_what_is_missing(&self, ui: &mut Ui, file: &str) {
        if !self.fonts.iter().any(|font| font == file) {
            ui.label(RichText::new("Not among the project's fonts").color(look::WARNING));
        }
    }

    fn of_the_subtitles(&self, ui: &mut Ui, project: &mut Project) {
        labelled(ui, SUBTITLE_FONT, |ui| {
            let of = &mut project.subtitle_font;

            if self.fonts.is_empty() && of.is_none() {
                ui.label(RichText::new("No font is among its files").color(look::DIM));

                return;
            }

            if let Some(font) = self.font(ui, "subtitles", of.as_deref()) {
                *of = Some(font.to_owned());
            }

            let Some(file) = of.clone() else {
                return;
            };

            if look::icon_button(ui, Icon::Remove, OF_THE_ENGINE)
                .on_hover_text(OF_THE_ENGINE)
                .clicked()
            {
                *of = None;
            }

            self.says_what_is_missing(ui, &file);
        })
        .on_hover_text(HINT_OF_THE_SUBTITLES);
    }

    fn another(&mut self, ui: &mut Ui, project: &mut Project) {
        let scripts = scripts_without_a_font(project);
        let Some(first) = scripts.first() else {
            return;
        };

        let script = self
            .script
            .filter(|script| scripts.contains(script))
            .unwrap_or(first);

        labelled(ui, NEW_FONT, |ui| {
            let picked = chosen_among(
                ui,
                "script",
                RichText::new(spoken(script)),
                scripts
                    .iter()
                    .map(|other| (*other, spoken(other), *other == script)),
            );

            if self.fonts.is_empty() {
                ui.label(RichText::new("No font is among its files").color(look::DIM));
            } else if let Some(font) = self.font(ui, "font", None).map(str::to_owned) {
                project.fonts.insert(script.to_owned(), font);
            }

            if let Some(picked) = scripts.iter().find(|script| Some(**script) == picked) {
                self.script = Some(picked);
            }
        })
        .on_hover_text(HINT_OF_A_FONT);
    }
}

fn language(ui: &mut Ui, project: &mut Project) {
    let said = project.language.as_deref();
    let known = understood(said.unwrap_or(UNLESS_SAID));

    let shown = known.map_or_else(
        || RichText::new(format!("{} is not known", said.unwrap_or_default())).color(look::WARNING),
        |code| RichText::new(name_of_a_language(code)),
    );

    labelled(ui, LANGUAGE, |ui| {
        let picked = chosen_among(
            ui,
            "language",
            shown,
            languages().iter().map(|code| {
                (
                    *code,
                    name_of_a_language(code).to_owned(),
                    Some(*code) == known,
                )
            }),
        );

        if let Some(code) = picked {
            project.language = Some(code.to_owned());
        }
    })
    .on_hover_text(HINT_OF_THE_LANGUAGE);
}

fn said_of_a_voice(listed: &str) -> String {
    match languages().iter().find(|code| **code == listed) {
        Some(code) => name_of_a_language(code).to_owned(),
        None => format!("{listed} is not known"),
    }
}

fn takes_or_leaves(listed: &mut Vec<String>, language: &str) {
    if listed.iter().any(|one| one == language) {
        listed.retain(|one| one != language);
    } else {
        listed.push(language.to_owned());
    }
}

pub fn listed_voices(ui: &mut Ui, listed: &mut Vec<String>) {
    let is_all_known = listed
        .iter()
        .all(|one| languages().iter().any(|code| code == one));

    let shown = if listed.is_empty() {
        RichText::new(THOSE_OF_THE_FILES).color(look::DIM)
    } else {
        let said: Vec<String> = listed.iter().map(|one| said_of_a_voice(one)).collect();
        let colour = if is_all_known {
            look::TEXT
        } else {
            look::WARNING
        };

        RichText::new(said.join(", ")).color(colour)
    };
    let unknown: Vec<&str> = listed
        .iter()
        .map(String::as_str)
        .filter(|one| !languages().iter().any(|code| code == one))
        .collect();
    let choices: Vec<(String, String, bool)> = unknown
        .into_iter()
        .chain(languages().iter().copied())
        .map(|code| {
            let is_on = listed.iter().any(|one| one == code);

            (code.to_owned(), said_of_a_voice(code), is_on)
        })
        .collect();

    let mut toggled = None;

    labelled(ui, VOICES, |ui| {
        ComboBox::from_id_salt("voices")
            .icon(look::chevron)
            .width(WIDTH_OF_A_CHOICE)
            .truncate()
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (code, said, is_on) in &choices {
                    if look::toggle(ui, *is_on, said.as_str()).clicked() {
                        toggled = Some(code.clone());
                    }
                }
            });
    })
    .on_hover_text(HINT_OF_THE_VOICES);

    if let Some(language) = toggled {
        takes_or_leaves(listed, &language);
    }
}

#[cfg(test)]
mod tests {
    use super::{said_of_a_voice, takes_or_leaves};

    #[test]
    fn a_voice_is_listed_and_left_out_again_and_an_unknown_one_is_said_to_be() {
        let mut listed = vec!["xx".to_owned()];

        takes_or_leaves(&mut listed, "de");

        assert_eq!(listed, ["xx", "de"]);
        assert_eq!(said_of_a_voice("xx"), "xx is not known");
        assert_eq!(said_of_a_voice("de"), "German");

        takes_or_leaves(&mut listed, "xx");

        assert_eq!(listed, ["de"]);
    }
}
