use std::{
    collections::{BTreeMap, BTreeSet},
    iter,
};

use bevy_ecs::{
    entity::Entity,
    query::{With, Without},
    world::World as Entities,
};
use glam::{DQuat, DVec3, Mat3, Vec3};
use laurus_physics::{Blowing, Plane};
use laurus_render::{MeshId, OutfitId, ParcelId, Placing, Pose, Stillness, World};
use laurus_scene::{Clock, Standing};

use super::{
    Cable,
    leaning::{leans, pulls_toward},
    slung::{Hangs, Slung},
    spans::{Span, spans_of},
    tube::{PARTS_OF_A_PICTURE, Rings, Round, SEGMENTS, sides_of, times_as_told},
};
use crate::{
    along::{IS_A_PART, IS_LAID_ALONG, Shown, plainly},
    cloths::Blows,
    error::Error,
    game::STEP,
    materials::Materials,
    models::dressed::MadeFor,
    regions::Afar,
    shelter::ShelteredAlong,
    terrains::Sight,
};

const IS_OF_A_CABLE: u64 = 1 << 29;
const BITS_OF_A_PIECE: u32 = 12;
const MOST_PIECES: f64 = 1024.0;
const LONGEST_PIECE: f64 = 24.0;
const RINGS_FOR_A_STRAND: usize = 2;
const TURNS_A_RING_AT_MOST: f64 = 0.06;
const FEWEST_SEGMENTS_OF_ONE_THAT_HANGS: u16 = 16;
const PIXELS_IT_IS_DRAWN_WIDE_AT_LEAST: f64 = 0.5;
const PIXELS_IT_BEGINS_TO_GO_AT: f64 = 1.0 / 16.0;
const PIXELS_IT_IS_GONE_AT: f64 = 1.0 / 64.0;
const SHARE_ITS_WIDTH_MAY_BE_OFF_BY: f32 = 0.05;
const PIXELS_IT_LEANS_UNSEEN: f64 = 1.0 / 16.0;

type Look = (Round, String);

struct Worn {
    outfit: OutfitId,
    mesh: MeshId,
}

struct Tube {
    mesh: MeshId,
    parcel: ParcelId,
    made_for: MadeFor,
    worn: Option<Worn>,
    is_shown: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Asked {
    span: Span,
    round: f32,
    slung: Option<u64>,
    pieces: usize,
    segments: u16,
    raised: f64,
}

struct Drawn {
    asked: Asked,
    at: Vec<DVec3>,
    wide: Vec<f32>,
    leant: Option<DVec3>,
    look: Look,
    mesh: Option<MeshId>,
    poses: Vec<(DVec3, Pose)>,
    shown: Vec<Shown>,
}

#[derive(Default)]
pub struct Cables {
    tubes: BTreeMap<Look, Tube>,
    held: BTreeMap<Entity, Vec<Drawn>>,
    dressed_as_of: u64,
    changes: u64,
}

struct Looked<'a> {
    sights: &'a [Sight],
    blowing: Blowing,
    plane: Option<Plane>,
}

fn blown_as_shown(entities: &Entities) -> Blowing {
    let share = f64::from(entities.resource::<Clock>().share_of_a_step);

    entities
        .resource::<Blows>()
        .blowing()
        .goes_on((share - 1.0) * STEP.as_secs_f64())
}

fn eased_between(from: f64, to: f64, at: f64) -> f64 {
    let share = ((at - from) / (to - from)).clamp(0.0, 1.0);

    share * share * (3.0 - 2.0 * share)
}

fn through(points: &[Vec3], about: DVec3, share: f64) -> DVec3 {
    let last = points.len() - 1;
    let along = share * last as f64;

    let first = (along as usize).min(last.saturating_sub(1));
    let within = (along - first as f64) as f32;

    let around = [first.saturating_sub(1), first, first + 1, first + 2]
        .map(|corner| points[corner.min(last)]);

    about + smoothly_between(around, within).as_dvec3()
}

