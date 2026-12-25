use std::{collections::BTreeMap, sync::Arc, time::Duration};

use glam::{DVec3, Vec2};
use laurus_asset::{Covering, Ground, Heights, Lay};
use laurus_navigation::{Footing as Number, Tile, TileAt};
use laurus_scene::{Place, Scene, Terrain, Tilemap, Tiles};
use laurus_script::{Faults, Scripts};

use super::{A_SIXTIETH, SECONDS, after_steps, at, entity, has_arrived, saved, until};
use crate::{
    game::Game,
    navigation::{Covers, Footing, Navigates, Navigation, REACH_OF_AN_AGENT, verbs::kind_at},
    saves::{changes_in, comes_back_in},
};

const RATES: [u32; 3] = [30, 60, 144];
const METRES_A_BORDER_IS_ROUNDED_BY: f64 = 0.4;
const FROM: [f64; 3] = [-12.0, 0.02, 0.0];
const TO: [f64; 3] = [12.0, 0.0, 0.0];

const A_COUNTRY: &str = r#"
laurus = "scene"
version = 1

[entities.ground]
place.at = [0.0, -0.5, 0.0]
solid.size = [60.0, 1.0, 60.0]

[entities.road]
place.at = [0.0, 0.0, 0.0]
footing = { kind = "road", shape = "outline", over = 1, points = "-14 -2, -10 -2, -10 6, 10 6, 10 -2, 14 -2, 14 10, -14 10" }

[entities.lawn]
place.at = [0.0, 0.0, 0.0]
footing = { kind = "lawn", size = [40.0, 1.0, 40.0] }
"#;

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn someone(id: &str, at: [f64; 3], to: [f64; 3], costs: &str) -> String {
    format!(
        "\n[entities.{id}]\nplace.at = {at:?}\nwalker = {{ height = 1.2, step = 0.2 }}\n\
         navigates = {{ speed = 3.0, to = {to:?}, costs = \"\"\"\n{costs}\n\"\"\" }}\n"
    )
}

fn is_well_on(game: &mut Game, id: &str) -> Option<String> {
    let feet = at(game, id);
    let kind = kind_at(&mut game.world, feet);

    let is_alike_around = [DVec3::X, DVec3::NEG_X, DVec3::Z, DVec3::NEG_Z]
        .map(|aside| {
            kind_at(
                &mut game.world,
                feet + aside * METRES_A_BORDER_IS_ROUNDED_BY,
            )
        })
        .iter()
        .all(|around| *around == kind);

    kind.filter(|_| is_alike_around)
}

fn walked(game: &mut Game, id: &str, seconds: usize) -> BTreeMap<Option<String>, f64> {
    let mut over: BTreeMap<Option<String>, f64> = BTreeMap::new();

    for _ in 0..seconds * SECONDS {
        if has_arrived(game, id) {
            break;
        }

        let before = at(game, id);

        game.advance(A_SIXTIETH);

        let kind = is_well_on(game, id);

        *over.entry(kind).or_default() += at(game, id).distance(before);
    }

    over
}

fn metres_over(walked: &BTreeMap<Option<String>, f64>, kind: &str) -> f64 {
    walked
        .iter()
        .filter(|(walked, _)| walked.as_deref() == Some(kind))
        .map(|(_, metres)| metres)
        .sum()
}

fn metres_in_all(walked: &BTreeMap<Option<String>, f64>) -> f64 {
    walked.values().sum()
}

fn falls_short(game: &Game, id: &str) -> bool {
    game.world
        .get::<Navigates>(entity(game, id))
        .is_some_and(|navigates| navigates.falls_short)
}

#[test]
fn a_cart_keeps_to_the_longer_road_a_deer_to_the_lawn_and_who_minds_neither_goes_straight() {
    let mut scene = A_COUNTRY.to_owned();

    scene += &someone("cart", FROM, TO, "road: 0.4");
    scene += &someone(
        "deer",
        [-8.0, 0.02, -4.0],
        [-4.0, 0.0, -14.0],
        "road: never",
    );
    scene += &someone("walker", [-12.0, 0.02, -8.0], [12.0, 0.0, -8.0], "");

    let mut game = begun(&scene);

    let cart = walked(&mut game, "cart", 40);
    let ends = at(&game, "cart");

    assert!(ends.distance(DVec3::from(TO)) < 0.4, "{ends}");
    assert!(metres_in_all(&cart) > 30.0, "{cart:?}");
    assert!(metres_over(&cart, "lawn") < 1.5, "{cart:?}");

    let mut game = begun(&scene);

    let walker = walked(&mut game, "walker", 40);
    let straight = metres_in_all(&walker);

    assert!((23.0..24.5).contains(&straight), "{walker:?}");

    let mut game = begun(&scene);

    let deer = walked(&mut game, "deer", 60);

    assert!(has_arrived(&game, "deer"), "{}", at(&game, "deer"));
    assert!(metres_over(&deer, "road") < 0.3, "{deer:?}");
    assert!(metres_in_all(&deer) > 28.0, "{deer:?}");
}

