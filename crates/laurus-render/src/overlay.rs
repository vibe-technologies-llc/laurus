use std::collections::BTreeMap;

use laurus_color::{Dichromacy, ImageDescription, Matrix, Primaries, Transfer};
use laurus_platform::Size;
use laurus_vk::{
    Canvas, Clip, Device, Flat, Format, Graph, Load, Over, Picture, Pipeline, Pixels, Raster,
    Sampler, Shared, Texture,
};

use crate::{
    error::{Error, Result},
    eyes::{EyeId, Eyes, Glance},
    gpu::Gpu,
    shaders::{
        Display, LaidOver, OutlineInk, Outlining, Overlaid, OverlaidCorner, OverlaidPiece, laid,
        outlined, overlaid,
    },
};

pub(crate) const LIGHT: Format = Format::FourHalves;

pub(crate) const INK: Format = Format::FourHalves;
const WIDEST_OUTLINE: f32 = 6.0;
const SHOWS_WHAT_AN_EYE_SEES: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corner {
    pub at: [f32; 2],
    pub within: [f32; 2],
    pub colour: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub at: [u32; 2],
    pub size: Size,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SheetId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    pub ahead: f32,
    pub left_behind: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    Sheet(SheetId),
    Eye(EyeId),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub first_index: u32,
    pub indices: u32,
    pub shows: Shows,
    pub within: Area,
    pub stands: Option<Standing>,
}

pub struct Sheets {
    device: Device,
    held: BTreeMap<SheetId, Texture>,
}

#[derive(Clone, Copy)]
pub struct Overlay<'a> {
    pub corners: &'a [Corner],
    pub indices: &'a [u32],
    pub pieces: &'a [Piece],
    pub sheets: &'a Sheets,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outlined {
    pub placing: u32,
    pub outline: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lined {
    pub colour: [u8; 4],
    pub behind: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Outlines<'a> {
    pub lines: &'a [Lined],
    pub of: &'a [Outlined],
    pub wide: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Helped {
    pub sees_as: Dichromacy,
    pub strength: f32,
}

#[derive(Clone, Copy)]
pub struct Cover<'a> {
    pub world_in: Area,
    pub overlays: &'a [Overlay<'a>],
    pub outlines: Outlines<'a>,
    pub helped: Option<Helped>,
    pub glances: &'a [Glance<'a>],
}

#[derive(Clone, Copy)]
pub(crate) struct Under {
    pub world: Picture,
    pub away: Option<Picture>,
    pub silhouettes: Option<Picture>,
}

pub(crate) struct Layer {
    outlined: Pipeline,
    inked: Raster,
    laid: Pipeline,
}

impl Area {
    pub const fn whole(size: Size) -> Self {
        Self { at: [0, 0], size }
    }

    pub const fn is_empty(&self) -> bool {
        self.size.width == 0 || self.size.height == 0
    }
}

impl Sheets {
    pub fn new(gpu: &Gpu) -> Self {
        Self {
            device: gpu.device().clone(),
            held: BTreeMap::new(),
        }
    }

    pub fn put(&mut self, sheet: SheetId, size: Size, pixels: &[[u8; 4]]) -> Result<()> {
        self.put_with_levels(sheet, size, &[pixels.as_flattened()])
    }

    pub fn put_with_levels(&mut self, sheet: SheetId, size: Size, levels: &[&[u8]]) -> Result<()> {
        self.holds(sheet, Format::FourBytes, size, levels)
    }

    pub fn put_past_bt709(&mut self, sheet: SheetId, size: Size, levels: &[&[u8]]) -> Result<()> {
        self.holds(sheet, INK, size, levels)
    }

    fn holds(
        &mut self,
        sheet: SheetId,
        format: Format,
        size: Size,
        levels: &[&[u8]],
    ) -> Result<()> {
        let mut load = Load::new(&self.device);

        let texture = load.texture(&Pixels {
            format,
            size,
            levels,
        })?;

        load.finish_among_the_frames()?;
        self.held.insert(sheet, texture);

        Ok(())
    }

    pub fn let_go(&mut self, sheet: SheetId) {
        self.held.remove(&sheet);
    }

    fn slot(&self, sheet: SheetId) -> Result<u32> {
        self.held
            .get(&sheet)
            .map(Texture::slot)
            .ok_or(Error::NoSuchSheet { sheet })
    }
}

impl Helped {
    fn corrects(self, primaries: Primaries) -> Option<Matrix> {
        self.sees_as
            .is_helped_by(f64::from(self.strength), primaries)
    }
}

impl Cover<'_> {
    pub(crate) fn changes_what_is_seen(&self, whole: Size) -> bool {
        self.world_in != Area::whole(whole)
            || self.helped.is_some()
            || !self.outlines.of.is_empty()
            || self
                .overlays
                .iter()
                .any(|overlay| !overlay.pieces.is_empty())
    }

    fn inked(&self) -> Result<Inked> {
        let mut inked = Inked::default();

        for overlay in self.overlays {
            inked.adds(overlay)?;
        }

        Ok(inked)
    }
}

