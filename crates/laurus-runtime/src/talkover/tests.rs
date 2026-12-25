use std::{collections::BTreeMap, sync::Arc, thread::sleep, time::Duration};

use glam::{DVec3, Vec3};
use laurus_audio::{
    Desk, Ears, FRAMES_OF_TALK_A_SECOND, MadeUpMicrophones, MicrophoneStands, Mixer, Packed, RATE,
    desk_and_mixer,
};
use laurus_input::Player;
use laurus_net::{Conditions, Key};
use laurus_platform::{Event, Key as Pressed, Press};
use laurus_scene::{Name, Scene, Whole};
use laurus_script::{Faults, Script, Scripts};

use super::{
    HeardByOthers, NOBODY, ONE_SIDE, Talkover,
    talking::{Asked, MicrophoneShown, Talking, Trouble},
};
use crate::{
    game::Game,
    net::{
        Net, Role,
        talk::{Allowance, Talk, talk_goes_on_while_the_game_stands, talk_read, talk_written},
    },
    preferences::HowLoud,
};

const A_FRAME: Duration = Duration::from_millis(16);
const MOST_FRAMES: usize = 500;
const A_WHILE: usize = 60;
const A_SENTENCE: usize = 120;
const HEARD_AT_LEAST: f32 = 0.01;
const SPEAKERS: usize = 2;
const TWO_WHO_STAND: &str = r#"laurus = "scene"
version = 1

[talkover]
in_the_world = true
within = 30

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [400.0, 1.0, 400.0]

[entities.one]
place = {}
walker = {}
person.is_played = true

[entities.other]
place.at = [6.0, 0.0, 0.0]
walker = {}
person.player = 2
"#;

struct Seat {
    game: Game,
    talking: Talking,
    microphones: MadeUpMicrophones,
    desk: Desk,
    mixer: Mixer,
    asked: Asked<'static>,
    ears: Ears,
    how: BTreeMap<Player, HowLoud>,
    heard: Vec<f32>,
}

fn player(number: u8) -> Player {
    Player::numbered(number).expect("a player")
}

fn a_key(press: Press) -> Event {
    Event::Key {
        key: Pressed::KeyN,
        press,
    }
}

