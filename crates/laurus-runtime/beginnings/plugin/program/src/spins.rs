use laurus_runtime::{Fixed, Game, Plugin, Result};
use laurus_scene::{
    Clock, Kind, Part, Place,
    ecs::{
        system::{Query, Res},
        world::World,
    },
};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_wrote};

const FASTEST: f64 = 3600.0;

laurus_scene::part! {
    "spins" => Spins says "Turns its entity about the upright for as long as the game goes on." {
        degrees_a_second: f32 = 90.0, Kind::number(-FASTEST, FASTEST, "°/s"), "How far it turns in a second, clockwise seen from above.";
    }
}

const SPIN_FASTER: Verb = Verb {
    name: "spin_faster",
    takes: &[("thing", Takes::Entity), ("times", Takes::Number)],
    gives: Gives::Number,
    refuses: &[Refuses::Gone, Refuses::Without],
    says: "Turns a thing that spins so many times as fast, and gives how far it turns in a second now.",
    example: "spin_faster(find(\"top\"), 2.0);",
    does: spin_faster,
};

pub struct Spinning;

impl Plugin for Spinning {
    fn plugged(&self, into: &mut Game) -> Result<()> {
        into.part::<Spins>()?.verbs(&[SPIN_FASTER]);
        into.every_step(Fixed::Step, spins_turn);

        Ok(())
    }
}

fn spins_turn(clock: Res<'_, Clock>, mut spinning: Query<'_, '_, (&Spins, &mut Place)>) {
    let seconds = clock.seconds();

    for (spins, mut place) in &mut spinning {
        if spins.degrees_a_second != 0.0 {
            place.bearing = (place.bearing + spins.degrees_a_second * seconds) % 360.0;
        }
    }
}

fn spin_faster(world: &mut World, call: &Call<'_>) -> std::result::Result<Said, Refusal> {
    let thing = call.entity(0)?;
    let times = call.number(1)? as f32;

    let mut spins = world.get_mut::<Spins>(thing).ok_or(Refusal::Without {
        part: <Spins as Part>::NAME,
    })?;

    spins.degrees_a_second =
        (spins.degrees_a_second * times).clamp(-FASTEST as f32, FASTEST as f32);

    let now = spins.degrees_a_second;

    a_script_wrote(world, thing, <Spins as Part>::NAME, &["degrees_a_second"]);

    Ok(Said::Number(f64::from(now)))
}
