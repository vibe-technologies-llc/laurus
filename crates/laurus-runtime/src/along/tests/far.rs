use std::{
    env,
    hint::black_box,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use bevy_ecs::{
    bundle::Bundle,
    entity::Entity,
    hierarchy::ChildOf,
    schedule::{IntoScheduleConfigs, Schedule},
    world::World as Entities,
};
use glam::DVec3;
use laurus_asset::{Block, Heights, Wanted};
use laurus_fuzz::Scratch;
use laurus_physics::{Forms, Groundwork, Solid, groundwork_is_laid};
use laurus_render::{Gpu, Validation, World};
use laurus_scene::{
    Clock, Moulding, Place, Point, Profile, Row, Standing, Static, Terrain, everything_stands,
};

use crate::{
    along::{
        Along, Held, Plan,
        grounds::{Grounds, lands_in},
        tests::LONGER_THAN_A_DROP_TAKES,
    },
    block_into,
    models::Models,
    roots::Roots,
    terrains::{Sight, Terrains},
    watch::Watcher,
};

const GPU: &str = "LAURUS_GPU";
const SKIPPED: &str = "skip";
const FRAME: Duration = Duration::from_millis(16);
const POINTS: usize = 65;
const A_KILOMETRE: f64 = 1000.0;
const TEN_KILOMETRES: f64 = 10_000.0;
const DRAGGED: DVec3 = DVec3::new(3.0, 1.0, 30.0);
const FRAMES_TIMED: usize = 240;
const NEARBY: Sight = Sight {
    at: DVec3::new(0.0, 60.0, 40.0),
    angle_of_a_pixel: 0.9 / 1080.0,
};
const FAR_OFF: Sight = Sight {
    at: DVec3::new(0.0, 1e7, 0.0),
    angle_of_a_pixel: 0.9 / 1080.0,
};

struct Field {
    scratch: Scratch,
    entities: Entities,
    stands: Schedule,
    world: Option<World>,
    models: Models,
    terrains: Terrains,
    along: Along,
    sight: Sight,
}

impl Field {
    fn undrawn(named: &str) -> Self {
        let scratch = Scratch::named(&format!("laurus-along-{named}"));
        let beam = Block {
            size: [2.0, 0.2, 0.1],
            is_round: false,
            colour: [150, 110, 70],
            top: None,
            glows: 0.0,
        };

        block_into(&scratch.path("beam.glb"), &beam).expect("a beam");

        let roots = Roots::of(&scratch.path("scene.toml"), None, scratch.folder());
        let watcher = Watcher::within(roots.clone());
        let library = scratch.path("library");
        let mut entities = Entities::new();
        let mut stands = Schedule::default();

        entities.init_resource::<Forms>();
        entities.init_resource::<Clock>();
        entities.init_resource::<Groundwork>();
        stands.add_systems((everything_stands, groundwork_is_laid).chain());

        Self {
            models: Models::kept_in(library.clone(), roots.clone(), &watcher, Wanted::default()),
            terrains: Terrains::kept_in(
                library.clone(),
                roots.clone(),
                &watcher,
                Wanted::default(),
            ),
            along: Along::kept_in(
                (library.clone(), library),
                roots,
                &watcher,
                Wanted::default(),
            ),
            world: None,
            scratch,
            entities,
            stands,
            sight: FAR_OFF,
        }
    }

    fn new(named: &str) -> Option<Self> {
        if env::var(GPU).as_deref() == Ok(SKIPPED) {
            return None;
        }

        let gpu = Gpu::without_a_window(c"field", Validation::Off).expect("a device");

        Some(Self {
            world: Some(World::new(&gpu).expect("a world")),
            ..Self::undrawn(named)
        })
    }

    fn lays(&mut self, what: impl Bundle, metres: f64) -> (Entity, Vec<Entity>) {
        let laid = self
            .entities
            .spawn((what, Place::default(), Standing::default()))
            .id();
        let points = (0..POINTS)
            .map(|rank| {
                let along = metres * (rank as f64 / (POINTS - 1) as f64 - 0.5);
                let aside = if rank % 2 == 0 { 8.0 } else { -8.0 };

                self.entities
                    .spawn((
                        Point { rank: rank as i32 },
                        Place {
                            at: [along, 0.0, aside],
                            ..Place::default()
                        },
                        ChildOf(laid),
                    ))
                    .id()
            })
            .collect();

        (laid, points)
    }

    fn has_hills_and_stones(&mut self) {
        let heights = Heights::made(1025, 1025, |x, z| {
            0.4 + 0.1 * (x as f32 * 0.05).sin() + 0.1 * (z as f32 * 0.07).cos()
        });

        self.scratch.write("hills.png", &heights.as_png());
        self.entities.spawn((
            Terrain {
                heights: "hills.png".to_owned(),
                across: 12_000.0,
                rises: 100.0,
                ..Terrain::default()
            },
            Place::default(),
            Standing::default(),
        ));

        for stone in 0..500 {
            self.entities.spawn((
                Place {
                    at: [f64::from(stone) * 20.0 - 5000.0, 40.0, 0.0],
                    ..Place::default()
                },
                Standing::default(),
                Solid {
                    size: [3.0, 2.0, 30.0],
                    ..Solid::default()
                },
                Static::default(),
            ));
        }

        self.stands.run(&mut self.entities);
        self.terrains.follow_until_all_is_here(
            &mut self.entities,
            self.world.as_mut().expect("a world"),
            &[self.sight],
        );
    }

    fn moves(&mut self, point: Entity, at: DVec3) {
        self.entities.get_mut::<Place>(point).expect("a place").at = at.to_array();
    }

    fn follows(&mut self, passed: Duration) {
        self.along.follow(
            &mut self.entities,
            (&self.models, &self.terrains),
            self.world.as_mut().expect("a world"),
            &[self.sight],
            passed,
        );
    }

    fn waits(&mut self) {
        self.along.follow_until_all_is_here(
            &mut self.entities,
            (&self.models, &self.terrains),
            self.world.as_mut().expect("a world"),
            &[self.sight],
        );
    }
}

impl Field {
    fn follows_with_no_picture(&mut self) {
        self.along
            .follow_with_no_picture(&mut self.entities, &self.terrains);
    }

    fn holds_up_the_plan(&mut self) -> Sender<()> {
        let planning = self.along.planning.take().expect("a plan under way");
        let (goes_on, waits) = mpsc::channel();

        self.along.planning = Some(thread::spawn(move || {
            waits.recv().ok();
            planning.join().expect("a plan")
        }));

        goes_on
    }

    fn follows_once_it_is_planned(&mut self) {
        while self
            .along
            .planning
            .as_ref()
            .is_some_and(|planning| !planning.is_finished())
        {
            thread::yield_now();
        }

        self.follows(FRAME);
    }

    fn held(&self, laid: Entity) -> &Held {
        &self.along.held[&laid]
    }

    fn lies_at(&self, laid: Entity) -> DVec3 {
        self.held(laid).laid.asked.knots[POINTS / 2].at
    }

    fn is_laid_as_if_planned_in_the_frame(&mut self, laid: Entity) {
        let lands = lands_in(&mut self.entities, &self.terrains);
        let grounds = Grounds::of(&lands, &self.entities);
        let held = self.held(laid);

        let anew = held.laid.planned(&grounds);
        let parts = |plan: &Plan| -> Vec<_> {
            plan.drawn
                .iter()
                .flat_map(|drawn| drawn.parts())
                .map(|part| (part.name, part.middle, part.reach))
                .collect()
        };

        assert!(!parts(&anew).is_empty() || !anew.rows.is_empty());
        assert_eq!(parts(&held.plan), parts(&anew));
        assert_eq!(held.plan.rows, anew.rows);
        assert_eq!(held.plan.chunks, anew.chunks);
        assert_eq!(held.plan.around, anew.around);
    }
}

fn wall(grounded: bool) -> Profile {
    Profile {
        points: "-0.2 0, 0.2 0, 0.2 3, -0.2 3".to_owned(),
        grounded,
        ..Profile::default()
    }
}

fn posts(grounded: bool) -> Row {
    Row {
        model: "beam.glb".to_owned(),
        grounded,
        ..Row::default()
    }
}

fn beams() -> Moulding {
    Moulding {
        model: "beam.glb".to_owned(),
        first: "beam.glb".to_owned(),
        ..Moulding::default()
    }
}

#[test]
fn a_long_curve_planned_off_the_frame_is_to_the_bit_what_the_frame_would_plan() {
    let Some(mut field) = Field::new("alike") else {
        return;
    };

    field.has_hills_and_stones();

    let plain = field.lays((wall(false), beams(), posts(false)), A_KILOMETRE);
    let grounded = field.lays((wall(true), posts(true)), A_KILOMETRE);

    field.waits();
    field.waits();

    for (laid, points) in [&plain, &grounded] {
        let before = field.held(*laid).plan.around;

        field.moves(points[POINTS / 2], DRAGGED);
        field.follows(FRAME);

        assert!(field.along.planning.is_some());
        assert_eq!(field.held(*laid).plan.around, before);

        field.follows_once_it_is_planned();

        assert!(field.held(*laid).behind.is_none());
        assert_eq!(field.lies_at(*laid), DRAGGED);

        field.is_laid_as_if_planned_in_the_frame(*laid);
    }

    let heights = field.held(grounded.0).plan.around.expect("a wall");

    assert!(heights[0].y > 10.0, "{heights:?}");
}

#[test]
fn a_grounded_curve_that_is_moved_whole_lies_where_it_was_moved_to() {
    let Some(mut field) = Field::new("moved") else {
        return;
    };

    field.has_hills_and_stones();

    let (laid, _) = field.lays(wall(true), A_KILOMETRE);

    field.waits();

    let before = field.held(laid).plan.around;

    field.moves(laid, DVec3::new(0.0, 0.0, 300.0));
    field.stands.run(&mut field.entities);
    field.follows(FRAME);

    assert!(field.held(laid).behind.is_some());

    field.follows_once_it_is_planned();

    assert!(field.held(laid).behind.is_none());
    assert_ne!(field.held(laid).plan.around, before);

    field.is_laid_as_if_planned_in_the_frame(laid);
}

#[test]
fn the_newest_of_several_wishes_wins_and_none_waits_behind_another() {
    let Some(mut field) = Field::new("newest") else {
        return;
    };
    let (laid, points) = field.lays(wall(false), A_KILOMETRE);
    let dragged_to = |metres: f64| DVec3::new(0.0, 0.0, metres);

    field.waits();
    field.moves(points[POINTS / 2], dragged_to(20.0));
    field.follows(FRAME);

    let goes_on = field.holds_up_the_plan();

    for metres in [30.0, 40.0, 50.0] {
        field.moves(points[POINTS / 2], dragged_to(metres));
        field.follows(FRAME);

        assert_eq!(field.lies_at(laid), dragged_to(8.0));
        assert_eq!(field.along.plans_sent, 1);
    }

    goes_on.send(()).expect("a plan that waits");
    field.follows_once_it_is_planned();

    assert_eq!(field.lies_at(laid), dragged_to(20.0));
    assert_eq!(field.along.plans_sent, 2);

    field.follows_once_it_is_planned();

    assert_eq!(field.lies_at(laid), dragged_to(50.0));
    assert!(field.held(laid).behind.is_none());
    assert!(field.along.planning.is_none());

    field.is_laid_as_if_planned_in_the_frame(laid);
}

#[test]
fn a_plan_of_what_is_gone_or_asked_otherwise_meanwhile_is_let_go_of() {
    let Some(mut field) = Field::new("gone") else {
        return;
    };
    let (gone, of_the_gone) = field.lays(wall(false), A_KILOMETRE);
    let (back, of_the_back) = field.lays(wall(false), A_KILOMETRE);
    let (short, of_the_short) = field.lays(wall(false), A_KILOMETRE);

    field.waits();

    let lay = field.lies_at(back);

    for points in [&of_the_gone, &of_the_back, &of_the_short] {
        field.moves(points[POINTS / 2], DRAGGED);
    }

    field.follows(FRAME);

    let goes_on = field.holds_up_the_plan();

    field.entities.despawn(gone);
    field.moves(of_the_back[POINTS / 2], lay);

    for point in &of_the_short[2..] {
        field.entities.despawn(*point);
    }

    field.follows(FRAME);

    assert_eq!(field.held(short).laid.asked.knots.len(), 2);

    goes_on.send(()).expect("a plan that waits");
    field.follows_once_it_is_planned();

    assert!(!field.along.held.contains_key(&gone));
    assert_eq!(field.lies_at(back), lay);
    assert_eq!(field.held(short).laid.asked.knots.len(), 2);
    assert!(field.along.planning.is_none());
}

#[test]
fn a_short_curve_is_planned_in_the_frame_that_asks_for_it() {
    let Some(mut field) = Field::new("short") else {
        return;
    };
    let (laid, points) = field.lays((wall(false), posts(false)), A_KILOMETRE);

    for point in &points[4..] {
        field.entities.despawn(*point);
    }

    field.follows(FRAME);
    field.moves(points[1], DRAGGED);
    field.follows(FRAME);

    assert!(field.along.planning.is_none());
    assert!(field.held(laid).behind.is_none());
    assert_eq!(field.held(laid).laid.asked.knots[1].at, DRAGGED);

    field.is_laid_as_if_planned_in_the_frame(laid);
}

#[test]
fn whoever_waits_for_all_that_comes_has_the_newest_plan_and_is_solid_by_it() {
    let Some(mut field) = Field::new("waits") else {
        return;
    };
    let solid = Solid {
        shape: "mesh".to_owned(),
        ..Solid::default()
    };

    let (laid, points) = field.lays((wall(false), solid), A_KILOMETRE);

    field.waits();
    field.moves(points[POINTS / 2], DVec3::ZERO);
    field.follows(FRAME);

    assert!(field.along.lacks_a_form());

    let goes_on = field.holds_up_the_plan();

    field.moves(points[POINTS / 2], DRAGGED);
    field.follows(FRAME);
    goes_on.send(()).expect("a plan that waits");
    field.waits();

    let held = field.held(laid);
    let felt = held.felt.as_ref().expect("a form");
    let drawn = held.plan.drawn.as_ref().expect("a wall");

    assert_eq!(field.lies_at(laid), DRAGGED);
    assert!(felt.is_of(drawn, felt.cast));
    assert!(field.along.planning.is_none());
    assert!(!field.along.lacks_a_form());
}

#[test]
fn a_game_played_with_no_picture_plans_the_longest_curve_in_the_step_that_asks_for_it() {
    let mut field = Field::undrawn("undrawn");
    let solid = Solid {
        shape: "mesh".to_owned(),
        ..Solid::default()
    };

    let (laid, points) = field.lays((wall(false), solid), A_KILOMETRE);

    field.follows_with_no_picture();

    for metres in [20.0, 30.0, 40.0] {
        let to = DVec3::new(0.0, 0.0, metres);

        field.moves(points[POINTS / 2], to);
        field.follows_with_no_picture();

        let held = field.held(laid);
        let felt = held.felt.as_ref().expect("a form");

        assert_eq!(field.lies_at(laid), to);
        assert!(held.laid.asked.is_long());
        assert!(felt.is_of(held.plan.drawn.as_ref().expect("a wall"), felt.cast));
        assert!(field.along.planning.is_none());
    }
}

#[test]
fn nothing_is_still_planned_once_what_is_laid_is_let_go_of() {
    let is_done = Arc::new(AtomicBool::new(false));
    let mut field = Field::undrawn("dropped");

    field.along.planning = Some(thread::spawn({
        let is_done = Arc::clone(&is_done);

        move || {
            thread::sleep(LONGER_THAN_A_DROP_TAKES);
            is_done.store(true, Ordering::Release);

            Vec::new()
        }
    }));

    drop(field);

    assert!(is_done.load(Ordering::Acquire));
}

#[test]
#[should_panic(expected = "a plan that fails")]
fn a_plan_that_panics_is_heard_where_the_frame_is() {
    let mut field = Field::undrawn("panics");

    field.along.planning = Some(thread::spawn(|| panic!("a plan that fails")));
    field
        .along
        .lays_all_that_is_behind(&mut field.entities, &field.terrains);
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_frame_costs_while_a_point_of_ten_kilometres_is_dragged() {
    let costs = |called: &str, what: &dyn Fn(&mut Field) -> Vec<Entity>, sight: Sight| {
        let Some(mut field) = Field::new("costs") else {
            return;
        };

        field.sight = sight;

        let points = what(&mut field);

        field.waits();
        field.waits();

        let mut took: Vec<Duration> = (0..FRAMES_TIMED)
            .map(|frame| {
                field.moves(
                    points[POINTS / 2],
                    DVec3::new(0.0, 0.0, 8.0 + (frame + 1) as f64 * 0.05),
                );

                let began = Instant::now();

                field.follows(black_box(FRAME));

                let took = began.elapsed();

                thread::sleep(FRAME.saturating_sub(took));
                took
            })
            .collect();

        took.sort_unstable();

        println!(
            "{called}: least {:?}, half {:?}, nine of ten {:?}",
            took[0],
            took[FRAMES_TIMED / 2],
            took[FRAMES_TIMED * 9 / 10]
        );
    };

    for (seen, sight) in [("near", NEARBY), ("unseen", FAR_OFF)] {
        costs(
            &format!("profile {seen}"),
            &|field| field.lays(wall(false), TEN_KILOMETRES).1,
            sight,
        );
        costs(
            &format!("moulding {seen}"),
            &|field| field.lays(beams(), TEN_KILOMETRES).1,
            sight,
        );
    }

    costs(
        "row unseen",
        &|field| field.lays(posts(false), TEN_KILOMETRES).1,
        FAR_OFF,
    );
    costs(
        "grounded profile unseen",
        &|field| {
            field.has_hills_and_stones();
            field.lays(wall(true), TEN_KILOMETRES).1
        },
        FAR_OFF,
    );
    costs(
        "grounded row unseen",
        &|field| {
            field.has_hills_and_stones();
            field.lays(posts(true), TEN_KILOMETRES).1
        },
        FAR_OFF,
    );

    for metres in [50.0, 500.0, 2000.0] {
        costs(
            &format!("profile of {metres} m"),
            &|field| field.lays(wall(false), metres).1,
            FAR_OFF,
        );
        costs(
            &format!("row of {metres} m"),
            &|field| field.lays(posts(false), metres).1,
            FAR_OFF,
        );
        costs(
            &format!("moulding of {metres} m"),
            &|field| field.lays(beams(), metres).1,
            FAR_OFF,
        );
        costs(
            &format!("grounded profile of {metres} m"),
            &|field| {
                field.has_hills_and_stones();
                field.lays(wall(true), metres).1
            },
            FAR_OFF,
        );
    }
}
