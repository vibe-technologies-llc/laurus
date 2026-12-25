use std::{
    env, fs,
    path::Path,
    sync::{
        Arc,
        mpsc::{TryRecvError, channel},
    },
    thread,
};

use bevy_ecs::world::World as Entities;
use glam::{DVec2, DVec3, Mat3, Vec2, Vec3};
use laurus_asset::{Laid, Slice, SliceKey, Slices, Texture, Wanted};
use laurus_core::{BYTES_OF_A_CORNER, Coding};
use laurus_render::{ColoursIn, Gpu, Validation, World};
use laurus_scene::{Cycles, Lie, Sprite, Standing, Tile, Tilemap, Tiles};

use super::{
    HELD_BEYOND_THE_EDGES, Laying, PLACED_BEYOND_THE_EDGES, PictureCut, Sprites, laid_alike,
    quad_of, reach_of_a_sprite,
    sheet::{InFrames, Sheet},
    shows_what_is_gone, size_of_a_sprite, sprite_placed,
    tiled::{
        Chunks, Cut, LEAST_TEXELS_ACROSS_A_TILE, ReadAcross, TILES_A_CHUNK, Tileset, cut,
        keeps_still, levels_keeping_tiles_apart, quad, turned,
    },
};
use crate::{
    breaking::flat::{FlatCuttings, Parting},
    parallax::Layers,
    roots::Roots,
    watch::Watcher,
};

const GPU: &str = "LAURUS_GPU";
const SKIPPED: &str = "skip";

const WHOLE: [[f32; 2]; 2] = [[0.0, 0.0], [1.0, 1.0]];

fn entities() -> Entities {
    let mut entities = Entities::new();

    entities.init_resource::<Layers>();
    entities.init_resource::<FlatCuttings>();
    entities
}

fn a_map(wide: usize, high: usize) -> Tiles {
    let row = vec!["1"; wide].join(" ");

    Tiles::read(&vec![row; high].join("\n")).expect("a grid")
}

fn standing_at(at: DVec3) -> Standing {
    Standing {
        at,
        turned: Mat3::IDENTITY,
    }
}

fn seen_at(x: f64, y: f64) -> super::Seen {
    super::Seen {
        middle: DVec2::new(x, y),
        half: DVec2::new(8.0, 4.5),
    }
}

#[test]
fn a_tilemap_places_only_the_chunks_it_sees_and_a_margin_beyond_them() {
    let tiles = a_map(1000, 1000);
    let standing = standing_at(DVec3::new(-10.0, 10.0, 0.0));

    let placed = Chunks::seen_in(
        &tiles,
        1.0,
        &standing,
        &seen_at(300.0, -500.0).grown_by(PLACED_BEYOND_THE_EDGES),
    );
    let held = Chunks::seen_in(
        &tiles,
        1.0,
        &standing,
        &seen_at(300.0, -500.0).grown_by(HELD_BEYOND_THE_EDGES),
    );
    let side = f64::from(TILES_A_CHUNK);

    let middle = [(310.0 / side) as u32, (510.0 / side) as u32];
    let far = [middle[0] + 4, middle[1]];
    let beyond_the_edge = [middle[0] + 1, middle[1]];

    assert!(placed.has(middle));
    assert!(placed.has(beyond_the_edge));
    assert!(!placed.has(far));
    assert!(placed.each().count() <= 9, "{placed:?}");
    assert!(held.holds(&placed));
    assert!(!placed.holds(&held));
    assert!(held.each().count() <= 16, "{held:?}");
}

