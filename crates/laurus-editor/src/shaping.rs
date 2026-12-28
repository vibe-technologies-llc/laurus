use std::{
    collections::BTreeSet,
    fmt, fs,
    ops::RangeInclusive,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};

use egui::Key;
use glam::{DVec3, Vec2, Vec3};
use laurus_asset::{
    Brush, Does, Ground, Heights, Limit, MOST_LAID_OVER, Side, Sides, Stroke,
    files::{self, Lies},
};
use laurus_runtime::{Stage, TerrainSpread, covers_alike};
use laurus_scene::{
    Ground as Cover, Id, MOST_TILES, Part, Road, Standing, Strewn, Terrain, Written,
};

use crate::{
    aloud::Steps,
    bench::Bench,
    camera::{Camera, Ray},
    document::{Document, Hand, called_after},
    error::{Error, Result},
    glyph::Icon,
    panels::guided::Walked,
    tiling::Lay,
};

const PAINTED: &str = "painted";
const HOLES: &str = "holes";
const RADII_A_SECOND: f32 = 1.0;
const SHARES_A_SECOND: f32 = 10.0;
const NARROWEST: f32 = 0.5;
const WIDEST: f32 = 4000.0;
const WEAKEST: f32 = 0.01;
const WIDER_A_STEP: f32 = 1.2;
const STRONGER_A_STEP: f32 = 0.05;
const NARROWEST_SHARE_BY_PRESSING: f32 = 0.05;
const SHARE_OF_A_RADIUS_A_PRESS: f32 = 0.5;
const SHARES_OF_A_BREADTH_A_SECOND: f32 = 0.25;
const DROPS_A_SAMPLE_A_SECOND: f32 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sculpt {
    #[default]
    Raise,
    Lower,
    Smooth,
    Flatten,
    Set,
    Terrace,
    Roughen,
    Wear,
    Ramp,
    Stamp,
    Paint,
    Unpaint,
    Pierce,
    Mend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wielded {
    Ground(Sculpt),
    Tiles(Lay),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ByPressing {
    #[default]
    Stronger,
    Wider,
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shaping {
    pub does: Sculpt,
    pub across: f32,
    pub strength: f32,
    pub softness: f32,
    pub by_pressing: ByPressing,
    pub takes_away: bool,
    pub height: f32,
    pub step: f32,
    pub breadth: f32,
    pub tall: f32,
    pub turned: f32,
    pub is_limited: bool,
    pub lowest: f32,
    pub highest: f32,
    pub flattest: f32,
    pub steepest: f32,
}

#[derive(Default)]
pub struct Stamping {
    pub file: String,
    loaded: Option<Loaded>,
}

struct Loaded {
    file: String,
    changed: Option<SystemTime>,
    picture: std::result::Result<Arc<Heights>, Cannot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cannot {
    NothingIsChosen,
    IsNoTerrain,
    HasNoHeights,
    HasNoHoles,
    RisesByNothing,
    PaintsTheGroundItself,
    LiesUnderAll,
    LiesOverTooMany,
    IsNotThere {
        file: String,
    },
    IsInAPack {
        file: String,
    },
    IsNotHereYet,
    HoldsNoTile {
        row: usize,
        column: usize,
        word: String,
    },
    HoldsTooManyTiles,
    HoldsNoCorners,
    HasNoStamp,
    StampIsTooLarge {
        file: String,
    },
    StampIsDamaged {
        file: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Dressing {
    id: Id,
    part: &'static str,
    field: &'static str,
}

pub struct Land {
    pub ground: Arc<Ground>,
    pub standing: Standing,
    drawn: DrawnInto,
}

pub struct DrawnInto {
    of: Id,
    heights: String,
    path: PathBuf,
    drawn_in: String,
    begins: Option<Dressing>,
    cover: Option<Id>,
    pub of_the_game: Option<PathBuf>,
}

pub struct Trodden<'a> {
    pub land: &'a Land,
    pub radius: f32,
}

pub struct Stroking {
    strokes: Vec<StrokePart>,
    sculpt: Sculpt,
    brush: Brush,
    by_pressing: ByPressing,
    presses: Option<f32>,
    hand: Hand,
}

struct StrokePart {
    stroke: Stroke,
    file: String,
    begins: Option<Dressing>,
    standing: Standing,
    ground: Arc<Ground>,
    does: Does,
}

impl Sculpt {
    pub const ALL: [Self; 14] = [
        Self::Raise,
        Self::Lower,
        Self::Smooth,
        Self::Flatten,
        Self::Set,
        Self::Terrace,
        Self::Roughen,
        Self::Wear,
        Self::Ramp,
        Self::Stamp,
        Self::Paint,
        Self::Unpaint,
        Self::Pierce,
        Self::Mend,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Raise => "raise",
            Self::Lower => "lower",
            Self::Smooth => "smooth",
            Self::Flatten => "flatten",
            Self::Set => "set",
            Self::Terrace => "terrace",
            Self::Roughen => "roughen",
            Self::Wear => "wear",
            Self::Ramp => "ramp",
            Self::Stamp => "stamp",
            Self::Paint => "paint",
            Self::Unpaint => "unpaint",
            Self::Pierce => "pierce",
            Self::Mend => "mend",
        }
    }

    pub const fn said(self) -> &'static str {
        match self {
            Self::Raise => "Raise the ground",
            Self::Lower => "Lower the ground",
            Self::Smooth => "Smooth the ground",
            Self::Flatten => "Flatten the ground to the height where the stroke begins",
            Self::Set => "Level the ground to a height",
            Self::Terrace => "Step the ground into terraces",
            Self::Roughen => "Roughen the ground, and Ctrl takes the roughness away",
            Self::Wear => "Wear the slopes down as water does",
            Self::Ramp => "Lay a ramp from where it is pressed to where it is let go",
            Self::Stamp => "Lay a picture of heights into the ground, and Ctrl sinks it",
            Self::Paint => "Paint where the chosen cover lies or the chosen plants grow",
            Self::Unpaint => "Take away what is painted",
            Self::Pierce => "Open a hole in the ground",
            Self::Mend => "Close the holes in the ground",
        }
    }

    pub const fn icon(self) -> Icon {
        match self {
            Self::Raise => Icon::Raise,
            Self::Lower => Icon::Lower,
            Self::Smooth => Icon::Smooth,
            Self::Flatten => Icon::Flatten,
            Self::Set => Icon::Level,
            Self::Terrace => Icon::Terrace,
            Self::Roughen => Icon::Roughen,
            Self::Wear => Icon::Wear,
            Self::Ramp => Icon::Slope,
            Self::Stamp => Icon::Stamp,
            Self::Paint => Icon::Paint,
            Self::Unpaint => Icon::Unpaint,
            Self::Pierce => Icon::Pierce,
            Self::Mend => Icon::Mend,
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|sculpt| sculpt.name() == word)
    }

    pub const fn key(self) -> (Key, bool) {
        match self {
            Self::Raise => (Key::Num1, false),
            Self::Lower => (Key::Num2, false),
            Self::Smooth => (Key::Num3, false),
            Self::Flatten => (Key::Num4, false),
            Self::Paint => (Key::Num5, false),
            Self::Unpaint => (Key::Num6, false),
            Self::Pierce => (Key::Num7, false),
            Self::Mend => (Key::Num8, false),
            Self::Set => (Key::Num1, true),
            Self::Terrace => (Key::Num2, true),
            Self::Roughen => (Key::Num3, true),
            Self::Wear => (Key::Num4, true),
            Self::Ramp => (Key::Num5, true),
            Self::Stamp => (Key::Num6, true),
        }
    }

    pub const fn shapes_heights(self) -> bool {
        !self.paints() && !self.cuts()
    }

    pub const fn is_laid_once(self) -> bool {
        matches!(self, Self::Ramp | Self::Stamp)
    }

    pub const fn paints(self) -> bool {
        matches!(self, Self::Paint | Self::Unpaint)
    }

    pub const fn cuts(self) -> bool {
        matches!(self, Self::Pierce | Self::Mend)
    }

    const fn the_other_way(self) -> Self {
        match self {
            Self::Raise => Self::Lower,
            Self::Lower => Self::Raise,
            Self::Paint => Self::Unpaint,
            Self::Unpaint => Self::Paint,
            Self::Pierce => Self::Mend,
            Self::Mend => Self::Pierce,
            Self::Smooth
            | Self::Flatten
            | Self::Set
            | Self::Terrace
            | Self::Roughen
            | Self::Wear
            | Self::Ramp
            | Self::Stamp => self,
        }
    }
}

impl ByPressing {
    pub const ALL: [Self; 3] = [Self::Stronger, Self::Wider, Self::Nothing];

    pub const fn said(self) -> &'static str {
        match self {
            Self::Stronger => "Strength",
            Self::Wider => "Size",
            Self::Nothing => "Nothing",
        }
    }

    const fn strong(self, presses: Option<f32>) -> f32 {
        match (self, presses) {
            (Self::Stronger, Some(presses)) => presses,
            _ => 1.0,
        }
    }

    pub const fn wide(self, presses: Option<f32>) -> f32 {
        match (self, presses) {
            (Self::Wider, Some(presses)) => presses.max(NARROWEST_SHARE_BY_PRESSING),
            _ => 1.0,
        }
    }
}

const fn of_its_strength(does: Does, share: f32) -> Does {
    match does {
        Does::Adds { a_second } => Does::Adds {
            a_second: a_second * share,
        },
        Does::Evens { a_second } => Does::Evens {
            a_second: a_second * share,
        },
        Does::Levels { to, a_second } => Does::Levels {
            to,
            a_second: a_second * share,
        },
        Does::Terraces { step, a_second } => Does::Terraces {
            step,
            a_second: a_second * share,
        },
        Does::Roughens {
            breadth,
            from,
            a_second,
        } => Does::Roughens {
            breadth,
            from,
            a_second: a_second * share,
        },
        Does::Wears { tall, a_second } => Does::Wears {
            tall,
            a_second: a_second * share,
        },
        Does::Stamps { high, turned } => Does::Stamps {
            high: high * share,
            turned,
        },
        Does::Ramps { .. } | Does::Opens | Does::Closes => does,
    }
}

impl Wielded {
    pub fn named(word: &str) -> Option<Self> {
        Sculpt::named(word)
            .map(Self::Ground)
            .or_else(|| Lay::named(word).map(Self::Tiles))
    }
}

impl Default for Shaping {
    fn default() -> Self {
        Self {
            does: Sculpt::default(),
            across: 40.0,
            strength: 0.3,
            softness: 0.7,
            by_pressing: ByPressing::default(),
            takes_away: false,
            height: 5.0,
            step: 2.0,
            breadth: 8.0,
            tall: 5.0,
            turned: 0.0,
            is_limited: false,
            lowest: 0.0,
            highest: 1000.0,
            flattest: 0.0,
            steepest: 90.0,
        }
    }
}

impl Shaping {
    pub const ACROSS: RangeInclusive<f32> = NARROWEST..=WIDEST;
    pub const STRENGTH: RangeInclusive<f32> = WEAKEST..=1.0;
    pub const METRES: RangeInclusive<f32> = 0.1..=1000.0;
    pub const HEIGHTS: RangeInclusive<f32> = 0.0..=10_000.0;
    pub const TURNS: RangeInclusive<f32> = -180.0..=180.0;
    pub const SLOPES: RangeInclusive<f32> = 0.0..=90.0;

    pub fn widens(&mut self, steps: f32) {
        self.across = (self.across * WIDER_A_STEP.powf(steps)).clamp(NARROWEST, WIDEST);
    }

    pub fn strengthens(&mut self, steps: f32) {
        self.strength = (self.strength + steps * STRONGER_A_STEP).clamp(WEAKEST, 1.0);
    }

    pub const fn held(&self, inverts: bool, smooths: bool) -> Self {
        let smooths = smooths && self.does.shapes_heights();

        Self {
            does: if smooths {
                Sculpt::Smooth
            } else if inverts {
                self.does.the_other_way()
            } else {
                self.does
            },
            takes_away: inverts && !smooths && matches!(self.does, Sculpt::Roughen | Sculpt::Stamp),
            ..*self
        }
    }

    pub fn radius_on(&self, land: &Land) -> f32 {
        self.across * 0.5 / land.standing.scale().max(f32::MIN_POSITIVE)
    }

    fn limit(&self, land: &Land) -> Option<Limit> {
        (self.is_limited && self.does.shapes_heights()).then(|| Limit {
            rises: land.ground.lay().rises,
            lowest: self.lowest,
            highest: self.highest,
            flattest: self.flattest,
            steepest: self.steepest,
        })
    }

    fn works(&self, land: &Land, at: Vec3) -> Does {
        let lay = land.ground.lay();
        let rises = lay.rises;
        let size = land.ground.size();
        let corner = Vec2::new(size.x, size.z) * 0.5;

        let risen = self.strength * self.radius_on(land) * RADII_A_SECOND / rises;
        let shares = self.strength * SHARES_A_SECOND;
        let way = if self.takes_away { -1.0 } else { 1.0 };

        match self.does {
            Sculpt::Raise => Does::Adds { a_second: risen },
            Sculpt::Lower => Does::Adds { a_second: -risen },
            Sculpt::Smooth => Does::Evens { a_second: shares },
            Sculpt::Paint => Does::Adds { a_second: shares },
            Sculpt::Unpaint => Does::Adds { a_second: -shares },
            Sculpt::Pierce => Does::Opens,
            Sculpt::Mend => Does::Closes,

            Sculpt::Flatten => Does::Levels {
                to: at.y / rises,
                a_second: shares,
            },

            Sculpt::Set => Does::Levels {
                to: (self.height / rises).clamp(0.0, 1.0),
                a_second: shares,
            },

            Sculpt::Terrace => Does::Terraces {
                step: self.step / rises,
                a_second: shares,
            },

            Sculpt::Roughen => Does::Roughens {
                breadth: self.breadth,
                from: lay.aside - corner,
                a_second: way * self.strength * self.breadth * SHARES_OF_A_BREADTH_A_SECOND / rises,
            },

            Sculpt::Wear => Does::Wears {
                tall: rises / lay.spacing(land.ground.heights()),
                a_second: self.strength * DROPS_A_SAMPLE_A_SECOND,
            },

            Sculpt::Ramp => Does::Ramps {
                from: Vec2::new(at.x, at.z) + corner,
            },

            Sculpt::Stamp => Does::Stamps {
                high: way * self.tall / rises,
                turned: self.turned.to_radians(),
            },
        }
    }
}

impl Stamping {
    pub fn picture(&mut self, stage: &Stage) -> std::result::Result<Arc<Heights>, Cannot> {
        if self.file.is_empty() {
            return Err(Cannot::HasNoStamp);
        }

        let path = stage.found(&self.file).map_err(|_| Cannot::IsNotThere {
            file: self.file.clone(),
        })?;
        let changed = fs::metadata(&path).and_then(|held| held.modified()).ok();

        if let Some(loaded) = &self.loaded
            && loaded.file == self.file
            && loaded.changed == changed
        {
            return loaded.picture.clone();
        }

        let picture = Heights::stamp(&path)
            .map(Arc::new)
            .map_err(|refused| match refused {
                laurus_asset::Error::TooLarge { .. } => Cannot::StampIsTooLarge {
                    file: self.file.clone(),
                },

                laurus_asset::Error::PictureSize { width, height } if width.max(height) > 1 => {
                    Cannot::StampIsTooLarge {
                        file: self.file.clone(),
                    }
                }

                _ => Cannot::StampIsDamaged {
                    file: self.file.clone(),
                },
            });

        self.loaded = Some(Loaded {
            file: self.file.clone(),
            changed,
            picture: picture.clone(),
        });

        picture
    }

    pub fn sides(&self) -> Vec2 {
        match self.loaded.as_ref().map(|loaded| &loaded.picture) {
            Some(Ok(picture)) => {
                let sides = Vec2::new((picture.wide() - 1) as f32, (picture.deep() - 1) as f32);

                sides / sides.max_element()
            }

            _ => Vec2::ONE,
        }
    }
}

impl fmt::Display for Cannot {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NothingIsChosen => {
                formatter.write_str("Choose a terrain, a tilemap, a polygon or a line to shape it")
            }

            Self::IsNoTerrain => formatter.write_str(
                "What is chosen is no terrain, tilemap, polygon or line, nor a cover of a terrain or anything strewn over one",
            ),

            Self::HasNoHeights => {
                formatter.write_str("The terrain has no picture of its heights to shape")
            }

            Self::HasNoHoles => formatter.write_str("The terrain has no holes to close"),

            Self::RisesByNothing => {
                formatter.write_str("The terrain rises by 0 m, so no height can be given it")
            }

            Self::PaintsTheGroundItself => formatter.write_str(
                "Choose a cover of the terrain, or what is strewn over it, to paint where it is",
            ),

            Self::LiesUnderAll => formatter
                .write_str("The lowest cover lies everywhere; paint those over it to lay it bare"),

            Self::LiesOverTooMany => write!(
                formatter,
                "Only {MOST_LAID_OVER} covers are shown over the lowest, and this is not one"
            ),

            Self::IsNotThere { file } => write!(formatter, "{file} is not there"),

            Self::IsInAPack { file } => write!(
                formatter,
                "{file} is inside an exported game, which cannot be written to"
            ),

            Self::IsNotHereYet => formatter.write_str("What is chosen is on its way"),

            Self::HoldsNoTile { row, column, word } => write!(
                formatter,
                "{word} in row {row} of the tiles, column {column}, is no tile, so they cannot be painted"
            ),

            Self::HasNoStamp => {
                formatter.write_str("Choose a picture of heights to stamp")
            }

            Self::StampIsTooLarge { file } => {
                write!(formatter, "{file} is too large a picture to stamp")
            }

            Self::StampIsDamaged { file } => {
                write!(formatter, "{file} is no picture that can be stamped")
            }

            Self::HoldsNoCorners => formatter.write_str(
                "The points of the shape make no sense, so its corners cannot be shown",
            ),

            Self::HoldsTooManyTiles => write!(
                formatter,
                "The tilemap holds more than {MOST_TILES} tiles, so they cannot be painted"
            ),
        }
    }
}

