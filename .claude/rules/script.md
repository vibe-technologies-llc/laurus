---
paths:
  - "crates/laurus-script/**"
  - "crates/laurus-runtime/**"
  - "scenes/**"
---

# Scripts

`laurus-script` is the seam: a script is text an entity carries by its part `script`, run by rhai behind the crate's own types
(`Said`, `Verb`, `Hook`). No rhai type is in its API but as an `Error`'s `source`, so another language fills the same seam.

```rhai
let opens_by = 1.2;
fn begins() { asks("open", "KeyE"); }
fn each_frame(seconds) { if pressed("open") { me.place.bearing = opens_by; } }
```

- **A script is called by a `Hook`** (`begins`, `comes_back` instead of it after a load, `each_frame`, `each_step`, `leads`,
  `touches`, `lets_go`, `told`, `joins`, `leaves`, `ends`, `turns_to`, `comes_to`, `beats`, `picks_up`, `puts_back`, `stands_on`,
  `sets_down`, `would_take`, `finishes`; `laurus scripting` prints them). `would_take` is asked of the nearest script that has it (`script_is_asked`); the
  others are called on all (`scripts_answer_each`). A hook with the wrong arity is an error, not silence, as rhai finds by name
  and arity.
- **`told` is written `(what, with_it)` or `(what, with_it, how)`** (`Hook::shapes`), `how` being `()` but for a button
  pressed twice or by the second button of the mouse (`interface.md`, *Buttons*).
- **`touches` is written `(other)` or `(other, blow)`** (`Hook::shapes`); with both, the fuller alone is called. `blow` is a table of
  `at`, `made_of` (what `other` sounds like there), `facing` (out of `other` toward `me`), `speed` and `push`, each left out where
  there is none: a sensor says `at` and `made_of` alone.
  Blows are worked out while a script that takes them runs (`scripts_ask_what_blows_are_like`; `physics.md`, *What a blow was
  like*). In a flat scene `at` lies at the depth of `me`.
- **`touching(entity)` is what touches it as the last step left it**, by id, then the id-less; past `MOST_IN_A_LIST` it is refused.
  It agrees with `touches` and `lets_go` but for what lay there before the script ran, which no hook tells.
- **`carries(entity)` is kilograms standing on it** (*What is weighed* in `physics.md`), 0 where nothing is; what has no solid is
  refused. A plate is polled, no hook tells of it.
- **A load tells no touch again** (`HasFelt`, `felt.rs`): a save lists whom each script that hears of touches was touching (`felt`).
  At the first step its script runs, those still there are passed over, one no longer there lets go, and one met before the script ran is told
  with an empty `blow`. A save without the list tells all anew.
- **Top-level `let` is what the script keeps**, per entity; the scene may set them (`script = { file = "door.rhai", opens_by =
  2.0 }`), an unknown name or wrong kind is logged. Hooks alone see them; other functions get them as arguments or `this`.
