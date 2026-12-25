use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use laurus_asset::{BROUGHT, Figure, Heights, Rules};
use laurus_fuzz::{Fuzzer, Scratch, Verdict};
use laurus_scene::{
    CastFile, EffectFile, Id, MadeClip, MaterialFile, SharedFile, StoryFile, name_of_a_made_clip,
};

use super::{
    Beside, Changed, FOLDER, MOST_PICTURES, Unsaved, picture_beside, stays_within,
    written as written_text,
};
use crate::document::{Drafted, Drawn, Reclipped, Stands};

const SCENE: &str = "/somewhere/scene.toml";
const HILLS: &str = "hills.png";
const LEAP: &str = "fox.clips/leap.toml";
const OAK: &str = "oak.toml";
const SPARKS: &str = "sparks.toml";
const VALUES: &str = "values.toml";
const TALK: &str = "talk.toml";
const PEOPLE: &str = "people.toml";
const WORDS: [&str; 65] = [
    "laurus",
    "version",
    "\"unsaved\"",
    "scene",
    "text",
    "pictures",
    "[[pictures]]",
    "file",
    "path",
    "drawn",
    "materials",
    "[[materials]]",
    "says",
    "\"laurus = \\\"material\\\"\\nversion = 1\\nmetal = 0.5\\n\"",
    "\"/somewhere/oak.toml\"",
    "effects",
    "[[effects]]",
    "\"laurus = \\\"effect\\\"\\nversion = 1\\n[nodes.goes]\\nis = \\\"emitter\\\"\\n\"",
    "\"/somewhere/sparks.toml\"",
    "shared",
    "[[shared]]",
    "\"laurus = \\\"values\\\"\\nversion = 1\\n[values.rain]\\nis = \\\"number\\\"\\n\"",
    "\"/somewhere/values.toml\"",
    "stories",
    "[[stories]]",
    "\"laurus = \\\"story\\\"\\nversion = 1\\n[nodes.a]\\nis = \\\"jump\\\"\\n\"",
    "\"/somewhere/talk.toml\"",
    "casts",
    "[[casts]]",
    "\"laurus = \\\"cast\\\"\\nversion = 1\\n[people.a]\\nname = \\\"A\\\"\\n\"",
    "\"/somewhere/people.toml\"",
    "rules",
    "[[rules]]",
    "\"laurus = \\\"brought\\\"\\nversion = 1\\n[[files]]\\nnamed = \\\"a.wav\\\"\\nmono = true\\n\"",
    "\"/somewhere/brought.toml\"",
    "figures",
    "[[figures]]",
    "\"laurus = \\\"figure\\\"\\nversion = 1\\n[joints.a]\\n[pictures.a]\\nfile = \\\"a.png\\\"\\n[pieces.a]\\njoints = [\\\"a\\\"]\\nshows = { picture = \\\"a\\\" }\\n\"",
    "\"/somewhere/person.figure\"",
    "\"/somewhere/scene.toml\"",
    "\"/somewhere/hills.png\"",
    "\"hills.png\"",
    "\"../hills.png\"",
    "\"/somewhere/../hills.png\"",
    "\"../../hills.png\"",
    "\"\"",
    "\"scene.toml.unsaved\"",
    "\"%somewhere%scene.toml.unsaved\"",
    "\"laurus = \\\"scene\\\"\\nversion = 1\\n\"",
    "\"\\u0000\"",
    "[]",
    "{}",
    "1",
    "-1",
    "1.5",
    "true",
    "nan",
    "0x10",
    "\"a\" = ",
    "'''",
    "clips",
    "[[clips]]",
    "clip",
    "\"fox.clips/leap.toml\"",
    "\"/somewhere/fox.clips/leap.toml\"",
];

fn leads_elsewhere(drawn: &str) -> String {
    format!(
        r#"
[[pictures]]
file = "../hills.png"
path = "/somewhere/../hills.png"
drawn = "{drawn}"

[[pictures]]
file = "hills.png"
path = "/somewhere/hills.png"
drawn = "../{drawn}"

[[pictures]]
file = "hills.png"
path = "relative/hills.png"
drawn = "{drawn}"
"#
    )
}

