use std::{collections::BTreeMap, ffi::CString, path::Path, time::Duration};

use ash::vk;
use laurus_platform::Size;

use super::{
    Asked, EXPOSES_BY_ITSELF, FLAGS, PINS, Pictures, Sizes, Started, VERSION, grants_what_it_asks,
    is_available, mode_for, told, told_of_a_frame, told_to_be_made, version_mapped,
};
use crate::{
    brand::Brand,
    error::{Error, Unfit},
    runs::{Mode, Model},
    upscaled::{Handed, Lent, Upscaled},
    upscaler::ngx::{
        Introduced, Named, Value,
        faked::{self, Kept, Scene},
    },
};

const SHOWN: Size = Size {
    width: 2560,
    height: 1440,
};

const fn sized(width: u32, height: u32) -> Size {
    Size { width, height }
}

fn modes() -> Vec<(Mode, Sizes)> {
    let sizes = |best, least, most| Sizes { best, least, most };

    vec![
        (
            Mode::Quality,
            sizes(sized(1707, 960), sized(1280, 720), SHOWN),
        ),
        (
            Mode::Balanced,
            sizes(sized(1485, 835), sized(1280, 720), SHOWN),
        ),
        (
            Mode::Performance,
            sizes(sized(1280, 720), sized(1280, 720), SHOWN),
        ),
        (
            Mode::UltraPerformance,
            sizes(sized(853, 480), sized(853, 480), sized(853, 480)),
        ),
    ]
}

fn value_of(told: &[Named], name: &str) -> Value {
    let mut found = told
        .iter()
        .filter(|(named, _)| named.to_str() == Ok(name))
        .map(|(_, value)| *value);

    let value = found.next().expect("it is told");

    assert_eq!(found.next(), None, "{name} is told twice");

    value
}

#[test]
fn a_picture_traced_whole_is_antialiased_by_dlaa_and_one_traced_smaller_by_the_nearest_mode() {
    let chosen = |rendered| mode_for(SHOWN, rendered, &modes());

    assert_eq!(chosen(SHOWN), Some(Mode::Dlaa));
    assert_eq!(chosen(sized(1715, 964)), Some(Mode::Quality));
    assert_eq!(chosen(sized(1510, 849)), Some(Mode::Balanced));
    assert_eq!(chosen(sized(1280, 720)), Some(Mode::Performance));
    assert_eq!(chosen(sized(853, 480)), Some(Mode::UltraPerformance));
    assert_eq!(chosen(sized(2559, 1440)), Some(Mode::Quality));
}

#[test]
fn what_no_mode_of_dlss_takes_has_none() {
    let chosen = |rendered| mode_for(SHOWN, rendered, &modes());

    assert_eq!(chosen(sized(640, 360)), None);
    assert_eq!(chosen(sized(2561, 1440)), None);
    assert_eq!(mode_for(SHOWN, sized(1280, 720), &[]), None);
}

#[test]
fn a_view_is_made_with_its_model_asked_for_by_its_number_in_the_mode_it_runs_in() {
    let table = [
        (Mode::Dlaa, 5, "DLSS.Hint.Render.Preset.DLAA"),
        (Mode::Quality, 2, "DLSS.Hint.Render.Preset.Quality"),
        (Mode::Balanced, 1, "DLSS.Hint.Render.Preset.Balanced"),
        (Mode::Performance, 0, "DLSS.Hint.Render.Preset.Performance"),
        (
            Mode::UltraPerformance,
            3,
            "DLSS.Hint.Render.Preset.UltraPerformance",
        ),
    ];

    for (mode, quality, hint) in table {
        for (model, number) in [(Model::K, 11), (Model::L, 12), (Model::M, 13)] {
            let told = told_to_be_made(&Asked {
                shown: SHOWN,
                rendered: sized(1707, 960),
                mode,
                model,
            });

            for (name, value) in [
                ("Width", Value::Count(1707)),
                ("Height", Value::Count(960)),
                ("OutWidth", Value::Count(2560)),
                ("OutHeight", Value::Count(1440)),
                ("PerfQualityValue", Value::Whole(quality)),
                ("DLSS.Feature.Create.Flags", Value::Whole(FLAGS)),
                (hint, Value::Count(number)),
            ] {
                assert_eq!(value_of(&told, name), value, "{mode} {model}: {name}");
            }
        }
    }
}

#[test]
fn dlss_is_told_the_light_is_linear_the_depth_reversed_and_the_motion_as_traced() {
    assert_eq!(FLAGS, 0b100_1011);
    assert_eq!(FLAGS & EXPOSES_BY_ITSELF, 1 << 6);
}

#[test]
fn a_frame_is_handed_over_as_it_was_drawn() {
    let nothing = || Lent {
        image: vk::Image::null(),
        view: vk::ImageView::null(),
    };
    let pictures = Pictures::of(&Handed {
        light: nothing(),
        depth: nothing(),
        motion: nothing(),
        output: nothing(),
        rendered: sized(1280, 720),
        shown: SHOWN,
    });

    let told = told_of_a_frame(
        &pictures,
        sized(1280, 720),
        &Upscaled {
            jitter: [0.25, -0.125],
            since_the_last: Duration::from_millis(8),
            exposed: 0.5,
            near: 0.02,
            field_of_view_down: 1.0,
            starts_over: true,
        },
    );

    for (name, value) in [
        ("Color", Value::Picture(&raw const pictures.light)),
        ("Depth", Value::Picture(&raw const pictures.depth)),
        ("MotionVectors", Value::Picture(&raw const pictures.motion)),
        ("Output", Value::Picture(&raw const pictures.output)),
        ("ExposureTexture", Value::Picture(std::ptr::null())),
        ("Jitter.Offset.X", Value::Real(0.25)),
        ("Jitter.Offset.Y", Value::Real(-0.125)),
        ("MV.Scale.X", Value::Real(1.0)),
        ("MV.Scale.Y", Value::Real(1.0)),
        ("Reset", Value::Whole(1)),
        ("FrameTimeDeltaInMsec", Value::Real(8.0)),
        ("DLSS.Pre.Exposure", Value::Real(0.5)),
        ("DLSS.Render.Subrect.Dimensions.Width", Value::Count(1280)),
        ("DLSS.Render.Subrect.Dimensions.Height", Value::Count(720)),
    ] {
        assert_eq!(value_of(&told, name), value, "{name}");
    }
}