impl Land {
    pub const fn begins(&self) -> bool {
        self.drawn.begins.is_some()
    }

    pub fn of_the_game(&self) -> Option<&Path> {
        self.drawn.of_the_game.as_deref()
    }

    pub fn under(&self, ray: Ray) -> Option<Vec3> {
        let into_it = self.standing.turned.inverse();
        let from = into_it * (ray.from - self.standing.at).as_vec3();

        self.ground.met_by(from, into_it * ray.toward)
    }

    fn stands_under(&self, point: DVec3) -> Vec2 {
        let local = self.standing.turned.inverse() * (point - self.standing.at).as_vec3();

        Vec2::new(local.x, local.z)
    }

    pub fn meets(&self, point: DVec3) -> Option<Vec3> {
        let at = self.stands_under(point);

        Some(Vec3::new(
            at.x,
            self.ground.height_as_if_whole(at.x, at.y)?,
            at.y,
        ))
    }

    pub fn is_open_at(&self, point: DVec3) -> bool {
        let at = self.stands_under(point);

        self.ground.height_as_if_whole(at.x, at.y).is_some()
            && self.ground.height_at(at.x, at.y).is_none()
    }

    pub fn point(&self, at: Vec2) -> Option<DVec3> {
        let height = self.ground.height_as_if_whole(at.x, at.y)?;

        Some(self.standing.point(Vec3::new(at.x, height, at.y)))
    }
}