#[test]
fn a_view_beside_a_tilemap_places_none_of_it_and_one_over_its_corner_only_the_corner() {
    let tiles = a_map(64, 64);
    let standing = standing_at(DVec3::ZERO);

    let beside = Chunks::seen_in(&tiles, 0.5, &standing, &seen_at(-100.0, 0.0));
    let over_the_corner = Chunks::seen_in(&tiles, 0.5, &standing, &seen_at(0.0, 0.0));
    let the_whole = Chunks::all_of(&tiles);

    assert!(beside.is_empty());
    assert_eq!(beside.each().count(), 0);
    assert!(over_the_corner.has([0, 0]));
    assert!(!over_the_corner.has([1, 0]));
    assert_eq!(the_whole.each().count(), 16);
}

#[test]
fn a_turned_tilemap_is_seen_in_its_own_grid() {
    let tiles = a_map(64, 64);
    let standing = Standing {
        at: DVec3::ZERO,
        turned: Mat3::from_rotation_z(std::f32::consts::FRAC_PI_2),
    };

    let seen = Chunks::seen_in(&tiles, 1.0, &standing, &seen_at(40.0, 20.0));

    let [across, down] = [20.0 / 16.0, 40.0 / 16.0].map(|at: f64| at as u32);

    assert!(seen.has([across, down]), "{seen:?}");
}

#[test]
fn a_chunk_is_two_triangles_a_tile_and_says_which_tiles_its_set_lacks() {
    let tiles = Tiles::read("0 1 .\n. 9 3\n").expect("a grid");
    let tileset = Tileset::smooth(64, 32, [16; 2]);

    let chunk = cut(&tiles, 2.0, tileset, [0, 0], Some).expect("a chunk");
    let none = cut(&tiles, 2.0, tileset, [1, 0], Some);

    let corners: Vec<_> = chunk
        .corners
        .as_chunks::<BYTES_OF_A_CORNER>()
        .0
        .iter()
        .map(|bytes| chunk.grid.unpacked(bytes))
        .collect();
    let farthest = corners
        .iter()
        .map(|corner| Vec3::from(corner.position))
        .fold(Vec3::ZERO, |most, at| most.max(at.abs()));

    assert_eq!(corners.len(), 12);
    assert_eq!(chunk.indices.len(), 18);
    assert_eq!(chunk.past_the_set, vec![9]);
    assert!(none.is_none());
    assert!(
        (farthest - Vec3::new(6.0, 4.0, 0.0)).length() < 1e-3,
        "{farthest}"
    );
    assert!(
        corners.iter().all(
            |corner| (0.0..=1.0).contains(&corner.at[0]) && (0.0..=1.0).contains(&corner.at[1])
        )
    );
}

#[test]
fn a_flipped_sprite_reads_its_picture_mirrored_and_its_relief_the_same_way_up() {
    for flips in [[false, false], [true, false], [false, true], [true, true]] {
        let (grid, corners) = quad(ReadAcross::of(flips, WHOLE));

        let corners: Vec<_> = corners
            .as_chunks::<BYTES_OF_A_CORNER>()
            .0
            .iter()
            .map(|bytes| grid.unpacked(bytes))
            .collect();
        let [top_left, top_right, _, bottom_left] = [0, 1, 2, 3].map(|corner| corners[corner]);

        let rightward = top_right.at[0] - top_left.at[0];
        let downward = bottom_left.at[1] - top_left.at[1];
        let tangent = Vec3::from_slice(&top_left.tangent[..3]);
        let bitangent = Vec3::from(top_left.normal).cross(tangent) * top_left.tangent[3];

        assert_eq!(rightward > 0.0, !flips[0], "{flips:?}");
        assert_eq!(downward > 0.0, !flips[1], "{flips:?}");
        assert!(
            (tangent.x - rightward.signum()).abs() < 1e-2,
            "{flips:?} {tangent}"
        );
        assert!(
            (bitangent.y - downward.signum()).abs() < 1e-2,
            "{flips:?} {bitangent}"
        );
    }
}