fn smoothly_between([before, from, to, after]: [Vec3; 4], share: f32) -> Vec3 {
    let squared = share * share;
    let cubed = squared * share;

    (from * 2.0
        + (to - before) * share
        + (before * 2.0 - from * 5.0 + to * 4.0 - after) * squared
        + (from * 3.0 - before - to * 3.0 + after) * cubed)
        * 0.5
}

fn fewest_that_do(wanted: usize) -> u16 {
    SEGMENTS
        .into_iter()
        .find(|segments| usize::from(*segments) >= wanted)
        .unwrap_or(SEGMENTS[SEGMENTS.len() - 1])
}

fn begins_along(span: &Span, cable: &Cable) -> u8 {
    let metres = span.of_the_link[0] * span.metres_of_its_link();
    let pictures = metres / f64::from(cable.covers);

    ((pictures.fract() * f64::from(PARTS_OF_A_PICTURE)).round() as u8) % PARTS_OF_A_PICTURE
}

fn divided(span: &Span, slung: Option<&Hangs>, before: Option<&Asked>) -> (usize, u16) {
    let hangs = span.hangs();
    let most = usize::from(SEGMENTS[SEGMENTS.len() - 1]);
    let by_length = (hangs.metres() / LONGEST_PIECE)
        .ceil()
        .clamp(1.0, MOST_PIECES) as usize;

    if let Some(slung) = slung {
        let rings = (slung.at.len() - 1) * RINGS_FOR_A_STRAND;
        let pieces = by_length.max(rings.div_ceil(most));

        return (pieces, fewest_that_do(rings.div_ceil(pieces)));
    }

    let rings = (hangs.turns_by() / TURNS_A_RING_AT_MOST) as usize;
    let segments = fewest_that_do(rings.div_ceil(by_length)).max(FEWEST_SEGMENTS_OF_ONE_THAT_HANGS);

    match before {
        Some(before)
            if before.slung.is_none()
                && before.span.is_held_as(span)
                && before.pieces == by_length =>
        {
            (by_length, segments.max(before.segments))
        }

        _ => (by_length, segments),
    }
}

impl Asked {
    fn stations(&self, slung: Option<&Hangs>) -> Vec<DVec3> {
        let last = self.pieces * usize::from(self.segments);
        let share = |ring: usize| ring as f64 / last as f64;
        let raised = |at: DVec3| at + DVec3::Z * self.raised;

        match slung {
            Some(hangs) => (0..=last)
                .map(|ring| raised(through(&hangs.at, hangs.about, share(ring))))
                .collect(),

            None => {
                let hangs = self.span.hangs();

                (0..=last)
                    .map(|ring| raised(hangs.at(share(ring))))
                    .collect()
            }
        }
    }

    fn look(&self, cable: &Cable) -> Look {
        let metres = f64::from(self.span.metres as f32 / cable.covers) / self.pieces as f64;

        (
            Round {
                segments: self.segments,
                sides: sides_of(self.round * 2.0),
                times_along: times_as_told(metres),
                times_round: times_as_told(f64::from(cable.times_round())),
                begins: begins_along(&self.span, cable),
            },
            cable.material.clone(),
        )
    }
}

impl Looked<'_> {
    fn pixel_at(&self, at: DVec3) -> f64 {
        self.sights
            .iter()
            .map(|sight| sight.at.distance(at) * f64::from(sight.angle_of_a_pixel))
            .fold(f64::INFINITY, f64::min)
    }

    fn wide_at(&self, at: DVec3, round: f32) -> f32 {
        let pixel = self.pixel_at(at);
        let thick = f64::from(round) * 2.0;

        if !pixel.is_finite() || thick >= pixel * PIXELS_IT_IS_DRAWN_WIDE_AT_LEAST {
            return round;
        }

        let is_left = eased_between(
            PIXELS_IT_IS_GONE_AT,
            PIXELS_IT_BEGINS_TO_GO_AT,
            thick / pixel,
        );

        (pixel * PIXELS_IT_IS_DRAWN_WIDE_AT_LEAST * 0.5 * is_left) as f32
    }

    fn pulled(
        &self,
        cable: &Cable,
        scale: f32,
        (span, share_of_the_wind): (&Span, f64),
    ) -> Option<DVec3> {
        if self.plane.is_some_and(Plane::is_seen_from_above) {
            return None;
        }

        let middle = span.hangs().at(0.5);
        let sags = span
            .from
            .zip(span.to)
            .map_or(span.metres * 0.5, |(from, to)| {
                middle.distance(from.at.midpoint(to.at))
            });

        let reaching = Blowing {
            velocity: self.blowing.velocity * share_of_the_wind,
            ..self.blowing
        };

        Some(pulls_toward(&reaching, middle, &cable.wears(scale), sags))
    }
}

