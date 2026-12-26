use std::{
    cmp::Reverse,
    collections::{BTreeMap, btree_map::Entry},
    path::{Path, PathBuf},
    sync::Arc,
};

use glam::{Affine2, Mat4, Quat, Vec2};

use super::{
    Figure, Misdrawn, Sheet, Shown, Sound,
    atlas::{Atlas, Cutting, seen_in},
    bent::{bends_of, cells_of, shares_at},
};
use crate::{
    aseprite::{self, Film, Slices},
    brought::{
        Sourced,
        drawn::{Drawn, Source},
        stamp_of,
        told::{Laid, Told},
    },
    error::{Error, Result},
    folder::MOST_BYTES,
    gltf::document::{
        AlphaMode, EmissiveStrength, Material, MaterialExtensions, Mesh, MetallicRoughness, Node,
        Primitive, PrimitiveExtensions, Scene, Skin,
    },
    library::Library,
    model::Model,
    picture::{Picture, as_png, decoded, size_of_a_picture},
    rig::{PictureOfAPiece, Piece, from_the_back},
    stored::read_whole,
    tidied::Tidied,
};

const READ_AS: u32 = 1;
const TRIANGLES: u32 = 4;
const CUT_BELOW: f32 = 0.5;
const CLEAR: [u8; 4] = [0; 4];
const STRAIGHT_OUT: [u8; 4] = [128, 128, 255, 255];
const DARK: [u8; 4] = [0, 0, 0, 255];

pub struct FigureSourced {
    read_as: [u8; 4],
    text: Vec<u8>,
    figure: Figure,
    stamps: Vec<Vec<u8>>,
}

struct Opened {
    colour: Picture,
    normals: Option<Picture>,
    glow: Option<Picture>,
    slices: Slices,
}

type Frame<'a> = (&'a str, u32);
type CutOut = ([u32; 4], Option<[f32; 2]>);

#[derive(Default)]
struct Shape {
    places: Vec<[f32; 3]>,
    spots: Vec<[f32; 2]>,
    held_by: Vec<[f32; 4]>,
    shares: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

struct Quad {
    corner: Vec2,
    size: Vec2,
    frame: Affine2,
    first_row: u32,
    on_the_atlas: [f32; 4],
}

fn misdrawn(why: Misdrawn) -> Error {
    Error::Misdrawn { why }
}

fn two(numbers: [f64; 2]) -> Vec2 {
    Vec2::from(numbers.map(|number| number as f32))
}

fn hung(at: [f64; 2], turned: f64) -> Affine2 {
    Affine2::from_angle_translation(turned.to_radians() as f32, two(at))
}

fn columns_of(stands: Affine2) -> [f32; 16] {
    let turned = Quat::from_mat3(&glam::Mat3::from_cols(
        stands.matrix2.x_axis.extend(0.0),
        stands.matrix2.y_axis.extend(0.0),
        glam::Vec3::Z,
    ));

    Mat4::from_rotation_translation(turned, stands.translation.extend(0.0)).to_cols_array()
}

fn frame_out_of(sheet: &Picture, [wide, high]: [u32; 2], columns: u32, frame: u32) -> Picture {
    let [left, top] = [frame % columns * wide, frame / columns * high];

    Picture {
        width: wide,
        height: high,
        pixels: (top..top + high)
            .flat_map(|down| {
                let from = down as usize * sheet.width as usize + left as usize;

                sheet.pixels[from..from + wide as usize].iter().copied()
            })
            .collect(),
    }
}

fn read_frame(folder: &Path, name: &str, file: &str, frame: u32) -> Result<(Picture, Slices)> {
    let bytes = read_whole(&folder.join(file), MOST_BYTES)?;
    let no_such_frame = || {
        misdrawn(Misdrawn::NoSuchFrame {
            picture: name.to_owned(),
            frame,
        })
    };

    if !aseprite::is_aseprite(&bytes) {
        return if frame == 0 {
            Ok((decoded(&bytes)?, Slices::default()))
        } else {
            Err(no_such_frame())
        };
    }

    let film = Film::read(&bytes)?;

    if frame >= film.frames() {
        return Err(no_such_frame());
    }

    let sheet = aseprite::laid_in(&bytes, film.grid)?;

    Ok((
        frame_out_of(&sheet, film.size, film.grid[0], frame),
        film.slices,
    ))
}

pub struct PartFound {
    pub name: String,
    pub slice: Option<String>,
    pub within: [u32; 4],
}

pub fn slices_of(bytes: &[u8]) -> Result<Vec<PartFound>> {
    let film = Film::read(bytes)?;
    let mut cuts: BTreeMap<String, [u32; 4]> = BTreeMap::new();

    for slice in &film.slices.each {
        if let Some(area) = slice.key_at(0).and_then(|key| key.area_in(film.size))
            && super::may_name_a_part(&slice.name)
            && slice.name != super::ROOT
        {
            cuts.entry(slice.name.clone()).or_insert(area);
        }
    }

    if cuts.is_empty() {
        let [wide, high] = size_of_a_picture(bytes)?;

        return Ok(vec![PartFound {
            name: "piece 1".to_owned(),
            slice: None,
            within: [0, 0, wide, high],
        }]);
    }

    Ok(cuts
        .into_iter()
        .map(|(name, within)| PartFound {
            slice: Some(name.clone()),
            name,
            within,
        })
        .collect())
}

impl Opened {
    fn read(folder: &Path, name: &str, sheet: &Sheet, frame: u32) -> Result<Self> {
        let (colour, slices) = read_frame(folder, name, &sheet.file, frame)?;

        let beside = |file: &Option<String>| {
            let Some(file) = file else {
                return Ok(None);
            };
            let (picture, _) = read_frame(folder, name, file, frame)?;

            if [picture.width, picture.height] == [colour.width, colour.height] {
                Ok(Some(picture))
            } else {
                Err(misdrawn(Misdrawn::OfAnotherSize { file: file.clone() }))
            }
        };

        Ok(Self {
            normals: beside(&sheet.normals)?,
            glow: beside(&sheet.glow)?,
            colour,
            slices,
        })
    }

