use std::{
    collections::BTreeMap,
    ops::RangeInclusive,
    path::{Component, Path},
};

use toml::{Table, Value};

use crate::{
    error::{Error, Result},
    header::{headed, undated},
    release::Release,
    value::Step,
};

const KIND: &str = "project";
const NAME: &str = "name";
const RELEASE: &str = "release";
const TAKES_MODS: &str = "takes_mods";
const OPENS: &str = "opens";
const ICON: &str = "icon";
const WAITING: &str = "waiting";
const PROGRAM: &str = "program";
const PROGRAM_PACKAGE: &str = "program_package";
const FLIGHT: &str = "flight";
const MAKING_AIDS: &str = "making_aids";
const FRAMES_A_SECOND: &str = "frames_a_second";
const MEMORY_FOR_REGIONS: &str = "memory_for_regions";
const BINDINGS: &str = "bindings";
const WINDOW: &str = "window";
const SIZE: &str = "size";
const FILLS_THE_SCREEN: &str = "fills_the_screen";
const PACKS: &str = "packs";
const VOICES: &str = "voices";
const VALUES: &str = "values";
const TESTS: &str = "tests";
const LONGEST_NAME_OF_A_PACK: usize = 64;
const LIGHTING: &str = "lighting";
const LANGUAGE: &str = "language";
const FONTS: &str = "fonts";
const SUBTITLE_FONT: &str = "subtitle_font";
const KEYS_IN_CODE: &str = "keys_in_code";
const SUMMARY: &str = "summary";
const DESCRIPTION: &str = "description";
const MADE_BY: &str = "made_by";
const HOMEPAGE: &str = "homepage";
const LICENCE: &str = "licence";
const SCHEMES_OF_A_HOMEPAGE: [&str; 2] = ["https://", "http://"];
const ANY_ENDING: char = '*';
const SOUND: &str = "sound";
const GROUPS: &str = "groups";
const LONGEST_NAME_OF_A_GROUP: usize = 32;
const TRACED: &str = "traced";
const RASTERIZED: &str = "rasterized";

