use std::{sync::Arc, time::Duration};

use bevy_ecs::hierarchy::ChildOf;
use glam::{DVec3, Quat, Vec2, Vec3};
use laurus_navigation::By;
use laurus_physics::{Doing, Grows, Solid, Stem, Thicket, Walking};
use laurus_scene::{Place, Scene, Strewn};
use laurus_script::{Faults, Scripts};

use super::{A_SIXTIETH, after_steps, at, entity, has_arrived, saved, until};
use crate::{
    game::Game,
    navigation::{Headings, Navigates, Navigation},
    saves::{changes_in, comes_back_in},
};

const RATES: [u32; 3] = [30, 60, 144];

const A_TOWER: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.tower]
place.at = [0.0, 1.5, 0.0]
solid.size = [5.0, 3.0, 5.0]
"#;

const ITS_LADDER: &str = r#"
[entities.ladder]
place.at = [0.0, 1.5, 2.55]
solid = { size = [0.6, 3.0, 0.1], is_climbed = true }
"#;

const TWO_LANDS: &str = r#"
laurus = "scene"
version = 1

[entities.deep]
place.at = [0.0, -4.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.near]
place.at = [0.0, -2.0, 8.0]
solid.size = [12.0, 4.0, 12.0]

[entities.far]
place.at = [0.0, -2.0, -6.0]
solid.size = [12.0, 4.0, 12.0]
"#;

const ON_THE_TOWER: [f64; 3] = [0.0, 3.0, -1.0];
const BEFORE_IT: [f64; 3] = [1.0, 0.02, 7.0];

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn a_guard(at: [f64; 3], to: [f64; 3], more: &str) -> String {
    format!(
        "\n[entities.guard]\nplace.at = {at:?}\nwalker = {{}}\nnavigates = {{ to = {to:?}, {more} }}\n"
    )
}

fn does(game: &Game, id: &str) -> Doing {
    game.world
        .get::<Walking>(entity(game, id))
        .map_or(Doing::OnFoot, Walking::does)
}

fn crosses_by(game: &Game, id: &str) -> Option<By> {
    game.world
        .resource::<Headings>()
        .crosses_by(entity(game, id))
}

fn navigates<'a>(game: &'a Game, id: &str) -> &'a Navigates {
    game.world
        .get::<Navigates>(entity(game, id))
        .expect("it navigates")
}

fn sends(game: &mut Game, id: &str, to: DVec3) {
    let entity = entity(game, id);

    game.world
        .get_mut::<Navigates>(entity)
        .expect("it navigates")
        .to = Some(to.to_array());
}

fn comes_to(game: &Game, id: &str, goal: [f64; 3]) {
    assert!(
        at(game, id).distance(DVec3::from(goal)) < 0.4,
        "{id} is at {}: {:?}",
        at(game, id),
        game.world.resource::<Headings>()
    );
}

fn ends_alike_at_every_rate(scene: &str, seconds: u64, goal: [f64; 3]) {
    let ends = RATES.map(|rate| {
        let mut game = begun(scene);

        after_steps(&mut game, seconds * 60, |_| {
            Duration::from_nanos(u64::from(1_000_000_000 / rate + 1))
        });
        comes_to(&game, "guard", goal);

        at(&game, "guard")
    });

    assert_eq!(ends[0], ends[1]);
    assert_eq!(ends[1], ends[2]);
}

#[test]
fn a_walker_climbs_a_ladder_to_where_it_is_sent_and_comes_down_by_it_again() {
    let mut game = begun(&format!(
        "{A_TOWER}{ITS_LADDER}{}",
        a_guard(BEFORE_IT, ON_THE_TOWER, "")
    ));

    let climbs = until(&mut game, 20, |game| does(game, "guard") == Doing::Climbing);
    let by = crosses_by(&game, "guard");
    let is_up = until(&mut game, 20, |game| has_arrived(game, "guard"));

    assert!(climbs && by == Some(By::Climb), "{by:?}");
    assert!(is_up, "{}", at(&game, "guard"));

    comes_to(&game, "guard", ON_THE_TOWER);

    assert_eq!(crosses_by(&game, "guard"), None);

    sends(&mut game, "guard", DVec3::from(BEFORE_IT));

    let mut falls_at_most = 0.0_f64;

    for _ in 0..25 * 60 {
        let before = at(&game, "guard").y;

        game.advance(A_SIXTIETH);
        falls_at_most = falls_at_most.max((before - at(&game, "guard").y) * 60.0);
    }

    comes_to(&game, "guard", BEFORE_IT);

    assert!(falls_at_most < 4.5, "it fell at {falls_at_most} m/s");
}