#[derive(Default)]
struct Inked {
    corners: Vec<u8>,
    indices: Vec<u8>,
    pieces: Vec<u8>,
    draws: Vec<(Flat, Shows)>,
}

struct Run {
    draws: Vec<Flat>,
    sees: Option<EyeId>,
}

impl Shows {
    const fn eye(self) -> Option<EyeId> {
        match self {
            Self::Sheet(_) => None,
            Self::Eye(eye) => Some(eye),
        }
    }
}

fn in_runs(draws: impl IntoIterator<Item = (Flat, Shows)>) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();

    for (draw, shows) in draws {
        let sees = shows.eye();

        match runs.last_mut() {
            Some(run) if sees.is_none() || run.sees.is_none() || run.sees == sees => {
                run.draws.push(draw);
                run.sees = run.sees.or(sees);
            }

            _ => runs.push(Run {
                draws: vec![draw],
                sees,
            }),
        }
    }

    runs
}

impl Inked {
    fn adds(&mut self, overlay: &Overlay<'_>) -> Result<()> {
        let first_corner = (self.corners.len() / size_of::<OverlaidCorner>()) as u32;
        let first_index = (self.indices.len() / size_of::<u32>()) as u32;

        for piece in overlay.pieces {
            overlay.has_all_of(piece)?;

            let draw = Flat {
                corners: piece.indices,
                number: self.draws.len() as u32,
                within: Clip {
                    at: piece.within.at,
                    size: piece.within.size,
                },
            };

            self.draws.push((draw, piece.shows));
            self.pieces.extend(
                OverlaidPiece {
                    first_index: first_index + piece.first_index,
                    sheet: match piece.shows {
                        Shows::Sheet(sheet) => overlay.sheets.slot(sheet)?,
                        Shows::Eye(_) => SHOWS_WHAT_AN_EYE_SEES,
                    },
                    ahead: piece.stands.map_or(0.0, |stands| stands.ahead),
                    left_behind: piece.stands.map_or(0.0, |stands| stands.left_behind),
                }
                .bytes(),
            );
        }

        self.corners
            .extend(overlay.corners.iter().flat_map(|corner| {
                OverlaidCorner {
                    at: corner.at,
                    within: corner.within,
                    colour: corner.colour,
                }
                .bytes()
            }));
        self.indices.extend(
            overlay
                .indices
                .iter()
                .flat_map(|index| index.wrapping_add(first_corner).to_ne_bytes()),
        );

        Ok(())
    }
}

impl Overlay<'_> {
    fn has_all_of(&self, piece: &Piece) -> Result<()> {
        let end = piece.first_index as usize + piece.indices as usize;
        let indices = self.indices.get(piece.first_index as usize..end).ok_or(
            Error::PieceOutOfItsIndices {
                first_index: piece.first_index,
                indices: piece.indices,
                held: self.indices.len(),
            },
        )?;

        match indices
            .iter()
            .find(|index| **index as usize >= self.corners.len())
        {
            None => Ok(()),

            Some(corner) => Err(Error::NoSuchCorner {
                corner: *corner,
                corners: self.corners.len(),
            }),
        }
    }
}

pub(crate) fn unsignalled(display: &Display) -> Display {
    Display {
        signal_of_reference_white: 1.0,
        signal_of_peak: display.headroom,
        transfer: Transfer::Linear.in_a_shader(),
        step_of_the_code: 0.0,
        ..*display
    }
}

fn in_columns(matrix: Matrix) -> [[f32; 3]; 3] {
    [0, 1, 2].map(|column| matrix.rows.map(|row| row[column] as f32))
}

impl Layer {
    pub fn new(gpu: &Gpu, canvas: &Canvas) -> Result<Self> {
        Ok(Self {
            outlined: Pipeline::filling(
                &Canvas::of_pictures(gpu.device(), INK),
                &outlined::PROGRAM,
                &outlined::VERTEX_MAIN,
                &outlined::FRAGMENT_MAIN,
            )?,
            inked: Raster::laying_over(
                gpu.device(),
                &overlaid::PROGRAM,
                [&overlaid::VERTEX_MAIN, &overlaid::FRAGMENT_MAIN],
                &[INK],
            )?,
            laid: laid_into(canvas)?,
        })
    }

    pub fn fits(&mut self, canvas: &Canvas) -> Result<()> {
        if !self.laid.fits(canvas) {
            self.laid = laid_into(canvas)?;
        }

        Ok(())
    }

