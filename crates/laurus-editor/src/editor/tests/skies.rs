use std::{fs, path::PathBuf};

use egui::{Pos2, vec2};
use laurus_platform::{Button, Event, Key, Position, Press};
use laurus_scene::Sky;

use super::{A_PROJECT, Driven, button, moved};
use crate::{
    panels::free::SETS_THE_SKY,
    pictured::{Look, Unpictured},
};

const A_SCENE_WITHOUT_A_SKY: &str = "laurus = \"scene\"
version = 1

[entities.post]
place.at = [2.0, 0.0, 0.0]
";
const A_SCENE_WITH_A_SKY: &str = "laurus = \"scene\"
version = 1

[sky]
picture = \"skies/dawn.hdr\"
lux = 5.0

[entities.post]
place.at = [2.0, 0.0, 0.0]
";
const NOON: &str = "skies/noon.hdr";
const DAWN: &str = "skies/dawn.hdr";
const A_SKY: &[u8] = include_bytes!(
    "../../../../laurus-fetch/tests/answers/poly-haven/kloofendal_48d_partly_cloudy_puresky_1k.hdr"
);
const STEPS_OF_A_DRAG: u8 = 4;

impl Driven {
    pub(super) fn sky(&self) -> Option<String> {
        let sky = self.document().scene().part::<Sky>()?;

        Some(sky.picture).filter(|picture| !picture.is_empty())
    }

    fn among_skies(named: &str, scene: &str) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            fs::create_dir_all(folder.join("skies")).expect("a folder");
            fs::write(folder.join("scene.toml"), scene).expect("a scene");
            fs::write(folder.join("project.toml"), A_PROJECT).expect("a project");

            for sky in [NOON, DAWN] {
                fs::write(folder.join(sky), A_SKY).expect("a sky");
            }

            fs::write(folder.join("skies/torn.hdr"), &A_SKY[..A_SKY.len() / 2])
                .expect("half a sky");
        })?;

        driven.until("its folder", |driven| driven.finds("skies").is_some());
        driven.opens_among_the_files("skies");

        Some(driven)
    }

    fn tile(&self, named: &str) -> Pos2 {
        self.finds(named)
            .unwrap_or_else(|| panic!("{named} is not among {:?}", self.said()))
    }

    fn carries_over(&mut self, from: Pos2, to: Pos2) {
        self.frame(&[moved(from)]);
        self.frame(&[button(Button::Left, Press::Pressed)]);

        for step in 0..=STEPS_OF_A_DRAG {
            let share = f32::from(step) / f32::from(STEPS_OF_A_DRAG);

            self.frame(&[moved(from.lerp(to, share))]);
        }

        self.frame(&[]);
    }

    fn lets_it_go(&mut self) {
        self.frame(&[button(Button::Left, Press::Released)]);
        self.frame(&[]);
    }
}

#[test]
fn a_sky_among_the_files_is_the_sky_by_its_menu_a_double_click_a_key_and_a_drag_each_one_deed() {
    let Some(mut driven) = Driven::among_skies("skies-set", A_SCENE_WITHOUT_A_SKY) else {
        return;
    };

    let noon = driven.tile("noon.hdr");
    let view = driven.editor.panels.viewport.shown_in.center();

    let by_its_menu = |driven: &mut Driven| {
        driven.right_click(noon);
        driven.click_on(SETS_THE_SKY);
    };
    let by_a_double_click = |driven: &mut Driven| driven.double_click(noon);
    let by_a_key = |driven: &mut Driven| {
        driven.click(noon);
        driven.press(Key::Enter);
        driven.frame(&[]);
    };
    let by_a_drag = |driven: &mut Driven| {
        driven.carries_over(noon, view);

        assert!(
            driven.said().contains(&"Set the sky"),
            "{:?}",
            driven.said()
        );
        assert_eq!(driven.editor.panels.viewport.would_stand, None);

        driven.lets_it_go();
    };

    let ways: [&dyn Fn(&mut Driven); 4] = [&by_its_menu, &by_a_double_click, &by_a_key, &by_a_drag];

    for (way, sets) in ways.into_iter().enumerate() {
        sets(&mut driven);

        assert_eq!(driven.sky().as_deref(), Some(NOON), "way {way}");
        assert_eq!(driven.document().scene().entities.len(), 1);

        driven.press_with_control(Key::KeyZ);

        assert!(driven.document().scene().whole.is_empty(), "way {way}");
        assert_eq!(driven.document().can_undo(), None, "way {way}");

        driven.press_with_control(Key::KeyY);

        assert_eq!(driven.sky().as_deref(), Some(NOON), "way {way}");

        driven.press_with_control(Key::KeyZ);
    }
}

