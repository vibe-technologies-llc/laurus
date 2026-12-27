use std::{cell::RefCell, ffi::CStr, iter::repeat_n, path::Path, rc::Rc, time::Duration};

use glam::DVec3;
use laurus_asset::write_whole;
use laurus_color::{ImageDescription, Luminances, Primaries, Transfer};
use laurus_platform::Size;
use laurus_render::{
    Account, Area, Cover, Effort, Eye, Glance, Gpu, Outlines, Overlay, Plumbs, Shot, Shutter,
    Sounded, Spent, Spot, Studio, Until, Validation, View, World,
};
use png::{BitDepth, ColorType, EncodingError, chunk::ChunkType};

use crate::{
    costs::Metering,
    error::{Error, Result},
    scoring::{
        FRAMES_THE_TRUTH_SETTLES_OVER, Score, Scored, bias_against, error_against, flicker_against,
        frames_scored, is_kept, truth_of,
    },
    stage::{Folders, Stage},
    telling::{Drew, FrameTold, Teller},
    upscaling::Upscalers,
};

const APPLICATION: &CStr = c"laurus";
const FRAME: Duration = Duration::from_nanos(16_666_667);
pub const HDR: ImageDescription = ImageDescription {
    primaries: Primaries::BT2020,
    transfer: Transfer::Pq,
    luminances: Luminances {
        minimum: 0.005,
        maximum: 1000.0,
        reference: 203.0,
    },
    target: None,
};
pub const GRAIN_TOO_FINE_TO_SEE: f32 = 1.25;
pub const MOST_FRAMES_UNTIL_CLEAN: u32 = 2048;
pub const SDR: ImageDescription = ImageDescription {
    transfer: Transfer::Srgb,
    ..ImageDescription::UNDESCRIBED
};

