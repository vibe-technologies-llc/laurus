use std::{
    fmt,
    ops::RangeInclusive,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use glam::{DVec3, Vec2, Vec3};
use laurus_asset::{Brush, Does, Ground, MOST_LAID_OVER, Stroke, files};
use laurus_runtime::Stage;
use laurus_scene::{Ground as Cover, Id, MOST_TILES, Part, Standing, Strewn, Terrain, Written};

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sculpt {
    #[default]
    Raise,
    Lower,
    Smooth,
    Flatten,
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
    heights: String,
    path: PathBuf,
    drawn_in: String,
    begins: Option<Dressing>,
}

pub struct Trodden<'a> {
    pub land: &'a Land,
    pub radius: f32,
}

pub struct Stroking {
    stroke: Stroke,
    file: String,
    begins: Option<Dressing>,
    sculpt: Sculpt,
    does: Does,
    brush: Brush,
    by_pressing: ByPressing,
    presses: Option<f32>,
    hand: Hand,
}

impl Sculpt {
    pub const ALL: [Self; 8] = [
        Self::Raise,
        Self::Lower,
        Self::Smooth,
        Self::Flatten,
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
            Self::Paint => Icon::Paint,
            Self::Unpaint => Icon::Unpaint,
            Self::Pierce => Icon::Pierce,
            Self::Mend => Icon::Mend,
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|sculpt| sculpt.name() == word)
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
            Self::Smooth | Self::Flatten => self,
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
        Does::Opens | Does::Closes => does,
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
        }
    }
}

impl Shaping {
    pub const ACROSS: RangeInclusive<f32> = NARROWEST..=WIDEST;
    pub const STRENGTH: RangeInclusive<f32> = WEAKEST..=1.0;

    pub fn widens(&mut self, steps: f32) {
        self.across = (self.across * WIDER_A_STEP.powf(steps)).clamp(NARROWEST, WIDEST);
    }

    pub fn strengthens(&mut self, steps: f32) {
        self.strength = (self.strength + steps * STRONGER_A_STEP).clamp(WEAKEST, 1.0);
    }

    pub const fn held(&self, inverts: bool, smooths: bool) -> Self {
        Self {
            does: if smooths && !self.does.paints() && !self.does.cuts() {
                Sculpt::Smooth
            } else if inverts {
                self.does.the_other_way()
            } else {
                self.does
            },
            ..*self
        }
    }

    pub fn radius_on(&self, land: &Land) -> f32 {
        self.across * 0.5 / land.standing.scale().max(f32::MIN_POSITIVE)
    }

    fn works(&self, land: &Land, at: Vec3) -> Does {
        let rises = land.ground.lay().rises;
        let risen = self.strength * self.radius_on(land) * RADII_A_SECOND / rises;
        let shares = self.strength * SHARES_A_SECOND;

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
        self.begins.is_some()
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

fn to_be_written(file: &str, path: PathBuf) -> std::result::Result<PathBuf, Cannot> {
    if files::pack_around(&path).is_some() {
        return Err(Cannot::IsInAPack {
            file: file.to_owned(),
        });
    }

    Ok(path)
}

fn found(document: &Document, stage: &Stage, file: &str) -> std::result::Result<PathBuf, Cannot> {
    let held = document.path_of_a_picture(file).map(Path::to_owned);
    let path = held.or_else(|| stage.found(file).ok());

    path.ok_or_else(|| Cannot::IsNotThere {
        file: file.to_owned(),
    })
    .and_then(|path| to_be_written(file, path))
}

pub fn land_of(bench: &Bench, stage: &Stage, sculpt: Sculpt) -> std::result::Result<Land, Cannot> {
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

    let heights_at = found(document, stage, &terrain.heights)?;

    let (drawn_in, begins, path) = if sculpt.cuts() {
        match terrain.holes.as_str() {
            "" if sculpt == Sculpt::Mend => return Err(Cannot::HasNoHoles),

            "" => {
                let dressing = Dressing {
                    id: of.clone(),
                    part: Terrain::NAME,
                    field: HOLES,
                };

                (String::new(), Some(dressing), heights_at)
            }

            holes => {
                let path = found(document, stage, holes)?;

                (terrain.holes.clone(), None, path)
            }
        }
    } else if sculpt.paints() {
        let (painted, part) = over_it(document, of, id, written)?;

        if painted.is_empty() {
            let dressing = Dressing {
                id: id.clone(),
                part,
                field: PAINTED,
            };

            (painted, Some(dressing), heights_at)
        } else {
            let path = found(document, stage, &painted)?;

            (painted, None, path)
        }
    } else if terrain.rises > 0.0 {
        (terrain.heights.clone(), None, heights_at)
    } else {
        return Err(Cannot::RisesByNothing);
    };
    let (standing, ground) = stage.ground_of(of).ok_or(Cannot::IsNotHereYet)?;

    Ok(Land {
        ground,
        standing,
        heights: terrain.heights,
        path,
        drawn_in,
        begins,
    })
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
    let heights = called_after(&land.heights);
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
                beside(&land.heights, &named),
                land.path.with_file_name(named),
            )
        })
        .find(|(file, path)| {
            !path.exists() && document.picture(file).is_none() && stage.found(file).is_err()
        })
        .unwrap_or_default()
}

