use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::Path,
};

use laurus_interface::{Language, Lettering, OF_THE_ENGINE};

use super::{Lacking, WordTables};
use crate::{
    error::Result,
    game::Game,
    interface::font_of,
    mods::is_made_over_a_game,
    speech::SaidByTheProject,
    uses::{Asking, scenes_and_scripts_of},
};

pub const MOST_LETTERS_TOLD: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unasked {
    pub file: String,
    pub key: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unlettered {
    pub language: Language,
    pub script: &'static str,
    pub letters: Vec<char>,
    pub more: usize,
    pub file: String,
    pub key: String,
}

#[derive(Debug, Default)]
pub struct LookedThrough {
    pub lacking: Vec<Lacking>,
    pub unasked: Vec<Unasked>,
    pub unlettered: Vec<Unlettered>,
    pub not_looked_at: Vec<String>,
}

struct Missed {
    letters: BTreeSet<char>,
    file: String,
    key: String,
}

impl fmt::Display for Unasked {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "nothing asks for `{}`", self.key)
    }
}

impl fmt::Display for Unlettered {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            language,
            script,
            letters,
            more,
            key,
            ..
        } = self;
        let letters: Vec<String> = letters.iter().map(char::to_string).collect();

        write!(
            formatter,
            "no font draws the {script} letters {}",
            letters.join(" ")
        )?;

        if *more > 0 {
            write!(formatter, " and {more} more")?;
        }

        write!(formatter, " of `{language}`, as in `{key}`")
    }
}

impl WordTables {
    pub fn looked_through(&self) -> Result<LookedThrough> {
        let asking = self.asking()?;

        Ok(LookedThrough {
            lacking: self.lacking(),
            unasked: self.unasked(&asking),
            unlettered: self.unlettered(&asking),
            not_looked_at: self.heard_only_elsewhere(),
        })
    }

    pub(super) fn asking(&self) -> Result<Asking> {
        let files = scenes_and_scripts_of(&self.folder, self.opened.as_ref())?;
        let registry = Game::default().registry().clone();

        let mut asking = Asking::of(&files, (&registry, Path::new(&self.folder)));

        if let Some(opened) = &self.opened {
            asking.takes_what_the_code_asks_for(&opened.project.keys_in_code);
        }

        Ok(asking)
    }

    fn unasked(&self, asking: &Asking) -> Vec<Unasked> {
        if is_made_over_a_game(&self.folder) {
            return Vec::new();
        }

        let of_the_packs: BTreeSet<&str> = self
            .tables
            .iter()
            .filter(|table| table.is_of_a_pack)
            .flat_map(|table| table.words.keys())
            .collect();
        let nothing_asks: BTreeSet<&str> = self
            .ours()
            .flat_map(|table| table.words.keys())
            .filter(|key| !key.starts_with(OF_THE_ENGINE))
            .filter(|key| !of_the_packs.contains(key) && !asking.asks_for(key))
            .collect();

        nothing_asks
            .into_iter()
            .map(|key| Unasked {
                file: self.named(&self.place_of(self.made_in, key)),
                key: key.to_owned(),
            })
            .collect()
    }

    fn lettering(&self, asking: &Asking) -> Lettering {
        let project = SaidByTheProject::of(self.opened.as_ref());
        let mut lettering = Lettering::of(&project.fonts);

        let named: BTreeSet<&String> = project
            .fonts
            .values()
            .chain(&asking.fonts)
            .chain([&project.subtitle_font])
            .filter(|name| !name.is_empty())
            .collect();

        for name in named {
            match font_of(&self.roots, name) {
                Ok(bytes) => {
                    lettering.given(name, bytes);
                }

                Err(error) => tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "letters are looked for without a font"
                ),
            }
        }

        lettering
    }

    fn unlettered(&self, asking: &Asking) -> Vec<Unlettered> {
        let mut lettering = self.lettering(asking);
        let mut missed: BTreeMap<(Language, &'static str), Missed> = BTreeMap::new();

        for table in &self.tables {
            for key in table.words.keys() {
                let Some(saying) = table.words.says(key) else {
                    continue;
                };

                for text in saying.said_apart_from_values_and_marks() {
                    for unwritten in lettering.missed_in(&text) {
                        missed
                            .entry((table.language, unwritten.script))
                            .or_insert_with(|| Missed {
                                letters: BTreeSet::new(),
                                file: self.named(&table.path),
                                key: key.to_owned(),
                            })
                            .letters
                            .insert(unwritten.letter);
                    }
                }
            }
        }

        missed
            .into_iter()
            .map(
                |((language, script), Missed { letters, file, key })| Unlettered {
                    language,
                    script,
                    more: letters.len().saturating_sub(MOST_LETTERS_TOLD),
                    letters: letters.into_iter().take(MOST_LETTERS_TOLD).collect(),
                    file,
                    key,
                },
            )
            .collect()
    }
}
