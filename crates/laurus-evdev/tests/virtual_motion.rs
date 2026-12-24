use std::{
    f32::consts::PI,
    fs::{self, File},
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process,
    thread::sleep,
    time::{Duration, Instant},
};

use evdev::{
    AbsInfo, AbsoluteAxisCode as Axis, AbsoluteAxisEvent, AttributeSet, BusType, InputId, KeyCode,
    MiscCode, MiscEvent, PropType, UinputAbsSetup, uinput::VirtualDevice,
};
use laurus_evdev::Pads;
use laurus_platform::{Event, Gamepads as _, Motion, PadId};

use crate::virtual_pad::{A_LONG_WAIT, alone_with_the_pads, emits, pressed_on};

const IN_A_G: i32 = 8192;
const IN_A_DEGREE: i32 = 1024;
const EVERY: Duration = Duration::from_micros(4_000);

fn made() -> InputId {
    InputId::new(BusType::BUS_USB, 0x1209, 0xfff5, 1)
}

fn pad() -> VirtualDevice {
    let buttons: AttributeSet<KeyCode> = [KeyCode::BTN_SOUTH].into_iter().collect();

    VirtualDevice::builder()
        .expect("a virtual device")
        .name("laurus test pad")
        .input_id(made())
        .with_keys(&buttons)
        .expect("buttons")
        .build()
        .expect("a virtual pad")
}

fn motion() -> VirtualDevice {
    let properties: AttributeSet<PropType> = [PropType::ACCELEROMETER].into_iter().collect();
    let stamps: AttributeSet<MiscCode> = [MiscCode::MSC_TIMESTAMP].into_iter().collect();
    let axes = [
        (Axis::ABS_X, IN_A_G),
        (Axis::ABS_Y, IN_A_G),
        (Axis::ABS_Z, IN_A_G),
        (Axis::ABS_RX, IN_A_DEGREE),
        (Axis::ABS_RY, IN_A_DEGREE),
        (Axis::ABS_RZ, IN_A_DEGREE),
    ];

    axes.into_iter()
        .fold(
            VirtualDevice::builder()
                .expect("a virtual device")
                .name("laurus test pad motion")
                .input_id(made()),
            |device, (axis, in_one)| {
                let reach = AbsInfo::new(0, -2_097_152, 2_097_152, 0, 0, in_one);

                device
                    .with_absolute_axis(&UinputAbsSetup::new(axis, reach))
                    .expect("an axis")
            },
        )
        .with_properties(&properties)
        .expect("properties")
        .with_msc(&stamps)
        .expect("a clock")
        .build()
        .expect("a virtual sensor")
}

struct Described(PathBuf);

impl Described {
    fn nowhere() -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("laurus-described-{}", process::id()));

        fs::create_dir_all(folder.join("devices")).expect("a folder");
        fs::create_dir_all(folder.join("described")).expect("a folder");

        Self(folder)
    }

    fn finds(&self, device: &mut VirtualDevice, unique: &str) {
        let said_by_the_kernel = device.get_syspath().expect("where it is described");
        let began = Instant::now();

        let node = loop {
            let node = device
                .enumerate_dev_nodes_blocking()
                .expect("its nodes")
                .flatten()
                .next();

            if let Some(node) = node
                && File::open(&node).is_ok()
            {
                break node;
            }

            assert!(began.elapsed() < A_LONG_WAIT, "it may not be read");

            sleep(Duration::from_millis(20));
        };
        let name = node.file_name().expect("its name");
        let described = self.0.join("described").join(name).join("device");

        fs::create_dir_all(described.join("capabilities")).expect("a folder");

        for file in ["properties", "capabilities/key", "capabilities/abs"] {
            let said = fs::read_to_string(said_by_the_kernel.join(file)).expect("what it can");

            fs::write(described.join(file), said).expect("a file");
        }

        fs::write(described.join("uniq"), format!("{unique}\n")).expect("a file");
        symlink(&node, self.0.join("devices").join(name)).expect("a node");
    }

    fn loses_what_is_gone(&self) {
        for entry in fs::read_dir(self.0.join("devices"))
            .expect("nodes")
            .flatten()
        {
            if !entry.path().exists() {
                fs::remove_file(entry.path()).expect("a node that is gone");
            }
        }
    }
}

