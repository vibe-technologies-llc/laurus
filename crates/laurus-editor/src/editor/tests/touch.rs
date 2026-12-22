use std::fs;

use egui::{Color32, Pos2, pos2};
use glam::DVec3;
use laurus_platform::Key;
use laurus_render::{Corner, Standing};

use super::Driven;
use crate::look;

const A_YARD: &str = "laurus = \"scene\"
version = 1

[entities.hinge]
place.at = [0.0, 1.0, 0.0]
hinge = { least = 0.0, most = 90.0 }

[entities.door]
parent = \"hinge\"
place.at = [0.5, 0.0, 0.0]
solid.size = [1.0, 2.0, 0.1]
body = {}

[entities.ball]
place.at = [-2.0, 1.0, 0.0]
solid = { shape = \"ball\", size = [1.0, 1.0, 1.0] }

[entities.ghost]
place.at = [2.0, 1.0, 0.0]
solid = { size = [1.0, 1.0, 1.0], lets_through = true }

[entities.car]
place.at = [1.0, 2.0, 0.0]
vehicle = {}

[entities.tyre]
parent = \"car\"
place.at = [0.0, 0.0, 0.0]
wheel = {}

[entities.view]
place = { at = [0.0, 2.5, 5.0], pitch = -15.0 }
view = {}
";
const THE_END_OF_THE_ARC: DVec3 = DVec3::new(0.0, 1.0, 0.5);
const PAST_THE_ARC: DVec3 = DVec3::new(-0.5, 1.0, 0.0);
const A_CORNER_OF_THE_DOOR: DVec3 = DVec3::new(1.0, 2.0, 0.05);
const THE_FRONT_OF_THE_TYRE: DVec3 = DVec3::new(1.0, 2.0, 0.33);
const THE_TOP_OF_ITS_TRAVEL: DVec3 = DVec3::new(1.0, 2.2, 0.0);
const A_POLE_OF_THE_BALL: DVec3 = DVec3::new(-2.0, 1.5, 0.0);
const A_CORNER_OF_THE_GHOST: DVec3 = DVec3::new(2.5, 1.5, 0.5);

pub struct Seen {
    pub corner: Corner,
    stands: Standing,
}

pub fn is_of(corner: &Corner, colour: Color32) -> bool {
    let [red, green, blue, opacity] = corner.colour;
    let meant = colour.to_normalized_gamma_f32();

    opacity > 0.0
        && [red, green, blue]
            .into_iter()
            .zip(meant)
            .all(|(part, meant)| (part / opacity - meant).abs() < 0.03)
}

impl Driven {
    fn with_a_yard(named: &str) -> Option<Self> {
        Self::with(named, |folder| {
            fs::write(folder.join("scene.toml"), A_YARD).expect("a scene");
        })
    }

    pub fn stands_in_the_world(&self) -> Vec<Seen> {
        let overlay = self.editor.face.overlay().expect("it is drawn");

        overlay
            .pieces
            .iter()
            .filter_map(|piece| Some((piece, piece.stands?)))
            .flat_map(|(piece, stands)| {
                let first = piece.first_index as usize;

                overlay.indices[first..first + piece.indices as usize]
                    .iter()
                    .map(move |index| Seen {
                        corner: overlay.corners[*index as usize],
                        stands,
                    })
            })
            .collect()
    }

    fn drawn_at(&self, at: DVec3) -> Vec<Seen> {
        let shown: Pos2 = self.shown(at);

        self.stands_in_the_world()
            .into_iter()
            .filter(|seen| {
                let [x, y] = seen.corner.at;

                pos2(x, y).distance(shown) < 3.0
            })
            .collect()
    }

    fn has_chosen(&mut self, word: &str) {
        self.editor.choose(word).expect("it is there");
        self.frame(&[]);
    }
}

#[test]
fn a_chosen_joint_shows_how_far_it_goes_and_whom_it_holds() {
    let Some(mut driven) = Driven::with_a_yard("touch-joint") else {
        return;
    };

    assert!(driven.stands_in_the_world().is_empty());

    driven.has_chosen("hinge");

    let arc = driven.drawn_at(THE_END_OF_THE_ARC);
    let door = driven.drawn_at(A_CORNER_OF_THE_DOOR);

    assert!(arc.iter().any(|seen| is_of(&seen.corner, look::ACCENT)));
    assert!(driven.drawn_at(PAST_THE_ARC).is_empty());
    assert!(driven.drawn_at(A_POLE_OF_THE_BALL).is_empty());

    assert!(!door.is_empty());
    assert!(!door.iter().any(|seen| is_of(&seen.corner, look::ACCENT)));

    driven.has_chosen("door");

    assert!(
        driven
            .drawn_at(A_CORNER_OF_THE_DOOR)
            .iter()
            .any(|seen| is_of(&seen.corner, look::ACCENT))
    );
    assert!(!driven.drawn_at(THE_END_OF_THE_ARC).is_empty());
}

#[test]
fn what_is_drawn_of_a_solid_stands_as_far_ahead_as_it_is_and_is_dim_behind_a_wall() {
    let Some(mut driven) = Driven::with_a_yard("touch-ahead") else {
        return;
    };

    driven.has_chosen("ghost");

    let camera_at = driven.view.position;
    let ahead = (A_CORNER_OF_THE_GHOST - camera_at).dot(driven.view.toward.as_dvec3()) as f32;
    let corner = driven.drawn_at(A_CORNER_OF_THE_GHOST);

    assert!(!corner.is_empty());

    assert!(corner.iter().any(|seen| seen.stands.ahead <= ahead));

    for Seen { stands, .. } in corner {
        assert!(stands.left_behind > 0.0 && stands.left_behind < 0.5);
        assert!(
            (stands.ahead / ahead - 1.0).abs() < 0.05,
            "{ahead} {stands:?}"
        );
    }
}

#[test]
fn every_solid_and_joint_is_shown_only_when_it_is_asked_for_and_never_while_one_plays() {
    let Some(mut driven) = Driven::with_a_yard("touch-all") else {
        return;
    };

    driven.click_on("Display");
    driven.click_on("Solids and joints");
    driven.press(Key::Escape);

    for at in [
        THE_END_OF_THE_ARC,
        A_CORNER_OF_THE_DOOR,
        A_POLE_OF_THE_BALL,
        A_CORNER_OF_THE_GHOST,
    ] {
        assert!(!driven.drawn_at(at).is_empty(), "{at}");
    }

    assert!(
        !driven
            .stands_in_the_world()
            .iter()
            .any(|seen| is_of(&seen.corner, look::ACCENT))
    );

    driven.has_chosen("ball");

    assert!(
        driven
            .drawn_at(A_POLE_OF_THE_BALL)
            .iter()
            .any(|seen| is_of(&seen.corner, look::ACCENT))
    );

    driven.press(Key::F5);

    assert!(driven.editor.bench.plays);
    assert!(driven.stands_in_the_world().is_empty());
}

#[test]
fn what_a_joint_allows_follows_what_is_written_of_it() {
    let Some(mut driven) = Driven::with_a_yard("touch-follows") else {
        return;
    };
    let open = DVec3::new(0.0, 1.0, 0.5);

    driven.has_chosen("hinge");

    assert!(!driven.drawn_at(open).is_empty());

    driven.writes_over("90", "20");
    driven.press(Key::Enter);
    driven.frame(&[]);

    assert!(driven.drawn_at(open).is_empty());
}

#[test]
fn a_chosen_car_shows_the_circle_and_the_travel_of_each_wheel() {
    let Some(mut driven) = Driven::with_a_yard("touch-wheels") else {
        return;
    };

    assert!(driven.drawn_at(THE_FRONT_OF_THE_TYRE).is_empty());

    driven.has_chosen("car");

    for at in [THE_FRONT_OF_THE_TYRE, THE_TOP_OF_ITS_TRAVEL] {
        assert!(
            driven
                .drawn_at(at)
                .iter()
                .any(|seen| is_of(&seen.corner, look::ACCENT)
                    || is_of(&seen.corner, look::ACCENT.gamma_multiply(0.45)))
        );
    }
}
