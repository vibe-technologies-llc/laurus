use glam::{DVec3, Vec3};
use laurus_scene::{Block, Id, Place, Written};

use super::{
    Cuts, Drawn, Face, Ground, Hold, drawing::Drawing, highest_under, stretching::Stretching,
};
use crate::{
    document::{Document, Hand},
    graphing::tests::Scratch,
    rooms::Climbs,
};

const TURNED: &str = "laurus = \"scene\"
version = 1

[entities.house]
place = { at = [10.0, 1.0, -4.0], bearing = 30.0 }

[entities.wall]
parent = \"house\"
place = { at = [1.0, 0.0, 2.0], bearing = 90.0, scale = 2.0 }
block.size = [4.0, 1.5, 0.25]

[entities.lamp]
parent = \"wall\"
place.at = [1.0, 1.0, 0.0]
lamp = {}
";

fn id(word: &str) -> Id {
    Id::new(word).expect("an id")
}

fn drawn(document: &Document, word: &str) -> Drawn {
    Drawn::of(document, &id(word)).expect("a block")
}

fn near(one: DVec3, other: DVec3) -> bool {
    one.distance(other) < 1e-3
}

#[test]
fn the_face_that_is_not_pulled_stays_however_the_block_is_turned_and_scaled() {
    let scratch = Scratch::new("rooms-turned");
    let mut document = scratch.opened(TURNED);

    for face in drawn(&document, "wall").faces() {
        let before = drawn(&document, "wall");
        let lamp = document.standing(&id("lamp")).at;
        let across = Face {
            is_outward: !face.is_outward,
            ..face
        };
        let toward = before.toward(face).as_dvec3();
        let mut stretching =
            Stretching::begun(&document, (Hand(1), 0.25), before.clone(), Hold::Face(face))
                .expect("one");

        stretching.goes_by_steps(&mut document, toward * 0.5);

        let after = drawn(&document, "wall");

        assert!(
            near(after.middle_of(across), before.middle_of(across)),
            "{face:?}"
        );
        assert!(
            near(after.middle_of(face), before.middle_of(face) + toward * 0.5),
            "{face:?}"
        );
        assert!(near(document.standing(&id("lamp")).at, lamp), "{face:?}");

        document.takes_back(Hand(1));

        assert_eq!(drawn(&document, "wall"), before);
    }
}

#[test]
fn an_opening_is_neither_wider_nor_higher_than_its_wall_nor_out_of_it() {
    let scratch = Scratch::new("rooms-within");
    let mut document = scratch.opened(TURNED);

    let wall = drawn(&document, "wall");

    let cut = Stretching::cut(
        &mut document,
        (Hand(1), 0.25),
        (Cuts::Window, &wall),
        (
            wall.middle(),
            Some(wall.toward(Face {
                axis: 2,
                is_outward: true,
            })),
        ),
    )
    .expect("a window");
    let window = cut.id().clone();

    document.lets_go();

    for face in Drawn::of(&document, &window).expect("a window").faces() {
        let before = Drawn::of(&document, &window).expect("a window");
        let toward = before.toward(face).as_dvec3();
        let mut stretching =
            Stretching::begun(&document, (Hand(2), 0.25), before, Hold::Face(face)).expect("one");

        stretching.goes_by_steps(&mut document, toward * 50.0);
    }

    let whole = Drawn::of(&document, &window).expect("a window");

    assert!((whole.block.size[0] - 4.0).abs() < 1e-3, "{whole:?}");
    assert!((whole.block.size[1] - 1.5).abs() < 1e-3, "{whole:?}");
    assert!(near(DVec3::from(whole.place.at), DVec3::ZERO), "{whole:?}");

    let mut slides =
        Stretching::begun(&document, (Hand(3), 0.25), whole.clone(), Hold::Slides).expect("one");

    slides.goes_by_steps(&mut document, DVec3::new(7.0, 3.0, 7.0));

    assert_eq!(Drawn::of(&document, &window), Some(whole));
}

