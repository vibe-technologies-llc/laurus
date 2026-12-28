use std::collections::BTreeMap;

use laurus_asset::{Picture, decoded, files};
use laurus_color::{Primaries, Transfer};
use laurus_scene::{Material, MaterialFile, Resolved as ResolvedMaterial, resolved};
use rayon::prelude::*;

use super::{Finding, Found, Looking, Reads, Resolved, Where};
use crate::gathered::named_within;

const DARKER_THAN_REAL: f64 = 0.01;
const BRIGHTER_THAN_REAL: f64 = 0.92;
const TOO_MUCH_OUT_OF_RANGE: f64 = 0.5;
const HALF_METAL_LOW: f64 = 0.25;
const HALF_METAL_HIGH: f64 = 0.75;
const TOO_MUCH_HALF_METAL: f64 = 0.25;
const HALF_ALPHA: f64 = 0.5;
const MOST_SAMPLED_ALONG_A_SIDE: u32 = 256;

#[derive(Default)]
struct UsesOfAPicture {
    as_colour: Vec<Option<[f32; 3]>>,
    as_finish: Vec<Option<f32>>,
}

struct Colouring {
    srgb: [f64; 256],
    weights: [f64; 3],
}

impl Colouring {
    fn bt709() -> Option<Self> {
        let weights = Primaries::BT709.luminance_weights()?;
        let srgb = std::array::from_fn(|step| Transfer::Srgb.decoded(step as f64 / 255.0));

        Some(Self { srgb, weights })
    }

    fn luminance(&self, [r, g, b, _]: [u8; 4], factor: [f32; 3]) -> f64 {
        let [wr, wg, wb] = self.weights;

        wr * self.srgb[usize::from(r)] * f64::from(factor[0])
            + wg * self.srgb[usize::from(g)] * f64::from(factor[1])
            + wb * self.srgb[usize::from(b)] * f64::from(factor[2])
    }
}

fn resolved_material(looking: &Looking<'_>, reads: &Reads, file: &str) -> Option<ResolvedMaterial> {
    let by = looking.folder.join(file);

    resolved(file, |named| {
        if named == file {
            return reads
                .get(file)
                .and_then(|read| read.material.clone())
                .ok_or_else(|| laurus_scene::Error::NotRead {
                    file: file.to_owned(),
                });
        }

        let path = looking
            .found(&by, named)
            .ok_or_else(|| laurus_scene::Error::NotRead {
                file: named.to_owned(),
            })?;

        if let Some(within) = named_within(looking.folder, &path)
            && files::pack_around(&path).is_none()
            && let Some(material) = reads.get(&within).and_then(|read| read.material.as_ref())
        {
            return Ok(material.clone());
        }

        let text = files::read_to_string(&path).map_err(|_| laurus_scene::Error::NotRead {
            file: named.to_owned(),
        })?;

        MaterialFile::read(&text)
    })
    .ok()
}

fn is_plain_dielectric(material: &Material, is_coded: bool) -> bool {
    let glows = material.nits > 0.0 && material.glow.iter().any(|&channel| channel > 0.0);

    !is_coded && material.metal == 0.0 && material.finish_picture.is_empty() && !glows
}

fn sampled(picture: &Picture) -> impl Iterator<Item = [u8; 4]> + '_ {
    let columns = picture.width.min(MOST_SAMPLED_ALONG_A_SIDE);
    let rows = picture.height.min(MOST_SAMPLED_ALONG_A_SIDE);

    (0..rows).flat_map(move |row| {
        let y = (u64::from(row) * u64::from(picture.height) / u64::from(rows)) as usize;
        let start = y * picture.width as usize;

        (0..columns).map(move |column| {
            let x = (u64::from(column) * u64::from(picture.width) / u64::from(columns)) as usize;

            picture.pixels[start + x]
        })
    })
}

fn colour_shares(picture: &Picture, colouring: &Colouring, factor: [f32; 3]) -> (f64, f64) {
    let mut weighed = 0_u64;
    let mut dark = 0_u64;
    let mut bright = 0_u64;

    for texel in sampled(picture) {
        if f64::from(texel[3]) / 255.0 <= HALF_ALPHA {
            continue;
        }

        weighed += 1;

        let luminance = colouring.luminance(texel, factor);

        if luminance < DARKER_THAN_REAL {
            dark += 1;
        } else if luminance > BRIGHTER_THAN_REAL {
            bright += 1;
        }
    }

    if weighed == 0 {
        return (0.0, 0.0);
    }

    (dark as f64 / weighed as f64, bright as f64 / weighed as f64)
}

