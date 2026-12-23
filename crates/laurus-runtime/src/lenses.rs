use bevy_ecs::{entity::Entity, world::World};
use laurus_render::{Lens, Shutter, View as Seen};
use laurus_scene::{Standing, View};

use crate::cutscenes::named;

const METRES_A_MILLIMETRE: f32 = 1e-3;
const NEAREST_FOCUS: f32 = 0.05;

pub fn lens_of(view: &View) -> Lens {
    view.aperture.map_or(Lens::NONE, |f_number| Lens {
        blades: view.blades,
        ..Lens::of(
            f_number,
            view.sensor * METRES_A_MILLIMETRE,
            view.field.to_radians(),
            view.focus,
        )
    })
}

pub fn shutter_of(view: &View) -> Shutter {
    view.shutter.map_or(Shutter::NONE, |seconds| Shutter {
        seconds,
        ..Shutter::NONE
    })
}

pub const fn heeds_its_turning(seen: Seen) -> Seen {
    Seen {
        shutter: Shutter {
            turning: 1.0,
            ..seen.shutter
        },
        ..seen
    }
}

pub fn kept_in_focus(world: &World, eye: Entity, seen: Seen) -> Seen {
    let ahead = world
        .get::<View>(eye)
        .filter(|_| seen.lens.is_open())
        .and_then(|view| named(world, eye, &view.focuses_on))
        .and_then(|followed| world.get::<Standing>(followed))
        .map(|followed| (followed.at - seen.position).as_vec3().dot(seen.toward))
        .filter(|ahead| *ahead >= NEAREST_FOCUS);

    ahead.map_or(seen, |focused_at| Seen {
        lens: Lens {
            focused_at,
            ..seen.lens
        },
        ..seen
    })
}