impl Drop for Described {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn turns(device: &mut VirtualDevice, degrees_a_second: i32, sample: u32) {
    let stamp = (EVERY * sample).as_micros() as i32;

    device
        .emit(&[
            *AbsoluteAxisEvent::new(Axis::ABS_Y, IN_A_G),
            *AbsoluteAxisEvent::new(Axis::ABS_RY, degrees_a_second * IN_A_DEGREE),
            *MiscEvent::new(MiscCode::MSC_TIMESTAMP, stamp),
        ])
        .expect("a pad that turns");
}

fn moved(events: &[Event], by: PadId) -> Vec<Motion> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::PadMoved { pad, motion } if *pad == by => Some(*motion),
            _ => None,
        })
        .collect()
}

#[test]
fn two_pads_of_one_make_are_each_felt_by_their_own_motion_and_only_while_it_is_wanted() {
    let Some(_turn) = alone_with_the_pads() else {
        return;
    };

    let described = Described::nowhere();
    let mut second_moves = motion();
    let mut first = pad();
    let mut first_moves = motion();
    let mut second = pad();

    for (device, unique) in [
        (&mut second_moves, "bb"),
        (&mut first, "aa"),
        (&mut first_moves, "aa"),
        (&mut second, "bb"),
    ] {
        described.finds(device, unique);
    }

    let mut pads = Pads::looked_for_in(described.0.join("devices"), described.0.join("described"));

    let [of_the_first, of_the_second] = [&mut first, &mut second]
        .map(|device| pressed_on(&mut pads, || emits(device, KeyCode::BTN_SOUTH)));
    let mut unwanted = Vec::new();

    turns(&mut first_moves, 40, 0);
    sleep(Duration::from_millis(50));
    pads.pump(true, &mut unwanted);

    assert!(moved(&unwanted, of_the_first).is_empty());

    pads.feel_motion(true);

    let began = Instant::now();
    let mut events = Vec::new();
    let mut sample = 1;

    while [of_the_first, of_the_second]
        .iter()
        .any(|pad| moved(&events, *pad).len() < 100)
    {
        assert!(began.elapsed() < A_LONG_WAIT, "{}", events.len());

        turns(&mut first_moves, 40, sample);
        turns(&mut second_moves, -80, sample);
        sample += 1;
        sleep(Duration::from_millis(1));

        if sample.is_multiple_of(40) {
            pads.pump(true, &mut events);
        }
    }

    for (pad, degrees) in [(of_the_first, 40.0), (of_the_second, -80.0)] {
        let told = moved(&events, pad);
        let settled = &told[2..];

        assert!(
            settled.iter().all(|motion| {
                (motion.radians_a_second[1] - degrees * PI / 180.0).abs() < 1e-3
                    && (motion.gravity[1] + 1.0).abs() < 1e-3
                    && motion.lasts == EVERY
            }),
            "{settled:?}"
        );
    }

    events.clear();
    drop(first_moves);
    described.loses_what_is_gone();
    sleep(Duration::from_millis(150));
    pads.pump(true, &mut events);
    events.clear();
    turns(&mut second_moves, -80, sample);
    sleep(Duration::from_millis(50));
    pads.pump(true, &mut events);

    assert!(moved(&events, of_the_first).is_empty());
    assert!(!moved(&events, of_the_second).is_empty());

    pads.feel_motion(false);
    events.clear();
    turns(&mut second_moves, -80, sample + 1);
    sleep(Duration::from_millis(50));
    pads.pump(true, &mut events);

    assert!(moved(&events, of_the_second).is_empty());
    assert!(!events.contains(&Event::PadGone { pad: of_the_first }));
}
