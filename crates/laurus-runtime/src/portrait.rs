mod studio;

use std::{
    cell::RefCell,
    collections::BTreeSet,
    io::ErrorKind,
    iter::repeat_n,
    path::{Path, PathBuf},
    thread::sleep,
    time::{Duration, Instant},
};

use glam::Vec3;
use laurus_asset::{
    Library, Made, Model, Picture, Plain, Since, Wanted, imported, name_of_a_model, plain_cooked,
};
use laurus_platform::Size;
use laurus_render::{
    Effort, Exposure, Eye as Seeing, Footage, Gpu, Grading, Lens, Lent, Loader, Material,
    MaterialId, Placings, Projected, Scene, Shot, Shutter, Sky, Studio, View, World,
};
use laurus_scene as scene;
use laurus_video::{Film, Still, Stopped};
use png::{BitDepth, ColorType, EncodingError};

use crate::{
    capture::SDR,
    error::{Error, Result},
    films::{Developing, LeftToTheProcessor},
    materials::{MaterialBringer, MaterialDrafts, material_among, pictures_of_a_material},
    models::{
        lamps_alone, makes_do, materials_of, meshes_of, reach_of, standing_alone, textures_of,
    },
    roots::Roots,
    shared_values::SharedValues,
    sound::recorded_at,
    watch::Eye,
};

pub const PIXELS_ACROSS_A_PORTRAIT: u32 = 256;

const SAMPLES_ACROSS_A_PIXEL: u32 = 2;
const SAMPLES_IN_A_PIXEL: u32 = SAMPLES_ACROSS_A_PIXEL * SAMPLES_ACROSS_A_PIXEL;
const FRAMES_IT_SETTLES_IN: usize = 32;
const A_FRAME: Duration = Duration::from_millis(16);
const SEEN_FROM: Vec3 = Vec3::new(0.8, 0.6, 1.2);
const TOWARD_THE_SUN: Vec3 = Vec3::new(-0.6, 0.9, 0.7);
const FIELD: f32 = 0.5;
const ROOM_AROUND: f32 = 1.08;
const SMALLEST_REACH: f32 = 0.02;
const IN_DAYLIGHT: Exposure = Exposure::Held { stops: 13.0 };
const SHARE_OF_A_FILM_PASSED_OVER: f64 = 0.25;
const MOST_SECONDS_PASSED_OVER: f64 = 10.0;
const SECONDS_PASSED_OVER_OF_A_FILM_OF_UNSAID_LENGTH: f64 = 2.0;
const LONGEST_WAIT_FOR_A_STILL: Duration = Duration::from_secs(10);
const ALL_OF_IT: f32 = 1.0;
const OF_A_BALL: f32 = 0.64;
const TEXELS_WORTH_SHOWING: Since = Since::SidesOf(1024);
const LOOKS_AGAIN_AFTER: Duration = Duration::from_millis(1);

pub struct Portrait {
    pub picture: Picture,
    pub made: Made,
}

pub struct Fitting {
    pub picture: Picture,
    pub made_of: Vec<PathBuf>,
}

