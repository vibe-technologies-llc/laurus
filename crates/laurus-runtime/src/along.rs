pub mod ahead;
mod bringing;
pub mod grounds;
mod planning;
mod rows;
mod stocks;

use std::{
    collections::{BTreeMap, BTreeSet},
    panic,
    path::PathBuf,
    sync::{Arc, mpsc::Receiver},
    thread::{Builder, JoinHandle},
    time::Duration,
};

use bevy_ecs::{
    entity::Entity,
    hierarchy::{ChildOf, Children},
    query::{Or, With, Without},
    world::World as Entities,
};
use glam::{DVec3, Mat3, Vec3};
use laurus_asset::{
    Abreast, Blockout, DrawnAlong, Draws, Knot, Library, Lies, MOST_IN_A_ROW, Moulded, Outline,
    SkinAlong, Spacing, Stock, Stood, TrackAlong, Wanted, WayAlong, ends_along, row_along,
};
use laurus_core::{MOST_POINTS, span};
use laurus_physics::{Body, Cast, Form, Grows, LaidForm, Soft, Solid, Thicket, Walker};
use laurus_render::{Lamp, Lent, MeshId, OutfitId, ParcelId, Placing, Stillness, World};
use laurus_scene::{
    Block, EvenAtRest, Id, Moulding, Place, Point, Profile, Row, Standing, Static, Strewn,
};
use rayon::prelude::*;

pub(crate) use self::bringing::plainly;
use crate::{
    along::{
        bringing::{Bringer, Brought, Loaded, Name, Need, Wanted as WantedPart, drafted},
        grounds::{Grounds, LiesOn, lands_in},
        planning::{Behind, Planning, Plans, Sent, Wish, planned_off_the_frame},
        rows::{Chunk, InARow, Together},
        stocks::{StockKey, Stocked},
    },
    askers::material_of_a_block,
    blocks::{Shaped, take_shape_at_once},
    error::{Error, Result},
    figures::CutOut,
    hands::SOON,
    materials::Materials,
    models::{Guise, Models, dressed::MadeFor},
    regions::Afar,
    roots::Roots,
    terrains::{Sight, Terrains},
    watch::{Eye, Watcher},
};

const BRINGS_WHAT_IS_LAID: &str = "laurus-along";
const PIXELS_WORTH_DRAWING: f64 = 0.5;
const GOES_FARTHER_OFF: f64 = 1.25;
const METRES_BETWEEN_STATIONS: f64 = 4.0;
const METRES_BETWEEN_STATIONS_ON_THE_GROUND: f64 = 1.0;
const BROUGHT_AT_ONCE: usize = 64;
const DRAFTED_AT_ONCE: usize = 48;
const CALM_AFTER_A_CHANGE: Duration = Duration::from_millis(400);
const KEPT_WHILE_UNSEEN: Duration = Duration::from_secs(8);
const FRAMES_BETWEEN_LOOKS_AT_THE_GROUND: u32 = 15;
const DEEPEST_HANGING: usize = 64;
pub(crate) const IS_LAID_ALONG: u64 = 1 << 31;
pub(crate) const IS_A_PART: u64 = 1 << 30;
const BITS_OF_ITS_OWN_PLACINGS: u32 = 12;
const TALLEST_BEFORE_IT_IS_KNOWN: f64 = 2.0;

#[derive(Clone, Debug, PartialEq)]
struct Asked {
    row: Option<Row>,
    profile: Option<Profile>,
    block: Option<OfABlock>,
    moulding: Option<OfAMoulding>,
    knots: Vec<Knot>,
}

#[derive(Clone, Debug)]
struct OfAMoulding {
    moulding: Moulding,
    stock: Option<Arc<Stock>>,
}

