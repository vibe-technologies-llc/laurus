use std::{fs, thread::sleep, time::Duration};

use bevy_ecs::world::Mut;
use laurus_audio::Packed;
use laurus_net::{Channel, PeerId};
use laurus_scene::{Id, Known};
use laurus_script::Said;

use super::{
    meets::{Machine, TOWN, free_port, until},
    middle::FOUL,
    place_of,
};
use crate::{
    net::{
        MOVES, Net, Reaches, STEPS, Side,
        going::kind_told,
        hosting::A_SCENE_IS_WAITED_FOR,
        input::{Stepped, written},
        message,
        moves::{Move, Moves},
    },
    talkover::{HeardByOthers, Talkover, hears},
};

const FRAMES_OF_A_WHILE: usize = 150;
const A_LITTLE: Duration = Duration::from_millis(100);
const FRAMES_A_SCENE_TAKES_TO_OPEN: usize = 40;
const FAR_AHEAD: u32 = 1_000_000;
const A_FRAME_OF_A_VOICE: [u8; 3] = [8, 0, 0];

fn scene_with_a_door_at(across: f64) -> String {
    TOWN.replace("[1.0, 0.0, 0.0]", &format!("[{across:?}, 0.0, 0.0]"))
}

fn over_a_bad_network(named: &str) -> Machine {
    let reaches = Reaches {
        rendezvous: None,
        conditions: Some(FOUL),
    };

    let machine = Machine::reaching(named, reaches);

    machine.has_a_scene("cellar.toml", 5.0);

    machine
}

impl Machine {
    fn has_a_scene(&self, file: &str, door: f64) {
        fs::write(self.scene.with_file_name(file), scene_with_a_door_at(door)).expect("a scene");
    }

    fn goes_to_scene(&mut self, file: &str) {
        self.is_told("go", Said::Text(file.to_owned()));
    }

    fn says_it_has_stepped(&mut self, host: &mut Machine, stay: u32, number: u32) {
        let step = Stepped {
            number,
            ..Stepped::default()
        };
        let told = message(
            kind_told(STEPS, Channel::Sequenced, stay),
            &written(&[step]).bytes,
        );
        let server = self.peer();
        let net = self.scenario.game.world.resource_mut::<Net>().into_inner();

        net.line
            .send(server, Channel::Sequenced, &told)
            .expect("room to send");

        for _ in 0..FRAMES_OF_A_WHILE {
            self.frame();
            host.frame();
            sleep(Duration::from_millis(1));
        }
    }

    fn newest_step_taken(&self) -> u32 {
        let Side::Hosts { peers, .. } = &self.net().side else {
            panic!("it hosts");
        };

        peers[&self.peer()].queued.last_taken.number
    }

    fn talkover(&mut self) -> Mut<'_, Talkover> {
        self.scenario.game.world.resource_mut::<Talkover>()
    }

    fn has_the_door_past(&mut self, across: f64) -> bool {
        place_of(&mut self.scenario.game, "door").is_some_and(|[at, _, _]| at > across)
    }

    fn net(&self) -> &Net {
        self.scenario.game.world.resource::<Net>()
    }

    fn has_come_to(&mut self, file: &str, door: f64) -> bool {
        self.plays(file) && !self.is_told_to_go() && self.sees_the_door_at(door)
    }

    fn knows_others(&self) -> usize {
        self.scenario
            .game
            .world
            .get_resource::<Net>()
            .map_or(0, |net| net.others_who_play().len())
    }

    fn peer(&self) -> PeerId {
        self.net().peers()[0]
    }

    fn is_told_the_door_moved(&mut self, host: &mut Machine, stay: u32, across: f64) {
        let door = host
            .scenario
            .game
            .world
            .resource::<Known>()
            .entity(&Id::new("door").expect("an id"))
            .expect("a door");

        let peer = host.peer();
        let net = host.scenario.game.world.resource_mut::<Net>().into_inner();
        let Side::Hosts { peers, .. } = &net.side else {
            panic!("it hosts");
        };

        let number = peers[&peer].told.number_told(door).expect("a number");
        let place = laurus_scene::Place {
            at: [across, 0.0, 0.0],
            ..laurus_scene::Place::default()
        };

        let moved = Move {
            number,
            place,
            walks: None,
        };

        let at = u32::try_from((net.line.passed() + A_LITTLE).as_millis()).expect("a time");

        for bytes in Moves::written(at, &[moved]) {
            let told = message(kind_told(MOVES, Channel::Unreliable, stay), &bytes);

            net.line
                .send(peer, Channel::Unreliable, &told)
                .expect("room to send");
        }

        for _ in 0..FRAMES_OF_A_WHILE {
            host.frame();
            self.frame();
            sleep(Duration::from_millis(1));
        }
    }
}

