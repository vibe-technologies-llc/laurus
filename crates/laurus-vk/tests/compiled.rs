use std::{
    fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU32, Ordering},
};

use laurus_vk::{Compute, Device, Instance, Validation};

use crate::{gpu_is_skipped, shaders};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static MADE: AtomicU32 = AtomicU32::new(0);

        let made = MADE.fetch_add(1, Ordering::Relaxed);

        Self(
            Path::new(env!("CARGO_TARGET_TMPDIR"))
                .join(format!("compiled-{}-{made}", process::id())),
        )
    }

    fn kept(&self) -> Vec<PathBuf> {
        fs::read_dir(self.0.join("pipelines"))
            .into_iter()
            .flatten()
            .map(|entry| entry.expect("a file kept").path())
            .collect()
    }

    fn only_kept(&self) -> PathBuf {
        let [kept] = &self.kept()[..] else {
            panic!("{:?}", self.kept());
        };

        kept.clone()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn started_in(scratch: &Scratch, made_of: &[u8; 32]) {
    let instance = Instance::new(c"laurus-vk tests", Validation::Required).expect("an instance");
    let device = Device::open(&instance).expect("a device that can trace rays");

    device
        .compile_beside(&scratch.0, made_of)
        .expect("a place for pipelines");

    let grow = Compute::new(
        &device,
        &shaders::grow::PROGRAM,
        &shaders::grow::COMPUTE_MAIN,
    )
    .expect("a pipeline");

    drop(grow);
    drop(device);

    let complaints = instance.complaints();

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}

#[test]
fn what_one_start_compiled_the_next_one_finds_and_leaves_as_it_is() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::new();

    started_in(&scratch, &shaders::DIGEST);

    let kept = scratch.only_kept();
    let written = fs::metadata(&kept).expect("pipelines").modified().ok();

    started_in(&scratch, &shaders::DIGEST);

    assert_eq!(scratch.only_kept(), kept);
    assert_eq!(
        fs::metadata(&kept).expect("pipelines").modified().ok(),
        written
    );
}

#[test]
fn pipelines_that_are_not_whole_are_thrown_away_and_compiled_again() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::new();

    started_in(&scratch, &shaders::DIGEST);

    let kept = scratch.only_kept();
    let whole = fs::read(&kept).expect("pipelines");

    fs::write(&kept, &whole[..whole.len() / 2]).expect("half of them");
    started_in(&scratch, &shaders::DIGEST);

    assert_eq!(fs::read(&kept).expect("pipelines").len(), whole.len());
}

#[test]
fn pipelines_of_other_shaders_make_way_for_those_of_these() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::new();

    started_in(&scratch, &[0; 32]);

    let of_others = scratch.only_kept();

    started_in(&scratch, &shaders::DIGEST);

    assert_ne!(scratch.only_kept(), of_others);
}

#[test]
fn a_folder_that_cannot_be_written_stops_nothing() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::new();

    fs::write(&scratch.0, "a file where a folder was to be").expect("a file");
    started_in(&scratch, &shaders::DIGEST);

    let is_still_a_file = scratch.0.is_file();

    fs::remove_file(&scratch.0).expect("the file");

    assert!(is_still_a_file);
}