#[test]
fn a_climb_ends_alike_at_every_rate_of_frames() {
    ends_alike_at_every_rate(
        &format!(
            "{A_TOWER}{ITS_LADDER}{}",
            a_guard([0.5, 0.02, 4.5], [0.0, 3.0, 0.5], "")
        ),
        12,
        [0.0, 3.0, 0.5],
    );
}

#[test]
fn a_drop_ends_alike_at_every_rate_of_frames() {
    ends_alike_at_every_rate(
        &format!(
            "{A_TOWER}{}",
            a_guard([0.0, 3.02, 1.0], [1.0, 0.0, 5.0], "drops = 3.5")
        ),
        8,
        [1.0, 0.0, 5.0],
    );
}

#[test]
fn a_leap_ends_alike_at_every_rate_of_frames() {
    ends_alike_at_every_rate(
        &format!(
            "{TWO_LANDS}{}",
            a_guard([1.0, 0.02, 4.5], [1.0, 0.0, -2.5], "leaps = 4.0")
        ),
        12,
        [1.0, 0.0, -2.5],
    );
}

#[test]
fn a_vault_ends_alike_at_every_rate_of_frames() {
    ends_alike_at_every_rate(
        &a_wall_to_vault(1.0)
            .replace("[0.0, 0.02, 14.0]", "[0.0, 0.02, 12.0]")
            .replace("[0.0, 0.0, -5.0]", "[0.0, 0.0, 6.0]"),
        10,
        [0.0, 0.0, 6.0],
    );
}

fn a_wall_to_vault(vaults: f64) -> String {
    format!(
        "{A_TOWER}\n[entities.wall]\nplace.at = [0.0, 0.45, 9.0]\nsolid.size = [40.0, 0.9, 0.3]\n{}",
        a_guard([0.0, 0.02, 14.0], [0.0, 0.0, -5.0], "").replace(
            "walker = {}",
            &format!("walker = {{ vaults = {vaults:?} }}")
        )
    )
}

#[test]
fn a_gap_is_leapt_by_who_leaps_and_never_fallen_into() {
    let scene = |more: &str| {
        format!(
            "{TWO_LANDS}{}",
            a_guard([1.0, 0.02, 8.0], [1.0, 0.0, -6.0], more)
        )
    };

    let mut leaps = begun(&scene("leaps = 4.0"));
    let mut walks = begun(&scene(""));
    let mut lowest = f64::INFINITY;
    let mut is_leapt = false;

    for _ in 0..20 * 60 {
        leaps.advance(A_SIXTIETH);
        lowest = lowest.min(at(&leaps, "guard").y);
        is_leapt |= crosses_by(&leaps, "guard") == Some(By::Leap);
    }

    comes_to(&leaps, "guard", [1.0, 0.0, -6.0]);

    assert!(is_leapt && lowest > -0.3, "{lowest}");

    assert!(until(&mut walks, 20, |game| navigates(game, "guard").falls_short));
    assert!(at(&walks, "guard").y > -0.1 && at(&walks, "guard").z > 1.9);
    assert!(!has_arrived(&walks, "guard"));
}

#[test]
fn a_low_wall_is_vaulted_and_one_who_does_not_vault_says_it_falls_short() {
    let mut vaults = begun(&a_wall_to_vault(1.0));
    let mut walks = begun(&a_wall_to_vault(0.0));

    let is_over = until(&mut vaults, 20, |game| has_arrived(game, "guard"));
    let is_short = until(&mut walks, 20, |game| navigates(game, "guard").falls_short);

    assert!(is_over, "{}", at(&vaults, "guard"));
    assert!(is_short && at(&walks, "guard").z > 9.0);
}

