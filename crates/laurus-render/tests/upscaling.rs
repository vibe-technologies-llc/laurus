use std::{env, iter::successors, path::PathBuf};

use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_render::{Effort, Error, Exposure, Traced, View, parts_of_the_upscaler};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, Square, held, matt},
};

const FOLDER: &str = "LAURUS_FSR";
const SHOWN: Size = Size {
    width: 256,
    height: 256,
};
const BARS: u16 = 24;
const FRAMES: u32 = 48;
const METRES_A_FRAME: f64 = 0.000_37;
const HALF_AS_MANY_ACROSS: Effort = Effort {
    traced: Traced::percent_of_each_side(50),
    ..Effort::LIVE
};
const METERED: Exposure = Exposure::Metered { brighter: 0.0 };

fn folder() -> Option<PathBuf> {
    let folder = env::var_os(FOLDER).map(PathBuf::from).or_else(|| {
        let data = env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/share")))?;

        Some(data.join("laurus/fsr"))
    })?;

    parts_of_the_upscaler()
        .all(|part| folder.join(part).is_file())
        .then_some(folder)
}

fn bars_before_a_wall() -> Vec<Square> {
    let wall = Square {
        centre: Vec3::NEG_Z * 10.0,
        right: Vec3::X * 2.0,
        up: Vec3::Y * 2.0,
        material: matt(0.0, 1.0),
    };
    let bars = (0..BARS).map(|number| {
        let along = f32::from(number) / f32::from(BARS);
        let lean = Vec3::new((along * 1.4).sin(), (along * 1.4).cos(), 0.0);

        Square {
            centre: Vec3::new(along - 0.5, (along * 37.0).sin() * 0.1, -9.0),
            right: Vec3::new(lean.y, -lean.x, 0.0) * 0.004,
            up: lean * 0.4,
            material: matt(0.0, 0.1 + 4.0 * (along * 11.0).fract()),
        }
    });

    bars.chain([wall]).collect()
}

fn seen_from(aside: f64) -> View {
    held(DVec3::new(aside, 0.0, 0.0), Vec3::NEG_Z, Vec3::Y, METERED)
}

fn error_of(found: &[[f32; 4]], wanted: &[[f32; 4]]) -> f32 {
    let apart: f32 = found
        .iter()
        .zip(wanted)
        .map(|(found, wanted)| (found[1] - wanted[1]).abs())
        .sum();
    let together: f32 = wanted.iter().map(|wanted| wanted[1]).sum();

    apart / together
}

#[test]
fn a_view_passed_by_is_nearer_the_truth_made_whole_by_fsr_than_by_laurus_itself() {
    if gpu_is_skipped() {
        return;
    }

    let Some(folder) = folder() else {
        eprintln!("passed over: AMD's FSR is in neither {FOLDER} nor the person's data folder");

        return;
    };

    let mut lit = Lit::of(&bars_before_a_wall()).seen_at(SHOWN);

    let passes = |lit: &mut Lit| {
        let views = successors(Some(FRAMES - 1), |left| left.checked_sub(1))
            .map(|left| seen_from(-METRES_A_FRAME * f64::from(left)));

        lit.filmed(&[], NIGHT, HALF_AS_MANY_ACROSS, views)
    };
    let truth = lit.shot(&[], NIGHT, seen_from(0.0), 256);

    let by_itself = error_of(&passes(&mut lit), &truth);

    assert_eq!(lit.studio.upscaled_by(), None);

    match lit.studio.upscale_with(&folder) {
        Ok(()) => {}

        Err(Error::Vulkan(
            laurus_vk::Error::DeviceCannotUpscale | laurus_vk::Error::NoUpscalerThatLearned,
        )) => {
            eprintln!("passed over: this device does not run AMD's FSR 4");

            return;
        }

        Err(wrong) => panic!("{wrong:?}"),
    }

    let by_fsr = error_of(&passes(&mut lit), &truth);

    assert!(
        lit.studio
            .upscaled_by()
            .is_some_and(|version| version.starts_with("4."))
    );
    assert!(
        by_fsr < by_itself * 0.8,
        "{by_fsr} against {by_itself} by itself"
    );

    lit.heard_nothing();
}
