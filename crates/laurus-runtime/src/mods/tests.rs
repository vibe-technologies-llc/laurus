mod played;

use std::{collections::BTreeMap, fs, path::PathBuf};

use laurus_asset::{Pack, Packing};
use laurus_fuzz::Scratch;
use laurus_scene::Release;

use super::{
    Choice, Goes, LeftOut, ModsOfAGame, ModsPlayed, Named, Trying, lays_the_mods_anew,
    lays_the_mods_of,
};
use crate::{game::Game, stage::Folders};

const FIRST: &str = r#"laurus = "scene"
version = 1

[entities.lamp]
place.at = [0.0, 2.0, 0.0]
lamp = { lumens = 40.0, kelvin = 2000.0 }

[entities.chest]
place.at = [1.0, 0.0, 0.0]
"#;

pub(crate) struct Played(Scratch);

fn project(says: &str) -> String {
    format!("laurus = \"project\"\nversion = 1\nname = \"Walk\"\nopens = \"first.toml\"\n{says}")
}

fn said_of(name: &str, release: &str, of_the_mod: &str) -> String {
    format!(
        "laurus = \"pack\"\nversion = 1\nname = \"{name}\"\nrelease = \"{release}\"\nby = \"Someone\"\n\n[mod]\ngame = \"Walk\"\n{of_the_mod}"
    )
}

fn changes(text: &str) -> String {
    format!("laurus = \"changes\"\nversion = 1\n{text}")
}

impl Played {
    fn of(project: &str, files: &[(&str, &str)]) -> Self {
        let played = Self(Scratch::made());
        let files: BTreeMap<&str, &str> = [("project.toml", project), ("first.toml", FIRST)]
            .into_iter()
            .chain(files.iter().copied())
            .collect();
        let files: Vec<(&str, &str)> = files.into_iter().collect();

        played.packs("walk/game.laurus", &files);

        played
    }

    pub(crate) fn with_mods() -> Self {
        Self::of(&project("release = \"1.5\"\ntakes_mods = true\n"), &[])
    }

    fn packs(&self, pack: &str, files: &[(&str, &str)]) {
        let loose = self.0.path("loose").join(pack);

        let packed: Vec<Packing> = files
            .iter()
            .enumerate()
            .map(|(at, (name, text))| {
                let from = loose.join(at.to_string());

                fs::create_dir_all(&loose).expect("a folder");
                fs::write(&from, text).expect("a file");

                Packing {
                    name: (*name).to_owned(),
                    from,
                }
            })
            .collect();

        Pack::written(&self.0.path(pack), &packed).expect("a pack");
    }

    pub(crate) fn adds(&self, name: &str, of_the_mod: &str, files: &[(&str, &str)]) {
        self.adds_a_release((name, "1.0"), of_the_mod, files);
    }

    fn adds_a_release(
        &self,
        (name, release): (&str, &str),
        of_the_mod: &str,
        files: &[(&str, &str)],
    ) {
        let said = said_of(name, release, of_the_mod);
        let files: Vec<(&str, &str)> = [("pack.toml", said.as_str())]
            .into_iter()
            .chain(files.iter().copied())
            .collect();

        self.packs(
            &format!("walk/added/{}.laurus", name.replace(' ', "-")),
            &files,
        );
    }

    fn folders(&self) -> Folders {
        Folders {
            sources: self.0.path("sources"),
            library: self.0.path("library"),
            settings: self.0.path("settings"),
            saves: self.0.path("person/saves"),
            upscalers: self.0.path("upscalers"),
            packs: self.0.path("packs"),
        }
    }

    fn game(&self) -> PathBuf {
        self.0.path("walk/game.laurus")
    }

    fn scene(&self) -> PathBuf {
        self.game().join("first.toml")
    }

    pub(crate) fn mods(&self) -> ModsOfAGame {
        ModsOfAGame::around(&self.scene(), &self.folders()).expect("a game that takes mods")
    }

    fn turns(&self, name: &str) {
        let mut mods = self.mods();

        let row = mods
            .rows()
            .iter()
            .position(|row| row.found.named.name == name)
            .expect("a mod of that name");

        mods.turns(row);
    }

    pub(crate) fn turns_on_all(&self) {
        for row in self.mods().rows() {
            if !row.is_on {
                self.turns(&row.found.named.name);
            }
        }
    }

    fn begins(&self) -> (Trying, ModsPlayed) {
        let trying = lays_the_mods_of(&self.scene(), &self.folders(), || {
            Ok(Game::default().registry().clone())
        })
        .expect("the mods, laid");

        (
            trying,
            ModsPlayed::over(&self.game()).expect("what is played"),
        )
    }

    pub(crate) fn begins_well(&self) -> ModsPlayed {
        let (mut trying, played) = self.begins();

        trying.went_well();

        played
    }

