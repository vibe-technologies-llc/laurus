use std::{f32::consts::TAU, iter::repeat_n};

use glam::{DVec3, Vec2, Vec3};
use laurus_render::{Effort, Finish, Material, View};

use crate::{
    gpu_is_skipped,
    lighting::{Chamber, Lit, NIGHT, NO_STOPS, Square, held, matt, mean_nits, near, walked},
};

const NITS: f32 = 3.0;
const METRES_BETWEEN_SHEETS: f32 = 6.0;
const SETTLED: usize = 24;
const NARROW: f32 = 0.02;
const METALS: [(f32, f32); 4] = [(1.0, 0.1), (1.0, 0.2), (1.0, 0.5), (1.0, 1.0)];
const PAINTS: [(f32, f32); 2] = [(0.0, 0.2), (0.0, 0.75)];
const HEIGHTS: [f32; 3] = [1.0, 0.4, 0.1];
const WALKS: usize = 40_000;
const MOST_FACETS_MET: usize = 24;

struct Draws(u64);

impl Draws {
    fn one(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);

        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);

        ((mixed ^ (mixed >> 31)) >> 40) as f32 / (1_u32 << 24) as f32
    }
}

fn shut_off_by_facets(rises: f32, alpha: f32) -> f32 {
    let squared = rises * rises;
    let slope = (1.0 - squared) / squared.max(1e-12);

    (rises.signum() * (1.0 + alpha * alpha * slope).sqrt() - 1.0) * 0.5
}

fn facet_met(from: Vec3, alpha: f32, draws: &mut Draws) -> Vec3 {
    let flattened = Vec3::new(alpha, alpha, 1.0);
    let stretched = (from * flattened).normalize();
    let around = TAU * draws.one();
    let height = (1.0 - draws.one()) * (1.0 + stretched.z) - stretched.z;
    let across = (1.0 - height * height).max(0.0).sqrt();

    let halfway = (Vec2::from_angle(around) * across).extend(height) + stretched;

    (halfway * flattened)
        .max(Vec3::new(f32::MIN, f32::MIN, 0.0))
        .normalize()
}

fn given_back_by_facets(reflects: f32, roughness: f32, height: f32) -> f32 {
    let alpha = roughness * roughness;
    let mut draws = Draws(7);

    let together = (0..WALKS)
        .map(|_| {
            let mut along = Vec3::new(-(1.0 - height * height).sqrt(), 0.0, -height);
            let mut share_below = 1.0_f32;
            let mut left = 1.0_f32;

            for _ in 0..MOST_FACETS_MET {
                let shut_off = shut_off_by_facets(along.z, alpha);
                let drawn = draws.one();

                if along.z > 0.0 && drawn >= 1.0 - share_below.powf(shut_off) {
                    return left;
                }

                share_below = if along.z > 0.0 {
                    share_below / (1.0 - drawn).powf(shut_off.recip())
                } else {
                    share_below / drawn.max(1e-9).powf(shut_off.recip())
                }
                .clamp(0.0, 1.0);

                let facet = facet_met(-along, alpha, &mut draws);
                let cosine = (-along.dot(facet)).clamp(0.0, 1.0);

                left *= reflects + (1.0 - reflects) * (1.0 - cosine).powi(5);
                along += facet * (2.0 * cosine);
            }

            0.0
        })
        .sum::<f32>();

    together / WALKS as f32
}

fn finished(reflects: f32, metalness: f32, roughness: f32) -> Material {
    Material {
        finish: Finish::MetalAndRoughness {
            metalness,
            roughness,
            texture: None,
        },
        ..matt(reflects, 0.0)
    }
}

fn sheets_in_an_even_glow(materials: &[Material]) -> Lit {
    let room = Chamber {
        half: 40.0,
        material: matt(0.0, NITS),
    };

    Lit::of(
        &room
            .squares()
            .into_iter()
            .chain(
                materials
                    .iter()
                    .enumerate()
                    .map(|(sheet, material)| Square {
                        centre: Vec3::X * middle_of(sheet, materials.len()),
                        right: Vec3::X * (METRES_BETWEEN_SHEETS * 0.4),
                        up: Vec3::NEG_Z * (METRES_BETWEEN_SHEETS * 0.4),
                        material: *material,
                    }),
            )
            .collect::<Vec<_>>(),
    )
}

