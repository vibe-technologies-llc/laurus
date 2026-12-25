pub mod scripts;
pub mod tables;
#[cfg(test)]
mod tests;

use laurus_scene::{AnyOf, Keyed, Keys, Material, Part, Parts, Wears};
use toml::{Table, Value};

use crate::{cutscenes::Lane, saves::PICTURE_OF};

const FILE: &str = "file";
const KEYS: &str = "keys";
const SETS: &str = "sets";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedAs {
    Model,
    Sound,
    Script,
    Picture,
    Video,
    Font,
    Sky,
    Table,
    Profile,
    Material,
    Effect,
    Shader,
    Story,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spelt {
    Alone,
    OneALine,
    BySlot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldOfAFile {
    pub part: &'static str,
    pub field: &'static str,
    pub takes: NamedAs,
    pub spelt: Spelt,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedFile {
    pub part: String,
    pub field: &'static str,
    pub file: String,
}

const fn alone(part: &'static str, field: &'static str, takes: NamedAs) -> FieldOfAFile {
    FieldOfAFile {
        part,
        field,
        takes,
        spelt: Spelt::Alone,
    }
}

const fn by_slot(part: &'static str) -> FieldOfAFile {
    FieldOfAFile {
        part,
        field: "wears",
        takes: NamedAs::Material,
        spelt: Spelt::BySlot,
    }
}

pub const FIELDS: [FieldOfAFile; 60] = [
    alone("model", FILE, NamedAs::Model),
    by_slot("model"),
    alone("motion", "clips_of", NamedAs::Model),
    alone("effect", FILE, NamedAs::Effect),
    alone("story", FILE, NamedAs::Story),
    FieldOfAFile {
        part: "sound",
        field: FILE,
        takes: NamedAs::Sound,
        spelt: Spelt::OneALine,
    },
    alone("layer", FILE, NamedAs::Sound),
    alone("music", "stinger", NamedAs::Sound),
    alone("script", FILE, NamedAs::Script),
    alone("video", FILE, NamedAs::Video),
    alone("picture", FILE, NamedAs::Picture),
    alone("pointer", FILE, NamedAs::Picture),
    alone("terrain", "heights", NamedAs::Picture),
    alone("terrain", "holes", NamedAs::Picture),
    alone("ground", "colour", NamedAs::Picture),
    alone("ground", "relief", NamedAs::Picture),
    alone("ground", "rough", NamedAs::Picture),
    alone("ground", "painted", NamedAs::Picture),
    alone("strewn", "painted", NamedAs::Picture),
    alone("strewn", "model", NamedAs::Model),
    alone("row", "model", NamedAs::Model),
    alone("row", "first", NamedAs::Model),
    alone("row", "last", NamedAs::Model),
    alone("row", "at_points", NamedAs::Model),
    by_slot("row"),
    alone("moulding", "model", NamedAs::Model),
    alone("moulding", "first", NamedAs::Model),
    alone("moulding", "last", NamedAs::Model),
    by_slot("moulding"),
    alone("profile", "material", NamedAs::Material),
    alone("cable", "material", NamedAs::Material),
    alone("block", "material", NamedAs::Material),
    alone("sky", "picture", NamedAs::Sky),
    alone("view", "table", NamedAs::Table),
    alone("lamp", "profile", NamedAs::Profile),
    alone("spot", "picture", NamedAs::Picture),
    alone("sprite", "picture", NamedAs::Picture),
    alone("sprite", "normals", NamedAs::Picture),
    alone("sprite", "glow", NamedAs::Picture),
    alone("particles", "picture", NamedAs::Picture),
    alone("decal", "picture", NamedAs::Picture),
    alone("decal", "relief", NamedAs::Picture),
    alone("decal", "finish", NamedAs::Picture),
    alone("tilemap", "tileset", NamedAs::Picture),
    alone("tilemap", "normals", NamedAs::Picture),
    alone("tilemap", "glow", NamedAs::Picture),
    alone("words", "font", NamedAs::Font),
    alone(Material::NAME, "after", NamedAs::Material),
    alone(Material::NAME, "code", NamedAs::Shader),
    alone(Material::NAME, "colour_picture", NamedAs::Picture),
    alone(Material::NAME, "finish_picture", NamedAs::Picture),
    alone(Material::NAME, "relief_picture", NamedAs::Picture),
    alone(Material::NAME, "occlusion_picture", NamedAs::Picture),
    alone(Material::NAME, "glow_picture", NamedAs::Picture),
    alone(Material::NAME, "sheen_picture", NamedAs::Picture),
    alone(Material::NAME, "seeps_picture", NamedAs::Picture),
    alone(Material::NAME, "seeps_forward_picture", NamedAs::Picture),
    alone(Material::NAME, "coat_picture", NamedAs::Picture),
    alone(Material::NAME, "coat_relief_picture", NamedAs::Picture),
    alone(Material::NAME, "grain_picture", NamedAs::Picture),
];

pub fn names_a_file(part: &str, field: &str) -> Option<FieldOfAFile> {
    FIELDS
        .into_iter()
        .find(|of| of.part == part && of.field == field)
}

impl FieldOfAFile {
    pub fn files_in(self, held: &str) -> Vec<String> {
        let named: Vec<String> = match self.spelt {
            Spelt::Alone => vec![held.to_owned()],
            Spelt::OneALine => AnyOf::read(held).each().map(str::to_owned).collect(),
            Spelt::BySlot => Wears::read(held).files().map(str::to_owned).collect(),
        };

        named
            .into_iter()
            .filter(|file| !file.is_empty() && !file.starts_with(PICTURE_OF))
            .collect()
    }
}

fn files_a_lane_sets(lane: &Table) -> Vec<String> {
    let text = |key| lane.get(key).and_then(Value::as_str);

    let Some((part, field)) = text(SETS).and_then(|sets| sets.split_once('.')) else {
        return Vec::new();
    };

    let Some((of, keys)) = names_a_file(part, field).zip(text(KEYS)) else {
        return Vec::new();
    };

    Keys::read(keys)
        .unwrap_or_default()
        .iter()
        .filter_map(|key| match &key.is {
            Keyed::Text(file) => Some(of.files_in(file)),
            _ => None,
        })
        .flatten()
        .collect()
}

pub fn files_named_in(parts: &Parts) -> impl Iterator<Item = NamedFile> + '_ {
    let of_fields = parts.iter().flat_map(|(part, table)| {
        FIELDS
            .into_iter()
            .filter(move |of| of.part == part)
            .filter_map(|of| Some((of, table.get(of.field)?.as_str()?)))
            .flat_map(move |(of, held)| {
                of.files_in(held).into_iter().map(move |file| NamedFile {
                    part: part.clone(),
                    field: of.field,
                    file,
                })
            })
    });
    let of_lanes = parts.get(Lane::NAME).into_iter().flat_map(|lane| {
        files_a_lane_sets(lane).into_iter().map(|file| NamedFile {
            part: Lane::NAME.to_owned(),
            field: KEYS,
            file,
        })
    });

    of_fields.chain(of_lanes)
}
