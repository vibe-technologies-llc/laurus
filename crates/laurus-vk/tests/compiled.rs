use std::{
    fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU32, AtomicUsize, Ordering},
    thread,
};

use laurus_platform::Size;
use laurus_vk::{
    Canvas, Compute, Device, Error, Format, Graph, Instance, Pipeline, Recorder, Validation,
    shader::{Entry, Program},
};
use parking_lot::{RwLock, RwLockWriteGuard};

use crate::{filled, gpu_is_skipped, grown, shaders};

const SIZE: Size = Size {
    width: 16,
    height: 8,
};
const MOST_PADDING: u64 = 64;
const COMPUTED: [(&Program, &Entry); 8] = [
    (&shaders::grow::PROGRAM, &shaders::grow::COMPUTE_MAIN),
    (&shaders::count::PROGRAM, &shaders::count::COMPUTE_MAIN),
    (&shaders::follow::PROGRAM, &shaders::follow::COMPUTE_MAIN),
    (&shaders::copied::PROGRAM, &shaders::copied::COMPUTE_MAIN),
    (&shaders::slats::PROGRAM, &shaders::slats::COMPUTE_MAIN),
    (&shaders::swayed::PROGRAM, &shaders::swayed::COMPUTE_MAIN),
    (
        &shaders::textured::PROGRAM,
        &shaders::textured::COMPUTE_MAIN,
    ),
    (&shaders::struck::PROGRAM, &shaders::struck::TRACE_MAIN),
];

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

    fn bytes_kept(&self) -> u64 {
        fs::metadata(self.only_kept()).expect("pipelines").len()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn started_in(scratch: &Scratch, made_of: &[u8; 32]) {
    started_making(scratch, made_of, |device| {
        grow_on(device).expect("a pipeline");
    });
}

fn grow_on(device: &Device) -> Result<Compute, Error> {
    Compute::new(
        device,
        &shaders::grow::PROGRAM,
        &shaders::grow::COMPUTE_MAIN,
    )
}

fn flat_on(device: &Device) -> Result<Pipeline, Error> {
    Pipeline::filling(
        &Canvas::of_pictures(device, Format::FourFloats),
        &shaders::flat::PROGRAM,
        &shaders::flat::VERTEX_MAIN,
        &shaders::flat::FRAGMENT_MAIN,
    )
}

fn all_computed_on(device: &Device) -> Result<Vec<Compute>, Error> {
    COMPUTED
        .into_iter()
        .map(|(program, entry)| Compute::new(device, program, entry))
        .collect()
}

fn draws_with(device: &Device, flat: &Pipeline, grow: &Compute) {
    let mut recorder = Recorder::new(device).expect("a recorder");
    let mut graph = Graph::new();

    let drawn = filled(&mut graph, flat, SIZE, [1.0; 4]);
    let twice = grown(&mut graph, grow, SIZE, drawn, [2.0; 4]);
    let reading = graph.read(twice);
    let pixels = recorder
        .run(graph)
        .expect("a graph that ran")
        .pixels(reading);

    assert!(pixels.iter().all(|pixel| *pixel == [3.0; 4]));
}

fn started_making(scratch: &Scratch, made_of: &[u8; 32], makes: impl FnOnce(&Device)) {
    let instance =
        Instance::new(c"laurus-vk tests", Validation::RequiredOfShadersToo).expect("an instance");
    let device = Device::open(&instance).expect("a device that can trace rays");

    device
        .compile_beside(&scratch.0, made_of)
        .expect("a place for pipelines");

    makes(&device);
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

#[test]
fn pipelines_compiled_side_by_side_are_all_kept_and_taken_in_whole_by_the_next_start() {
    if gpu_is_skipped() {
        return;
    }

    let [in_turn, together] = [(); 2].map(|()| Scratch::new());

    started_making(&in_turn, &shaders::DIGEST, |device| {
        all_computed_on(device).expect("pipelines");
    });

    started_making(&together, &shaders::DIGEST, |device| {
        let made = device
            .compiling_together(all_computed_on)
            .expect("pipelines");

        assert_eq!(made.len(), COMPUTED.len());
    });

    let all = in_turn.bytes_kept();

    assert!(together.bytes_kept().abs_diff(all) < MOST_PADDING);

    started_making(&together, &shaders::DIGEST, |device| {
        flat_on(device).expect("a pipeline");
    });

    assert!(together.bytes_kept() > all + MOST_PADDING);
}

#[test]
fn pipelines_compiled_side_by_side_draw_as_those_compiled_in_turn_do() {
    if gpu_is_skipped() {
        return;
    }

    started_making(&Scratch::new(), &shaders::DIGEST, |device| {
        let (flat, grow) = device
            .compiling_together(|device| Ok::<_, Error>((flat_on(device)?, grow_on(device)?)))
            .expect("pipelines");

        draws_with(device, &flat, &grow);
    });
}

#[test]
fn a_pipeline_compiled_once_it_is_used_is_not_compiled_before() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::new();

    started_making(&scratch, &shaders::DIGEST, |device| {
        let flat = flat_on(device).expect("a pipeline");

        device.keep_what_is_compiled();

        let before = scratch.bytes_kept();
        let grow = device
            .compiling_together(|device| grow_on(&device.compiling_once_used()))
            .expect("a pipeline");

        device.keep_what_is_compiled();

        assert_eq!(scratch.bytes_kept(), before);

        draws_with(device, &flat, &grow);
        device.keep_what_is_compiled();

        assert!(scratch.bytes_kept() > before);
    });
}

#[test]
fn what_is_made_after_those_compiled_together_is_compiled_at_once() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::new();

    started_making(&scratch, &shaders::DIGEST, |device| {
        let (flat, kept_for_later) = device
            .compiling_together(|device| Ok::<_, Error>((flat_on(device)?, device.clone())))
            .expect("a pipeline");

        device.keep_what_is_compiled();

        let before = scratch.bytes_kept();
        let grow = grow_on(&kept_for_later).expect("a pipeline");

        device.keep_what_is_compiled();

        assert!(scratch.bytes_kept() > before);

        draws_with(device, &flat, &grow);
    });
}