impl Tube {
    fn made(
        (round, _): &Look,
        made_for: MadeFor,
        world: &mut World,
    ) -> laurus_render::Result<Self> {
        let mut loader = world.loader();

        let material = plainly(&mut loader, &made_for)?;
        let mesh = round.laid(&mut loader, material)?;

        let parcel = loader.parcel()?;

        Ok(Self {
            mesh,
            parcel: world.take_in(parcel)?,
            made_for,
            worn: None,
            is_shown: true,
        })
    }

    fn is_dressed(
        &mut self,
        worn: Option<&crate::materials::Worn>,
        world: &mut World,
    ) -> laurus_render::Result<()> {
        if let Some(before) = self.worn.take() {
            world.takes_off(before.outfit);
        }

        if let Some(worn) = worn {
            let fitted = world.puts_on_what_is_lent(self.parcel, &[(0, worn.lent)])?;

            self.worn = Some(Worn {
                outfit: fitted.id,
                mesh: fitted.instead.get(&self.mesh).copied().unwrap_or(self.mesh),
            });
        }

        Ok(())
    }

    fn mesh_shown(&self) -> MeshId {
        self.worn.as_ref().map_or(self.mesh, |worn| worn.mesh)
    }

    fn goes(self, world: &mut World) {
        if let Some(worn) = self.worn {
            world.takes_off(worn.outfit);
        }

        world.let_go(self.parcel);
    }
}

impl Drawn {
    fn anew(asked: Asked, look: Look) -> Self {
        Self {
            asked,
            at: Vec::new(),
            wide: Vec::new(),
            leant: None,
            look,
            mesh: None,
            poses: Vec::new(),
            shown: Vec::new(),
        }
    }

    fn is_posed(&mut self, slung: Option<&Hangs>, looked: &Looked<'_>, from: Vec3) -> bool {
        let is_bent_anew = self.at.is_empty();

        if is_bent_anew {
            self.at = self.asked.stations(slung);
        }

        let wide: Vec<f32> = self
            .at
            .iter()
            .map(|at| looked.wide_at(*at, self.asked.round))
            .collect();
        let is_as_wide = wide.len() == self.wide.len()
            && wide
                .iter()
                .zip(&self.wide)
                .all(|(now, was)| (now - was).abs() <= was.abs() * SHARE_ITS_WIDTH_MAY_BE_OFF_BY);

        if !is_bent_anew && is_as_wide {
            return false;
        }

        self.wide = wide;

        let rings = Rings {
            at: &self.at,
            wide: &self.wide,
        };
        let frames = rings.frames(from);
        let segments = usize::from(self.asked.segments);

        self.poses = (0..self.asked.pieces)
            .map(|piece| {
                let first = piece * segments;
                let last = first + segments;

                let about = self.at[first].midpoint(self.at[last]);

                (about, rings.posed(&frames, first..last + 1, about))
            })
            .collect();

        true
    }

    fn leans_otherwise(&mut self, pulled: Option<DVec3>, looked: &Looked<'_>) -> bool {
        let Some(pulled) = pulled else {
            return self.leant.take().is_some();
        };
        let pulled = pulled.normalize_or(DVec3::NEG_Y);

        if let Some(leant) = self.leant {
            let hangs = self.asked.span.hangs();
            let middle = hangs.at(0.5);

            let span = &self.asked.span;
            let arm = span.from.zip(span.to).map_or(hangs.metres(), |(from, to)| {
                middle.distance(from.at.midpoint(to.at))
            });

            if pulled.distance(leant) * arm < looked.pixel_at(middle) * PIXELS_IT_LEANS_UNSEEN {
                return false;
            }
        }

        self.leant = Some(pulled);

        true
    }

