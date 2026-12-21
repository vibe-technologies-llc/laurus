---
paths:
  - "crates/laurus-script/**"
  - "crates/laurus-runtime/**"
  - "scenes/**"
---

# Scripts

`laurus-script` is the seam: a script is text an entity carries by its part `script`, run by rhai
behind types of the crate's own (`Said`, `Verb`, `Hook`). No rhai type is in its API but as the
`source` of an `Error`, so another language fills the same seam. `laurus scripting` prints what a
script is called with, what it can call and every part's fields, from the code itself.

```rhai
let opens_by = 1.2;
let is_open = false;

fn begins() { asks("open", "KeyE"); }

fn each_frame(seconds) {
    if pressed("open") && player() != () { is_open = !is_open; }

    me.place.bearing = if is_open { 90.0 } else { 0.0 };
}
```

- **What a script is called with is a `Hook`**: `begins` once, `comes_back` in its place when a saved game is
  loaded (its variables are already what they were), `each_frame` and `each_step` with the
  seconds, `touches` and `lets_go` with the other entity, `told` with what `tell` or `after` said, `joins` and `leaves` with a
  player's number. A
  hook written to take another number of things is an error, never silence, since rhai finds a
  function by its name and its arity.
- **What is declared at the top with `let` is what the script keeps**, for each entity its own, from
  call to call. The scene says otherwise beside `file` (`script = { file = "door.rhai", opens_by =
  2.0 }`), and what it says of a variable there is not, or of another kind, is said in the log. rhai
  shows those variables to hooks alone: another function is given what it needs, or is called
  on `me` and reads `this`.
- **A part can follow one of them**: `follows` shows a variable in a bar, a picture or the words beside them without a line
  of the script, read by the engine and never written, and counts up to it where it says so (`interface.md`, *What a part
  follows*).
- **A part of the interface is eased by a verb on its handle**: `fade(entity, opacity, seconds, curve)`,
  `slide(entity, across, down, seconds, curve)`, `grow(entity, times, seconds, curve)` and `shake(entity, by, seconds, curve)`,
  so `me.fade(0.0, 0.5, "out")`. They are the `VERBS` of `eased.rs` in `laurus-runtime`. The curve is one of `linear`, `in`,
  `out` and `in-out`, and another is a `Refusal` a script can `catch`; numbers past what makes sense are held to it. They
  start from where the part stands and run on the clock, so they are played again the same (`interface.md`, *What eases*).
- **`me` is the entity, and an entity is a handle.** `id`, `name`, `parent` and `children` are
  read of it, and every part the `Registry` knows by its name: `me.lamp` is the part or `()`,
  `me.lamp.lumens = 3` sets a field with the same refusals a scene file meets, `me.lamp = #{ ... }`
  puts one there, `me.lamp = other.lamp` copies it and `me.lamp = ()` takes it away. A part
  declared by `part!` needs nothing more to be reached. What a call returns cannot be
  assigned into in rhai: `let door = find("door"); door.place = ...`.
- **`scene()` is the handle of the scene as a whole**, even if it has no parts yet. For example,
  `let weather = scene(); weather.wind = #{ speed: 8.0 };` sets the wind everywhere. The scene
  cannot be removed, given a name or made either end of a parent relationship.
- **A verb is a `Verb`**: a name, what it takes and a function over the world. The engine's own are
  `VERBS` of `laurus-script` and of `laurus-runtime`, beside what they act on (`clips` and `lasts` in
  `motion.rs`); a plugin adds its own through `Game::verbs`.
  What is given is checked against `Takes` before the function sees it, and what a verb will not do
  is a `Refusal`, which a script can `catch`.
- **`find` looks beside the one who asks first**: from `gate/flame`, `find("hook")` is `gate/hook` if
  there is one, then outward to the scene's own
  (`what_is_inside_something_placed_finds_what_stands_beside_it_first`), so a script in a prefab
  works wherever it is placed.
- **The world is the script's while it runs.** It is moved into the `Host` for a batch of calls
  (`change_places`) and back out, so a script sees at once what it and the ones before it did.
  Scripts run one after another, in the order of their entities, right after the engine's and the
  plugins' own systems of `Think` and `Decide`, and after `Answer`. At the top of a file nothing is
  played and every verb is refused.
- **What is played again goes the same way**: chance comes from `Dice`, from one seed, and time from
  the `Clock`.

## What a script may take

A script is data, and none may hang or fill the engine
(`a_script_is_stopped_from_taking_all_there_is`): 200 000 operations a call, about five
milliseconds; calls and expressions so deep, text, lists and tables so large; a list of at most 2000,
since rhai walks nested ones by recursion and 10 000 overran a thread's stack; entities made, looked
at and told of in a call (`Allowance`), and what waits to be heard; 256 kB kept between calls, map
keys and nesting counted, which rhai does not count.