    fn cut(&self, shown: &Shown) -> Sound<CutOut> {
        let size = [self.colour.width, self.colour.height];
        let beyond = || Misdrawn::CutBeyond {
            picture: shown.picture.clone(),
        };

        if let Some(slice) = &shown.slice {
            let key = self
                .slices
                .named(slice)
                .and_then(|slice| slice.key_at(shown.frame.unwrap_or(0)))
                .ok_or_else(|| Misdrawn::NoSuchSlice {
                    picture: shown.picture.clone(),
                    slice: slice.clone(),
                })?;
            let area = key.area_in(size).ok_or_else(beyond)?;
            let [left, top, wide, high] = area;

            let pivot = key.pivot.map(|[across, down]| {
                [
                    (across - i64::from(left)) as f32 / wide as f32,
                    1.0 - (down - i64::from(top)) as f32 / high as f32,
                ]
            });

            return Ok((area, pivot));
        }

        let area = shown.within.unwrap_or([0, 0, size[0], size[1]]);
        let [left, top, wide, high] = area;

        let is_within = wide > 0
            && high > 0
            && left.checked_add(wide).is_some_and(|right| right <= size[0])
            && top
                .checked_add(high)
                .is_some_and(|bottom| bottom <= size[1]);

        if is_within {
            Ok((area, None))
        } else {
            Err(beyond())
        }
    }
}

impl Shape {
    fn takes(&mut self, quad: &Quad, joints: &[Vec2]) {
        let bends = bends_of(joints, quad.size.min_element());
        let [across, up] = cells_of(
            quad.size,
            [Vec2::X, Vec2::Y].map(|axis| quad.frame.transform_vector2(axis)),
            &bends,
        );
        let first = self.places.len() as u32;
        let [left, top, wide, high] = quad.on_the_atlas;

        for row in 0..=up {
            for column in 0..=across {
                let share = Vec2::new(column as f32 / across as f32, row as f32 / up as f32);
                let at = quad.frame.transform_point2(quad.corner + quad.size * share);
                let shares = shares_at(at, &bends);

                self.places.push(at.extend(0.0).to_array());
                self.spots
                    .push([left + wide * share.x, top + high * (1.0 - share.y)]);
                self.held_by.push([0, 1, 2, 3].map(|joint: usize| {
                    (quad.first_row + joint.min(joints.len() - 1) as u32) as f32
                }));
                self.shares.push(shares);
            }
        }

        for row in 0..up {
            for column in 0..across {
                let from = first + row * (across + 1) + column;
                let above = from + across + 1;

                self.indices
                    .extend([from, from + 1, above + 1, from, above + 1, above]);
            }
        }
    }
}

impl FigureSourced {
    pub fn read(path: &Path) -> Result<Self> {
        Self::of(path, read_whole(path, super::MOST_BYTES)?)
    }