impl Trodden<'_> {
    fn on_the_ground(&self, at: Vec2) -> Option<DVec3> {
        let size = self.land.ground.size();
        let reaches = Vec2::new(size.x, size.z) * 0.5;

        self.land.point(at.clamp(-reaches, reaches))
    }
}

impl Walked for Trodden<'_> {
    fn under(&self, ray: Ray) -> Option<DVec3> {
        let met = self.land.under(ray)?;

        self.land.point(Vec2::new(met.x, met.z))
    }

    fn middle(&self) -> Option<DVec3> {
        self.on_the_ground(Vec2::ZERO)
    }

    fn gone(&self, from: DVec3, by: Steps, camera: &Camera) -> Option<DVec3> {
        let into_it = self.land.standing.turned.inverse();
        let across = into_it * camera.right;

        let across = Vec2::new(across.x, across.z).normalize_or(Vec2::X);
        let ahead = Vec2::new(across.y, -across.x);

        let gone = across * by.right as f32 - ahead * by.down as f32;

        let stood = self.land.stands_under(from);

        self.on_the_ground(stood + gone * self.radius * SHARE_OF_A_RADIUS_A_PRESS)
    }
}

fn over_it(
    document: &Document,
    terrain: &Id,
    id: &Id,
    written: &Written,
) -> std::result::Result<(String, &'static str), Cannot> {
    if let Some(strewn) = written.part::<Strewn>() {
        return Ok((strewn.painted, Strewn::NAME));
    }

    let Some(cover) = written.part::<Cover>() else {
        return Err(Cannot::PaintsTheGroundItself);
    };
    let order = (cover.over, id);
    let lies_under = document
        .scene()
        .entities
        .iter()
        .filter(|(_, other)| other.parent.as_ref() == Some(terrain))
        .filter_map(|(id, other)| Some((other.part::<Cover>()?.over, id)))
        .filter(|other| *other < order)
        .count();

    match lies_under {
        0 => Err(Cannot::LiesUnderAll),
        1..=MOST_LAID_OVER => Ok((cover.painted, Cover::NAME)),
        _ => Err(Cannot::LiesOverTooMany),
    }
}