    fn told(&self) -> Vec<(String, bool, Option<LeftOut>)> {
        self.mods()
            .rows()
            .iter()
            .map(|row| {
                (
                    row.found.named.name.clone(),
                    row.is_on,
                    row.left_out.clone(),
                )
            })
            .collect()
    }

    fn left_out(&self) -> Vec<Option<LeftOut>> {
        self.told().into_iter().map(|(_, _, why)| why).collect()
    }
}

fn names(played: &ModsPlayed) -> Vec<&str> {
    played.named().map(|named| named.name.as_str()).collect()
}

fn lacks(needs: &str) -> LeftOut {
    LeftOut::Lacks {
        needs: needs.to_owned(),
    }
}

#[test]
fn a_new_mod_is_off_until_it_is_turned_on_and_the_order_is_kept() {
    let played = Played::with_mods();

    played.adds("Camp", "", &[]);
    played.adds("Gates", "", &[]);

    let off = |name: &str| (name.to_owned(), false, None);

    assert_eq!(played.told(), [off("Camp"), off("Gates")]);
    assert!(names(&played.begins_well()).is_empty());

    played.turns_on_all();

    assert_eq!(names(&played.begins_well()), ["Camp", "Gates"]);

    assert_eq!(played.mods().goes(0, Goes::Later), 1);
    assert_eq!(played.mods().goes(0, Goes::Earlier), 0);
    assert_eq!(played.mods().goes(1, Goes::Later), 1);
    assert_eq!(names(&played.begins_well()), ["Gates", "Camp"]);

    played.adds("Another", "", &[]);

    assert_eq!(names(&played.begins_well()), ["Gates", "Camp"]);
    assert_eq!(played.told()[2], off("Another"));
}

#[test]
fn what_is_chosen_is_not_as_played_until_the_mods_are_laid_anew() {
    let played = Played::with_mods();

    played.adds("Camp", "", &[]);

    let before = played.begins_well();

    assert!(played.mods().are_as_played(&before));

    played.turns("Camp");

    assert!(!played.mods().are_as_played(&before));
    assert!(names(&ModsPlayed::over(&played.game()).expect("what is played")).is_empty());

    lays_the_mods_anew(&played.scene(), &played.folders(), || {
        Ok(Game::default().registry().clone())
    })
    .expect("the mods, laid")
    .went_well();

    let after = ModsPlayed::over(&played.game()).expect("what is played");

    assert_eq!(names(&after), ["Camp"]);
    assert!(played.mods().are_as_played(&after));
}

#[test]
fn a_mod_without_what_it_needs_is_left_out_and_so_is_one_that_needs_it() {
    let played = Played::with_mods();

    played.adds("Camp", "needs = [\"Fire kit\"]\n", &[]);
    played.adds("Songs", "needs = [\"Camp\"]\n", &[]);
    played.turns_on_all();

    assert_eq!(
        played.left_out(),
        [Some(lacks("Fire kit")), Some(lacks("Camp"))]
    );
    assert!(names(&played.begins_well()).is_empty());

    played.adds("Fire kit", "", &[]);

    assert_eq!(
        played.left_out(),
        [Some(lacks("Fire kit")), Some(lacks("Camp")), None]
    );

    played.turns("Fire kit");

    assert_eq!(played.left_out(), [None, None, None]);
    assert_eq!(names(&played.begins_well()), ["Camp", "Songs", "Fire kit"]);
}

#[test]
fn the_later_of_two_at_odds_is_left_out_whichever_of_them_says_so() {
    let played = Played::with_mods();

    played.adds("Bright", "cannot_be_with = [\"Dark\"]\n", &[]);
    played.adds("Dark", "", &[]);
    played.turns_on_all();

    let cannot_be_with = |other: &str| {
        Some(LeftOut::CannotBeWith {
            other: other.to_owned(),
        })
    };

    assert_eq!(played.left_out(), [None, cannot_be_with("Bright")]);

    played.mods().goes(0, Goes::Later);

    assert_eq!(played.told()[0].0, "Dark");
    assert_eq!(played.left_out(), [None, cannot_be_with("Dark")]);
}

#[test]
fn a_mod_for_other_releases_or_another_game_is_left_out() {
    let played = Played::with_mods();

    played.adds("A", "from_release = \"1.5\"\nto_release = \"1\"\n", &[]);
    played.adds("B", "from_release = \"1.6\"\n", &[]);
    played.adds("C", "to_release = \"1.4\"\n", &[]);
    played.packs(
        "walk/added/D.laurus",
        &[(
            "pack.toml",
            "laurus = \"pack\"\nversion = 1\nname = \"D\"\n[mod]\ngame = \"Run\"\n",
        )],
    );

    let release = |text: &str| Release::read(text);

    assert_eq!(
        played.left_out(),
        [
            None,
            Some(LeftOut::ForOtherReleases {
                lowest: release("1.6"),
                highest: None
            }),
            Some(LeftOut::ForOtherReleases {
                lowest: None,
                highest: release("1.4")
            }),
            Some(LeftOut::ForAnotherGame {
                game: "Run".to_owned()
            }),
        ]
    );

    let with_no_release = Played::of(&project("takes_mods = true\n"), &[]);

    with_no_release.adds("B", "from_release = \"1.6\"\n", &[]);

    assert_eq!(with_no_release.left_out(), [None]);
}