#[test]
fn the_rest_of_what_a_scene_says_of_its_sky_is_left_and_the_sky_it_has_is_no_deed() {
    let Some(mut driven) = Driven::among_skies("skies-rest", A_SCENE_WITH_A_SKY) else {
        return;
    };
    let lux = |driven: &Driven| driven.document().scene().part::<Sky>().map(|sky| sky.lux);

    driven.double_click(driven.tile("dawn.hdr"));

    assert_eq!(driven.document().can_undo(), None);

    driven.double_click(driven.tile("noon.hdr"));

    assert_eq!(driven.sky().as_deref(), Some(NOON));
    assert_eq!(lux(&driven), Some(5.0));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.sky().as_deref(), Some(DAWN));
    assert_eq!(lux(&driven), Some(5.0));
}

#[test]
fn a_sky_over_the_tree_is_refused_with_where_it_may_be_let_go() {
    let Some(mut driven) = Driven::among_skies("skies-tree", A_SCENE_WITHOUT_A_SKY) else {
        return;
    };

    let noon = driven.tile("noon.hdr");
    let post = driven.tile("post");

    driven.carries_over(noon, post);

    assert!(
        driven
            .said()
            .contains(&"A sky is the whole scene's: let it go over the view"),
        "{:?}",
        driven.said()
    );

    driven.lets_it_go();

    assert_eq!(driven.sky(), None);
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn a_sky_from_elsewhere_let_go_over_the_view_is_copied_among_the_skies_and_set() {
    let Some(mut driven) = Driven::in_a_project("skies-dropped") else {
        return;
    };

    let dusk = driven.elsewhere("Dusk.hdr", A_SKY);
    let over = driven.editor.panels.viewport.shown_in.center() + vec2(40.0, 40.0);
    let at = Position {
        x: f64::from(over.x),
        y: f64::from(over.y),
    };
    let copy: PathBuf = driven.folder.join("game/skies/Dusk.hdr");
    let entities = driven.document().scene().entities.len();

    driven.found = Some(None);
    driven.frame(&[
        Event::FilesOver { at },
        Event::FilesNamed {
            files: vec![dusk.clone()],
        },
    ]);
    driven.frame(&[]);

    assert!(
        driven.said().contains(&"Set the sky"),
        "{:?}",
        driven.said()
    );

    driven.frame(&[Event::FilesDropped {
        at,
        files: vec![dusk],
    }]);
    driven.found = Some(None);
    driven.until("the sky", |driven| {
        driven.sky().as_deref() == Some("skies/Dusk.hdr")
    });

    assert_eq!(fs::read(copy).expect("a copy"), A_SKY);
    assert_eq!(driven.document().scene().entities.len(), entities);

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.sky(), None);
}

#[test]
fn a_sky_is_shown_on_its_tile_without_being_cooked_and_a_torn_one_keeps_its_icon() {
    let Some(mut driven) = Driven::among_skies("skies-shown", A_SCENE_WITHOUT_A_SKY) else {
        return;
    };

    let noon = driven.until_drawn(NOON, |look| look != Look::Icon);
    let torn = driven.until_drawn("skies/torn.hdr", |look| look != Look::Icon);

    assert!(
        matches!(noon, Look::Picture { texture, size }
            if size == vec2(64.0, 32.0) && driven.editor.face.textures.contains(&texture)),
        "{noon:?}"
    );
    assert_eq!(torn, Look::Unpictured(Unpictured::NoSky));
    assert!(!driven.folder.join("library/panoramas").exists());
}