fn hills() -> Drawn {
    Drawn {
        file: HILLS.to_owned(),
        path: PathBuf::from("/somewhere").join(HILLS),
        heights: Arc::new(Heights::made(8, 6, |x, z| (x + z) as f32)),
    }
}

fn leap(clip: Option<MadeClip>) -> Reclipped {
    Reclipped {
        file: LEAP.to_owned(),
        path: PathBuf::from("/somewhere").join(LEAP),
        clip: clip.map(Arc::new),
    }
}

fn oak() -> Drafted {
    Drafted {
        stands: Stands {
            file: OAK.to_owned(),
            path: PathBuf::from("/somewhere").join(OAK),
        },
        says: MaterialFile::read(
            "laurus = \"material\"\nversion = 1\nroughness = 0.4\ncolour_picture = \"oak.png\"\n",
        )
        .expect("a material"),
    }
}

fn sparks() -> Drafted<EffectFile> {
    Drafted {
        stands: Stands {
            file: SPARKS.to_owned(),
            path: PathBuf::from("/somewhere").join(SPARKS),
        },
        says: EffectFile::read(
            "laurus = \"effect\"\nversion = 1\n[nodes.goes]\nis = \"emitter\"\n",
        )
        .expect("an effect"),
    }
}

fn weather() -> Drafted<SharedFile> {
    Drafted {
        stands: Stands {
            file: VALUES.to_owned(),
            path: PathBuf::from("/somewhere").join(VALUES),
        },
        says: SharedFile::read(
            "laurus = \"values\"\nversion = 1\n[values.rain]\nis = \"number\"\nusual = 0.5\n",
        )
        .expect("values"),
    }
}

fn talk() -> Drafted<StoryFile> {
    Drafted {
        stands: Stands {
            file: TALK.to_owned(),
            path: PathBuf::from("/somewhere").join(TALK),
        },
        says: StoryFile::read(
            "laurus = \"story\"\nversion = 1\nbegins = \"a\"\n[nodes.a]\nis = \"told\"\nword = \"gate\"\n",
        )
        .expect("a story"),
    }
}

fn a_prefab() -> Drafted<String> {
    Drafted {
        stands: Stands {
            file: "gate.toml".to_owned(),
            path: Path::new("/somewhere/gate.toml").to_owned(),
        },
        says: "laurus = \"scene\"\nversion = 1\n".to_owned(),
    }
}

fn people() -> Drafted<CastFile> {
    Drafted {
        stands: Stands {
            file: PEOPLE.to_owned(),
            path: PathBuf::from("/somewhere").join(PEOPLE),
        },
        says: CastFile::read("laurus = \"cast\"\nversion = 1\n[people.mira]\nname = \"Mira\"\n")
            .expect("a cast"),
    }
}

fn of_a_hum() -> Drafted<Rules> {
    Drafted {
        stands: Stands {
            file: BROUGHT.to_owned(),
            path: PathBuf::from("/somewhere").join(BROUGHT),
        },
        says: Rules::read(
            "laurus = \"brought\"\nversion = 1\n[[files]]\nnamed = \"hum.wav\"\nmono = true\n",
        )
        .expect("rules"),
    }
}

fn person() -> Drafted<Figure> {
    Drafted {
        stands: Stands {
            file: "person.figure".to_owned(),
            path: PathBuf::from("/somewhere/person.figure"),
        },
        says: Figure::read(
            "laurus = \"figure\"\nversion = 1\n[joints.a]\n[pictures.a]\nfile = \"a.png\"\n[pieces.a]\njoints = [\"a\"]\nshows = { picture = \"a\" }\n",
        )
        .expect("a figure"),
    }
}

fn beside_of(place: &Path, drawn: Drawn) -> Beside {
    Beside {
        place: picture_beside(place, &drawn.file),
        drawn,
        is_written: false,
    }
}

fn are_distinct(pictures: &[Drawn]) -> bool {
    pictures.iter().enumerate().all(|(at, one)| {
        pictures[at + 1..]
            .iter()
            .all(|other| other.file != one.file)
    })
}

