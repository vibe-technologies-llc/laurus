use std::time::{Duration, Instant};

use laurus_core::{Doing, records_spans, takes_spans};
use laurus_platform::Size;
use laurus_vk::{Format, Graph, HeldFor, Ledger, Load, Pixels, Recorder};

use crate::{Bench, filled, gpu_is_skipped};

const SIZE: Size = Size {
    width: 64,
    height: 64,
};
const ONE: [f32; 4] = [1.0; 4];
const FRAMES_ON_THEIR_WAY: u64 = 2;
const RUNS: u64 = 6;
const LEAST_APART: Duration = Duration::from_micros(500);

fn drawn(recorder: &mut Recorder, bench: &Bench, passes: u64) -> u64 {
    let mut graph = Graph::new();

    for _ in 0..passes {
        let picture = filled(&mut graph, &bench.flat, SIZE, ONE);

        graph.read_once_it_lands(picture, 0);
    }

    recorder.run(graph).expect("a graph that ran").run()
}

#[test]
fn what_the_card_took_is_told_of_the_run_that_asked_for_it_though_it_is_read_later() {
    if gpu_is_skipped() {
        return;
    }

    let bench = Bench::set_up();
    let mut recorder = Recorder::new(&bench.device).expect("a recorder");

    assert!(recorder.measured().passes.is_empty());

    for run in 1..=RUNS {
        assert_eq!(drawn(&mut recorder, &bench, run), run);

        let measured = recorder.measured();
        let of = run.saturating_sub(FRAMES_ON_THEIR_WAY);

        assert_eq!(measured.run, of);
        assert_eq!(measured.passes.len() as u64, 2 * of);
        assert_eq!(measured.began, None);
    }
}

#[test]
fn the_passes_of_a_run_stand_on_the_processors_clock_while_somebody_looks() {
    if gpu_is_skipped() {
        return;
    }

    let bench = Bench::set_up();
    let mut recorder = Recorder::new(&bench.device).expect("a recorder");
    let mut asked = Vec::new();

    records_spans(true);

    for _ in 1..=RUNS {
        let before = Instant::now();

        drawn(&mut recorder, &bench, 1);
        asked.push(before);
        bench.device.wait_until_idle().expect("an idle device");

        let measured = recorder.measured();
        let Some(of) = measured.run.checked_sub(1) else {
            continue;
        };

        assert_eq!(measured.began.is_some(), bench.device.tells_the_time());

        let Some(began) = measured.began else {
            continue;
        };
        let took: Duration = measured.passes.iter().map(|pass| pass.took).sum();
        let (from, to) = (asked[of as usize], asked[of as usize + 1]);

        assert!(began + LEAST_APART >= from, "{:?} early", from - began);
        assert!(began + took <= to + LEAST_APART);
    }

    let told: Vec<_> = takes_spans()
        .into_iter()
        .flat_map(|of| of.spans)
        .map(|span| (span.name, span.doing))
        .collect();

    assert!(told.contains(&("record the frame", Doing::Working)));
    assert!(told.contains(&("wait for the card", Doing::Waiting)));
    assert!(told.contains(&("submit", Doing::Working)));
}

fn held(bench: &Bench, of: HeldFor) -> u64 {
    bench
        .device
        .memory_held()
        .into_iter()
        .find_map(|(held_for, bytes)| (held_for == of).then_some(bytes))
        .expect("every kind is told")
}

#[test]
fn memory_is_told_by_what_it_is_held_for_and_comes_to_all_that_is_used() {
    if gpu_is_skipped() {
        return;
    }

    let bench = Bench::set_up();
    let before = HeldFor::ALL.map(|of| held(&bench, of));

    let mut load = Load::new(&bench.device);

    let texture = load
        .texture(&Pixels {
            format: Format::FourBytes,
            size: SIZE,
            levels: &[&[0; (SIZE.width * SIZE.height * 4) as usize]],
        })
        .expect("a texture");

    assert!(held(&bench, HeldFor::Staging) >= u64::from(SIZE.width * SIZE.height * 4));

    load.finish().expect("a load that landed");

    let ledger = Ledger::of(&bench.device, &[0; 4096]).expect("a ledger");

    bench.device.wait_until_idle().expect("an idle device");

    let grew = |of: HeldFor| held(&bench, of) - before[of as usize];

    assert_eq!(grew(HeldFor::Textures), texture.bytes());
    assert_eq!(grew(HeldFor::Tables), ledger.bytes());

    for of in [HeldFor::Meshes, HeldFor::Structures, HeldFor::Staging] {
        assert_eq!(grew(of), 0, "{of:?}");
    }

    let mut recorder = Recorder::new(&bench.device).expect("a recorder");

    drawn(&mut recorder, &bench, 1);

    let together: u64 = bench
        .device
        .memory_held()
        .into_iter()
        .map(|(_, bytes)| bytes)
        .sum();

    assert!(grew(HeldFor::TheFrame) >= u64::from(SIZE.width * SIZE.height * 4));
    assert_eq!(together, bench.device.memory().used);

    drop((texture, ledger, recorder));
    bench.device.wait_until_idle().expect("an idle device");

    assert_eq!(HeldFor::ALL.map(|of| held(&bench, of)), before);
}