impl PartialEq for OfAMoulding {
    fn eq(&self, other: &Self) -> bool {
        self.moulding == other.moulding
            && match (&self.stock, &other.stock) {
                (Some(one), Some(other)) => Arc::ptr_eq(one, other),
                (one, other) => one.is_none() && other.is_none(),
            }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct OfABlock {
    shape: Arc<Blockout>,
    material: String,
}

#[derive(Clone, Default)]
struct Plan {
    rows: Vec<Arc<InARow>>,
    grows: Option<Arc<dyn Grows>>,
    chunks: Vec<(usize, usize, Chunk)>,
    drawn: Option<Arc<dyn Draws>>,
    around: Option<[DVec3; 2]>,
    left_out: u64,
}

#[derive(Default)]
struct Clothes {
    lent: Vec<(usize, Lent)>,
    made_for: MadeFor,
}

struct Clothing {
    drawn: Clothes,
    moulded: Clothes,
}

impl Clothing {
    const fn of(&self, is_moulded: bool) -> &Clothes {
        if is_moulded {
            &self.moulded
        } else {
            &self.drawn
        }
    }
}

struct Made {
    meshes: Vec<MeshId>,
    parcel: ParcelId,
    made_for: MadeFor,
    worn: Option<Worn>,
    is_a_draft: bool,
    is_moulded: bool,
    materials: usize,
    unseen: Duration,
}

struct Worn {
    outfit: OutfitId,
    meshes: Vec<MeshId>,
}

pub struct Shown {
    pub changed: u64,
    pub placings: Vec<Placing>,
    pub lamps: Vec<Lamp>,
}

#[derive(Clone, Copy, PartialEq)]
struct ShownAs {
    standing: Standing,
    stillness: Stillness,
    models: u64,
    materials: u64,
}

struct Held {
    called: String,
    laid: Wish,
    plan: Plan,
    behind: Option<Behind>,
    since_it_changed: Duration,
    parts: BTreeMap<Name, Made>,
    near: Vec<usize>,
    shown_as: Option<ShownAs>,
    chunks: BTreeMap<(usize, usize), Shown>,
    pieces: BTreeMap<usize, (Name, Shown)>,
    felt: Option<Felt>,
    given_up: BTreeSet<Name>,
}

struct Felt {
    drawn: Arc<dyn Draws>,
    cast: Cast,
    parts: BTreeMap<Name, Form>,
    whole: Option<Form>,
}

enum Waited {
    Parts(Vec<Name>),
    Stock(StockKey),
    Form { drawn: Arc<dyn Draws>, cast: Cast },
}

impl Waited {
    fn of(need: &Need) -> Self {
        match need {
            Need::Parts(wanted) => Self::Parts(
                wanted
                    .iter()
                    .map(|wanted| wanted.drawn.parts()[wanted.part].name)
                    .collect(),
            ),

            Need::Stock(key) => Self::Stock(key.clone()),

            Need::Form { drawn, cast, .. } => Self::Form {
                drawn: Arc::clone(drawn),
                cast: *cast,
            },
        }
    }
}

fn as_many_as_go_at_once(needs: Vec<(Entity, Need)>) -> Vec<(Entity, Need)> {
    let mut parts = 0;

    needs
        .into_iter()
        .take_while(|(_, need)| {
            let goes = parts < BROUGHT_AT_ONCE;

            parts += need.parts();

            goes
        })
        .collect()
}

struct Coming {
    thread: JoinHandle<Vec<Result<Brought>>>,
    waited: Vec<(Entity, Waited)>,
}

pub struct Along {
    bringer: Arc<Bringer>,
    wanted: Wanted,
    held: BTreeMap<Entity, Held>,
    coming: Option<Coming>,
    planning: Option<Planning>,
    plans_sent: u64,
    changes: u64,
    frames: u32,
    lacks_a_form: bool,
    stocks: BTreeMap<StockKey, Stocked>,
    written_again: Receiver<String>,
}

struct Stands {
    entity: Entity,
    called: String,
    stock: Option<StockKey>,
    asked: Asked,
    standing: Standing,
    stillness: Stillness,
    is_a_block: bool,
    solid: Option<Cast>,
}

fn knots_of(entities: &Entities, whose: Entity) -> Vec<Knot> {
    let mut points: Vec<(i32, Option<&Id>, Entity, Knot)> = entities
        .get::<Children>(whose)
        .into_iter()
        .flat_map(|children| children.iter())
        .filter_map(|child| {
            let point = entities.get::<Point>(*child)?;
            let place = entities.get::<Place>(*child);

            Some((
                point.rank,
                entities.get::<Id>(*child),
                *child,
                Knot {
                    at: place.map_or(DVec3::ZERO, |place| DVec3::from(place.at)),
                    rolled: place.map_or(0.0, |place| f64::from(place.roll).to_radians()),
                },
            ))
        })
        .collect();

    points.sort_by_key(|(rank, id, point, _)| (*rank, *id, *point));

    points.into_iter().map(|(.., knot)| knot).collect()
}

fn stillness_of(entities: &Entities, entity: Entity) -> Stillness {
    let mut at = Some(entity);

    for _ in 0..DEEPEST_HANGING {
        let Some(above) = at.and_then(|entity| entities.get_entity(entity).ok()) else {
            break;
        };

        if above.contains::<Body>() || above.contains::<Walker>() || above.contains::<Soft>() {
            return Stillness::Moves;
        }

        at = above.get::<ChildOf>().map(ChildOf::parent);
    }

    if entities.get::<Static>(entity).is_some() {
        Stillness::Still
    } else {
        Stillness::Stands
    }
}

fn all_asked(entities: &mut Entities, stocks: &BTreeMap<StockKey, Stocked>) -> Vec<Stands> {
    let mut laid = entities.query_filtered::<(
        Entity,
        Option<&Id>,
        Option<&Row>,
        Option<&Profile>,
        Option<&Moulding>,
        Option<(&Block, &Shaped)>,
        &Standing,
        Option<&Solid>,
    ), (
        Or<(With<Row>, With<Profile>, With<Moulding>, With<Block>)>,
        Without<Afar>,
        EvenAtRest,
    )>();
    let entities = &*entities;

    laid.iter(entities)
        .map(
            |(entity, id, row, profile, moulding, block, standing, solid)| {
                let row = row.filter(|row| !row.model.is_empty());
                let profile = profile.filter(|_| block.is_none());
                let moulding = moulding.filter(|_| block.is_none());
                let stock = moulding.and_then(StockKey::of);

                Stands {
                    entity,
                    called: id.map(ToString::to_string).unwrap_or_default(),
                    asked: Asked {
                        knots: if row.is_some() || profile.is_some() || moulding.is_some() {
                            knots_of(entities, entity)
                        } else {
                            Vec::new()
                        },
                        row: row.cloned(),
                        profile: profile.cloned(),
                        moulding: moulding.map(|moulding| OfAMoulding {
                            moulding: moulding.clone(),
                            stock: stock
                                .as_ref()
                                .and_then(|key| stocks.get(key))
                                .and_then(Stocked::stock),
                        }),
                        block: block.and_then(|(block, Shaped(shape))| {
                            Some(OfABlock {
                                shape: Arc::clone(shape.as_ref()?),
                                material: material_of_a_block(block).to_owned(),
                            })
                        }),
                    },
                    stock,
                    standing: *standing,
                    stillness: stillness_of(entities, entity),
                    is_a_block: block.is_some(),
                    solid: solid.filter(|_| block.is_none()).map(Solid::cast_along),
                }
            },
        )
        .collect()
}

fn spacing_of(row: &Row) -> Spacing {
    let radians = |degrees: f32| f64::from(degrees).to_radians();

    Spacing {
        every: f64::from(row.every),
        aside: f64::from(row.aside),
        above: f64::from(row.above),
        turned: radians(row.turned),
        upright: row.upright,
        turned_unevenly: radians(row.turns_unevenly),
        sized_unevenly: f64::from(row.sizes_unevenly),
        number: row.number,
        at_each_point: !row.at_points.is_empty(),
    }
}

fn skin_of(profile: &Profile) -> Option<SkinAlong> {
    let outlines = profile
        .outlines()
        .inspect_err(|error| {
            tracing::error!(
                error = error as &dyn std::error::Error,
                "nothing is drawn along a curve by an outline that makes no sense"
            );
        })
        .ok()?;
    let outlines: Vec<Outline<'_>> = outlines
        .iter()
        .map(|cut| Outline {
            corners: &cut.points,
            triangles: &cut.triangles,
        })
        .collect();

    Some(SkinAlong::of(
        &outlines,
        profile.aside,
        profile.covers,
        profile.ends_closed,
    ))
}

fn row_of(row: &Row, knots: &[Knot], ground: impl Fn(DVec3) -> Option<DVec3>) -> Option<InARow> {
    let track = TrackAlong::through(&WayAlong {
        knots,
        closes: row.closes,
        upright: row.upright,
        longest: METRES_BETWEEN_STATIONS,
    })?;

    let spacing = spacing_of(row);
    let would_be = track.metres() / spacing.every;

    if would_be > MOST_IN_A_ROW as f64 {
        tracing::warn!(
            would_be,
            most = MOST_IN_A_ROW,
            "a row is longer than so many of its models make; they stand farther apart"
        );
    }

    let stood: Vec<Stood> = if row.grounded {
        row_along(&track, &spacing, ground)
    } else {
        row_along(&track, &spacing, |_| None)
    };

    Some(InARow::of(row.clone(), stood))
}

struct Lay {
    closes: bool,
    upright: bool,
    grounded: bool,
    aside: f32,
    above: f32,
}

fn tracked(
    Lay {
        closes,
        upright,
        grounded,
        aside,
        above,
    }: Lay,
    knots: &[Knot],
    ground: impl Fn(DVec3) -> Option<DVec3>,
) -> Option<TrackAlong> {
    let track = TrackAlong::through(&WayAlong {
        knots,
        closes,
        upright,
        longest: if grounded {
            METRES_BETWEEN_STATIONS_ON_THE_GROUND
        } else {
            METRES_BETWEEN_STATIONS
        },
    })?;
    let above = f64::from(above);

    Some(if grounded {
        track.on_the_ground(f64::from(aside), above, ground)
    } else if above == 0.0 {
        track
    } else {
        track.on_the_ground(0.0, above, |_| None)
    })
}

fn drawn_of(
    profile: &Profile,
    knots: &[Knot],
    ground: impl Fn(DVec3) -> Option<DVec3>,
) -> Option<DrawnAlong> {
    let skin = skin_of(profile)?;
    let track = tracked(
        Lay {
            closes: profile.closes,
            upright: profile.upright,
            grounded: profile.grounded,
            aside: profile.aside,
            above: profile.above,
        },
        knots,
        ground,
    )?;

    Some(DrawnAlong::of(track, skin))
}

fn moulded_of(
    moulding: &Moulding,
    stock: &Arc<Stock>,
    knots: &[Knot],
    ground: impl Fn(DVec3) -> Option<DVec3>,
) -> Option<Moulded> {
    let track = tracked(
        Lay {
            closes: moulding.closes,
            upright: moulding.upright,
            grounded: moulding.grounded,
            aside: moulding.aside,
            above: moulding.above,
        },
        knots,
        ground,
    )?;

    Some(Moulded::of(
        track,
        Arc::clone(stock),
        Lies {
            aside: f64::from(moulding.aside),
            long: moulding.long.map(f64::from),
        },
    ))
}

fn ends_of(
    moulding: &Moulding,
    knots: &[Knot],
    ground: impl Fn(DVec3) -> Option<DVec3>,
) -> Option<InARow> {
    if moulding.first.is_empty() && moulding.last.is_empty() {
        return None;
    }

    let track = TrackAlong::through(&WayAlong {
        knots,
        closes: moulding.closes,
        upright: moulding.upright,
        longest: METRES_BETWEEN_STATIONS,
    })?;
    let row = Row {
        variant: moulding.variant.clone(),
        wears: moulding.wears.clone(),
        nits: moulding.nits,
        first: moulding.first.clone(),
        last: moulding.last.clone(),
        turned: moulding.turned,
        upright: moulding.upright,
        aside: moulding.aside,
        above: moulding.above,
        grounded: moulding.grounded,
        closes: moulding.closes,
        ..Row::default()
    };

    let spacing = spacing_of(&row);
    let stood = if row.grounded {
        ends_along(&track, &spacing, ground)
    } else {
        ends_along(&track, &spacing, |_| None)
    };

    Some(InARow::of(row, stood))
}

impl Asked {
    fn is_grounded(&self) -> bool {
        self.row.as_ref().is_some_and(|row| row.grounded)
            || self
                .moulding
                .as_ref()
                .is_some_and(|of| of.moulding.grounded)
            || self
                .profile
                .as_ref()
                .is_some_and(|profile| profile.grounded)
    }

    fn around(&self, standing: &Standing) -> [DVec3; 2] {
        let to_the_world = standing.turned.as_dmat3();
        let points = || {
            self.knots
                .iter()
                .map(|knot| standing.at + to_the_world * knot.at)
        };
        let least = points().fold(DVec3::INFINITY, DVec3::min);
        let most = points().fold(DVec3::NEG_INFINITY, DVec3::max);

        let beyond = (most - least).max_element().max(1.0);

        [least - beyond, most + beyond]
    }

    fn without_its_stock(&self) -> Self {
        let mut asked = self.clone();

        if let Some(of) = &mut asked.moulding {
            of.stock = None;
        }

        asked
    }

    fn planned(&self, under: impl Fn(DVec3) -> Option<DVec3> + Copy) -> Plan {
        let _plans = span("lay things along a curve");

        if self.knots.len() > MOST_POINTS {
            tracing::warn!(
                points = self.knots.len(),
                most = MOST_POINTS,
                "a curve goes through more points than it may; the last are left out"
            );
        }

        let row = self
            .row
            .as_ref()
            .and_then(|row| row_of(row, &self.knots, under));
        let ends = self
            .moulding
            .as_ref()
            .and_then(|of| ends_of(&of.moulding, &self.knots, under));

        let rows: Vec<Arc<InARow>> = row.into_iter().chain(ends).map(Arc::new).collect();
        let grows = match rows.as_slice() {
            [] => None,
            [one] => Some(Arc::clone(one) as Arc<dyn Grows>),
            several => Some(Arc::new(Together::of(several.to_vec())) as Arc<dyn Grows>),
        };

        let moulded = self.moulding.as_ref().and_then(|of| {
            moulded_of(&of.moulding, of.stock.as_ref()?, &self.knots, under).map(Arc::new)
        });
        let left_out = moulded.as_ref().map_or(0, |moulded| moulded.left_out());
        let profiled = self
            .profile
            .as_ref()
            .and_then(|profile| drawn_of(profile, &self.knots, under))
            .map(|drawn| Arc::new(drawn) as Arc<dyn Draws>);
        let drawn = match (&self.block, profiled, moulded) {
            (Some(block), ..) => Some(Arc::clone(&block.shape) as Arc<dyn Draws>),

            (None, Some(profiled), Some(moulded)) => {
                Some(Arc::new(Abreast::of(profiled, moulded)) as Arc<dyn Draws>)
            }

            (None, Some(profiled), None) => Some(profiled),
            (None, None, moulded) => moulded.map(|moulded| moulded as Arc<dyn Draws>),
        };

        let of_the_rows = rows
            .iter()
            .flat_map(|row| &row.stood)
            .map(|stood| [stood.at; 2]);
        let of_the_parts = drawn
            .iter()
            .flat_map(|drawn| drawn.parts())
            .map(|part| [part.middle - part.reach, part.middle + part.reach]);

        Plan {
            chunks: rows
                .iter()
                .enumerate()
                .flat_map(|(number, row)| {
                    row.chunks()
                        .enumerate()
                        .map(move |(chunk, held)| (number, chunk, held))
                })
                .collect(),
            around: of_the_rows
                .chain(of_the_parts)
                .reduce(|one, other| [one[0].min(other[0]), one[1].max(other[1])]),
            rows,
            grows,
            drawn,
            left_out,
        }
    }
}

fn seen_within(sights: &[Sight], standing: &Standing, (middle, reach): (DVec3, f64)) -> f64 {
    let scale = f64::from(standing.scale());
    let at = standing.at + standing.turned.as_dmat3() * middle;

    sights
        .iter()
        .map(|sight| {
            let away = (sight.at.distance(at) - reach * scale).max(0.0);

            away * f64::from(sight.angle_of_a_pixel) * PIXELS_WORTH_DRAWING / scale
        })
        .fold(f64::INFINITY, f64::min)
}

fn stem_stands(standing: &Standing, stood: &Stood) -> Standing {
    Standing {
        at: standing.at + standing.turned.as_dmat3() * stood.at,
        turned: standing.turned * Mat3::from_quat(stood.turned.as_quat()) * stood.size as f32,
    }
}

impl Made {
    fn goes(self, world: &mut World) {
        if let Some(worn) = self.worn {
            world.takes_off(worn.outfit);
        }

        world.let_go(self.parcel);
    }

    fn meshes_shown(&self) -> &[MeshId] {
        self.worn.as_ref().map_or(&self.meshes, |worn| &worn.meshes)
    }

    fn is_dressed(
        &mut self,
        lent: &[(usize, Lent)],
        world: &mut World,
    ) -> laurus_render::Result<()> {
        if let Some(before) = self.worn.take() {
            world.takes_off(before.outfit);
        }

        let lent: Vec<(usize, Lent)> = lent
            .iter()
            .filter(|(number, _)| *number < self.materials)
            .copied()
            .collect();

        if lent.is_empty() || self.meshes.is_empty() {
            return Ok(());
        }

        let fitted = world.puts_on_what_is_lent(self.parcel, &lent)?;

        self.worn = Some(Worn {
            outfit: fitted.id,
            meshes: self
                .meshes
                .iter()
                .map(|mesh| fitted.instead.get(mesh).copied().unwrap_or(*mesh))
                .collect(),
        });

        Ok(())
    }
}

impl Felt {
    fn is_of(&self, drawn: &Arc<dyn Draws>, cast: Cast) -> bool {
        let lies = |drawn: &dyn Draws| -> Vec<(Name, DVec3)> {
            drawn
                .parts()
                .iter()
                .map(|part| (part.name, part.middle))
                .collect()
        };

        self.cast == cast
            && (Arc::ptr_eq(&self.drawn, drawn) || lies(&*self.drawn) == lies(&**drawn))
    }
}

impl Held {
    fn of(called: String, laid: Wish, plan: Plan) -> Self {
        let held = Self {
            called,
            laid,
            plan,
            behind: None,
            since_it_changed: Duration::MAX,
            parts: BTreeMap::new(),
            near: Vec::new(),
            shown_as: None,
            chunks: BTreeMap::new(),
            pieces: BTreeMap::new(),
            felt: None,
            given_up: BTreeSet::new(),
        };

        held.says_what_is_left_out();

        held
    }

    fn says_what_is_left_out(&self) {
        if self.plan.left_out > 0 {
            tracing::warn!(
                entity = self.called,
                left_out = self.plan.left_out,
                most = laurus_asset::MOST_TRIANGLES_MOULDED,
                "a model bent along a curve is longer than so many triangles make; the rest is not laid"
            );
        }
    }

    fn material(&self) -> &str {
        let of_the_profile = || Some(self.laid.asked.profile.as_ref()?.material.as_str());

        self.laid
            .asked
            .block
            .as_ref()
            .map(|block| block.material.as_str())
            .or_else(of_the_profile)
            .unwrap_or_default()
    }

    fn lays(&mut self, wish: Wish, plan: Plan) {
        if !wish.differs_by_its_model_alone(&self.laid) {
            self.since_it_changed = Duration::ZERO;
        }

        self.laid = wish;
        self.plan = plan;
        self.given_up.clear();
        self.chunks.clear();
        self.says_what_is_left_out();
    }

    fn is_calm(&self) -> bool {
        self.behind.is_none() && self.since_it_changed >= CALM_AFTER_A_CHANGE
    }

    fn lacks_what_is_felt(&self, cast: Cast) -> bool {
        self.plan.drawn.as_ref().is_some_and(|drawn| {
            self.felt
                .as_ref()
                .is_none_or(|felt| !felt.is_of(drawn, cast))
        })
    }

    fn form_needed(&self, cast: Cast) -> Option<Need> {
        let drawn = self.plan.drawn.as_ref()?;
        let known = self.felt.as_ref().filter(|felt| felt.cast == cast);

        Some(Need::Form {
            drawn: Arc::clone(drawn),
            cast,
            known: known.map(|felt| felt.parts.clone()).unwrap_or_default(),
        })
    }

    fn finds_what_is_near(&mut self, standing: &Standing, sights: &[Sight]) {
        self.near.clear();

        let Some(drawn) = &self.plan.drawn else {
            return;
        };
        let across = drawn.across();

        let mut near: Vec<(f64, usize)> = drawn
            .parts()
            .iter()
            .enumerate()
            .map(|(number, part)| {
                let seen = seen_within(sights, standing, (part.middle, part.reach.length()));

                (seen, number)
            })
            .filter(|(seen, _)| *seen <= across)
            .collect();

        near.sort_by(|one, other| one.0.total_cmp(&other.0).then(one.1.cmp(&other.1)));
        self.near.extend(near.into_iter().map(|(_, number)| number));
    }

    fn clothing(&self, models: &Models) -> Clothing {
        let materials = models.materials();
        let worn = materials.worn(self.material());

        let drawn = Clothes {
            made_for: MadeFor::all_of_one(worn.as_ref()),
            lent: worn.map(|worn| vec![(0, worn.lent)]).unwrap_or_default(),
        };
        let moulded = self
            .laid
            .asked
            .moulding
            .as_ref()
            .and_then(|of| {
                let base = of.moulding.dressed_as(&of.moulding.model);

                Some(match models.worn_by(&base, Guise::Whole) {
                    Some(held) => {
                        let (lent, made_for) = held.lends(&of.moulding.wears, materials);

                        Clothes { lent, made_for }
                    }

                    None => Clothes {
                        made_for: MadeFor::cut_as(of.stock.as_ref()?.materials()),
                        lent: Vec::new(),
                    },
                })
            })
            .unwrap_or_default();

        Clothing { drawn, moulded }
    }

    fn has_what_does(&self, name: &Name, made_for: &MadeFor) -> bool {
        self.given_up.contains(name)
            || self.parts.get(name).is_some_and(|made| {
                made.made_for.does_for(made_for) && !(made.is_a_draft && self.is_calm())
            })
    }

    fn lacking(&self, clothing: &Clothing) -> Vec<usize> {
        let Some(drawn) = &self.plan.drawn else {
            return Vec::new();
        };

        self.near
            .iter()
            .copied()
            .filter(|part| {
                let part = &drawn.parts()[*part];

                !self.has_what_does(&part.name, &clothing.of(part.is_moulded).made_for)
            })
            .collect()
    }

    fn drafts_what_changed(
        &mut self,
        clothing: &Clothing,
        world: &mut World,
    ) -> laurus_render::Result<()> {
        let Some(drawn) = self.plan.drawn.clone() else {
            return Ok(());
        };
        let drafts: Vec<Loaded> = self
            .lacking(clothing)
            .into_iter()
            .take(DRAFTED_AT_ONCE)
            .map(|part| {
                let part = &drawn.parts()[part];

                drafted(
                    &*drawn,
                    part,
                    clothing.of(part.is_moulded).made_for.clone(),
                    world.loader(),
                )
            })
            .collect::<laurus_render::Result<_>>()?;

        for draft in drafts {
            self.takes(draft, true, world)?;
        }

        Ok(())
    }

    fn takes(
        &mut self,
        loaded: Loaded,
        is_a_draft: bool,
        world: &mut World,
    ) -> laurus_render::Result<()> {
        let Loaded {
            name,
            is_moulded,
            materials,
            made_for,
            meshes,
            parcel,
        } = loaded;

        let made = Made {
            meshes,
            parcel: world.take_in(parcel)?,
            made_for,
            worn: None,
            is_a_draft,
            is_moulded,
            materials,
            unseen: Duration::ZERO,
        };

        if let Some(before) = self.parts.insert(name, made) {
            before.goes(world);
        }

        self.pieces.retain(|_, (shown, _)| *shown != name);

        Ok(())
    }

    fn lets_go_of_what_is_unseen(&mut self, passed: Duration, world: &mut World) {
        let Some(drawn) = &self.plan.drawn else {
            for (_, made) in std::mem::take(&mut self.parts) {
                made.goes(world);
            }

            return;
        };

        let near: BTreeSet<Name> = self
            .near
            .iter()
            .map(|part| drawn.parts()[*part].name)
            .collect();
        let still_there: BTreeSet<Name> = drawn.parts().iter().map(|part| part.name).collect();

        for (name, made) in &mut self.parts {
            made.unseen = if near.contains(name) {
                Duration::ZERO
            } else {
                made.unseen + passed
            };
        }

        let gone = self.parts.extract_if(.., |name, made| {
            made.unseen >= KEPT_WHILE_UNSEEN || !still_there.contains(name)
        });

        for (_, made) in gone {
            made.goes(world);
        }
    }

    fn shows_its_row(
        &mut self,
        entity: Entity,
        models: &Models,
        shown_as: &ShownAs,
        sights: &[Sight],
        changes: &mut u64,
    ) {
        if self.plan.rows.is_empty() {
            self.chunks.clear();

            return;
        }

        for (number, row) in self.plan.rows.iter().enumerate() {
            let dressed = row.files().each_ref().map(|file| row.row.dressed_as(file));
            let worn = dressed
                .each_ref()
                .map(|model| models.worn_by(model, Guise::Whole));
            let across = worn
                .iter()
                .flatten()
                .filter_map(|held| held.reach(None))
                .map(|[least, most]| f64::from((most - least).length()))
                .reduce(f64::max)
                .unwrap_or(TALLEST_BEFORE_IT_IS_KNOWN);

            let of_this_row = self.plan.chunks.iter().filter(|(of, ..)| *of == number);

            for (_, within, chunk) in of_this_row {
                let key = (number, *within);
                let seen = seen_within(
                    sights,
                    &shown_as.standing,
                    (chunk.middle, chunk.reach + across),
                );

                if seen > across * GOES_FARTHER_OFF {
                    self.chunks.remove(&key);

                    continue;
                }

                if seen > across || self.chunks.contains_key(&key) {
                    continue;
                }

                let mut placings = Vec::new();
                let mut lamps = Vec::new();

                for (which, stood) in row.in_chunk(*within) {
                    let file = row.file_of(stood);
                    let known = row.files().iter().position(|one| one == file);
                    let Some((held, model)) =
                        known.and_then(|known| Some((worn[known]?, &dressed[known])))
                    else {
                        continue;
                    };
                    let stands = stem_stands(&shown_as.standing, stood);
                    let which = which + number * MOST_IN_A_ROW;

                    let own = |whose: u64| {
                        let within = whose & ((1 << BITS_OF_ITS_OWN_PLACINGS) - 1);

                        u64::from(entity.index_u32()) << 32
                            | IS_LAID_ALONG
                            | (which as u64) << BITS_OF_ITS_OWN_PLACINGS
                            | within
                    };

                    placings.extend(
                        held.stood(
                            entity.index_u32(),
                            model,
                            &stands,
                            None,
                            (shown_as.stillness, None, CutOut::default()),
                        )
                        .map(|placing| Placing {
                            whose: own(placing.whose),
                            ..placing
                        }),
                    );
                    lamps.extend(held.lit(model, &stands, None));
                }

                *changes += 1;
                self.chunks.insert(
                    key,
                    Shown {
                        changed: *changes,
                        placings,
                        lamps,
                    },
                );
            }
        }
    }

    fn shows_its_parts(&mut self, entity: Entity, shown_as: &ShownAs, changes: &mut u64) {
        let Some(drawn) = &self.plan.drawn else {
            self.pieces.clear();

            return;
        };
        let near: BTreeSet<usize> = self.near.iter().copied().collect();

        self.pieces.retain(|number, (name, _)| {
            near.contains(number) && drawn.parts()[*number].name == *name
        });

        for number in &self.near {
            let part = &drawn.parts()[*number];

            if self.pieces.contains_key(number) {
                continue;
            }

            let Some(made) = self.parts.get(&part.name) else {
                continue;
            };
            let placings = made
                .meshes_shown()
                .iter()
                .map(|mesh| Placing {
                    whose: u64::from(entity.index_u32()) << 32
                        | IS_LAID_ALONG
                        | IS_A_PART
                        | *number as u64,
                    mesh: *mesh,
                    turned: shown_as.standing.turned,
                    at: shown_as.standing.at + shown_as.standing.turned.as_dmat3() * part.middle,
                    pose: None,
                    stillness: shown_as.stillness,
                })
                .collect();

            *changes += 1;
            self.pieces.insert(
                *number,
                (
                    part.name,
                    Shown {
                        changed: *changes,
                        placings,
                        lamps: Vec::new(),
                    },
                ),
            );
        }
    }

    fn goes(self, world: &mut World) {
        for made in self.parts.into_values() {
            made.goes(world);
        }
    }
}

impl Along {
    pub fn kept_in(
        (library, shipped): (PathBuf, PathBuf),
        roots: Roots,
        watcher: &Watcher,
        wanted: Wanted,
    ) -> Self {
        let (eye, written_again): (Eye, _) = watcher.eye();
        let shipped =
            (shipped != library).then(|| Library::in_folder(shipped).while_it_is(wanted.clone()));

        Self {
            bringer: Arc::new(Bringer {
                library: Library::in_folder(library).while_it_is(wanted.clone()),
                shipped,
                roots,
                eye,
            }),
            wanted,
            held: BTreeMap::new(),
            coming: None,
            planning: None,
            plans_sent: 0,
            changes: 0,
            frames: 0,
            lacks_a_form: false,
            stocks: BTreeMap::new(),
            written_again,
        }
    }

    fn hears_what_was_written_again(&mut self) {
        while let Ok(file) = self.written_again.try_recv() {
            self.stocks.retain(|key, _| key.file != file);
        }
    }

    fn lets_go_of_the_stock_nothing_lays(&mut self, all: &[Stands]) {
        let asked: BTreeSet<&StockKey> = all
            .iter()
            .filter_map(|stands| stands.stock.as_ref())
            .collect();

        self.stocks.retain(|key, _| asked.contains(key));
    }

    pub fn follow(
        &mut self,
        entities: &mut Entities,
        around: (&Models, &Terrains),
        world: &mut World,
        sights: &[Sight],
        passed: Duration,
    ) {
        if let Some(planning) = self.planning.take_if(|planning| planning.is_finished()) {
            self.lays_what_was_planned(planning);
        }

        self.follows(
            entities,
            around,
            world,
            sights,
            (Plans::WhatIsLongOffTheFrame, passed),
        );
    }

    fn follows(
        &mut self,
        entities: &mut Entities,
        (models, terrains): (&Models, &Terrains),
        world: &mut World,
        sights: &[Sight],
        (plans, passed): (Plans, Duration),
    ) {
        if let Some(coming) = self.coming.take_if(|coming| coming.thread.is_finished()) {
            self.arrived(coming, entities, world);
        }

        take_shape_at_once(entities);
        self.hears_what_was_written_again();

        let all = all_asked(entities, &self.stocks);

        self.lets_go_of_what_is_gone(&all, entities, world);
        self.lets_go_of_the_stock_nothing_lays(&all);

        if all.is_empty() {
            self.lacks_a_form = false;

            return;
        }

        self.frames = self.frames.wrapping_add(1);

        let looks_at_the_ground = passed.is_zero()
            || self
                .frames
                .is_multiple_of(FRAMES_BETWEEN_LOOKS_AT_THE_GROUND);
        let lands = if all.iter().any(|stands| stands.asked.is_grounded()) {
            lands_in(entities, terrains)
        } else {
            Vec::new()
        };

        self.lacks_a_form = false;

        let mut needs = Vec::new();

        let mut stocks_asked = BTreeSet::new();

        for stands in all {
            self.is_planned(
                &stands,
                &Grounds::of(&lands, entities),
                looks_at_the_ground,
                (plans, passed),
            );
            self.lacks_a_form |= stands.solid.is_some() && self.is_behind(stands.entity);

            if let Some(key) = stands.stock.as_ref()
                && !self.stocks.contains_key(key)
            {
                self.lacks_a_form |= stands.solid.is_some();

                if stocks_asked.insert(key.clone()) {
                    needs.push((stands.entity, Need::Stock(key.clone())));
                }
            }

            match self.follows_one(&stands, models, world, sights, passed) {
                Ok(need) => needs.extend(need.map(|need| (stands.entity, need))),
                Err(error) => says_it_is_left_out(&Error::Render { source: error }),
            }

            self.is_felt(&stands, entities);
        }

        if self.planning.is_none() {
            self.sends_what_is_behind_to_be_planned(&Grounds::of(&lands, entities));
        }

        if self.coming.is_none() && !needs.is_empty() {
            self.sends_for(as_many_as_go_at_once(needs));
        }
    }

    pub fn follow_until_all_is_here(
        &mut self,
        entities: &mut Entities,
        (models, terrains): (&Models, &Terrains),
        world: &mut World,
        sights: &[Sight],
    ) {
        self.lays_all_that_is_behind(entities, terrains);

        for held in self.held.values_mut() {
            held.since_it_changed = Duration::MAX;
        }

        self.follows(
            entities,
            (models, terrains),
            world,
            sights,
            (Plans::InTheFrame, Duration::ZERO),
        );

        while let Some(coming) = self.coming.take() {
            self.arrived(coming, entities, world);
            self.follows(
                entities,
                (models, terrains),
                world,
                sights,
                (Plans::InTheFrame, Duration::ZERO),
            );
        }
    }

    fn lets_go_of_what_is_gone(
        &mut self,
        all: &[Stands],
        entities: &mut Entities,
        world: &mut World,
    ) {
        for held in self.takes_out_what_is_gone(all, entities) {
            held.goes(world);
        }
    }

    fn takes_out_what_is_gone(&mut self, all: &[Stands], entities: &mut Entities) -> Vec<Held> {
        let stands: BTreeSet<Entity> = all.iter().map(|stands| stands.entity).collect();

        let gone: Vec<(Entity, Held)> = self
            .held
            .extract_if(.., |entity, _| !stands.contains(entity))
            .collect();

        for (entity, _) in &gone {
            let entity = *entity;

            if let Ok(mut entity) = entities.get_entity_mut(entity)
                && !entity.contains::<Row>()
                && !entity.contains::<Profile>()
                && !entity.contains::<Moulding>()
                && !entity.contains::<Block>()
            {
                entity.remove::<LaidForm>();

                if !entity.contains::<Strewn>() {
                    entity.remove::<Thicket>();
                }
            }
        }

        gone.into_iter().map(|(_, held)| held).collect()
    }

    pub fn follow_with_no_picture(&mut self, entities: &mut Entities, terrains: &Terrains) {
        take_shape_at_once(entities);
        self.hears_what_was_written_again();

        let all = all_asked(entities, &self.stocks);

        self.takes_out_what_is_gone(&all, entities);
        self.lets_go_of_the_stock_nothing_lays(&all);

        if all.is_empty() {
            return;
        }

        let lands = lands_in(entities, terrains);
        let is_new = self.brings_the_stock_at_once(&all);
        let all = if is_new {
            all_asked(entities, &self.stocks)
        } else {
            all
        };

        for stands in all {
            self.is_planned(
                &stands,
                &Grounds::of(&lands, entities),
                true,
                (Plans::InTheFrame, Duration::ZERO),
            );
            self.is_cast_unseen(&stands, entities);
            self.is_felt(&stands, entities);
        }
    }

    fn brings_the_stock_at_once(&mut self, all: &[Stands]) -> bool {
        let mut is_new = false;

        for key in all.iter().filter_map(|stands| stands.stock.as_ref()) {
            if self.stocks.contains_key(key) {
                continue;
            }

            let stocked = match self.bringer.stock(key.clone()) {
                Ok(Brought::Stock { stock, .. }) => Stocked::Here(stock),
                Ok(_) => Stocked::Unfit,

                Err(error) => {
                    says_it_is_left_out(&error);

                    Stocked::Unfit
                }
            };

            self.stocks.insert(key.clone(), stocked);
            is_new = true;
        }

        is_new
    }

    fn is_cast_unseen(&mut self, stands: &Stands, entities: &mut Entities) {
        let Some(held) = self.held.get_mut(&stands.entity) else {
            return;
        };

        held.shown_as = Some(ShownAs {
            standing: stands.standing,
            stillness: stands.stillness,
            models: 0,
            materials: 0,
        });

        let Some(cast) = stands.solid.filter(|cast| held.lacks_what_is_felt(*cast)) else {
            return;
        };
        let Some(need) = held.form_needed(cast) else {
            return;
        };

        match self.bringer.brings(need) {
            Ok(brought) => {
                self.takes_what_is_felt(stands.entity, brought, entities);
            }

            Err(error) => says_it_is_left_out(&error),
        }
    }

    fn is_planned(
        &mut self,
        stands: &Stands,
        grounds: &Grounds<'_>,
        looks_at_the_ground: bool,
        (plans, passed): (Plans, Duration),
    ) {
        let Stands {
            entity,
            called,
            asked,
            standing,
            ..
        } = stands;

        let lies_on = || {
            if asked.is_grounded() {
                grounds.between(asked.around(standing))
            } else {
                LiesOn::default()
            }
        };

        let Some(held) = self.held.get_mut(entity) else {
            let wish = Wish {
                asked: asked.clone(),
                standing: *standing,
                lies_on: lies_on(),
            };
            let plan = wish.planned(grounds);

            self.held
                .insert(*entity, Held::of(called.clone(), wish, plan));

            return;
        };

        let newest = held
            .behind
            .as_ref()
            .map_or(&held.laid, |behind| &behind.wish);
        let is_asked_otherwise = newest.asked != *asked;
        let has_moved = asked.is_grounded() && newest.standing != *standing;
        let looks = asked.is_grounded() && looks_at_the_ground;

        let lies_on = (is_asked_otherwise || has_moved || looks).then(lies_on);
        let is_as_it_was = !is_asked_otherwise
            && !has_moved
            && lies_on
                .as_ref()
                .is_none_or(|lies_on| newest.lies_on == *lies_on);

        if is_as_it_was {
            held.since_it_changed = held.since_it_changed.saturating_add(passed);

            return;
        }

        let wish = Wish {
            asked: asked.clone(),
            standing: *standing,
            lies_on: lies_on.unwrap_or_default(),
        };

        if held.behind.is_some() && wish.is_as(&held.laid) {
            held.behind = None;
        } else if plans == Plans::WhatIsLongOffTheFrame && asked.is_long() {
            held.behind = Some(Behind {
                wish,
                sent: held.behind.take().and_then(|behind| behind.sent),
            });
        } else {
            let plan = wish.planned(grounds);

            held.behind = None;
            held.lays(wish, plan);
        }
    }

    fn is_behind(&self, entity: Entity) -> bool {
        self.held
            .get(&entity)
            .is_some_and(|held| held.behind.is_some())
    }

    fn sends_what_is_behind_to_be_planned(&mut self, grounds: &Grounds<'_>) {
        let mut sent = Vec::new();

        for (entity, held) in &mut self.held {
            let Some(behind) = &mut held.behind else {
                continue;
            };
            let Wish {
                asked, standing, ..
            } = &behind.wish;

            self.plans_sent += 1;
            behind.sent = Some(self.plans_sent);
            sent.push(Sent {
                entity: *entity,
                number: self.plans_sent,
                ground: asked
                    .is_grounded()
                    .then(|| grounds.set_aside(asked.around(standing))),
                wish: behind.wish.clone(),
            });
        }

        if sent.is_empty() {
            return;
        }

        match planned_off_the_frame(sent) {
            Ok(planning) => self.planning = Some(planning),

            Err(error) => {
                says_it_is_left_out(&error);
                self.plans_at_once_what_is_behind(grounds);
            }
        }
    }

    fn lays_what_was_planned(&mut self, planning: Planning) {
        for planned in planning
            .join()
            .unwrap_or_else(|why| panic::resume_unwind(why))
        {
            let Some(held) = self.held.get_mut(&planned.entity) else {
                continue;
            };
            let Some(behind) = held
                .behind
                .take_if(|behind| behind.sent == Some(planned.number))
            else {
                continue;
            };

            if !behind.wish.is_as(&planned.wish) {
                held.behind = Some(Behind {
                    sent: None,
                    ..behind
                });
            }

            held.lays(planned.wish, planned.plan);
        }
    }

    fn lays_all_that_is_behind(&mut self, entities: &mut Entities, terrains: &Terrains) {
        if let Some(planning) = self.planning.take() {
            self.lays_what_was_planned(planning);
        }

        if self.held.values().any(|held| held.behind.is_some()) {
            let lands = lands_in(entities, terrains);

            self.plans_at_once_what_is_behind(&Grounds::of(&lands, entities));
        }
    }

    fn plans_at_once_what_is_behind(&mut self, grounds: &Grounds<'_>) {
        for held in self.held.values_mut() {
            if let Some(Behind { wish, .. }) = held.behind.take() {
                let plan = wish.planned(grounds);

                held.lays(wish, plan);
            }
        }
    }

    fn follows_one(
        &mut self,
        stands: &Stands,
        models: &Models,
        world: &mut World,
        sights: &[Sight],
        passed: Duration,
    ) -> laurus_render::Result<Option<Need>> {
        let Some(held) = self.held.get_mut(&stands.entity) else {
            return Ok(None);
        };
        let materials: &Materials = models.materials();

        let clothing = held.clothing(models);

        let shown_as = ShownAs {
            standing: stands.standing,
            stillness: stands.stillness,
            models: models.changes(),
            materials: materials.changes(),
        };

        held.finds_what_is_near(&stands.standing, sights);

        if held.since_it_changed.is_zero() && !passed.is_zero() {
            held.drafts_what_changed(&clothing, world)?;
        }

        let is_shown_otherwise = held.shown_as != Some(shown_as);

        for made in held.parts.values_mut() {
            let lent = &clothing.of(made.is_moulded).lent;
            let is_dressed_otherwise = held.shown_as.is_none_or(|before| {
                before.materials != shown_as.materials || before.models != shown_as.models
            }) || made.worn.is_none() && !lent.is_empty();

            if is_dressed_otherwise {
                made.is_dressed(lent, world)?;
            }
        }

        if is_shown_otherwise {
            held.chunks.clear();
            held.pieces.clear();
            held.shown_as = Some(shown_as);
        }

        held.shows_its_row(stands.entity, models, &shown_as, sights, &mut self.changes);
        held.shows_its_parts(stands.entity, &shown_as, &mut self.changes);
        held.lets_go_of_what_is_unseen(passed, world);

        if let Some(cast) = stands.solid
            && held.lacks_what_is_felt(cast)
        {
            self.lacks_a_form = true;

            if held.is_calm()
                && let Some(need) = held.form_needed(cast)
            {
                return Ok(Some(need));
            }
        }

        if !held.is_calm() {
            return Ok(None);
        }

        let Some(drawn) = &held.plan.drawn else {
            return Ok(None);
        };
        let wanted: Vec<WantedPart> = held
            .lacking(&clothing)
            .into_iter()
            .take(BROUGHT_AT_ONCE)
            .map(|part| WantedPart {
                drawn: Arc::clone(drawn),
                part,
                made_for: clothing.of(drawn.parts()[part].is_moulded).made_for.clone(),
                loader: world.loader(),
            })
            .collect();

        Ok((!wanted.is_empty()).then_some(Need::Parts(wanted)))
    }

    fn is_felt(&self, stands: &Stands, entities: &mut Entities) {
        let Some(held) = self.held.get(&stands.entity) else {
            return;
        };
        let Ok(mut entity) = entities.get_entity_mut(stands.entity) else {
            return;
        };

        if let Some(grows) = &held.plan.grows
            && !entity.contains::<Strewn>()
        {
            if !entity
                .get::<Thicket>()
                .is_some_and(|thicket| thicket.is_of(grows))
            {
                entity.insert(Thicket(Arc::clone(grows)));
            }
        } else if entity.contains::<Thicket>() && !entity.contains::<Strewn>() {
            entity.remove::<Thicket>();
        }

        if stands.is_a_block {
            return;
        }

        let is_laid = entity
            .get::<LaidForm>()
            .is_some_and(|LaidForm(form)| form.is_some());
        let whole = held
            .felt
            .as_ref()
            .filter(|_| held.plan.drawn.is_some())
            .and_then(|felt| felt.whole.as_ref());

        if whole.is_some() != is_laid {
            entity.insert(LaidForm(whole.cloned()));
        }
    }

    fn sends_for(&mut self, needs: Vec<(Entity, Need)>) {
        let bringer = Arc::clone(&self.bringer);
        let waited = needs
            .iter()
            .map(|(entity, need)| (*entity, Waited::of(need)))
            .collect();

        let sent = Builder::new()
            .name(BRINGS_WHAT_IS_LAID.to_owned())
            .spawn(move || {
                SOON.do_it(|| {
                    let _brings = span("bring what is laid along a curve");

                    needs
                        .into_par_iter()
                        .map(|(_, need)| bringer.brings(need))
                        .collect()
                })
            })
            .map_err(|source| Error::NoThreadToReadOn { source });

        match sent {
            Ok(thread) => {
                self.coming = Some(Coming { thread, waited });
            }

            Err(error) => {
                says_it_is_left_out(&error);

                for (entity, waited) in waited {
                    self.gives_up(entity, waited);
                }
            }
        }
    }

    fn gives_up(&mut self, entity: Entity, waited: Waited) {
        if let Waited::Stock(key) = waited {
            self.stocks.insert(key, Stocked::Unfit);

            return;
        }

        let Some(held) = self.held.get_mut(&entity) else {
            return;
        };

        match waited {
            Waited::Parts(names) => held.given_up.extend(names),
            Waited::Stock(_) => {}

            Waited::Form { drawn, cast } => {
                held.felt = Some(Felt {
                    drawn,
                    cast,
                    parts: BTreeMap::new(),
                    whole: None,
                });
            }
        }
    }

    fn arrived(&mut self, coming: Coming, entities: &mut Entities, world: &mut World) {
        let Coming { thread, waited } = coming;
        let brought = thread
            .join()
            .unwrap_or_else(|why| panic::resume_unwind(why));

        for ((entity, waited), brought) in waited.into_iter().zip(brought) {
            let taken_in = brought.and_then(|brought| match brought {
                Brought::Stock { key, stock } => {
                    self.stocks.insert(key, Stocked::Here(stock));

                    Ok(())
                }

                brought => self.takes_in(entity, brought, entities, world),
            });

            if let Err(error) = taken_in {
                says_it_is_left_out(&error);
                self.gives_up(entity, waited);
            }
        }
    }

    fn takes_in(
        &mut self,
        entity: Entity,
        brought: Brought,
        entities: &mut Entities,
        world: &mut World,
    ) -> Result<()> {
        let parts = self.takes_what_is_felt(entity, brought, entities);
        let Some(held) = self.held.get_mut(&entity) else {
            return Ok(());
        };

        for part in parts {
            held.takes(part, false, world)
                .map_err(|source| Error::Render { source })?;
        }

        Ok(())
    }

    fn takes_what_is_felt(
        &mut self,
        entity: Entity,
        brought: Brought,
        entities: &mut Entities,
    ) -> Vec<Loaded> {
        let (drawn, cast, felt, form) = match brought {
            Brought::Parts(parts) => return parts,
            Brought::Stock { .. } => return Vec::new(),

            Brought::Form {
                drawn,
                cast,
                felt,
                form,
            } => (drawn, cast, felt, form),
        };

        if let Some(held) = self.held.get_mut(&entity) {
            held.felt = Some(Felt {
                drawn,
                cast,
                parts: felt,
                whole: Some(form.clone()),
            });

            if let Ok(mut entity) = entities.get_entity_mut(entity) {
                entity.insert(LaidForm(Some(form)));
            }
        }

        Vec::new()
    }

    pub const fn lacks_a_form(&self) -> bool {
        self.lacks_a_form
    }

    pub fn shown(&self) -> impl Iterator<Item = ((Entity, u64), &Shown)> {
        self.held.iter().flat_map(|(entity, held)| {
            let chunks = held
                .chunks
                .iter()
                .map(|((row, number), shown)| (((*row as u64) << 24) | *number as u64, shown));
            let pieces = held
                .pieces
                .iter()
                .map(|(number, (_, shown))| (*number as u64 | IS_A_PART, shown));

            chunks
                .chain(pieces)
                .map(|(number, shown)| ((*entity, number), shown))
        })
    }

    pub fn reach_of(&self, entity: Entity) -> Option<[Vec3; 2]> {
        let around = self.held.get(&entity)?.plan.around?;

        Some(around.map(|corner| corner.as_vec3()))
    }
}

fn says_it_is_left_out(error: &Error) {
    tracing::error!(
        error = error as &dyn std::error::Error,
        "what is laid along a curve is left as it was"
    );
}

impl Drop for Along {
    fn drop(&mut self) {
        self.wanted.give_up();

        if let Some(planning) = self.planning.take() {
            planning.join().ok();
        }

        if let Some(coming) = self.coming.take() {
            coming.thread.join().ok();
        }
    }
}

#[cfg(test)]
mod tests;