fn host_with_guests<const GUESTS: usize>(
    named: &str,
    guests: [&str; GUESTS],
) -> (Machine, [Machine; GUESTS]) {
    let mut host = over_a_bad_network(named);
    let mut guests = guests.map(over_a_bad_network);
    let port = free_port();

    host.hosts_the_town_at(port);

    assert!(until(&mut [&mut host], |all| all[0]
        .scenario
        .game
        .world
        .contains_resource::<Net>()));

    for guest in &mut guests {
        guest.joins(&format!("127.0.0.1:{port}"));

        assert!(
            until(&mut [&mut host, guest], |all| all[1].stands("joined|")
                && all[1].sees_the_door_at(1.0)),
            "{}",
            guest.says()
        );
    }

    (host, guests)
}

fn follow(host: &mut Machine, guests: &mut [Machine], file: &str, door: f64) {
    host.goes_to_scene(file);

    let mut all: Vec<&mut Machine> = std::iter::once(host).chain(guests).collect();

    let others = all.len() - 1;

    let has_followed = until(&mut all, |all| {
        all.iter_mut()
            .all(|machine| machine.has_come_to(file, door) && machine.knows_others() == others)
    });

    let said: Vec<String> = all.iter().map(|machine| machine.says()).collect();

    assert!(has_followed, "{said:?}");
}

#[test]
fn two_who_joined_follow_the_host_from_scene_to_scene_and_see_each_other_in_each() {
    let (mut host, mut guests) =
        host_with_guests("following-host", ["following-one", "following-other"]);
    let port = host.net().address().expect("an address");
    let seats = |machine: &Machine| machine.net().plays_as();

    let before = guests.each_ref().map(seats);

    follow(&mut host, &mut guests, "cellar.toml", 5.0);
    follow(&mut host, &mut guests, "town.toml", 1.0);

    assert_eq!(guests.each_ref().map(seats), before);
    assert_eq!(host.net().address().expect("an address"), port);
    assert_eq!(host.net().peers().len(), 2);

    for guest in &guests {
        assert!(guest.stands("joined|"), "{}", guest.says());
    }
}

#[test]
fn what_was_told_of_the_scene_before_and_comes_late_changes_nothing() {
    let (mut host, mut guests) = host_with_guests("late-host", ["late-guest"]);

    follow(&mut host, &mut guests, "cellar.toml", 5.0);

    let [guest] = &mut guests;
    let stay = host.net().stay;

    host.is_told("opens", Said::Number(6.0));

    assert!(until(&mut [&mut host, guest], |all| all[1].sees_the_door_at(6.0)));

    guest.is_told_the_door_moved(&mut host, stay.wrapping_sub(1), 9.0);

    assert!(guest.sees_the_door_at(6.0));

    guest.is_told_the_door_moved(&mut host, stay, 9.0);

    assert!(until(&mut [&mut host, guest], |all| all[1].has_the_door_past(8.0)));
}

#[test]
fn steps_of_the_scene_before_are_not_taken_in_the_next_one() {
    let (mut host, mut guests) = host_with_guests("stepped-host", ["stepped-guest"]);

    follow(&mut host, &mut guests, "cellar.toml", 5.0);

    let [guest] = &mut guests;
    let stay = host.net().stay;

    guest.says_it_has_stepped(&mut host, stay.wrapping_sub(1), FAR_AHEAD);

    assert!(host.newest_step_taken() < FAR_AHEAD);

    guest.says_it_has_stepped(&mut host, stay, FAR_AHEAD);

    assert_eq!(host.newest_step_taken(), FAR_AHEAD);
}

#[test]
fn voices_are_passed_on_both_ways_after_the_scene_has_changed() {
    let (mut host, mut guests) = host_with_guests("voiced-host", ["voiced-guest"]);

    follow(&mut host, &mut guests, "cellar.toml", 5.0);

    let [guest] = &mut guests;

    assert!(hears_the_other(&mut host, guest));
    assert!(hears_the_other(guest, &mut host));
}

fn hears_the_other(speaks: &mut Machine, listens: &mut Machine) -> bool {
    let mut number = 0;

    listens.talkover().is_listening = true;

    until(&mut [speaks, listens], |all| {
        number += 1;
        all[0].talkover().said.push(Packed {
            number,
            ends: false,
            bytes: A_FRAME_OF_A_VOICE.to_vec(),
        });

        !all[1].talkover().heard.is_empty()
    })
}

#[test]
fn a_host_that_goes_on_again_while_a_joined_game_still_opens_is_followed_to_the_last() {
    let (mut host, mut guests) = host_with_guests("twice-host", ["twice-guest"]);
    let [guest] = &mut guests;

    guest.opening_takes = FRAMES_A_SCENE_TAKES_TO_OPEN;
    host.goes_to_scene("cellar.toml");

    assert!(until(&mut [&mut host, guest], |all| all[1].is_told_to_go()));

    follow(&mut host, &mut guests, "town.toml", 1.0);
}

