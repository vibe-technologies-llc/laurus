use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use glam::{DVec3, Vec3};
use laurus_audio::Ears;
use laurus_input::Player;
use laurus_scene::{Id, Kind, Standing};

use crate::{
    cutscenes::Rollings,
    hidden::is_hidden_or_at_rest,
    net::{Net, leading::person_of},
};

pub const TURNED: [&str; 2] = ["view", "itself"];

laurus_scene::part! {
    "ears" => HasEars says "What is heard in the scene is heard from where its entity stands, not from the view. Of several, those of this screen's player or of what hangs under them come first, then the first by name; while a cutscene's camera leads, the view hears." {
        turned: String = TURNED[0].to_owned(), Kind::OneOf(&TURNED), "Which way the ears face: view, as the view does, or itself, as the entity does.";
    },
    shown: {
        "" [
            turned as "Turned as",
        ]
    }
}

#[derive(Clone, Copy, Debug)]
struct Chosen {
    standing: Standing,
    turns_itself: bool,
}

fn hangs_under(world: &World, of: Entity, above: Entity) -> bool {
    let mut at = Some(of);

    while let Some(entity) = at {
        if entity == above {
            return true;
        }

        at = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }

    false
}

fn chosen(world: &mut World, player: Option<Player>) -> Option<Chosen> {
    let is_led = world
        .get_resource::<Rollings>()
        .is_some_and(|rollings| rollings.films_from.is_some());

    if is_led {
        return None;
    }

    let mut with_ears = world.query::<(Entity, &Id, &HasEars, &Standing)>();

    let mut there: Vec<(Entity, Id, Chosen)> = with_ears
        .iter(world)
        .map(|(entity, id, ears, standing)| {
            let chosen = Chosen {
                standing: *standing,
                turns_itself: ears.turned == TURNED[1],
            };

            (entity, id.clone(), chosen)
        })
        .collect();

    there.retain(|(entity, ..)| !is_hidden_or_at_rest(world, *entity));

    if there.is_empty() {
        return None;
    }

    let own = player.and_then(|player| person_of(world, player));

    there
        .into_iter()
        .min_by_key(|(entity, id, _)| {
            let is_of_another = !own.is_some_and(|own| hangs_under(world, *entity, own));

            (is_of_another, id.clone())
        })
        .map(|(.., chosen)| chosen)
}

pub(crate) fn player_of_this_screen(world: &World) -> Option<Player> {
    world
        .get_resource::<Net>()
        .map_or(Some(Player::FIRST), Net::plays_as)
}

pub(crate) fn place_of_the_ears(world: &mut World, player: Option<Player>) -> Option<DVec3> {
    chosen(world, player).map(|chosen| chosen.standing.at)
}

pub(crate) fn ears_of(world: &mut World, view: Ears) -> Ears {
    let player = player_of_this_screen(world);

    let Some(Chosen {
        standing,
        turns_itself,
    }) = chosen(world, player)
    else {
        return view;
    };

    if !turns_itself {
        return Ears {
            at: standing.at,
            ..view
        };
    }

    Ears {
        at: standing.at,
        ahead: standing.toward(Vec3::NEG_Z),
        up: standing.toward(Vec3::Y),
    }
}