const STEPS: &[Step] = &[lit_as_it_was_made];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lighting {
    Traced,
    Rasterized,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyInCode<'a> {
    Whole(&'a str),
    Beginning(&'a str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    Summary,
    Description,
    MadeBy,
    Homepage,
    Licence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackageRefused {
    IsTheProjectItself,
    BesideAProgram,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub name: String,
    pub release: Option<Release>,
    pub takes_mods: bool,
    pub opens: Option<String>,
    pub icon: Option<String>,
    pub waiting: Option<String>,
    pub program: Option<String>,
    pub program_package: Option<String>,
    pub flight: bool,
    pub making_aids: bool,
    pub frames_a_second: Option<f32>,
    pub memory_for_regions: Option<u32>,
    pub lighting: Option<Lighting>,
    pub window: Windowed,
    pub sound: SoundSaid,
    pub bindings: Table,
    pub packs: Vec<String>,
    pub voices: Vec<String>,
    pub values: Option<String>,
    pub tests: Option<String>,
    pub language: Option<String>,
    pub fonts: BTreeMap<String, String>,
    pub subtitle_font: Option<String>,
    pub keys_in_code: Vec<String>,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub made_by: Option<String>,
    pub homepage: Option<String>,
    pub licence: Option<String>,
    besides: Table,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Windowed {
    pub size: Option<[u32; 2]>,
    pub fills_the_screen: bool,
    besides: Table,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundSaid {
    pub groups: BTreeMap<String, String>,
    besides: Table,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            name: String::new(),
            release: None,
            takes_mods: false,
            opens: None,
            icon: None,
            waiting: None,
            program: None,
            program_package: None,
            flight: true,
            making_aids: false,
            frames_a_second: None,
            memory_for_regions: None,
            lighting: None,
            window: Windowed::default(),
            sound: SoundSaid::default(),
            bindings: Table::new(),
            packs: Vec::new(),
            voices: Vec::new(),
            values: None,
            tests: None,
            language: None,
            fonts: BTreeMap::new(),
            subtitle_font: None,
            keys_in_code: Vec::new(),
            summary: None,
            description: None,
            made_by: None,
            homepage: None,
            licence: None,
            besides: Table::new(),
        }
    }
}

pub fn is_a_pack_name(word: &str) -> bool {
    let mut letters = word.chars();

    word.len() <= LONGEST_NAME_OF_A_PACK
        && letters.next().is_some_and(char::is_alphanumeric)
        && letters.all(|letter| letter.is_alphanumeric() || letter == '-' || letter == '_')
}

pub fn is_a_group_name(word: &str) -> bool {
    !word.is_empty()
        && word.len() <= LONGEST_NAME_OF_A_GROUP
        && word
            .bytes()
            .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == b'_')
}

pub fn key_in_code(said: &str) -> Option<KeyInCode<'_>> {
    let (key, is_a_beginning) = match said.strip_suffix(ANY_ENDING) {
        Some(beginning) => (beginning, true),
        None => (said, false),
    };

    if key.is_empty() || key.contains(ANY_ENDING) {
        return None;
    }

    Some(if is_a_beginning {
        KeyInCode::Beginning(key)
    } else {
        KeyInCode::Whole(key)
    })
}

impl About {
    pub const fn longest(self) -> usize {
        match self {
            Self::Summary => 200,
            Self::Description => 4000,
            Self::MadeBy | Self::Licence => 100,
            Self::Homepage => 500,
        }
    }

    pub fn takes(self, said: &str) -> bool {
        let breaks_lines = self == Self::Description;
        let is_clean = said
            .chars()
            .all(|letter| !letter.is_control() || breaks_lines && "\n\r\t".contains(letter));
        let is_an_address = self != Self::Homepage
            || !said.contains(char::is_whitespace)
                && SCHEMES_OF_A_HOMEPAGE.iter().any(|scheme| {
                    said.strip_prefix(scheme)
                        .is_some_and(|after| !after.is_empty())
                });

        !said.trim().is_empty()
            && said.chars().count() <= self.longest()
            && is_clean
            && is_an_address
    }
}

fn said_about(says: &mut Table, key: &'static str, about: About) -> Result<Option<String>> {
    let said = said(says, key, |said| {
        text(said).filter(|said| said.trim().is_empty() || about.takes(said))
    })?;

    Ok(said.filter(|said| !said.trim().is_empty()))
}

fn taken<T: PartialEq>(held: &mut T, before: &T, after: T) {
    if *before != after {
        *held = after;
    }
}

fn packs(said: Value) -> Option<Vec<String>> {
    each_once(said, is_a_pack_name)
}

fn keys_in_code(said: Value) -> Option<Vec<String>> {
    each_once(said, |key| key_in_code(key).is_some())
}

fn languages(said: Value) -> Option<Vec<String>> {
    each_once(said, |code| !code.is_empty())
}

fn each_once(said: Value, is_one: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    let Value::Array(said) = said else {
        return None;
    };
    let mut names: Vec<String> = Vec::with_capacity(said.len());

    for name in said {
        let Value::String(name) = name else {
            return None;
        };

        if !is_one(&name) || names.contains(&name) {
            return None;
        }

        names.push(name);
    }

    Some(names)
}

fn said<T>(
    table: &mut Table,
    key: &'static str,
    understood: impl FnOnce(Value) -> Option<T>,
) -> Result<Option<T>> {
    table
        .remove(key)
        .map(|said| understood(said).ok_or(Error::SaysWrong { kind: KIND, key }))
        .transpose()
}

fn text(said: Value) -> Option<String> {
    match said {
        Value::String(text) => Some(text),
        _ => None,
    }
}

fn lit_as_it_was_made(mut table: Table) -> Table {
    table.insert(LIGHTING.to_owned(), TRACED.into());

    table
}

impl Lighting {
    pub const ALL: [Self; 2] = [Self::Traced, Self::Rasterized];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Traced => TRACED,
            Self::Rasterized => RASTERIZED,
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|lighting| lighting.name() == name)
    }
}

fn table(said: Value) -> Option<Table> {
    match said {
        Value::Table(table) => Some(table),
        _ => None,
    }
}

fn file_within(says: &mut Table, key: &'static str) -> Result<Option<String>> {
    said(says, key, text)?.map(staying_within).transpose()
}

pub fn refusal_of_a_package(program: Option<&str>, package: &str) -> Option<PackageRefused> {
    let is_the_project_itself = !Path::new(package)
        .components()
        .any(|part| matches!(part, Component::Normal(_)));

    if is_the_project_itself {
        Some(PackageRefused::IsTheProjectItself)
    } else if program.is_some() {
        Some(PackageRefused::BesideAProgram)
    } else {
        None
    }
}

pub fn staying_within(path: String) -> Result<String> {
    let stays = Path::new(&path)
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));

    if stays {
        Ok(path)
    } else {
        Err(Error::LeadsOut { path })
    }
}

fn files_by_name(says: &mut Table, key: &'static str) -> Result<BTreeMap<String, String>> {
    said(says, key, table)?
        .unwrap_or_default()
        .into_iter()
        .map(|(name, file)| {
            let file = text(file).ok_or(Error::SaysWrong { kind: KIND, key })?;

            Ok((name, staying_within(file)?))
        })
        .collect()
}

pub fn frames_a_second(said: &Value) -> Option<f32> {
    let frames = said
        .as_float()
        .or_else(|| said.as_integer().map(|whole| whole as f64))?;

    Some(frames as f32).filter(|frames| Project::FRAMES_A_SECOND.contains(frames))
}

fn megabytes(said: &Value) -> Option<u32> {
    u32::try_from(said.as_integer()?)
        .ok()
        .filter(|megabytes| *megabytes > 0)
}