#[test]
fn a_sprite_stands_by_its_pivot_as_large_as_it_says_and_before_what_is_on_a_lower_layer() {
    let sprite = Sprite {
        wide: Some(2.0),
        high: Some(3.0),
        pivot_up: 0.0,
        layer: 4,
        ..Sprite::default()
    };
    let standing = standing_at(DVec3::new(5.0, 1.0, 0.0));

    let quad = quad_of(&sprite, 0.25, &Slices::default(), 0);
    let (at, turned) = sprite_placed(&sprite, quad, &standing);
    let [least, most] = reach_of_a_sprite(quad);

    let feet = at + (turned * Vec3::new(0.0, -0.5, 0.0)).as_dvec3();

    assert!(
        (feet - DVec3::new(5.0, 1.0, 0.04)).length() < 1e-6,
        "{feet}"
    );
    assert!((turned * Vec3::ONE - Vec3::new(2.0, 3.0, 1.0)).length() < 1e-6);
    assert_eq!(least, Vec3::new(-1.0, 0.0, 0.0));
    assert_eq!(most, Vec3::new(1.0, 3.0, 0.0));
}

#[test]
fn a_sprite_without_a_size_takes_its_pictures_proportions_from_the_side_it_says() {
    let unsaid = Sprite::default();
    let high = Sprite {
        high: Some(3.0),
        ..Sprite::default()
    };
    let wide = Sprite {
        wide: Some(3.0),
        ..Sprite::default()
    };

    assert_eq!(size_of_a_sprite(&unsaid, 2.0), Vec2::new(2.0, 1.0));
    assert_eq!(size_of_a_sprite(&unsaid, 0.5), Vec2::new(0.5, 1.0));
    assert_eq!(size_of_a_sprite(&high, 0.5), Vec2::new(1.5, 3.0));
    assert_eq!(size_of_a_sprite(&wide, 0.5), Vec2::new(3.0, 6.0));
}

#[test]
fn a_tileset_read_nearest_keeps_only_the_levels_whose_texels_never_cross_a_tile() {
    let kept = levels_keeping_tiles_apart([16; 2], [64, 32], 7);
    let odd = levels_keeping_tiles_apart([16; 2], [48, 40], 6);
    let few = levels_keeping_tiles_apart([16; 2], [64, 32], 2);
    let uneven = levels_keeping_tiles_apart([16; 2], [34, 32], 6);
    let small = levels_keeping_tiles_apart([LEAST_TEXELS_ACROSS_A_TILE; 2], [8, 8], 4);

    assert_eq!(kept, 3);
    assert_eq!(16 >> (kept - 1), LEAST_TEXELS_ACROSS_A_TILE);
    assert_eq!(odd, 3);
    assert_eq!(few, 2);
    assert_eq!(uneven, 2);
    assert_eq!(small, 1);
}

#[test]
fn a_tile_read_nearest_is_inset_by_a_share_of_its_coarsest_texel_and_never_reaches_its_neighbour() {
    let tiles = Tiles::read("0 1\n2 3\n").expect("a grid");
    let smooth = Tileset::smooth(32, 32, [16; 2]);
    let nearest = Tileset::nearest(
        32,
        32,
        [16; 2],
        levels_keeping_tiles_apart([16; 2], [32, 32], 6),
    );

    let reads = |tileset: Tileset| {
        let chunk = cut(&tiles, 1.0, tileset, [0, 0], Some).expect("a chunk");

        chunk
            .corners
            .as_chunks::<BYTES_OF_A_CORNER>()
            .0
            .iter()
            .map(|bytes| Vec2::from(chunk.grid.unpacked(bytes).at) * 32.0)
            .collect::<Vec<_>>()
    };
    let inset = |reads: &[Vec2]| {
        reads
            .iter()
            .flat_map(|at| [at.x, at.y])
            .map(|texel| {
                let within = texel.rem_euclid(16.0);

                within.min(16.0 - within)
            })
            .fold(f32::INFINITY, f32::min)
    };

    let [smooth, nearest] = [reads(smooth), reads(nearest)];
    let coarsest = 4.0;

    assert!((inset(&smooth) - 0.5).abs() < 1e-3, "{}", inset(&smooth));
    assert!(inset(&nearest) > 0.0, "{}", inset(&nearest));
    assert!(
        inset(&nearest) * 64.0 / coarsest > 0.99,
        "{}",
        inset(&nearest)
    );
    assert!(inset(&nearest) < 0.1, "{}", inset(&nearest));
}