fn loud(samples: &[f32]) -> f32 {
    (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

fn reads_for_several(game: &mut Game) {
    game.world
        .resource_mut::<Scripts>()
        .read(
            "several.rhai",
            "fn begins() { if !joined() { asks_for_players(8); } }",
        )
        .expect("a script");
    game.world.spawn(Script {
        file: "several.rhai".to_owned(),
        ..Script::default()
    });
}

impl Seat {
    fn of(mut game: Game) -> Self {
        let microphones = MadeUpMicrophones::pitched(130.0);
        let (desk, mixer) = desk_and_mixer();
        let mut talking = Talking::default();

        talking.turned_by_hand();
        talking.through(Some(Arc::new(microphones.clone())));
        reads_for_several(&mut game);

        Self {
            game,
            talking,
            microphones,
            desk,
            mixer,
            asked: Asked {
                is_allowed: true,
                sends_what_sounds: true,
                loud: 1.0,
                named: None,
                may_be_open: true,
            },
            ears: Ears {
                at: DVec3::ZERO,
                ahead: Vec3::NEG_Z,
                up: Vec3::Y,
            },
            how: BTreeMap::new(),
            heard: Vec::new(),
        }
    }

    fn hosting() -> Self {
        let mut seat = Self::of(Game::default());

        seat.hosts();
        seat
    }

    fn hosts(&mut self) {
        let net = Net::of(Role::Hosts { port: 0 }, Key::new().expect("a key")).expect("hosting");

        self.game.world.insert_resource(net);
    }

    fn joining(host: &Self) -> Self {
        let mut seat = Self::of(Game::default());

        seat.joins(host);
        seat.asked.is_allowed = false;
        seat
    }

    fn joins(&mut self, host: &Self) {
        let hosting = host.game.world.resource::<Net>();
        let port = hosting.address().expect("an address").port();

        let net = Net::of(
            Role::Joins {
                at: ([127, 0, 0, 1], port).into(),
                expects: Some(hosting.key()),
            },
            Key::new().expect("a key"),
        )
        .expect("joining");

        self.game.world.insert_resource(net);
    }

    fn net(&mut self) -> &mut Net {
        self.game.world.resource_mut::<Net>().into_inner()
    }

    fn speaks(&mut self) {
        self.asked.is_allowed = true;
    }

    fn hears_voices_by(&mut self, how: HeardByOthers) {
        self.game.world.spawn((Whole, how));
    }

    fn who_speaks(&self) -> Vec<Player> {
        self.game
            .world
            .resource::<Talkover>()
            .speaking
            .keys()
            .copied()
            .collect()
    }

    fn turns(&mut self, events: Option<&[Event]>, passed: Duration) {
        self.talking
            .listens(&mut self.game.world, events, &self.asked, passed);
        self.game.advance(passed);
        self.is_heard(passed);
    }

    fn is_heard(&mut self, passed: Duration) {
        let how = &self.how;
        let mut samples = vec![0.0; (passed.as_secs_f64() * f64::from(RATE)) as usize * SPEAKERS];

        self.talking.hears_others(
            &mut self.game.world,
            Some(&mut self.desk),
            (&self.ears, 1.0),
            &[],
            |player| how.get(&player).copied().unwrap_or(HowLoud::AS_THEY_ARE),
            passed,
        );
        self.mixer.fill(&mut samples);
        self.heard.extend(samples);

        let faults = &self.game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
    }
}

fn all_for(seats: &mut [&mut Seat], frames: usize) {
    for _ in 0..frames {
        for seat in seats.iter_mut() {
            seat.turns(Some(&[]), A_FRAME);
        }

        sleep(Duration::from_millis(1));
    }
}

fn all_play(seats: &mut [&mut Seat]) {
    let others = seats.len() - 1;

    for _ in 0..MOST_FRAMES {
        all_for(seats, 1);

        let all_know = seats
            .iter()
            .all(|seat| seat.game.world.resource::<Net>().others_who_play().len() == others);

        if all_know {
            for seat in seats.iter_mut() {
                seat.heard.clear();
            }

            return;
        }
    }

    panic!("not all of them play");
}

fn plays_as(seat: &Seat) -> Player {
    seat.game
        .world
        .resource::<Net>()
        .plays_as()
        .expect("a number to play under")
}

fn hears_something(seat: &Seat) -> bool {
    loud(&seat.heard) > HEARD_AT_LEAST
}

fn three() -> [Seat; 3] {
    let host = Seat::hosting();
    let [mut one, mut other] = [Seat::joining(&host), Seat::joining(&host)];
    let mut host = host;

    host.asked.is_allowed = false;
    all_play(&mut [&mut host, &mut one, &mut other]);

    [host, one, other]
}

fn frames_of(numbers: impl IntoIterator<Item = u32>, bytes: &[u8]) -> Vec<Packed> {
    numbers
        .into_iter()
        .map(|number| Packed {
            number,
            ends: false,
            bytes: bytes.to_vec(),
        })
        .collect()
}

fn a_packed_voice() -> Vec<Packed> {
    let mut seat = Seat::hosting();

    let mut joined = Seat::joining(&seat);

    all_play(&mut [&mut seat, &mut joined]);

    let mut said = Vec::new();

    for _ in 0..A_WHILE {
        seat.talking
            .listens(&mut seat.game.world, Some(&[]), &seat.asked, A_FRAME);
        said.extend(
            seat.game
                .world
                .resource_mut::<Talkover>()
                .takes_what_was_said(),
        );
    }

    assert!(said.len() > 10);

    said
}

#[test]
fn one_who_joined_is_heard_by_the_host_and_by_every_other_but_not_by_themselves() {
    let [mut host, mut one, mut other] = three();

    one.speaks();
    all_for(&mut [&mut host, &mut one, &mut other], A_SENTENCE);

    let speaks = plays_as(&one);

    assert!(hears_something(&host), "{}", loud(&host.heard));
    assert!(hears_something(&other), "{}", loud(&other.heard));
    assert!(!hears_something(&one), "{}", loud(&one.heard));
    assert!(host.who_speaks().contains(&speaks));
    assert!(other.who_speaks().contains(&speaks));
}

#[test]
fn a_host_is_heard_by_whoever_joined() {
    let [mut host, mut one, mut other] = three();

    host.speaks();
    all_for(&mut [&mut host, &mut one, &mut other], A_SENTENCE);

    assert!(hears_something(&one));
    assert!(hears_something(&other));
    assert!(!hears_something(&host));
}

#[test]
fn only_those_of_a_side_hear_one_another_where_a_game_says_so() {
    let [mut host, mut one, mut other] = three();
    let speaks = plays_as(&one);

    host.hears_voices_by(HeardByOthers {
        heard_by: ONE_SIDE.to_owned(),
        ..HeardByOthers::default()
    });

    let sides = &mut host.game.world.resource_mut::<Talkover>().sides;

    sides.insert(Player::FIRST, "red".to_owned());
    sides.insert(speaks, "red".to_owned());
    one.speaks();
    all_for(&mut [&mut host, &mut one, &mut other], A_SENTENCE);

    assert!(hears_something(&host));
    assert!(!hears_something(&other), "{}", loud(&other.heard));
}

#[test]
fn nobody_is_heard_where_a_game_lets_nobody_be_and_one_it_muted_is_not() {
    let [mut host, mut one, mut other] = three();
    let speaks = plays_as(&one);

    host.game
        .world
        .resource_mut::<Talkover>()
        .muted
        .insert(speaks);
    one.speaks();
    all_for(&mut [&mut host, &mut one, &mut other], A_SENTENCE);

    assert!(!hears_something(&host));
    assert!(!hears_something(&other));

    host.game.world.resource_mut::<Talkover>().muted.clear();
    host.hears_voices_by(HeardByOthers {
        heard_by: NOBODY.to_owned(),
        ..HeardByOthers::default()
    });
    all_for(&mut [&mut host, &mut one, &mut other], A_SENTENCE);

    assert!(!hears_something(&host));
    assert!(!hears_something(&other));
}

#[test]
fn whoever_silences_another_hears_them_no_more_while_the_rest_do() {
    let [mut host, mut one, mut other] = three();
    let speaks = plays_as(&one);

    host.how.insert(
        speaks,
        HowLoud {
            is_silenced: true,
            loud: 1.0,
        },
    );
    one.speaks();
    all_for(&mut [&mut host, &mut one, &mut other], A_SENTENCE);

    assert!(!hears_something(&host));
    assert!(hears_something(&other));

    host.how.clear();
    host.heard.clear();
    all_for(&mut [&mut host, &mut one, &mut other], A_SENTENCE);

    assert!(hears_something(&host));
}

#[test]
fn one_set_softer_is_heard_softer() {
    let [mut host, mut one, mut other] = three();
    let speaks = plays_as(&one);

    host.how.insert(
        speaks,
        HowLoud {
            is_silenced: false,
            loud: 0.5,
        },
    );
    one.speaks();
    all_for(&mut [&mut host, &mut one, &mut other], A_SENTENCE);

    let share = loud(&host.heard) / loud(&other.heard);

    assert!((0.15..0.4).contains(&share), "{share}");
}

#[test]
fn every_network_made_worse_on_purpose_still_lets_a_voice_through() {
    for conditions in [Conditions::GOOD, Conditions::POOR, Conditions::FAR] {
        let mut host = Seat::hosting();

        let mut one = Seat::joining(&host);

        host.asked.is_allowed = false;
        host.net().goes_over(conditions);
        one.net().goes_over(conditions);
        all_play(&mut [&mut host, &mut one]);
        one.speaks();
        all_for(&mut [&mut host, &mut one], 2 * A_SENTENCE);

        assert!(
            hears_something(&host),
            "{conditions}: {}",
            loud(&host.heard)
        );
    }
}

#[test]
fn a_voice_is_as_loud_from_a_game_that_draws_seldom_as_from_one_that_draws_often() {
    let heard_from = |passed: Duration| {
        let mut host = Seat::hosting();

        let mut one = Seat::joining(&host);

        host.asked.is_allowed = false;
        all_play(&mut [&mut host, &mut one]);
        one.speaks();

        let mut due = Duration::ZERO;

        for _ in 0..375 {
            due += A_FRAME;

            if due >= passed {
                one.turns(Some(&[]), due);
                due = Duration::ZERO;
            }

            sleep(Duration::from_millis(1));
            host.turns(Some(&[]), A_FRAME);
        }

        loud(&host.heard)
    };

    let [often, seldom] = [A_FRAME, 6 * A_FRAME].map(heard_from);

    assert!(often > HEARD_AT_LEAST);
    assert!(
        (0.7..1.4).contains(&(seldom / often)),
        "{seldom} beside {often}"
    );
}

#[test]
fn one_who_joins_while_another_speaks_hears_them_from_there_on() {
    let mut host = Seat::hosting();

    let mut one = Seat::joining(&host);

    all_play(&mut [&mut host, &mut one]);
    all_for(&mut [&mut host, &mut one], A_SENTENCE);

    let mut late = Seat::joining(&host);

    all_play(&mut [&mut host, &mut one, &mut late]);
    all_for(&mut [&mut host, &mut one, &mut late], 2 * A_SENTENCE);

    assert!(hears_something(&late));
}

#[test]
fn a_microphone_nobody_allowed_is_never_opened_and_nothing_is_said_or_paid_for() {
    let [mut host, mut one, mut other] = three();

    all_for(&mut [&mut host, &mut one, &mut other], A_SENTENCE);

    for seat in [&host, &one, &other] {
        let talkover = seat.game.world.resource::<Talkover>();

        assert_eq!(seat.microphones.open_now(), 0);
        assert_eq!(seat.talking.shown(), None);
        assert!(!talkover.is_on);
        assert!(talkover.said.is_empty() && talkover.heard.is_empty());
        assert!(!seat.talking.holds_a_voice());
        assert!(seat.who_speaks().is_empty());
        assert!(seat.heard.iter().all(|sample| *sample == 0.0));
    }
}

#[test]
fn a_microphone_opens_only_while_someone_is_there_and_closes_at_once_when_it_is_not_to_be() {
    let mut host = Seat::hosting();

    host.turns(Some(&[]), A_FRAME);

    assert_eq!(host.microphones.open_now(), 0);

    let mut one = Seat::joining(&host);

    all_play(&mut [&mut host, &mut one]);
    all_for(&mut [&mut host, &mut one], 2);

    assert_eq!(host.microphones.open_now(), 1);

    host.asked.may_be_open = false;
    host.turns(Some(&[]), A_FRAME);

    assert_eq!(host.microphones.open_now(), 0);

    host.asked.may_be_open = true;
    host.turns(Some(&[]), A_FRAME);

    assert_eq!(host.microphones.open_now(), 1);

    host.asked.is_allowed = false;
    host.turns(Some(&[]), A_FRAME);

    assert_eq!(host.microphones.open_now(), 0);
    assert_eq!(host.talking.shown(), None);

    host.asked.is_allowed = true;
    host.turns(Some(&[]), A_FRAME);

    assert_eq!(host.microphones.open_now(), 1);

    host.game.world.remove_resource::<Net>();
    host.turns(Some(&[]), A_FRAME);

    assert_eq!(host.microphones.open_now(), 0);
}

#[test]
fn nothing_is_sent_until_the_action_is_held_and_it_is_shown_when_it_is() {
    let [mut host, mut one, mut other] = three();

    one.speaks();
    one.asked.sends_what_sounds = false;
    all_for(&mut [&mut host, &mut one, &mut other], A_WHILE);

    assert_eq!(one.talking.shown(), Some(MicrophoneShown::Open));
    assert!(!hears_something(&host));

    one.turns(Some(&[a_key(Press::Pressed)]), A_FRAME);
    all_for(&mut [&mut host, &mut one, &mut other], A_SENTENCE);

    assert_eq!(one.talking.shown(), Some(MicrophoneShown::HeardByOthers));
    assert!(hears_something(&host));

    one.turns(None, A_FRAME);
    all_for(&mut [&mut host, &mut one, &mut other], A_SENTENCE);

    assert_eq!(one.talking.shown(), Some(MicrophoneShown::Open));
    assert!(host.who_speaks().is_empty());
}

#[test]
fn who_tries_their_microphone_hears_themselves_and_nobody_else_does() {
    let [mut host, mut one, mut other] = three();

    one.speaks();
    one.talking.tries(true);
    all_for(&mut [&mut host, &mut one, &mut other], A_SENTENCE);

    assert_eq!(one.talking.shown(), Some(MicrophoneShown::Tried));
    assert!(hears_something(&one));
    assert!(!hears_something(&host) && !hears_something(&other));
    assert!(host.who_speaks().is_empty() && one.who_speaks().is_empty());
}

#[test]
fn one_who_is_alone_may_try_their_microphone_and_it_closes_by_itself() {
    let mut alone = Seat::of(Game::default());

    alone.talking.tries(true);
    alone.turns(Some(&[]), A_FRAME);

    assert_eq!(alone.microphones.open_now(), 1);

    all_for(&mut [&mut alone], 700);

    assert_eq!(alone.microphones.open_now(), 0);
}

#[test]
fn a_microphone_that_is_amiss_leaves_the_game_playing_and_says_so_until_it_is_there_again() {
    for amiss in [
        MicrophoneStands::NoServer,
        MicrophoneStands::NoneIsThere,
        MicrophoneStands::IsNotThere,
        MicrophoneStands::IsRefused,
        MicrophoneStands::IsGone,
    ] {
        let mut host = Seat::hosting();

        let mut one = Seat::joining(&host);

        all_play(&mut [&mut host, &mut one]);
        host.microphones.stands_as(amiss);
        all_for(&mut [&mut host, &mut one], A_WHILE);

        assert_eq!(host.talking.trouble(), Some(Trouble::Microphone(amiss)));
        assert_eq!(host.microphones.open_now(), 0);
        assert_eq!(host.talking.shown(), None);

        host.microphones.stands_as(MicrophoneStands::IsOpen);
        host.talking.tries_again_at_once();
        all_for(&mut [&mut host, &mut one], 2);

        assert_eq!(host.talking.trouble(), None);
        assert_eq!(host.microphones.open_now(), 1);
    }
}

#[test]
fn a_game_that_stands_while_its_menu_is_open_still_lets_voices_through() {
    let [mut host, mut one, mut other] = three();

    one.speaks();

    for _ in 0..A_SENTENCE {
        one.turns(Some(&[]), A_FRAME);
        host.talking
            .listens(&mut host.game.world, None, &host.asked, A_FRAME);
        talk_goes_on_while_the_game_stands(&mut host.game.world, A_FRAME);
        host.is_heard(A_FRAME);
        other.turns(Some(&[]), A_FRAME);
        sleep(Duration::from_millis(1));
    }

    assert!(hears_something(&host));
    assert!(hears_something(&other));

    all_for(&mut [&mut host, &mut one, &mut other], A_WHILE);

    assert_eq!(host.game.world.resource::<Net>().others_who_play().len(), 2);
}

#[test]
fn a_voice_in_the_world_is_softer_from_afar_and_unheard_past_its_reach() {
    let hears_from = |away: f64| {
        let begun = || {
            let mut game = Game::default();

            let scene = Scene::read(TWO_WHO_STAND, game.registry()).expect("a scene");

            game.begin(&scene).expect("it begins");
            game
        };
        let mut host = Seat::of(begun());

        host.hosts();
        host.asked.is_allowed = false;

        let mut one = Seat::of(begun());

        one.joins(&host);
        host.ears.at = DVec3::new(6.0 - away, 0.0, 0.0);
        all_play(&mut [&mut host, &mut one]);
        all_for(&mut [&mut host, &mut one], A_SENTENCE);

        loud(&host.heard)
    };

    let [near, far, past] = [2.0, 20.0, 60.0].map(hears_from);

    assert!(near > 3.0 * far, "{near} beside {far}");
    assert!(far > 0.0);
    assert!(past < far * 0.05, "{past} beside {far}");
}

#[test]
fn what_is_said_is_written_as_it_is_read_and_never_more_than_a_message_holds() {
    let said = a_packed_voice();
    let messages = talk_written(player(3), &said);

    let read: Vec<Talk> = messages
        .iter()
        .map(|message| talk_read(message).expect("a voice"))
        .collect();

    assert!(read.iter().all(|talk| talk.of == player(3)));
    assert!(read.iter().all(|talk| talk.frames.len() <= 8));

    let frames: Vec<Packed> = read.into_iter().flat_map(|talk| talk.frames).collect();

    assert_eq!(frames, said);
}

#[test]
fn what_is_no_voice_or_too_much_of_one_is_refused() {
    let frame = a_packed_voice()[0].bytes.clone();
    let [message] = &talk_written(player(2), &frames_of(0..8, &frame))[..] else {
        panic!("more than one message");
    };
    let another = [&(frame.len() as u16).to_le_bytes()[..], &frame].concat();
    let mut of_nobody = message.clone();

    of_nobody[0] = 200;

    assert!(talk_read(&[message.clone(), another].concat()).is_err());
    assert!(talk_read(&of_nobody).is_err());
    assert!(talk_read(&message[..message.len() - 1]).is_err());
    assert!(talk_read(&[2, 0, 0, 0, 0, 0, 0]).is_err());
}

#[test]
fn one_who_says_more_than_anyone_can_is_cut_down_to_what_one_can() {
    let mut allowance = Allowance::from(Duration::ZERO);
    let heap = frames_of(0..8, &[0; 60]);
    let mut let_through = 0;

    for millisecond in 0..10_000 {
        if allowance.lets_through(Duration::from_millis(millisecond), player(2), &heap) {
            let_through += heap.len();
        }
    }

    let most = FRAMES_OF_TALK_A_SECOND * 14;

    assert!(let_through >= FRAMES_OF_TALK_A_SECOND * 10, "{let_through}");
    assert!(let_through <= most, "{let_through}");
}

#[test]
fn a_script_tells_who_speaks_silences_one_for_all_and_never_turns_a_microphone_on() {
    let [mut host, mut one, mut other] = three();

    host.game
        .world
        .resource_mut::<Scripts>()
        .read(
            "warden.rhai",
            r#"
fn each_frame(seconds) {
    if who_speaks().len() > 0 && !microphone_is_on() {
        for player in who_speaks() { mute_voice(player, true); }
    }
}
"#,
        )
        .expect("a script");
    host.game.world.spawn(Script {
        file: "warden.rhai".to_owned(),
        ..Script::default()
    });
    one.speaks();
    all_for(&mut [&mut host, &mut one, &mut other], A_SENTENCE);

    let muted = &host.game.world.resource::<Talkover>().muted;

    assert!(muted.contains(&plays_as(&one)));
    assert_eq!(host.microphones.open_now(), 0);

    other.heard.clear();
    all_for(&mut [&mut host, &mut one, &mut other], A_WHILE);

    let later = &other.heard[other.heard.len() / 2..];

    assert!(loud(later) < HEARD_AT_LEAST);
}

#[test]
fn no_script_finds_the_microphone_among_the_settings_or_what_one_speaks_with_among_the_actions() {
    let mut seat = Seat::of(Game::default());

    seat.asked.is_allowed = false;
    seat.game
        .world
        .resource_mut::<Scripts>()
        .read(
            "sly.rhai",
            r#"
fn begins() {
    let did = 0;

    try { set_setting("microphone", true); did += 1; } catch {}
    try { set_setting("microphone_sends", "When you speak"); did += 1; } catch {}
    try { set_setting("microphone_volume", 2.0); did += 1; } catch {}
    try { set_setting("microphone_closes_in_the_background", false); did += 1; } catch {}
    try { bind("speak", "KeyW"); did += 1; } catch {}

    for action in actions() { if action.context == "talking" { did += 1; } }

    me.name = "did " + did;
}
"#,
        )
        .expect("a script");

    let sly = seat
        .game
        .world
        .spawn(Script {
            file: "sly.rhai".to_owned(),
            ..Script::default()
        })
        .id();

    all_for(&mut [&mut seat], 3);

    assert_eq!(
        seat.game.world.get::<Name>(sly).map(|name| name.0.as_str()),
        Some("did 0")
    );
}

#[test]
fn nothing_said_or_heard_is_held_past_the_frame_it_was_passed_on_in() {
    let [mut host, mut one, mut other] = three();

    one.speaks();

    for _ in 0..A_SENTENCE {
        all_for(&mut [&mut host, &mut one, &mut other], 1);

        for seat in [&host, &one, &other] {
            let talkover = seat.game.world.resource::<Talkover>();

            assert!(talkover.said.is_empty() && talkover.heard.is_empty());
        }
    }
}

#[test]
#[ignore = "prints what voices take of the network"]
fn what_voices_of_eight_take_of_the_network() {
    let mut host = Seat::hosting();

    let mut others: Vec<Seat> = (0..7).map(|_| Seat::joining(&host)).collect();

    let mut seats: Vec<&mut Seat> = [&mut host].into_iter().chain(&mut others).collect();

    all_play(&mut seats);

    let sent = |seats: &[&mut Seat]| -> Vec<_> {
        seats
            .iter()
            .map(|seat| seat.game.world.resource::<Net>().traffic())
            .collect()
    };
    let before = sent(&seats);

    all_for(&mut seats, 188);

    let quiet = sent(&seats);

    for seat in &mut seats {
        seat.speaks();
    }

    all_for(&mut seats, 188);

    let loud = sent(&seats);

    println!("before {:?}\nquiet {:?}\nloud {:?}", before, quiet, loud);
}