    fn outlined<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        cover: &Cover<'_>,
        under: &Under,
        ink: Picture,
    ) -> Option<Picture> {
        let (silhouettes, away) = under.silhouettes.zip(under.away)?;
        let lines: Vec<u8> = cover
            .outlines
            .lines
            .iter()
            .flat_map(|line| {
                OutlineInk {
                    colour: line
                        .colour
                        .iter()
                        .rev()
                        .fold(0, |packed, part| packed << u8::BITS | u32::from(*part)),
                    behind: line.behind,
                }
                .bytes()
            })
            .collect();

        let pushed = Outlining {
            world_at: cover.world_in.at,
            world_size: [cover.world_in.size.width, cover.world_in.size.height],
            wide: cover.outlines.wide.clamp(1.0, WIDEST_OUTLINE),
        };

        Some(
            graph
                .fill(ink, &self.outlined, &pushed.bytes())
                .reads(outlined::bound::SILHOUETTES, silhouettes)
                .reads(outlined::bound::AWAY, away)
                .is_given(outlined::bound::LINES, &lines)
                .picture(),
        )
    }

    pub fn inks<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        cover: &Cover<'_>,
        under: &Under,
        (size, eyes, primaries): (Size, &'a Eyes, Primaries),
    ) -> Result<Picture> {
        let Inked {
            mut corners,
            mut indices,
            mut pieces,
            draws,
        } = cover.inked()?;
        let blank = graph.picture(size, INK);
        let (mut ink, mut over) = self
            .outlined(graph, cover, under, blank)
            .map_or((blank, Over::Nothing), |ink| (ink, Over::WhatIsThere));

        let mut seen: BTreeMap<EyeId, Picture> = BTreeMap::new();

        for eye in draws.iter().filter_map(|(_, shows)| shows.eye()) {
            if !seen.contains_key(&eye)
                && let Some(picture) = eyes.seen_by(graph, eye)
            {
                seen.insert(eye, picture);
            }
        }

        let mut runs = in_runs(
            draws
                .into_iter()
                .filter(|(_, shows)| shows.eye().is_none_or(|eye| seen.contains_key(&eye))),
        );

        if runs.is_empty() {
            corners = OverlaidCorner::ZEROED.bytes().to_vec();
            indices = vec![0; size_of::<u32>()];
            pieces = OverlaidPiece::ZEROED.bytes().to_vec();
            runs.push(Run {
                draws: Vec::new(),
                sees: None,
            });
        }

        let pushed = Overlaid {
            size: [size.width, size.height].map(|side| side.max(1) as f32),
            world_at: cover.world_in.at.map(|side| side as f32),
            world_size: [cover.world_in.size.width, cover.world_in.size.height]
                .map(|side| side.max(1) as f32),
            bt709_from_seen: primaries
                .adapted_to(Primaries::BT709)
                .map(in_columns)
                .ok_or(Error::NoDisplay)?,
            hides: under.away.is_some().into(),
        };
        let [corners, indices, pieces] = [corners, indices, pieces].map(|bytes| Shared::of(&bytes));

        for Run { draws, sees } in runs {
            let seen = sees
                .and_then(|eye| seen.get(&eye).copied())
                .unwrap_or(under.world);

            ink = graph
                .raster_flat(&self.inked, draws, &pushed.bytes())
                .shares(overlaid::bound::CORNERS, &corners)
                .shares(overlaid::bound::INDICES, &indices)
                .shares(overlaid::bound::PIECES, &pieces)
                .reads(overlaid::bound::AWAY, under.away.unwrap_or(under.world))
                .reads(overlaid::bound::SEEN, seen)
                .samples_with(overlaid::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge)
                .draws_onto(ink, over);
            over = Over::WhatIsThere;
        }

        Ok(ink)
    }

    pub fn lays<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        cover: &Cover<'_>,
        (world, inked): (Picture, Picture),
        screen: Picture,
        (pixels, display): (&ImageDescription, Display),
    ) -> Result<Picture> {
        let corrects = cover
            .helped
            .map(|helped| helped.corrects(pixels.primaries).ok_or(Error::NoDisplay))
            .transpose()?;
        let pushed = LaidOver {
            display,
            shown_from_bt709: Primaries::BT709
                .adapted_to(pixels.primaries)
                .map(in_columns)
                .ok_or(Error::NoDisplay)?,
            corrects: in_columns(corrects.unwrap_or(Matrix::IDENTITY)),
            is_corrected: corrects.is_some().into(),
            at: cover.world_in.at,
            size: [cover.world_in.size.width, cover.world_in.size.height],
        };

        Ok(graph
            .fill(screen, &self.laid, &pushed.bytes())
            .reads(laid::bound::UNDER, world)
            .reads(laid::bound::OVER, inked)
            .picture())
    }
}

fn laid_into(canvas: &Canvas) -> Result<Pipeline> {
    Ok(Pipeline::filling(
        canvas,
        &laid::PROGRAM,
        &laid::VERTEX_MAIN,
        &laid::FRAGMENT_MAIN,
    )?)
}