#[test]
fn a_frame_of_a_sheet_reads_its_own_square_inset_from_its_neighbours_and_a_lone_picture_reads_all()
{
    let sheet = Sheet::of(&Sprite {
        columns: 4,
        rows: 2,
        ..Sprite::default()
    });
    let alone = Sheet::of(&Sprite::default());

    let [from, to] = sheet.corners_of(5, [64, 32], 0.5);
    let texels = |[across, down]: [f32; 2]| [across * 64.0, down * 32.0];

    assert_eq!(sheet.frames(), 8);
    assert_eq!(sheet.frame([64, 32]), Some([16, 16]));
    assert_eq!(sheet.frame([66, 32]), None);
    assert_eq!(texels(from), [16.5, 16.5]);
    assert_eq!(texels(to), [31.5, 31.5]);
    assert_eq!(alone.corners_of(0, [64, 32], 0.5), WHOLE);
    assert!((sheet.proportions(2.0) - 1.0).abs() < 1e-6);
}

#[test]
fn a_sheet_of_pixel_art_keeps_only_the_levels_in_which_a_frame_is_whole() {
    let tall = levels_keeping_tiles_apart([16, 32], [64, 64], 7);
    let narrow = levels_keeping_tiles_apart([8, 32], [64, 64], 7);
    let wide = levels_keeping_tiles_apart([12, 16], [48, 32], 7);

    assert_eq!(tall, 3);
    assert_eq!(narrow, 2);
    assert_eq!(wide, 2);
}

#[test]
fn sprites_let_go_of_wait_for_what_is_still_bringing_one() {
    if env::var(GPU).as_deref() == Ok(SKIPPED) {
        return;
    }

    let folder = env::temp_dir();
    let roots = Roots::of(&folder.join("scene.toml"), None, &folder);
    let watcher = Watcher::within(roots.clone());
    let wanted = Wanted::default();
    let gpu = Gpu::without_a_window(c"sprites", Validation::Off).expect("a device");

    let mut world = World::new(&gpu).expect("a world");
    let mut entities = entities();
    let mut sprites = Sprites::kept_in(folder.join("library"), roots, &watcher, wanted.clone());

    entities.spawn((
        Sprite {
            picture: "nowhere.png".to_owned(),
            ..Sprite::default()
        },
        Standing::default(),
    ));

    let dresser = Arc::clone(&sprites.dresser);
    let (locks, is_locked) = channel();
    let (goes_on, waits) = channel::<()>();

    let holds_it_up = thread::spawn(move || {
        let kept = dresser.kept.lock();

        locks.send(()).expect("a test");

        while !wanted.is_given_up() && waits.try_recv() == Err(TryRecvError::Empty) {
            thread::yield_now();
        }

        drop(kept);

        dresser
    });

    is_locked.recv().expect("a lock");
    sprites.follow(&mut entities, &mut world);

    assert_eq!(sprites.is_bringing(), Some("nowhere.png"));

    let held = Arc::downgrade(&sprites.dresser);

    drop(sprites);

    let holders = held.strong_count();

    drop(goes_on);
    holds_it_up.join().expect("a lock let go of");

    assert_eq!(holders, 1);
}