    pub fn of(path: &Path, text: Vec<u8>) -> Result<Self> {
        let written = str::from_utf8(&text).map_err(|_| Error::NotNamedAsAFigure)?;

        let figure = Figure::read(written)?;
        let stamps = figure
            .files_beside(path)
            .iter()
            .map(|picture: &PathBuf| stamp_of(path, picture))
            .collect();

        Ok(Self {
            read_as: READ_AS.to_le_bytes(),
            text,
            figure,
            stamps,
        })
    }
}

impl Sourced for FigureSourced {
    fn parts(&self) -> Vec<&[u8]> {
        [&self.read_as[..], &self.text[..]]
            .into_iter()
            .chain(self.stamps.iter().map(|stamp| &stamp[..]))
            .collect()
    }

    fn made(
        self,
        path: &Path,
        _says: &crate::tailored::Tailored,
        library: &Library,
    ) -> Result<(Model, Tidied)> {
        self.figure
            .made(path.parent().unwrap_or(Path::new("")), path, library)
    }
}

impl Figure {
    fn opened(&self, folder: &Path) -> Result<BTreeMap<Frame<'_>, Opened>> {
        let mut opened = BTreeMap::new();

        for (_, shown) in self.pieces.values().flat_map(|piece| piece.each_shown()) {
            let frame = (shown.picture.as_str(), shown.frame.unwrap_or(0));

            if let Entry::Vacant(place) = opened.entry(frame) {
                let sheet = &self.pictures[&shown.picture];

                place.insert(Opened::read(folder, frame.0, sheet, frame.1)?);
            }
        }

        Ok(opened)
    }