fn sides(said: &Value) -> Option<[u32; 2]> {
    let sides: Vec<u32> = said
        .as_array()?
        .iter()
        .map(|side| {
            u32::try_from(side.as_integer()?)
                .ok()
                .filter(|side| Windowed::SIDES.contains(side))
        })
        .collect::<Option<_>>()?;

    sides.try_into().ok()
}

impl Windowed {
    pub const SIDES: RangeInclusive<u32> = 64..=16_384;

    fn read(mut table: Table) -> Result<Self> {
        Ok(Self {
            size: said(&mut table, SIZE, |said| sides(&said))?,
            fills_the_screen: said(&mut table, FILLS_THE_SCREEN, |said| said.as_bool())?
                .unwrap_or_default(),
            besides: table,
        })
    }

    fn written(&self) -> Table {
        let mut table = self.besides.clone();

        if let Some(size) = self.size {
            table.insert(
                SIZE.to_owned(),
                Value::Array(size.map(|side| i64::from(side).into()).to_vec()),
            );
        }

        if self.fills_the_screen {
            table.insert(FILLS_THE_SCREEN.to_owned(), true.into());
        }

        table
    }
}

impl SoundSaid {
    fn read(mut table: Table) -> Result<Self> {
        let groups = said(&mut table, GROUPS, self::table)?
            .unwrap_or_default()
            .into_iter()
            .map(|(name, of)| {
                let of = text(of).ok_or(Error::SaysWrong {
                    kind: KIND,
                    key: GROUPS,
                })?;

                Ok((name, of))
            })
            .collect::<Result<_>>()?;

        Ok(Self {
            groups,
            besides: table,
        })
    }

    fn written(&self) -> Table {
        let mut table = self.besides.clone();

        if !self.groups.is_empty() {
            let groups: Table = self
                .groups
                .iter()
                .map(|(name, of)| (name.clone(), Value::String(of.clone())))
                .collect();

            table.insert(GROUPS.to_owned(), Value::Table(groups));
        }

        table
    }
}

impl Project {
    pub const FRAMES_A_SECOND: RangeInclusive<f32> = 10.0..=1000.0;

    pub fn named(name: &str, opens: &str) -> Self {
        Self {
            name: name.to_owned(),
            opens: Some(opens.to_owned()),
            ..Self::default()
        }
    }

    pub fn takes_what_differs(&mut self, before: &Self, after: Self) {
        let Self {
            name,
            release,
            takes_mods,
            opens,
            icon,
            waiting,
            program,
            program_package,
            flight,
            making_aids,
            frames_a_second,
            memory_for_regions,
            lighting,
            window,
            sound,
            bindings,
            packs,
            voices,
            values,
            tests,
            language,
            fonts,
            subtitle_font,
            keys_in_code,
            summary,
            description,
            made_by,
            homepage,
            licence,
            besides: _,
        } = after;
        let said_of = |release: &Option<Release>| release.as_ref().map(ToString::to_string);

        if said_of(&release) != said_of(&before.release) {
            self.release = release;
        }

        taken(&mut self.name, &before.name, name);
        taken(&mut self.takes_mods, &before.takes_mods, takes_mods);
        taken(&mut self.opens, &before.opens, opens);
        taken(&mut self.icon, &before.icon, icon);
        taken(&mut self.waiting, &before.waiting, waiting);
        taken(&mut self.program, &before.program, program);
        taken(
            &mut self.program_package,
            &before.program_package,
            program_package,
        );
        taken(&mut self.flight, &before.flight, flight);
        taken(&mut self.making_aids, &before.making_aids, making_aids);
        taken(
            &mut self.frames_a_second,
            &before.frames_a_second,
            frames_a_second,
        );
        taken(
            &mut self.memory_for_regions,
            &before.memory_for_regions,
            memory_for_regions,
        );
        taken(&mut self.lighting, &before.lighting, lighting);
        taken(&mut self.window.size, &before.window.size, window.size);
        taken(
            &mut self.window.fills_the_screen,
            &before.window.fills_the_screen,
            window.fills_the_screen,
        );
        taken(&mut self.sound.groups, &before.sound.groups, sound.groups);
        taken(&mut self.bindings, &before.bindings, bindings);
        taken(&mut self.packs, &before.packs, packs);
        taken(&mut self.voices, &before.voices, voices);
        taken(&mut self.values, &before.values, values);
        taken(&mut self.tests, &before.tests, tests);
        taken(&mut self.language, &before.language, language);
        taken(&mut self.fonts, &before.fonts, fonts);
        taken(
            &mut self.subtitle_font,
            &before.subtitle_font,
            subtitle_font,
        );
        taken(&mut self.keys_in_code, &before.keys_in_code, keys_in_code);
        taken(&mut self.summary, &before.summary, summary);
        taken(&mut self.description, &before.description, description);
        taken(&mut self.made_by, &before.made_by, made_by);
        taken(&mut self.homepage, &before.homepage, homepage);
        taken(&mut self.licence, &before.licence, licence);
    }

