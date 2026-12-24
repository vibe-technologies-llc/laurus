use std::{
    env,
    fs::File,
    path::Path,
    process::{self, Command},
    sync::mpsc::{Receiver, channel},
    thread::{sleep, spawn},
    time::{Duration, Instant},
};

use evdev::{
    AbsInfo, AbsoluteAxisCode as Axis, AbsoluteAxisEvent, AttributeSet, BusType, Device,
    EventSummary, FFEffectCode, FFEffectKind, InputId, KeyCode, KeyEvent, SynchronizationCode,
    SynchronizationEvent, UInputCode, UinputAbsSetup, uinput::VirtualDevice,
};
use laurus_evdev::Pads;
use laurus_platform::{
    Event, Gamepads as _, PadButton, PadId, PadModel, PadPart, Press, Rumble, Side, Wire, Wiring,
    Wirings,
};

const ASKED_FOR: &str = "LAURUS_VIRTUAL_PAD";
const RUMBLES_AND_DIES: &str = "rumbles-and-dies";
const ONE_AT_A_TIME: &str = "laurus-virtual-pad";
pub const A_LONG_WAIT: Duration = Duration::from_secs(5);
const A_SLOW_ANSWER: Duration = Duration::from_millis(400);
const WIRED: PadModel = PadModel {
    vendor: 0x1209,
    product: 0xfff1,
    version: 1,
};
const KNOWN: PadModel = PadModel {
    vendor: 0x1209,
    product: 0xfff4,
    version: 1,
};

#[derive(Debug, PartialEq)]
enum Felt {
    Taken { low: u16, high: u16, lasts: u16 },
    Played(i32),
    Erased,
}

struct Plugged {
    moves: Device,
    feels: Receiver<Felt>,
}

pub fn alone_with_the_pads() -> Option<File> {
    env::var_os(ASKED_FOR)?;

    let file = File::create(Path::new(env!("CARGO_TARGET_TMPDIR")).join(ONE_AT_A_TIME))
        .expect("a file to wait by");

    file.lock().expect("a turn");

    Some(file)
}

fn pad_with(buttons: &[KeyCode], model: PadModel, rumbles: bool) -> VirtualDevice {
    let reach = AbsInfo::new(0, -32_768, 32_767, 0, 0, 0);
    let buttons: AttributeSet<KeyCode> = buttons.iter().copied().collect();
    let effects: AttributeSet<FFEffectCode> = [FFEffectCode::FF_RUMBLE].into_iter().collect();

    let device = [Axis::ABS_X, Axis::ABS_Y, Axis::ABS_RX, Axis::ABS_RY]
        .into_iter()
        .fold(
            VirtualDevice::builder()
                .expect("a virtual device")
                .name("laurus test pad")
                .input_id(InputId::new(
                    BusType::BUS_USB,
                    model.vendor,
                    model.product,
                    model.version,
                )),
            |device, axis| {
                device
                    .with_absolute_axis(&UinputAbsSetup::new(axis, reach))
                    .expect("an axis")
            },
        )
        .with_keys(&buttons)
        .expect("buttons");

    if rumbles {
        device
            .with_ff(&effects)
            .expect("effects")
            .with_ff_effects_max(4)
            .build()
    } else {
        device.build()
    }
    .expect("a virtual pad")
}

fn pad() -> VirtualDevice {
    pad_with(
        &[KeyCode::BTN_SOUTH],
        PadModel {
            vendor: 0x1209,
            product: 0xfff0,
            version: 1,
        },
        false,
    )
}

fn feels(mut device: VirtualDevice, tells: impl Fn(Felt)) {
    let mut is_slow = true;

    loop {
        let events: Vec<_> = device
            .fetch_events()
            .expect("what is asked of it")
            .collect();

        for event in events {
            match event.destructure() {
                EventSummary::UInput(event, UInputCode::UI_FF_UPLOAD, _) => {
                    if is_slow {
                        sleep(A_SLOW_ANSWER);
                        is_slow = false;
                    }

                    let effect = device.process_ff_upload(event).expect("an effect").effect();

                    if let FFEffectKind::Rumble {
                        strong_magnitude,
                        weak_magnitude,
                    } = effect.kind
                    {
                        tells(Felt::Taken {
                            low: strong_magnitude,
                            high: weak_magnitude,
                            lasts: effect.replay.length,
                        });
                    }
                }

                EventSummary::UInput(event, UInputCode::UI_FF_ERASE, _) => {
                    device.process_ff_erase(event).expect("an effect");
                    tells(Felt::Erased);
                }

                EventSummary::ForceFeedback(_, _, times) => tells(Felt::Played(times)),

                _ => {}
            }
        }
    }
}