    fn stands<'a>(&self, joints: &[&'a str]) -> BTreeMap<&'a str, Affine2> {
        let mut stands: BTreeMap<&str, Affine2> = BTreeMap::new();

        for name in joints {
            let joint = &self.joints[*name];
            let above = joint
                .under
                .as_deref()
                .and_then(|under| stands.get(under))
                .copied()
                .unwrap_or(Affine2::IDENTITY);

            stands.insert(name, above * hung(joint.at, joint.turned));
        }

        stands
    }

    fn made(&self, folder: &Path, path: &Path, library: &Library) -> Result<(Model, Tidied)> {
        let joints = self.joints_from_the_top().map_err(misdrawn)?;
        let stands = self.stands(&joints);
        let opened = self.opened(folder)?;

        let shown: Vec<(&Shown, &Opened)> = self
            .pieces
            .values()
            .flat_map(|piece| piece.each_shown())
            .map(|(_, shown)| {
                let frame = (shown.picture.as_str(), shown.frame.unwrap_or(0));

                (shown, &opened[&frame])
            })
            .collect();
        let cuts = shown
            .iter()
            .map(|(shown, opened)| {
                let (area, pivot) = opened.cut(shown)?;
                let seen = seen_in(&opened.colour, area).ok_or_else(|| Misdrawn::NothingSeen {
                    picture: shown.picture.clone(),
                })?;

                Ok((area, pivot, seen))
            })
            .collect::<Sound<Vec<_>>>()
            .map_err(misdrawn)?;
        let sizes: Vec<[u32; 2]> = cuts
            .iter()
            .map(|(_, _, [_, _, wide, high])| [*wide, *high])
            .collect();
        let atlas = Atlas::of(&sizes).map_err(misdrawn)?;

        let mut told = Told::default();
        let mut shape = Shape::default();
        let mut rows: Vec<&str> = Vec::new();
        let mut pieces = Vec::new();
        let mut number = 0;

        for (name, piece) in &self.pieces {
            let held_by: Vec<Vec2> = piece
                .joints
                .iter()
                .map(|joint| stands[joint.as_str()].translation)
                .collect();
            let frame = stands[piece.joints[0].as_str()] * hung(piece.at, piece.turned);
            let mut pictures = Vec::new();

            for (called, shown) in piece.each_shown() {
                let (area, pivot, seen) = cuts[number];
                let first_row = rows.len() as u32;

                rows.extend(piece.joints.iter().map(String::as_str));
                shape.takes(
                    &self.quad(
                        shown,
                        (area, pivot, seen),
                        (frame, first_row),
                        &atlas,
                        number,
                    ),
                    &held_by,
                );
                pictures.push(PictureOfAPiece {
                    name: called.to_owned(),
                    first: first_row,
                    rows: piece.joints.len() as u32,
                });
                number += 1;
            }

            pieces.push((name, piece, pictures));
        }

        let cuttings = |of: fn(&Opened) -> Option<&Picture>| {
            shown
                .iter()
                .zip(&cuts)
                .map(move |((_, opened), (_, _, seen))| {
                    of(opened).map(|picture| Cutting {
                        picture,
                        area: *seen,
                    })
                })
                .collect::<Vec<_>>()
        };
        let material = self.material(&mut told, &atlas, cuttings)?;

        self.tells(&mut told, shape, (&joints, &rows, &stands), material);

        let (mut model, tidied) =
            told.made(path, &crate::tailored::Tailored::default(), library)?;

        let pieces = pieces
            .into_iter()
            .map(|(name, piece, pictures)| Piece {
                name: name.clone(),
                joint: model.rig.joint_named(&piece.joints[0]).unwrap_or(0) as u32,
                order: piece.order,
                pictures,
            })
            .collect();

        Arc::make_mut(&mut model.rig).pieces = pieces;
        draws_the_nearest_first(&mut model);

        Ok((model, tidied))
    }

    fn quad(
        &self,
        shown: &Shown,
        (area, pivot, seen): ([u32; 4], Option<[f32; 2]>, [u32; 4]),
        (frame, first_row): (Affine2, u32),
        atlas: &Atlas,
        number: usize,
    ) -> Quad {
        let [left, top, wide, high] = area.map(|side| side as f32);
        let [seen_left, seen_top, seen_wide, seen_high] = seen.map(|side| side as f32);

        let whole = shown
            .size
            .map_or_else(|| Vec2::new(wide, high) / self.pixels_a_metre as f32, two);
        let pivot = shown
            .pivot
            .map(two)
            .or(pivot.map(Vec2::from))
            .unwrap_or(Vec2::splat(0.5));

        let texel = whole / Vec2::new(wide, high);
        let from_the_corner = Vec2::new(seen_left - left, (top + high) - (seen_top + seen_high));
        let [across, down] = atlas.places[number].map(|side| side as f32);
        let [atlas_wide, atlas_high] = atlas.size.map(|side| side as f32);

        Quad {
            corner: from_the_corner * texel - pivot * whole,
            size: Vec2::new(seen_wide, seen_high) * texel,
            frame,
            first_row,
            on_the_atlas: [
                across / atlas_wide,
                down / atlas_high,
                seen_wide / atlas_wide,
                seen_high / atlas_high,
            ],
        }
    }

    fn material<'a>(
        &self,
        told: &mut Told,
        atlas: &Atlas,
        cuttings: impl Fn(fn(&Opened) -> Option<&Picture>) -> Vec<Option<Cutting<'a>>>,
    ) -> Result<Material> {
        let laid = Laid {
            is_held: [true; 2],
            is_nearest: self.nearest,
            ..Laid::default()
        };
        let mut texture = |of: fn(&Opened) -> Option<&Picture>, blank| {
            let cuttings = cuttings(of);

            if cuttings.iter().all(Option::is_none) {
                return Ok(None);
            }

            let png = as_png(&atlas.drawn(cuttings, blank))?;
            let drawn = Drawn::AsItIs(Source::Within(Arc::from(png)));

            Ok::<_, Error>(Some(told.texture(drawn, &laid, 1.0)))
        };

        let base_color_texture = texture(|opened| Some(&opened.colour), CLEAR)?;
        let normal_texture = texture(|opened| opened.normals.as_ref(), STRAIGHT_OUT)?;
        let emissive_texture = texture(|opened| opened.glow.as_ref(), DARK)?;
        let glows = emissive_texture.is_some();

        Ok(Material {
            name: Some(super::FIGURE.to_owned()),
            pbr_metallic_roughness: MetallicRoughness {
                base_color_factor: [1.0; 4],
                base_color_texture,
                metallic_factor: 0.0,
                roughness_factor: 1.0,
                metallic_roughness_texture: None,
            },
            normal_texture,
            emissive_texture,
            emissive_factor: if glows { [1.0; 3] } else { [0.0; 3] },
            alpha_mode: AlphaMode::Mask,
            alpha_cutoff: CUT_BELOW,
            extensions: MaterialExtensions {
                emissive_strength: EmissiveStrength {
                    emissive_strength: if glows { self.nits as f32 } else { 1.0 },
                },
                ..MaterialExtensions::default()
            },
        })
    }

    fn tells(
        &self,
        told: &mut Told,
        shape: Shape,
        (joints, rows, stands): (&[&str], &[&str], &BTreeMap<&str, Affine2>),
        material: Material,
    ) {
        let number: BTreeMap<&str, usize> = joints
            .iter()
            .enumerate()
            .map(|(number, name)| (*name, number))
            .collect();
        let into_the_joints: Vec<[f32; 16]> = rows
            .iter()
            .map(|joint| columns_of(stands[joint].inverse()))
            .collect();
        let normals = vec![[0.0, 0.0, 1.0]; shape.places.len()];

        let primitive = Primitive {
            attributes: BTreeMap::from([
                ("POSITION".to_owned(), told.floats(&shape.places)),
                ("NORMAL".to_owned(), told.floats(&normals)),
                ("TEXCOORD_0".to_owned(), told.floats(&shape.spots)),
                ("JOINTS_0".to_owned(), told.floats(&shape.held_by)),
                ("WEIGHTS_0".to_owned(), told.floats(&shape.shares)),
            ]),
            indices: Some(told.indices(&shape.indices)),
            material: Some(0),
            mode: TRIANGLES,
            targets: Vec::new(),
            extensions: PrimitiveExtensions::default(),
        };
        let inverse_bind_matrices = Some(told.floats(&into_the_joints));
        let document = &mut told.document;

        document.nodes = joints
            .iter()
            .map(|name| {
                let joint = &self.joints[*name];
                let turned = Quat::from_rotation_z(joint.turned.to_radians() as f32);

                Node {
                    name: Some((*name).to_owned()),
                    children: joints
                        .iter()
                        .enumerate()
                        .filter(|(_, below)| self.joints[**below].under.as_deref() == Some(*name))
                        .map(|(below, _)| below)
                        .collect(),
                    translation: Some(two(joint.at).extend(0.0).to_array()),
                    rotation: Some(turned.to_array()),
                    ..Node::default()
                }
            })
            .collect();
        document.nodes.push(Node {
            mesh: Some(0),
            skin: Some(0),
            ..Node::default()
        });

        let of_the_top = (0..joints.len())
            .filter(|joint| self.joints[joints[*joint]].under.is_none())
            .chain([joints.len()])
            .collect();

        document.scenes = vec![Scene {
            nodes: of_the_top,
            ..Scene::default()
        }];
        document.skins = vec![Skin {
            inverse_bind_matrices,
            joints: rows.iter().map(|joint| number[joint]).collect(),
        }];
        document.materials = vec![material];
        document.meshes = vec![Mesh {
            primitives: vec![primitive],
            weights: Vec::new(),
            extras: serde_json::Value::Null,
        }];
    }
}

fn draws_the_nearest_first(model: &mut Model) {
    let worn = model.rig.worn_at_rest();
    let mut place_from_the_back = vec![0; worn.len()];

    for (place, piece) in from_the_back(&worn).into_iter().enumerate() {
        place_from_the_back[piece] = place;
    }

    let rows = model.rig.skins.first().map_or(0, |skin| skin.joints.len());
    let mut place_of_a_row = vec![0; rows];

    for (piece, place) in model.rig.pieces.iter().zip(&place_from_the_back) {
        for picture in &piece.pictures {
            place_of_a_row[picture.first as usize..][..picture.rows as usize].fill(*place);
        }
    }

    for mesh in &mut model.meshes {
        let holds = mesh.held_by();
        let place = |corner: u32| {
            let row = holds
                .get(corner as usize)
                .map_or(0, |hold| usize::from(hold.joints[0]));

            place_of_a_row.get(row).copied().unwrap_or(0)
        };

        mesh.indices
            .as_chunks_mut::<3>()
            .0
            .sort_by_key(|triangle| Reverse(place(triangle[0])));
    }
}
