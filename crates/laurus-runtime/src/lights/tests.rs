use std::{collections::BTreeMap, mem, time::Duration};

use laurus_input::Player;
use laurus_platform::{
    Event, Gamepads, PadButton, PadId, PadLight, Press, Rumble, WiredPad, Wirings,
};
use laurus_scene::Scene;
use laurus_script::{Faults, Script, Scripts};
use toml::Table;

use super::{Lighting, Lights, lit_in};
use crate::{
    game::{Bound, Game},
    net::leading::Led,
};

const A: PadId = PadId(1);
const B: PadId = PadId(2);
const A_TENTH: Duration = Duration::from_millis(100);
const RED: [f32; 3] = [1.0, 0.0, 0.0];

struct Lit {
    there: Vec<PadId>,
    told: Vec<(PadId, Option<PadLight>)>,
}

impl Gamepads for Lit {
    fn pump(&mut self, _: bool, _: &mut Vec<Event>) {}

    fn there(&self) -> &[PadId] {
        &self.there
    }

    fn rumble(&mut self, _: PadId, _: Rumble) {}

    fn feel_motion(&mut self, _: bool) {}

    fn light(&mut self, pad: PadId, light: Option<PadLight>) {
        self.told.push((pad, light));
    }

    fn wired(&self) -> &[WiredPad] {
        &[]
    }

    fn are_wired_as(&mut self, _: Wirings) {}
}

struct Held {
    game: Game,
    pads: Lit,
    lighting: Lighting,
}

fn player(number: u8) -> Player {
    Player::numbered(number).expect("a player")
}

fn own(number: u8) -> Option<PadLight> {
    Some(Lights::default().of(player(number)))
}

impl Held {
    fn playing(script: &str) -> Self {
        let mut game = Game::default();

        game.world
            .resource_mut::<Scripts>()
            .read("a.rhai", script)
            .expect("a script");
        game.world.spawn(Script {
            file: "a.rhai".to_owned(),
            ..Script::default()
        });
        game.begin(&Scene::default()).expect("it begins");

        Self {
            game,
            pads: Lit {
                there: vec![A, B],
                told: Vec::new(),
            },
            lighting: Lighting::default(),
        }
    }

    fn presses(&mut self, pad: PadId) {
        for press in [Press::Pressed, Press::Released] {
            self.game
                .world
                .resource_mut::<Bound>()
                .0
                .hear(&Event::PadButton {
                    pad,
                    button: PadButton::South,
                    press,
                });
        }
    }

    fn told(&mut self) -> Vec<(PadId, Option<PadLight>)> {
        self.game.advance(A_TENTH);

        let faults = &self.game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");

        let wanted = lit_in(&self.game.world, &self.pads.there);

        self.lighting.lights(&mut self.pads, &wanted);

        mem::take(&mut self.pads.told)
    }
}

#[test]
fn a_pad_is_lit_in_the_colour_of_who_holds_it_and_told_only_when_that_changes() {
    let mut held = Held::playing("fn begins() { asks_for_players(2); }");

    let nobodys = held.told();

    held.presses(A);

    let of_the_first = held.told();

    held.presses(B);

    let of_the_second = held.told();
    let as_it_was = [held.told(), held.told()].concat();

    held.pads.there = vec![A];
    held.told();
    held.pads.there = vec![A, B];

    let comes_back = held.told();

    assert_eq!(nobodys, []);
    assert_eq!(of_the_first, [(A, own(1))]);
    assert_eq!(of_the_second, [(B, own(2))]);
    assert_eq!(as_it_was, []);
    assert_eq!(comes_back, [(B, own(2))]);
}

#[test]
fn a_script_lights_a_pad_and_gives_it_back_to_who_holds_it() {
    let mut held = Held::playing(
        "let at = 0;
         fn begins() { asks_for_players(2); }
         fn each_frame(seconds) {
             at += 1;
             if at == 3 { light_pad(vec(0, 1, 1), 2); }
             if at == 4 { light_pad(vec(9, -1, 0.5)); }
             if at == 5 { light_pad_by_player(2); }
             if at == 6 { light_pad_by_player(); }
         }",
    );

    held.presses(A);
    held.presses(B);

    let mut all = Vec::new();

    for _ in 0..8 {
        all.extend(held.told());
    }

    let both = Some(PadLight::of([1.0, 0.0, 0.5]));

    assert_eq!(
        all,
        [
            (A, own(1)),
            (B, own(2)),
            (B, Some(PadLight::of([0.0, 1.0, 1.0]))),
            (A, both),
            (B, both),
            (B, own(2)),
            (A, own(1)),
        ]
    );
}

#[test]
fn who_joined_a_game_holds_a_pad_in_the_colour_of_their_number_there() {
    let mut held = Held::playing("");

    held.game.world.resource_mut::<Led>().own = Some(player(3));

    assert_eq!(held.told(), [(A, own(3)), (B, own(3))]);

    held.lighting.lights(&mut held.pads, &BTreeMap::new());

    assert_eq!(held.pads.told, [(A, None), (B, None)]);
}

#[test]
fn every_player_has_a_colour_of_their_own() {
    let mut colours: Vec<_> = Player::all()
        .map(|player| Lights::default().of(player).red_green_blue())
        .collect();

    colours.sort_unstable();
    colours.dedup();

    assert_eq!(colours.len(), Player::all().count());
}

#[test]
fn what_a_script_lit_is_kept_by_a_save_and_what_makes_no_sense_of_one_is_passed_over() {
    let mut lights = Lights::default();

    lights.shine_as([player(2)], PadLight::of(RED));
    lights.shine_as([player(8)], PadLight::of([0.5, 0.25, 1.0]));

    let written = lights.written().expect("two lights");
    let wrong: Table = "\"2\" = [256, 0, 0]\n\"9\" = [1, 2, 3]\n\"x\" = [1, 2, 3]\n\
         \"3\" = [1, 2]\n\"4\" = \"red\"\n\"5\" = [1.5, 0, 0]\n"
        .parse()
        .expect("a table");

    assert_eq!(Lights::read(&written), lights);
    assert_eq!(Lights::default().written(), None);
    assert_eq!(Lights::read(&wrong), Lights::default());
}