enum Dress<'a> {
    Itself,
    ByItsValues(&'a dyn Fn(&mut Loader) -> Result<Material>),
    ByCode(&'a dyn Fn(&mut Loader) -> Result<MaterialId>),
}

pub struct Portraits {
    gpu: Gpu,
    wanted: Wanted,
    library: Library,
    studio: Option<Studio>,
    developing: Developing,
}

fn daylight() -> Sky {
    Sky {
        toward_the_sun: TOWARD_THE_SUN.normalize(),
        ..Sky::default()
    }
}

fn framing([least, most]: [Vec3; 2]) -> View {
    let centre = (least + most) * 0.5;
    let half = ((most - least) * 0.5).max(Vec3::splat(SMALLEST_REACH));
    let toward = -SEEN_FROM.normalize();
    let right = toward.cross(Vec3::Y).normalize();

    let up = right.cross(toward);
    let slope = (FIELD * 0.5).tan();

    let away = (0..8)
        .map(|corner| {
            let signs = Vec3::new(
                if corner & 1 == 0 { -1.0 } else { 1.0 },
                if corner & 2 == 0 { -1.0 } else { 1.0 },
                if corner & 4 == 0 { -1.0 } else { 1.0 },
            );
            let from_the_centre = half * signs;

            let nearer = -from_the_centre.dot(toward);
            let aside = from_the_centre
                .dot(right)
                .abs()
                .max(from_the_centre.dot(up).abs());

            nearer + aside / slope
        })
        .fold(0.0, f32::max);

    View {
        position: (centre - toward * away * ROOM_AROUND).as_dvec3(),
        toward,
        up: Vec3::Y,
        vertical_field: FIELD,
        exposure: IN_DAYLIGHT,
        white: None,
        flat: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
    }
}

fn within([least, most]: [Vec3; 2], share: f32) -> [Vec3; 2] {
    let centre = (least + most) * 0.5;
    let half = (most - least) * 0.5 * share;

    [centre - half, centre + half]
}

fn some_way_into(lasts: Option<f64>) -> f64 {
    lasts.map_or(SECONDS_PASSED_OVER_OF_A_FILM_OF_UNSAID_LENGTH, |lasts| {
        (lasts * SHARE_OF_A_FILM_PASSED_OVER).clamp(0.0, MOST_SECONDS_PASSED_OVER)
    })
}

fn fitted([width, height]: [u32; 2]) -> Size {
    let most = PIXELS_ACROSS_A_PORTRAIT * SAMPLES_ACROSS_A_PIXEL;
    let longest = width.max(height).max(1);

    let across = |side: u32| {
        let fitted = u64::from(side) * u64::from(most.min(longest)) / u64::from(longest);

        u32::try_from(fitted).unwrap_or(most).max(1)
    };

    Size {
        width: across(width),
        height: across(height),
    }
}

fn eight_bits(part: f32) -> u8 {
    (part.clamp(0.0, 1.0) * f32::from(u8::MAX)).round() as u8
}

fn gathered(developed: &[[f32; 4]], seen: &[[u32; 2]]) -> Picture {
    let side = PIXELS_ACROSS_A_PORTRAIT;
    let across = (side * SAMPLES_ACROSS_A_PIXEL) as usize;

    let pixels = (0..side * side)
        .map(|pixel| {
            let [x, y] =
                [pixel % side, pixel / side].map(|at| (at * SAMPLES_ACROSS_A_PIXEL) as usize);

            let samples = (0..SAMPLES_IN_A_PIXEL as usize).map(|sample| {
                (y + sample / SAMPLES_ACROSS_A_PIXEL as usize) * across
                    + x
                    + sample % SAMPLES_ACROSS_A_PIXEL as usize
            });

            let covered: Vec<usize> = samples
                .filter(|sample| seen.get(*sample).is_some_and(|seen| seen[0] != 0))
                .collect();

            let colour = covered
                .iter()
                .filter_map(|sample| developed.get(*sample))
                .fold([0.0; 3], |sum, sample| {
                    [sum[0] + sample[0], sum[1] + sample[1], sum[2] + sample[2]]
                })
                .map(|sum| eight_bits(sum / covered.len().max(1) as f32));

            [
                colour[0],
                colour[1],
                colour[2],
                eight_bits(covered.len() as f32 / SAMPLES_IN_A_PIXEL as f32),
            ]
        })
        .collect();

    Picture {
        width: side,
        height: side,
        pixels,
    }
}

fn as_png(picture: &Picture) -> std::result::Result<Vec<u8>, EncodingError> {
    let mut bytes = Vec::new();

    let mut encoder = png::Encoder::new(&mut bytes, picture.width, picture.height);

    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);

    let mut writer = encoder.write_header()?;

    writer.write_image_data(picture.pixels.as_flattened())?;
    writer.finish()?;

    Ok(bytes)
}

impl Portraits {
    pub fn new(gpu: &Gpu, library: &Path, wanted: Wanted) -> Self {
        Self {
            gpu: gpu.clone(),
            wanted: wanted.clone(),
            library: Library::in_folder(library).while_it_is(wanted),
            studio: None,
            developing: Developing::on(gpu),
        }
    }

