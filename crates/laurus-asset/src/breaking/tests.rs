use std::time::Instant;

use laurus_core::Further;
use laurus_fuzz::Scratch;

use super::{Cutting, chipped};
use crate::{brought::imported, library::Library, plain::Plain};

#[test]
#[ignore = "it measures and proves nothing"]
fn what_cutting_further_costs() {
    let scratch = Scratch::made();

    for (name, plain, pieces) in [
        ("wall", Plain::Wall, 56),
        ("crate", Plain::Crate, 28),
        ("ball", Plain::Ball, 32),
        ("ball", Plain::Ball, 128),
    ] {
        let path = scratch.write("plain.glb", &plain.as_glb());
        let whole = imported(&path, &Library::in_folder(scratch.path("library")))
            .expect("a model")
            .it;

        for further in [None, Further::of(1, 5), Further::of(2, 5)] {
            let cutting = Cutting::into(pieces, 1).breaking_further(further);
            let mut least = f64::INFINITY;
            let mut held = [0; 3];

            for _ in 0..5 {
                let began = Instant::now();
                let cut = chipped(&whole, cutting).expect("it is cut");

                least = least.min(began.elapsed().as_secs_f64() * 1e3);

                let bytes: usize = cut
                    .meshes
                    .iter()
                    .map(|mesh| mesh.corners.len() + size_of_val(&mesh.indices[..]))
                    .sum();
                let triangles: usize = cut.meshes.iter().map(|mesh| mesh.indices.len() / 3).sum();

                held = [cut.chips.len(), triangles, bytes / 1024];
            }

            println!(
                "{name} into {pieces}, further {}: {least:.1} ms, {held:?} chips, triangles, KiB",
                cutting.times_there_is_room_for()
            );
        }
    }
}