impl Plugged {
    fn one_that_rumbles() -> Self {
        let mut device = pad_with(
            &[KeyCode::BTN_SOUTH],
            PadModel {
                vendor: 0x1209,
                product: 0xfff2,
                version: 1,
            },
            true,
        );
        let began = Instant::now();

        let moves = loop {
            let node = device
                .enumerate_dev_nodes_blocking()
                .expect("its nodes")
                .flatten()
                .next();

            if let Some(node) = node
                && let Ok(moves) = Device::open(node)
            {
                break moves;
            }

            assert!(began.elapsed() < A_LONG_WAIT, "it may not be moved");

            sleep(Duration::from_millis(20));
        };
        let (tells, felt) = channel();

        spawn(move || {
            feels(device, |felt| {
                tells.send(felt).ok();
            });
        });

        Self { moves, feels: felt }
    }

    fn taps(&mut self) {
        for value in [1, 0] {
            self.moves
                .send_events(&[
                    *KeyEvent::new(KeyCode::BTN_SOUTH, value),
                    *SynchronizationEvent::new(SynchronizationCode::SYN_REPORT, 0),
                ])
                .expect("a button that is pressed");
        }
    }

    fn felt(&self) -> Felt {
        self.feels
            .recv_timeout(A_LONG_WAIT)
            .expect("something felt")
    }
}

fn heard(pads: &mut Pads, what: impl Fn(&Event) -> bool) -> bool {
    let began = Instant::now();
    let mut events = Vec::new();

    while began.elapsed() < A_LONG_WAIT {
        pads.pump(true, &mut events);

        if events.iter().any(&what) {
            return true;
        }

        sleep(Duration::from_millis(5));
    }

    false
}

const fn is_pressed(event: &Event) -> bool {
    matches!(
        event,
        Event::PadButton {
            button: PadButton::South,
            press: Press::Pressed,
            ..
        }
    )
}

pub fn pressed_on(pads: &mut Pads, mut taps: impl FnMut()) -> PadId {
    let began = Instant::now();

    loop {
        let mut events = Vec::new();

        taps();
        sleep(Duration::from_millis(50));
        pads.pump(true, &mut events);

        let pressed = events.iter().find(|event| is_pressed(event));

        if let Some(pad) = pressed.and_then(Event::struck_on) {
            return pad;
        }

        assert!(began.elapsed() < A_LONG_WAIT, "{events:?}");
    }
}

pub fn emits(device: &mut VirtualDevice, code: KeyCode) {
    for value in [1, 0] {
        device
            .emit(&[*KeyEvent::new(code, value)])
            .expect("a button that is pressed");
    }
}

#[test]
fn a_pad_that_comes_is_heard_and_one_that_goes_lets_everything_go() {
    let Some(_turn) = alone_with_the_pads() else {
        return;
    };

    let mut pads = Pads::default();

    pads.pump(true, &mut Vec::new());

    let mut device = pad();
    let began = Instant::now();
    let leans = |right: f32| move |event: &Event| matches!(event, Event::PadStick { side: Side::Right, to, .. } if (to.right - right).abs() < 0.01);
    let mut is_there = false;

    while !is_there && began.elapsed() < A_LONG_WAIT {
        let mut events = Vec::new();

        for value in [8_192, 16_384] {
            device
                .emit(&[*AbsoluteAxisEvent::new(Axis::ABS_RX, value)])
                .expect("a stick that moves");
        }

        sleep(Duration::from_millis(50));
        pads.pump(true, &mut events);
        is_there = events.iter().any(leans(0.5));
    }

    assert!(is_there, "the stick is not heard");

    drop(device);

    assert!(heard(&mut pads, leans(0.0)), "the stick stays where it was");
}

