use laurus_runtime::{Intent, Mind, Turn};
use laurus_scene::{Id, Part, Scene};

use super::{
    Chart, Whose, begins_with, changes_a_mind, changes_a_turn, deletes_a_state, draws_a_turn,
    makes_a_mind, makes_a_state, moves_a_state, renames_a_state, sets_a_condition, whose,
};
use crate::{
    document::{Document, Hand},
    graphing::{Misnamed, tests::Scratch},
};

const GUARD: &str = "laurus = \"scene\"
version = 1

[entities.guard]
walker = {}
mind = { state = \"chases\", watches = \"thief\" }

[entities.guard-watches]
parent = \"guard\"
intent = { name = \"watches\", begins = true }

[entities.guard-chases]
parent = \"guard\"
intent = { name = \"chases\", does = \"follow\" }

[entities.guard-returns]
parent = \"guard\"
intent = { name = \"returns\", does = \"go\", then = \"watches\" }

[entities.guard-spots]
parent = \"guard\"
turn = { to = \"chases\", when = \"sees\" }

[entities.guard-loses]
parent = \"guard\"
turn = { from = \"chases\", to = \"returns\", when = \"unseen > 1.5\" }

[entities.thief]
walker = {}
";

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn chart(document: &Document) -> Chart {
    Chart::of(document, &id("guard"))
}

fn part<T: Part>(document: &Document, of: &str) -> T {
    document.scene().entities[&id(of)]
        .part::<T>()
        .expect("a part")
}

fn undone_and_done_again(document: &mut Document, before: &Scene) {
    let after = document.scene().clone();

    document.undo();

    assert_eq!(document.scene(), before);

    document.redo();

    assert_eq!(document.scene(), &after);

    document.undo();
}

#[test]
fn each_edit_of_a_mind_is_one_deed_that_undo_takes_back_and_redo_does_again() {
    let scratch = Scratch::new("minding");
    let mut document = scratch.opened(GUARD);

    let before = document.scene().clone();
    let now = chart(&document);

    let made = makes_a_state(&mut document, &now, [40.4, 80.0]).expect("a state");

    assert_eq!(made, id("guard-state"));
    assert_eq!(part::<Intent>(&document, "guard-state").x, Some(40.0));

    undone_and_done_again(&mut document, &before);

    let drawn = draws_a_turn(&mut document, &now, "watches", "returns").expect("a turn");
    let turn = part::<Turn>(&document, drawn.as_str());

    assert_eq!(drawn, id("guard-watches-to-returns"));
    assert_eq!(
        (turn.from.as_str(), turn.to.as_str()),
        ("watches", "returns")
    );
    assert_eq!(turn.when, "done");

    undone_and_done_again(&mut document, &before);

    moves_a_state(&mut document, &id("guard-watches"), [10.0, 20.0], Hand(1));

    assert_eq!(part::<Intent>(&document, "guard-watches").y, Some(20.0));

    undone_and_done_again(&mut document, &before);

    begins_with(&mut document, &now, &id("guard-returns"));

    assert!(part::<Intent>(&document, "guard-returns").begins);
    assert!(!part::<Intent>(&document, "guard-watches").begins);

    undone_and_done_again(&mut document, &before);

    changes_a_turn(&mut document, &id("guard-spots"), Hand(2), |turn| {
        turn.rank = 3;
    });

    assert_eq!(part::<Turn>(&document, "guard-spots").rank, 3);

    undone_and_done_again(&mut document, &before);

    changes_a_mind(&mut document, &id("guard"), Hand(3), |mind| {
        mind.watches_all = "thieves".to_owned();
    });

    assert_eq!(part::<Mind>(&document, "guard").watches_all, "thieves");

    undone_and_done_again(&mut document, &before);
}

#[test]
fn a_state_renamed_is_followed_by_its_turns_by_what_goes_on_to_it_and_by_the_mind_in_it() {
    let scratch = Scratch::new("minding-renamed");
    let mut document = scratch.opened(GUARD);

    let before = document.scene().clone();
    let now = chart(&document);

    renames_a_state(&mut document, &now, &id("guard-chases"), "hunts", Hand(1)).expect("renamed");

    assert_eq!(part::<Intent>(&document, "guard-chases").name, "hunts");
    assert_eq!(part::<Turn>(&document, "guard-spots").to, "hunts");
    assert_eq!(part::<Turn>(&document, "guard-loses").from, "hunts");
    assert_eq!(part::<Mind>(&document, "guard").state, "hunts");

    undone_and_done_again(&mut document, &before);

    renames_a_state(&mut document, &now, &id("guard-watches"), "looks", Hand(2)).expect("renamed");

    assert_eq!(part::<Intent>(&document, "guard-returns").then, "looks");

    undone_and_done_again(&mut document, &before);

    assert_eq!(
        renames_a_state(&mut document, &now, &id("guard-watches"), "chases", Hand(3)),
        Err(Misnamed::Taken)
    );
    assert_eq!(
        renames_a_state(&mut document, &now, &id("guard-watches"), " ", Hand(3)),
        Err(Misnamed::Nothing)
    );
    assert_eq!(document.scene(), &before);
}

#[test]
fn a_state_deleted_takes_its_turns_with_it_and_nothing_goes_on_to_it() {
    let scratch = Scratch::new("minding-deleted");
    let mut document = scratch.opened(GUARD);

    let before = document.scene().clone();
    let now = chart(&document);

    deletes_a_state(&mut document, &now, &id("guard-chases"));

    let left = chart(&document);

    assert_eq!(left.intents.len(), 2);
    assert!(left.turns.is_empty());

    undone_and_done_again(&mut document, &before);

    deletes_a_state(&mut document, &now, &id("guard-watches"));

    assert_eq!(part::<Intent>(&document, "guard-returns").then, "");
    assert_eq!(chart(&document).turns.len(), 2);

    undone_and_done_again(&mut document, &before);
}

#[test]
fn a_condition_that_cannot_be_read_is_not_written_and_one_that_can_is_written_as_it_reads() {
    let scratch = Scratch::new("minding-condition");
    let mut document = scratch.opened(GUARD);

    let before = document.scene().clone();
    let loses = id("guard-loses");

    assert!(sets_a_condition(&mut document, &loses, "unseen >", Hand(1)).is_err());
    assert_eq!(document.scene(), &before);

    sets_a_condition(
        &mut document,
        &loses,
        "unseen  >  3 and  not hears",
        Hand(1),
    )
    .expect("read");

    assert_eq!(
        part::<Turn>(&document, "guard-loses").when,
        "unseen > 3 and not hears"
    );

    undone_and_done_again(&mut document, &before);
}

#[test]
fn a_walker_without_a_mind_is_given_one_with_the_state_it_begins_in_as_one_deed() {
    let scratch = Scratch::new("minding-made");
    let mut document = scratch.opened(GUARD);

    let before = document.scene().clone();
    let thief = id("thief");

    assert_eq!(
        whose(&document, Some(&thief)),
        Some(Whose::Walks(thief.clone()))
    );

    let first = makes_a_mind(&mut document, &thief).expect("a mind");

    assert_eq!(
        whose(&document, Some(&first)),
        Some(Whose::Minded(thief.clone()))
    );
    assert_eq!(whose(&document, Some(&thief)), Some(Whose::Minded(thief)));
    assert!(part::<Intent>(&document, first.as_str()).begins);

    undone_and_done_again(&mut document, &before);
}
