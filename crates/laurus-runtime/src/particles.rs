mod alone;
mod brought;
mod effects;
mod framed;
mod pictured;
#[cfg(test)]
mod tests;
mod told;
mod trail;

use std::time::Duration;

use bevy_ecs::{
    entity::{Entity, EntityHashSet},
    hierarchy::{ChildOf, Children},
    query::{With, Without},
    resource::Resource,
    system::{Commands, Query, ResMut},
    world::World as Entities,
};
use glam::{DVec3, Quat, Vec3};
use laurus_asset::Role;
use laurus_render::{Aged, AtASurface, Begins, Emitter, Meets, Pages, Puffs, Splash};
use laurus_scene::{
    Clock, Effect, Flat, Id, Known, OnStriking, Part, Particles, Place, Standing, Weather, Whole,
    Wind, truly_standing,
};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_wrote};

pub use crate::particles::{
    alone::{EffectAlone, METRES_THE_FLOOR_LIES_BELOW},
    brought::EffectFiles,
    effects::{KnownEffects, effects_begin, effects_go_on, effects_hold_still},
    pictured::PicturesOfParticles,
};
use crate::{
    game::STEP,
    hidden::{OutOfSight, is_in_sight},
    parallax::Layers,
    particles::{
        effects::Playing,
        told::Played,
        trail::{LetsGo, Stands, Trail},
    },
    regions::Afar,
};

const PARTICLES: (&str, Takes) = ("particles", Takes::Entity);
const MOST_AT_ONCE: f64 = 65_536.0;
const MOST_STEPS_TRIED_IN_A_FRAME: u32 = 6;
const IS_A_SPLASH: u64 = 1;

pub const VERBS: &[Verb] = &[
    Verb {
        name: "burst",
        takes: &[PARTICLES, ("how_many", Takes::Number)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Lets so many particles go at once, whether or not they are being let go already; an effect lets the bursts of its nodes go so many times.",
        example: "let sparks = make();\n\nsparks.particles = #{ plays: false };\nburst(sparks, 40);",
        does: burst,
    },
    Verb {
        name: "start_particles",
        takes: &[PARTICLES],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Lets particles go from here on, with the burst they start with.",
        example: "let smoke = make();\n\nsmoke.particles = #{ plays: false, a_second: 20 };\nstart_particles(smoke);",
        does: start,
    },
    Verb {
        name: "stop_particles",
        takes: &[PARTICLES],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Lets no more particles go; those in the air live on to their end.",
        example: "let smoke = make();\n\nsmoke.particles = #{ a_second: 20 };\nstop_particles(smoke);",
        does: stop,
    },
];

type Emits = (Entity, &'static Particles, &'static mut Trail);
type Unbegun = (Without<Trail>, Without<Afar>);
type Upward = (Option<&'static Place>, Option<&'static ChildOf>);

#[derive(Debug, Default, Resource)]
pub struct TriedOut {
    of: EntityHashSet,
    passed: Duration,
    owed: Duration,
    steps: u32,
}

pub fn blows_toward(wind: &Wind) -> DVec3 {
    let bearing = f64::from(wind.toward).to_radians();

    DVec3::new(bearing.sin(), 0.0, -bearing.cos()) * f64::from(wind.speed)
}

fn blowing(winds: &Query<'_, '_, (&Wind, Option<&Weather>), With<Whole>>) -> DVec3 {
    winds.iter().next().map_or(DVec3::ZERO, |(wind, weather)| {
        blows_toward(&wind.led_by(weather))
    })
}

fn stands(standing: &Standing) -> Stands {
    Stands {
        at: standing.at,
        turned: Quat::from_mat3(&(standing.turned * (1.0 / standing.scale()))).normalize(),
    }
}

pub fn particles_let_go(
    winds: Query<'_, '_, (&Wind, Option<&Weather>), With<Whole>>,
    upward: Query<'_, '_, Upward>,
    mut emitters: Query<'_, '_, Emits, Without<Afar>>,
) {
    let wind = blowing(&winds);

    for (entity, particles, mut trail) in &mut emitters {
        let standing = truly_standing(
            entity,
            |entity| upward.get(entity).ok()?.0.cloned(),
            |entity| Some(upward.get(entity).ok()?.1?.parent()),
        );

        trail.goes_on(&LetsGo::from(particles), stands(&standing), wind, STEP);
    }
}

pub fn particles_begin(
    winds: Query<'_, '_, (&Wind, Option<&Weather>), With<Whole>>,
    flat: Query<'_, '_, (), (With<Flat>, With<Whole>)>,
    new: Query<'_, '_, (Entity, &Particles, &Standing), Unbegun>,
    mut commands: Commands<'_, '_>,
) {
    let wind = blowing(&winds);

    for (entity, particles, standing) in &new {
        if at_a_surface(particles).is_some() && !flat.is_empty() {
            tracing::warn!(
                strikes = particles.strikes,
                "particles pass through everything in a flat scene, whatever they are to do where they strike"
            );
        }

        commands.entity(entity).insert(Trail::begun(
            &LetsGo::from(particles),
            stands(standing),
            wind,
        ));
    }
}

pub fn particles_hold_still(
    winds: Query<'_, '_, (&Wind, Option<&Weather>), With<Whole>>,
    mut tried: ResMut<'_, TriedOut>,
    mut emitters: Query<'_, '_, (Entity, &Particles, &Standing, &mut Trail), Without<Afar>>,
) {
    let wind = blowing(&winds);
    let mut steps = 0;

    if tried.of.is_empty() {
        tried.owed = Duration::ZERO;
    } else {
        let passed = tried.passed;

        tried.owed += passed;
    }

    while steps < MOST_STEPS_TRIED_IN_A_FRAME
        && let Some(left) = tried.owed.checked_sub(STEP)
    {
        tried.owed = left;
        steps += 1;
    }

    tried.owed = tried.owed.min(STEP);
    tried.steps = steps;

    for (entity, particles, standing, mut trail) in &mut emitters {
        let stands = stands(standing);
        let lets = LetsGo::from(particles);

        if !tried.of.contains(&entity) {
            trail.holds_still(&lets, stands, wind);

            continue;
        }

        trail.is_tried(&lets, stands, wind);

        for _ in 0..steps {
            trail.goes_on(&lets, stands, wind, STEP);
        }
    }
}

pub fn tries_out<'a>(world: &mut Entities, chosen: impl IntoIterator<Item = &'a Id>) {
    let known = world.resource::<Known>();
    let mut below: Vec<Entity> = chosen
        .into_iter()
        .filter_map(|id| known.entity(id))
        .collect();
    let mut of = EntityHashSet::default();

    while let Some(entity) = below.pop() {
        if world.get::<Particles>(entity).is_some() || world.get::<Effect>(entity).is_some() {
            of.insert(entity);
        }

        if let Some(children) = world.get::<Children>(entity) {
            below.extend(children.iter().copied());
        }
    }

    world.resource_mut::<TriedOut>().of = of;
}

