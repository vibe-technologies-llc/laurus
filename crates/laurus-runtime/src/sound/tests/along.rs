use glam::{DVec3, Vec3};
use laurus_audio::Ears;
use laurus_physics::Rivers;
use laurus_scene::{Id, Known, Place, Point, River, Written};

use super::{A_TWENTIETH, FRAMES_OF_A_TWENTIETH, Room, at, ringing};
use crate::sound::{Sound, along::Line};

fn hung_from(parent: &str, written: Written) -> Written {
    Written {
        parent: Some(Id::new(parent).expect("an id")),
        ..written
    }
}

fn point(parent: &str, rank: i32, place: [f64; 3]) -> Written {
    hung_from(parent, at(place).with(&Point { rank }))
}

fn along(how: &str) -> Sound {
    Sound {
        loops: true,
        along: how.to_owned(),
        ..ringing()
    }
}

fn heard_at(room: &mut Room, ears: DVec3) {
    let ears = Ears {
        at: ears,
        ahead: Vec3::NEG_Z,
        up: Vec3::Y,
    };
    let mut samples = vec![0.0; FRAMES_OF_A_TWENTIETH * 2];

    room.game.advance(A_TWENTIETH);
    room.sounds.hear(
        &mut room.game.world,
        Some(&mut room.desk),
        (&ears, 1.0),
        &[],
        A_TWENTIETH,
    );
    room.mixer.fill(&mut samples);
}

fn entity(room: &Room, of: &str) -> bevy_ecs::entity::Entity {
    room.game
        .world
        .resource::<Known>()
        .entity(&Id::new(of).expect("an id"))
        .expect("an entity")
}

fn stood(room: &mut Room, ears: DVec3) -> DVec3 {
    room.sounds.is_told_of(true);
    heard_at(room, ears);
    heard_at(room, ears);
    room.sounds.told()[0].stood.expect("a place").at
}

fn river() -> Room {
    Room::with([
        ("river", at([0.0; 3]).with(&River::default())),
        ("first", point("river", 0, [-200.0, 5.0, 0.0])),
        ("second", point("river", 1, [0.0, 9.0, 0.0])),
        ("third", point("river", 2, [200.0, 2.0, 30.0])),
        (
            "rush",
            hung_from("river", at([0.0; 3]).with(&along("curve"))),
        ),
    ])
}

#[test]
fn a_river_is_heard_from_the_very_curve_its_water_has() {
    let mut room = river();
    let ears = DVec3::new(10.0, 6.0, 40.0);

    let stood = stood(&mut room, ears);

    let water = entity(&room, "river");
    let (course, _) = room
        .game
        .world
        .resource::<Rivers>()
        .laid(water)
        .expect("a course");
    let of_the_water = Line::through(course.stations.iter().map(|station| station.at))
        .expect("a line")
        .heard_by(ears);

    assert_eq!(stood, of_the_water.at);
    assert!(stood.y < 5.01, "a river does not run up: {stood}");
}

#[test]
fn walking_along_a_river_at_speed_does_not_bend_its_pitch() {
    let mut room = river();

    let rush = entity(&room, "rush");

    for step in 0..120 {
        let ears = DVec3::new(-150.0 + f64::from(step) * 2.5, 6.0, 12.0);

        heard_at(&mut room, ears);

        let playing = &room.sounds.playing[&rush];

        assert!(
            playing.arriving.nears.abs() < 1e-9,
            "{}",
            playing.arriving.nears
        );
    }
}

#[test]
fn a_box_that_comes_at_the_ears_is_heard_higher_as_it_comes() {
    let thing = Sound {
        size: Some([4.0, 2.0, 2.0]),
        ..along("box")
    };
    let mut room = Room::with([("thing", at([100.0, 0.0, 0.0]).with(&thing))]);

    let of = entity(&room, "thing");

    for step in 0..20 {
        room.game.world.get_mut::<Place>(of).expect("a place").at =
            [100.0 - f64::from(step), 0.0, 0.0];
        heard_at(&mut room, DVec3::ZERO);
    }

    assert!(room.sounds.playing[&of].arriving.nears > 10.0);
}

#[test]
fn a_sound_is_heard_from_the_curve_through_its_own_points_and_from_a_box_about_it() {
    let mut room = Room::with([
        ("wire", at([0.0; 3]).with(&along("curve"))),
        ("first", point("wire", 0, [-50.0, 0.0, -10.0])),
        ("second", point("wire", 1, [50.0, 0.0, -10.0])),
    ]);

    let curve = stood(&mut room, DVec3::new(20.0, 0.0, 0.0));

    let sound = Sound {
        size: Some([10.0, 2.0, 2.0]),
        ..along("box")
    };
    let mut room = Room::with([("crowd", at([0.0, 0.0, -10.0]).with(&sound))]);

    let boxed = stood(&mut room, DVec3::ZERO);

    assert!(
        curve.distance(DVec3::new(20.0, 0.0, -10.0)) < 0.5,
        "{curve}"
    );
    assert_eq!(boxed, DVec3::new(0.0, 0.0, -9.0));
}

#[test]
fn a_curve_of_no_points_or_of_one_and_a_point_heard_from_a_box_of_nothing_still_sound() {
    let stands = DVec3::new(0.0, 0.0, -3.0);
    let at_three = |sound: Sound| at(stands.to_array()).with(&sound);

    let mut none = Room::with([("sound", at_three(along("curve")))]);
    let mut of_nothing = Room::with([("sound", at_three(along("box")))]);
    let mut one = Room::with([
        ("sound", at_three(along("curve"))),
        ("only", point("sound", 0, [1.0, 0.0, 0.0])),
    ]);

    assert_eq!(stood(&mut none, DVec3::ZERO), stands);
    assert_eq!(stood(&mut of_nothing, DVec3::ZERO), stands);
    assert_eq!(stood(&mut one, DVec3::ZERO), DVec3::new(1.0, 0.0, -3.0));
}

#[test]
fn a_point_moved_is_heard_where_it_was_moved_to() {
    let mut room = Room::with([
        ("wire", at([0.0; 3]).with(&along("curve"))),
        ("only", point("wire", 0, [1.0, 0.0, 0.0])),
    ]);

    let only = entity(&room, "only");

    let before = stood(&mut room, DVec3::ZERO);

    room.game.world.get_mut::<Place>(only).expect("a place").at = [7.0, 0.0, 0.0];

    let after = stood(&mut room, DVec3::ZERO);

    assert_eq!(before, DVec3::X);
    assert_eq!(after, DVec3::X * 7.0);
}
