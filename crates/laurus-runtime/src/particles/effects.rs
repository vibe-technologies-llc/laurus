use std::{collections::BTreeMap, mem, sync::Arc};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    hierarchy::{ChildOf, Children},
    query::{With, Without},
    resource::Resource,
    system::{Commands, Query, Res, SystemParam},
    world::World as Entities,
};
use glam::DVec3;
use laurus_render::{Emitter, Pages};
use laurus_scene::{
    Effect, Flat, Id, Place, Standing, Value as Holds, Weather, Whole, Wind,
    effect::{Given, Others},
    nodes::Nodes,
    truly_standing,
};

use crate::{
    game::STEP,
    motion::{COLOUR, NUMBER, Value},
    particles::{
        TriedOut, blowing, stands,
        told::{Played, Told},
        trail::{LetsGo, Stands, Trail},
    },
    regions::Afar,
};

#[derive(Debug, PartialEq)]
pub struct KnownEffect {
    pub nodes: Nodes,
    pub others: Others,
    pub is_a_draft: bool,
}

#[derive(Debug, Default, Resource)]
pub struct KnownEffects(pub BTreeMap<String, Arc<KnownEffect>>);

#[derive(Component)]
pub struct Playing {
    file: String,
    of: Arc<KnownEffect>,
    given: Given,
    told: Told,
    trails: BTreeMap<Id, Trail>,
}

#[derive(SystemParam)]
pub struct Around<'w, 's> {
    known: Res<'w, KnownEffects>,
    winds: Query<'w, 's, (&'static Wind, Option<&'static Weather>), With<Whole>>,
    values: Query<'w, 's, &'static Value>,
}

type Upward = (Option<&'static Place>, Option<&'static ChildOf>);
type Plays<'a> = (&'a Effect, &'a Standing, Option<&'a Children>);
type Unbegun = (Without<Playing>, Without<Afar>);

impl Around<'_, '_> {
    fn given_to(&self, children: Option<&Children>) -> Given {
        children
            .into_iter()
            .flat_map(|children| children.iter())
            .filter_map(|child| self.values.get(*child).ok())
            .map(|value| {
                let holds = match value.is.as_str() {
                    NUMBER => Holds::Number(f64::from(value.number)),
                    COLOUR => Holds::Three(value.colour.map(f64::from)),
                    _ => Holds::Flag(value.set),
                };

                (value.name.clone(), holds)
            })
            .collect()
    }
}

pub fn an_effect_waits_to_begin(world: &mut Entities) -> bool {
    let mut waiting = world.query_filtered::<&Effect, Unbegun>();
    let known = &world.resource::<KnownEffects>().0;

    waiting
        .iter(world)
        .any(|effect| known.contains_key(&effect.file))
}

fn told(file: &str, of: &KnownEffect, given: &Given) -> Option<Told> {
    match of.nodes.flows(file, given, &of.others) {
        Ok(flows) => Some(Told::of(flows)),

        Err(fault) if of.is_a_draft => {
            tracing::debug!(%fault, file, "an effect that is not saved yet does not play");

            None
        }

        Err(fault) => {
            tracing::warn!(%fault, file, "an effect does not play");

            None
        }
    }
}

impl Playing {
    fn begun(
        effect: &Effect,
        of: &Arc<KnownEffect>,
        given: Given,
        (stands, wind): (Stands, DVec3),
    ) -> Self {
        let mut playing = Self {
            file: effect.file.clone(),
            of: Arc::clone(of),
            told: told(&effect.file, of, &given).unwrap_or_else(|| Told::of(Vec::new())),
            given,
            trails: BTreeMap::new(),
        };

        playing.lays_trails(effect, stands, wind);
        playing
    }

    fn lays_trails(&mut self, effect: &Effect, stands: Stands, wind: DVec3) {
        let mut before = mem::take(&mut self.trails);

        self.trails = self
            .told
            .flows
            .iter()
            .enumerate()
            .map(|(at, flow)| {
                let trail = before.remove(&flow.id).unwrap_or_else(|| {
                    let lets = self.told.lets_go(at, effect.plays, effect.let_go);

                    Trail::begun(&lets, stands, wind)
                });

                (flow.id.clone(), trail)
            })
            .collect();
    }

