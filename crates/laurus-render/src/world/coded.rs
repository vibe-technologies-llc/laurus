use std::collections::{BTreeMap, BTreeSet};

use super::{
    CUT_BY_CHANCE, CUT_BY_CODE, CodedMaterial, ColoursIn, Loader, Material, MaterialId,
    MaterialNumber, NO_TEXTURE, ParcelId, RoughnessIn, TextureId, ValueRow, World, put_at,
    slot_among,
    uncommon::{SEEPS, as_common},
    written,
};
use crate::{
    coded::CodeId,
    error::{Error, Result},
    placings::Placings,
    shaders,
};

pub(super) const CODED: u32 = 1 << 26;
pub(super) const WORDS_OF_A_ROW: usize = size_of::<shaders::Material>() / size_of::<u32>();
const MOST_ROWS: usize = 4;
pub const MOST_WORDS_OF_VALUES: usize = MOST_ROWS * WORDS_OF_A_ROW;

const HELD_IN_THE_WORKING_SPACE: u32 = 1;
const HELD_AS_RELIEF: u32 = 4;
const HELD_WITH_ROUGHNESS_IN_GREEN: u32 = 8;
const HELD_IN_DISPLAY_P3: u32 = 32;

pub(super) type RowWords = [u32; WORDS_OF_A_ROW];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureHolds {
    Data,
    Colour(ColoursIn),
    Relief,
    Finish(RoughnessIn),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    Word(u32),
    Picture {
        texture: Option<TextureId>,
        holds: PictureHolds,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Works<'a> {
    pub code: &'a CodeId,
    pub values: &'a [Value],
}

#[derive(Clone, Copy, Debug)]
pub struct Reworded<'a> {
    pub by: ParcelId,
    pub material: MaterialId,
    pub words: &'a [(u32, u32)],
}

impl PictureHolds {
    const fn in_a_word(self) -> u32 {
        match self {
            Self::Data | Self::Colour(ColoursIn::Bt709) | Self::Finish(RoughnessIn::Red) => 0,
            Self::Colour(ColoursIn::Working) => HELD_IN_THE_WORKING_SPACE,
            Self::Colour(ColoursIn::DisplayP3) => HELD_IN_DISPLAY_P3,
            Self::Relief => HELD_AS_RELIEF,
            Self::Finish(RoughnessIn::Green) => HELD_WITH_ROUGHNESS_IN_GREEN,
        }
    }
}

pub(super) fn words_of(row: &shaders::Material) -> RowWords {
    let bytes = row.bytes();
    let (words, _) = bytes.as_chunks::<4>();
    let mut written = [0; WORDS_OF_A_ROW];

    for (written, word) in written.iter_mut().zip(words) {
        *written = u32::from_ne_bytes(*word);
    }

    written
}

pub(super) fn row_of(words: &RowWords) -> shaders::Material {
    let mut left = words.iter().copied();

    let mut word = || left.next().unwrap_or_default();

    macro_rules! float {
        () => {
            f32::from_bits(word())
        };
    }

    shaders::Material {
        colour: [float!(), float!(), float!(), float!()],
        surface: [float!(), float!(), float!()],
        gloss: float!(),
        glow: [float!(), float!(), float!()],
        relief: float!(),
        cut_below: float!(),
        transmission: float!(),
        colour_texture: word(),
        surface_texture: word(),
        glow_texture: word(),
        relief_texture: word(),
        flags: word(),
        ground: word(),
        absorbed: [float!(), float!(), float!()],
        reflects: float!(),
        lets_through: float!(),
        reflected: [float!(), float!(), float!()],
        strength_texture: word(),
        reflected_texture: word(),
        occlusion_texture: word(),
        occlusion: float!(),
        laid: [float!(), float!(), float!(), float!()],
    }
}

struct Row {
    held: shaders::Material,
    pictures: u64,
}

fn rows_of(values: &[Value], textures: &[laurus_vk::Texture]) -> Result<Vec<Row>> {
    let mut words = Vec::new();
    let mut pictures = Vec::new();

    for value in values {
        match value {
            Value::Word(word) => words.push(*word),

            Value::Picture { texture, holds } => {
                pictures.push(words.len());
                words.extend([
                    texture.map_or(Ok(NO_TEXTURE), |texture| {
                        slot_among(textures, Some(texture))
                    })?,
                    holds.in_a_word(),
                ]);
            }
        }
    }

    if words.len() > MOST_WORDS_OF_VALUES {
        return Err(Error::TooManyValues {
            words: words.len(),
            most: MOST_WORDS_OF_VALUES,
        });
    }

    words.resize(
        words.len().max(1).next_multiple_of(WORDS_OF_A_ROW),
        Default::default(),
    );

    Ok(words
        .as_chunks::<WORDS_OF_A_ROW>()
        .0
        .iter()
        .enumerate()
        .map(|(row, words)| Row {
            held: row_of(words),
            pictures: pictures
                .iter()
                .filter(|at| **at / WORDS_OF_A_ROW == row)
                .map(|at| 1_u64 << (at % WORDS_OF_A_ROW))
                .sum(),
        })
        .collect())
}