pub fn the_tried_go_on(world: &mut Entities, passed: Duration) {
    world.resource_mut::<TriedOut>().passed = passed;
}

pub fn picture_of_particles(particles: &Particles) -> (&str, Role) {
    (&particles.picture, Role::Colour)
}

pub fn reach_of_particles(particles: &Particles) -> [Vec3; 2] {
    let half = DVec3::from(particles.size).as_vec3() * 0.5;
    let largest = particles
        .young_size
        .max(particles.ripe_size)
        .max(particles.old_size)
        * 0.5;
    let half = if particles.begin_in_a_ball() || particles.begin_in_a_box() {
        half
    } else {
        Vec3::ZERO
    };

    [-half - largest, half + largest]
}

fn puffs(particles: &Particles, scale: f32, pages: Option<Pages>) -> Puffs {
    let half = DVec3::from(particles.size).as_vec3() * 0.5 * scale;
    let aged = |size: f32, colour: [f32; 3], opacity: f32, nits: f32| Aged {
        half: size * 0.5 * scale,
        colour: Vec3::from(colour),
        opacity,
        nits,
    };

    Puffs {
        life: particles.life,
        varies: particles.varies,
        begins: if particles.begin_in_a_ball() {
            Begins::InABall(half)
        } else if particles.begin_in_a_box() {
            Begins::InABox(half)
        } else {
            Begins::AtAPoint
        },
        speed: particles.speed * scale,
        spread: particles.spread.to_radians(),
        weight: particles.weight,
        drag: particles.drag,
        swirls: particles.swirls * scale,
        spin: particles.spin.to_radians(),
        streaks: particles.streaks,
        ripe: particles.ripe,
        aged: [
            aged(
                particles.young_size,
                particles.young_colour,
                particles.young_opacity,
                particles.young_nits,
            ),
            aged(
                particles.ripe_size,
                particles.ripe_colour,
                particles.ripe_opacity,
                particles.ripe_nits,
            ),
            aged(
                particles.old_size,
                particles.old_colour,
                particles.old_opacity,
                particles.old_nits,
            ),
        ],
        ragged: particles.ragged,
        pages,
        carried: particles.carried,
    }
}

fn at_a_surface(particles: &Particles) -> Option<AtASurface> {
    match particles.on_striking() {
        OnStriking::Passes => None,
        OnStriking::Bounces => Some(AtASurface::Bounces),
        OnStriking::Slides => Some(AtASurface::Slides),
        OnStriking::Stays => Some(AtASurface::Stays),
        OnStriking::Goes => Some(AtASurface::Goes),
    }
}

