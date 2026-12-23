use std::{collections::BTreeMap, ffi::c_char, path::Path, sync::Arc, time::Duration};

use laurus_platform::Size;

use super::{Brand, By, Fit, Upscaler, Upscaling, dlss, name_of_the_upscalers_part, parts_of};
use crate::{
    device::Device,
    error::{Call, Error, Result},
    format::Format,
    graph::{Graph, Recorder, Rendered},
    instance::{Instance, Validation},
    pipeline::Compute,
    runs::{Mode, Model, Runs},
    upscaled::Upscaled,
    upscaler::ngx::{
        Introduced,
        faked::{self, Kept, Scene},
    },
};

#[expect(dead_code)]
mod shaders {
    include!(concat!(env!("OUT_DIR"), "/shaders.rs"));
}

#[test]
fn a_file_that_is_no_part_of_the_upscaler_is_told_from_one() {
    assert_eq!(name_of_the_upscalers_part(b"MZ"), None);
    assert_eq!(name_of_the_upscalers_part(b"\x7fELF"), None);
}

#[test]
fn each_upscaler_has_parts_of_its_own() {
    let each = Brand::ALL.map(|brand| parts_of(brand).collect::<Vec<_>>());

    for (at, parts) in each.iter().enumerate() {
        let others = || each.iter().skip(at + 1).flatten();

        assert!(!parts.is_empty());
        assert!(parts.iter().all(|part| others().all(|other| other != part)));
    }
}

const TRACED: Size = Size {
    width: 1706,
    height: 960,
};
const SHOWN: Size = Size {
    width: 2560,
    height: 1440,
};

#[test]
fn a_view_of_dlss_is_made_anew_for_another_model_and_for_any_other_size() {
    let fit = Fit::Mode {
        asked: dlss::Asked {
            shown: SHOWN,
            rendered: TRACED,
            mode: Mode::Quality,
            model: Model::K,
        },
    };

    assert!(fit.suits(SHOWN, TRACED, None));
    assert!(fit.suits(SHOWN, TRACED, Some(Model::K)));
    assert!(!fit.suits(SHOWN, TRACED, Some(Model::M)));
    assert!(!fit.suits(SHOWN, SHOWN, None));
    assert!(!fit.suits(TRACED, TRACED, None));
    assert!(fit.takes(SHOWN, TRACED));
    assert!(!fit.takes(SHOWN, SHOWN));
}

const GPU: &str = "LAURUS_GPU";
const SKIPPED: &str = "skip";
const SMALL: Size = Size {
    width: 64,
    height: 48,
};
const LARGE: Size = Size {
    width: 128,
    height: 96,
};

unsafe extern "C" fn hears(_: *const c_char, _: i32, _: i32) {}

struct Bench {
    recorder: Recorder,
    device: Device,
    instance: Instance,
}

impl Bench {
    fn set_up() -> Option<Self> {
        if std::env::var(GPU).as_deref() == Ok(SKIPPED) {
            return None;
        }

        let instance = Instance::new(c"laurus-vk tests", Validation::RequiredOfShadersToo)
            .expect("an instance");
        let device = Device::open(&instance).expect("a device");

        Some(Self {
            recorder: Recorder::new(&device).expect("a recorder"),
            device,
            instance,
        })
    }

    fn opens_dlss(&self) -> Result<Upscaler> {
        let folder = Path::new("/nowhere");
        let introduced = Introduced::looking_in(folder, hears).expect("a folder");
        let device = self.device.shared();

        dlss::Entry::through(faked::core(), device, &introduced, folder).map(|entry| Upscaler {
            by: By::Dlss(Arc::new(entry)),
            model: None,
            device: Arc::clone(device),
        })
    }

    fn upscales(&mut self, upscaling: &Upscaling, shown: Size) -> [Vec<u8>; 2] {
        let slats = Compute::new(
            &self.device,
            &shaders::slats::PROGRAM,
            &shaders::slats::COMPUTE_MAIN,
        )
        .expect("a pipeline");

        let mut graph = Graph::new();

        let [light, depth, motion] = [Format::FourHalves, Format::OneFloat, Format::TwoHalves]
            .map(|format| graph.picture(SMALL, format));
        let into = graph.picture(shown, Format::FourHalves);
        let pushed = shaders::Slats {
            moved: [0.0; 2],
            jitter: [0.0; 2],
            motion: [0.0; 2],
            away: 0.004,
        };
        let mut pass = graph.compute(&slats, SMALL, &pushed.bytes());

        let rendered = Rendered {
            light: pass.writes(shaders::slats::bound::LIGHT, light),
            depth: pass.writes(shaders::slats::bound::DEPTH, depth),
            motion: pass.writes(shaders::slats::bound::MOTION, motion),
        };
        let upscaled = graph.upscale(
            upscaling,
            rendered,
            into,
            Upscaled {
                jitter: [0.25, 0.125],
                since_the_last: Duration::from_millis(16),
                exposed: 1.0,
                near: 0.02,
                field_of_view_down: 1.0,
                starts_over: true,
            },
        );

        let readings = [rendered.light, upscaled].map(|picture| graph.read(picture));
        let ran = self.recorder.run(graph).expect("a graph that ran");

        readings.map(|reading| ran.bytes(reading).to_vec())
    }
}