const VIEWS_ASKED_ALONG_A_WALK: u32 = 6;
const BT709_IN_H273: u8 = 1;
const BT2020_IN_H273: u8 = 9;
const SRGB_IN_H273: u8 = 13;
const PQ_IN_H273: u8 = 16;
const RGB_IN_H273: u8 = 0;
const FULL_RANGE: u8 = 1;
const DESCRIBED_AS_SDR: [u8; 4] = [BT709_IN_H273, SRGB_IN_H273, RGB_IN_H273, FULL_RANGE];
const DESCRIBED_AS_HDR: [u8; 4] = [BT2020_IN_H273, PQ_IN_H273, RGB_IN_H273, FULL_RANGE];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filming {
    Settled,

    UntilClean {
        grain: f32,
    },

    Walking {
        metres_a_second: f32,
        effort: Effort,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Capture<'a> {
    pub view: Option<&'a str>,
    pub size: Size,
    pub frames: u32,
    pub filming: Filming,
    pub hdr: bool,
    pub upscalers: Option<&'a Upscalers>,
    pub accounts: bool,
    pub counts_rays: bool,
    pub peeks_at: Option<Spot>,
    pub into: &'a Path,
}

fn scattered(column: usize, row: usize) -> f32 {
    let mixed = (0.067_110_56 * column as f32 + 0.005_837_15 * row as f32).fract();

    (52.982_918 * mixed).fract() - 0.5
}

fn samples(pixels: &[[f32; 4]], width: u32, hdr: bool) -> Vec<u8> {
    let most = f32::from(if hdr { u16::MAX } else { u8::MAX.into() });
    let steps = pixels
        .chunks(width as usize)
        .enumerate()
        .flat_map(|(row, line)| {
            line.iter().enumerate().flat_map(move |(column, pixel)| {
                let aside = scattered(column, row);

                [0, 1, 2].map(|part| (pixel[part] * most + aside).round().clamp(0.0, most))
            })
        });

    if hdr {
        steps.flat_map(|step| (step as u16).to_be_bytes()).collect()
    } else {
        steps.map(|step| step as u8).collect()
    }
}

pub fn as_png(pixels: &[[f32; 4]], size: Size, hdr: bool) -> Result<Vec<u8>> {
    encoded(&samples(pixels, size.width, hdr), size, hdr).map_err(|source| {
        Error::EncodingACapture {
            source: Box::new(source),
        }
    })
}

fn encoded(samples: &[u8], size: Size, hdr: bool) -> std::result::Result<Vec<u8>, EncodingError> {
    let (depth, described) = if hdr {
        (BitDepth::Sixteen, DESCRIBED_AS_HDR)
    } else {
        (BitDepth::Eight, DESCRIBED_AS_SDR)
    };
    let mut bytes = Vec::new();

    let mut encoder = png::Encoder::new(&mut bytes, size.width, size.height);

    encoder.set_color(ColorType::Rgb);
    encoder.set_depth(depth);

    let mut writer = encoder.write_header()?;

    writer.write_chunk(ChunkType(*b"cICP"), &described)?;
    writer.write_image_data(samples)?;
    writer.finish()?;

    Ok(bytes)
}

fn before_it_walked(view: View, frames_left: u32, metres_a_second: f32) -> View {
    let metres_left = metres_a_second * (FRAME * frames_left).as_secs_f32();
    let right = view.toward.cross(view.up).normalize();

    View {
        position: view.position - DVec3::from(right * metres_left),
        ..view
    }
}

fn seen_along(filming: Filming, view: View, frames: u32) -> Vec<View> {
    match filming {
        Filming::Settled | Filming::UntilClean { .. } => vec![view],

        Filming::Walking {
            metres_a_second, ..
        } => (0..=frames)
            .rev()
            .step_by(frames.div_ceil(VIEWS_ASKED_ALONG_A_WALK).max(1) as usize)
            .chain([0])
            .map(|frames_left| before_it_walked(view, frames_left, metres_a_second))
            .collect(),
    }
}

fn walked(settled: Shot<'_>, frames_left: u32, metres_a_second: f32) -> Shot<'_> {
    Shot {
        view: before_it_walked(settled.view, frames_left, metres_a_second),
        since_the_last: FRAME,
        ..settled
    }
}

pub fn without_a_window(validation: Validation) -> Result<Gpu> {
    Gpu::without_a_window(APPLICATION, validation).map_err(|source| Error::Render { source })
}

pub fn without_a_window_beside(folders: &Folders, validation: Validation) -> Result<Gpu> {
    without_a_window(validation)?
        .compiling_beside(&folders.library)
        .map_err(|source| Error::Render { source })
}

pub fn account_into(into: &Path, account: &Account) -> Result<()> {
    let text = account.to_string();

    write_whole(into, &[text.as_bytes()]).map_err(|source| Error::Asset { source })
}

pub fn captured(gpu: &Gpu, stage: &mut Stage, capture: &Capture<'_>) -> Result<Spent> {
    let view = stage.waits_for_all_seen_from(capture.view, capture.size)?;

    captured_under(
        gpu,
        stage,
        view,
        capture,
        Covered::by_nothing(Area::whole(capture.size)),
    )
}

pub fn captured_as_png(gpu: &Gpu, stage: &mut Stage, capture: &Capture<'_>) -> Result<Vec<u8>> {
    let view = stage.waits_for_all_seen_from(capture.view, capture.size)?;

    encoded_under(
        gpu,
        stage,
        view,
        capture,
        (Covered::by_nothing(Area::whole(capture.size)), None),
    )
    .map(|(png, _)| png)
}

pub struct Covered<'a> {
    pub world_in: Area,
    pub overlays: Vec<Overlay<'a>>,
    pub glances: Vec<Glance<'a>>,
}

impl Covered<'_> {
    pub const fn by_nothing(world_in: Area) -> Self {
        Self {
            world_in,
            overlays: Vec::new(),
            glances: Vec::new(),
        }
    }
}

pub fn captured_metered(
    gpu: &Gpu,
    stage: &mut Stage,
    capture: &Capture<'_>,
    metering: Rc<RefCell<Metering>>,
) -> Result<Spent> {
    let view = stage.waits_for_all_seen_from(capture.view, capture.size)?;
    let covered = Covered::by_nothing(Area::whole(capture.size));

    let (png, spent) = encoded_under(gpu, stage, view, capture, (covered, Some(metering)))?;

    write_whole(capture.into, &[&png]).map_err(|source| Error::Asset { source })?;

    Ok(spent)
}

pub fn captured_under(
    gpu: &Gpu,
    stage: &mut Stage,
    view: View,
    capture: &Capture<'_>,
    covered: Covered<'_>,
) -> Result<Spent> {
    let (png, spent) = encoded_under(gpu, stage, view, capture, (covered, None))?;

    write_whole(capture.into, &[&png]).map_err(|source| Error::Asset { source })?;

    Ok(spent)
}

pub fn frames_told(
    gpu: &Gpu,
    stage: &mut Stage,
    view: View,
    size: Size,
    frames: u32,
) -> Result<Vec<FrameTold>> {
    let render = |source| Error::Render { source };
    let mut studio = Studio::new(gpu).map_err(render)?;
    let mut eye = Eye::new();
    let mut teller = Teller::default();
    let mut told = Vec::new();

    teller.is_asked(true);

    for _ in 0..frames {
        stage.advance(FRAME);
        stage.lays_its_interface(Area::whole(size), &view)?;

        let shot = Shot {
            scene: stage.scene_seen_from(view.position),
            view,
            effort: Effort {
                lit: stage.lit(),
                ..Effort::LIVE
            },
            size,
            since_the_last: FRAME,
            reveals: None,
        };
        let run = studio
            .plays_one(&stage.world, &mut eye, &shot)
            .map_err(render)?;

        teller.ends_a_frame(Drew {
            meant_to_take: FRAME,
            sound: None,
            run: Some(run),
            measured: studio.measured(),
        });
        told.extend(teller.take());
    }

    Ok(told)
}

