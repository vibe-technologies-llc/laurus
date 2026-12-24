mod bound;
mod read;

use std::{
    collections::BTreeSet,
    env, fs,
    path::PathBuf,
    process, thread,
    time::{Duration, Instant},
};

use laurus_interface::{Interface, Rect};
use laurus_platform::{
    Event, Key, PadButton, PadId, PadModel, PadPart, Press, Size, Toward, Wire, WiredPad,
};
use laurus_render::{Area, Brand, Gpu, MadeWhole, Mode, Model, Preset, Runs, Validation, Vendor};

use super::{Does, Menu};
use crate::{
    capture::without_a_window,
    game::Game,
    interface::Words,
    settings::{Change, LANGUAGE, MOTION_AIM, Page, Setting, VOICE_LANGUAGE, WORDS},
    stage::{Folders, Stage},
    upscaling::MAY_RUN_ANOTHER_MODEL,
    voices::{HeardIn, VoicesWished, tests::a_tone},
    walk::AIM,
};

const A_FRAME: Duration = Duration::from_millis(16);
const LONGEST_LOOKED_FOR: Duration = Duration::from_secs(20);
const SIZE: Size = Size {
    width: 1920,
    height: 1080,
};
const A_SCENE: &str = "laurus = \"scene\"\nversion = 1\n[sky]\n";
const MODEL: PadModel = PadModel {
    vendor: 0x0810,
    product: 0xe501,
    version: 0x0110,
};

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

struct Seen {
    menu: Menu,
    stage: Stage,
}

impl Seen {
    fn hears(&mut self, events: &[Event]) -> bool {
        self.menu
            .hear(&mut self.stage, events, Area::whole(SIZE), A_FRAME)
    }

    fn taps(&mut self, keys: &[Key]) {
        for &key in keys {
            for press in [Press::Pressed, Press::Released] {
                assert!(self.hears(&[Event::Key { key, press }]), "{key}");
            }
        }
    }

    fn strikes(&mut self, wire: Wire) {
        for press in [Press::Pressed, Press::Released] {
            self.hears(&[Event::PadWired {
                pad: PadId(1),
                model: MODEL,
                wire,
                press,
            }]);
        }
    }
}

fn folder_of(named: &str) -> PathBuf {
    env::temp_dir().join(format!("laurus-{named}-{}", process::id()))
}

fn opened_again(scratch: &Scratch, gpu: &Gpu) -> Stage {
    let folder = |name: &str| scratch.0.join(name);
    let folders = Folders {
        sources: folder("sources"),
        library: folder("library"),
        settings: folder("settings"),
        saves: folder("saves"),
        upscalers: folder("data"),
        packs: folder("packs"),
    };

    Stage::open(gpu, &folder("scene.toml"), &folders, Game::default()).expect("a staged scene")
}

fn opened(named: &str) -> Option<(Scratch, Gpu, Seen)> {
    opened_with(named, false)
}

fn opened_with(named: &str, is_known: bool) -> Option<(Scratch, Gpu, Seen)> {
    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return None;
    }

    let scratch = Scratch(folder_of(named));

    fs::create_dir_all(&scratch.0).expect("a folder");
    fs::write(scratch.0.join("scene.toml"), A_SCENE).expect("a scene");

    let gpu = without_a_window(Validation::Required)
        .expect("a device")
        .compiling_once_used();
    let mut stage = opened_again(&scratch, &gpu);

    assert!(stage.pads_are_there(&[WiredPad {
        model: MODEL,
        name: "USB Gamepad".to_owned(),
        is_known,
    }]));
    assert!(stage.take_what_pads_were_named().is_some());

    let menu = Menu::new(stage.screen_for_settings(&gpu), &stage);

    Some((scratch, gpu, Seen { menu, stage }))
}

#[test]
fn a_pad_that_is_not_known_is_named_from_the_controls_page() {
    let Some((scratch, _gpu, mut seen)) = opened("menu") else {
        return;
    };

    seen.taps(&[Key::ArrowDown, Key::ArrowRight, Key::ArrowRight, Key::Enter]);

    assert_eq!(seen.menu.page, Page::Controls);

    seen.taps(&[Key::ArrowDown, Key::Enter]);

    assert!(seen.menu.naming.is_some());

    seen.strikes(Wire::Button { number: 290 });
    seen.strikes(Wire::Button { number: 289 });

    while seen
        .menu
        .naming
        .as_ref()
        .is_some_and(|naming| naming.asks().to_string() != "Press up on the cross")
    {
        seen.taps(&[Key::Space]);
    }

    seen.strikes(Wire::Axis {
        number: 1,
        toward: Toward::Less,
    });

    while seen.menu.naming.is_some() {
        seen.taps(&[Key::Space]);
    }

    let wirings = seen
        .stage
        .take_what_pads_were_named()
        .expect("what it was named");
    let written = fs::read_to_string(scratch.0.join("settings/pads.toml")).expect("a file");

    assert_eq!(
        wirings[&MODEL],
        [
            (
                PadPart::Button(PadButton::South),
                Wire::Button { number: 290 }
            ),
            (
                PadPart::Button(PadButton::East),
                Wire::Button { number: 289 }
            ),
            (
                PadPart::Button(PadButton::Up),
                Wire::Axis {
                    number: 1,
                    toward: Toward::Less
                }
            ),
        ]
        .into()
    );
    assert!(written.contains("USB Gamepad"), "{written}");
    assert!(seen.stage.pads()[0].is_named);
}