#[test]
fn one_who_does_not_climb_goes_round_by_the_ramp_or_says_it_cannot_get_there() {
    const A_RAMP: &str = r#"
[entities.ramp]
place = { at = [0.0, 1.4, -7.0], pitch = -18.0 }
solid.size = [2.0, 0.3, 10.5]
"#;

    let scene = |more: &str| {
        format!(
            "{A_TOWER}{ITS_LADDER}{more}{}",
            a_guard(BEFORE_IT, ON_THE_TOWER, "climbs = false")
        )
    };

    let mut around = begun(&scene(A_RAMP));
    let mut cannot = begun(&scene(""));
    let mut has_climbed = false;

    for _ in 0..40 * 60 {
        around.advance(A_SIXTIETH);
        has_climbed |= does(&around, "guard") == Doing::Climbing;
    }

    comes_to(&around, "guard", ON_THE_TOWER);

    assert!(!has_climbed);

    assert!(until(&mut cannot, 20, |game| navigates(game, "guard").falls_short));
    assert!(at(&cannot, "guard").y < 0.1);
}

#[test]
fn a_crowd_going_up_and_down_one_ladder_shares_it_and_all_arrive() {
    const A_WIDE_TOWER: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.tower]
place.at = [0.0, 1.0, 0.0]
solid.size = [12.0, 2.0, 10.0]

[entities.ladder]
place.at = [0.0, 1.0, 5.05]
solid = { size = [0.6, 2.0, 0.1], is_climbed = true }
"#;

    let mut scene = String::from(A_WIDE_TOWER);
    let mut goals = Vec::new();

    for one in 0..4 {
        let across = f64::from(one) * 1.4 - 2.1;

        for (id, from, to) in [
            (
                format!("up-{one}"),
                [across, 0.02, 8.0],
                [across, 2.0, -4.0],
            ),
            (
                format!("down-{one}"),
                [across, 2.02, 2.0],
                [across, 0.0, 12.0],
            ),
        ] {
            scene.push_str(&format!(
                "\n[entities.{id}]\nplace.at = {from:?}\nwalker = {{}}\nnavigates.to = {to:?}\n"
            ));
            goals.push((id, to));
        }
    }

    let mut game = begun(&scene);
    let mut most_at_once = 0;
    let mut both_ways_at_once = 0;

    for _ in 0..90 * 60 {
        game.advance(A_SIXTIETH);

        let climbing: Vec<&String> = goals
            .iter()
            .map(|(id, _)| id)
            .filter(|id| does(&game, id) == Doing::Climbing)
            .collect();
        let up = climbing.iter().filter(|id| id.starts_with("up")).count();

        most_at_once = most_at_once.max(climbing.len());
        both_ways_at_once += usize::from(up > 0 && up < climbing.len());

        if goals.iter().all(|(id, _)| has_arrived(&game, id)) {
            break;
        }
    }

    for (id, goal) in &goals {
        comes_to(&game, id, *goal);
    }

    assert!((1..=2).contains(&most_at_once), "{most_at_once}");
    assert_eq!(both_ways_at_once, 0);
}

const OPENS_WHEN_ASKED: &str = r#"
let asked = 0;

fn told(what, with_it) {
    if what == "asks_to_pass" && with_it == find("guard") {
        asked += 1;

        if asked == 2 {
            let door = find("door");

            door.place.at = vec(0.0, 6.0, 0.0);
        }
    }
}
"#;

const A_HOUSE: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [30.0, 1.0, 12.0]

[entities.left]
place.at = [-8.0, 1.5, 0.0]
solid.size = [14.8, 3.0, 0.3]

[entities.right]
place.at = [8.0, 1.5, 0.0]
solid.size = [14.8, 3.0, 0.3]