    pub fn read(written: &str) -> Result<Self> {
        let mut says = undated(written, KIND, STEPS)?;

        let opens = file_within(&mut says, OPENS)?;
        let icon = file_within(&mut says, ICON)?;
        let waiting = file_within(&mut says, WAITING)?;
        let program = file_within(&mut says, PROGRAM)?;
        let program_package = file_within(&mut says, PROGRAM_PACKAGE)?;

        let is_refused = program_package
            .as_deref()
            .and_then(|package| refusal_of_a_package(program.as_deref(), package))
            .is_some();

        if is_refused {
            return Err(Error::SaysWrong {
                kind: KIND,
                key: PROGRAM_PACKAGE,
            });
        }

        let values = file_within(&mut says, VALUES)?;
        let tests = file_within(&mut says, TESTS)?;
        let window = said(&mut says, WINDOW, table)?.unwrap_or_default();
        let sound = said(&mut says, SOUND, table)?.unwrap_or_default();
        let fonts = files_by_name(&mut says, FONTS)?;
        let subtitle_font = file_within(&mut says, SUBTITLE_FONT)?;
        let summary = said_about(&mut says, SUMMARY, About::Summary)?;
        let description = said_about(&mut says, DESCRIPTION, About::Description)?;
        let made_by = said_about(&mut says, MADE_BY, About::MadeBy)?;
        let homepage = said_about(&mut says, HOMEPAGE, About::Homepage)?;
        let licence = said_about(&mut says, LICENCE, About::Licence)?;

        Ok(Self {
            name: said(&mut says, NAME, text)?.unwrap_or_default(),
            release: said(&mut says, RELEASE, |said| Release::read(said.as_str()?))?,
            takes_mods: said(&mut says, TAKES_MODS, |said| said.as_bool())?.unwrap_or_default(),
            opens,
            icon,
            waiting,
            program,
            program_package,
            flight: said(&mut says, FLIGHT, |said| said.as_bool())?.unwrap_or(true),
            making_aids: said(&mut says, MAKING_AIDS, |said| said.as_bool())?.unwrap_or_default(),
            frames_a_second: said(&mut says, FRAMES_A_SECOND, |said| frames_a_second(&said))?,
            memory_for_regions: said(&mut says, MEMORY_FOR_REGIONS, |said| megabytes(&said))?,
            lighting: said(&mut says, LIGHTING, |said| Lighting::named(said.as_str()?))?,
            window: Windowed::read(window)?,
            sound: SoundSaid::read(sound)?,
            bindings: said(&mut says, BINDINGS, table)?.unwrap_or_default(),
            packs: said(&mut says, PACKS, packs)?.unwrap_or_default(),
            voices: said(&mut says, VOICES, languages)?.unwrap_or_default(),
            values,
            tests,
            language: said(&mut says, LANGUAGE, text)?,
            fonts,
            subtitle_font,
            keys_in_code: said(&mut says, KEYS_IN_CODE, keys_in_code)?.unwrap_or_default(),
            summary,
            description,
            made_by,
            homepage,
            licence,
            besides: says,
        })
    }

    pub fn written(&self) -> String {
        let fonts = self
            .fonts
            .iter()
            .map(|(script, file)| (script.clone(), Value::String(file.clone())));
        let tables = [
            (WINDOW, self.window.written()),
            (SOUND, self.sound.written()),
            (BINDINGS, self.bindings.clone()),
            (FONTS, fonts.collect()),
        ];
        let mut says = Table::from_iter([(NAME.to_owned(), Value::String(self.name.clone()))]);

        for (key, said) in [
            (OPENS, &self.opens),
            (ICON, &self.icon),
            (WAITING, &self.waiting),
            (PROGRAM, &self.program),
            (PROGRAM_PACKAGE, &self.program_package),
            (VALUES, &self.values),
            (TESTS, &self.tests),
            (LANGUAGE, &self.language),
            (SUBTITLE_FONT, &self.subtitle_font),
            (SUMMARY, &self.summary),
            (DESCRIPTION, &self.description),
            (MADE_BY, &self.made_by),
            (HOMEPAGE, &self.homepage),
            (LICENCE, &self.licence),
        ] {
            if let Some(said) = said {
                says.insert(key.to_owned(), Value::String(said.clone()));
            }
        }

        if let Some(release) = &self.release {
            says.insert(RELEASE.to_owned(), release.to_string().into());
        }

        if self.takes_mods {
            says.insert(TAKES_MODS.to_owned(), true.into());
        }

        if !self.flight {
            says.insert(FLIGHT.to_owned(), false.into());
        }

        if self.making_aids {
            says.insert(MAKING_AIDS.to_owned(), true.into());
        }

        if let Some(frames) = self.frames_a_second {
            says.insert(FRAMES_A_SECOND.to_owned(), f64::from(frames).into());
        }

        if let Some(megabytes) = self.memory_for_regions {
            says.insert(MEMORY_FOR_REGIONS.to_owned(), i64::from(megabytes).into());
        }

        for (key, listed) in [
            (PACKS, &self.packs),
            (VOICES, &self.voices),
            (KEYS_IN_CODE, &self.keys_in_code),
        ] {
            if !listed.is_empty() {
                says.insert(
                    key.to_owned(),
                    Value::Array(listed.iter().cloned().map(Value::String).collect()),
                );
            }
        }

        if let Some(lighting) = self.lighting {
            says.insert(LIGHTING.to_owned(), lighting.name().into());
        }

        for (key, table) in tables {
            if !table.is_empty() {
                says.insert(key.to_owned(), Value::Table(table));
            }
        }

        says.extend(self.besides.clone());

        format!("{}\n{says}", headed(KIND, STEPS))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        About, KeyInCode, Lighting, PackageRefused, Project, is_a_group_name, is_a_pack_name,
        key_in_code, refusal_of_a_package,
    };
    use crate::{error::Error, release::Release};