fn to_be_written(file: &str, path: &Path) -> std::result::Result<Option<PathBuf>, Cannot> {
    if files::lies(path) == Some(Lies::Beneath) {
        return Ok(Some(path.to_owned()));
    }

    if files::pack_around(path).is_some() {
        return Err(Cannot::IsInAPack {
            file: file.to_owned(),
        });
    }

    Ok(None)
}

fn found(
    document: &Document,
    finds: &impl Fn(&str) -> Option<PathBuf>,
    file: &str,
) -> std::result::Result<PathBuf, Cannot> {
    let held = document.path_of_a_picture(file).map(Path::to_owned);

    held.or_else(|| finds(file))
        .ok_or_else(|| Cannot::IsNotThere {
            file: file.to_owned(),
        })
}

pub fn drawn_into(
    bench: &Bench,
    finds: impl Fn(&str) -> Option<PathBuf>,
    sculpt: Sculpt,
) -> std::result::Result<DrawnInto, Cannot> {
    let (Some(document), Some(id)) = (&bench.document, &bench.foremost) else {
        return Err(Cannot::NothingIsChosen);
    };
    let entities = &document.scene().entities;

    let written = entities.get(id).ok_or(Cannot::NothingIsChosen)?;
    let hangs_over =
        written.parts.contains_key(Cover::NAME) || written.parts.contains_key(Strewn::NAME);

    let terrain = [Some(id), written.parent.as_ref().filter(|_| hangs_over)]
        .into_iter()
        .flatten()
        .find_map(|id| Some((id, entities.get(id)?.part::<Terrain>()?)));
    let Some((of, terrain)) = terrain else {
        return Err(Cannot::IsNoTerrain);
    };

    if terrain.heights.is_empty() {
        return Err(Cannot::HasNoHeights);
    }

    let heights_at = found(document, &finds, &terrain.heights)?;
    let heights_of_the_game = to_be_written(&terrain.heights, &heights_at)?;

    let (drawn_in, begins, cover, path, of_the_game) = if sculpt.cuts() {
        match terrain.holes.as_str() {
            "" if sculpt == Sculpt::Mend => return Err(Cannot::HasNoHoles),

            "" => {
                let dressing = Dressing {
                    id: of.clone(),
                    part: Terrain::NAME,
                    field: HOLES,
                };

                (String::new(), Some(dressing), None, heights_at, None)
            }

            holes => {
                let path = found(document, &finds, holes)?;
                let of_the_game = to_be_written(holes, &path)?;

                (terrain.holes.clone(), None, None, path, of_the_game)
            }
        }
    } else if sculpt.paints() {
        let (painted, part) = over_it(document, of, id, written)?;
        let cover = (part == Cover::NAME).then(|| id.clone());

        if painted.is_empty() {
            let dressing = Dressing {
                id: id.clone(),
                part,
                field: PAINTED,
            };

            (painted, Some(dressing), cover, heights_at, None)
        } else {
            let path = found(document, &finds, &painted)?;
            let of_the_game = to_be_written(&painted, &path)?;

            (painted, None, cover, path, of_the_game)
        }
    } else if terrain.rises > 0.0 {
        (
            terrain.heights.clone(),
            None,
            None,
            heights_at,
            heights_of_the_game,
        )
    } else {
        return Err(Cannot::RisesByNothing);
    };

    Ok(DrawnInto {
        of: of.clone(),
        heights: terrain.heights,
        path,
        drawn_in,
        begins,
        cover,
        of_the_game,
    })
}