#[test]
fn a_pad_that_is_known_is_named_again_and_forgotten_from_the_controls_page() {
    let Some((scratch, _gpu, mut seen)) = opened_with("known", true) else {
        return;
    };

    seen.taps(&[Key::ArrowDown, Key::ArrowRight, Key::ArrowRight, Key::Enter]);
    seen.taps(&[Key::ArrowDown, Key::Enter]);

    assert!(seen.menu.naming.is_some());

    seen.strikes(Wire::Button { number: 290 });

    while seen.menu.naming.is_some() {
        seen.taps(&[Key::Space]);
    }

    let wirings = seen
        .stage
        .take_what_pads_were_named()
        .expect("what it was named");
    let written = fs::read_to_string(scratch.0.join("settings/pads.toml")).expect("a file");

    assert_eq!(
        wirings[&MODEL],
        [(
            PadPart::Button(PadButton::South),
            Wire::Button { number: 290 }
        )]
        .into()
    );
    assert!(written.contains("USB Gamepad"), "{written}");
    assert!(seen.stage.pads()[0].is_named);
    assert!(seen.stage.pads()[0].pad.is_known);

    seen.taps(&[Key::ArrowRight, Key::Enter]);

    assert_eq!(seen.stage.take_what_pads_were_named(), Some([].into()));
    assert!(!seen.stage.pads()[0].is_named);
    assert!(
        !fs::read_to_string(scratch.0.join("settings/pads.toml"))
            .expect("a file")
            .contains("USB Gamepad")
    );
}

#[test]
fn the_graphics_page_says_what_upscales_in_full_and_anew_as_it_changes() {
    let Some((_scratch, _gpu, mut seen)) = opened("upscales") else {
        return;
    };
    let dlss = |mode, asked_for| {
        MadeWhole::By(Runs::Dlss {
            mode,
            asked_for,
            version: Some("310.9.16"),
        })
    };
    let table = [
        (MadeWhole::NothingYet, "Now running: Nothing drawn yet"),
        (MadeWhole::ByLaurus, "Now running: Laurus"),
        (
            dlss(Mode::Dlaa, Model::K),
            "Now running: DLAA · asked for model K (transformer) · 310.9.16",
        ),
        (
            dlss(Mode::Quality, Model::M),
            "Now running: DLSS Quality · asked for model M (second-generation transformer) · 310.9.16",
        ),
        (
            MadeWhole::By(Runs::Fsr {
                version: "4.1.2".into(),
            }),
            "Now running: FSR · 4.1.2",
        ),
        (
            MadeWhole::By(Runs::Xess {
                preset: Preset::NativeAntiAliasing,
                version: "2.0.2".into(),
            }),
            "Now running: XeSS Native AA · 2.0.2",
        ),
    ];

    for (made_whole, wanted) in table {
        let may_be_another = matches!(made_whole, MadeWhole::By(Runs::Dlss { .. }));

        seen.stage.upscaling.made_whole = made_whole;
        seen.menu.refresh(&seen.stage);

        let words = seen.words();

        assert!(words.iter().any(|said| said == wanted), "{words:?}");
        assert_eq!(
            words
                .iter()
                .any(|said| *said == MAY_RUN_ANOTHER_MODEL.to_string()),
            may_be_another
        );
    }
}

#[test]
fn the_menu_says_why_no_model_of_dlss_can_be_chosen() {
    let Some((_scratch, gpu, seen)) = opened("model") else {
        return;
    };
    let words = seen.words();

    assert!(
        words
            .iter()
            .any(|said| said == "DLSS model    ·    By the mode"),
        "{words:?}"
    );

    if gpu.vendor() != Vendor::Nvidia {
        assert!(!gpu.takes(Brand::Dlss));
        assert!(
            words
                .iter()
                .any(|said| said == "DLSS needs an NVIDIA RTX card and driver"),
            "{words:?}"
        );
    }
}

impl Seen {
    fn words(&self) -> Vec<String> {
        self.menu
            .layout
            .world
            .iter_entities()
            .filter_map(|entity| Some(entity.get::<Words>()?.says.clone()))
            .collect()
    }