    #[test]
    fn a_project_names_a_program_or_a_package_to_build_but_not_both_nor_one_outside() {
        let older = "laurus = \"project\"\nversion = 2\nname = \"Walk\"\n";
        let read = |more: &str| Project::read(&format!("{older}{more}"));

        let program = read("program = \"bin/walk\"\n").expect("a program");
        let package = read("program_package = \"game\"\n").expect("a package");
        let neither = read("").expect("neither");

        assert_eq!(program.program.as_deref(), Some("bin/walk"));
        assert_eq!(package.program_package.as_deref(), Some("game"));
        assert!(!neither.written().contains("program"));

        for project in [program, package] {
            assert_eq!(
                Project::read(&project.written()).expect("a project"),
                project
            );
        }

        for wrong in [
            "program = \"a\"\nprogram_package = \"b\"",
            "program_package = \".\"",
            "program_package = \"\"",
        ] {
            assert!(
                matches!(read(wrong), Err(Error::SaysWrong { .. })),
                "{wrong}"
            );
        }

        for wrong in [
            "program = \"../walk\"",
            "program = \"/usr/bin/walk\"",
            "program_package = \"../game\"",
        ] {
            assert!(
                matches!(read(wrong), Err(Error::LeadsOut { .. })),
                "{wrong}"
            );
        }
    }

    #[test]
    fn the_keys_a_games_code_asks_for_are_read_as_whole_keys_or_beginnings_and_nothing_else() {
        let older = "laurus = \"project\"\nversion = 2\nname = \"Walk\"\n";
        let read = |more: &str| Project::read(&format!("{older}{more}"));

        let listed = read("keys_in_code = [\"hud.score\", \"quest.*\"]\n").expect("two keys");
        let none = read("").expect("none");

        assert_eq!(listed.keys_in_code, ["hud.score", "quest.*"]);
        assert_eq!(Project::read(&listed.written()).expect("a project"), listed);
        assert!(!none.written().contains("keys_in_code"));
        assert_eq!(
            key_in_code("hud.score"),
            Some(KeyInCode::Whole("hud.score"))
        );
        assert_eq!(key_in_code("quest.*"), Some(KeyInCode::Beginning("quest.")));

        for wrong in [
            "[\"\"]",
            "[\"*\"]",
            "[\"a.*.b\"]",
            "[\"a**\"]",
            "[\"a\", \"a\"]",
            "[1]",
            "\"a\"",
        ] {
            assert!(
                matches!(
                    read(&format!("keys_in_code = {wrong}\n")),
                    Err(Error::SaysWrong { .. })
                ),
                "{wrong}"
            );
        }
    }

    #[test]
    fn what_is_said_of_a_game_is_kept_as_said_and_nothing_of_it_is_said_unasked() {
        let older = "laurus = \"project\"\nversion = 2\nname = \"Walk\"\n";
        let read = |more: &str| Project::read(&format!("{older}{more}"));

        let said = read(
            "summary = \"A walk\"\ndescription = \"\"\"\nOne & two.\n\nThree <.\"\"\"\nmade_by = \"Us\"\nhomepage = \"https://walk.example/?a=1&b=2\"\nlicence = \"GPL-3.0-or-later\"\n",
        )
        .expect("all of it");
        let none = read("summary = \"\"\n").expect("none of it");

        assert_eq!(said.summary.as_deref(), Some("A walk"));
        assert_eq!(said.description.as_deref(), Some("One & two.\n\nThree <."));
        assert_eq!(Project::read(&said.written()).expect("a project"), said);
        assert_eq!(none.summary, None);
        assert_eq!(
            Project::named("Walk", "start.toml").written(),
            "laurus = \"project\"\nversion = 2\n\nname = \"Walk\"\nopens = \"start.toml\"\n"
        );

        let long = "a".repeat(About::Summary.longest() + 1);

        for wrong in [
            format!("summary = \"{long}\""),
            "summary = \"two\\nlines\"".to_owned(),
            "made_by = 3".to_owned(),
            "homepage = \"walk.example\"".to_owned(),
            "homepage = \"https://\"".to_owned(),
            "homepage = \"https://a b\"".to_owned(),
            "licence = \"a\\u0001\"".to_owned(),
        ] {
            assert!(
                matches!(read(&wrong), Err(Error::SaysWrong { .. })),
                "{wrong}"
            );
        }
    }