pub struct Leadsman {
    studio: Studio,
}

impl Leadsman {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        Studio::new(gpu)
            .map(|studio| Self { studio })
            .map_err(|source| Error::Render { source })
    }

    pub fn sounds_once_all_is_here(
        &mut self,
        stage: &mut Stage,
        (view, looks): (View, &[View]),
        size: Size,
        plumbs: &Plumbs,
    ) -> Result<Sounded> {
        stage.brings_every_shape_wanted(looks, size)?;

        sounded_by(&mut self.studio, stage, view, size, plumbs)
    }
}

pub fn sounded_under(
    gpu: &Gpu,
    stage: &mut Stage,
    view: View,
    size: Size,
    plumbs: &Plumbs,
) -> Result<Sounded> {
    let mut studio = Studio::new(gpu).map_err(|source| Error::Render { source })?;

    sounded_by(&mut studio, stage, view, size, plumbs)
}

fn sounded_by(
    studio: &mut Studio,
    stage: &Stage,
    view: View,
    size: Size,
    plumbs: &Plumbs,
) -> Result<Sounded> {
    let shot = Shot {
        scene: stage.scene_seen_from(view.position),
        view,
        effort: Effort {
            lit: stage.lit(),
            ..Effort::LIVE
        },
        size,
        since_the_last: FRAME,
        reveals: None,
    };

    studio
        .sounds(&stage.world, &mut Eye::new(), &shot, plumbs)
        .map_err(|source| Error::Render { source })
}

pub fn settled_picture(
    gpu: &Gpu,
    stage: &mut Stage,
    view: View,
    size: Size,
    frames: u32,
) -> Result<(Vec<u8>, Spent)> {
    let capture = Capture {
        view: None,
        size,
        frames,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into: Path::new(""),
    };

    encoded_under(
        gpu,
        stage,
        view,
        &capture,
        (Covered::by_nothing(Area::whole(size)), None),
    )
}