impl Stroking {
    pub fn begun(
        bench: &mut Bench,
        stage: &Stage,
        land: &Land,
        shaping: &Shaping,
        at: Vec3,
    ) -> Result<Option<Self>> {
        let hand = bench.hand();

        let Some(document) = &mut bench.document else {
            return Ok(None);
        };

        let file = match &land.begins {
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
                document.takes_in_a_picture(&land.drawn_in, &land.path, || {
                    stage
                        .picture_of_a_ground(&land.drawn_in)
                        .map_err(|source| Error::Runtime { source })
                })?;

                land.drawn_in.clone()
            }
        };
        let Some(heights) = document.picture(&file).cloned() else {
            return Ok(None);
        };

        if shaping.does.cuts() {
            heights
                .fits_as_holes_in(land.ground.heights())
                .map_err(|source| Error::NoHolesToDraw {
                    path: land.path.clone(),
                    source,
                })?;
        }

        let size = land.ground.size();

        Ok(Some(Self {
            stroke: Stroke::over(heights, size.x, size.z),
            file,
            begins: land.begins.clone(),
            sculpt: shaping.does,
            does: shaping.works(land, at),
            brush: Brush {
                radius: shaping.radius_on(land),
                softness: shaping.softness,
            },
            by_pressing: shaping.by_pressing,
            presses: None,
            hand,
        }))
    }

    pub fn is_pressed(&mut self, presses: Option<f32>) {
        let of_a_pen_that_is_gone = self.presses.map(|_| 0.0);

        self.presses = presses.or(of_a_pen_that_is_gone);
    }

    pub fn goes(&mut self, document: &mut Document, over: &Land, to: Option<Vec3>, for_: Duration) {
        match to {
            None => self.stroke.lifts(),

            Some(to) => {
                let corner = over.ground.size() * 0.5;
                let to = Vec2::new(to.x + corner.x, to.z + corner.z);

                let brush = Brush {
                    radius: self.brush.radius * self.by_pressing.wide(self.presses),
                    ..self.brush
                };
                let does = of_its_strength(self.does, self.by_pressing.strong(self.presses));

                self.stroke.goes(to, for_.as_secs_f32(), &brush, does);
            }
        }

        let heights = self.stroke.heights();
        let is_drawn = document
            .picture(&self.file)
            .is_some_and(|drawn| Arc::ptr_eq(drawn, heights));

        if is_drawn {
            return;
        }

        document.edit(self.sculpt.name(), Some(self.hand), |editing| {
            if let Some(Dressing { id, part, field }) = &self.begins
                && let Some(written) = editing.entity(id)
                && let Some(table) = written.parts.get_mut(*part)
            {
                table.insert((*field).to_owned(), self.file.clone().into());
            }

            editing.draw(&self.file, heights);
        });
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
    use std::{env, fs, process};

    use super::{Cannot, Sculpt, Shaping, to_be_written};

    #[test]
    fn a_picture_inside_an_exported_game_is_not_written_to() {
        let pack = env::temp_dir().join(format!("laurus-editor-pack-{}.laurus", process::id()));
        let beside = pack.with_file_name("hills.png");

        fs::write(&pack, "").expect("a file");

        let within = to_be_written("hills.png", pack.join("hills.png"));

        fs::remove_file(&pack).ok();

        assert!(matches!(&within, Err(Cannot::IsInAPack { file }) if file == "hills.png"));
        assert_eq!(to_be_written("hills.png", beside.clone()), Ok(beside));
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