#[test]
fn a_way_over_what_is_never_walked_is_not_taken_and_the_walker_says_it_falls_short() {
    const A_MOAT: &str = r#"
[entities.moat]
place.at = [0.0, 0.0, 0.0]
footing = { kind = "water", size = [4.0, 1.0, 80.0] }
"#;

    let ground = A_COUNTRY.split("[entities.road]").next().expect("a floor");
    let scene = format!(
        "{ground}{A_MOAT}{}",
        someone("guard", FROM, TO, "water: never")
    );
    let mut game = begun(&scene);

    let is_told = until(&mut game, 30, |game| falls_short(game, "guard"));
    let ends = at(&game, "guard");

    assert!(is_told, "{ends}");
    assert!((-2.6..-1.8).contains(&ends.x), "{ends}");

    game.world
        .get_mut::<Navigates>(entity(&game, "guard"))
        .expect("it navigates")
        .costs = "water: 9".to_owned();

    assert!(until(&mut game, 30, |game| has_arrived(game, "guard")));
}

#[test]
fn a_kind_moved_renamed_or_taken_away_changes_the_ways_over_it() {
    const A_FIELD: &str = r#"
[entities.field]
place.at = [0.0, 0.0, 0.0]
footing = { kind = "crops", size = [6.0, 1.0, 20.0] }
"#;

    let ground = A_COUNTRY.split("[entities.road]").next().expect("a floor");
    let scene = format!(
        "{ground}{A_FIELD}{}",
        someone("guard", [-20.0, 0.02, 0.0], [20.0, 0.0, 0.0], "crops: 20")
    );
    let farthest_aside = |changes: &dyn Fn(&mut Game)| {
        let mut game = begun(&scene);
        let mut aside: f64 = 0.0;

        after_steps(&mut game, 60, |_| A_SIXTIETH);
        changes(&mut game);

        for _ in 0..40 * SECONDS {
            if has_arrived(&game, "guard") {
                return aside;
            }

            game.advance(A_SIXTIETH);
            aside = aside.max(at(&game, "guard").z.abs());
        }

        panic!("the guard is at {}", at(&game, "guard"));
    };
    let field = |game: &Game| entity(game, "field");

    let left_as_it_was = farthest_aside(&|_| ());
    let moved = farthest_aside(&|game| {
        let field = field(game);

        game.world.get_mut::<Place>(field).expect("a place").at = [0.0, 0.0, 6.0];
    });
    let renamed = farthest_aside(&|game| {
        let field = field(game);

        game.world.get_mut::<Footing>(field).expect("a kind").kind = "grass".to_owned();
    });
    let taken_away = farthest_aside(&|game| {
        let field = field(game);

        game.world.despawn(field);
    });

    assert!((9.0..11.5).contains(&left_as_it_was), "{left_as_it_was}");
    assert!((3.5..5.5).contains(&moved), "{moved}");
    assert!(renamed < 6.0, "{renamed}");
    assert!(taken_away < 6.0, "{taken_away}");
}

#[test]
fn a_walk_over_kinds_ends_alike_at_every_rate_of_frames_and_from_its_tape() {
    let scene = format!("{A_COUNTRY}{}", someone("cart", FROM, TO, "road: 0.4"));
    let ends = RATES.map(|rate| {
        let mut game = begun(&scene);

        after_steps(&mut game, 7 * 60, |_| {
            Duration::from_nanos(u64::from(1_000_000_000 / rate + 1))
        });

        at(&game, "cart")
    });

    let mut taped = begun(&scene);
    let mut replayed = begun(&scene);

    taped.record();
    after_steps(&mut taped, 7 * 60, |frame| {
        Duration::from_micros(4_000 + 1_300 * (frame % 9))
    });

    for taped in taped.recorded() {
        replayed.replay(&taped);
    }

    assert!(ends[0].z < -5.0, "{ends:?}");
    assert_eq!(ends[0], ends[1]);
    assert_eq!(ends[1], ends[2]);
    assert_eq!(ends[2], at(&replayed, "cart"));
}