pub fn whose(entity: Entity) -> u64 {
    u64::from(entity.index_u32()) << u32::BITS
}

pub fn emitters_into(
    world: &mut Entities,
    pages_of: impl Fn(&str, [u32; 2]) -> Option<Pages>,
    emitters: &mut Vec<Emitter>,
) {
    let clock = *world.resource::<Clock>();
    let tried = world.resource::<TriedOut>().owed.div_duration_f64(STEP);
    let mut all =
        world.query_filtered::<(Entity, &Particles, &Standing, &Trail), Without<OutOfSight>>();
    let mut effects =
        world.query_filtered::<(Entity, &Effect, &Standing, &Playing), Without<OutOfSight>>();

    let is_flat = world
        .query_filtered::<(), (With<Flat>, With<Whole>)>()
        .iter(world)
        .next()
        .is_some();
    let known = world.resource::<Known>();
    let layers = world.resource::<Layers>();

    let share_of = |trail: &Trail| {
        if trail.is_being_tried() {
            tried.min(1.0)
        } else {
            f64::from(clock.share_of_a_step)
        }
    };
    let shown = |entity: Entity, particles: &Particles, standing: &Standing, trail: &Trail| {
        let mut trail = trail.shown(share_of(trail));
        let gone_by = layers.gone_by(entity);

        for knot in &mut trail {
            knot.at += gone_by;
        }

        Emitter {
            whose: whose(entity),
            number: particles.number,
            puffs: puffs(
                particles,
                standing.scale(),
                pages_of(&particles.picture, [particles.columns, particles.rows]),
            ),
            trail,
            meets: None,
            course: None,
        }
    };
    let splash_of = |entity: Entity, particles: &Particles| -> Option<Splash> {
        let named = Id::new(&particles.splashes)?;
        let of = known
            .found_from(world.get(entity), &named)
            .filter(|of| is_in_sight(world, *of))?;
        let drops = world.get::<Particles>(of)?;

        let splash = shown(of, drops, world.get(of)?, world.get(of)?);

        Some(Splash {
            drops: drops.burst,
            of: Box::new(Emitter {
                whose: whose(entity) | IS_A_SPLASH,
                ..splash
            }),
        })
    };

    emitters.clear();
    emitters.extend(all.iter(world).map(|(entity, particles, standing, trail)| {
        let meets = at_a_surface(particles)
            .filter(|_| !is_flat)
            .map(|does| Meets {
                does,
                keeps_along: particles.keeps_along,
                keeps_against: particles.keeps_against,
                solid: particles.solid,
                most_strikes: particles.most_strikes,
                seconds_a_step: STEP.as_secs_f64(),
                splash: splash_of(entity, particles),
            });

        Emitter {
            meets,
            ..shown(entity, particles, standing, trail)
        }
    }));
    emitters.extend(
        effects
            .iter(world)
            .flat_map(|(entity, effect, standing, playing)| {
                let played = Played {
                    whose: whose(entity),
                    number: effect.number,
                    scale: standing.scale(),
                    is_flat,
                };

                playing.emitters(played, share_of, layers.gone_by(entity), &pages_of)
            }),
    );
}

fn changes(
    world: &mut Entities,
    call: &Call<'_>,
    field: &'static str,
    of_particles: impl FnOnce(&mut Particles),
    of_an_effect: impl FnOnce(&mut Effect),
) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;

    if world.get_entity(entity).is_err() {
        return Err(Refusal::Gone);
    }

    let part = if let Some(mut particles) = world.get_mut::<Particles>(entity) {
        of_particles(&mut particles);

        Particles::NAME
    } else if let Some(mut effect) = world.get_mut::<Effect>(entity) {
        of_an_effect(&mut effect);

        Effect::NAME
    } else {
        return Err(Refusal::Without {
            part: Particles::NAME,
        });
    };

    a_script_wrote(world, entity, part, &[field]);

    Ok(Said::Nothing)
}

fn burst(world: &mut Entities, call: &Call<'_>) -> Result<Said, Refusal> {
    let count = call.number(1)?.clamp(0.0, MOST_AT_ONCE) as u32;

    changes(
        world,
        call,
        "let_go",
        |particles| particles.let_go = particles.let_go.wrapping_add(count),
        |effect| effect.let_go = effect.let_go.wrapping_add(count),
    )
}

fn plays(world: &mut Entities, call: &Call<'_>, plays: bool) -> Result<Said, Refusal> {
    changes(
        world,
        call,
        "plays",
        |particles| particles.plays = plays,
        |effect| effect.plays = plays,
    )
}

fn start(world: &mut Entities, call: &Call<'_>) -> Result<Said, Refusal> {
    plays(world, call, true)
}

fn stop(world: &mut Entities, call: &Call<'_>) -> Result<Said, Refusal> {
    plays(world, call, false)
}