- A `follows` shows a variable in a bar, picture or words, and `"Press {open}"` names a bound key (`interface.md`).
- `me` is the entity; entities are handles with `id`, `name`, `parent`, `children` (scene order, then id-less). Every registered
  part is a property (`me.lamp.lumens = 3`, with the scene file's refusals; `()` removes). What a call returns cannot be assigned
  into (`let door = find("door"); door.place = ...`).
- Angles `bearing`, `pitch`, `roll` take at most a turn either way, so accumulators use `% 360.0`.
- `scene()` is the scene as a whole (`weather.wind = ...`); it cannot be removed, named or parented.
- **`find` looks beside the asker first**, then outward, so a prefab's script works anywhere.
- **The world is moved into the `Host` for a batch** (`change_places`), so scripts see each other's changes at once. They run in
  entity order after `Think` and `Decide` systems and after `Answer`. Verbs are refused at file top level.
- Replay: chance from `Dice`, time from `Clock`.

## Verbs

- **A `Verb`** is name, `Takes`, `Gives`, `Refuses`, line, example and function; arguments and results are checked (a table may leave out a field that is `Gives::OrNothing`), a refusal can
  be caught. Each sits in the `VERBS` beside what it acts on; plugins add through `Game::verbs`.
- **What a ray, sweep or `would_meet` gives** has `made_of`, a name `sounds_like` takes or `()`; `ray` and `ray_all` also
  give `joint`, the limb of a figure with a `ragdoll`, or `()` (*Ragdolls* in `physics.md`).
- **`after` and `every` give a handle** (`Waiting`, in `Later`), whole numbers from 1 counted in `Later::given`, carried to
  the next scene (`has_given_the_waits_of`) and saved (`waits_given`), so none is given twice. `call_off` takes back only what
  waits for the asker. `every` is a sixtieth of a second at the least, tells once a frame at most and lets passed beats go,
  keeping its grid; what waits for a gone entity is dropped when due. What falls due in
  one frame is told together, so calling off from within `told` does not hold back another of the same frame. A saved entry is `[when, to, what, with_it]`, then the
  handle and the interval where it has them.
- **Making verbs** (`what_is`, `what_is_heard`; `making.md`) write in the console and the log, give nothing back and do
  nothing in a game that is not being made.
- **What waits for an entity at rest waits longer** by as much as it rests (`what_waits_at_rest_waits_longer`).
- **Names** (`known_as`, `scene.md`): `all_known_as`, `is_known_as`, `also_known_as`, `no_longer_known_as`. `all_known_as` is in
  the order of `all_with` and costs by the entities that have any name, not by the whole world; `all_with` costs by those
  that have the part. The field is also set as any other (`me.known_as.names += "x"`).
- **Fields eased** (`ease`, `stop_easing`; `eased_fields.rs`): a number, vector or colour of any part, named `"part.field"`, by a
  `Curve` (in and out unsaid), refused as `set` refuses. By fixed steps, so alike at any frame rate and still while paused; a
  whole-number field is rounded.
  - **The ease has the last word**: a script that sets the field meanwhile is written over at the next step, and `stop_easing`
    ends it. Another ease of the field takes over from where it is; 0 seconds sets at once.
  - It runs after the clock of a `day` and before cutscenes, so it is over `day.hour`, a lane is over it, and a day still has
    the last word over the sky.
  - The asker's `told` hears `"eased"` with `of` and `field`, not for one stopped, taken over or whose entity has gone. Saved
    as `easing`. Who joined eases nothing and is told the field by the host, but its script still hears the end.
- **Sums about places**: `right_of`, `up_of`, `from_within`, `to_within` (zeros within no size), `bearing_to` (the parent's
  frame, as `place.bearing` is); vectors have `pitch` and `turned`, clockwise seen from the end of the axis.
- **A verb that changes the world says so**, plugins' too (`a_script_wrote`, `a_script_put`, `a_script_did` with a `Deed`,
  `a_script_takes_away`), or a joiner keeps what the host does not have (`net.md`).