    #[test]
    fn a_project_is_read_as_it_was_written_with_what_is_not_known_of_it() {
        let text = "laurus = \"project\"\nversion = 2\n\nname = \"Night \\\"walk\\\"\"\nopens = \"scenes/start.toml\"\n\n[made]\nby = \"hand\"\n";

        let project = Project::read(text).expect("a project");

        assert_eq!(project.name, "Night \"walk\"");
        assert_eq!(project.opens.as_deref(), Some("scenes/start.toml"));
        assert_eq!(project.waiting, None);
        assert_eq!(
            Project::read(&project.written()).expect("a project"),
            project
        );
        assert!(project.written().contains("by = \"hand\""));
    }

    #[test]
    fn a_project_says_how_its_game_is_shown_and_played() {
        let text = r#"laurus = "project"
version = 2

name = "Walk"
lighting = "rasterized"
icon = "pictures/walk.png"
waiting = "panels/waiting.toml"
tests = "checks"
flight = false
making_aids = true
frames_a_second = 120
memory_for_regions = 3000

[window]
size = [1600, 900]
fills_the_screen = true
corner = "left"

[bindings.on-foot]
leap = ["KeyJ"]
"#;

        let project = Project::read(text).expect("a project");
        let plain = Project::named("Walk", "start.toml");

        assert!(!project.flight && project.window.fills_the_screen);
        assert!(project.making_aids && !plain.making_aids);
        assert_eq!(project.icon.as_deref(), Some("pictures/walk.png"));
        assert_eq!(project.waiting.as_deref(), Some("panels/waiting.toml"));
        assert_eq!(project.tests.as_deref(), Some("checks"));
        assert_eq!(project.frames_a_second, Some(120.0));
        assert_eq!(project.memory_for_regions, Some(3000));
        assert_eq!(project.lighting, Some(Lighting::Rasterized));
        assert_eq!(project.window.size, Some([1600, 900]));
        assert!(project.bindings.contains_key("on-foot"));
        assert!(project.written().contains("corner = \"left\""));
        assert_eq!(
            Project::read(&project.written()).expect("a project"),
            project
        );
        assert_eq!(
            plain.written(),
            "laurus = \"project\"\nversion = 2\n\nname = \"Walk\"\nopens = \"start.toml\"\n"
        );
    }

    #[test]
    fn a_project_made_before_lighting_was_chosen_stays_traced() {
        let older =
            "laurus = \"project\"\nversion = 1\n\nname = \"Walk\"\nopens = \"start.toml\"\n";

        let project = Project::read(older).expect("a project");
        let unsaid =
            Project::read(&Project::named("Walk", "start.toml").written()).expect("a project");

        assert_eq!(project.lighting, Some(Lighting::Traced));
        assert_eq!(unsaid.lighting, None);
        assert_eq!(
            project.written(),
            "laurus = \"project\"\nversion = 2\n\nlighting = \"traced\"\nname = \"Walk\"\nopens = \"start.toml\"\n"
        );
        assert_eq!(
            Project::read(&project.written()).expect("a project"),
            project
        );
    }