fn half_metal_share(picture: &Picture, factor: f32) -> f64 {
    let mut weighed = 0_u64;
    let mut half = 0_u64;

    for texel in sampled(picture) {
        weighed += 1;

        let metal = f64::from(texel[2]) / 255.0 * f64::from(factor);

        if (HALF_METAL_LOW..=HALF_METAL_HIGH).contains(&metal) {
            half += 1;
        }
    }

    if weighed == 0 {
        0.0
    } else {
        half as f64 / weighed as f64
    }
}

fn colour_finding(
    picture: &Picture,
    colouring: &Colouring,
    uses: &[Option<[f32; 3]>],
) -> Option<Finding> {
    if uses.is_empty() || uses.iter().any(Option::is_none) {
        return None;
    }

    let mut least_dark = 1.0_f64;
    let mut least_bright = 1.0_f64;

    for factor in uses.iter().flatten() {
        let (dark, bright) = colour_shares(picture, colouring, *factor);

        least_dark = least_dark.min(dark);
        least_bright = least_bright.min(bright);
    }

    if least_dark > TOO_MUCH_OUT_OF_RANGE {
        Some(Finding::DarkerThanReal { share: least_dark })
    } else if least_bright > TOO_MUCH_OUT_OF_RANGE {
        Some(Finding::BrighterThanReal {
            share: least_bright,
        })
    } else {
        None
    }
}

fn finish_finding(picture: &Picture, uses: &[Option<f32>]) -> Option<Finding> {
    if uses.is_empty() || uses.iter().any(|metal| !metal.is_some_and(|m| m > 0.0)) {
        return None;
    }

    let mut least_half = 1.0_f64;

    for metal in uses.iter().flatten() {
        least_half = least_half.min(half_metal_share(picture, *metal));
    }

    (least_half > TOO_MUCH_HALF_METAL).then_some(Finding::HalfAMetal { share: least_half })
}

pub(super) fn pictures_out_of_range(looking: &Looking<'_>, reads: &Reads) -> Vec<Found> {
    let Some(colouring) = Colouring::bt709() else {
        return Vec::new();
    };

    let mut by_picture: BTreeMap<String, UsesOfAPicture> = BTreeMap::new();

    for (file, read) in reads {
        if read.material.is_none() {
            continue;
        }

        let Some(ResolvedMaterial {
            material, by_nodes, ..
        }) = resolved_material(looking, reads, file)
        else {
            continue;
        };

        let is_coded = !material.code.is_empty() || by_nodes.is_some();
        let by = looking.folder.join(file);

        if !material.colour_picture.is_empty()
            && let Resolved::Within(picture) = looking.resolved(&by, &material.colour_picture)
        {
            let factor = is_plain_dielectric(&material, is_coded).then_some(material.colour);

            by_picture
                .entry(picture)
                .or_default()
                .as_colour
                .push(factor);
        }

        if !material.finish_picture.is_empty()
            && let Resolved::Within(picture) = looking.resolved(&by, &material.finish_picture)
        {
            let factor = (!is_coded).then_some(material.metal);

            by_picture
                .entry(picture)
                .or_default()
                .as_finish
                .push(factor);
        }
    }

    by_picture
        .into_par_iter()
        .filter(|(_, uses)| {
            let checks_colour =
                !uses.as_colour.is_empty() && uses.as_colour.iter().all(Option::is_some);
            let checks_finish = !uses.as_finish.is_empty()
                && uses
                    .as_finish
                    .iter()
                    .all(|metal| metal.is_some_and(|m| m > 0.0));

            checks_colour || checks_finish
        })
        .flat_map_iter(|(file, uses)| {
            let Ok(bytes) = files::read(&looking.folder.join(&file)) else {
                return Vec::new();
            };
            let Ok(picture) = decoded(&bytes) else {
                return Vec::new();
            };

            [
                colour_finding(&picture, &colouring, &uses.as_colour),
                finish_finding(&picture, &uses.as_finish),
            ]
            .into_iter()
            .flatten()
            .map(|is| Found {
                at: Where::of(&file),
                is,
            })
            .collect()
        })
        .collect()
}