fn middle_of(sheet: usize, sheets: usize) -> f32 {
    (sheet as f32 - (sheets - 1) as f32 * 0.5) * METRES_BETWEEN_SHEETS
}

fn slanted_at(sheet: usize, sheets: usize, height: f32) -> View {
    let from = Vec3::new(0.0, height, (1.0 - height * height).sqrt());
    let middle = Vec3::X * middle_of(sheet, sheets);

    View {
        vertical_field: NARROW,
        ..held(
            (middle + from).as_dvec3(),
            -from,
            Vec3::new(0.0, from.z, -from.y),
            NO_STOPS,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    TracedToTheEnd,
    PlayedStill,
    PlayedWalked,
}

const fn within(how: How, settled: f32, played: f32) -> f32 {
    match how {
        How::TracedToTheEnd => settled,
        How::PlayedStill | How::PlayedWalked => played,
    }
}

fn seen_still_and_played(lit: &mut Lit, view: View) -> [(How, Vec3); 3] {
    let still = repeat_n(view, SETTLED);

    [
        (
            How::TracedToTheEnd,
            lit.filmed(&[], NIGHT, Effort::REFERENCE, still.clone()),
        ),
        (
            How::PlayedStill,
            lit.filmed(&[], NIGHT, Effort::LIVE, still),
        ),
        (
            How::PlayedWalked,
            lit.filmed(
                &[],
                NIGHT,
                Effort::LIVE,
                walked(view, DVec3::X * 0.005, SETTLED as u32),
            ),
        ),
    ]
    .map(|(how, light)| (how, mean_nits(&light)))
}

#[test]
fn what_reflects_all_light_cannot_be_told_from_an_even_glow_however_rough_or_slanted() {
    if gpu_is_skipped() {
        return;
    }

    let finishes = [&METALS[..], &PAINTS[..]].concat();
    let materials = finishes
        .iter()
        .map(|(metalness, roughness)| finished(1.0, *metalness, *roughness))
        .collect::<Vec<_>>();

    let mut lit = sheets_in_an_even_glow(&materials);

    let strays = finishes
        .iter()
        .enumerate()
        .flat_map(|(sheet, finish)| HEIGHTS.map(|height| (sheet, *finish, height)))
        .flat_map(|(sheet, (metalness, roughness), height)| {
            seen_still_and_played(&mut lit, slanted_at(sheet, materials.len(), height))
                .into_iter()
                .filter(|(how, found)| !near(*found, NITS, within(*how, 0.015, 0.035)))
                .map(|(how, found)| {
                    format!(
                        "metalness {metalness}, roughness {roughness}, height {height}, {how:?}: {:.3}",
                        found.y / NITS
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    assert!(strays.is_empty(), "{}", strays.join("\n"));

    lit.heard_nothing();
}

#[test]
fn a_metal_that_keeps_some_light_gives_back_what_a_walk_among_its_facets_does() {
    if gpu_is_skipped() {
        return;
    }

    let finishes = [0.3, 0.7]
        .into_iter()
        .flat_map(|reflects| [0.4, 0.7, 1.0].map(|roughness| (reflects, roughness)))
        .collect::<Vec<_>>();
    let materials = finishes
        .iter()
        .map(|(reflects, roughness)| finished(*reflects, 1.0, *roughness))
        .collect::<Vec<_>>();

    let mut lit = sheets_in_an_even_glow(&materials);

    let strays = finishes
        .iter()
        .enumerate()
        .flat_map(|(sheet, finish)| [1.0, 0.2].map(|height| (sheet, *finish, height)))
        .flat_map(|(sheet, (reflects, roughness), height)| {
            let wanted = given_back_by_facets(reflects, roughness, height);

            seen_still_and_played(&mut lit, slanted_at(sheet, materials.len(), height))
                .into_iter()
                .filter(|(how, found)| !near(*found, NITS * wanted, within(*how, 0.045, 0.06)))
                .map(|(how, found)| {
                    format!(
                        "reflects {reflects}, roughness {roughness}, height {height}, {how:?}: {:.3} against {wanted:.3}",
                        found.y / NITS
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    assert!(strays.is_empty(), "{}", strays.join("\n"));

    lit.heard_nothing();
}