#[test]
fn a_save_keeps_what_ground_costs_and_the_cart_keeps_to_its_road_once_loaded() {
    let without = format!("{A_COUNTRY}{}", someone("cart", FROM, TO, ""));
    let mut game = begun(&without);

    game.world
        .get_mut::<Navigates>(entity(&game, "cart"))
        .expect("it navigates")
        .costs = "road: 0.4\nlawn: 3".to_owned();
    after_steps(&mut game, 120, |_| A_SIXTIETH);

    let read = Scene::read(&without, game.registry()).expect("a scene");
    let section = saved(&mut game, &read);
    let mut back = Game::default();

    let changed = changes_in(&section, back.registry())
        .and_then(|changes| changes.made_to(read.clone()))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, &section);
    back.comes_to_life();

    let cart = walked(&mut back, "cart", 40);

    assert!(has_arrived(&back, "cart"));
    assert!(metres_in_all(&cart) > 24.0, "{cart:?}");
    assert!(metres_over(&cart, "lawn") < 1.5, "{cart:?}");
}

#[test]
fn one_shoved_onto_ground_it_never_walks_goes_off_it_and_on() {
    let ground = A_COUNTRY.split("[entities.road]").next().expect("a floor");
    let scene = format!(
        "{ground}\n[entities.lawn]\nplace = {{}}\nfooting = {{ kind = \"lawn\", size = [16.0, 1.0, 16.0] }}\n{}",
        someone(
            "keeper",
            [-14.0, 0.02, 0.0],
            [14.0, 0.0, 0.0],
            "lawn: never"
        )
    );
    let mut game = begun(&scene);

    after_steps(&mut game, 60, |_| A_SIXTIETH);

    let keeper = entity(&game, "keeper");

    game.world.get_mut::<Place>(keeper).expect("a place").at = [-6.5, 0.02, 0.0];

    let over = walked(&mut game, "keeper", 40);

    assert!(has_arrived(&game, "keeper"), "{}", at(&game, "keeper"));
    assert!(metres_over(&over, "lawn") < 2.5, "{over:?}");
}

const ASKS: &str = r#"
let said = "";

fn each_step(seconds) {
    if said != "" { return; }

    said = "asked";

    let road = ground_at(vec(0.0, 0.0, -8.0));
    let lawn = ground_at(vec(0.0, 0.1, 0.0));
    let nothing = ground_at(vec(0.0, 4.0, 0.0));

    if road == "road" && lawn == "lawn" && nothing == () {
        me.navigates.costs = "road: 0.4";
        go_to(me, vec(12.0, 0.0, 0.0));
    }
}
"#;