fn covers_of(document: &Document, terrain: &Id) -> Vec<(Id, Cover)> {
    let mut covers: Vec<(Id, Cover)> = document
        .scene()
        .entities
        .iter()
        .filter(|(_, written)| {
            written.parent.as_ref() == Some(terrain) && !written.parts.contains_key(Road::NAME)
        })
        .filter_map(|(id, written)| Some((id.clone(), written.part::<Cover>()?)))
        .collect();

    covers.sort_by(|(one_id, one), (other_id, other)| {
        (one.over, one_id).cmp(&(other.over, other_id))
    });
    covers
}

fn alike_cover(document: &Document, mine: &Id, chosen: &Id, theirs: &Id) -> Option<(Id, Cover)> {
    let own = covers_of(document, mine);
    let slot = own
        .iter()
        .position(|(id, _)| id == chosen)?
        .checked_sub(1)?;
    let other = covers_of(document, theirs);

    let own_covers: Vec<Cover> = own.into_iter().map(|(_, cover)| cover).collect();
    let other_covers: Vec<Cover> = other.iter().map(|(_, cover)| cover.clone()).collect();

    let found = covers_alike(&own_covers, &other_covers)
        .get(slot)
        .copied()
        .flatten()?;

    other.into_iter().nth(found + 1)
}