    fn keeps_up(
        &mut self,
        effect: &Effect,
        of: Option<&Arc<KnownEffect>>,
        given: Given,
        (stands, wind): (Stands, DVec3),
    ) {
        let is_another = effect.file != self.file;

        if is_another {
            self.trails.clear();
            self.told = Told::of(Vec::new());
        }

        let Some(of) = of else {
            return;
        };

        if !is_another && Arc::ptr_eq(of, &self.of) && given == self.given {
            return;
        }

        self.of = Arc::clone(of);
        self.given = given;
        self.file.clone_from(&effect.file);

        if let Some(told) = told(&self.file, &self.of, &self.given) {
            self.told = told;
            self.lays_trails(effect, stands, wind);
        }
    }

    fn each_trail(&mut self, effect: &Effect, mut does: impl FnMut(&mut Trail, &LetsGo)) {
        for (at, flow) in self.told.flows.iter().enumerate() {
            if let Some(trail) = self.trails.get_mut(&flow.id) {
                does(trail, &self.told.lets_go(at, effect.plays, effect.let_go));
            }
        }
    }

    pub fn emitters(
        &self,
        played: Played,
        share_of: impl Fn(&Trail) -> f64,
        gone_by: DVec3,
        pages_of: &impl Fn(&str, [u32; 2]) -> Option<Pages>,
    ) -> Vec<Emitter> {
        let knots = |id: &Id| {
            let mut shown = self
                .trails
                .get(id)
                .map(|trail| trail.shown(share_of(trail)))
                .unwrap_or_default();

            for knot in &mut shown {
                knot.at += gone_by;
            }

            shown
        };

        self.told.emitters(played, knots, |flow| {
            pages_of(&flow.drawn.picture, [flow.drawn.columns, flow.drawn.rows])
        })
    }
}

pub fn effects_go_on(
    around: Around<'_, '_>,
    upward: Query<'_, '_, Upward>,
    mut playing: Query<'_, '_, (Entity, &Effect, Option<&Children>, &mut Playing), Without<Afar>>,
) {
    if playing.is_empty() {
        return;
    }

    let wind = blowing(&around.winds);

    for (entity, effect, children, mut playing) in &mut playing {
        let stands = stands(&truly_standing(
            entity,
            |entity| upward.get(entity).ok()?.0.cloned(),
            |entity| Some(upward.get(entity).ok()?.1?.parent()),
        ));
        let known = around.known.0.get(&effect.file);

        playing.keeps_up(effect, known, around.given_to(children), (stands, wind));
        playing.each_trail(effect, |trail, lets| {
            trail.goes_on(lets, stands, wind, STEP);
        });
    }
}

pub fn effects_begin(
    around: Around<'_, '_>,
    flat: Query<'_, '_, (), (With<Flat>, With<Whole>)>,
    new: Query<'_, '_, (Entity, &Effect, &Standing, Option<&Children>), Unbegun>,
    mut commands: Commands<'_, '_>,
) {
    if new.is_empty() {
        return;
    }

    let wind = blowing(&around.winds);

    for (entity, effect, standing, children) in &new {
        let Some(of) = around.known.0.get(&effect.file) else {
            continue;
        };

        let given = around.given_to(children);
        let playing = Playing::begun(effect, of, given, (stands(standing), wind));

        if playing.told.flows.iter().any(|flow| flow.struck.is_some()) && !flat.is_empty() {
            tracing::warn!(
                file = effect.file,
                "the particles of an effect pass through everything in a flat scene, whatever they are to do where they strike"
            );
        }

        commands.entity(entity).insert(playing);
    }
}

pub fn effects_hold_still(
    around: Around<'_, '_>,
    tried: Res<'_, TriedOut>,
    mut playing: Query<'_, '_, (Entity, Plays<'_>, &mut Playing), Without<Afar>>,
) {
    let wind = blowing(&around.winds);

    for (entity, (effect, standing, children), mut playing) in &mut playing {
        let stands = stands(standing);
        let known = around.known.0.get(&effect.file);

        playing.keeps_up(effect, known, around.given_to(children), (stands, wind));

        if !tried.of.contains(&entity) {
            playing.each_trail(effect, |trail, lets| {
                trail.holds_still(lets, stands, wind);
            });

            continue;
        }

        playing.each_trail(effect, |trail, lets| {
            trail.is_tried(lets, stands, wind);

            for _ in 0..tried.steps {
                trail.goes_on(lets, stands, wind, STEP);
            }
        });
    }
}

pub fn pictures_of_effects(world: &mut Entities) -> Vec<String> {
    let mut playing = world.query_filtered::<&Playing, Without<Afar>>();

    playing
        .iter(world)
        .flat_map(|playing| &playing.told.flows)
        .map(|flow| flow.drawn.picture.clone())
        .filter(|file| !file.is_empty())
        .collect()
}