    fn stands(&mut self, (entity, span): (Entity, usize), mesh: MeshId, changes: &mut u64) {
        let Asked { span: asked, .. } = &self.asked;
        let from = asked.pivot() + DVec3::Z * self.asked.raised;
        let turned = self.leant.map_or(DQuat::IDENTITY, |pulled| {
            leans(
                asked.from.zip(asked.to).map(|(from, to)| to.at - from.at),
                pulled,
            )
        });

        *changes += 1;
        self.shown = self
            .poses
            .iter()
            .enumerate()
            .map(|(piece, (about, pose))| {
                let placing = Placing {
                    whose: u64::from(entity.index_u32()) << 32
                        | IS_LAID_ALONG
                        | IS_A_PART
                        | IS_OF_A_CABLE
                        | (span as u64) << BITS_OF_A_PIECE
                        | piece as u64,
                    mesh,
                    turned: Mat3::from_quat(turned.as_quat()),
                    at: from + turned * (*about - from),
                    pose: Some(pose.clone()),
                    stillness: Stillness::Moves,
                };

                Shown {
                    changed: *changes,
                    placings: self
                        .is_wide_somewhere(piece)
                        .then_some(placing)
                        .into_iter()
                        .collect(),
                    lamps: Vec::new(),
                }
            })
            .collect();
    }

    fn is_wide_somewhere(&self, piece: usize) -> bool {
        let segments = usize::from(self.asked.segments);

        self.wide[piece * segments..=(piece + 1) * segments]
            .iter()
            .any(|wide| *wide > 0.0)
    }
}

impl Cables {
    pub fn follow(
        &mut self,
        entities: &mut Entities,
        materials: &Materials,
        world: &mut World,
        sights: &[Sight],
    ) {
        let mut all =
            entities.query_filtered::<Entity, (With<Cable>, With<Standing>, Without<Afar>)>();

        let all: BTreeSet<Entity> = all.iter(entities).collect();

        self.held.retain(|entity, _| all.contains(entity));

        for tube in self.tubes.values_mut() {
            tube.is_shown = false;
        }

        let looked = Looked {
            sights,
            blowing: blown_as_shown(entities),
            plane: Plane::of_the_world(entities),
        };
        let is_dressed_otherwise = self.dressed_as_of != materials.changes();

        self.dressed_as_of = materials.changes();

        for entity in all {
            if let Err(source) = self.follows_one(
                (entities, entity),
                materials,
                world,
                (&looked, is_dressed_otherwise),
            ) {
                tracing::error!(
                    error = &Error::Render { source } as &dyn std::error::Error,
                    "a cable is left as it was"
                );
            }
        }

        for (_, gone) in self.tubes.extract_if(.., |_, tube| !tube.is_shown) {
            gone.goes(world);
        }
    }