fn neighbour_drawn(
    bench: &Bench,
    document: &Document,
    stage: &Stage,
    land: &Land,
    sculpt: Sculpt,
    (id, terrain): (&Id, &Terrain),
) -> Option<DrawnInto> {
    if bench.kept_back.why_it_stays(document, id).is_some() || terrain.heights.is_empty() {
        return None;
    }

    let finds = |file: &str| stage.found(file).ok();
    let heights_at = found(document, &finds, &terrain.heights).ok()?;

    let (drawn_in, begins, path) = if sculpt.cuts() {
        match terrain.holes.as_str() {
            "" if sculpt == Sculpt::Mend => return None,

            "" => {
                if to_be_written(&terrain.heights, &heights_at) != Ok(None) {
                    return None;
                }

                let dressing = Dressing {
                    id: id.clone(),
                    part: Terrain::NAME,
                    field: HOLES,
                };

                (String::new(), Some(dressing), heights_at)
            }

            holes => {
                let path = found(document, &finds, holes).ok()?;

                if to_be_written(holes, &path) != Ok(None) {
                    return None;
                }

                (terrain.holes.clone(), None, path)
            }
        }
    } else if sculpt.paints() {
        let chosen = land.drawn.cover.as_ref()?;
        let (cover_id, cover) = alike_cover(document, &land.drawn.of, chosen, id)?;

        if bench.kept_back.why_it_stays(document, &cover_id).is_some() {
            return None;
        }

        if cover.painted.is_empty() {
            if to_be_written(&terrain.heights, &heights_at) != Ok(None) {
                return None;
            }

            let dressing = Dressing {
                id: cover_id,
                part: Cover::NAME,
                field: PAINTED,
            };

            (String::new(), Some(dressing), heights_at)
        } else {
            let path = found(document, &finds, &cover.painted).ok()?;

            if to_be_written(&cover.painted, &path) != Ok(None) {
                return None;
            }

            (cover.painted, None, path)
        }
    } else if terrain.rises > 0.0 && to_be_written(&terrain.heights, &heights_at) == Ok(None) {
        (terrain.heights.clone(), None, heights_at)
    } else {
        return None;
    };

    Some(DrawnInto {
        of: id.clone(),
        heights: terrain.heights.clone(),
        path,
        drawn_in,
        begins,
        cover: None,
        of_the_game: None,
    })
}

pub fn land_of(bench: &Bench, stage: &Stage, sculpt: Sculpt) -> std::result::Result<Land, Cannot> {
    let drawn = drawn_into(bench, |file| stage.found(file).ok(), sculpt)?;

    let (standing, ground) = stage.ground_of(&drawn.of).ok_or(Cannot::IsNotHereYet)?;

    Ok(Land {
        ground,
        standing,
        drawn,
    })
}

pub fn readied(
    bench: &mut Bench,
    stage: &Stage,
    sculpt: Sculpt,
) -> std::result::Result<Land, Cannot> {
    let land = land_of(bench, stage, sculpt)?;

    if sculpt == Sculpt::Stamp {
        bench.stamp.picture(stage)?;
    }

    Ok(land)
}

fn beside(file: &str, named: &str) -> String {
    Path::new(file)
        .with_file_name(named)
        .to_string_lossy()
        .into_owned()
}

fn unused_beside(
    land: &Land,
    dressing: &Dressing,
    document: &Document,
    stage: &Stage,
) -> (String, PathBuf) {
    let heights = called_after(&land.drawn.heights);
    let whose = if dressing.field == HOLES {
        HOLES.to_owned()
    } else {
        called_after(dressing.id.as_str())
    };
    let stem = format!("{heights}-{whose}");
    let turns = (2..).map(|turn| format!("{stem}-{turn}.png"));

    [format!("{stem}.png")]
        .into_iter()
        .chain(turns)
        .map(|named| {
            (
                beside(&land.drawn.heights, &named),
                land.drawn.path.with_file_name(named),
            )
        })
        .find(|(file, path)| {
            !path.exists() && document.picture(file).is_none() && stage.found(file).is_err()
        })
        .unwrap_or_default()
}

impl Stroking {
    fn local_point(standing: &Standing, point: DVec3) -> Vec3 {
        standing.turned.inverse() * (point - standing.at).as_vec3()
    }

    fn neighbours(
        bench: &Bench,
        stage: &Stage,
        land: &Land,
        sculpt: Sculpt,
        world_at: DVec3,
        radius: f32,
    ) -> Vec<Land> {
        let Some(document) = &bench.document else {
            return Vec::new();
        };

        let mut neighbours = Vec::new();
        let mut files = BTreeSet::new();

        if land.drawn.begins.is_none() {
            files.insert(land.drawn.path.clone());
        }

        for (id, written) in &document.scene().entities {
            if *id == land.drawn.of {
                continue;
            }

            let Some(terrain) = written.part::<Terrain>() else {
                continue;
            };
            let Some((standing, ground)) = stage.ground_of(id) else {
                continue;
            };
            let Some(side) = Self::terrain_side_of(&land.ground, &land.standing, &standing) else {
                continue;
            };

            if !Self::reaches_side(&land.standing, &land.ground, side, world_at, radius) {
                continue;
            }

            let Some(drawn) = neighbour_drawn(bench, document, stage, land, sculpt, (id, &terrain))
            else {
                continue;
            };

            if drawn.begins.is_none() && !files.insert(drawn.path.clone()) {
                continue;
            }

            neighbours.push(Land {
                ground,
                standing,
                drawn,
            });
        }

        neighbours
    }