[entities.door]
place.at = [0.0, 1.2, 0.0]
solid.size = [1.2, 2.4, 0.1]
body = { moves = "led" }

[entities.way-in]
place.at = [0.0, 0.0, 1.0]
crossing = { to = [0.0, 0.0, -2.0], by = "door" }
"#;

fn a_house(way_in: &str) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("opens.rhai", OPENS_WHEN_ASKED)
        .expect("a script");

    let scene = Scene::read(
        &format!(
            "{A_HOUSE}{way_in}{}",
            a_guard([3.0, 0.02, 4.0], [0.0, 0.0, -4.0], "")
        ),
        game.registry(),
    )
    .expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

#[test]
fn a_door_is_asked_to_open_and_waited_for_and_gone_through() {
    let mut opened = a_house("script.file = \"opens.rhai\"\n");
    let mut kept_shut = a_house("");

    let is_through = until(&mut opened, 20, |game| has_arrived(game, "guard"));
    let is_short = until(&mut kept_shut, 30, |game| {
        navigates(game, "guard").falls_short
    });
    let faults = &opened.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert!(is_through, "{}", at(&opened, "guard"));
    assert!(is_short && at(&kept_shut, "guard").z > 0.2);
}

#[test]
fn a_crossing_leads_who_it_serves_while_it_is_not_shut() {
    let scene = |crossing: &str, layer: &str| {
        format!(
            "{TWO_LANDS}\n[entities.plank]\nplace.at = [0.0, -0.1, 1.0]\nsolid.size = [0.3, 0.2, 2.6]\n\n[entities.over]\nplace.at = [0.0, 0.0, 2.6]\ncrossing = {{ to = [0.0, 0.0, -3.4], {crossing} }}\n{}",
            a_guard([1.0, 0.02, 8.0], [1.0, 0.0, -6.0], "").replace(
                "walker = {}",
                &format!("walker = {{ layer = \"{layer}\" }}")
            )
        )
    };

    let mut led = begun(&scene("serves = \"cats, dogs\"", "cats"));
    let mut others = begun(&scene("serves = \"cats, dogs\"", "mice"));
    let mut shut = begun(&scene("shut = true", "cats"));

    assert!(until(&mut led, 25, |game| has_arrived(game, "guard")));

    for game in [&mut others, &mut shut] {
        assert!(until(game, 25, |game| navigates(game, "guard").falls_short));
    }
}

#[test]
fn a_save_made_halfway_up_a_ladder_goes_on_up_once_loaded() {
    let text = format!(
        "{A_TOWER}{ITS_LADDER}{}",
        a_guard(BEFORE_IT, [0.0, 0.0, 9.0], "")
    );
    let mut game = begun(&text);

    let scene = Scene::read(&text, game.registry()).expect("a scene");

    sends(&mut game, "guard", DVec3::from(ON_THE_TOWER));

    let is_halfway = until(&mut game, 30, |game| {
        does(game, "guard") == Doing::Climbing && at(game, "guard").y > 1.2
    });
    let section = saved(&mut game, &scene);
    let mut back = Game::default();

    let changed = changes_in(&section, back.registry())
        .and_then(|changes| changes.made_to(scene.clone()))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, &section);
    back.comes_to_life();

    let was = at(&back, "guard").y;
    let mut lowest = was;

    for _ in 0..20 * 60 {
        back.advance(A_SIXTIETH);
        lowest = lowest.min(at(&back, "guard").y);
    }

    assert!(is_halfway && was > 1.0, "{was}");

    comes_to(&back, "guard", ON_THE_TOWER);

    assert!(lowest > was - 0.5, "it came down to {lowest} from {was}");
}

const ASKS_AS_IT_GOES: &str = r#"
let is_flagged = false;

fn each_step(seconds) {
    if !is_flagged && crosses_by(me) == "climb" {
        let flag = find("flag");

        is_flagged = true;
        flag.place.at = vec(0.0, 5.0, 0.0);
    }
}

fn told(what, with_it) {
    if what == "falls_short" {
        let flag = find("other-flag");

        flag.place.at = vec(0.0, if can_reach(me, vec(0.0, 3.0, -1.0)) { 9.0 } else { 5.0 }, 0.0);
    }
}
"#;

