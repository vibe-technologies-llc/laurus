use std::{
    env,
    fs::{self, File},
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

use evdev::{
    AbsInfo, AbsoluteAxisCode, AbsoluteAxisEvent, AttributeSet, BusType, InputId, KeyCode,
    KeyEvent, UinputAbsSetup, uinput::VirtualDevice,
};
use laurus_evdev::Pads;
use laurus_platform::{Gamepads as _, PadButton, PadId};
use laurus_runtime::{
    Bound, Event, Game, Makes, Player, Press, Scenario, Stage, Validation, without_a_window,
};
use laurus_scene::{Id, Known, Place};

use crate::{gpu_is_skipped, staging::Scratch};

const ASKED_FOR: &str = "LAURUS_VIRTUAL_PAD";
const ONE_AT_A_TIME: &str = "laurus-virtual-pad";
const A_LONG_WAIT: Duration = Duration::from_secs(5);
const A_FRAME: Duration = Duration::from_millis(17);
const SCENE: &str = r#"
laurus = "scene"
version = 1

[entities.one]
place = {}

[entities.two]
place = {}

[entities.race]
script.file = "race.rhai"
"#;
const RACES: &str = r#"
fn begins() {
    asks_for_players(2);
    asks("go", "PadLeftStickLeft", "PadLeftStickRight");
}

fn joins(player) {
    let cart = find("two");

    cart.place.at.z += 1;
}

fn each_step(seconds) {
    let one = find("one");
    let two = find("two");

    one.place.at.x += along("go", 1);
    two.place.at.x += along("go", 2);
}
"#;

fn racing() -> Scratch {
    let scratch = Scratch::with_a_scene();

    fs::write(scratch.path("scene.toml"), SCENE).expect("a scene");
    fs::write(scratch.path("race.rhai"), RACES).expect("a script");

    scratch
}

fn place(game: &Game, of: &str) -> [f64; 3] {
    let world = &game.world;
    let entity = world
        .resource::<Known>()
        .entity(&Id::new(of).expect("an id"))
        .expect("it is known");

    world.get::<Place>(entity).expect("it is placed").at
}

fn virtual_pad(version: u16) -> VirtualDevice {
    let reach = AbsInfo::new(0, -32_768, 32_767, 0, 0, 0);
    let buttons: AttributeSet<KeyCode> = [KeyCode::BTN_SOUTH].into_iter().collect();

    VirtualDevice::builder()
        .expect("a virtual device")
        .name("laurus test pad")
        .input_id(InputId::new(BusType::BUS_USB, 0x1209, 0xfff4, version))
        .with_absolute_axis(&UinputAbsSetup::new(AbsoluteAxisCode::ABS_X, reach))
        .expect("an axis")
        .with_absolute_axis(&UinputAbsSetup::new(AbsoluteAxisCode::ABS_Y, reach))
        .expect("an axis")
        .with_keys(&buttons)
        .expect("buttons")
        .build()
        .expect("a virtual pad")
}

struct Played {
    scenario: Scenario,
    pads: Pads,
}

impl Played {
    fn goes_on(&mut self) -> Vec<Event> {
        let mut events = Vec::new();

        sleep(A_FRAME);
        self.pads.pump(true, &mut events);
        self.scenario.advance(A_FRAME, &events);

        events
    }

    fn until(&mut self, what: &str, mut is_so: impl FnMut(&mut Self) -> bool) {
        let began = Instant::now();

        while !is_so(self) {
            assert!(began.elapsed() < A_LONG_WAIT, "{what}");
        }
    }

    fn until_it_is_pressed(&mut self, device: &mut VirtualDevice) {
        self.until("a button is not heard", |played| {
            for value in [1, 0] {
                device
                    .emit(&[*KeyEvent::new(KeyCode::BTN_SOUTH, value)])
                    .expect("a button that is pressed");
            }

            played.goes_on().iter().any(|event| {
                matches!(
                    event,
                    Event::PadButton {
                        press: Press::Pressed,
                        ..
                    }
                )
            })
        });
    }
}

fn leans(device: &mut VirtualDevice, to: i32) {
    device
        .emit(&[*AbsoluteAxisEvent::new(AbsoluteAxisCode::ABS_X, to)])
        .expect("a stick that leans");
}

#[test]
fn two_of_the_kernels_pads_drive_two_things_apart_and_one_unplugged_drives_on_once_it_is_back() {
    if env::var_os(ASKED_FOR).is_none() {
        return;
    }

    let turn = File::create(Path::new(env!("CARGO_TARGET_TMPDIR")).join(ONE_AT_A_TIME))
        .expect("a file to wait by");

    turn.lock().expect("a turn");

    let scratch = racing();
    let scenario = Scenario::open(
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a race");

    let [mut first, mut second] = [1, 2].map(virtual_pad);
    let mut played = Played {
        scenario,
        pads: Pads::default(),
    };

    played.until_it_is_pressed(&mut first);
    played.until_it_is_pressed(&mut second);
    leans(&mut first, 32_767);
    leans(&mut second, -32_768);
    played.until("they do not move apart", |played| {
        played.goes_on();

        place(&played.scenario.game, "one")[0] > 5.0
            && place(&played.scenario.game, "two")[0] < -5.0
    });

    drop(second);
    played.until("a pad that is gone is not told", |played| {
        played
            .goes_on()
            .iter()
            .any(|event| matches!(event, Event::PadGone { .. }))
    });

    let left_at = place(&played.scenario.game, "two")[0];

    for _ in 0..5 {
        played.goes_on();
    }

    assert_eq!(place(&played.scenario.game, "two")[0], left_at);

    let mut second = virtual_pad(2);

    played.until("a pad that is back drives nothing", |played| {
        leans(&mut second, 30_000);
        leans(&mut second, 32_767);
        played.goes_on();

        place(&played.scenario.game, "two")[0] > left_at + 5.0
    });

    assert_eq!(place(&played.scenario.game, "two")[2], 1.0);
}

fn game_after(stage: &Stage) -> Game {
    Makes::from(|| Ok(Game::default()))
        .another_after(&stage.game)
        .expect("a game")
}

#[test]
fn who_plays_stays_as_a_scene_starts_over_and_as_one_comes_back() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = racing();
    let gpu = without_a_window(Validation::of_this_build())
        .expect("a device")
        .compiling_once_used();

    let opened = || {
        Stage::open(
            &gpu,
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a stage")
    };
    let slot = Id::new("halfway").expect("an id");

    let mut stage = opened();

    let controls = |stage: &mut Stage, does: &dyn Fn(&mut Bound)| {
        does(&mut stage.game.world.resource_mut::<Bound>());
        stage.advance(A_FRAME);
    };
    let taps = |pad: u64| {
        move |bound: &mut Bound| {
            for press in [Press::Pressed, Press::Released] {
                bound.0.hear(&Event::PadButton {
                    pad: PadId(pad),
                    button: PadButton::South,
                    press,
                });
            }
        }
    };

    controls(&mut stage, &taps(1));
    controls(&mut stage, &taps(2));

    assert_eq!(place(&stage.game, "two")[2], 1.0);

    stage.save(&slot, None).expect("it is being saved");
    stage.wait_for_its_saves().expect("it is saved");
    stage
        .start_over(game_after(&stage))
        .expect("it starts over");
    stage.advance(A_FRAME);

    assert_eq!(place(&stage.game, "two")[2], 1.0, "they are told of again");

    stage
        .load(&slot, game_after(&stage))
        .expect("it comes back");
    stage.advance(A_FRAME);

    assert_eq!(place(&stage.game, "two")[2], 2.0);

    let mut again = opened();

    again.load(&slot, Game::default()).expect("it comes back");
    controls(&mut again, &taps(1));

    assert_eq!(place(&again.game, "two")[2], 1.0, "nobody else is there");

    controls(&mut again, &taps(2));

    assert_eq!(place(&again.game, "two")[2], 2.0);

    let controls = &again.game.world.resource::<Bound>().0;

    assert_eq!(Player::numbered(2), Some(controls.most_players()));
}
