use std::{env, fs, path::Path, process};

use glam::{DVec3, Vec3};

use super::{
    LONGEST_A_PLACE_NAME, MOST_PLACES, MOST_SCENES_WITH_PLACES, Standpoint, Unkept, Vantage,
};
use crate::{
    memory::{FILE, Memory},
    views::Facing,
};

const SCENE: &str = "/somewhere/first.toml";

const OF_VERSION: [(&str, &str); 6] = [
    ("one", "version = 1\nopened = [\"/somewhere/walk\"]\n"),
    (
        "two",
        "version = 2\n[[opened]]\npath = \"/somewhere/walk\"\n",
    ),
    (
        "three",
        "version = 3\n[[opened]]\npath = \"/somewhere/walk\"\n",
    ),
    (
        "four",
        "version = 4\n[[opened]]\npath = \"/somewhere/walk\"\n",
    ),
    (
        "five",
        "version = 5\n[[opened]]\npath = \"/somewhere/walk\"\n",
    ),
    (
        "six",
        "version = 6\n[[opened]]\npath = \"/somewhere/walk\"\n",
    ),
];

fn stands(x: f64) -> Standpoint {
    Standpoint {
        at: DVec3::new(x, 0.0, 0.0),
        toward: Vec3::NEG_Y,
        from: Facing::FromAbove,
        high: Some(12.5),
        metres: 3.5,
    }
}

fn names(memory: &Memory) -> Vec<&str> {
    memory
        .vantages(Path::new(SCENE))
        .iter()
        .map(|vantage| vantage.name.as_str())
        .collect()
}

#[test]
fn a_memory_of_each_older_version_opens_with_no_places_and_is_written_with_those_kept_since() {
    for (named, older) in OF_VERSION {
        let settings =
            env::temp_dir().join(format!("laurus-editor-places-{named}-{}", process::id()));

        fs::create_dir_all(&settings).expect("a folder");
        fs::write(settings.join(FILE), format!("laurus = \"editor\"\n{older}")).expect("a file");

        let mut memory = Memory::within(&settings).expect("a memory");

        assert!(memory.vantages(Path::new(SCENE)).is_empty(), "{named}");
        assert_eq!(memory.opened().len(), 1, "{named}");

        memory
            .keeps_a_place(Path::new(SCENE), "door", stands(1.0))
            .expect("kept");
        memory.keep().expect("written");

        let written = fs::read_to_string(settings.join(FILE)).expect("a file");
        let again = Memory::within(&settings).expect("a memory");

        fs::remove_dir_all(&settings).ok();

        assert!(
            written.starts_with("laurus = \"editor\"\nversion = 7\n"),
            "{written}"
        );
        assert_eq!(again.opened().len(), 1, "{named}");
        assert_eq!(
            again.vantages(Path::new(SCENE)),
            [Vantage {
                name: "door".to_owned(),
                key: Some(1),
                stands: stands(1.0),
            }]
        );
    }
}

#[test]
fn a_scene_keeps_so_many_places_and_a_name_is_so_long_and_one_is_moved_where_it_is_named_again() {
    let mut memory = Memory::default();
    let scene = Path::new(SCENE);

    for number in 0..MOST_PLACES {
        memory
            .keeps_a_place(scene, &format!("place {number}"), stands(0.0))
            .expect("kept");
    }

    assert_eq!(
        memory.keeps_a_place(scene, "one more", stands(0.0)),
        Err(Unkept::TooMany { most: MOST_PLACES })
    );
    assert_eq!(memory.keeps_a_place(scene, "place 3", stands(9.0)), Ok(()));
    assert_eq!(memory.vantages(scene).len(), MOST_PLACES);
    assert_eq!(memory.vantages(scene)[3].stands, stands(9.0));
    assert_eq!(memory.vantages(scene)[8].key, Some(9));
    assert_eq!(memory.vantages(scene)[9].key, None);
    assert_eq!(
        memory.keeps_under(scene, 4, stands(2.0)),
        Ok("place 3".to_owned())
    );

    for name in [" ", "two\nlines", &"x".repeat(LONGEST_A_PLACE_NAME + 1)] {
        assert_eq!(
            memory.keeps_a_place(Path::new("/somewhere/else.toml"), name, stands(0.0)),
            Err(Unkept::Unnamed {
                longest: LONGEST_A_PLACE_NAME
            })
        );
    }
}

#[test]
fn a_number_keeps_a_place_of_its_own_and_names_are_told_apart() {
    let mut memory = Memory::default();
    let scene = Path::new(SCENE);

    assert_eq!(
        memory.keeps_under(scene, 5, stands(1.0)),
        Ok("Place 5".to_owned())
    );
    assert_eq!(
        memory.keeps_under(scene, 5, stands(2.0)),
        Ok("Place 5".to_owned())
    );
    assert_eq!(memory.keeps_a_place(scene, "door", stands(3.0)), Ok(()));
    assert_eq!(
        memory.renames_a_place(scene, "door", "Place 5"),
        Err(Unkept::Taken {
            name: "Place 5".to_owned()
        })
    );
    assert_eq!(
        memory.renames_a_place(scene, "gate", "arch"),
        Err(Unkept::Gone {
            name: "gate".to_owned()
        })
    );
    assert_eq!(memory.renames_a_place(scene, "door", "arch"), Ok(()));
    assert_eq!(names(&memory), ["Place 5", "arch"]);

    memory.removes_a_place(scene, "Place 5");
    memory.removes_a_place(scene, "arch");

    assert!(memory.places.is_empty());
}

#[test]
fn the_places_of_the_scenes_longest_unchanged_are_let_go_past_the_bound() {
    let mut memory = Memory::default();
    let scene = |number: usize| format!("/somewhere/{number}.toml");

    for number in 0..=MOST_SCENES_WITH_PLACES {
        memory
            .keeps_a_place(Path::new(&scene(number)), "door", stands(0.0))
            .expect("kept");
    }

    assert_eq!(memory.places.len(), MOST_SCENES_WITH_PLACES);
    assert!(memory.vantages(Path::new(&scene(0))).is_empty());
    assert_eq!(memory.vantages(Path::new(&scene(1))).len(), 1);
}