fn that_runs() -> Scene {
    Scene {
        capabilities: BTreeMap::from([("SuperSampling.Available".to_owned(), Kept::Whole(1))]),
        modes: BTreeMap::from([(0, [[64, 48], [64, 48], [128, 96]])]),
        ..Scene::default()
    }
}

#[test]
fn what_runs_is_the_mode_and_the_model_the_view_was_made_with() {
    let Some(bench) = Bench::set_up() else {
        return;
    };

    faked::set(that_runs());

    let mut upscaler = bench.opens_dlss().expect("it opens");

    let whole = Upscaling::new(&upscaler, SMALL, SMALL).expect("a view");
    let halved = Upscaling::new(&upscaler, LARGE, SMALL).expect("a view");

    upscaler.ask_for(Some(Model::L));

    let asked = Upscaling::new(&upscaler, SMALL, SMALL).expect("a view");
    let runs = |mode, asked_for| Runs::Dlss {
        mode,
        asked_for,
        version: None,
    };

    assert_eq!(*whole.runs(), runs(Mode::Dlaa, Model::K));
    assert_eq!(*halved.runs(), runs(Mode::Performance, Model::M));
    assert_eq!(*asked.runs(), runs(Mode::Dlaa, Model::L));
    assert!(!whole.suits(&upscaler, SMALL, SMALL));
    assert!(asked.suits(&upscaler, SMALL, SMALL));

    drop((whole, halved, asked, upscaler));
    bench.device.wait_until_idle().expect("an idle device");
    drop(bench);

    let scene = faked::scene();

    assert_eq!(scene.made.len(), 4);
    assert_eq!(scene.released, 4);
    assert_eq!(scene.maps_out, 0);
    assert_eq!((scene.initialised, scene.shut_down), (1, 1));
}

#[test]
fn dlss_that_cannot_make_a_view_as_it_is_opened_is_not_opened() {
    let Some(bench) = Bench::set_up() else {
        return;
    };

    faked::set(Scene {
        fails_to_make: true,
        ..that_runs()
    });

    let refused = bench.opens_dlss().map(|_| ());
    let scene = faked::scene();

    assert!(
        matches!(
            refused,
            Err(Error::UpscalerFailed {
                brand: Brand::Dlss,
                call: Call::Initialising,
                ..
            })
        ),
        "{refused:?}"
    );
    assert_eq!((scene.initialised, scene.shut_down), (1, 1));
    assert_eq!(scene.maps_out, 0);
}

#[test]
fn a_frame_an_upscaler_fails_at_is_shown_as_it_was_traced() {
    let Some(mut bench) = Bench::set_up() else {
        return;
    };

    faked::set(Scene {
        fails_to_upscale: true,
        ..that_runs()
    });

    let upscaler = bench.opens_dlss().expect("it opens");
    let whole = Upscaling::new(&upscaler, SMALL, SMALL).expect("a view");
    let halved = Upscaling::new(&upscaler, LARGE, SMALL).expect("a view");

    assert!(!whole.has_failed());

    let [traced, shown] = bench.upscales(&whole, SMALL);
    let [_, larger] = bench.upscales(&halved, LARGE);

    assert_eq!(traced, shown);
    assert!(traced.iter().any(|byte| *byte != 0));
    assert!(larger.iter().any(|byte| *byte != 0));
    assert!(whole.has_failed() && halved.has_failed());
    assert_eq!(faked::scene().upscaled.len(), 2);

    let complaints = bench.instance.complaints();

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}

#[test]
fn a_model_is_never_left_to_the_default_of_the_library() {
    let Some(bench) = Bench::set_up() else {
        return;
    };

    faked::set(that_runs());

    let upscaler = bench.opens_dlss().expect("it opens");
    let _halved = Upscaling::new(&upscaler, LARGE, SMALL).expect("a view");
    let made = faked::scene().made;

    assert_eq!(made[0]["DLSS.Hint.Render.Preset.DLAA"], Kept::Count(11));
    assert_eq!(
        made[1]["DLSS.Hint.Render.Preset.Performance"],
        Kept::Count(13)
    );
}
