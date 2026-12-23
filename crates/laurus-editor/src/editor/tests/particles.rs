use std::fs;

use glam::DVec3;

use super::{Driven, id};

const FRAMES_OF_A_MOMENT: usize = 6;
const THAT_MEETS_THINGS: &str = "strikes = \"bounces\", splashes = \"drops\", ";
const DROPS: &str = "
[entities.drops]
particles = { plays = false, already_going = false, burst = 4, a_second = 0.0 }
";
const BANG: &str = "laurus = \"scene\"
version = 1

[entities.holder]

[entities.bang]
parent = \"holder\"
place.at = [0.0, 1.0, 0.0]
particles = { burst = 40, a_second = 0.0, life = 5.0 }

[entities.view]
place.at = [0.0, 1.0, 4.0]
view = {}
";

impl Driven {
    fn alive(&self) -> Option<u32> {
        self.stage.particles_alive_of(&id("bang"))
    }

    fn goes_on_for_a_moment(&mut self) {
        for _ in 0..FRAMES_OF_A_MOMENT {
            self.frame(&[]);
        }
    }
}

fn plays_while_it_is_chosen(folder: &str, scene: &str) {
    let Some(mut driven) = Driven::with(folder, |folder| {
        fs::write(folder.join("scene.toml"), scene).expect("a scene");
    }) else {
        return;
    };

    let scene = driven.document().scene().clone();

    driven.goes_on_for_a_moment();

    assert_eq!(driven.alive(), Some(0));

    for chosen in ["bang", "holder"] {
        driven.editor.choose(chosen).expect("it is there");
        driven.goes_on_for_a_moment();

        assert_eq!(driven.alive(), Some(40), "{chosen}");

        driven.editor.choose("view").expect("it is there");
        driven.goes_on_for_a_moment();

        assert_eq!(driven.alive(), Some(0), "{chosen}");
    }

    assert_eq!(driven.document().scene(), &scene);
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn a_chosen_emitter_plays_in_the_viewport_and_leaves_the_scene_as_it_was() {
    plays_while_it_is_chosen("particles-tried", BANG);
}

#[test]
fn a_chosen_emitter_whose_particles_meet_things_plays_as_any_other_does() {
    let asks = BANG.replace("{ burst", &format!("{{ {THAT_MEETS_THINGS}burst"));

    plays_while_it_is_chosen("particles-that-meet-tried", &format!("{asks}{DROPS}"));
}

#[test]
fn an_emitter_with_nothing_to_be_seen_is_chosen_by_its_mark() {
    let Some(mut driven) = Driven::with("particles-marked", |folder| {
        fs::write(folder.join("scene.toml"), BANG).expect("a scene");
    }) else {
        return;
    };

    driven.goes_on_for_a_moment();

    assert_eq!(driven.alive(), Some(0));

    driven.click(driven.shown(DVec3::Y));
    driven.goes_on_for_a_moment();

    assert_eq!(driven.alive(), Some(40));
}