    #[test]
    fn what_is_no_project_or_leads_out_of_its_folder_is_refused() {
        let read =
            |text: &str| Project::read(&format!("laurus = \"project\"\nversion = 2\n{text}"));

        assert!(matches!(
            Project::read("laurus = \"scene\"\nversion = 1"),
            Err(Error::NotOfItsKind { kind: "project" })
        ));

        for (wrong, of) in [
            ("name = 4", "name"),
            ("icon = [\"walk.png\"]", "icon"),
            ("waiting = 3", "waiting"),
            ("values = [\"values.toml\"]", "values"),
            ("tests = true", "tests"),
            ("release = \"soon\"", "release"),
            ("release = 1.2", "release"),
            ("takes_mods = 1", "takes_mods"),
            ("flight = 0", "flight"),
            ("making_aids = \"yes\"", "making_aids"),
            ("frames_a_second = 0", "frames_a_second"),
            ("frames_a_second = nan", "frames_a_second"),
            ("lighting = \"baked\"", "lighting"),
            ("lighting = 1", "lighting"),
            ("window = 3", "window"),
            ("sound = 3", "sound"),
            ("sound.groups = \"radio\"", "groups"),
            ("sound.groups = [\"radio\"]", "groups"),
            ("sound.groups.radio = 2", "groups"),
            ("window.size = [1280]", "size"),
            ("window.size = [1280, 0]", "size"),
            ("bindings = []", "bindings"),
            ("packs = \"forest\"", "packs"),
            ("packs = [3]", "packs"),
            ("packs = [\"../forest\"]", "packs"),
            ("packs = [\"forest\", \"forest\"]", "packs"),
            ("voices = \"de\"", "voices"),
            ("voices = [\"\"]", "voices"),
            ("voices = [\"de\", \"de\"]", "voices"),
            ("language = 7", "language"),
            ("fonts = \"arabic.ttf\"", "fonts"),
            ("fonts.arabic = [\"arabic.ttf\"]", "fonts"),
            ("subtitle_font = [\"film.ttf\"]", "subtitle_font"),
        ] {
            assert!(
                matches!(read(wrong), Err(Error::SaysWrong { key, .. }) if key == of),
                "{wrong}"
            );
        }

        for (key, file) in [
            ("opens", "../other.toml"),
            ("tests", "../checks"),
            ("opens", "/etc/scene.toml"),
            ("icon", "../other.png"),
            ("icon", "/etc/icon.png"),
            ("waiting", "../waiting.toml"),
            ("waiting", "/etc/waiting.toml"),
            ("values", "../values.toml"),
            ("fonts.arabic", "../arabic.ttf"),
            ("fonts.arabic", "/etc/arabic.ttf"),
            ("subtitle_font", "../film.ttf"),
            ("subtitle_font", "/etc/film.ttf"),
        ] {
            assert!(matches!(
                read(&format!("{key} = \"{file}\"")),
                Err(Error::LeadsOut { path }) if path == file
            ));
        }
    }

    #[test]
    fn a_project_written_before_it_used_packs_is_read_without_them_and_written_without_them() {
        let older =
            "laurus = \"project\"\nversion = 1\n\nname = \"Walk\"\nopens = \"start.toml\"\n";

        let project = Project::read(older).expect("a project");
        let written = project.written();

        assert!(project.packs.is_empty());
        assert!(!written.contains("packs"), "{written}");
        assert_eq!(Project::read(&written).expect("a project"), project);
    }

    #[test]
    fn a_project_says_the_language_it_is_made_in_and_a_font_for_each_script() {
        let text = "laurus = \"project\"\nversion = 2\nname = \"Letters\"\nlanguage = \"pl\"\n\n[fonts]\narabic = \"fonts/arabic.ttf\"\nhebrew = \"fonts/hebrew.ttf\"\n";

        let project = Project::read(text).expect("a project");

        assert_eq!(project.language.as_deref(), Some("pl"));
        assert_eq!(project.fonts["arabic"], "fonts/arabic.ttf");
        assert_eq!(project.fonts.len(), 2);
        assert_eq!(
            Project::read(&project.written()).expect("a project"),
            project
        );
    }

    #[test]
    fn a_project_names_a_font_for_its_subtitles_and_one_written_before_it_could_names_none() {
        let older = "laurus = \"project\"\nversion = 2\nname = \"Letters\"\n";
        let newer = format!("{older}subtitle_font = \"fonts/film.ttf\"\n");

        let [older, newer] = [older, &newer].map(|text| Project::read(text).expect("a project"));

        assert_eq!(older.subtitle_font, None);
        assert_eq!(newer.subtitle_font.as_deref(), Some("fonts/film.ttf"));

        for project in [older, newer] {
            assert_eq!(
                Project::read(&project.written()).expect("a project"),
                project
            );
        }
    }

    #[test]
    fn a_project_lists_the_file_of_its_shared_values_and_one_written_before_it_could_lists_none() {
        let older = "laurus = \"project\"\nversion = 2\nname = \"Walk\"\n";
        let newer = format!("{older}values = \"values.toml\"\n");

        let [older, newer] = [older, &newer].map(|text| Project::read(text).expect("a project"));

        assert_eq!(older.values, None);
        assert_eq!(newer.values.as_deref(), Some("values.toml"));
        assert!(!older.written().contains("values"));
        assert_eq!(Project::read(&newer.written()).expect("a project"), newer);
    }

    #[test]
    fn a_project_says_its_release_and_whether_it_takes_mods_and_an_older_one_says_neither() {
        let older = "laurus = \"project\"\nversion = 2\nname = \"Walk\"\n";
        let newer = format!("{older}release = \"1.2\"\ntakes_mods = true\n");

        let [older, newer] = [older, &newer].map(|text| Project::read(text).expect("a project"));

        assert!(older.release.is_none() && !older.takes_mods);
        assert!(!older.written().contains("mods") && !older.written().contains("release"));
        assert!(newer.takes_mods);
        assert_eq!(
            newer.release.as_ref().map(ToString::to_string).as_deref(),
            Some("1.2")
        );
        assert_eq!(Project::read(&newer.written()).expect("a project"), newer);
    }

