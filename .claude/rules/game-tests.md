---
paths:
  - "crates/laurus-script/src/trials.rs"
  - "crates/laurus-script/src/trials/**"
---

# A game's own tests

A project says of itself what has to hold, in the language its game is written in, and `laurus test` plays it and says what did not.

```rhai
let scene = "yard.toml";

fn the_gate_opens() {
    let gate = find("gate");

    stick("move", 0, 1);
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