    pub fn begun(
        bench: &mut Bench,
        stage: &Stage,
        land: &Land,
        shaping: &Shaping,
        at: Vec3,
    ) -> Result<Option<Self>> {
        let hand = bench.hand();
        let stamp = (shaping.does == Sculpt::Stamp)
            .then(|| bench.stamp.picture(stage).ok())
            .flatten();

        let Some(main) = Self::part(bench, stage, land, shaping, at, stamp.clone())? else {
            return Ok(None);
        };

        let mut strokes = vec![main];
        let world_at = land.standing.point(at);
        let radius = shaping.radius_on(land);

        for neighbour in Self::neighbours(bench, stage, land, shaping.does, world_at, radius) {
            let at = Self::local_point(&neighbour.standing, world_at);

            if let Ok(Some(part)) = Self::part(bench, stage, &neighbour, shaping, at, stamp.clone())
            {
                strokes.push(part);
            }
        }

        Ok(Some(Self {
            strokes,
            sculpt: shaping.does,
            brush: Brush {
                radius: shaping.radius_on(land),
                softness: shaping.softness,
            },
            by_pressing: shaping.by_pressing,
            presses: None,
            hand,
        }))
    }

    fn part(
        bench: &mut Bench,
        stage: &Stage,
        land: &Land,
        shaping: &Shaping,
        at: Vec3,
        stamp: Option<Arc<Heights>>,
    ) -> Result<Option<StrokePart>> {
        let Some(document) = &mut bench.document else {
            return Ok(None);
        };

        let file = match &land.drawn.begins {
            Some(dressing) => {
                let (file, path) = unused_beside(land, dressing, document, stage);
                let begins_as = if matches!(shaping.does, Sculpt::Paint | Sculpt::Pierce) {
                    0.0
                } else {
                    1.0
                };
                let sheet = land.ground.heights().filled_like(begins_as);

                document.begins_a_picture(&file, &path, Arc::new(sheet));
                file
            }

            None => {
                let drawn_in = &land.drawn.drawn_in;

                document.takes_in_a_picture(drawn_in, &land.drawn.path, || {
                    stage
                        .picture_of_a_ground(drawn_in)
                        .map_err(|source| Error::Runtime {
                            source: Box::new(source),
                        })
                })?;
                drawn_in.clone()
            }
        };
        let Some(heights) = document.picture(&file).cloned() else {
            return Ok(None);
        };

        if shaping.does.cuts() {
            heights
                .fits_as_holes_in(land.ground.heights())
                .map_err(|source| Error::NoHolesToDraw {
                    path: land.drawn.path.clone(),
                    source,
                })?;
        }

        let size = land.ground.size();
        let stroke = Stroke::over(heights, size.x, size.z).limited(shaping.limit(land));

        Ok(Some(StrokePart {
            stroke: match stamp {
                Some(picture) => stroke.stamping(picture),
                None => stroke,
            },
            file,
            begins: land.drawn.begins.clone(),
            standing: land.standing,
            ground: Arc::clone(&land.ground),
            does: shaping.works(land, at),
        }))
    }

    pub fn is_pressed(&mut self, presses: Option<f32>) {
        if self.sculpt.is_laid_once() && presses.is_none() {
            return;
        }

        let of_a_pen_that_is_gone = self.presses.map(|_| 0.0);

        self.presses = presses.or(of_a_pen_that_is_gone);
    }

    pub fn goes(&mut self, document: &mut Document, to: Option<Vec3>, for_: Duration) {
        let brush = Brush {
            radius: self.brush.radius * self.by_pressing.wide(self.presses),
            ..self.brush
        };
        let world_to = to.map(|to| self.strokes[0].standing.point(to));

        match to {
            None => self.strokes.iter_mut().for_each(|part| part.stroke.lifts()),

            Some(to) => {
                let world_to = self.strokes[0].standing.point(to);

                for part in &mut self.strokes {
                    let at = Self::local_point(&part.standing, world_to);
                    let corner = part.ground.size() * 0.5;

                    let to = Vec2::new(at.x + corner.x, at.z + corner.z);
                    let does = of_its_strength(part.does, self.by_pressing.strong(self.presses));

                    part.stroke.goes(to, for_.as_secs_f32(), &brush, does);
                }
            }
        }

        if let Some(world_to) = world_to {
            self.joins_rims(world_to, brush.radius);
        }

        let changed: Vec<usize> = self
            .strokes
            .iter()
            .enumerate()
            .filter(|(_, part)| {
                !document
                    .picture(&part.file)
                    .is_some_and(|drawn| Arc::ptr_eq(drawn, part.stroke.heights()))
            })
            .map(|(index, _)| index)
            .collect();

        if changed.is_empty() {
            return;
        }

        document.edit(self.sculpt.name(), Some(self.hand), |editing| {
            for index in changed {
                let part = &self.strokes[index];
                let heights = part.stroke.heights();

                if let Some(Dressing {
                    id,
                    part: field_part,
                    field,
                }) = &part.begins
                    && let Some(written) = editing.entity(id)
                    && let Some(table) = written.parts.get_mut(*field_part)
                {
                    table.insert((*field).to_owned(), part.file.clone().into());
                }

                editing.draw(&part.file, heights);
            }
        });
    }