#[test]
fn a_script_asks_what_ground_there_is_and_says_what_it_costs() {
    let scene = format!(
        "{A_COUNTRY}\n[entities.cart]\nplace.at = {FROM:?}\nwalker = {{}}\nnavigates.speed = 3.0\nscript.file = \"asks.rhai\"\n"
    );
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("asks.rhai", ASKS)
        .expect("a script");

    let scene = Scene::read(&scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");

    let cart = walked(&mut game, "cart", 40);
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert!(has_arrived(&game, "cart"), "{}", at(&game, "cart"));
    assert!(metres_in_all(&cart) > 30.0, "{cart:?}");
    assert!(metres_over(&cart, "lawn") < 1.5, "{cart:?}");
}

const FROM_ABOVE: &str = r#"
laurus = "scene"
version = 1
flat.falls = false

[entities.grounds]
place.at = [-16.0, 16.0, 0.0]
tilemap = { kinds = """
grass 0
path 1
""", tiles = "0" }
"#;

fn painted(tile: impl Fn(usize, usize) -> u32) -> Tiles {
    let rows: Vec<String> = (0..32)
        .map(|row| {
            let tiles: Vec<String> = (0..32)
                .map(|column| tile(column, row).to_string())
                .collect();

            tiles.join(" ")
        })
        .collect();

    Tiles::read(&rows.join("\n")).expect("a map")
}

fn a_path_around(column: usize, row: usize) -> u32 {
    let is_across = (4..28).contains(&column) && (6..8).contains(&row);
    let is_down =
        ((4..6).contains(&column) || (26..28).contains(&column)) && (6..17).contains(&row);

    u32::from(is_across || is_down)
}

#[test]
fn tiles_of_a_kind_are_ground_of_it_from_above_and_paths_painted_are_kept_to() {
    let scene = format!(
        "{FROM_ABOVE}{}",
        someone("cart", [-11.0, 0.5, 0.0], [11.0, 0.5, 0.0], "path: 0.3")
    );
    let mut game = begun(&scene);

    let grounds = entity(&game, "grounds");

    game.world.get_mut::<Tilemap>(grounds).expect("a map").tiles = painted(|_, _| 0).into();
    after_steps(&mut game, 60, |_| A_SIXTIETH);

    assert!(at(&game, "cart").y.abs() < 1.0);

    game.world.get_mut::<Tilemap>(grounds).expect("a map").tiles = painted(a_path_around).into();

    let cart = walked(&mut game, "cart", 40);

    assert!(has_arrived(&game, "cart"), "{}", at(&game, "cart"));
    assert!(metres_in_all(&cart) > 30.0, "{cart:?}");
}

#[test]
fn tiles_seen_from_the_side_are_ground_of_their_kind_under_the_feet() {
    const FROM_THE_SIDE: &str = r#"
laurus = "scene"
version = 1
flat = {}

[entities.ground]
place.at = [0.0, 1.0, 0.0]
tilemap = { kinds = """
stone 1
mud 2 4
flowers 3
""", feels = "open 3-4", layer = 1, tiles = """
. . . . . . . . 3 3 4 4 . . . . . . . . . . . .
1 1 1 1 1 1 1 1 1 1 1 1 2 2 2 2 1 1 1 1 1 1 1 1
""" }
solid.shape = "mesh"

[entities.behind]
place.at = [0.0, 1.0, -1.0]
tilemap = { kinds = "sky 7", layer = 9, tiles = """
7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7
7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7
""" }
"#;

    let scene = format!(
        "{FROM_THE_SIDE}{}",
        someone("guard", [2.0, 0.02, 0.0], [22.0, 0.0, 0.0], "mud: never")
    );
    let mut game = begun(&scene);

    let is_told = until(&mut game, 20, |game| falls_short(game, "guard"));
    let ends = at(&game, "guard");
    let mut under = |x: f64, y: f64| kind_at(&mut game.world, DVec3::new(x, y, 0.4));

    assert_eq!(under(10.5, 0.0).as_deref(), Some("stone"));
    assert_eq!(under(13.5, 0.01).as_deref(), Some("mud"));
    assert_eq!(under(13.5, 0.7), None);
    assert!(is_told, "{ends}");
    assert!((11.5..12.1).contains(&ends.x), "{ends}");
}

const LAY: Lay = Lay {
    across: 64.0,
    rises: 0.0,
    aside: Vec2::ZERO,
};

fn a_terrain(is_track: impl Fn(u32, u32) -> bool + Sync) -> Arc<Ground> {
    let level = Arc::new(Heights::made(65, 65, |_, _| 0.0));
    let track = Heights::made(65, 65, |x, z| f32::from(u8::from(is_track(x, z))));

    Arc::new(Ground::of(
        level,
        LAY,
        &[Covering {
            flattest: 0.0,
            steepest: 90.0,
            lowest: None,
            highest: None,
            painted: Some(Arc::new(track)),
        }],
    ))
}

fn covers(before: Option<&Covers>, ground: &Arc<Ground>) -> Covers {
    let kinds = ["meadow", "track"].map(str::to_owned).into();

    let surfaces = Arc::default();

    Covers::now(before, ground, &kinds, &surfaces).expect("other covers")
}

fn laid(game: &Game) -> BTreeMap<TileAt, (Option<u64>, Tile)> {
    let mesh = game.world.resource::<Navigation>().meshes().next();

    mesh.into_iter()
        .flat_map(|mesh| {
            mesh.tiles()
                .map(|tile| (tile.at(), (mesh.laid_as(tile.at()), tile.clone())))
        })
        .collect()
}

#[test]
fn what_covers_a_terrain_thickest_is_the_kind_of_ground_there_and_painting_it_lays_only_what_it_touches()
 {
    let scene = format!(
        "{}\n[entities.hills]\nplace = {{}}\n{}",
        A_COUNTRY.split("[entities.road]").next().expect("a floor"),
        someone("cart", [-12.0, 0.02, 0.0], TO, "track: 0.3")
    );
    let around = |x: u32, z: u32| {
        (18..47).contains(&x) && (22..26).contains(&z) || a_side(x) && (22..34).contains(&z)
    };
    let elsewhere = |x: u32, z: u32| around(x, z) || (38..41).contains(&x) && (52..55).contains(&z);
    let mut game = begun(&scene);

    let first = covers(None, &a_terrain(around));

    game.world
        .entity_mut(entity(&game, "hills"))
        .insert((Terrain::default(), first.clone()));
    after_steps(&mut game, 90, |_| A_SIXTIETH);

    let was = laid(&game);
    let under = [[0.0, 0.02, -8.0], [0.0, 0.02, 4.0], [0.0, 2.0, 4.0]]
        .map(|place| kind_at(&mut game.world, DVec3::from(place)));

    assert_eq!(
        under.map(|kind| kind.unwrap_or_default()),
        ["track", "meadow", ""]
    );

    game.world
        .entity_mut(entity(&game, "hills"))
        .insert(covers(Some(&first), &a_terrain(elsewhere)));
    after_steps(&mut game, 150, |_| A_SIXTIETH);

    let now = laid(&game);
    let anew: Vec<TileAt> = now
        .iter()
        .filter(|(at, (laid, _))| was.get(at).is_some_and(|(was, _)| was != laid))
        .map(|(at, _)| *at)
        .collect();

    assert!(!anew.is_empty() && anew.len() * 2 < was.len(), "{anew:?}");

    let cart = walked(&mut game, "cart", 40);

    assert!(has_arrived(&game, "cart"), "{}", at(&game, "cart"));
    assert!(at(&game, "cart").z.abs() < 1.0, "{cart:?}");
    assert!(metres_over(&cart, "meadow") < 1.5, "{cart:?}");
}

const fn a_side(x: u32) -> bool {
    matches!(x, 18..22 | 43..47)
}

#[test]
fn the_highest_of_footings_holds_and_over_a_terrain_any_does() {
    const HEAPED: &str = r#"
[entities.low]
place.at = [0.0, 0.0, 0.0]
footing = { kind = "low", size = [10.0, 1.0, 10.0], over = 1 }

[entities.high]
place.at = [2.0, 0.0, 0.0]
footing = { kind = "high", shape = "ball", size = [4.0, 4.0, 4.0], over = 2 }

[entities.turned]
place = { at = [20.0, 0.0, 0.0], bearing = 45.0, scale = 2.0 }
footing = { kind = "turned", size = [1.0, 1.0, 6.0] }
"#;

    let mut game = begun(&format!(
        "{}{HEAPED}",
        A_COUNTRY.split("[entities.road]").next().expect("a floor")
    ));

    let mut under =
        |x: f64, y: f64, z: f64| kind_at(&mut game.world, DVec3::new(x, y, z)).unwrap_or_default();

    assert_eq!(under(-3.0, 0.0, 0.0), "low");
    assert_eq!(under(2.0, 0.0, 1.0), "high");
    assert_eq!(under(3.7, 0.0, 1.7), "low");
    assert_eq!(under(3.0, 1.2, 0.0), "high");
    assert_eq!(under(-3.0, 1.2, 0.0), "");
    assert_eq!(under(23.5, 0.0, -3.5), "turned");
    assert_eq!(under(23.5, 0.0, 3.5), "");
}

#[test]
fn kinds_nobody_minds_are_not_laid_and_leave_the_mesh_as_it_was() {
    let bare = format!(
        "{}{}",
        A_COUNTRY.split("[entities.road]").next().expect("a floor"),
        someone("walker", FROM, TO, "")
    );
    let named = format!("{A_COUNTRY}{}", someone("walker", FROM, TO, ""));
    let minded = format!("{A_COUNTRY}{}", someone("walker", FROM, TO, "road: 2"));
    let minds_another = format!("{A_COUNTRY}{}", someone("walker", FROM, TO, "ice: 2"));

    let [bare, named, minded, minds_another] = [bare, named, minded, minds_another].map(|scene| {
        let mut game = begun(&scene);

        after_steps(&mut game, 60, |_| A_SIXTIETH);
        laid(&game)
    });
    let has_kinds = |laid: &BTreeMap<TileAt, (Option<u64>, Tile)>| {
        laid.values()
            .any(|(_, tile)| tile.footings().any(|kind| kind != Number::PLAIN))
    };

    assert!(bare.len() > 8 && REACH_OF_AN_AGENT > 40.0);
    assert!(bare == named);
    assert!(bare == minds_another);
    assert!(has_kinds(&minded) && !has_kinds(&named));
}

fn a_path_between_lawns(wide: f64) -> String {
    let ground = A_COUNTRY.split("[entities.road]").next().expect("a floor");
    let aside = 10.0 + wide / 2.0;

    let lawns: String = [-aside, aside]
        .iter()
        .enumerate()
        .map(|(nth, z)| {
            format!(
                "\n[entities.lawn-{nth}]\nplace.at = [0.0, 0.0, {z:?}]\n\
                 footing = {{ kind = \"lawn\", size = [16.0, 1.0, 20.0] }}\n"
            )
        })
        .collect();

    format!("{ground}{lawns}")
}

fn met_on_a_path(wide: f64, each_way: u32) -> (f64, Vec<(String, DVec3, bool)>) {
    let mut scene = a_path_between_lawns(wide);
    let mut ids = Vec::new();

    for one in 0..each_way {
        let across = if each_way == 1 {
            0.0
        } else {
            f64::from(one % 2) * 0.6 - 0.3
        };
        let along = 11.0 + 0.8 * f64::from(one);

        for (id, way) in [("east", 1.0), ("west", -1.0)] {
            let id = format!("{id}-{one}");

            scene += &someone(
                &id,
                [-along * way, 0.02, across],
                [along * way, 0.0, across],
                "lawn: never",
            );
            ids.push(id);
        }
    }

    let mut game = begun(&scene);
    let mut farthest_on_the_lawn: f64 = 0.0;

    for _ in 0..60 * SECONDS {
        game.advance(A_SIXTIETH);

        for id in &ids {
            let feet = at(&game, id);

            if feet.x.abs() < 8.0 {
                farthest_on_the_lawn = farthest_on_the_lawn.max(feet.z.abs() - wide / 2.0);
            }
        }

        if ids.iter().all(|id| has_arrived(&game, id)) {
            break;
        }
    }

    let ends = ids
        .iter()
        .map(|id| (id.clone(), at(&game, id), has_arrived(&game, id)))
        .collect();

    (farthest_on_the_lawn, ends)
}

#[test]
fn two_crowds_who_meet_on_a_path_beside_a_lawn_never_walked_step_on_none_of_it_and_get_past() {
    let (on_the_lawn, ends) = met_on_a_path(1.2, 3);

    assert!(
        ends.iter().all(|(.., arrived)| *arrived),
        "{on_the_lawn} {ends:?}"
    );
    assert!(on_the_lawn < 0.1, "{on_the_lawn}");
}

#[test]
fn two_who_meet_on_a_path_a_walker_wide_do_not_stand_forever() {
    let (on_the_lawn, ends) = met_on_a_path(0.5, 1);

    assert!(
        ends.iter().all(|(.., arrived)| *arrived),
        "{on_the_lawn} {ends:?}"
    );
    assert!(on_the_lawn < 0.02, "{on_the_lawn}");
}

#[test]
fn feet_kept_to_a_road_stay_a_radius_in_from_its_edge_and_round_its_corners() {
    for width in [0.5_f64, 1.2] {
        let radius = width / 2.0;
        let cart = format!(
            "\n[entities.cart]\nplace.at = {FROM:?}\nwalker = {{ width = {width:?}, height = 1.2, \
             step = 0.2 }}\nnavigates = {{ speed = 3.0, to = {TO:?}, costs = \"lawn: never\" }}\n"
        );
        let mut game = begun(&format!("{A_COUNTRY}{cart}"));
        let mut off: Vec<DVec3> = Vec::new();

        for _ in 0..40 * SECONDS {
            if has_arrived(&game, "cart") {
                break;
            }

            game.advance(A_SIXTIETH);

            let feet = at(&game, "cart");
            let is_in = [DVec3::X, DVec3::NEG_X, DVec3::Z, DVec3::NEG_Z]
                .iter()
                .all(|aside| {
                    kind_at(&mut game.world, feet + *aside * (radius * 0.5)).as_deref()
                        == Some("road")
                });

            if !is_in {
                off.push(feet);
            }
        }

        assert!(has_arrived(&game, "cart"), "{}", at(&game, "cart"));
        assert!(off.is_empty(), "{width}: {off:?}");
    }
}