fn introduced() -> Introduced {
    Introduced::looking_in(Path::new("/nowhere"), told).expect("a folder")
}

fn granted(scene: Scene) -> Result<(), Error> {
    faked::set(scene);

    grants_what_it_asks(faked::core(), &faked::nobody(), &introduced())
}

fn asking_for(names: &[&str]) -> Scene {
    Scene {
        asks_for: names
            .iter()
            .map(|name| CString::new(*name).expect("a name"))
            .collect(),
        ..Scene::default()
    }
}

#[test]
fn an_extension_dlss_asks_for_and_the_device_was_not_given_is_refused_by_its_name() {
    let known = [
        "VK_NVX_binary_import",
        "VK_NVX_image_view_handle",
        "VK_KHR_push_descriptor",
        "VK_EXT_buffer_device_address",
        "VK_KHR_buffer_device_address",
    ];

    assert!(granted(asking_for(&known)).is_ok());

    let refused = granted(asking_for(&["VK_NVX_binary_import", "VK_NV_from_tomorrow"]));

    assert!(matches!(
        refused,
        Err(Error::UpscalerWantsAnExtension { brand: Brand::Dlss, name })
            if name.as_c_str() == c"VK_NV_from_tomorrow"
    ));
}

#[test]
fn a_card_a_driver_or_a_system_dlss_does_not_run_on_is_told_apart() {
    for (lacks, wanted) in [
        (4, Unfit::Card),
        (2, Unfit::Driver),
        (6, Unfit::Card),
        (8, Unfit::System),
        (16, Unfit::Vulkan),
    ] {
        let refused = granted(Scene {
            lacks,
            ..Scene::default()
        });

        assert!(matches!(refused, Err(Error::NotFitForDlss { unfit }) if unfit == wanted));
    }

    assert!(
        granted(Scene {
            lacks: 1,
            ..Scene::default()
        })
        .is_ok()
    );
}

fn offered(capabilities: &[(&str, Kept)]) -> Result<(), Error> {
    faked::set(Scene {
        capabilities: capabilities
            .iter()
            .map(|(name, value)| ((*name).to_owned(), *value))
            .collect(),
        ..Scene::default()
    });

    is_available(faked::core())
}

#[test]
fn dlss_that_says_it_is_not_there_says_why() {
    let there = ("SuperSampling.Available", Kept::Whole(1));
    let not_there = ("SuperSampling.Available", Kept::Whole(0));
    let too_old = [
        not_there,
        ("SuperSampling.NeedsUpdatedDriver", Kept::Whole(1)),
        ("SuperSampling.MinDriverVersionMajor", Kept::Count(525)),
        ("SuperSampling.MinDriverVersionMinor", Kept::Count(60)),
    ];
    let denied = [
        not_there,
        (
            "SuperSampling.FeatureInitResult",
            Kept::Whole(0xBAD0_0011_u32.cast_signed()),
        ),
    ];

    assert!(offered(&[there]).is_ok());
    assert!(matches!(
        offered(&too_old),
        Err(Error::DriverTooOldForDlss {
            major: 525,
            minor: 60
        })
    ));
    assert!(matches!(
        offered(&denied),
        Err(Error::UpscalerFailed {
            code: 0xBAD0_0011,
            ..
        })
    ));
    assert!(matches!(offered(&[]), Err(Error::UpscalerFailed { .. })));
    assert_eq!(faked::scene().maps_out, 0);
}

#[test]
fn ngx_is_started_once_for_a_device_and_let_go_by_the_last_who_uses_it() {
    faked::set(Scene::default());

    let core = faked::core();
    let start = || Started::on(core, &faked::nobody(), &introduced()).expect("it starts");
    let counted = || {
        let scene = faked::scene();

        (scene.initialised, scene.shut_down)
    };

    let first = start();
    let second = start();

    assert_eq!(counted(), (1, 0));

    drop(first);

    assert_eq!(counted(), (1, 0));

    let third = start();

    drop(second);
    drop(third);

    assert_eq!(counted(), (1, 1));
}

#[test]
fn a_version_is_told_only_once_its_library_is_seen_to_run() {
    let name = PINS[0].name;

    let unseen = version_mapped(&Path::new("/nowhere").join(name)).expect("nothing else runs");

    assert_eq!(unseen, None);
    assert!(name.ends_with(VERSION));
}

#[test]
fn a_mode_that_answers_no_size_is_not_offered() {
    faked::set(Scene {
        modes: BTreeMap::from([(2, [[1707, 960], [1280, 720], [2560, 1440]])]),
        ..Scene::default()
    });

    let capabilities = faked::core().capabilities().expect("a map");
    let sizes_of = |mode| super::sizes_of(mode, SHOWN, &capabilities).expect("an answer");

    assert_eq!(
        sizes_of(Mode::Quality),
        Some(Sizes {
            best: sized(1707, 960),
            least: sized(1280, 720),
            most: SHOWN,
        })
    );
    assert_eq!(sizes_of(Mode::Balanced), None);
}