    pub fn of(&mut self, model: &Path) -> Result<Portrait> {
        let asset = |source| Error::Asset { source };
        let packed = self.library.of_the_pack_around(model);
        let name = name_of_a_model(model).map_err(asset)?;

        match self.library.portrait(&name) {
            Ok(picture) => {
                return Ok(Portrait {
                    picture,
                    made: Made::Before,
                });
            }

            Err(laurus_asset::Error::Reading { source, .. })
                if source.kind() == ErrorKind::NotFound => {}

            Err(error) => tracing::debug!(
                error = &error as &dyn std::error::Error,
                model = %model.display(),
                "the portrait of a model is drawn again"
            ),
        }

        let library = packed.as_ref().unwrap_or(&self.library);
        let cooked = imported(model, library).map_err(asset)?;
        let picture = self.drawn(
            model,
            packed.as_ref(),
            &cooked.it,
            (Dress::Itself, ALL_OF_IT),
        )?;

        let png = as_png(&picture).map_err(|source| Error::EncodingAPortrait {
            model: model.to_owned(),
            source: Box::new(source),
        })?;

        if let Err(error) = self.library.keeps_a_portrait(&cooked.name, &png) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                model = %model.display(),
                "the portrait of a model was not kept"
            );
        }

        Ok(Portrait {
            picture,
            made: Made::JustNow,
        })
    }

    pub fn of_a_film(&mut self, file: &Path) -> Result<Picture> {
        let film = |source| Error::Film {
            path: file.to_owned(),
            source,
        };
        let stopped = |stopped| match stopped {
            Stopped::Film(source) => film(source),
            Stopped::Screen { source } => Error::Render { source },
        };
        let render = |source| Error::Render { source };

        let opened = Film::open(file, recorded_at).map_err(film)?;
        let still = match self.still_of(&opened, some_way_into(opened.lasts())) {
            Ok(Some(still)) => Some(still),
            Ok(None) | Err(_) => self.still_of(&opened, 0.0).map_err(stopped)?,
        };
        let still = still.ok_or_else(|| Error::NothingToPortray {
            file: file.to_owned(),
        })?;

        let mut footage = Footage::default();
        let size = fitted(still.size);

        footage.put(still.texels);

        let studio = match &mut self.studio {
            Some(studio) => studio,
            None => self.studio.insert(Studio::new(&self.gpu).map_err(render)?),
        };
        let developed = studio.screens(&footage, size, &SDR).map_err(render)?;

        Ok(Picture {
            width: size.width,
            height: size.height,
            pixels: developed
                .into_iter()
                .map(|[red, green, blue, _]| {
                    [
                        eight_bits(red),
                        eight_bits(green),
                        eight_bits(blue),
                        u8::MAX,
                    ]
                })
                .collect(),
        })
    }

    fn still_of(
        &self,
        film: &Film,
        from: f64,
    ) -> std::result::Result<Option<Still<Projected>>, Stopped<laurus_render::Error>> {
        let developer = self
            .developing
            .developer_of(film, &LeftToTheProcessor::default());
        let mut rolling = film.rolls_on(developer, from)?;
        let began = Instant::now();

        loop {
            if let Some(still) = rolling.at(from) {
                return Ok(Some(still));
            }

            if let Some(failure) = rolling.take_failure() {
                return Err(failure);
            }

            if rolling.has_ended()
                || self.wanted.is_given_up()
                || began.elapsed() > LONGEST_WAIT_FOR_A_STILL
            {
                return Ok(None);
            }

            sleep(LOOKS_AGAIN_AFTER);
        }
    }

    pub fn of_a_material(
        &mut self,
        file: &str,
        (drafts, roots, shared): (&MaterialDrafts, &Roots, &SharedValues),
        on: Option<&Path>,
    ) -> Result<Fitting> {
        let asset = |source| Error::Asset { source };
        let resolved = material_among(file, drafts, |file| roots.found(file))?;
        let packed = on.and_then(|model| self.library.of_the_pack_around(model));

        let library = packed.as_ref().unwrap_or(&self.library);
        let model = match on {
            Some(model) => imported(model, library),
            None => plain_cooked(Plain::Ball, library),
        }
        .map_err(asset)?
        .it;

        let own = Library::in_folder(self.library.folder()).while_it_is(self.wanted.clone());
        let bringer = MaterialBringer::over(own, roots.clone(), Eye::default())
            .that_shows(TEXELS_WORTH_SHOWING)
            .sharing(shared);
        let pictures = pictures_of_a_material(&resolved.material);
        let of_its_code = RefCell::new(BTreeSet::<String>::new());
        let shares_from = RefCell::new(BTreeSet::<PathBuf>::new());
        let by_its_values = |loader: &mut Loader| bringer.dresses(&resolved.material, loader);

        let by_code = |loader: &mut Loader| {
            let loaded = bringer.loads_all(file, &resolved, loader)?;

            of_its_code.replace(loaded.files().cloned().collect());
            shares_from.replace(loaded.shares_from().clone());

            Ok(loaded.material)
        };

        let picture = self.drawn(
            on.unwrap_or(Path::new(file)),
            packed.as_ref(),
            &model,
            (
                if resolved.material.code.is_empty() {
                    Dress::ByItsValues(&by_its_values)
                } else {
                    Dress::ByCode(&by_code)
                },
                if on.is_some() { ALL_OF_IT } else { OF_A_BALL },
            ),
        )?;

        let of_its_code = of_its_code.into_inner();
        let made_of = [file]
            .into_iter()
            .chain(resolved.made_after.iter().map(String::as_str))
            .chain(pictures.iter().map(|picture| picture.file))
            .chain(of_its_code.iter().map(String::as_str))
            .filter(|file| !file.is_empty())
            .filter_map(|file| roots.found(file).ok())
            .chain(shares_from.into_inner())
            .collect();

        Ok(Fitting { picture, made_of })
    }

    fn drawn(
        &mut self,
        file: &Path,
        packed: Option<&Library>,
        model: &Model,
        (wears, share_of_its_reach): (Dress<'_>, f32),
    ) -> Result<Picture> {
        let render = |source| Error::Render { source };
        let library = packed.unwrap_or(&self.library);
        let reach = reach_of(model, &[])
            .map(|reach| within(reach, share_of_its_reach))
            .ok_or_else(|| Error::NothingToPortray {
                file: PathBuf::from(file),
            })?;

        let mut world = World::new(&self.gpu).map_err(render)?;

        let mut loader = world.loader();

        makes_do(library, &mut loader, model, &file.display().to_string());

        let textures = textures_of(&mut loader, library, model)?;
        let mut materials = materials_of(model, &textures, &scene::Model::default());

        if let Dress::ByItsValues(dresses) = wears {
            materials.fill(dresses(&mut loader)?);
        }

        let mut meshes = meshes_of(&mut loader, model, &[], &materials).map_err(render)?;
        let parcel = loader
            .parcel()
            .and_then(|parcel| world.take_in(parcel))
            .map_err(render)?;

        if let Dress::ByCode(dresses) = wears {
            let mut loader = world.loader();

            let material = dresses(&mut loader)?;
            let by = loader
                .parcel()
                .and_then(|parcel| world.take_in(parcel))
                .map_err(render)?;

            let lent: Vec<(usize, Lent)> = (0..materials.len())
                .map(|slot| (slot, Lent { by, material }))
                .collect();
            let fitted = world.puts_on_what_is_lent(parcel, &lent).map_err(render)?;

            for mesh in meshes.iter_mut().flatten() {
                *mesh = fitted.instead.get(mesh).copied().unwrap_or(*mesh);
            }

            world.finishes_its_codes().map_err(render)?;
        }

        let (sky, exposure) = if !matches!(wears, Dress::Itself) {
            (
                studio::lit_evenly(&mut world).map_err(render)?,
                studio::HELD,
            )
        } else {
            (daylight(), IN_DAYLIGHT)
        };

        let mut placings = Placings::new();

        for placing in standing_alone(model, &meshes) {
            placings.stand(placing);
        }

        let lamps = lamps_alone(model);
        let shot = Shot {
            scene: Scene {
                placings: &placings,
                lamps: &lamps,
                sky,
                ..Scene::default()
            },
            view: View {
                exposure,
                ..framing(reach)
            },
            effort: Effort::LIVE,
            size: Size {
                width: PIXELS_ACROSS_A_PORTRAIT * SAMPLES_ACROSS_A_PIXEL,
                height: PIXELS_ACROSS_A_PORTRAIT * SAMPLES_ACROSS_A_PIXEL,
            },
            since_the_last: A_FRAME,
            reveals: None,
        };

        let studio = match &mut self.studio {
            Some(studio) => studio,
            None => self.studio.insert(Studio::new(&self.gpu).map_err(render)?),
        };

        let seen = studio
            .sighted(&world, &mut Seeing::new(), &shot)
            .map_err(render)?
            .seen;
        let filmed = studio
            .filmed(&world, repeat_n(shot, FRAMES_IT_SETTLES_IN), &SDR)
            .map_err(render)?;

        Ok(gathered(&filmed.developed, &seen))
    }
}