static COMPILES: RwLock<()> = RwLock::new(());

fn nothing_compiles_behind() -> RwLockWriteGuard<'static, ()> {
    static HELD_UP: AtomicUsize = AtomicUsize::new(0);

    let held = COMPILES.write();

    rayon::spawn_broadcast(|_| {
        HELD_UP.fetch_add(1, Ordering::Relaxed);
        drop(COMPILES.read());
    });

    while HELD_UP.load(Ordering::Relaxed) < rayon::current_num_threads() {
        thread::yield_now();
    }

    held
}

#[test]
fn pipelines_compiled_behind_are_drawn_with_before_their_turn_came_and_all_are_kept() {
    if gpu_is_skipped() {
        return;
    }

    let [in_turn, behind] = [(); 2].map(|()| Scratch::new());

    started_making(&in_turn, &shaders::DIGEST, |device| {
        all_computed_on(device).expect("pipelines");
        flat_on(device).expect("a pipeline");
    });

    started_making(&behind, &shaders::DIGEST, |device| {
        let held = nothing_compiles_behind();

        let ((flat, computed), mut compiling) = device
            .compiling_behind(|device| Ok::<_, Error>((flat_on(device)?, all_computed_on(device)?)))
            .expect("pipelines");

        draws_with(device, &flat, &computed[0]);

        assert!(!compiling.is_done().expect("nothing wrong"));

        drop(held);

        while !compiling.is_done().expect("nothing wrong") {
            thread::yield_now();
        }
    });

    assert!(
        behind.bytes_kept().abs_diff(in_turn.bytes_kept()) < MOST_PADDING,
        "{} bytes and {} in turn",
        behind.bytes_kept(),
        in_turn.bytes_kept()
    );
}

#[test]
fn pipelines_given_up_before_their_turn_came_are_not_compiled() {
    if gpu_is_skipped() {
        return;
    }

    let [given_up, whole] = [(); 2].map(|()| Scratch::new());

    started_making(&whole, &shaders::DIGEST, |device| {
        grow_on(device).expect("a pipeline");
    });

    started_making(&given_up, &shaders::DIGEST, |device| {
        let held = nothing_compiles_behind();

        let (_, compiling) = device.compiling_behind(all_computed_on).expect("pipelines");

        compiling.give_up();
        drop(held);
    });

    assert!(given_up.bytes_kept() < whole.bytes_kept());
}
