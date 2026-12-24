use std::{
    fs, io,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU32, Ordering},
    thread::sleep,
    time::{Duration, Instant},
};

use laurus_platform::PadLight;

use super::{Lamp, order_of};

const A_LONG_WAIT: Duration = Duration::from_secs(5);
const A_WHILE: Duration = Duration::from_millis(150);

struct Made(PathBuf);

impl Made {
    fn pad() -> Self {
        static MADE: AtomicU32 = AtomicU32::new(0);

        let made = MADE.fetch_add(1, Ordering::Relaxed);

        Self(std::env::temp_dir().join(format!("laurus-lamp-{}-{made}", process::id())))
    }

    fn with(self, lamp: &str, says: &[(&str, &str)]) -> Self {
        let lamp = self.0.join("leds").join(lamp);

        fs::create_dir_all(&lamp).expect("a folder");

        for (file, text) in says {
            fs::write(lamp.join(file), text).expect("a file");
        }

        self
    }

    fn says(&self, file: &str) -> String {
        fs::read_to_string(self.0.join("leds").join(file)).expect("a file")
    }

    fn comes_to_say(&self, file: &str, wanted: &str) {
        let began = Instant::now();

        while self.says(file).trim() != wanted {
            assert!(began.elapsed() < A_LONG_WAIT, "{file}: {}", self.says(file));

            sleep(Duration::from_millis(2));
        }
    }
}

impl Drop for Made {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn in_one() -> Made {
    Made::pad()
        .with("input7:white:player-1", &[("brightness", "1\n")])
        .with(
            "input7:rgb:indicator",
            &[
                ("multi_index", "green red blue\n"),
                ("multi_intensity", "0 0 128\n"),
                ("brightness", "100\n"),
                ("max_brightness", "255\n"),
            ],
        )
}

fn written_at(file: &Path) -> io::Result<std::time::SystemTime> {
    fs::metadata(file)?.modified()
}

#[test]
fn a_lamp_of_three_colours_is_lit_in_the_order_it_names_them_and_given_back_as_it_was() {
    let made = in_one();
    let lamp = Lamp::of(&made.0).expect("a thread");

    lamp.shines(Some(PadLight::of([1.0, 0.5, 0.0])));
    made.comes_to_say("input7:rgb:indicator/multi_intensity", "128 255 0");
    made.comes_to_say("input7:rgb:indicator/brightness", "255");

    lamp.shines(None);
    made.comes_to_say("input7:rgb:indicator/multi_intensity", "0 0 128");
    made.comes_to_say("input7:rgb:indicator/brightness", "100");

    lamp.shines(Some(PadLight::of([0.0, 1.0, 0.0])));
    lamp.gives_the_light_back();

    assert_eq!(made.says("input7:rgb:indicator/multi_intensity"), "0 0 128");
    assert_eq!(made.says("input7:rgb:indicator/brightness"), "100");
    assert_eq!(made.says("input7:white:player-1/brightness"), "1\n");
}

#[test]
fn a_lamp_is_written_only_when_its_colour_changes() {
    let made = in_one();
    let file = made.0.join("leds/input7:rgb:indicator/multi_intensity");
    let lamp = Lamp::of(&made.0).expect("a thread");
    let red = Some(PadLight::of([1.0, 0.0, 0.0]));

    lamp.shines(red);
    made.comes_to_say("input7:rgb:indicator/multi_intensity", "0 255 0");
    made.comes_to_say("input7:rgb:indicator/brightness", "255");

    let written = written_at(&file).expect("when");

    for _ in 0..20 {
        lamp.shines(red);
    }

    sleep(A_WHILE);

    assert_eq!(written_at(&file).expect("when"), written);
}

#[test]
fn a_lamp_of_three_lamps_is_lit_by_each_of_them() {
    let of = |most| [("brightness", "0\n"), ("max_brightness", most)];
    let made = Made::pad()
        .with("input7:red", &of("255\n"))
        .with("input7:green", &of("255\n"))
        .with("input7:blue", &of("15\n"))
        .with("input7:global", &of("1\n"));
    let lamp = Lamp::of(&made.0).expect("a thread");

    lamp.shines(Some(PadLight::of([1.0, 0.0, 1.0])));

    for (file, wanted) in [
        ("input7:red/brightness", "255"),
        ("input7:green/brightness", "0"),
        ("input7:blue/brightness", "15"),
        ("input7:global/brightness", "1"),
    ] {
        made.comes_to_say(file, wanted);
    }
}

#[test]
fn a_pad_with_no_lamp_is_lit_in_vain_and_says_why() {
    let made = Made::pad().with("input7:white:player-1", &[("brightness", "1")]);
    let lamp = Lamp::of(&made.0).expect("a thread");
    let began = Instant::now();

    let why = loop {
        lamp.shines(Some(PadLight::of([1.0; 3])));

        if let Some(why) = lamp.why_it_ended() {
            break why;
        }

        assert!(began.elapsed() < A_LONG_WAIT);

        sleep(Duration::from_millis(5));
    };

    assert_eq!(why.kind(), io::ErrorKind::NotFound);
    assert_eq!(order_of("red green"), None);
}
