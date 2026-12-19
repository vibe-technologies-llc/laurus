use std::collections::BTreeMap;

use laurus_color::{ImageDescription, Primaries, Transfer};
use laurus_platform::Size;
use laurus_vk::{
    Canvas, Clip, Device, Flat, Format, Graph, Load, Over, Picture, Pipeline, Pixels, Raster,
    Sampler, Texture,
};

use crate::{
    error::{Error, Result},
    gpu::Gpu,
    shaders::{Display, LaidOver, Overlaid, OverlaidCorner, OverlaidPiece, laid, overlaid},
};

pub(crate) const LIGHT: Format = Format::FourHalves;

const INK: Format = Format::FourHalves;
const BYTES_OF_A_PIXEL: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corner {
    pub at: [f32; 2],
    pub within: [f32; 2],
    pub colour: [u8; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub at: [u32; 2],
    pub size: Size,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SheetId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub first_index: u32,
    pub indices: u32,
    pub sheet: SheetId,
    pub within: Area,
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
    pub world_in: Area,
}

pub(crate) struct Layer {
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
        let mut load = Load::new(&self.device);

        let texture = load.texture(&Pixels {
            format: Format::FourBytes,
            size,
            levels: &[pixels.as_flattened()],
        })?;

        load.finish()?;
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

impl Overlay<'_> {
    fn is_drawn(&self) -> Result<(Vec<OverlaidPiece>, Vec<Flat>)> {
        let mut pieces = Vec::with_capacity(self.pieces.len());
        let mut draws = Vec::with_capacity(self.pieces.len());

        for piece in self.pieces {
            let end = piece.first_index as usize + piece.indices as usize;
            let indices = self.indices.get(piece.first_index as usize..end).ok_or(
                Error::PieceOutOfItsIndices {
                    first_index: piece.first_index,
                    indices: piece.indices,
                    held: self.indices.len(),
                },
            )?;

            if let Some(corner) = indices
                .iter()
                .copied()
                .find(|index| *index as usize >= self.corners.len())
            {
                return Err(Error::NoSuchCorner {
                    corner,
                    corners: self.corners.len(),
                });
            }

            draws.push(Flat {
                corners: piece.indices,
                number: pieces.len() as u32,
                within: Clip {
                    at: piece.within.at,
                    size: piece.within.size,
                },
            });
            pieces.push(OverlaidPiece {
                first_index: piece.first_index,
                sheet: self.sheets.slot(piece.sheet)?,
            });
        }

        Ok((pieces, draws))
    }
}

pub(crate) fn unsignalled(display: &Display) -> Display {
    Display {
        signal_of_reference_white: 1.0,
        signal_of_peak: display.headroom,
        transfer: Transfer::Linear.in_a_shader(),
        ..*display
    }
}

fn across_matrix(from: Primaries, to: Primaries) -> Option<[[f32; 3]; 3]> {
    let rows = from.adapted_to(to)?.rows;

    Some([0, 1, 2].map(|column| rows.map(|row| row[column] as f32)))
}

impl Layer {
    pub fn new(gpu: &Gpu, canvas: &Canvas) -> Result<Self> {
        Ok(Self {
            inked: Raster::laying_over(
                gpu.device(),
                &overlaid::PROGRAM,
                [&overlaid::VERTEX_MAIN, &overlaid::FRAGMENT_MAIN],
                INK,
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

    pub fn lay<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        overlay: &Overlay<'_>,
        under: Picture,
        (screen, size): (Picture, Size),
        (pixels, display): (&ImageDescription, Display),
    ) -> Result<Picture> {
        let (pieces, draws) = overlay.is_drawn()?;
        let ink = graph.picture(size, INK);

        let inked = if draws.is_empty() {
            graph
                .raster_flat(&self.inked, draws, &Overlaid { size: [1.0, 1.0] }.bytes())
                .is_given(overlaid::bound::CORNERS, &OverlaidCorner::ZEROED.bytes())
                .is_given(overlaid::bound::INDICES, &[0; BYTES_OF_A_PIXEL])
                .is_given(overlaid::bound::PIECES, &OverlaidPiece::ZEROED.bytes())
                .samples_with(overlaid::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge)
                .draws_onto(ink, Over::Nothing)
        } else {
            let corners: Vec<u8> = overlay
                .corners
                .iter()
                .flat_map(|corner| {
                    OverlaidCorner {
                        at: corner.at,
                        within: corner.within,
                        colour: u32::from_le_bytes(corner.colour),
                    }
                    .bytes()
                })
                .collect();
            let indices: Vec<u8> = overlay
                .indices
                .iter()
                .flat_map(|index| index.to_ne_bytes())
                .collect();
            let pieces: Vec<u8> = pieces.iter().flat_map(OverlaidPiece::bytes).collect();
            let pushed = Overlaid {
                size: [size.width as f32, size.height as f32],
            };

            graph
                .raster_flat(&self.inked, draws, &pushed.bytes())
                .is_given(overlaid::bound::CORNERS, &corners)
                .is_given(overlaid::bound::INDICES, &indices)
                .is_given(overlaid::bound::PIECES, &pieces)
                .samples_with(overlaid::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge)
                .draws_onto(ink, Over::Nothing)
        };

        let pushed = LaidOver {
            display,
            shown_from_bt709: across_matrix(Primaries::BT709, pixels.primaries)
                .ok_or(Error::NoDisplay)?,
            at: overlay.world_in.at,
            size: [overlay.world_in.size.width, overlay.world_in.size.height],
        };

        Ok(graph
            .fill(screen, &self.laid, &pushed.bytes())
            .reads(laid::bound::UNDER, under)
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