#[test]
fn pictures_cut_at_other_shares_are_worn_whole_and_those_cut_alike_in_their_cells() {
    let worn = |side: u32, cells: Option<[u32; 2]>| {
        Some(Arc::new(Texture {
            coding: Coding::FourCurvedChannelBlocks,
            width: 1,
            height: 1,
            levels: Vec::new(),
            laid: cells.map(|count| Laid {
                source: [side; 2],
                cell: count.map(|count| side / count),
                pitch: count.map(|count| side / count * 2),
                offset: count.map(|count| side / count / 2),
                count,
            }),
            colours: ColoursIn::Bt709,
        }))
    };

    let set = worn(128, Some([4, 4]));
    let half = worn(64, Some([4, 4]));
    let fewer = worn(64, Some([2, 2]));
    let whole = worn(128, None);

    let alike = |worn: [&Option<Arc<Texture>>; 3]| match laid_alike(&worn) {
        Laying::Alike(laid) => Some(laid.map(|laid| laid.count)),
        Laying::Otherwise => None,
    };

    assert_eq!(alike([&set, &half, &None]), Some(Some([4, 4])));
    assert_eq!(alike([&whole, &None, &whole]), Some(None));
    assert_eq!(alike([&None, &None, &None]), Some(None));
    assert_eq!(alike([&set, &fewer, &None]), None);
    assert_eq!(alike([&set, &None, &whole]), None);
}

#[test]
fn a_tilemap_painted_while_it_is_played_never_goes_from_the_picture() {
    if env::var(GPU).as_deref() == Ok(SKIPPED) {
        return;
    }

    let folder = env::temp_dir();
    let roots = Roots::of(&folder.join("scene.toml"), None, &folder);
    let watcher = Watcher::within(roots.clone());
    let gpu = Gpu::without_a_window(c"tilemaps", Validation::Off).expect("a device");

    let mut world = World::new(&gpu).expect("a world");
    let mut entities = entities();
    let mut sprites = Sprites::kept_in(folder.join("library"), roots, &watcher, Wanted::default());

    let standing = Standing::default();
    let ground = entities
        .spawn((
            Tilemap {
                tiles: "0 0\n".into(),
                ..Tilemap::default()
            },
            standing,
        ))
        .id();
    let paints = |entities: &mut Entities, tiles: &str| {
        entities
            .get_mut::<Tilemap>(ground)
            .expect("a tilemap")
            .tiles = tiles.into();
    };

    sprites.follow_until_all_is_here(&mut entities, &mut world);

    let at_first = sprites.tilemap_stood(ground, &standing, 0.0);

    paints(&mut entities, "0 .\n");
    sprites.follow(&mut entities, &mut world);

    let as_it_changes = sprites.tilemap_stood(ground, &standing, 0.0);

    paints(&mut entities, ". 0\n");
    sprites.follow(&mut entities, &mut world);

    let as_it_changes_again = sprites.tilemap_stood(ground, &standing, 0.0);

    sprites.follow_until_all_is_here(&mut entities, &mut world);

    let changed = sprites.tilemap_stood(ground, &standing, 0.0);

    paints(&mut entities, "");
    sprites.follow(&mut entities, &mut world);

    let cleared = sprites.tilemap_stood(ground, &standing, 0.0);

    assert_eq!(at_first.len(), 1);
    assert_eq!(as_it_changes.len(), 1);
    assert_eq!(as_it_changes_again.len(), 1);
    assert_eq!(changed.len(), 1);
    assert_ne!(changed[0].mesh, at_first[0].mesh);
    assert!(cleared.is_empty());
}

