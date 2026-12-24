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

A project says in its game's language what must hold, and `laurus test` plays it.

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

## What is played

- `Rehearsal` runs each as `Playing`, a `Scenario` with no device (`scene.md`, *Headless scenarios*).
- Tests are under `tests/` (`TESTED_IN`, or `tests` in `project.toml`); they and tapes are never packed or cooked.
- Each case begins its scene anew; a scene needing a device fails its cases.
- **Nothing of the person's is read or written**: saves go to a scratch folder (`Scratch`), no personal bindings, the
  project's language. Only the cooked library is shared.
- Scene changes, saves and leaving are granted as in a window (`grants`); after leaving, time stops (`has_left`).
- **A fault of the game fails the case**, though a window would go on.

## Time

- Game time in whole steps, one a frame (`AHEAD_OF_THE_FIRST_STEP`), so a case repeats exactly.
- Turning goes by frames, so it is alike across rates only to rounding.
- At most `LONGEST_CASE` of game time.

## Tapes

- **A tape is actions by step, not keys** (`Tape`), writable by hand (`scenes/parkour/tests/roofs.tape`); pointer, wheel and the
  pad's turning are `pushes`.
- `plays` runs one through; `begin_tape` returns at once, waits cut at its moments.
- `--tape <file>` records from a window (`Deck`), ending where the first scene is left.
- `laurus film --tape` draws one as a film (`filming.md`).
- Not on a tape: pointer positions, typed text, other players, window and maker actions. `MOST_STEPS_OF_A_TAPE`.

## What a failure says

`laurus test [project] [name]`: a line a case, with why it fell (`Fell`). An unreadable test fails and the rest run.
The gate plays `scenes/parkour` (`what_the_sample_claims_of_itself_holds`).