**One that goes wrong is switched off until its file is written again**, the rest go on, and what
was wrong is logged and put in `Faults` with the file, the line and the hook. rhai says no line for a
budget that ran out.

## Files

`ScriptFiles` (`laurus-runtime`) finds a script as a model is found, beside the scene or among the
sources and never outside them, when an entity first names it, and follows it as any file is (`scene.md`).
**A script written again goes on with what it had come to**
(`a_script_written_again_goes_on_with_what_it_had_come_to`): a variable that had moved from its old
first value keeps the new one where the kind still fits, one that had not takes the new first
value, and `begins` is not called again. One that is no script leaves the old one running. A scene
whose script is missing or makes no sense still opens, and says so.

**`use "helps.rhai";` takes the functions of another file** (`laurus-script/src/running.rs`), found by the same
rules, wherever in the file it stands:

- Only functions are shared. What the other declares at its top and its hooks stay its own, so a file can be a
  script and be used by others.
- They become the script's own, flat and without a prefix; where two have one name and arity, the script's own
  wins, then the one named first. Files used by used ones come too, each once, so two may use each other; no
  more than `MOST_TAKEN`.
- A script whose used file is not here yet waits for it, and one that is written again puts together anew
  every script that uses it. What goes wrong inside is said of the file it is written in.
- rhai's own modules stay off: they carry a namespace of their own into every call. An exported game packs what its scripts use (`files_used_by`) and every file their text quotes (`files_named_by`, `scene.md`).

**A key is asked for by what it does**: the project names it (`scene.md`), or
`asks("open", "KeyE, PadWest")` adds an action, with any of
the keys and buttons named, to the context
`scripted`, which the person's bindings rebind like any other though they were read before the script
ran (`a_key_a_script_asks_for_is_the_one_this_person_bound_it_to`).

- `laurus bindings [scene]` starts a headless scenario and prints what is bound after the opening frame,
  including requests made by the scene's scripts and their shared functions. An action added later in
  play will only appear then. No personal bindings or saves are loaded.
- With two texts of keys it is an axis, less and then more; with four a way to go: left, right, back, forward. `Pointer` or
  `Wheel` alone is how far that was pushed or turned. `toward` answers a way or a push, `along` an axis or the wheel.
- `hold_pointer(true)` asks for relative movement beyond the window edge. The script that took
  the pointer can release it with `hold_pointer(false)`. Its request ends if it stops, faults or
  is replaced by another file. Focus loss, the interface, settings and the editor take precedence.
  The walk and the player's own view can still hold it independently.
- An action asked for again as another kind is the new one, and a person's binding of the old kind is passed over.
- What was asked is what is taped and saved, whatever its kind
  (`a_script_asks_for_an_axis_a_way_and_the_pointer_and_its_tape_plays_the_same`).

The walk on foot sits above
it, so a key the walk uses is not heard by a script meanwhile.

**Several play once a script calls `asks_for_players(most)`**, `most` from 1 to 8 (`platform.md`, *Players*).

- `held`, `pressed`, `released`, `toward` and `along` take a player's number last, `pressed("hop", 2)`, and without one mean
  everybody at this screen together, as in a game for one. A number there may be and nobody has asks for nothing; any other is refused
  (`more_players_than_there_may_be_are_refused_and_so_is_one_that_is_no_number_of_one`).
- `players()` is the list of who is there, the first always, and `has_lost_a_pad(player)` holds from when one is unplugged until they have one again.
- **The hooks `joins(player)` and `leaves(player)`** are called of every script that has them (`players_come_and_go`), before `told`, and never of the first
  player. In another scene, started over or loaded, whoever still plays is said to join again, so things are made for them in `joins` alone
  (`who_plays_is_told_again_to_the_next_game_and_to_one_that_asks_for_nobody_never`).
- One who joined over the network is a player of the host's game under the number it gave them, read and hooked as
  a pad at its screen is, so a script for several at one screen plays over the network unchanged; the numberless
  verbs are who is at this screen alone (`net.md`, *Who joined plays*).
- `send_away(player)` lets one go. That and `asks_for_players` show in `players()` from the next frame on.
- A plugin calls `ask_for_players` and `send_away` of `Bound`'s controls and reads `asked.0.of(player)`
  (`a_plugin_asks_for_several_and_reads_each_of_them`).

**`rumble(low, high, seconds)` shakes the pad that is played with**, the slow motor and the quick one from 0 to 1, and `rumble(low, high,
seconds, player)` that player's alone; a plugin calls `feels` or `is_felt_by` of `Rumbling`. Several at once are the strongest of each motor, so one asked for every frame adds up to
nothing more. It ends with the game's pause, when the window loses the keyboard, in the settings and with the scene, and is not
taken up again. The world only holds it (`felt_in`, `felt_by_one`); `Session` tells the pads of what changes.

**A walker is led by `walk`, `leap` and its part** (`me.walker.crouches = true`), and `doing` answers `on foot`, `in the air`,
`climbing` or `swimming` (`physics.md`).