#[test]
fn a_scene_opened_for_where_the_host_no_longer_is_is_never_gone_over_to() {
    let (mut host, mut guests) = host_with_guests("overtaken-host", ["overtaken-guest"]);
    let [guest] = &mut guests;

    guest.opening_takes = usize::MAX;
    host.goes_to_scene("cellar.toml");

    assert!(until(&mut [&mut host, guest], |all| all[1]
        .on_the_way
        .is_some()));

    let (_, to_the_cellar) = guest.on_the_way.take().expect("on the way");

    host.goes_to_scene("town.toml");

    assert!(until(&mut [&mut host, guest], |all| all[1]
        .on_the_way
        .is_some()));

    guest.goes_after_the_host(to_the_cellar);

    assert!(guest.plays("town.toml"));
    assert!(guest.is_told_to_go());

    guest.finishes_opening();

    assert!(until(&mut [&mut host, guest], |all| all[1]
        .has_come_to("town.toml", 1.0)));
}

#[test]
fn one_who_lacks_the_scene_is_let_go_where_they_were_while_the_other_follows() {
    let (mut host, mut guests) = host_with_guests("lacks-host", ["lacks-one", "lacks-other"]);
    let [has_it, lacks_it] = &mut guests;

    host.has_a_scene("vault.toml", 3.0);
    has_it.has_a_scene("vault.toml", 3.0);
    host.goes_to_scene("vault.toml");

    let is_parted = until(&mut [&mut host, has_it, lacks_it], |all| {
        all[1].has_come_to("vault.toml", 3.0)
            && all[2].stands("alone|no-such-scene|")
            && all[0].net().peers().len() == 1
    });

    assert!(is_parted, "{} and {}", has_it.says(), lacks_it.says());
    assert!(lacks_it.plays("town.toml"));
    assert!(lacks_it.sees_the_door_at(1.0));
}

#[test]
fn one_who_never_arrives_is_let_go_in_time_and_the_host_plays_on() {
    let (mut host, mut guests) = host_with_guests("never-host", ["never-guest"]);
    let [guest] = &mut guests;
    let waited = A_SCENE_IS_WAITED_FOR.as_millis() / super::A_FRAME.as_millis();

    guest.opening_takes = usize::MAX;
    host.goes_to_scene("cellar.toml");

    for _ in 0..waited / 2 {
        host.frame();
        guest.frame();
        sleep(Duration::from_millis(1));
    }

    assert_eq!(host.net().peers().len(), 1);
    assert!(guest.plays("town.toml"));

    let is_let_go = until(&mut [&mut host, guest], |all| {
        all[0].net().peers().is_empty()
    });

    assert!(is_let_go);

    guest.finishes_opening();

    assert!(
        until(&mut [&mut host, guest], |all| all[1]
            .stands("alone|host-left|")),
        "{}",
        guest.says()
    );
    assert!(host.stands("hosting|"));
    assert!(host.plays("cellar.toml"));
}

#[test]
fn a_host_whose_scene_fails_as_it_opens_stays_and_nobody_is_told_to_go() {
    let (mut host, mut guests) = host_with_guests("fails-host", ["fails-guest"]);
    let [guest] = &mut guests;

    host.fails_to_open = true;
    host.goes_to_scene("cellar.toml");

    for _ in 0..FRAMES_OF_A_WHILE {
        host.frame();
        guest.frame();

        assert!(!guest.is_told_to_go());

        sleep(Duration::from_millis(1));
    }

    assert!(host.plays("town.toml"));
    assert!(host.stands("hosting|"));
    assert_eq!(host.net().peers().len(), 1);

    follow(&mut host, &mut guests, "cellar.toml", 5.0);
}

#[test]
fn a_follower_whose_scene_fails_as_it_opens_is_left_where_they_were_and_alone() {
    let (mut host, mut guests) = host_with_guests("breaks-host", ["breaks-guest"]);
    let [guest] = &mut guests;

    guest.fails_to_open = true;
    host.goes_to_scene("cellar.toml");

    let is_left = until(&mut [&mut host, guest], |all| {
        all[1].stands("alone|not-opened|") && all[0].net().peers().is_empty()
    });

    assert!(is_left, "{}", guest.says());
    assert!(guest.plays("town.toml"));
    assert!(guest.sees_the_door_at(1.0));
}

#[test]
fn whom_the_host_muted_and_the_sides_of_voices_go_along_to_the_next_scene() {
    let (mut host, mut guests) = host_with_guests("hushed-host", ["hushed-guest"]);
    let [guest] = &mut guests;
    let guest_plays = guest.net().plays_as().expect("a player");

    let heard_by_the_host = |host: &mut Machine| {
        let world = &mut host.scenario.game.world;

        hears(world, &HeardByOthers::default(), None, guest_plays)
    };

    assert!(heard_by_the_host(&mut host));

    host.is_told("hush", Said::Count(guest_plays.number().into()));
    host.frame();

    assert!(!heard_by_the_host(&mut host));

    follow(&mut host, &mut guests, "cellar.toml", 5.0);

    assert!(!heard_by_the_host(&mut host));
}