#[derive(Default)]
pub(super) struct Holing {
    turn: u64,
    holed_at: BTreeMap<u32, u64>,
}

impl Holing {
    fn holes_anew(&mut self, materials: impl IntoIterator<Item = u32>) {
        let mut materials = materials.into_iter().peekable();

        if materials.peek().is_none() {
            return;
        }

        self.turn += 1;

        for material in materials {
            self.holed_at.insert(material, self.turn);
        }
    }
}

fn cut_as(flags: u32, code: &CodeId) -> u32 {
    let otherwise = if flags & CUT_BY_CODE == 0 {
        flags
    } else {
        flags & !(CUT_BY_CHANCE | CUT_BY_CODE)
    };

    if code.code().cuts() {
        otherwise | CUT_BY_CHANCE | CUT_BY_CODE
    } else {
        otherwise
    }
}

fn seeping_as(flags: u32, code: &CodeId) -> u32 {
    if code.code().seeps() {
        flags | SEEPS
    } else {
        flags
    }
}

fn working_by(looks: &shaders::Material, code: &CodeId, rows: &[ValueRow]) -> shaders::Material {
    let row = |at: usize| {
        rows.get(at)
            .or_else(|| rows.first())
            .map_or(0.0, |row| row.numbered.number as f32)
    };

    shaders::Material {
        flags: seeping_as(cut_as(as_common(looks.flags & !CODED), code), code),
        ground: code.number(),
        absorbed: [row(0), row(1), row(2)],
        reflected: [row(3), 0.0, 0.0],
        transmission: 0.0,
        lets_through: 0.0,
        glow: [0.0; 3],
        ..*looks
    }
}

fn coded_as(
    works: Works<'_>,
    textures: &[laurus_vk::Texture],
    number: impl Fn() -> MaterialNumber,
) -> Result<(CodedMaterial, Vec<shaders::Material>)> {
    let (rows, held) = rows_of(works.values, textures)?
        .into_iter()
        .map(|Row { held, pictures }| {
            (
                ValueRow {
                    numbered: number(),
                    pictures,
                },
                held,
            )
        })
        .unzip();

    Ok((
        CodedMaterial {
            code: works.code.clone(),
            rows,
        },
        held,
    ))
}

impl Loader {
    pub fn coded(&mut self, until_it_works: &Material, works: Works<'_>) -> Result<MaterialId> {
        let looks = written(until_it_works, &self.textures)?;
        let (coded, rows) = coded_as(works, &self.textures, || self.numbers.material())?;
        let index = self.materials.len() as u32;

        self.materials.push((
            self.numbers.material(),
            working_by(&looks, works.code, &coded.rows),
        ));
        self.coded.push((index, coded, rows));

        Ok(MaterialId(index))
    }
}

impl World {
    pub(crate) const fn holed(&self) -> u64 {
        self.holing.turn
    }

    pub(crate) fn slots_holed_since(
        &self,
        placings: &Placings,
        since: u64,
    ) -> impl Iterator<Item = u32> {
        placings
            .all()
            .filter(move |_| self.holing.turn > since)
            .filter(move |(_, placing)| {
                self.mesh(placing.mesh).is_ok_and(|mesh| {
                    self.holing
                        .holed_at
                        .get(&mesh.material)
                        .is_some_and(|at| *at > since)
                })
            })
            .map(|(slot, _)| slot)
    }

    fn cut_in_time(&self) -> Vec<u32> {
        self.parcels
            .values()
            .flat_map(|contents| {
                contents
                    .coded
                    .iter()
                    .filter(|(_, coded)| coded.code.code().cuts_in_time())
                    .map(|(index, _)| contents.materials[*index as usize].number)
            })
            .collect()
    }

    fn codes_worn(&self) -> Vec<CodeId> {
        self.parcels
            .values()
            .flat_map(|contents| contents.coded.values())
            .map(|coded| coded.code.clone())
            .collect()
    }

    pub fn awaits_the_code(&mut self, code: &CodeId) {
        self.codes.awaits(code);
    }

    pub fn shows_the_code(&self, code: &CodeId) -> bool {
        self.codes.is_shown(code)
    }

    pub(super) fn works_by_what_is_shown(&mut self) -> Result<()> {
        let mut changed = Vec::new();

        for contents in self.parcels.values() {
            for (index, coded) in &contents.coded {
                let number = contents.materials[*index as usize].number;
                let mut material = self.materials[number as usize];

                let flags = material.flags;

                material.flags = if self.codes.is_shown(&coded.code) {
                    flags | CODED
                } else {
                    flags & !CODED
                };

                if material.flags != flags {
                    changed.push((number, material));
                }
            }
        }

        self.rewrites(&changed)?;
        self.holing.holes_anew(
            changed
                .iter()
                .filter(|(_, material)| material.flags & CUT_BY_CODE != 0)
                .map(|(number, _)| *number),
        );

        Ok(())
    }

