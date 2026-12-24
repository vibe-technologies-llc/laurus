---
paths:
  - "crates/laurus-script/src/trials.rs"
  - "crates/laurus-script/src/trials/**"
  - "crates/laurus-runtime/src/rehearsal.rs"
  - "crates/laurus-runtime/src/rehearsal/**"
  - "crates/laurus-runtime/tests/rehearsing.rs"
  - "crates/laurus/src/tested.rs"
  - "scenes/parkour/tests/**"
---

# A game's own tests

A project says of itself what has to hold, in the language its game is written in, and `laurus test` plays it and says what did not.

```rhai
let scene = "yard.toml";

fn the_gate_opens() {
    let gate = find("gate");

    stick("walk", 0, 1);
    wait_until(gate.place.bearing > 80.0, 6.0);
    claim_near(gate.place.at, vec(0, 0, -6), 0.01);
}
```

## What a test is written in

- **A test is a script, and a function of it that takes nothing is a case.** What helps the cases is `private` or takes something, or is in a file they
  `use` (`what_takes_nothing_and_is_not_private_is_a_case_in_the_order_it_is_written`). `let scene = "…"` at the top says what all of them play.
- **A case leads the game, and not the other way round** (`Trials::tries`): no hook calls it. It runs from its first line to its last, and a verb that lets
  time pass runs the game meanwhile and comes back. So a test reads from top to bottom, with no state kept between calls of anything, and the same verbs, handles
  and parts are at hand as in the game's own scripts. `me` is the scene.
- **The seam is `Plays`**: what a case is played by gives its world, passes time and holds actions. The script crate knows no game; `VERBS_OF_TESTS`
  are what a case has beyond a script's verbs, and each goes to it.
- **`wait_until` is a syntax and not a function**, since what it is given has to be worked out anew after every frame: rhai is built without closures, and a function
  written there would not see the case's own variables. It is a word of a test's engine alone
  (`a_wait_ends_as_soon_as_what_it_waits_for_is_so_and_fails_where_it_never_is`).
- **They are described with the rest** (`scripting.of_tests`, a heading of its own in the reference, and a line in the definitions), and every engine of a game
  knows their names to refuse them with a word
  (`a_script_of_the_game_that_asks_for_what_is_a_tests_alone_is_refused_with_a_word`). A game's own function of the same name stays its own.
- **A claim that does not hold ends its case and no other**, and is told by the file and the line it stands on, a helper's included, with the line as it is written,
  both values as the editor's slate shows them, and the moment (`Missed`). The first one counts, even where the test catches it.
- **A case has a budget of operations** (`MOST_OPERATIONS_OF_A_CASE`), the same for one that waits and one that turns in a loop, and may do as much in the world between two waits as
  a hook does in a call (`a_case_that_never_ends_is_ended_by_its_budget_whether_time_passes_in_it_or_not`).
- **A function that takes nothing is no case where the game has a hook of its name**: rhai hears it as a hook of another shape, and the file is refused with a word.

## What is played

`Rehearsal` finds the tests of a project and plays each case as `Playing`, a `Scenario` with no device (`scene.md`, *Headless scenarios*), one after another.

- **Tests are the scripts under `tests/`** (`TESTED_IN`), or under the folder `project.toml` names as `tests`. One that another `use`s helps it and is none itself. Neither they nor their
  tapes are packed or cooked, but what else lies there is, since a scene may name it (`tests_and_their_tapes_are_never_packed_and_what_else_lies_beside_them_is`).
- **Each case begins its scene anew**, and what is solid stands before the first step. A scene that cannot run without a device fails its cases with the reason.
- **Nothing of the person's is read or written**: saves and the record go to a folder of the case's own in a scratch place that is gone afterwards (`Scratch`), bindings are the engine's and the project's, never
  the person's, and the game speaks the language it is made in. The library of cooked files alone is shared, as it changes no result
  (`a_game_goes_from_scene_to_scene_saves_comes_back_and_is_left_and_none_of_it_reaches_the_person`).
- **What a game wishes for is granted as in a window** (`grants`): another scene, beginning anew, saving, loading, leaving. A handle of an entity is found again by its id in the scene
  that came, and what was held is let go. After leaving no more time passes, and a case asks `has_left`.
- **What goes wrong in the game fails the case with its own place**, not the test's: a fault of a script, a model that is not there, a scene to go to that is not
  (`a_fault_of_the_games_own_script_fails_the_case_with_the_place_it_is_at`). In a window the game would say so and go on; a test that did would hold over a broken game.

## Time

- **It is the game's own and passes by whole steps**, never a clock's: `wait` rounds to them. A case is played in frames of a step, a frame begins a hair after its step is due (`AHEAD_OF_THE_FIRST_STEP`) so that each holds exactly one, and
  waits are held to the whole steps they were asked for whatever a frame lasts. So a case comes to the same twice, and at any rate of frames where nothing it does goes by frames
  (`a_test_comes_to_the_same_twice_and_at_any_number_of_frames_a_second`).
- **`wait_until` looks after every frame**, a step where it is played by `laurus test`.
- **Turning goes by frames**, as in a window, so a `push` on the way of a walk ends within the rounding of a turn and not bit by bit the same at another rate.
- **A case plays for ten minutes of the game at most** (`LONGEST_CASE`), refused before a wait that would go over begins.

## Tapes

- **A tape is what was asked of the game, action by action**, and no keys, so it holds whatever is bound to them: a text of moments, each at a step from its beginning, with what is held from then on, let go and
  pushed (`Tape`). It says only what changes, a line a moment, and can be written by hand as `scenes/parkour/tests/roofs.tape` was.
- **`plays` goes through one to its end, `begin_tape` comes back at once** and leaves it running under the case's own waits, which are cut at its moments, so that claims are made on the way
  (`a_tape_of_what_was_played_ends_where_the_play_did`). A second begun ends the first, and at its end everything held is let go.
- **`laurus <scene> --tape <file>` writes one of a game played in a window.** A `Deck` is lent to every game the session makes, and the first that takes a step owns it: a tape ends where the game leaves
  its first scene, since the scene after has another beginning.
- **What is not on one**: where a pointer pointed, text that was typed, other players, and what the window and whoever makes a game have actions for. It holds up to `MOST_STEPS_OF_A_TAPE`.
- **Played back it comes to the same but for the rounding of turning**, for what was pushed over a frame of the display is given to the step it fell in.

## What a failure says

- `laurus test [project] [name]` says a line a case, `holds` or `fails`, its file, its name and how long it played, and below it what the test printed and why it fell (`Fell`): the place, the moment, the line as it
  is written, and what was found and wanted. It fails where one does (`a_projects_tests_are_told_a_line_a_case_and_fail_where_a_claim_does_not_hold`). A name is a file's or a case's; one word that is a
  project's folder is the project.
- A test that cannot be read is told as one that fails, and the others are played.
- `what_the_sample_claims_of_itself_holds` plays those of `scenes/parkour` in the gate.