    #[test]
    fn a_project_lists_the_languages_of_its_voices_and_one_written_before_it_could_lists_none() {
        let older = "laurus = \"project\"\nversion = 2\nname = \"Walk\"\n";
        let newer = format!("{older}voices = [\"de\", \"fr\"]\n");

        let [older, newer] = [older, &newer].map(|text| Project::read(text).expect("a project"));

        assert!(older.voices.is_empty());
        assert_eq!(newer.voices, ["de", "fr"]);
        assert!(!older.written().contains("voices"));
        assert_eq!(Project::read(&newer.written()).expect("a project"), newer);
    }

    #[test]
    fn a_project_says_groups_of_sound_of_its_own_and_one_written_before_it_could_says_none() {
        let older = "laurus = \"project\"\nversion = 2\nname = \"Walk\"\n";
        let newer = format!(
            "{older}\n[sound]\nreverb = 1\n\n[sound.groups]\nradio = \"voices\"\nengine = \"effects\"\nodd = \"nothing\"\n"
        );

        let [older, newer] = [older, &newer].map(|text| Project::read(text).expect("a project"));

        let groups: Vec<(&str, &str)> = newer
            .sound
            .groups
            .iter()
            .map(|(name, of)| (name.as_str(), of.as_str()))
            .collect();

        assert!(older.sound.groups.is_empty());
        assert!(!older.written().contains("sound"));
        assert_eq!(
            groups,
            [
                ("engine", "effects"),
                ("odd", "nothing"),
                ("radio", "voices")
            ]
        );
        assert!(newer.written().contains("reverb = 1"));
        assert_eq!(Project::read(&newer.written()).expect("a project"), newer);
    }

    #[test]
    fn a_name_of_a_group_is_of_small_letters_digits_and_underlines_and_no_longer_than_it_may_be() {
        for (word, is) in [
            ("radio", true),
            ("radio_2", true),
            ("_", true),
            ("", false),
            ("Radio", false),
            ("two words", false),
            ("radio-2", false),
            ("r\u{e9}seau", false),
        ] {
            assert_eq!(is_a_group_name(word), is, "{word}");
        }

        assert!(is_a_group_name(&"a".repeat(32)));
        assert!(!is_a_group_name(&"a".repeat(33)));
    }

    #[test]
    fn a_package_is_refused_where_it_is_the_project_itself_or_a_program_is_named_too() {
        let refused = |program, package| refusal_of_a_package(program, package);

        assert_eq!(refused(None, "game"), None);
        assert_eq!(refused(None, "."), Some(PackageRefused::IsTheProjectItself));
        assert_eq!(refused(None, ""), Some(PackageRefused::IsTheProjectItself));
        assert_eq!(
            refused(Some("bin/walk"), "game"),
            Some(PackageRefused::BesideAProgram)
        );
    }

    #[test]
    fn what_differs_from_before_is_taken_and_what_was_written_meanwhile_stays() {
        let before = Project::read(
            "laurus = \"project\"\nversion = 2\nname = \"Walk\"\nrelease = \"1.0\"\n",
        )
        .expect("a project");
        let meanwhile = Project::read(
            "laurus = \"project\"\nversion = 2\nname = \"Walk\"\nrelease = \"1.0\"\ntests = \"checks\"\nby = 1\n",
        )
        .expect("a project");
        let after = {
            let mut after = before.clone();

            after.release = Release::read("1");
            after.takes_mods = true;
            after.window.size = Some([800, 600]);
            after
        };

        let mut taken = meanwhile.clone();

        taken.takes_what_differs(&before, after);

        assert_eq!(taken.tests.as_deref(), Some("checks"));
        assert!(taken.written().contains("by = 1"));
        assert!(taken.written().contains("release = \"1\"\n"));
        assert!(taken.takes_mods);
        assert_eq!(taken.window.size, Some([800, 600]));

        let mut unchanged = meanwhile.clone();

        unchanged.takes_what_differs(&before, before.clone());

        assert_eq!(unchanged, meanwhile);
    }

    #[test]
    fn a_project_names_the_packs_it_uses_in_their_order() {
        let mut project = Project::named("Walk", "start.toml");

        project.packs = vec!["forest".to_owned(), "rocks-2".to_owned()];

        let written = project.written();

        assert!(
            written.contains("packs = [\"forest\", \"rocks-2\"]"),
            "{written}"
        );
        assert_eq!(Project::read(&written).expect("a project"), project);

        for (word, is) in [
            ("forest", true),
            ("Forest_floor-2", true),
            ("", false),
            ("-forest", false),
            (".forest", false),
            ("forest/rocks", false),
            ("forest.laurus", false),
            ("a b", false),
        ] {
            assert_eq!(is_a_pack_name(word), is, "{word}");
        }

        assert!(!is_a_pack_name(&"a".repeat(65)));
    }
}