#[test]
fn a_tilemap_painted_every_frame_is_shown_as_it_was_a_little_before_and_painted_unseen_stays() {
    const FRAMES: u32 = 40;
    const COLUMNS: usize = 1000;

    if env::var(GPU).as_deref() == Ok(SKIPPED) {
        return;
    }

    let folder = env::temp_dir();
    let roots = Roots::of(&folder.join("scene.toml"), None, &folder);
    let watcher = Watcher::within(roots.clone());
    let gpu = Gpu::without_a_window(c"tilemaps", Validation::Off).expect("a device");

    let mut world = World::new(&gpu).expect("a world");
    let mut entities = entities();
    let mut sprites = Sprites::kept_in(folder.join("library"), roots, &watcher, Wanted::default());

    let standing = Standing::default();
    let ground = entities
        .spawn((
            Tilemap {
                tiles: vec![vec!["0"; COLUMNS].join(" "); 40].join("\n").into(),
                ..Tilemap::default()
            },
            standing,
        ))
        .id();
    let paints = |entities: &mut Entities, cell: [usize; 2], tile: u32| {
        let mut tilemap = entities.get_mut::<Tilemap>(ground).expect("a tilemap");

        let mut tiles = tilemap.tiles.grid().expect("a grid");

        assert!(tiles.put(cell, Some(tile)));

        tilemap.tiles = tiles.into();
    };

    let shown = |sprites: &Sprites| -> Vec<_> {
        sprites
            .tilemap_stood(ground, &standing, 0.0)
            .iter()
            .map(|placing| placing.mesh)
            .collect()
    };

    sprites.sees([seen_at(10.0, -5.0)]);
    sprites.follow_until_all_is_here(&mut entities, &mut world);

    let at_first = shown(&sprites);

    paints(&mut entities, [COLUMNS - 1, 0], 7);
    sprites.follow(&mut entities, &mut world);

    assert!(!at_first.is_empty());
    assert_eq!(sprites.is_bringing(), None);
    assert_eq!(shown(&sprites), at_first);

    let mut before = at_first;
    let mut times_shown_anew = 0;

    for frame in 0..FRAMES {
        paints(&mut entities, [2, 2], 1 + frame);

        while frame % 3 == 0
            && let [coming] = &sprites.coming[..]
            && !coming.thread.is_finished()
        {
            thread::yield_now();
        }

        sprites.follow(&mut entities, &mut world);

        let now = shown(&sprites);

        assert!(!now.is_empty(), "nothing is shown in frame {frame}");
        assert!(sprites.coming.len() <= 1);

        times_shown_anew += u32::from(now != before);
        before = now;
    }

    assert!(
        times_shown_anew >= FRAMES / 4,
        "shown anew {times_shown_anew} times while painted"
    );
}

fn what_each_tile_reads(cut: &Cut) -> Vec<Vec2> {
    cut.corners
        .as_chunks::<BYTES_OF_A_CORNER>()
        .0
        .iter()
        .step_by(4)
        .map(|bytes| Vec2::from(cut.grid.unpacked(bytes).at) * 64.0)
        .collect()
}

#[test]
fn a_tile_that_turns_is_cut_apart_from_those_that_keep_still_and_begins_from_its_own_place() {
    let tiles = Tiles::read("0 5 4\n6 1 9\n").expect("a grid");
    let cycles = Cycles::read("4-6 2\n9 10 1").expect("cycles");
    let tileset = Tileset::nearest(64, 64, [16; 2], 1);

    let still = cut(&tiles, 1.0, tileset, [0, 0], keeps_still(&cycles)).expect("two tiles");
    let (number, water) = cycles.iter().enumerate().next().expect("a cycle");

    let reads = |by: usize| {
        cut(
            &tiles,
            1.0,
            tileset,
            [0, 0],
            turned(&cycles, (number, water), by),
        )
        .map(|cut| what_each_tile_reads(&cut))
        .expect("three tiles")
    };
    let of_the_tiles =
        |tiles: [u32; 3]| tiles.map(|tile| Vec2::new((tile % 4) as f32, (tile / 4) as f32) * 16.0);

    assert_eq!(still.indices.len(), 12);

    for (by, tiles) in [[5, 4, 6], [6, 5, 4], [4, 6, 5]].into_iter().enumerate() {
        for (read, own) in reads(by).into_iter().zip(of_the_tiles(tiles)) {
            assert!((read - own).abs().max_element() < 0.1, "{by} {read} {own}");
        }
    }
}