#[test]
fn a_pad_rumbles_without_a_frame_waiting_and_falls_still_as_it_is_let_go() {
    let Some(_turn) = alone_with_the_pads() else {
        return;
    };

    let mut pads = Pads::default();
    let mut plugged = Plugged::one_that_rumbles();

    let pad = pressed_on(&mut pads, || plugged.taps());

    pads.rumble(PadId(u64::MAX), Rumble::new(1.0, 1.0, 9.0));

    let began = Instant::now();

    pads.rumble(pad, Rumble::new(1.0, 0.0, 2.0));

    let waited = began.elapsed();

    assert!(waited < A_SLOW_ANSWER / 4, "{waited:?}");
    assert_eq!(
        plugged.felt(),
        Felt::Taken {
            low: u16::MAX,
            high: 0,
            lasts: 2_000
        }
    );
    assert_eq!(plugged.felt(), Felt::Played(1));

    pads.rumble(pad, Rumble::new(0.0, 1.0, 30.0));

    assert_eq!(
        plugged.felt(),
        Felt::Taken {
            low: 0,
            high: u16::MAX,
            lasts: 30_000
        }
    );
    assert_eq!(plugged.felt(), Felt::Played(1));

    pads.rumble(pad, Rumble::NOTHING);

    assert_eq!(plugged.felt(), Felt::Played(0));

    pads.rumble(pad, Rumble::new(0.0, 1.0, 30.0));

    assert!(matches!(plugged.felt(), Felt::Taken { .. }));
    assert_eq!(plugged.felt(), Felt::Played(1));

    drop(pads);

    assert_eq!(plugged.felt(), Felt::Played(0));
    assert_eq!(plugged.felt(), Felt::Erased);
}

#[test]
fn rumbles_and_dies() {
    if env::var(ASKED_FOR).as_deref() != Ok(RUMBLES_AND_DIES) {
        return;
    }

    let mut pads = Pads::default();

    let pad = pressed_on(&mut pads, || {});

    pads.rumble(pad, Rumble::new(1.0, 1.0, 30.0));
    sleep(A_SLOW_ANSWER * 2);
    process::abort();
}

#[test]
fn a_pad_falls_still_when_the_game_that_shook_it_crashes() {
    let Some(_turn) = alone_with_the_pads() else {
        return;
    };

    let mut plugged = Plugged::one_that_rumbles();

    let mut game = Command::new(env::current_exe().expect("this program"))
        .args(["--exact", "virtual_pad::rumbles_and_dies"])
        .env(ASKED_FOR, RUMBLES_AND_DIES)
        .spawn()
        .expect("a game");
    let began = Instant::now();

    while plugged.feels.try_recv().is_err() {
        assert!(began.elapsed() < A_LONG_WAIT, "nothing rumbles");

        plugged.taps();
        sleep(Duration::from_millis(50));
    }

    assert_eq!(plugged.felt(), Felt::Played(1));
    assert!(!game.wait().expect("it ends").success());
    assert_eq!(plugged.felt(), Felt::Played(0));
    assert_eq!(plugged.felt(), Felt::Erased);
}

#[test]
fn a_pad_the_kernel_does_not_know_is_asked_about_and_heard_once_it_is_named() {
    let Some(_turn) = alone_with_the_pads() else {
        return;
    };

    let second = KeyCode::BTN_THUMB;
    let wire = Wire::Button { number: second.0 };
    let mut pads = Pads::default();
    let mut device = pad_with(&[KeyCode::BTN_TRIGGER, second], WIRED, false);

    let mut taps = || {
        for value in [1, 0] {
            device
                .emit(&[*KeyEvent::new(second, value)])
                .expect("a button that is pressed");
        }
    };
    let began = Instant::now();
    let mut events = Vec::new();

    let is_struck = |event: &Event| {
        matches!(
            event,
            Event::PadWired {
                model: WIRED,
                wire: struck,
                press: Press::Pressed,
                ..
            } if *struck == wire
        )
    };

    while !events.iter().any(is_struck) {
        assert!(began.elapsed() < A_LONG_WAIT, "{events:?}");

        taps();
        sleep(Duration::from_millis(50));
        pads.pump(true, &mut events);
    }

    assert!(!events.iter().any(is_pressed), "{events:?}");
    assert!(pads.wired().iter().any(|pad| pad.model == WIRED));

    let named = Wiring::from([(PadPart::Button(PadButton::South), wire)]);

    pads.are_wired_as([(WIRED, named)].into());

    let pad = pressed_on(&mut pads, taps);

    assert!(events.contains(&Event::PadCame { pad }), "{events:?}");
    assert!(!events.contains(&Event::PadGone { pad }), "{events:?}");
    assert!(pads.wired().iter().any(|pad| pad.model == WIRED));
}