    fn follows_one(
        &mut self,
        (entities, entity): (&Entities, Entity),
        materials: &Materials,
        world: &mut World,
        (looked, is_dressed_otherwise): (&Looked<'_>, bool),
    ) -> laurus_render::Result<()> {
        let stands = |entity: Entity| {
            entities
                .get::<Standing>(entity)
                .copied()
                .unwrap_or_default()
        };
        let Some(cable) = entities.get::<Cable>(entity) else {
            return Ok(());
        };

        let own = stands(entity);
        let slung = entities.get::<Slung>(entity);
        let along = entities.get::<ShelteredAlong>(entity);
        let before = self.held.remove(&entity).unwrap_or_default();

        let mut before: Vec<Option<Drawn>> = before.into_iter().map(Some).collect();
        let mut held = Vec::new();

        for (number, mut span) in spans_of(entities, entity, stands).into_iter().enumerate() {
            let slung = slung
                .and_then(|slung| slung.shown(number))
                .filter(|hangs| hangs.at.len() > 1);
            let pulled = slung
                .is_none()
                .then(|| {
                    let share = along.map_or(1.0, |along| along.share_of_the_wind(number));

                    looked.pulled(cable, own.scale(), (&span, share))
                })
                .flatten();

            let pulled = if looked.plane.is_some() {
                span.falls = pulled
                    .and_then(|pulled| pulled.with_z(0.0).try_normalize())
                    .unwrap_or(span.falls);

                None
            } else {
                pulled
            };
            let was = before.get_mut(number).and_then(Option::take);
            let (pieces, segments) = divided(&span, slung, was.as_ref().map(|was| &was.asked));

            let asked = Asked {
                span,
                round: cable.metres_thick(own.scale()) * 0.5,
                slung: slung.map(|hangs| hangs.changed),
                pieces,
                segments,
                raised: if looked.plane.is_some() {
                    own.at.z
                } else {
                    0.0
                },
            };
            let look = asked.look(cable);

            let mut drawn = match was {
                Some(was) if was.asked == asked && was.look == look => was,
                Some(was) => Drawn {
                    leant: was.leant.filter(|_| pulled.is_some()),
                    ..Drawn::anew(asked, look)
                },
                None => Drawn::anew(asked, look),
            };

            let is_posed = drawn.is_posed(slung, looked, own.turned * Vec3::NEG_Y);
            let leans_otherwise = drawn.leans_otherwise(pulled, looked);
            let mesh = self.tube(&drawn.look, materials, world, is_dressed_otherwise)?;
            let wears_another = drawn.mesh.replace(mesh) != Some(mesh);

            if is_posed || leans_otherwise || is_dressed_otherwise || wears_another {
                drawn.stands((entity, number), mesh, &mut self.changes);
            }

            held.push(drawn);
        }

        self.held.insert(entity, held);

        Ok(())
    }

    fn tube(
        &mut self,
        look: &Look,
        materials: &Materials,
        world: &mut World,
        is_dressed_otherwise: bool,
    ) -> laurus_render::Result<MeshId> {
        let worn = materials.worn(&look.1);
        let made_for = MadeFor::all_of_one(worn.as_ref());

        let is_worn_anew = |tube: &Tube| is_dressed_otherwise || !tube.made_for.does_for(&made_for);

        let mut tube = match self.tubes.remove(look) {
            Some(tube) if !is_worn_anew(&tube) => {
                let mesh = tube.mesh_shown();

                self.tubes.insert(
                    look.clone(),
                    Tube {
                        is_shown: true,
                        ..tube
                    },
                );

                return Ok(mesh);
            }

            Some(tube) if tube.made_for.does_for(&made_for) => tube,

            before => {
                if let Some(before) = before {
                    before.goes(world);
                }

                Tube::made(look, made_for, world)?
            }
        };

        let dressed = tube.is_dressed(worn.as_ref(), world);
        let mesh = tube.mesh_shown();

        tube.is_shown = true;
        self.tubes.insert(look.clone(), tube);

        dressed.map(|()| mesh)
    }

    pub fn shown(&self) -> impl Iterator<Item = ((Entity, u64), &Shown)> {
        self.held.iter().flat_map(|(entity, spans)| {
            let pieces = spans.iter().enumerate().flat_map(|(span, drawn)| {
                let number = move |piece: usize| (span as u64) << BITS_OF_A_PIECE | piece as u64;

                drawn
                    .shown
                    .iter()
                    .enumerate()
                    .map(move |(piece, shown)| (number(piece), shown))
            });

            pieces.map(|(number, shown)| ((*entity, number | IS_OF_A_CABLE | IS_A_PART), shown))
        })
    }

    pub fn reach_of(&self, entity: Entity, standing: &Standing) -> Option<[Vec3; 2]> {
        let from_the_cable = standing.turned.inverse();

        self.held
            .get(&entity)?
            .iter()
            .flat_map(|drawn| drawn.at.iter().zip(iter::repeat(drawn.asked.round)))
            .map(|(at, round)| {
                let within = from_the_cable * (*at - standing.at).as_vec3();

                [within - round, within + round]
            })
            .reduce(|[least, most], [low, high]| [least.min(low), most.max(high)])
    }
}
