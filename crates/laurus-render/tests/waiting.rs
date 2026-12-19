use laurus_platform::Size;
use laurus_render::{shaders::Waiting, waiting_into};
use laurus_vk::{Canvas, Format, Graph};

use crate::{Bench, gpu_is_skipped};

const PICTURE: Size = Size {
    width: 320,
    height: 180,
};
const BRIGHTER_THAN_THE_BACKDROP: f32 = 0.1;

fn lit(picture: &[[f32; 4]]) -> Vec<usize> {
    (0..picture.len())
        .filter(|at| picture[*at][1] > BRIGHTER_THAN_THE_BACKDROP)
        .collect()
}

#[test]
fn the_picture_shown_while_a_scene_opens_is_dark_and_moves() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let waiting =
        waiting_into(&Canvas::of_pictures(&bench.device, Format::FourFloats)).expect("a pipeline");

    let mut after = |seconds: f32| {
        let mut graph = Graph::new();

        let blank = graph.picture(PICTURE, Format::FourFloats);
        let pushed = Waiting {
            seconds,
            across_over_down: PICTURE.width as f32 / PICTURE.height as f32,
        };

        let filled = graph.fill(blank, &waiting, &pushed.bytes()).picture();
        let reading = graph.read(filled);

        bench
            .recorder
            .run(graph)
            .expect("a graph that ran")
            .pixels(reading)
    };

    let pictures = [0.6, 1.2].map(&mut after);
    let pixels = pictures[0].len();
    let [early, late] = pictures.map(|picture| lit(&picture));

    for lit in [&early, &late] {
        assert!(!lit.is_empty());
        assert!(lit.len() * 100 < pixels);
    }

    assert_ne!(early, late);
}