#[test]
fn a_mod_turned_on_as_another_release_is_off_until_it_is_turned_on_again() {
    let played = Played::with_mods();

    played.adds("Camp", "", &[]);
    played.turns("Camp");
    played.adds_a_release(("Camp", "2.0"), "", &[]);

    assert_eq!(
        played.told(),
        [(
            "Camp".to_owned(),
            false,
            Some(LeftOut::TurnedOnAs {
                release: "1.0".to_owned()
            })
        )]
    );
    assert!(names(&played.begins_well()).is_empty());

    played.turns("Camp");

    assert_eq!(names(&played.begins_well()), ["Camp"]);
}

#[test]
fn a_mod_that_cannot_be_read_is_told_and_no_other_suffers_for_it() {
    let played = Played::with_mods();

    played.adds("Camp", "", &[]);
    fs::write(played.0.path("walk/added/broken.laurus"), "no pack").expect("a file");
    played.packs(
        "walk/added/garbled.laurus",
        &[("pack.toml", "laurus = \"pack\"\n[mod")],
    );
    played.turns_on_all();

    assert_eq!(
        played.left_out(),
        [Some(LeftOut::Unreadable), None, Some(LeftOut::Unreadable)]
    );
    assert_eq!(names(&played.begins_well()), ["Camp"]);
}

#[test]
fn mods_of_a_folder_of_the_person_are_found_beside_their_saves() {
    let played = Played::with_mods();
    let own = played.folders().mods_of("Walk");
    let said = said_of("Camp", "1.0", "");

    assert!(own.starts_with(played.0.path("person")));

    fs::create_dir_all(&own).expect("a folder");
    played.packs("camp.laurus", &[("pack.toml", &said)]);
    fs::rename(played.0.path("camp.laurus"), own.join("camp.laurus")).expect("a mod");

    assert_eq!(played.told(), [("Camp".to_owned(), false, None)]);
}

#[test]
fn a_game_that_did_not_open_with_its_mods_is_played_without_them_until_one_is_chosen() {
    let played = Played::with_mods();

    played.adds("Camp", "", &[]);
    played.adds("Gates", "", &[]);
    played.turns_on_all();

    let (_did_not_open, with) = played.begins();

    assert_eq!(names(&with), ["Camp", "Gates"]);

    let failed = Some(LeftOut::KeptTheGameFromOpening);
    let without = played.begins_well();

    assert!(names(&without).is_empty());
    assert_eq!(without.left_out().len(), 2);
    assert!(played.mods().has_failed());
    assert_eq!(played.left_out(), [failed.clone(), failed]);
    assert!(names(&played.begins_well()).is_empty());

    played.turns("Gates");

    assert!(!played.mods().has_failed());
    assert_eq!(names(&played.begins_well()), ["Camp"]);
    assert_eq!(names(&played.begins_well()), ["Camp"]);
}

#[test]
fn a_choice_that_cannot_be_read_plays_no_mod_and_is_not_written_over() {
    let played = Played::with_mods();

    played.adds("Camp", "", &[]);
    played.turns("Camp");

    let kept = played
        .mods()
        .choice
        .is_kept_where()
        .expect("a file")
        .to_owned();

    for broken in ["laurus = \"mods\"\nversion = 99\n", "mods = 3", "\u{0}"] {
        fs::write(&kept, broken).expect("a file");
        played.turns("Camp");

        assert!(names(&played.begins_well()).is_empty(), "{broken}");
        assert_eq!(fs::read_to_string(&kept).ok().as_deref(), Some(broken));
    }
}

#[test]
fn what_a_later_release_keeps_of_the_choice_is_written_back() {
    let choice = Choice::understood(
        "laurus = \"mods\"\nversion = 1\nlater = 3\n\n[[mods]]\nname = \"Camp\"\nrelease = \"1\"\nis_on = true\n",
    )
    .expect("a choice");
    let again = Choice::understood(&choice.written()).expect("a choice");

    assert_eq!(again, choice);
    assert!(choice.written().contains("later = 3"));
    assert!(choice.order[0].is_on);
}

#[test]
fn a_save_made_with_other_mods_says_which_are_missing_and_which_are_new() {
    let named = |name: &str| Named::said(name, "1.0").expect("a name");
    let played = Played::with_mods();

    played.adds("Camp", "", &[]);
    played.turns("Camp");

    let now = played.begins_well();
    let others = now.others_than(&[named("Gates")]).expect("others");

    assert_eq!(others.missing, [named("Gates")]);
    assert_eq!(others.new, [named("Camp")]);
    assert_eq!(now.others_than(&[named("Camp")]), None);
}