- Some have rules a change would trip over:
  - `fade`, `slide`, `grow`, `shake` (`eased.rs`): clamped numbers, clock-run (`interface.md`, *What eases*).
    `stand_on`, `choose` (`handling.rs`) act from the next interface hearing.
  - `slow_down(to, seconds, eases)`, `pace()` (`slowing.rs`): in the person's own time, exact at any frame rate; slowest wins,
    repeats extend not add, 1 ends all, 0 to 1 and a minute at most (faster is a plugin's `Clock`), not saved, `false` over the
    network (`net.md`).
  - `shared_value`, `set_shared_value` (`shared_values.rs`): every material reads it; the setter entity is its `sets` owner
    (`materials.md`).
  - `jolt` (`jolts.rs`, `physics.md`), `cut_to` (`panning.rs`, `2d.md`).
  - `pointer_at`, `under_screen`, `on_screen`, `screen_size` (`sighting.rs`): places on the screen in the interface's lengths
    (1080 down it, `interface.md`), taped with `Pointing`. The pointer is this screen's alone (no player), `()` while held, off the
    window or by a pad. The eye is the view on screen, a cutscene's shot included, without shake; `View::projected` and
    `View::sightline` do the sums. A flat ray begins just before the plane, since the eye stands far back (`2d.md`), and `ahead`
    is from that eye. In a view from within a walker, `ray` must pass the player over.
  - `bring_in_region`, `let_region_go`, `leave_region_to_nearness`, `region_state`, and `told("goes")` before one goes
    (`regions.md`, *What a script asks of one*).
  - `make_ready(scene)`, `how_ready(scene)`, `let_scene_go(scene)` (`ahead.rs`, `scene.md`, *The next scene made ready*): polled,
    no hook. `how_ready` gives `share`, `is_ready`, `has_failed` and `why`, a word and never an error's text, or `()` where that
    scene is not the one asked for. One that failed is asked for again after `let_scene_go`. Taped, not saved.
  - `look_through`, `looks_through` (`sighting.rs`, `scene.md`, *Who is seen through*).
  - `bring(scene, at, given)`, `goes_after`, `goes_once_eased` (`brought.rs`, `interface.md`): checked before anything is made.
  - `words_of`, `given`, `language()`, hook `speaks` (`scripted.rs`, `interface.md`); `voices_in`, `set_voices_in`
    (`voices/scripted.rs`): this machine's person only (`sound.md`).
  - `who_speaks`, `microphone_is_on`, `mute_voice`, `voice_side` (`talkover.rs`, `voices.md`): the last two the host's word.
  - `rumble(low, high, seconds, player)`: strongest of each motor wins, ends on pause, focus loss, settings, scene; held by the
    world (`felt_in`, `felt_by_one`), plugins use `Rumbling`.
  - `light_pad(colour, player)`, without a player everyone's here, until `light_pad_by_player` or a new scene; saved. This
    machine's pads only (`lights.rs`, `platform.md`, *Light*).
  - `walk`, `leap`, `doing` (`physics.md`); `drive`, `gear`, `rpm`, `speed`, `wheels_touching`, `wheels`, `shift`, `driver`, `get_in`,
    `get_out` (`driving.rs`; asked values hold, throttle releases handbrake, a same-step script wins over the person; boats refuse
    `shift` and `wheels_touching`, add `screws_under_water`).
  - `joint_stands` (`verbs.rs`, `physics.md`, *Joints*): `at` and `speed` of a hinge or rail, else `()`.
  - `go_limp`, `strike`, `rise`, `is_limp` (`ragdolls.rs`): `struck_over` thresholds a standing figure.
  - `save(name, says)` says a table of the save (`MOST_BYTES_SAID_WITH_A_SAVE`, no entities; `save(name)` says none, and
    carries none over). `saves()` gives each save's `name`, `seconds_ago`, `picture`, `scene`, `played` and `says`, `()` where
    not known. `seconds_played()` sums through scenes and saves; `seconds_since_the_start()` is the scene's clock (`scene.md`).
  - `settings`, `setting`, `set_setting` and `actions`, `bind`, `settle_clash`, `hold_action`, `restore_action(s)` read and set what the
    person has, in answer to a press alone (`interface.md`, *A game's own menu*); `bind` tells the asker `bound`,
    `binding clashes` or `binding given up`.
  - `strike` breaks what `breaks`; hooks `told("broke"|"strikes"|"struck", ...)` (`breaking.md`, *What pieces strike is told*).
  - `sound_at`, `sound_lasts`, `seek_sound`, `fade_sound`, `fade_out_sound` and the table `play` takes (`sound.md`,
    *Led by a script*).
  - `part_rope` (`cables/parting.rs`, `ropes.md`, *Parted*); `rope_held_by` is the rope a walker is on (`cables/held.rs`), where
    `doing` says climbing as on a ladder.
  - `leave_mark` (`decals.md`); `burst`, `start_particles`, `stop_particles` (`particles.rs`, `particles.md`).
  - `go_to` and friends (`navigation.md`), `mind_state`, `signal` (`minds.md`), `play_frames`, `paint_tiles`, `place_of_cell` (`2d.md`), `clips`,
    `set_value`, `trigger`, `play_over`, `morph`, `land` (`motion.md`), `show_piece`, `piece_shows` (`2d.md`).

## What a script can reach

**One description, `Scripting`, is written from the declarations** (`Scripting::of`, `Game::scripting`): hooks, verbs
(`Scripts::verbs`), `HANDLES` with `Member`s and `Way`s, and `Registry` parts. It names no rhai type. The editor reads it for
completions and hovers: keep its public fields and `verbs_named`, `verb_names`, `hook_named`, `handle_named`, `part_named`
stable.

- Each part and field has `part!`'s line, a plain sentence with its unit where the `Kind` does not say (`scene.md`).
- **Nothing goes undescribed**: every verb has `says` and `example`
  (`every_verb_hook_and_handle_says_what_it_does_and_shows_it_in_an_example`,
  `the_description_lists_every_verb_the_runtime_registers`).
- Test-only verbs are described apart (`of_tests`, `game-tests.md`) and refused to other scripts, and so are those of a
  project's own tools of the editor (`of_tools`, `tools.md`).
- Every example is run in a small world (`every_example_runs_in_a_small_world`, `part_example`).
- Functions given to handles and declared `Member`s must match both ways
  (`every_function_given_to_a_handle_is_declared_and_every_one_declared_is_given`, via `tongue::engine`).
- `laurus scripting --reference` writes Markdown and HTML (`reference_written`, `reference_of`); `--definitions` writes
  `laurus.d.rhai` (`DEFINITIONS`, `definitions_written`) for rhai's language server, the one description part that knows rhai;
  reserved names like `static` are left out.
- A project holds them in `definitions/` (`DEFINED_IN`), written by `Opened::begun` and rewritten when outdated
  (`keeps_the_definitions_of`), only if the folder exists, never packed.

## Read without running

The editor reads scripts through `laurus-script` alone; nothing runs and spans are byte ranges on whole letters of any text.

- `tokens_in` (`Token`, `Sort`), `Scripting::tokens_of` refines names.
- `faults_of`: rhai compiles with the engine's limits and nothing registered, plus hook arity; `Fault`, `where_in`, `Wrong`,
  rhai's words in `Unread`.
- `defined_in` (`Defined`).
- `used_in` finds `use` files even in unreadable text, `files_used_by` (what runs) only in readable; they agree on every readable
  text.
- Runtime faults come in parts (`file`, `words`, `span_of`); `Faults` is touched only on change.

## Standing still at a mark

Only the editor attends (`editor.md`, *Marks and standing still*, *Several at play*). A `Halt` is file, line and `only_if`; `Scripts::halt_at` hands
an `Attended` a `Standstill` (`Level`s) and gets `Onward`.

- **A mark's file is compared made plain** (`is_one_file`, by `name_within` of `laurus-core`), so `./a.rhai` in a scene is
  `a.rhai`; going up is another file.
- **A variable of the innermost call may be set** (`Onward::Sets`, a `Simple`) while the call stands at a statement: no
  constant, only a number, a flag or one line of text shown whole (`Settable`), never changing its kind, finite, within
  `LONGEST_TEXT`. Nothing is run; the script stands again and the value is read back. Anything else, and one set where
  `Standstill::is_lent` is false (a call that just came back), does nothing.

- **A script stands before a statement**; marks are by rhai's statement places (`Runs`, `where_it_halts`), so a mark in a used
  file stops every user. Leaving a call returns to its line.
- **Standing is no work**: the budget counts operations, not time; giving up is no fault.
- **A condition can only ask**: a copy, own budget, the script's functions and `THAT_ONLY_ASK` (and `attending.rs`'s); add a new
  asking verb there. A failing one does not stop and says why (`halts_in_vain`).
- Values are cut at `MOST_WITHIN`, `MOST_IN_ALL`, `LONGEST_SHOWN` (`Shown`).
- The listening engine is made only when marks come. rhai `debugging` is on everywhere, since cargo unites features; it costs
  nothing unregistered.
- With marks, `Stage::advance` hands the `Game` to a thread by value (`Attending`, `attending.rs`), which sends the `World` out
  while standing: nothing shared, no `unsafe`.
- **Nothing moves while standing**, so no time is owed; sounds held, no rumble, keys let go; no save mid-call. The editor holds
  a game between frames by the same manners, hearing no script (*Holding a game still* in `editor.md`).
- `Stage::stop`, another scene or drop end the wait and join the thread. A script saved meanwhile finishes without stopping; marks
  of a rewritten file are dropped until given anew (`forgets_the_marks_in`).

## A line by itself

`Slate` runs a console line as an entity's script would (`making.md`; `runs`, `helps`, `Answered`): own engine, so no marks, own
budgets, no lasting function, no `use` (`TakesAFileOnALine`). Too-heavy state leaves both unchanged.

## What a script may take

A script is data and must not hang or fill the engine: 200 000 operations a call (about 5 ms); bounded depth, text, lists
and tables; lists at most 2000 (rhai recurses nested ones, 10 000 overran the stack); `Allowance` on entities, `MOST_BROUGHT`;
256 kB kept, keys and nesting counted, which rhai does not.

**One that faults is off until its file is rewritten**; the rest go on; `Faults` gets file, line, hook (none for budget).

**What each script costs** (`tally.rs`, `profiling.md`): `records_script_costs` tallies per-`(file, hook)` at two depths
(`Tallying::Times` on the plain engine with operations absent, or `Tallying::Operations` with rhai's counter behind the seam;
`ScriptTally`, `MOST_TALLIED`, `MOST_OPERATIONS`), with one relaxed load when off; nested calls count in their caller alone,
and running out of the budget counts as all of it.

## What is kept from run to run

`record(name, what)` and `recorded(name)` (`Record`, `record.rs`), apart from saves: unlike `keep`, a load or restart leaves it
(`scene.md`).

- One file a game, `_record.toml` among saves (no slot can have that name), versioned authored text of kind `record`.
- Bounded (`MOST_NAMES`, `MOST_BYTES_RECORDED`); entities, non-numbers and unreadable-back refused.
- Written off frame, at once then once a second at most (`Keeper`), whole on leaving, retried. Two running copies: last wins.
- **A nonsense file is neither read nor written over**; one bad value is left out alone.
- Only a session and server open the person's (`keeps_the_record_of_this_person`); captures, `Scenario`, tapes use memory. Editor
  play records in memory while the project is open.
- A tape holds its starting record (`Taped`'s `record`, `has_the_record_of_a_tape`) and writes none.
- Who joined finds the host's (`net.md`, *What is recorded*).
- `scenes/parkour` migrates its old save-name best time, deleting the save only once the record is on disk.

## Files

`ScriptFiles` finds scripts beside the scene or among sources, never outside, and follows them (`scene.md`).

- **A rewritten script keeps what it came to**: a variable moved from its first value keeps it where the kind fits, else takes the
  new; `begins` is not rerun; a broken one leaves the old running. A missing or broken script does not stop the scene opening. The
  editor saves by temporary file and rename.
- **`use "helps.rhai";`** (`laurus-script/src/running.rs`) takes functions only, flat; own wins, then first named; used files'
  uses too, each once, at most `MOST_TAKEN`. A missing one is waited for; rewrites rebuild every user. Faults name the right file
  by following calls by arity (`Homes`). rhai modules stay off. Export packs `files_used_by` and `files_named_by` (`scene.md`).

## Tables of a project

`table_of(file)` gives a TOML file as a table (`ProjectTables`, `project_tables.rs`), found as a `use` file is, packs among
them, never outside.

- A header `laurus = "table"` is taken and not shown; none is asked for. Dates and numbers that are none are refused by name.
- Bounded: `MOST_BYTES_OF_A_TABLE_FILE`, and `MOST_IN_A_LIST`, `MOST_IN_A_TABLE`, `LONGEST_TEXT` counted over the whole file as
  rhai counts them, `DEEPEST_VALUE`.
- Read once and kept (at most `MOST_TABLES_KEPT`), handed out as a copy. A name written as text in a script is read as that
  script is (`tables_named_in`), so at the opening of a scene off the frame thread; a computed one when asked.
- **What a table names is taken as a script's quoted text is** (`named_in_a_table`): a text that looks like a file, found
  beside the table, the project or the sources, is packed and counted as used, and a table it names is followed, each once. Only
  tables named whole in a `table_of` are begun from.
- A rewritten file is what the next call gives; a broken rewrite leaves the old one and is logged. A script hears of nothing.
- A refusal (`TableFault`) is logged once per read, and **uncaught it does not switch the script off**
  (`leaves_the_script_on`): it ends that call, and is put in `Faults` once per script and message.
- In a network game each side reads its own, compared like scripts (`Holds::ATable`).

## Keys and players

- **A key is asked for by what it does** (`asks("open", "KeyE, PadWest")`, context `scripted`, `+` for chords); the person rebinds
  it even before the script ran. Two key texts make an axis, four a way; `toward`, `along`; pen inputs in `platform.md`;
  `PadMotion` alone is the pad's turning in degrees. A changed
  kind drops the old binding. Asks are taped and saved. `laurus bindings [scene]` prints them after the first frame.
- `hold_pointer(true)` takes relative motion until released, stop, fault or replacement; focus loss, interface, settings and
  editor win.
- The walk sits above, so its keys are not heard by scripts meanwhile, but `get-in` is passed over while no free seat is in
  reach (`pass_over_for`), so `E` and the pad's West button reach scripts then.
- **Several play after `asks_for_players(most)`** (1 to 8, `platform.md`): input verbs take a player last, without one everybody
  here; `players()`, `has_lost_a_pad`. `joins(player)` and `leaves(player)` never of the first, before `told`, and again in a new,
  restarted or loaded scene, so make their things in `joins` only. `send_away`, `first_keeps_to_the_keyboard(true)`; `players()`
  updates next frame. A `person` with another `player` needs no script; `leads` is for non-persons. Plugins:
  `ask_for_players`, `send_away` of `Bound`'s controls, `asked.0.of(player)`.
- A network joiner is a player of the host under its number, so same-screen scripts work; what a joiner's script does alone
  reverts, except interface (`net.md`, *Who joined plays*, *A world played by several*).