    fn goes_down_to(&mut self, wanted: Setting) {
        self.taps(&[Key::ArrowUp; 20]);

        for _ in 0..20 {
            self.taps(&[Key::ArrowDown]);

            if matches!(self.over(), Some(Does::Alter(setting)) if setting == wanted) {
                return;
            }
        }

        panic!("{} is not gone to", wanted.label);
    }

    fn shows(&mut self, page: Page) {
        self.menu.page = page;
        self.menu.build(&self.stage, false);
        self.hears(&[]);
    }

    fn interface(&self) -> &Interface {
        self.menu.layout.world.resource()
    }

    fn over(&self) -> Option<Does> {
        let over = self.interface().over()?;

        self.menu.layout.does.get(&over).copied()
    }

    fn rects_of_its_buttons(&self) -> Vec<Rect> {
        self.menu
            .layout
            .does
            .keys()
            .filter_map(|button| self.interface().is_laid_in(*button))
            .filter(|rect| rect.size[1] > 0.0)
            .collect()
    }
}

#[test]
fn the_menu_speaks_the_language_as_it_is_chosen_and_offers_only_those_the_game_has() {
    const ENGLISH: f32 = 1.0;

    let written_into = Scratch(folder_of("speaks"));

    let table = |file: &str, says: &str| {
        let folder = written_into.0.join("words");

        fs::create_dir_all(&folder).expect("a folder");
        fs::write(
            folder.join(file),
            format!("laurus = \"words\"\nversion = 1\n{says}"),
        )
        .expect("a table");
    };

    table("en.toml", "play = \"Play\"\n");
    table(
        "ar.toml",
        "play = \"العب\"\nengine.menu.settings = \"الإعدادات\"\nengine.setting.language = \"اللغة\"\n",
    );

    let Some((_scratch, _gpu, mut seen)) = opened("speaks") else {
        return;
    };
    let done_stands_at = |seen: &Seen| {
        let (done, _) = seen
            .menu
            .layout
            .does
            .iter()
            .find(|(_, does)| matches!(does, Does::Close))
            .expect("a button that closes");

        seen.interface()
            .is_laid_in(*done)
            .expect("it is laid out")
            .at[0]
    };
    let middle = SIZE.width as f32 / 2.0;

    seen.stage.adjust(Change::Set(LANGUAGE, ENGLISH));
    seen.menu.build(&seen.stage, false);
    seen.goes_down_to(LANGUAGE);

    assert!(seen.words().contains(&"Settings".to_owned()));
    assert!(done_stands_at(&seen) > middle);

    seen.taps(&[Key::Enter]);
    seen.hears(&[]);

    let words = seen.words();

    assert_eq!(seen.stage.speech_as_asked().language(), "ar");
    assert!(words.contains(&"الإعدادات".to_owned()), "{words:?}");
    assert!(words.contains(&"Restore defaults".to_owned()));
    assert!(done_stands_at(&seen) < middle);
    assert!(matches!(seen.over(), Some(Does::Alter(LANGUAGE))));

    seen.taps(&[Key::Enter]);

    assert_eq!(seen.stage.setting(LANGUAGE), LANGUAGE.default);
}

#[test]
fn what_is_held_to_aim_by_moving_the_pad_is_shown_only_where_something_is_held_for_it() {
    let Some((_scratch, _gpu, mut seen)) = opened("aims") else {
        return;
    };
    let held = |seen: &Seen| {
        seen.menu
            .bindings
            .iter()
            .filter(|binding| binding.action == AIM)
            .count()
    };

    seen.shows(Page::Controls);
    seen.goes_down_to(MOTION_AIM);

    let as_made = (seen.stage.setting(MOTION_AIM), held(&seen));

    seen.taps(&[Key::Enter]);

    let always = held(&seen);

    seen.taps(&[Key::Enter]);

    let while_held = held(&seen);

    assert_eq!(as_made, (0.0, 0));
    assert_eq!(always, 0);
    assert_eq!(while_held, 3);
    assert!(matches!(seen.over(), Some(Does::Alter(MOTION_AIM))));

    let shown = seen
        .menu
        .bindings
        .iter()
        .find(|binding| binding.action == AIM && !binding.sources.is_empty())
        .cloned()
        .expect("what is held");

    seen.stage
        .adjust(Change::Bind(shown.clone(), Some(vec![Key::KeyR.into()])));
    seen.stage.adjust(Change::Reset(Page::Controls));
    seen.stage.adjust(Change::Set(MOTION_AIM, 3.0));

    let after = seen
        .stage
        .bindings()
        .into_iter()
        .find(|binding| binding.is_of_the_same(&shown));

    assert_eq!(after, Some(shown));

    seen.stage.follow_the_motion();

    assert!(seen.stage.wants_motion());

    seen.stage.adjust(Change::Reset(Page::Controls));
    seen.stage.follow_the_motion();

    assert!(!seen.stage.wants_motion());
}