#[test]
fn an_opening_goes_through_the_side_that_was_pressed_or_else_through_the_thinner_way() {
    let scratch = Scratch::new("rooms-through");
    let mut document = scratch.opened(TURNED);

    let wall = drawn(&document, "wall");

    for (facing, bearing) in [
        (None, 0.0),
        (Some(Vec3::Z), 0.0),
        (Some(Vec3::X), 90.0),
        (Some(Vec3::Y), 0.0),
    ] {
        let facing = facing.map(|facing| wall.standing.toward(facing));

        Stretching::cut(
            &mut document,
            (Hand(1), 0.25),
            (Cuts::Doorway, &wall),
            (wall.middle(), facing),
        )
        .expect("a doorway");

        assert_eq!(drawn(&document, "doorway").place.bearing, bearing);

        document.takes_back(Hand(1));
    }
}

#[test]
fn a_ramp_climbs_toward_where_it_was_drawn_to_on_ground_that_is_turned() {
    let scratch = Scratch::new("rooms-climbs");
    let mut document = scratch.opened(TURNED);

    let ground = Ground {
        from: DVec3::new(3.0, 1.0, 2.0),
        bearing: 30.0,
    };
    let [from, to] = [[0.0, 0.0], [1.0, 3.0]].map(|plan| ground.point(plan.into()));

    for (from, to) in [(from, to), (to, from)] {
        let mut drawing = Drawing::begun(
            &document,
            (Climbs::Ramp, Hand(1), 0.25),
            ground,
            Vec::new(),
            (from, false, 0.0),
        )
        .expect("a drawing");

        drawing.goes(&mut document, to, (false, 0.0));

        let ramp = drawn(&document, "ramp");
        let ahead = ramp.toward(Face {
            axis: 2,
            is_outward: false,
        });
        let [wide, _, deep] = ramp.block.size;

        assert!((wide - 1.0).abs() < 1e-6 && (deep - 3.0).abs() < 1e-6);
        assert!(ahead.as_dvec3().dot(to - from) > 2.9, "{ahead}");
        assert!(near(ramp.standing.at, (from + to) / 2.0));

        drawing.gives_up(&mut document);

        assert!(!document.scene().entities.contains_key(&id("ramp")));
    }
}

#[test]
fn a_spot_led_by_keys_lies_on_the_highest_box_below_the_eye() {
    let scratch = Scratch::new("rooms-highest");
    let mut document = scratch.opened(TURNED);
    let slab = |at: [f64; 3]| {
        Written::default()
            .with(&Place {
                at,
                ..Place::default()
            })
            .with(&Block {
                size: [4.0, 0.5, 4.0],
                ..Block::default()
            })
    };

    document.edit("add", None, |editing| {
        editing.put(&id("low"), slab([0.0, 0.0, 0.0]));
        editing.put(&id("high"), slab([0.0, 3.0, 0.0]));
    });

    let over = |x: f64, eye: f64| highest_under(&document, DVec3::new(x, 0.0, 1.0), eye);

    assert_eq!(over(1.0, 10.0), Some(3.5));
    assert_eq!(over(1.0, 2.0), Some(0.5));
    assert_eq!(over(2.5, 10.0), None);
}

#[test]
fn what_is_drawn_and_stretched_goes_by_the_step_in_metres() {
    let scratch = Scratch::new("rooms-steps");
    let mut document = scratch.opened(TURNED);

    for metres in [0.05, 0.5, 1.0] {
        let ground = Ground::level(0.0);
        let mut drawing = Drawing::begun(
            &document,
            (Climbs::Box, Hand(1), metres),
            ground,
            Vec::new(),
            (DVec3::ZERO, true, 0.0),
        )
        .expect("a drawing");

        drawing.goes(&mut document, DVec3::new(2.3, 0.0, 3.4), (true, 0.0));

        let [wide, _, deep] = drawing.size().expect("a box");
        let on_a_step = |side: f64| (side / metres - (side / metres).round()).abs() < 1e-3;

        assert!(
            on_a_step(wide) && on_a_step(deep),
            "{metres}: {wide} {deep}"
        );

        drawing.gives_up(&mut document);

        let before = drawn(&document, "wall");
        let face = Face::TOP;

        let toward = before.toward(face).as_dvec3();
        let mut stretching =
            Stretching::begun(&document, (Hand(2), metres), before, Hold::Face(face)).expect("one");

        stretching.goes_by_steps(&mut document, toward * 1.3);

        assert!(
            on_a_step(drawn(&document, "wall").block.size[1]),
            "{metres}"
        );

        document.takes_back(Hand(2));
    }
}