#[cfg(test)]
mod tests {
    use glam::{BVec3, Vec3};
    use laurus_platform::Size;

    use super::{PIXELS_ACROSS_A_PORTRAIT, SAMPLES_ACROSS_A_PIXEL, framing, gathered};

    const SQUARE: Size = Size {
        width: PIXELS_ACROSS_A_PORTRAIT,
        height: PIXELS_ACROSS_A_PORTRAIT,
    };

    #[test]
    fn a_model_is_framed_whole_whatever_its_size_and_fills_its_portrait_unless_it_is_tiny() {
        let reaches = [
            ([Vec3::splat(-0.5), Vec3::splat(0.5)], true),
            (
                [Vec3::new(-50.0, 0.0, -0.1), Vec3::new(50.0, 1.0, 0.1)],
                true,
            ),
            ([Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.2, 30.0, 0.2)], true),
            ([Vec3::splat(1000.0), Vec3::splat(1000.001)], false),
            ([Vec3::ZERO, Vec3::ZERO], false),
        ];

        for ([least, most], fills) in reaches {
            let view = framing([least, most]);

            let corners: Vec<[f32; 2]> = (0..8)
                .map(|corner| {
                    let at = Vec3::select(
                        BVec3::new(corner & 1 == 1, corner & 2 == 2, corner & 4 == 4),
                        most,
                        least,
                    );

                    view.on_screen(at.as_dvec3(), SQUARE)
                        .unwrap_or_else(|| panic!("{at} is behind the eye"))
                        .at
                })
                .collect();

            let side = PIXELS_ACROSS_A_PORTRAIT as f32;
            let [left, right, top, bottom] = [
                corners.iter().map(|at| at[0]).fold(f32::MAX, f32::min),
                corners.iter().map(|at| at[0]).fold(f32::MIN, f32::max),
                corners.iter().map(|at| at[1]).fold(f32::MAX, f32::min),
                corners.iter().map(|at| at[1]).fold(f32::MIN, f32::max),
            ];

            assert!(
                left >= 0.0 && top >= 0.0 && right <= side && bottom <= side,
                "{least} to {most} is cut by the edges: {corners:?}"
            );
            assert!(
                !fills || (right - left).max(bottom - top) >= side * 0.6,
                "{least} to {most} is lost in its portrait: {corners:?}"
            );
        }
    }

    #[test]
    fn a_pixel_is_as_opaque_as_its_samples_are_seen_and_coloured_by_those_alone() {
        let across = (PIXELS_ACROSS_A_PORTRAIT * SAMPLES_ACROSS_A_PIXEL) as usize;
        let mut developed = vec![[0.0, 0.0, 1.0, 1.0]; across * across];
        let mut seen = vec![[0, 0]; across * across];

        for sample in [0, 1, across] {
            developed[sample] = [0.5, 0.5, 0.5, 1.0];
            seen[sample] = [7, 0];
        }

        let picture = gathered(&developed, &seen);

        assert_eq!(picture.pixels[0], [128, 128, 128, 191]);
        assert_eq!(picture.pixels[1][3], 0);
        assert_eq!(
            picture.pixels.len(),
            (PIXELS_ACROSS_A_PORTRAIT * PIXELS_ACROSS_A_PORTRAIT) as usize
        );
    }
}