#[test]
fn the_voices_have_a_language_of_their_own_only_in_a_game_that_has_them_in_several() {
    let named = "voiced";
    let written_into = Scratch(folder_of(named));
    let without_voices = opened("unvoiced");

    fs::create_dir_all(written_into.0.join("said")).expect("a folder");
    fs::write(
        written_into.0.join("project.toml"),
        "laurus = \"project\"\nversion = 2\nname = \"Voiced\"\nopens = \"scene.toml\"\nlanguage = \"en\"\n",
    )
    .expect("a project");

    for (file, hertz) in [("said/hello.wav", 220.0), ("said/hello.de.wav", 440.0)] {
        fs::write(written_into.0.join(file), a_tone(0.1, hertz)).expect("a voice");
    }

    let Some(((_, _, unvoiced), (scratch, gpu, mut seen))) = without_voices.zip(opened(named))
    else {
        return;
    };

    assert!(!unvoiced.stage.means_something_here(VOICE_LANGUAGE));

    let looked_for_since = Instant::now();

    while !seen.stage.means_something_here(VOICE_LANGUAGE) {
        assert!(looked_for_since.elapsed() < LONGEST_LOOKED_FOR);

        thread::sleep(A_FRAME);
    }

    let heard_in = |seen: &Seen| *seen.stage.game.world.resource::<HeardIn>();

    seen.menu.build(&seen.stage, false);
    seen.goes_down_to(VOICE_LANGUAGE);

    assert_eq!(seen.stage.voice_languages(), BTreeSet::from(["de", "en"]));
    assert!(seen.words().contains(&"Voice language".to_owned()));
    assert!(seen.words().contains(&"Like the words".to_owned()));

    seen.taps(&[Key::Enter]);
    seen.hears(&[]);

    assert!(seen.words().contains(&"English".to_owned()));
    assert_eq!(heard_in(&seen).asked, Some("en"));

    seen.taps(&[Key::Enter]);
    seen.hears(&[]);

    assert!(seen.words().contains(&"German".to_owned()));
    assert_eq!(heard_in(&seen).asked, Some("de"));
    assert_eq!(seen.stage.speech_as_asked().language(), "en");

    seen.stage.keep_what_is_preferred();

    let again = opened_again(&scratch, &gpu);

    assert_eq!(again.game.world.resource::<HeardIn>().asked, Some("de"));

    seen.taps(&[Key::Enter]);

    assert_eq!(seen.stage.setting(VOICE_LANGUAGE), VOICE_LANGUAGE.default);

    seen.stage
        .game
        .world
        .insert_resource(VoicesWished(Some("de")));
    seen.stage.follow_the_language();

    assert_eq!(heard_in(&seen).asked, Some("de"));
    assert_eq!(
        seen.stage.shown_by(
            &seen.stage.speech_as_asked(),
            VOICE_LANGUAGE,
            seen.stage.setting(VOICE_LANGUAGE)
        ),
        "German"
    );
}

#[test]
fn the_menu_itself_is_written_larger_as_it_is_chosen_and_stays_on_the_screen() {
    let Some((_scratch, _gpu, mut seen)) = opened("larger") else {
        return;
    };

    seen.shows(Page::Accessibility);

    seen.goes_down_to(WORDS);

    let of_the_row = seen.interface().over().expect("a button");
    let high = |seen: &Seen| {
        seen.interface()
            .is_laid_in(of_the_row)
            .expect("it is laid out")
            .size[1]
    };

    let before = high(&seen);

    seen.taps(&[Key::Enter; 4]);

    assert_eq!(seen.stage.setting(WORDS), 4.0);
    assert_eq!(seen.interface().over(), Some(of_the_row));

    seen.hears(&[]);

    assert!(high(&seen) > before, "{} {before}", high(&seen));

    for page in Page::ALL {
        seen.menu.page = page;
        seen.menu.build(&seen.stage, false);
        seen.hears(&[]);

        let rects = seen.rects_of_its_buttons();

        assert!(rects.len() > 4);
        assert!(
            rects.iter().all(|rect| {
                rect.at[0] >= 0.0
                    && rect.at[1] >= 0.0
                    && rect.at[0] + rect.size[0] <= SIZE.width as f32
                    && rect.at[1] + rect.size[1] <= SIZE.height as f32
            }),
            "{page:?} {rects:?}"
        );
    }

    seen.shows(Page::Accessibility);
    seen.goes_down_to(WORDS);
    seen.taps(&[Key::Enter]);

    assert_eq!(seen.stage.setting(WORDS), 0.0);
}