fn encoded_under(
    gpu: &Gpu,
    stage: &mut Stage,
    view: View,
    capture: &Capture<'_>,
    (
        Covered {
            world_in,
            overlays: over,
            glances: also_seen,
        },
        metering,
    ): (Covered<'_>, Option<Rc<RefCell<Metering>>>),
) -> Result<(Vec<u8>, Spent)> {
    let render = |source| Error::Render { source };
    let mut studio = Studio::new(gpu).map_err(render)?;

    if let Some(metering) = metering {
        studio.hears_each_frame(move |measured| {
            metering.borrow_mut().hears_a_drawn_frame(measured);
        });
    }

    if stage.footage_on_screen().is_some() {
        stage.lays_its_whole_interface(world_in, &view)?;
    }

    if let Some(footage) = stage.footage_on_screen() {
        let overlays: Vec<Overlay<'_>> = stage.overlays().chain(over).collect();
        let cover = Cover {
            world_in,
            overlays: &overlays,
            outlines: Outlines::default(),
            helped: None,
            glances: &[],
        };
        let pixels = if capture.hdr { &HDR } else { &SDR };

        let developed = studio
            .screens_under(footage, capture.size, pixels, Some(&cover))
            .map_err(render)?;
        let png = as_png(&developed, capture.size, capture.hdr)?;

        let spent = Spent {
            frames: 1,
            ..Spent::default()
        };

        return Ok((png, spent));
    }

    if let Some(upscalers) = capture.upscalers {
        studio.ask_for_the_model(upscalers.model);

        upscalers
            .started(|brand, folder| studio.upscale_with(brand, folder))
            .map_err(render)?;
    }

    studio.accounts(capture.accounts);
    studio.counts_rays(capture.counts_rays);
    studio.peeks_at(capture.peeks_at);
    stage.lays_its_whole_interface(world_in, &view)?;
    stage.brings_what_is_wanted(
        &mut studio,
        (
            &seen_along(capture.filming, view, capture.frames),
            world_in.size,
        ),
    )?;

    let overlays: Vec<Overlay<'_>> = stage.overlays().chain(over).collect();
    let glances: Vec<Glance<'_>> = stage
        .glances(Duration::MAX)
        .into_iter()
        .chain(also_seen)
        .collect();

    let cover = Cover {
        world_in,
        overlays: &overlays,
        outlines: stage.outlines(world_in.size.height),
        helped: None,
        glances: &glances,
    };
    let reveals = stage.revealed();
    let lit = stage.lit();

    let settled = Shot {
        scene: stage.scene_seen_from(view.position),
        view,
        effort: Effort {
            lit,
            ..match reveals {
                Some(reveal) if reveal.aspect.is_of_what_is_played() => Effort::LIVE,
                _ => Effort::REFERENCE,
            }
        },
        size: world_in.size,
        since_the_last: Duration::MAX,
        reveals,
    };
    let pixels = if capture.hdr { &HDR } else { &SDR };
    let over = Some((&cover, capture.size));

    let filmed = match capture.filming {
        Filming::Settled => studio.settled_under(
            &stage.world,
            &settled,
            Until::after(capture.frames),
            pixels,
            over,
        ),

        Filming::UntilClean { grain } => studio.settled_under(
            &stage.world,
            &settled,
            Until {
                frames: capture.frames,
                grain: Some(grain),
            },
            pixels,
            over,
        ),

        Filming::Walking {
            metres_a_second,
            effort,
        } => studio.filmed_under(
            &stage.world,
            (0..capture.frames).rev().map(|frames_left| {
                walked(
                    Shot {
                        effort: Effort { lit, ..effort },
                        ..settled
                    },
                    frames_left,
                    metres_a_second,
                )
            }),
            pixels,
            over,
        ),
    };
    let filmed = filmed.map_err(render)?;

    let png = as_png(&filmed.developed, capture.size, capture.hdr)?;

    Ok((png, filmed.spent))
}

#[derive(Default)]
struct Truths {
    settled: Vec<(View, Vec<[f32; 4]>)>,
}

impl Truths {
    fn of(&mut self, studio: &mut Studio, world: &World, shot: Shot<'_>) -> Result<usize> {
        if let Some(found) = self.settled.iter().position(|(seen, _)| *seen == shot.view) {
            return Ok(found);
        }

        let settled = Shot {
            effort: truth_of(shot.effort),
            since_the_last: Duration::MAX,
            ..shot
        };
        let filmed = studio
            .filmed(
                world,
                repeat_n(settled, FRAMES_THE_TRUTH_SETTLES_OVER as usize),
                &SDR,
            )
            .map_err(|source| Error::Render { source })?;

        self.settled.push((shot.view, filmed.light));

        Ok(self.settled.len() - 1)
    }
}

pub fn scored(gpu: &Gpu, stage: &mut Stage, capture: &Capture<'_>) -> Result<Scored> {
    let render = |source| Error::Render { source };
    let view = View {
        shutter: Shutter::NONE,
        ..stage.waits_for_all_seen_from(capture.view, capture.size)?
    };
    let mut studio = Studio::new(gpu).map_err(render)?;

    if let Some(upscalers) = capture.upscalers {
        studio.ask_for_the_model(upscalers.model);

        upscalers
            .started(|brand, folder| studio.upscale_with(brand, folder))
            .map_err(render)?;
    }

    let (metres_a_second, effort) = match capture.filming {
        Filming::Settled | Filming::UntilClean { .. } => (0.0, Effort::LIVE),

        Filming::Walking {
            metres_a_second,
            effort,
        } => (metres_a_second, effort),
    };
    let effort = Effort {
        lit: stage.lit(),
        ..effort
    };

    stage.brings_what_is_wanted(
        &mut studio,
        (
            &seen_along(capture.filming, view, capture.frames),
            capture.size,
        ),
    )?;

    let first = Shot {
        scene: stage.scene_seen_from(view.position),
        view,
        effort,
        size: capture.size,
        since_the_last: FRAME,
        reveals: None,
    };

    let shots: Vec<Shot<'_>> = (0..capture.frames)
        .rev()
        .map(|frames_left| walked(first, frames_left, metres_a_second))
        .collect();
    let scored = frames_scored(capture.frames);

    let played = studio
        .played(&stage.world, shots.iter().copied(), |frame| {
            u32::try_from(frame).is_ok_and(|frame| is_kept(frame, &scored))
        })
        .map_err(render)?;

    let mut truths = Truths::default();

    let mut scores = Vec::new();
    let mut lights = played.light.iter();

    for frame in scored {
        let (Some(found_before), Some(found)) = (lights.next(), lights.next()) else {
            break;
        };

        let before = truths.of(&mut studio, &stage.world, shots[frame as usize - 1])?;
        let now = truths.of(&mut studio, &stage.world, shots[frame as usize])?;

        let (truth_before, truth) = (&truths.settled[before].1, &truths.settled[now].1);

        scores.push(Score {
            frame,
            error: error_against(found, truth),
            bias: bias_against(found, truth),
            flicker: flicker_against((found_before, found), (truth_before, truth)),
        });
    }

    Ok(Scored {
        scores,
        spent: played.spent,
    })
}