#[test]
fn a_script_hears_that_its_walker_falls_short_and_asks_what_it_crosses_by() {
    let scene = |more: &str| {
        format!(
            "{A_TOWER}{ITS_LADDER}{}script.file = \"asks.rhai\"\n\n[entities.flag]\nplace = {{}}\n\n[entities.other-flag]\nplace = {{}}\n",
            a_guard(BEFORE_IT, ON_THE_TOWER, more)
        )
    };
    let played = |more: &str| {
        let mut game = Game::default();

        game.world
            .resource_mut::<Scripts>()
            .read("asks.rhai", ASKS_AS_IT_GOES)
            .expect("a script");

        let scene = Scene::read(&scene(more), game.registry()).expect("a scene");

        game.begin(&scene).expect("it begins");
        after_steps(&mut game, 20 * 60, |_| A_SIXTIETH);

        let faults = &game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
        (at(&game, "flag").y, at(&game, "other-flag").y)
    };

    assert_eq!(played(""), (5.0, 0.0));
    assert_eq!(played("climbs = false"), (0.0, 5.0));
}

const TRUNKS_APART: f32 = 3.0;
const A_TRUNK_IS_WIDE: f64 = 0.8;

struct InRows;

impl Grows for InRows {
    fn largest(&self) -> f32 {
        1.0
    }

    fn around(&self) -> [Vec3; 2] {
        [-1.0, 1.0].map(|side| Vec3::new(side, 0.0, side) * 1000.0)
    }

    fn grown_between(&self, least: Vec2, most: Vec2) -> Vec<Stem> {
        let [first, end] = [least, most].map(|at| {
            (at / TRUNKS_APART)
                .ceil()
                .to_array()
                .map(|step| step as i32)
        });

        (first[1]..end[1])
            .flat_map(|z| (first[0]..end[0]).map(move |x| Vec2::new(x as f32, z as f32)))
            .map(|at| Stem {
                at: Vec3::new(at.x, 0.0, at.y) * TRUNKS_APART,
                turned: Quat::IDENTITY,
                size: 1.0,
                model: 0,
            })
            .collect()
    }
}

fn off_the_nearest_trunk(at: DVec3) -> f64 {
    let at = at.with_y(0.0);
    let apart = f64::from(TRUNKS_APART);

    ((at / apart).round() * apart).distance(at)
}

#[test]
fn trunks_that_are_strewn_are_walked_round() {
    const FROM: [f64; 3] = [-10.5, 0.02, 0.0];
    const TO: [f64; 3] = [10.5, 0.0, 0.0];
    const A_WOOD: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]
"#;

    let mut game = begun(&format!("{A_WOOD}{}", a_guard(FROM, TO, "")));

    let ground = game.world.spawn(Place::default()).id();

    game.world.spawn((
        Thicket(Arc::new(InRows)),
        Strewn::default(),
        Solid {
            shape: "cylinder".to_owned(),
            size: [A_TRUNK_IS_WIDE, 3.0, A_TRUNK_IS_WIDE],
            ..Solid::default()
        },
        ChildOf(ground),
    ));
    after_steps(&mut game, 20, |_| A_SIXTIETH);

    let way = game
        .world
        .resource::<Navigation>()
        .meshes()
        .next()
        .expect("a mesh")
        .way(DVec3::from(FROM), DVec3::from(TO))
        .expect("a way");
    let nearest = way
        .points
        .windows(2)
        .flat_map(|pair| {
            (0..=50)
                .map(|share| off_the_nearest_trunk(pair[0].lerp(pair[1], f64::from(share) / 50.0)))
        })
        .fold(f64::INFINITY, f64::min);
    let arrives = until(&mut game, 25, |game| has_arrived(game, "guard"));

    assert!(nearest >= A_TRUNK_IS_WIDE / 2.0 + 0.2, "{nearest}");
    assert!(arrives, "{}", at(&game, "guard"));
}
