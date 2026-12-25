use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
    process,
};

use laurus_runtime::{Folders, Game, PrefabFiles};
use laurus_scene::{Differs, Id, Lamp, Piece, Said, Scene};

use super::{Entered, Outcome, Unplaced};
use crate::{
    document::{Document, Kept, Texts},
    error::Error,
};

const LANTERN: &str = "
[entities.hook]
lamp.lumens = 3.0

[entities.flame]
name = \"A flame\"
parent = \"hook\"
place.at = [0, -1, 0]
lamp = { lumens = 900, kelvin = 2000 }
";

const GATE: &str = "
[entities.left]
from = \"lantern.toml\"
place.at = [-2, 0, 0]

[entities.right]
from = \"lantern.toml\"
place.at = [2, 0, 0]

[entities.bell]
place.at = [0, 3, 0]

[entities.\"right/flame\"]
lamp.lumens = 500
";

const TOWN: &str = "
[entities.north]
from = \"gate.toml\"
place.at = [0, 0, -9]

[entities.south]
from = \"gate.toml\"

[entities.\"south/bell\"]
name = \"The bell\"
lamp.lumens = 40

[entities.\"south/right/flame\"]
name = \"By the well\"
without = [\"lamp.kelvin\"]
lamp.lumens = 70

[entities.\"south/left/flame\"]
gone = true

[entities.sign]
parent = \"south/bell\"
place.at = [1, 0, 0]
lamp.lumens = 8

[entities.cat]
place.at = [5, 0, 0]
";

struct Project(PathBuf);

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn headed(text: &str) -> String {
    format!("laurus = \"scene\"\nversion = 1\n{text}")
}

impl Project {
    fn new(named: &str, files: &[(&str, &str)]) -> Self {
        let folder = std::env::temp_dir().join(format!("laurus-placed-{named}-{}", process::id()));

        fs::create_dir_all(&folder).expect("a folder");

        let project = Self(folder);

        for (file, text) in files {
            project.writes(file, text);
        }

        project
    }

    fn town(named: &str) -> Self {
        Self::new(
            named,
            &[
                ("lantern.toml", LANTERN),
                ("gate.toml", GATE),
                ("town.toml", TOWN),
            ],
        )
    }

    fn writes(&self, file: &str, text: &str) {
        fs::write(self.0.join(file), headed(text)).expect("a file");
    }

    fn says(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).expect("a file")
    }

    fn folders(&self) -> Folders {
        Folders {
            sources: self.0.clone(),
            library: self.0.clone(),
            settings: self.0.clone(),
            saves: self.0.clone(),
            upscalers: self.0.clone(),
            packs: self.0.join("packs"),
        }
    }

    fn opened(&self) -> Document {
        let path = self.0.join("town.toml");
        let registry = Game::default().registry().clone();
        let mut prefabs = PrefabFiles::beside(&path, &self.folders());

        let scene = prefabs.opened(&path, &registry).expect("a scene");

        Document::of(&path, scene, prefabs, registry)
    }

    fn enters(
        &self,
        document: &mut Document,
        placed: &str,
        pieces: &[Piece],
    ) -> Result<Entered, Unplaced> {
        document
            .writes_into_its_prefab(&id(placed), pieces, &Texts::new(), &self.0)
            .expect("the files are read")
    }
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn of(text: &str, key: &str) -> Piece {
    Piece::Of(id(text), Said::of(key))
}

fn plain(document: &Document) -> Scene {
    Scene {
        called_anew: Default::default(),
        ..document.scene().clone().plainly(document.registry())
    }
}

fn lumens(document: &Document, of: &str) -> Option<f32> {
    let lamp: Lamp = document.scene().entities.get(&id(of))?.part()?;

    Some(lamp.lumens)
}

fn takes_back(document: &mut Document, placed: &str, pieces: &[Piece]) -> Outcome {
    document
        .takes_back_what_differs(&id(placed), pieces)
        .expect("the files are read")
        .expect("something differs")
}

fn count(document: &Document, placed: &str) -> usize {
    document
        .what_differs(&id(placed))
        .expect("it is told")
        .map(|differs| {
            let says = |differs: &Differs| differs.says().len();

            differs.differing.values().map(says).sum::<usize>() + differs.added.len()
        })
        .expect("it is from a prefab")
}

fn goes_back_and_forth(document: &mut Document, before: &Scene) {
    let after = plain(document);

    document.undo();

    assert_eq!(plain(document), *before);

    document.redo();

    assert_eq!(plain(document), after);
}

fn is_the_same_read_again(project: &Project, document: &mut Document) {
    document.save().expect("it is saved");

    assert!(!document.is_unsaved());
    assert_eq!(plain(&project.opened()), plain(document));
}

#[test]
fn what_differs_is_told_with_what_was_added_and_counted_by_what_is_said() {
    let project = Project::town("told");
    let document = project.opened();

    let differs = document
        .what_differs(&id("south"))
        .expect("it is told")
        .expect("it is from a prefab");

    assert_eq!(differs.file, "gate.toml");
    assert_eq!(differs.added, BTreeSet::from([id("sign")]));
    assert_eq!(differs.differing.len(), 3);
    assert_eq!(count(&document, "south"), 7);
    assert_eq!(count(&document, "north"), 0);
    assert_eq!(document.what_differs(&id("cat")).expect("it is told"), None);
    assert_eq!(document.placed_about(&id("sign")), Some(id("south")));
    assert_eq!(document.placed_about(&id("cat")), None);
    assert_eq!(
        document.source_of(&id("south/right/flame")),
        Some("lantern.toml")
    );
    assert_eq!(document.source_of(&id("south/bell")), Some("gate.toml"));
}

#[test]
fn a_field_a_part_an_entity_and_all_of_it_are_taken_back_each_in_a_deed_that_undo_restores() {
    let project = Project::town("taken-back");
    let mut document = project.opened();

    let first = plain(&document);

    takes_back(
        &mut document,
        "south",
        &[of("south/right/flame", "lamp.lumens")],
    );

    assert_eq!(lumens(&document, "south/right/flame"), Some(500.0));
    assert_eq!(
        document.scene().entities[&id("south/right/flame")]
            .name
            .as_deref(),
        Some("By the well")
    );

    goes_back_and_forth(&mut document, &first);

    let before = plain(&document);

    takes_back(&mut document, "south", &[of("south/bell", "lamp")]);

    assert_eq!(lumens(&document, "south/bell"), None);

    goes_back_and_forth(&mut document, &before);

    let before = plain(&document);

    takes_back(
        &mut document,
        "south",
        &[Piece::Entity(id("south/left/flame"))],
    );

    assert_eq!(lumens(&document, "south/left/flame"), Some(900.0));

    goes_back_and_forth(&mut document, &before);

    let before = plain(&document);

    takes_back(&mut document, "south", &[Piece::Entity(id("sign"))]);

    assert!(!document.scene().entities.contains_key(&id("sign")));

    goes_back_and_forth(&mut document, &before);

    let before = plain(&document);

    takes_back(&mut document, "south", &[Piece::Everything]);

    assert_eq!(count(&document, "south"), 0);

    goes_back_and_forth(&mut document, &before);

    assert!(document.scene().entities.contains_key(&id("cat")));

    is_the_same_read_again(&project, &mut document);

    while document.can_undo().is_some() {
        document.undo();
    }

    assert_eq!(plain(&document), first);
    assert_eq!(
        document
            .takes_back_what_differs(&id("north"), &[Piece::Everything])
            .expect("the files are read"),
        Err(Unplaced::NothingDiffers {
            placed: id("north")
        })
    );
    assert_eq!(
        document
            .takes_back_what_differs(&id("cat"), &[Piece::Everything])
            .expect("the files are read"),
        Err(Unplaced::FromNoPrefab { id: id("cat") })
    );
}

#[test]
fn what_stands_where_another_prefab_did_goes_with_it_once_that_is_taken_back() {
    let project = Project::new(
        "elsewhere",
        &[
            ("lantern.toml", LANTERN),
            ("gate.toml", GATE),
            ("torch.toml", "[entities.fire]\nlamp.lumens = 7"),
            (
                "town.toml",
                "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/left\"]\nfrom = \
                 \"torch.toml\"\n[entities.\"gate/left/fire\"]\nlamp.lumens = 9",
            ),
        ],
    );
    let mut document = project.opened();

    let before = plain(&document);

    takes_back(&mut document, "gate", &[of("gate/left", "from")]);

    assert_eq!(lumens(&document, "gate/left/flame"), Some(900.0));
    assert!(document.scene().strays.is_empty());
    assert_eq!(count(&document, "gate"), 0);

    goes_back_and_forth(&mut document, &before);
}

#[test]
fn what_is_written_into_a_prefab_is_in_every_place_of_it_and_in_its_file_once_saved() {
    let project = Project::town("written-in");
    let mut document = project.opened();

    let before = plain(&document);
    let gate = project.says("gate.toml");

    project
        .enters(
            &mut document,
            "south",
            &[
                of("south/right/flame", "lamp.lumens"),
                of("south/bell", "name"),
            ],
        )
        .expect("it goes in");

    assert_eq!(lumens(&document, "north/right/flame"), Some(70.0));
    assert_eq!(
        document.scene().entities[&id("north/bell")].name.as_deref(),
        Some("The bell")
    );
    assert_eq!(
        before
            .inside(&id("south"))
            .find(|(id, written)| plain(&document).entities.get(*id) != Some(*written)),
        None
    );
    assert_eq!(count(&document, "south"), 5);
    assert_eq!(project.says("gate.toml"), gate);
    assert!(document.is_unsaved());

    goes_back_and_forth(&mut document, &before);
    is_the_same_read_again(&project, &mut document);

    assert!(project.says("gate.toml").contains("lumens = 70"));
    assert!(!project.says("town.toml").contains("The bell"));

    document.undo();

    assert_eq!(plain(&document), before);
    assert!(document.is_unsaved());

    document.save().expect("it is saved");

    assert_eq!(plain(&project.opened()), before);
    assert!(!project.says("gate.toml").contains("The bell"));
}

#[test]
fn all_of_it_goes_in_with_what_was_added_and_what_is_gone_and_nothing_differs_after() {
    let project = Project::town("all-of-it");
    let mut document = project.opened();

    let before = plain(&document);

    let entered = project
        .enters(&mut document, "south", &[Piece::Everything])
        .expect("it goes in");

    assert_eq!(entered.path, project.0.join("gate.toml"));
    assert_eq!(count(&document, "south"), 0);
    assert_eq!(count(&document, "north"), 0);
    assert!(!document.scene().entities.contains_key(&id("sign")));
    assert!(
        !document
            .scene()
            .entities
            .contains_key(&id("north/left/flame"))
    );
    assert_eq!(lumens(&document, "south/sign"), Some(8.0));
    assert_eq!(lumens(&document, "north/sign"), Some(8.0));
    assert_eq!(
        document.scene().entities[&id("north/sign")].parent,
        Some(id("north/bell"))
    );

    goes_back_and_forth(&mut document, &before);
    is_the_same_read_again(&project, &mut document);

    let gate = project.says("gate.toml");

    assert!(gate.contains("[entities.sign]"), "{gate}");
    assert!(gate.contains("gone = true"), "{gate}");
    assert!(
        project
            .says("town.toml")
            .contains("[\"sign\", \"south/sign\"]")
    );
}

#[test]
fn what_was_written_elsewhere_meanwhile_is_kept_beside_what_goes_in() {
    let project = Project::town("meanwhile");
    let mut document = project.opened();

    project.writes(
        "gate.toml",
        &GATE.replace("place.at = [0, 3, 0]", "place.at = [0, 7, 0]"),
    );
    project
        .enters(&mut document, "south", &[of("south/bell", "name")])
        .expect("it goes in");
    project.writes(
        "gate.toml",
        &GATE
            .replace("place.at = [0, 3, 0]", "place.at = [0, 7, 0]")
            .replace("lamp.lumens = 500", "lamp.lumens = 510"),
    );
    document.save().expect("it is saved");

    let gate = project.says("gate.toml");

    assert!(gate.contains("The bell"), "{gate}");
    assert!(gate.contains("7"), "{gate}");
    assert!(gate.contains("lumens = 510"), "{gate}");
    assert_eq!(lumens(&document, "north/right/flame"), Some(510.0));
    assert_eq!(plain(&project.opened()), plain(&document));
}

#[test]
fn a_file_that_does_not_read_is_never_touched() {
    const BROKEN: &str = "laurus = \"scene\"\nversion = 1\n[entities.bell\n";

    let project = Project::town("broken");
    let mut document = project.opened();

    let before = plain(&document);

    fs::write(project.0.join("gate.toml"), BROKEN).expect("a file");

    let refused = document.writes_into_its_prefab(
        &id("south"),
        &[Piece::Everything],
        &Texts::new(),
        &project.0,
    );

    assert!(matches!(refused, Err(Error::Runtime { .. })));
    assert_eq!(plain(&document), before);
    assert_eq!(project.says("gate.toml"), BROKEN);

    project.writes("gate.toml", GATE);
    project
        .enters(&mut document, "south", &[of("south/bell", "name")])
        .expect("it goes in");
    fs::write(project.0.join("gate.toml"), BROKEN).expect("a file");

    let town = project.says("town.toml");

    assert!(document.save().is_err());
    assert_eq!(project.says("gate.toml"), BROKEN);
    assert_eq!(project.says("town.toml"), town);
    assert!(document.is_unsaved());
}

#[test]
fn what_cannot_go_into_a_prefab_is_refused_with_what_it_names_and_nothing_changes() {
    let project = Project::new(
        "refused",
        &[
            ("lantern.toml", LANTERN),
            ("gate.toml", GATE),
            (
                "town.toml",
                "[entities.gate]\nfrom = \"gate.toml\"\n[entities.cat]\n\
                 [entities.\"gate/bell\"]\nmind.watches = \"cat\"\n\
                 [entities.\"gate/left\"]\nparent = \"cat\"\n\
                 [entities.\"gate/right\"]\nmind.watches = \"gate\"\n\
                 [entities.\"gate/drum\"]\nname = \"A drum\"\n\
                 [entities.bell]\nparent = \"gate\"\n",
            ),
        ],
    );
    let mut document = project.opened();

    let before = plain(&document);
    let mut refused = |piece: Piece| {
        let went = project.enters(&mut document, "gate", std::slice::from_ref(&piece));

        went.expect_err(&format!("{piece:?} is refused"))
    };

    assert_eq!(
        refused(of("gate/bell", "mind")),
        Unplaced::NamesOutside {
            asking: id("gate/bell"),
            named: id("cat")
        }
    );
    assert_eq!(
        refused(of("gate/right", "mind")),
        Unplaced::NamesOutside {
            asking: id("gate/right"),
            named: id("gate")
        }
    );
    assert_eq!(
        refused(of("gate/left", "parent")),
        Unplaced::HangsOutside {
            id: id("gate/left"),
            from: id("cat")
        }
    );
    assert_eq!(
        refused(of("gate/drum", "name")),
        Unplaced::ChangesWhatIsNotThere {
            id: id("gate/drum")
        }
    );
    assert_eq!(
        refused(Piece::Entity(id("bell"))),
        Unplaced::HasOneCalledSo { id: id("bell") }
    );
    assert_eq!(plain(&document), before);
    assert!(!document.is_unsaved());
}

#[test]
fn a_name_goes_into_a_prefab_so_that_it_finds_the_same_there() {
    let project = Project::new(
        "names",
        &[
            ("lantern.toml", LANTERN),
            ("gate.toml", GATE),
            (
                "town.toml",
                "[entities.gate]\nfrom = \"gate.toml\"\n[entities.other]\nfrom = \"gate.toml\"\n\
                 [entities.\"gate/bell\"]\nmind.watches = \"gate/right/flame\"\n\
                 [entities.dog]\nparent = \"gate/bell\"\nmind.watches = \"gate/bell\"\n\
                 [entities.cat]\nmind.watches = \"dog\"\n",
            ),
        ],
    );
    let mut document = project.opened();

    let before = plain(&document);
    let watches = |document: &Document, of: &str| {
        document.scene().entities[&id(of)].parts["mind"]["watches"]
            .as_str()
            .map(str::to_owned)
    };

    project
        .enters(&mut document, "gate", &[Piece::Everything])
        .expect("it goes in");

    assert_eq!(
        watches(&document, "gate/bell").as_deref(),
        Some("right/flame")
    );
    assert_eq!(
        watches(&document, "other/bell").as_deref(),
        Some("right/flame")
    );
    assert_eq!(watches(&document, "other/dog").as_deref(), Some("bell"));
    assert_eq!(watches(&document, "cat").as_deref(), Some("gate/dog"));

    goes_back_and_forth(&mut document, &before);
    is_the_same_read_again(&project, &mut document);
}

#[test]
fn a_prefab_of_a_pack_or_from_outside_the_project_is_never_written() {
    let project = Project::town("pack");
    let mut document = project.opened();
    let elsewhere = project.0.join("elsewhere");

    let outside = document
        .writes_into_its_prefab(
            &id("south"),
            &[Piece::Everything],
            &Texts::new(),
            &elsewhere,
        )
        .expect("the files are read");

    assert_eq!(
        outside,
        Err(Unplaced::OutsideTheProject {
            path: project.0.join("gate.toml")
        })
    );
    assert!(!document.is_unsaved());
}

#[test]
fn what_parts_from_its_prefab_is_the_scenes_own_and_looks_the_same() {
    let project = Project::town("parted");
    let mut document = project.opened();

    let before = plain(&document);

    let outcome = document
        .parts_from_its_prefab(&id("south"), &Texts::new())
        .expect("it parts");

    let entities = &document.scene().entities;

    assert_eq!(outcome.pieces, 3);
    assert!(entities[&id("south")].from.is_none());
    assert_eq!(
        entities[&id("south-right")].from.as_deref(),
        Some("lantern.toml")
    );
    assert_eq!(entities[&id("sign")].parent, Some(id("south-bell")));
    assert_eq!(lumens(&document, "south-right/flame"), Some(70.0));
    assert!(document.scene().inside(&id("south")).next().is_none());
    assert_eq!(entities.len(), before.entities.len());

    goes_back_and_forth(&mut document, &before);
    is_the_same_read_again(&project, &mut document);

    assert!(
        project
            .says("town.toml")
            .contains("[\"south/bell\", \"south-bell\"]")
    );

    document
        .parts_from_its_prefab(&id("south-right"), &Texts::new())
        .expect("it parts");

    assert_eq!(lumens(&document, "south-right-flame"), Some(70.0));

    is_the_same_read_again(&project, &mut document);
}

#[test]
fn whatever_names_an_entity_inside_what_parts_follows_and_a_script_that_still_says_it_is_told() {
    let project = Project::new(
        "parting-names",
        &[
            ("lantern.toml", LANTERN),
            ("gate.toml", GATE),
            (
                "town.toml",
                "[entities.gate]\nfrom = \"gate.toml\"\n\
                 [entities.\"gate/bell\"]\nmind.watches = \"right/flame\"\n\
                 [entities.gate-bell]\n\
                 [entities.cat]\nscript = { file = \"cat.rhai\", near = \"gate/right/flame\" }\n\
                 [entities.film]\ncutscene = {}\n\
                 [entities.shot]\nparent = \"film\"\n\
                 shot = { sees = \"gate/bell\" }\n",
            ),
        ],
    );
    let mut document = project.opened();
    let texts = BTreeMap::from([(
        "cat.rhai".to_owned(),
        BTreeMap::from([(
            "cat.rhai".to_owned(),
            "fn begins() { entity(\"gate/bell\"); }".to_owned(),
        )]),
    )]);

    let outcome = document
        .parts_from_its_prefab(&id("gate"), &texts)
        .expect("it parts");

    let parts = |of: &str| &document.scene().entities[&id(of)].parts;

    assert_eq!(
        parts("cat")["script"]["near"].as_str(),
        Some("gate-right/flame")
    );
    assert_eq!(
        parts("gate-bell-2")["mind"]["watches"].as_str(),
        Some("gate-right/flame")
    );
    assert!(
        parts("shot")["shot"]
            .iter()
            .any(|(_, value)| value.as_str() == Some("gate-bell-2"))
    );
    assert_eq!(outcome.still_said.len(), 1);

    is_the_same_read_again(&project, &mut document);
}

#[test]
fn what_a_prefab_gives_and_a_region_do_not_part() {
    let project = Project::new(
        "not-parted",
        &[
            ("lantern.toml", LANTERN),
            ("gate.toml", GATE),
            (
                "town.toml",
                "[entities.gate]\nfrom = \"gate.toml\"\n[entities.yard]\nfrom = \"gate.toml\"\n\
                 region.reach = 50\n[entities.cat]\n",
            ),
        ],
    );
    let document = project.opened();
    let may = |of: &str| document.may_part(&id(of));

    assert_eq!(
        may("gate/right"),
        Err(Unplaced::GivenByAPrefab {
            id: id("gate/right"),
            placed: id("gate")
        })
    );
    assert_eq!(may("yard"), Err(Unplaced::IsARegion { id: id("yard") }));
    assert_eq!(may("cat"), Err(Unplaced::FromNoPrefab { id: id("cat") }));
    assert_eq!(may("gate"), Ok(()));
}

#[test]
fn what_was_written_in_and_not_saved_is_kept_and_taken_up_again() {
    let project = Project::town("kept");
    let mut document = project.opened();

    project
        .enters(&mut document, "south", &[Piece::Everything])
        .expect("it goes in");

    let kept = Kept {
        text: document.put_into_text()().expect("a text"),
        prefabs: document.changed_prefabs(),
        called: document.called_since_it_was_saved().to_vec(),
        ..Kept::default()
    };
    let mut again = project.opened();

    let first = plain(&again);

    again.takes_up(&kept).expect("it is taken up");

    assert_eq!(plain(&again), plain(&document));
    assert_eq!(count(&again, "south"), 0);

    goes_back_and_forth(&mut again, &first);
    is_the_same_read_again(&project, &mut again);

    assert!(project.says("gate.toml").contains("[entities.sign]"));
}

#[test]
fn what_is_done_as_one_and_refused_leaves_the_prefab_as_it_was() {
    let project = Project::town("as-one");
    let mut document = project.opened();

    let before = plain(&document);

    let went = document.as_one(|document| {
        project.enters(document, "south", &[Piece::Everything])?;
        project
            .enters(document, "cat", &[Piece::Everything])
            .map(|_| ())
    });

    assert_eq!(went, Err(Unplaced::FromNoPrefab { id: id("cat") }));
    assert_eq!(plain(&document), before);
    assert!(!document.is_unsaved());

    document.put_part(&BTreeSet::from([id("cat")]), "lamp");

    assert!(document.is_unsaved());
}