fn is_wired_by(wire: Wire) -> impl Fn(&Event) -> bool {
    move |event| {
        matches!(
            event,
            Event::PadWired { model: KNOWN, wire: struck, press: Press::Pressed, .. } if *struck == wire
        )
    }
}

fn pressed_by_tapping(pads: &mut Pads, device: &mut VirtualDevice, code: KeyCode) -> bool {
    let mut events = Vec::new();

    for _ in 0..4 {
        emits(device, code);
        sleep(Duration::from_millis(50));
        pads.pump(true, &mut events);
    }

    events.iter().any(is_pressed)
}

#[test]
fn a_pad_the_kernel_knows_is_read_by_what_a_person_named_and_by_the_drivers_once_forgotten() {
    let Some(_turn) = alone_with_the_pads() else {
        return;
    };

    let drivers = KeyCode::BTN_SOUTH;
    let persons = KeyCode::BTN_EAST;
    let mut pads = Pads::default();

    let mut device = pad_with(&[drivers, persons], KNOWN, false);

    let pad = pressed_on(&mut pads, || emits(&mut device, drivers));

    assert!(
        pads.wired()
            .iter()
            .any(|pad| pad.model == KNOWN && pad.is_known)
    );
    assert!(!pressed_by_tapping(&mut pads, &mut device, persons));

    let mut events = Vec::new();

    emits(&mut device, persons);
    sleep(Duration::from_millis(50));
    pads.pump(true, &mut events);

    assert!(
        events
            .iter()
            .any(is_wired_by(Wire::Button { number: persons.0 })),
        "{events:?}"
    );

    let named = Wiring::from([(
        PadPart::Button(PadButton::South),
        Wire::Button { number: persons.0 },
    )]);

    pads.are_wired_as([(KNOWN, named)].into());

    assert_eq!(pressed_on(&mut pads, || emits(&mut device, persons)), pad);
    assert!(!pressed_by_tapping(&mut pads, &mut device, drivers));
    assert!(
        pads.wired()
            .iter()
            .any(|pad| pad.model == KNOWN && pad.is_known)
    );

    pads.are_wired_as(Wirings::new());

    assert_eq!(pressed_on(&mut pads, || emits(&mut device, drivers)), pad);
    assert!(!pressed_by_tapping(&mut pads, &mut device, persons));
}

fn one_of_two(version: u16) -> VirtualDevice {
    pad_with(
        &[KeyCode::BTN_SOUTH],
        PadModel {
            vendor: 0x1209,
            product: 0xfff3,
            version,
        },
        false,
    )
}

#[test]
fn two_pads_are_told_apart_and_one_that_comes_back_has_the_number_it_had() {
    let Some(_turn) = alone_with_the_pads() else {
        return;
    };

    let [mut first, mut second] = [1, 2].map(one_of_two);
    let mut pads = Pads::default();

    let [of_the_first, of_the_second] = [&mut first, &mut second]
        .map(|device| pressed_on(&mut pads, || emits(device, KeyCode::BTN_SOUTH)));

    assert_ne!(of_the_first, of_the_second);
    assert!(
        [of_the_first, of_the_second]
            .iter()
            .all(|pad| pads.there().contains(pad))
    );

    drop(first);

    let is_told_gone = |event: &Event| *event == Event::PadGone { pad: of_the_first };

    assert!(heard(&mut pads, is_told_gone));
    assert!(!pads.there().contains(&of_the_first));

    let mut first = one_of_two(1);

    assert_eq!(
        pressed_on(&mut pads, || emits(&mut first, KeyCode::BTN_SOUTH)),
        of_the_first
    );
    assert_eq!(
        pressed_on(&mut pads, || emits(&mut second, KeyCode::BTN_SOUTH)),
        of_the_second
    );
}