    fn joins_rims(&mut self, world_to: DVec3, radius: f32) {
        let heights: Vec<Arc<Heights>> = self
            .strokes
            .iter()
            .map(|part| Arc::clone(part.stroke.heights()))
            .collect();
        let joined: Vec<Arc<Heights>> = self
            .strokes
            .iter()
            .enumerate()
            .map(|(index, part)| {
                let beside = Sides::from_each(|side| {
                    self.strokes
                        .iter()
                        .enumerate()
                        .find(|(other, other_part)| {
                            *other != index
                                && Self::side_of(part, other_part) == Some(side)
                                && Self::reaches_side(
                                    &part.standing,
                                    &part.ground,
                                    side,
                                    world_to,
                                    radius,
                                )
                        })
                        .map(|(other, _)| Arc::clone(&heights[other]))
                });

                part.stroke
                    .heights()
                    .drawn_together_with(&beside)
                    .map(Arc::new)
                    .unwrap_or_else(|| Arc::clone(part.stroke.heights()))
            })
            .collect();

        for (part, heights) in self.strokes.iter_mut().zip(joined) {
            if !Arc::ptr_eq(part.stroke.heights(), &heights) {
                part.stroke.takes_rim(heights);
            }
        }
    }

    fn side_of(one: &StrokePart, other: &StrokePart) -> Option<Side> {
        Self::terrain_side_of(&one.ground, &one.standing, &other.standing)
    }

    fn terrain_side_of(ground: &Ground, standing: &Standing, other: &Standing) -> Option<Side> {
        TerrainSpread {
            across: ground.size().x,
            samples: Some([ground.heights().wide(), ground.heights().deep()]),
        }
        .side_of(standing, other)
    }

    fn reaches_side(
        standing: &Standing,
        ground: &Ground,
        side: Side,
        world_to: DVec3,
        radius: f32,
    ) -> bool {
        let at = Self::local_point(standing, world_to);
        let size = ground.size() * 0.5;
        let [right, down] = side.toward();

        let distance = Vec2::new(
            match right {
                -1 => size.x + at.x,
                1 => size.x - at.x,
                _ => 0.0,
            },
            match down {
                -1 => size.z + at.z,
                1 => size.z - at.z,
                _ => 0.0,
            },
        )
        .max(Vec2::ZERO)
        .length();

        distance <= radius
    }

    pub fn gives_up(self, document: &mut Document) {
        document.takes_back(self.hand);
    }

    pub const fn sculpt(&self) -> Sculpt {
        self.sculpt
    }
}

#[cfg(test)]
mod tests {
    use laurus_fuzz::Scratch;

    use super::{Cannot, Sculpt, Shaping, to_be_written};

    #[test]
    fn a_picture_inside_an_exported_game_is_not_written_to() {
        let scratch = Scratch::named("laurus-editor-pack");
        let pack = scratch.write("pack.laurus", b"");
        let beside = scratch.path("hills.png");

        let within = to_be_written("hills.png", &pack.join("hills.png"));

        assert!(matches!(&within, Err(Cannot::IsInAPack { file }) if file == "hills.png"));
        assert_eq!(to_be_written("hills.png", &beside), Ok(None));
    }

    #[test]
    fn every_brush_has_a_key_and_a_name_of_its_own_and_ctrl_sinks_what_adds() {
        for (index, sculpt) in Sculpt::ALL.into_iter().enumerate() {
            let others = &Sculpt::ALL[index + 1..];

            assert!(others.iter().all(|other| other.key() != sculpt.key()));
            assert!(others.iter().all(|other| other.name() != sculpt.name()));
            assert_eq!(Sculpt::named(sculpt.name()), Some(sculpt));
        }

        for does in [Sculpt::Roughen, Sculpt::Stamp] {
            let shaping = Shaping {
                does,
                ..Shaping::default()
            };

            assert!(shaping.held(true, false).takes_away);
            assert_eq!(shaping.held(true, false).does, does);
            assert_eq!(shaping.held(true, true).does, Sculpt::Smooth);
            assert!(!shaping.held(true, true).takes_away);
        }
    }

    #[test]
    fn a_key_held_turns_a_brush_round_and_the_size_keeps_to_its_bounds() {
        let mut shaping = Shaping::default();

        assert_eq!(shaping.held(false, false).does, Sculpt::Raise);
        assert_eq!(shaping.held(true, false).does, Sculpt::Lower);
        assert_eq!(shaping.held(false, true).does, Sculpt::Smooth);

        shaping.does = Sculpt::Paint;

        assert_eq!(shaping.held(true, true).does, Sculpt::Unpaint);

        shaping.does = Sculpt::Pierce;

        assert_eq!(shaping.held(false, true).does, Sculpt::Pierce);
        assert_eq!(shaping.held(true, false).does, Sculpt::Mend);

        shaping.widens(1000.0);
        shaping.strengthens(-1000.0);

        assert_eq!(shaping.across, *Shaping::ACROSS.end());
        assert_eq!(shaping.strength, *Shaping::STRENGTH.start());
    }
}