#[test]
fn a_look_written_again_takes_over_only_where_no_picture_of_it_is_lost() {
    let [all, none] = [[true; 3], [false; 3]];

    assert!(shows_what_is_gone(all, none));
    assert!(shows_what_is_gone(all, [true, false, true]));
    assert!(!shows_what_is_gone(all, all));
    assert!(!shows_what_is_gone(none, none));
    assert!(!shows_what_is_gone([true, false, false], all));
}

fn corners_of(chunk: &Cut) -> Vec<laurus_core::Corner> {
    chunk
        .corners
        .as_chunks::<BYTES_OF_A_CORNER>()
        .0
        .iter()
        .map(|bytes| chunk.grid.unpacked(bytes))
        .collect()
}

#[test]
fn a_turned_or_mirrored_tile_reads_its_picture_so_and_lights_its_relief_the_same_way() {
    for tileset in [
        Tileset::smooth(64, 32, [16; 2]),
        Tileset::nearest(64, 32, [16; 2], 3),
    ] {
        let upright = cut(&a_map(1, 1), 1.0, tileset, [0, 0], Some).expect("a chunk");
        let upright = corners_of(&upright);
        let [from, to] = [upright[0].at, upright[2].at];

        for lie in Lie::ALL {
            let mut tiles = a_map(1, 1);

            tiles.lay([0, 0], Tile::new(1, lie));

            let chunk = cut(&tiles, 1.0, tileset, [0, 0], Some).expect("a chunk");
            let corners = corners_of(&chunk);

            for (corner, was) in corners.iter().zip(&upright) {
                let [across, up] = [corner.position[0], corner.position[1] + 1.0];

                let [was_across, was_up] =
                    lie.moves_back([f64::from(across).round(), f64::from(up).round()]);

                let wanted = [
                    if was_across == 0.0 { from[0] } else { to[0] },
                    if was_up == 0.0 { to[1] } else { from[1] },
                ];

                assert!(
                    (Vec2::from(corner.at) - Vec2::from(wanted)).length() < 1e-4,
                    "{lie:?} {corner:?}"
                );
                assert_eq!(corner.position, was.position, "{lie:?}");
                assert_eq!(corner.normal, was.normal, "{lie:?}");
            }

            let [top_left, top_right, bottom_left] = [0, 1, 3].map(|at| corners[at]);

            let along_across = Vec2::new(
                top_right.at[0] - top_left.at[0],
                top_right.at[1] - top_left.at[1],
            );
            let along_down = Vec2::new(
                bottom_left.at[0] - top_left.at[0],
                bottom_left.at[1] - top_left.at[1],
            );

            let rises_with = |across: bool| {
                let part = |at: Vec2| if across { at.x } else { at.y };

                Vec2::new(part(along_across), -part(along_down)).normalize()
            };

            let tangent = Vec2::new(top_left.tangent[0], top_left.tangent[1]);
            let bitangent = Vec3::from(top_left.normal)
                .cross(Vec3::from_slice(&top_left.tangent[..3]))
                * top_left.tangent[3];

            assert!(
                (tangent - rises_with(true)).length() < 1e-2,
                "{lie:?} {tangent}"
            );
            assert!(
                (bitangent.truncate() + rises_with(false)).length() < 1e-2,
                "{lie:?} {bitangent}"
            );
        }
    }
}

fn slices_of_feet() -> Slices {
    Slices {
        size: [10, 20],
        each: vec![Slice {
            name: "feet".to_owned(),
            keys: vec![
                SliceKey {
                    frame: 1,
                    origin: [0; 2],
                    size: [0; 2],
                    pivot: Some([2, 20]),
                },
                SliceKey {
                    frame: 2,
                    origin: [0; 2],
                    size: [0; 2],
                    pivot: Some([10, 10]),
                },
            ],
        }],
    }
}

fn on_its_feet() -> Sprite {
    Sprite {
        high: Some(2.0),
        pivot_of: "feet".to_owned(),
        ..Sprite::default()
    }
}

