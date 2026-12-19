use std::{
    env,
    thread::sleep,
    time::{Duration, Instant},
};

use evdev::{
    AbsInfo, AbsoluteAxisCode as Axis, AbsoluteAxisEvent, AttributeSet, KeyCode, UinputAbsSetup,
    uinput::VirtualDevice,
};
use laurus_evdev::Pads;
use laurus_platform::{Event, Side};

const ASKED_FOR: &str = "LAURUS_VIRTUAL_PAD";
const A_LONG_WAIT: Duration = Duration::from_secs(5);

fn pad() -> VirtualDevice {
    let reach = AbsInfo::new(0, -32_768, 32_767, 0, 0, 0);
    let buttons: AttributeSet<KeyCode> = [KeyCode::BTN_SOUTH].into_iter().collect();

    [Axis::ABS_X, Axis::ABS_Y, Axis::ABS_RX, Axis::ABS_RY]
        .into_iter()
        .fold(
            VirtualDevice::builder()
                .expect("a virtual device")
                .name("laurus test pad"),
            |device, axis| {
                device
                    .with_absolute_axis(&UinputAbsSetup::new(axis, reach))
                    .expect("an axis")
            },
        )
        .with_keys(&buttons)
        .expect("buttons")
        .build()
        .expect("a virtual pad")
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

#[test]
fn a_pad_that_comes_is_heard_and_one_that_goes_lets_everything_go() {
    if env::var_os(ASKED_FOR).is_none() {
        return;
    }

    let mut pads = Pads::default();

    pads.pump(true, &mut Vec::new());

    let mut device = pad();
    let began = Instant::now();
    let leans = |right: f32| move |event: &Event| matches!(event, Event::PadStick { side: Side::Right, to } if (to.right - right).abs() < 0.01);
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
