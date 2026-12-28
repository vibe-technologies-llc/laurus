---
paths:
  - "crates/laurus-script/src/trials.rs"
  - "crates/laurus-script/src/trials/**"
  - "crates/laurus-runtime/src/rehearsal.rs"
  - "crates/laurus-runtime/src/rehearsal/**"
  - "crates/laurus-runtime/tests/rehearsing.rs"
  - "crates/laurus/src/tested.rs"
  - "crates/laurus-editor/src/testing.rs"
  - "crates/laurus-editor/src/panels/tests.rs"
  - "scenes/parkour/tests/**"
---

# A game's own tests

A project says in its game's language what must hold, and `laurus test`, the editor and an agent play it.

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

- **A function taking nothing that is not `private` is a case**; `let scene` says what all play.
- **A case leads the game**: no hook calls it, verbs that pass time run the game and return. `me` is the scene.
- The seam is `Plays` (`Trials::tries`, `VERBS_OF_TESTS`); the script crate knows no game.
- **`wait_until` is syntax, not a function**: rhai has no closures, and the condition is worked out each frame.
- A game script calling a test verb is refused with a word; its own function of that name stays.
- A failed claim ends its case alone, told with line, values and moment (`Missed`), the first counting even if caught.
- A case has `MOST_OPERATIONS_OF_A_CASE`.
- A nullary function named as a hook refuses the file.
- **A nullary `before_each` is no case**: the test file's own is run ahead of each of its cases, in the same game and
  scope, its time the case's. What fails there is `Fell::BeforeTheCase` and the case is not run. A call of it anywhere
  among the test's texts refuses the file (`Error::CallsBeforeEach`).
- **`pass_over(why)` ends a case, which neither holds nor fails** (`Outcome::PassedOver`), the reason cut as values
  told are. Whichever of it and a failed claim came first counts, though caught. Every place that tells an outcome
  matches `Came` whole.
- **`begin_chance(number)` begins the `Dice` of the case**, of the host, of who joined, of a scene made ready and of
  every scene opened after. What the scene drew as it opened, before the case, stays; a save loaded brings its own.
  It is never refused: all games are in one process, so who joined always follow.

## What is played

- `Rehearsal` runs each as `Playing`, a `Scenario` with no device (`scene.md`, *Headless scenarios*).
- Tests are under `tests/` (`TESTED_IN`, or `tests` in `project.toml`); they and tapes are never packed or cooked.
- Each case begins its scene anew; a scene needing a device fails its cases.
- **Nothing of the person's is read or written**: saves go to a scratch folder (`Scratch`), no personal bindings, the
  project's language. Only the cooked library is shared.
- Scene changes, saves and leaving are granted as in a window (`grants`); after leaving, time stops (`has_left`).
- **A scene made ready is ready in the same frame** (`scene.md`, *The next scene made ready*), so how fast the machine is never
  shows. One that cannot be opened is told to the script and fails no case.
- **A fault of the game fails the case**, though a window would go on.

## Pointer and text

- `click(entity)`, `drag(from, to)`, `point(x, y)`, `wheel(notches)`, `write(text)` and `key(chord)` **go as a person's do**: window
  events through the layout and hearing of the game, a frame each step, so a click binds to what the game binds the button to.
- `click` and `drag` need a button and ask `Interface::place_to_press` for the middle of what is in sight. Refused with why
  (`Unpressable`): not shown, off, held by a panel that keeps to itself, under something else seen there (stricter than a
  pointer, which passes through what is no button), or out of its panel. The place a drag ends at need only be in sight.
- `write` needs a field that has the keys.
- The screen is `let screen = [1920, 1080]` of the test file (`Trials::screen`), that where unsaid. `point` is in the
  interface's lengths.
- **A rehearsal reads the project's fonts and the sizes of its pictures** (`is_measured_without_a_screen`), or what is sized by
  them would lie elsewhere than in a window.

## Several players

