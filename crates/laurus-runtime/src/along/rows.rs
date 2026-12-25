use std::{collections::BTreeMap, sync::Arc};

use glam::{DVec3, Vec2, Vec3};
use laurus_asset::{Stands, Stood};
use laurus_physics::{Grows, Stem};
use laurus_scene::Row;

const METRES_OF_A_CELL: f32 = 8.0;
const IN_A_CHUNK: usize = 32;
const MODELS_IN_A_ROW: usize = 4;

const ALONG: usize = 0;
const FIRST: usize = 1;
const LAST: usize = 2;
const AT_POINTS: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct InARow {
    pub row: Row,
    pub stood: Vec<Stood>,
    models: [String; MODELS_IN_A_ROW],
    cells: BTreeMap<[i32; 2], Vec<u32>>,
    around: [Vec3; 2],
    largest: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chunk {
    pub middle: DVec3,
    pub reach: f64,
}

const fn which(stands: Stands) -> usize {
    match stands {
        Stands::Along => ALONG,
        Stands::First => FIRST,
        Stands::Last => LAST,
        Stands::AtAPoint => AT_POINTS,
    }
}

fn cell_of(at: Vec2) -> [i32; 2] {
    (at / METRES_OF_A_CELL)
        .to_array()
        .map(|cell| cell.floor() as i32)
}

fn flat(at: DVec3) -> Vec2 {
    Vec2::new(at.x as f32, at.z as f32)
}

fn models_of(row: &Row) -> [String; MODELS_IN_A_ROW] {
    let either =
        |own: &str, otherwise: &str| if own.is_empty() { otherwise } else { own }.to_owned();
    let [along, first, last, at_points] = row.files();

    let at_an_end = either(at_points, along);

    [
        along.to_owned(),
        either(first, &at_an_end),
        either(last, &at_an_end),
        at_an_end,
    ]
}

impl InARow {
    pub fn of(row: Row, stood: Vec<Stood>) -> Self {
        let mut cells: BTreeMap<[i32; 2], Vec<u32>> = BTreeMap::new();

        for (number, stood) in stood.iter().enumerate() {
            cells
                .entry(cell_of(flat(stood.at)))
                .or_default()
                .push(number as u32);
        }

        let around = stood
            .iter()
            .map(|stood| stood.at.as_vec3())
            .fold([Vec3::INFINITY, Vec3::NEG_INFINITY], |[least, most], at| {
                [least.min(at), most.max(at)]
            });

        Self {
            models: models_of(&row),
            largest: stood
                .iter()
                .map(|stood| stood.size as f32)
                .fold(f32::MIN_POSITIVE, f32::max),
            row,
            stood,
            cells,
            around,
        }
    }

    pub fn file_of(&self, stood: &Stood) -> &str {
        &self.models[which(stood.stands)]
    }

    pub const fn files(&self) -> &[String; MODELS_IN_A_ROW] {
        &self.models
    }

    pub fn chunks(&self) -> impl Iterator<Item = Chunk> {
        self.stood.chunks(IN_A_CHUNK).map(|stood| {
            let [least, most] = stood.iter().map(|stood| stood.at).fold(
                [DVec3::INFINITY, DVec3::NEG_INFINITY],
                |[least, most], at| [least.min(at), most.max(at)],
            );

            Chunk {
                middle: least.midpoint(most),
                reach: least.distance(most) / 2.0,
            }
        })
    }

    pub fn in_chunk(&self, chunk: usize) -> impl Iterator<Item = (usize, &Stood)> {
        self.stood
            .iter()
            .enumerate()
            .skip(chunk * IN_A_CHUNK)
            .take(IN_A_CHUNK)
    }
}

pub struct Together {
    rows: Vec<Arc<InARow>>,
    files: Vec<String>,
}

impl Together {
    pub fn of(rows: Vec<Arc<InARow>>) -> Self {
        let files = rows.iter().flat_map(|row| row.models.clone()).collect();

        Self { rows, files }
    }
}

impl Grows for Together {
    fn largest(&self) -> f32 {
        self.rows
            .iter()
            .map(|row| row.largest)
            .fold(f32::MIN_POSITIVE, f32::max)
    }

    fn around(&self) -> [Vec3; 2] {
        self.rows.iter().map(|row| row.around).fold(
            [Vec3::INFINITY, Vec3::NEG_INFINITY],
            |[least, most], [one, other]| [least.min(one), most.max(other)],
        )
    }

    fn grown_between(&self, least: Vec2, most: Vec2) -> Vec<Stem> {
        self.rows
            .iter()
            .enumerate()
            .flat_map(|(number, row)| {
                row.grown_between(least, most)
                    .into_iter()
                    .map(move |stem| Stem {
                        model: stem.model + number * MODELS_IN_A_ROW,
                        ..stem
                    })
            })
            .collect()
    }

    fn models(&self) -> &[String] {
        &self.files
    }
}

impl Grows for InARow {
    fn largest(&self) -> f32 {
        self.largest
    }

    fn around(&self) -> [Vec3; 2] {
        self.around
    }

    fn grown_between(&self, least: Vec2, most: Vec2) -> Vec<Stem> {
        let [from, to] = [least, most].map(cell_of);
        let is_within = |number: &u32| {
            let at = flat(self.stood[*number as usize].at);

            at.cmpge(least).all() && at.cmplt(most).all()
        };

        let mut found: Vec<u32> = self
            .cells
            .range([from[0], i32::MIN]..=[to[0], i32::MAX])
            .filter(|([_, z], _)| (from[1]..=to[1]).contains(z))
            .flat_map(|(_, numbers)| numbers)
            .copied()
            .filter(is_within)
            .collect();

        found.sort_unstable();

        found
            .into_iter()
            .map(|number| {
                let stood = &self.stood[number as usize];

                Stem {
                    at: stood.at.as_vec3(),
                    turned: stood.turned.as_quat(),
                    size: stood.size as f32,
                    model: which(stood.stands),
                }
            })
            .collect()
    }

    fn models(&self) -> &[String] {
        &self.models
    }
}