#[test]
fn a_sprite_stands_on_the_pivot_of_the_frame_shown_mirrored_as_it_is_and_on_its_shares_where_none()
{
    let slices = slices_of_feet();
    let pivot_of = |sprite: &Sprite, frame| quad_of(sprite, 0.5, &slices, frame).pivot;
    let flipped = Sprite {
        flips_across: true,
        flips_up: true,
        ..on_its_feet()
    };
    let of_no_slice = Sprite {
        pivot_of: "tail".to_owned(),
        pivot_across: 0.25,
        ..on_its_feet()
    };

    assert_eq!(pivot_of(&on_its_feet(), 0), Vec2::new(0.5, 0.5));
    assert_eq!(pivot_of(&on_its_feet(), 1), Vec2::new(0.2, 0.0));
    assert_eq!(pivot_of(&on_its_feet(), 5), Vec2::new(1.0, 0.5));
    assert_eq!(pivot_of(&flipped, 1), Vec2::new(0.8, 1.0));
    assert_eq!(pivot_of(&of_no_slice, 2), Vec2::new(0.25, 0.5));
}

#[test]
fn what_is_drawn_what_is_picked_and_what_breaks_lie_in_one_place() {
    let slices = slices_of_feet();
    let sprite = Sprite {
        flips_across: true,
        ..on_its_feet()
    };
    let standing = standing_at(DVec3::new(3.0, 4.0, 0.0));
    let cut = PictureCut::of(
        &sprite,
        Parting {
            pieces: 4,
            seed: 1,
            further: None,
        },
    );

    for frame in 0..4 {
        let quad = quad_of(&sprite, 0.5, &slices, frame);
        let (at, turned) = sprite_placed(&sprite, quad, &standing);
        let [least, most] = reach_of_a_sprite(quad);

        let drawn = [Vec3::new(-0.5, -0.5, 0.0), Vec3::new(0.5, 0.5, 0.0)]
            .map(|corner| at + (turned * corner).as_dvec3() - standing.at);

        assert!((drawn[0] - least.as_dvec3()).length() < 1e-5, "{frame}");
        assert!((drawn[1] - most.as_dvec3()).length() < 1e-5, "{frame}");
        assert_eq!(
            cut.reach(0.5, &slices, frame),
            [least, most].map(Vec3::truncate)
        );
    }
}

#[test]
fn a_loose_picture_is_told_by_what_is_found_in_it_and_is_shown_whole_where_it_cannot_be() {
    let scratch = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/tmp")
        .join(format!("loose-{}", std::process::id()));

    fs::create_dir_all(&scratch).expect("a folder");

    let mut bytes = Vec::new();

    let mut encoder = png::Encoder::new(&mut bytes, 8, 2);

    encoder.set_color(png::ColorType::GrayscaleAlpha);

    let mut writer = encoder.write_header().expect("a header");
    let texels: Vec<u8> = (0..16)
        .flat_map(|at| {
            [
                255,
                if [0, 1, 5].contains(&(at % 8)) {
                    255
                } else {
                    0
                },
            ]
        })
        .collect();

    writer.write_image_data(&texels).expect("texels");
    drop(writer);

    fs::write(scratch.join("loose.png"), bytes).expect("a file");
    fs::write(scratch.join("broken.png"), b"no picture").expect("a file");

    let written = Sheet {
        columns: 7,
        rows: 7,
    };
    let mut refused = 0;

    let mut in_frames = |file: &str| {
        InFrames::of_the_picture(
            (file, true),
            written,
            |file| Some(scratch.join(file)),
            |_| refused += 1,
        )
    };

    let found = in_frames("loose.png");
    let whole = in_frames("broken.png");

    assert_eq!((found.frames, found.is_loose), (2, true));
    assert_eq!(found.sheet.frames(), 2);
    assert_eq!((whole.sheet, whole.is_loose, refused), (written, false, 1));
}
