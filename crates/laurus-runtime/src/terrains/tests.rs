use std::{env, fs, path::PathBuf, process, sync::Arc, thread::sleep, time::Duration};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World as Entities};
use glam::{DVec3, Vec2};
use laurus_asset::{Brush, Does, Ground, Heights, Stroke, Wanted};
use laurus_physics::{Forms, Solid};
use laurus_render::{Gpu, Validation, World};
use laurus_scene::{Ground as Cover, Standing, Terrain};

use super::{Sight, State, Terrains};
use crate::{roots::Roots, watch::Watcher};

const GPU: &str = "LAURUS_GPU";
const SKIPPED: &str = "skip";
const ACROSS: f32 = 1024.0;
const FRAME: Duration = Duration::from_millis(16);
const MOST_FRAMES: usize = 2000;
const SIGHT: Sight = Sight {
    at: DVec3::new(30.0, 90.0, 60.0),
    angle_of_a_pixel: 0.9 / 1080.0,
};
const BRUSH: Brush = Brush {
    radius: 40.0,
    softness: 0.6,
};

struct Land {
    folder: PathBuf,
    entities: Entities,
    world: World,
    terrains: Terrains,
    hills: Entity,
    snow: Entity,
}

impl Land {
    fn new(named: &str) -> Option<Self> {
        if env::var(GPU).as_deref() == Ok(SKIPPED) {
            return None;
        }

        let folder = env::temp_dir().join(format!("laurus-terrains-{named}-{}", process::id()));
        let heights = Heights::made(513, 513, |x, z| {
            0.4 + 0.1 * (x as f32 * 0.05).sin() + 0.1 * (z as f32 * 0.07).cos()
        });

        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("hills.png"), heights.as_png()).expect("a picture");

        let gpu = Gpu::without_a_window(c"land", Validation::Off).expect("a device");
        let roots = Roots::of(&folder.join("scene.toml"), None, &folder);
        let watcher = Watcher::within(roots.clone());
        let mut entities = Entities::new();

        entities.insert_resource(Forms::default());

        let hills = entities
            .spawn((
                Terrain {
                    heights: "hills.png".to_owned(),
                    across: ACROSS,
                    rises: 100.0,
                    ..Terrain::default()
                },
                Standing::default(),
                Solid {
                    shape: "mesh".to_owned(),
                    ..Solid::default()
                },
            ))
            .id();

        entities.spawn((Cover::default(), ChildOf(hills)));

        let snow = entities
            .spawn((
                Cover {
                    over: 1,
                    ..Cover::default()
                },
                ChildOf(hills),
            ))
            .id();

        let mut land = Self {
            terrains: Terrains::kept_in(folder.join("library"), roots, &watcher, Wanted::default()),
            world: World::new(&gpu).expect("a world"),
            folder,
            entities,
            hills,
            snow,
        };

        land.terrains
            .follow_until_all_is_here(&mut land.entities, &mut land.world, &[SIGHT]);
        Some(land)
    }

    fn state(&self) -> &State {
        self.terrains.held[&self.hills]
            .stands
            .as_ref()
            .expect("a ground")
    }

    fn ground(&self) -> &Arc<Ground> {
        &self.state().ground
    }

    fn frame(&mut self, passed: Duration) {
        self.terrains
            .follow(&mut self.entities, &mut self.world, &[SIGHT], passed);

        let state = self.state();

        assert!(state.cut.is_whole);
        assert!(
            state
                .cut
                .drawn
                .iter()
                .all(|tile| state.tiles.contains_key(tile))
        );
    }

    fn frames_until(&mut self, holds: impl Fn(&Self) -> bool) -> usize {
        for frame in 0..MOST_FRAMES {
            if holds(self) {
                return frame;
            }

            sleep(Duration::from_millis(2));
            self.frame(Duration::ZERO);
        }

        panic!("it never came");
    }

    fn strokes(&mut self, file: &str, from: Arc<Heights>, does: Does) -> Arc<Heights> {
        let mut stroke = Stroke::over(from, ACROSS, ACROSS);

        for frame in 0..40 {
            let at = Vec2::new(500.0 + frame as f32 * 4.0, 520.0);

            stroke.goes(at, FRAME.as_secs_f32(), &BRUSH, does);
            self.terrains.shapes(file, Arc::clone(stroke.heights()));
            self.frame(FRAME);
            sleep(Duration::from_millis(4));
        }

        Arc::clone(stroke.heights())
    }
}

impl Drop for Land {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

#[test]
fn a_ground_shaped_stroke_by_stroke_never_has_a_hole_and_is_the_one_made_whole() {
    let Some(mut land) = Land::new("shaped") else {
        return;
    };

    let before = Arc::clone(land.ground().heights());

    let shaped = land.strokes(
        "hills.png",
        Arc::clone(&before),
        Does::Adds { a_second: 0.3 },
    );

    land.frames_until(|land| Arc::ptr_eq(land.ground().heights(), &shaped));

    let state = land.state();
    let whole = Ground::of(
        Arc::clone(&shaped),
        state.ground.lay(),
        state.ground.coverings(),
    );

    assert!(shaped.differs_in(&before).is_some());
    assert_eq!(land.terrains.states_made, 1);
    assert!(state.to_come.is_none());

    for tile in state.tiles.keys() {
        assert!(state.ground.cut(*tile) == whole.cut(*tile), "{tile:?}");
    }

    assert!(land.terrains.lacks_a_form());
    assert!(land.terrains.forming.is_none());

    land.terrains.is_to_be_felt_at_once();
    land.frames_until(|land| !land.terrains.lacks_a_form());
}

#[test]
fn a_sheet_that_is_begun_in_the_middle_of_it_all_dresses_the_ground_it_lies_on() {
    let Some(mut land) = Land::new("painted") else {
        return;
    };

    let sheet = Arc::new(land.ground().heights().filled_like(1.0));

    land.entities
        .get_mut::<Cover>(land.snow)
        .expect("a cover")
        .painted = "snow.png".to_owned();

    let painted = land.strokes("snow.png", sheet, Does::Adds { a_second: -6.0 });
    let is_painted = |land: &Land| {
        land.ground().coverings()[0]
            .painted
            .as_ref()
            .is_some_and(|sheet| Arc::ptr_eq(sheet, &painted))
    };

    land.frames_until(is_painted);

    assert_eq!(land.terrains.states_made, 1);
    assert_eq!(
        land.terrains.picture("snow.png").as_deref(),
        Some(&*painted)
    );
    assert!(land.terrains.missing().is_empty());

    land.entities
        .get_mut::<Cover>(land.snow)
        .expect("a cover")
        .painted
        .clear();
    land.frames_until(|land| land.ground().coverings()[0].painted.is_none());

    assert_eq!(land.terrains.states_made, 1);
}
