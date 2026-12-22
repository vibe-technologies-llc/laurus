use std::{
    collections::BTreeSet,
    sync::Arc,
    time::{Duration, Instant},
};

use bevy_ecs::world::World;

use super::id;
use crate::{
    id::Known,
    mirror::Mirror,
    parts::Tilemap,
    registry::Registry,
    scene::{Parts, Scene, Written},
    tiles::{MOST_BLOCKS_LAID_AT_ONCE, Room, Tiles},
    wire::{Seen, Telling, Wire},
};

const ROUNDS: usize = 9;
const OF_A_PIECE: Room = Room {
    bytes: 48 << 10,
    blocks: MOST_BLOCKS_LAID_AT_ONCE / 4,
};

type Paints = fn(&mut Tiles, u32);

fn map_of(wide: usize, high: usize) -> Tiles {
    let row = |row: usize| {
        (0..wide)
            .map(|column| ((column / 7 + row / 5) % 13).to_string())
            .collect::<Vec<_>>()
            .join(" ")
    };

    Tiles::read(&(0..high).map(row).collect::<Vec<_>>().join("\n")).expect("a grid")
}

fn a_cell(tiles: &mut Tiles, round: u32) {
    tiles.put([tiles.wide() / 2, tiles.high() / 2], Some(100 + round));
}

fn a_stretch(tiles: &mut Tiles, round: u32) {
    for column in 0..20 {
        for row in 0..4 {
            tiles.put([5 + column, 1 + row], Some(100 + round));
        }
    }
}

fn the_whole(tiles: &mut Tiles, round: u32) {
    for row in 0..tiles.high() {
        for column in 0..tiles.wide() {
            tiles.put([column, row], Some(100 + round));
        }
    }
}

fn middle_of(mut took: Vec<Duration>) -> [f64; 3] {
    took.sort();

    [took[1], took[took.len() / 2], took[took.len() - 2]].map(|took| took.as_secs_f64() * 1e3)
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_it_costs_to_tell_a_guest_of_a_painted_map() {
    let registry = Registry::default();
    let wire = Wire::of(&registry);
    let wall = id("wall");

    for [wide, high] in [[88, 8], [512, 512], [4096, 4096]] {
        for (what, paints) in [
            ("a cell", a_cell as Paints),
            ("a stretch", a_stretch),
            ("the whole", the_whole),
        ] {
            let [mut host, mut guest] = [(); 2].map(|()| World::new());

            for world in [&mut host, &mut guest] {
                world.init_resource::<Known>();
            }

            let mut tiles = map_of(wide, high);

            let painted = host
                .spawn((
                    wall.clone(),
                    Tilemap {
                        tiles: tiles.clone().into(),
                        ..Tilemap::default()
                    },
                ))
                .id();
            let mut mirror = Mirror::default();
            let mut seen = Seen::default();
            let mut told = Written::default();
            let mut costs = [Vec::new(), Vec::new()];
            let mut sizes = Vec::new();

            for round in 0..=ROUNDS {
                if round > 0 {
                    paints(&mut tiles, round as u32);
                    host.get_mut::<Tilemap>(painted).expect("a map").tiles = tiles.clone().into();
                }

                host.clear_trackers();

                let begun = Instant::now();

                mirror.follows_by(&mut host, &registry);

                let held = Arc::clone(&mirror.of(painted).expect("mirrored").written);
                let mut has_come = round > 0;
                let mut is_all = false;
                let mut size = 0;
                let mut packing = begun.elapsed();
                let mut following = Duration::ZERO;

                while !is_all {
                    let begun = Instant::now();
                    let mut bytes = Vec::new();
                    let telling = if has_come {
                        Telling::Changes {
                            number: 1,
                            before: &told,
                            after: &held,
                        }
                    } else {
                        Telling::Comes {
                            number: 1,
                            id: &wall,
                            written: &held,
                        }
                    };
                    let mut room = OF_A_PIECE;

                    let cut_short = wire.packed_within(telling, &mut room, &mut bytes);

                    is_all = cut_short.is_none();
                    has_come = true;
                    told = cut_short.unwrap_or_else(|| held.as_ref().clone());
                    size += bytes.len();
                    packing += begun.elapsed();

                    let begun = Instant::now();

                    wire.unpacked(&bytes, &mut seen).expect("it is read");
                    Scene {
                        whole: Parts::new(),
                        entities: [(wall.clone(), seen.written(&wall).expect("seen").clone())]
                            .into(),
                        ..Scene::default()
                    }
                    .followed_by(&mut guest, &registry, &BTreeSet::from([wall.clone()]))
                    .expect("it follows");

                    following += begun.elapsed();
                }

                assert!(told == *held);

                sizes.push(size);

                if round > 0 {
                    costs[0].push(packing);
                    costs[1].push(following);
                }
            }

            let [host, guest] = costs.map(middle_of);

            println!(
                "{wide}x{high} {what}: comes {} B, changes {} B, host {host:.3?} ms, guest {guest:.3?} ms",
                sizes[0], sizes[ROUNDS]
            );
        }
    }
}