- **`joins()` makes one more who joins the scene the case plays**, a game of its own with the test's screen, over the loopback
  (`joins_on_this_machine`, which an agent's `play` uses too), the network said as `--network` takes it and unsaid one that
  loses nothing. It returns once they are told the world, and seated where the game has a place (`asks_for_players`).
  `MOST_JOINED_AT_ONCE` beside the case's own, `MOST_JOINS_IN_A_CASE` in all.
- `as_player(friend) { … }` turns every verb to their game: sticks, presses, clicks, tapes, `find` and parts. **An entity
  belongs to the machine it was found on**, so it is found anew inside. `has_left` stays the host's.
- **Stepped the host first, then who joined in the order they did**, in one process, so a case repeats exactly.
- A fault in a joiner's game fails the case as `Fell::OfAJoiner`, saying whose.
- `leaves(friend)` passes a frame for the word to go. Whoever's game asks to be left leaves too; their other wishes are
  passed over. **Where the host goes to another scene, all who joined are let go**, unlike in a game (`net.md`), and join anew if the case likes.

## Time

- Game time in whole steps, one a frame (`AHEAD_OF_THE_FIRST_STEP`), so a case repeats exactly.
- Turning goes by frames, so it is alike across rates only to rounding.
- At most `LONGEST_CASE` of game time, less where `let longest = seconds` of the file (read as `screen` is,
  `Trials::longest`) or `may_last(seconds)` in the case, or in `before_each`, says so. Neither raises it: more is
  `Error::NoSuchLongest` and `Refusal::NoSuchLongest`. Both count from where the case began.

## Tapes

- **A tape is actions by step, not keys** (`Tape`), writable by hand (`scenes/parkour/tests/roofs.tape`); pointer, wheel and the
  pad's turning are `pushes`.
- **A moment's `does` is what was done on the interface, in order** (`Gesture`): `presses` a button by id, `says` a text,
  `strikes` a named chord, `takes_back`. Gathered where the interface hears (`gestures.rs`), from the pointer, strokes of keys,
  input methods and the on-screen keyboard, and a screen reader's choosing; made again as strokes. A script's `choose` is not,
  as the script runs again.
- **`presses_twice` is the second press of a double one, written in place of its `presses`**, so a double press is `presses`
  then `presses_twice`: it does all a `presses` does and tells `"double"`, by neither clock nor pointer, and two `presses`
  stay two single ones. **`presses_second` is the second button of the mouse over a button**: it tells `"second"` and does
  nothing else. Of a button that is off, hidden or gone neither does anything.
- A story's buttons have no id, so what a pointer or a reader picks of one is `answers = [story, answer]`, with the player's
  number after it where someone who joined gave it, or `goes_on = story` (`Gesture::picks`, taken up by `Picks`).
- **The press `bind` waits for is `binds = "KeyG"`**, the source written as bindings write it (a chord, a pad's button),
  and a listening the person gives up (Escape, F10, Guide, the window losing the focus) is `gives_up_binding = true`. That
  press is heard by nothing else, so without them a replay is told it gave up after its ten seconds. Both end a listening
  by the one path the person's press takes (`ends_a_listening`), in the frame and before its scripts, so `binds` is told
  `bound` or `binding clashes` with the same words and counts as a press of the person. Where nothing listens they do
  nothing. A listening ended by time, by `give_up_binding()` or with its script is on no tape: it ends again by itself.
  A tape says actions by name, so the new key changes nothing else of a replay, and no settings are written.
- **What is typed into a field with `is_secret` is never on a tape**, and neither are the actions of the context `keyboard`,
  which would spell it; the log and `laurus --tape` say so (`Deck::has_left_out_a_secret`).
- A frame with no step (paused) that does something makes a step of the tape, or a menu's presses would pile on one.
- `plays` runs one through; `begin_tape` returns at once, waits cut at its moments.
- `--tape <file>` records from a window (`Deck`), ending where the first scene is left.
- `laurus film --tape` draws one as a film (`filming.md`). An agent's `play` makes one of its hands (`mcp.md`).
- Not on a tape: pointer positions, so neither a slider moved by the pointer nor a press that only closes a list, other
  players, window and maker actions. `MOST_STEPS_OF_A_TAPE`.

## Beside one another

- **Cases are played on threads, each a game of its own**, as many as the machine has and `BYTES_A_CASE_MAY_TAKE` of free
  memory each allows (`threads_the_machine_allows`), or `--threads`. A thread reads the test anew and has a stack of its own.
- **Results are told in the order they are written**, whatever ends first; a case is said to begin when it does.
- **A case says the same alone and beside others**: it has folders of settings and saves of its own, and the library that all
  cook into is written whole, so two that cook one thing do no harm.
- `Stops` is shared, so stopping reaches every case that is played.

## What no case came to

- `laurus test --reached [file.json]`, a box in the Tests pane and `reached` of an agent's `run_tests` count **statement
  places** (`Runs`, which marks of the debugger are found by): a line may run where a statement of a function begins on it.
  What a script does at its top is not counted.
- Counted by the debugger of rhai (`Reach`), so **with it off none is registered and nothing is counted**. Every game of a
  case counts: the scenes gone to, those made ready and who joined.
- `ReachedByTests` is every script of the project outside its tests and tools, and what else was loaded from a pack: lines
  that may run, lines reached, and whether any case loaded it. A file that changed between cases keeps what was first counted.
- It tells of the cases that were run, so one chosen case tells little.
- The Scripts pane puts a quiet dot beside a line not reached, **while the text is what was counted**.

## In the editor

- The **Tests pane** (`testing.rs`, `panels/tests.rs`) lists files and their cases, each not run, running, held or
  fallen with what `Fell` says, a line a row, or passed over with its reason, in a mark of its own. All, the chosen
  file or case are run and stopped.
- **They are listed and played on a thread** through `Rehearsal`, never on the editor's frame, with `Game::default()`.
  They play what is on the disk, and the pane says so while something is unsaved. The list follows the files.
- **Stopping reaches into the case**: `Stops` is asked about before every frame, and what was stopped is not told as
  run. A case that only computes runs out of operations.
- A click on a failure, or Enter on any row, opens the test's text in the Scripts pane at the line.
- **The Scripts pane knows a test by its folder** (`Scripts::scripting_for`): there `VERBS_OF_TESTS` are coloured,
  offered, told and in the reference.
- An agent's `run_tests` plays all, or what a name means to `laurus test` (`mcp.md`).

## What a failure says

`laurus test [project] [name]`: a line a case, with why it fell (`Fell`) or was passed over, the last line counting
those (`all 12 hold, 2 passed over`); they fail no command. An unreadable test fails and the rest run.
`--json` says the same for a program, with what was found and wanted apart (`scene.md`).
The gate plays `scenes/parkour` (`what_the_sample_claims_of_itself_holds_alike_alone_and_beside_one_another`).