    fn shows_what_changed(&mut self, had: &BTreeSet<u32>) -> Result<()> {
        if *had == self.codes.shown() {
            return Ok(());
        }

        self.changes += 1;

        self.works_by_what_is_shown()
    }

    pub fn follows_its_codes(&mut self) -> Result<bool> {
        let had = self.codes.shown();
        let worn = self.codes_worn();
        let is_all_shown = self.codes.follow(&self.device, worn)?;

        self.shows_what_changed(&had)?;

        Ok(is_all_shown)
    }

    pub fn finishes_its_codes(&mut self) -> Result<()> {
        let had = self.codes.shown();
        let worn = self.codes_worn();

        self.codes.finish(&self.device, worn)?;

        self.shows_what_changed(&had)
    }

    pub fn tells_the_seconds(&mut self, seconds: f64) {
        if self.seconds != seconds {
            self.seconds = seconds;

            let cut_in_time = self.cut_in_time();

            self.holing.holes_anew(cut_in_time);
        }
    }

    pub fn rewords(&mut self, each: &[Reworded<'_>], are_lit_otherwise: bool) -> Result<()> {
        let mut changed: BTreeMap<u32, RowWords> = BTreeMap::new();
        let mut holed = BTreeSet::new();

        for Reworded {
            by: ParcelId(id),
            material: MaterialId(index),
            words,
        } in each
        {
            let gone = Error::NotOfThisWorld { index: *index };
            let Some((coded, own)) = self.parcels.get(id).and_then(|contents| {
                let coded = contents.coded.get(index)?;
                let own = contents.materials.get(*index as usize)?;

                Some((coded, own.number))
            }) else {
                return Err(gone);
            };

            if coded.code.code().cuts() && !words.is_empty() {
                holed.insert(own);
            }

            for (at, word) in *words {
                let [row, lane] = [*at as usize / WORDS_OF_A_ROW, *at as usize % WORDS_OF_A_ROW];
                let Some(row) = coded.rows.get(row) else {
                    return Err(gone);
                };
                let number = row.numbered.number;

                changed
                    .entry(number)
                    .or_insert_with(|| words_of(&self.materials[number as usize]))[lane] = *word;
            }
        }

        let changed: Vec<(u32, shaders::Material)> = changed
            .into_iter()
            .map(|(number, words)| (number, row_of(&words)))
            .collect();

        if changed.is_empty() {
            return Ok(());
        }

        self.rewrites(&changed)?;
        self.holing.holes_anew(holed);

        if are_lit_otherwise {
            self.changes += 1;
        } else {
            self.streams.sharpened += 1;
        }

        Ok(())
    }

    pub fn recodes(
        &mut self,
        ParcelId(id): ParcelId,
        MaterialId(index): MaterialId,
        works: Works<'_>,
    ) -> Result<()> {
        let gone = Error::NotOfThisWorld { index };
        let Some(contents) = self.parcels.get(&id) else {
            return Err(gone);
        };
        let Some(own) = contents
            .materials
            .get(index as usize)
            .filter(|_| contents.coded.contains_key(&index))
            .map(|numbered| numbered.number)
        else {
            return Err(gone);
        };

        let (coded, rows) = coded_as(works, &contents.textures, || self.numbers.material())?;
        let looks = working_by(&self.materials[own as usize], works.code, &coded.rows);

        let is_or_was_cut = [&looks, &self.materials[own as usize]]
            .iter()
            .any(|material| material.flags & CUT_BY_CODE != 0);
        let mut materials = self.materials.clone();

        materials[own as usize] = looks;

        for (row, held) in coded.rows.iter().zip(rows) {
            put_at(&mut materials, row.numbered.number, held, || {
                shaders::Material::ZEROED
            });
        }

        self.writes_down(materials)?;
        self.holing.holes_anew(is_or_was_cut.then_some(own));

        if let Some(contents) = self.parcels.get_mut(&id) {
            contents.coded.insert(index, coded);
        }

        self.changes += 1;

        self.works_by_what_is_shown()
    }
}

#[cfg(test)]
mod tests {
    use super::{RowWords, WORDS_OF_A_ROW, row_of, words_of};

    #[test]
    fn a_row_holds_every_word_it_is_made_of_whatever_its_bits() {
        let counted: RowWords = std::array::from_fn(|at| at as u32 + 1);
        let of_a_nan = [f32::NAN.to_bits() | 1; WORDS_OF_A_ROW];
        let of_less_than_nothing = [(-0.0_f32).to_bits(); WORDS_OF_A_ROW];

        for words in [counted, of_a_nan, of_less_than_nothing] {
            assert_eq!(words_of(&row_of(&words)), words);
        }
    }
}