#[test]
fn what_is_left_of_a_scene_in_any_text_is_read_and_written_as_the_same_or_refused() {
    let scratch = Scratch::made();
    let unsaved = Unsaved::within(scratch.folder());
    let scene = Path::new(SCENE);

    let (scene, place) = unsaved.place_of(scene).expect("a place");

    fs::create_dir_all(scratch.path(FOLDER)).expect("a folder");

    let pictures = vec![beside_of(&place, hills())];

    pictures[0].write().expect("a picture");

    let drawn = pictures[0]
        .place
        .file_name()
        .expect("a name")
        .to_string_lossy();

    let materials = [oak()];
    let called = [["lamp", "lantern"].map(|text| Id::new(text).expect("an id"))];

    let seeds = [
        written_text(
            &scene,
            "laurus = \"scene\"\nversion = 1\n".to_owned(),
            &Changed::default(),
            &[],
        ),
        written_text(
            &scene,
            "a scene".to_owned(),
            &Changed {
                pictures: &pictures,
                clips: &[leap(Some(MadeClip::from_a_clip("run")))],
                materials: &materials,
                effects: &[sparks()],
                shared: &[weather()],
                stories: &[talk()],
                casts: &[people()],
                rules: &[of_a_hum()],
                figures: &[person()],
                prefabs: &[a_prefab()],
            },
            &called,
        ),
        written_text(
            &scene,
            "a scene".to_owned(),
            &Changed {
                clips: &[leap(None)],
                ..Changed::default()
            },
            &called,
        ),
        format!(
            "{}{}",
            written_text(&scene, "a scene".to_owned(), &Changed::default(), &called),
            leads_elsewhere(&drawn)
        ),
    ];

    Fuzzer::of_text(seeds, WORDS).texts(|text| {
        fs::write(&place, text).expect("a file");

        let read = unsaved.left_of(&scene);

        if let Ok(Some(left)) = &read {
            let kept = &left.kept;

            assert!(kept.pictures.len() <= MOST_PICTURES);
            assert!(kept.pictures.iter().all(|drawn| {
                stays_within(Path::new(&drawn.file))
                    && drawn.path.is_absolute()
                    && drawn.path.ends_with(&drawn.file)
            }));

            assert!(kept.clips.iter().all(|left| {
                name_of_a_made_clip(&left.path).is_some() && left.path.ends_with(&left.file)
            }));

            assert!(kept.materials.iter().all(|drafted| {
                stays_within(Path::new(&drafted.stands.file))
                    && drafted.stands.path.is_absolute()
                    && drafted.stands.path.ends_with(&drafted.stands.file)
            }));

            assert!(kept.prefabs.iter().all(|drafted| {
                stays_within(Path::new(&drafted.stands.file))
                    && drafted.stands.path.is_absolute()
                    && drafted.stands.path.ends_with(&drafted.stands.file)
            }));

            let besides: Vec<Beside> = kept
                .pictures
                .iter()
                .map(|drawn| beside_of(&place, drawn.clone()))
                .collect();

            for beside in &besides {
                beside.write().expect("the picture is written");
            }

            fs::write(
                &place,
                written_text(
                    &scene,
                    kept.text.clone(),
                    &Changed {
                        pictures: &besides,
                        clips: &kept.clips,
                        materials: &kept.materials,
                        effects: &kept.effects,
                        shared: &kept.shared,
                        stories: &kept.stories,
                        casts: &kept.casts,
                        rules: &kept.rules,
                        figures: &kept.figures,
                        prefabs: &kept.prefabs,
                    },
                    &kept.called,
                ),
            )
            .expect("a file");

            let again = unsaved
                .left_of(&scene)
                .expect("what was written is read")
                .expect("something is left");

            assert_eq!(again.kept.text, kept.text);

            if are_distinct(&kept.pictures) {
                assert_eq!(again.kept, *kept);
            }
        }

        fs::remove_file(&place).expect("the place");
        Verdict::of(&read)
    });
}
