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
script is called with, what it can call, what it holds and every part's fields, from the code itself
(*What a script can reach*).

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
  seconds, `leads` with a player's number and the seconds of a step (`net.md`, *What one plays moves at once*), `touches`
  and `lets_go` with the other entity, `told` with what `tell` or `after` said, `joins` and `leaves` with a player's number,
  `ends` with a video, a cutscene or a piece of music that ended, was stopped or gave way to another (`video.md`, `cutscenes.md`,
  `music.md`), `turns_to` with the state a mind turned to (`minds.md`), `beats` with the music, the bar and the beat (`music.md`), `picks_up` and `puts_back` with a thing,
  `sets_down` with it and its place or `()` and `would_take` with both (`interface.md`, *What menus are made of*). `would_take` is the one that is asked (`script_is_asked`): what it `gives` is
  heard, of the nearest script that has it, where the others are called for what they do (`scripts_answer_each`). A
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
- **An action a script `asks` for is named in any text by its name in braces**, `"Press {open}"`, and shown as the key or button it is bound to
  (`interface.md`, *Words that name a key*).
- **A part of the interface is eased by a verb on its handle**: `fade(entity, opacity, seconds, curve)`,
  `slide(entity, across, down, seconds, curve)`, `grow(entity, times, seconds, curve)` and `shake(entity, by, seconds, curve)`,
  so `me.fade(0.0, 0.5, "out")`. They are the `VERBS` of `eased.rs` in `laurus-runtime`. The curve is one of `linear`, `in`,
  `out` and `in-out`, and another is a `Refusal` a script can `catch`; numbers past what makes sense are held to it. They
  start from where the part stands and run on the clock, so they are played again the same (`interface.md`, *What eases*).
- **`stand_on(entity)` and `choose(entity)` go to a button and choose it** as whoever plays would, from the next time the interface hears on. They are the `VERBS` of `handling.rs`.
- **`slow_down(to, seconds, eases)` slows the world for a while of the person's own time**, or stops it at 0, and `pace()` says how
  fast it goes. They are the `VERBS` of `slowing.rs` in `laurus-runtime`. `seconds` is how long it holds, and it is eased there
  and back over `eases` more each way, worked out exactly over each frame, so the world has come as far at any frame rate
  (`a_slowed_world_goes_as_far_at_every_frame_rate`). Of several the slowest holds and the others wait out their time under
  it, so a stop at a blow works within slow motion and that goes on after. The same asked again is held on, not added, and
  asking for 1 ends them all. It is held between 0 and 1 and to a minute: a world made faster is a plugin's, by the `Clock`.
  No save keeps it, and a scene begun or loaded goes at its usual pace. Over the network it does nothing and says so by
  `false` (`net.md`).
- **`shared_value(name)` asks and `set_shared_value(name, to)` sets a value every material can read**, as how hard it rains, and gives the entity whose
  part `sets` it is from then on: a save, who joined and a lane know it by that (`materials.md`, *Set by a game*). They are the `VERBS` of `shared_values.rs`. One set in
  `each_step` by what it was goes the same at any frame rate.
- **`jolt(hard)` shakes the view of whoever plays and `jolt(hard, from, reaches)` less the farther off it stands**, to nothing at
  `reaches` metres. They are the `VERBS` of `jolts.rs` in `laurus-runtime`; what it moves and what it leaves is *When it is jolted* in
  `physics.md`. Nothing need be asked first: `Less motion` keeps the view still by itself.
- **`cut_to(view)` stands a view that `pans` where it is bound for at once**, as a cut, for one just told to follow another or to stay within another level. It is the `VERBS` of
  `panning.rs`; when it cuts by itself is *A view that comes after whom it follows* in `2d.md`.
- **`bring(scene, at, given)` makes a prefab with what is its own.** `at` is a vector to stand at or an entity to hang from,
  `given` a table of the ids within it, of their parts and of their fields, checked before anything is made
  (`what_cannot_be_brought_is_refused_with_why_and_leaves_nothing_behind`). `goes_after(entity, seconds)` and
  `goes_once_eased(entity)` let go of anything a script holds. They are the `VERBS` of `brought.rs` (`interface.md`, *What is
  made many times*).
- **`me` is the entity, and an entity is a handle.** `id`, `name`, `parent` and `children` are
  read of it, the children in the order of the scene and those with no id after them
  (`children_are_given_in_the_order_they_stand_in_the_scene_whenever_they_came`), and every part the `Registry` knows by its name: `me.lamp` is the part or `()`,
  `me.lamp.lumens = 3` sets a field with the same refusals a scene file meets, `me.lamp = #{ ... }`
  puts one there, `me.lamp = other.lamp` copies it and `me.lamp = ()` takes it away. A part
  declared by `part!` needs nothing more to be reached. What a call returns cannot be
  assigned into in rhai: `let door = find("door"); door.place = ...`.
- **A turn that goes round and round is kept within one**: `bearing`, `pitch` and `roll` take up to a whole turn either way and a script that
  writes more fails there, so what adds to one ends with `% 360.0`, as `scenes/scripts/rounds.rhai` does. The samples play for
  45 seconds without a fault (`every_figure_of_the_samples_faces_where_its_walker_goes`).
- **`scene()` is the handle of the scene as a whole**, even if it has no parts yet. For example,
  `let weather = scene(); weather.wind = #{ speed: 8.0 };` sets the wind everywhere. The scene
  cannot be removed, given a name or made either end of a parent relationship.
- **A verb is a `Verb`**: a name, what it takes and gives, what it refuses, a line of what it does, an example
  and a function over the world. The engine's own are
  `VERBS` of `laurus-script` and of `laurus-runtime`, beside what they act on (`clips` and `lasts` in
  `motion.rs`, with `value`, `set_value` and `trigger` for a graph's values and `play_over`, which makes a child that
  plays a clip over a model and leaves once it ends, so it counts as one made, `morphs`, `morph` and `set_morph` of
  `shaped.rs` for the shapes of a model, `motion.md`, `play_frames` and `frame_of` in
  `flipbooks.rs` for a sprite's sheet and `paint_tiles`, `tile_at` and `cell_at` in `painting.rs` for a tilemap, `2d.md`, and `go_to`, `stop`, `arrived`, `path`, `can_reach` and `crosses_by` of `navigation.md`, and `mind_state`, `set_mind_state` and `signal` of
  `minds.md`); a plugin
  adds its own through `Game::verbs`.
  What is given is checked against `Takes` before the function sees it, what it gives against `Gives` after
  (`a_verb_that_gives_what_it_did_not_say_is_refused`), and what a verb will not do is a `Refusal`, which a
  script can `catch`.
- **A verb that changes the world says so**, a plugin's too: `a_script_wrote` names the fields it changed in a part,
  `a_script_put` a part it put on or took off, `a_script_did` the `Deed` of making an entity with an id, hanging it elsewhere or
  naming it, and `a_script_takes_away` despawns one and notes all that went with it. They cost nothing where nobody asks; where one
  joined over the network, what a verb did not say stays as it left it there though the host has it otherwise (`net.md`).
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

## What a script can reach

**One description, `Scripting`, is written from the declarations themselves** (`Scripting::of`, `Game::scripting`),
so nothing is typed twice: every `Hook`, each with a line it `says` and an `example`; the verbs the game knows
(`Scripts::verbs`, a plugin's included); the handles, `HANDLES`, each `Member` of an entity, a part and a vector with its
`Way` (made, read, read and set, called, an operator); and every part the `Registry` holds, with its fields. It names
no rhai type. It is data the editor reads for completions, signatures and hovers: its public fields with `verbs_named`,
`verb_names`, `hook_named`, `handle_named` and `part_named` are kept stable, and a change to them is a change to its
readers.

- **A part and each of its fields says what it is for**, the line `part!` is written with (`scene.md`): the reference puts
  it before the rows of a part and beside each field, and the definitions as the `///` of its type and of each getter
  (`the_definitions_say_what_every_part_and_field_is_for`). A line is one sentence in plain words, saying what the
  thing is for and its unit where the `Kind` does not.
- **Nothing goes undescribed.** `says` and `example` are fields every `Verb` is written with, and
  `every_verb_hook_and_handle_says_what_it_does_and_shows_it_in_an_example` fails one whose line is not one sentence, or
  whose example does not call it with as many as it takes. `refuses` lists the `Refuses` it may raise beyond a value of
  another kind, which every verb refuses. `the_description_lists_every_verb_the_runtime_registers` holds the
  description to what the engine registers and to every `VERBS`.
- **What only a game's tests can call is described apart** (`Scripting`'s `of_tests`, `game-tests.md`), under a heading of its own, and refused with a word to any other script.
- **Every example is run** (`every_example_runs_in_a_small_world`): a verb's and a member's inside `begins`, a hook's
  called with a value of each kind it takes, and a part's, which `part_example` makes from its first field, each in a
  world of its own: a floor, a crate with a body, a guard who walks, a door, a lamp, a label, and `lantern.toml` to
  bring. An example is written against that world, and one that goes wrong fails the test with what went wrong.
- **A function given to a handle is declared of it, and the other way round**
  (`every_function_given_to_a_handle_is_declared_and_every_one_declared_is_given`): the test asks the engine
  `tongue::engine` makes for what it registered (rhai's `internals`, which its `debugging` brings) and sets it
  beside the `Member`s of `HANDLES` by name and number of arguments. What a handle is printed by (`to_string`,
  `to_debug`) and the indexers that read an entity's properties and a part's fields are not counted, since those are
  said by the entity's members and the registry's parts. A function that is given and never declared, or declared
  and never given, is a finding the test prints; `a_function_given_to_a_handle_and_never_declared_is_found` and
  `a_function_declared_of_a_handle_and_never_given_is_found` hold the check to inputs that break it.
- **`laurus scripting --reference <folder>`** writes it as `scripting.md` and `scripting.html` (`reference_written`),
  one heading of each hook, verb, handle and part with its anchor
  (`the_reference_says_every_verb_hook_handle_and_part_in_markdown_and_in_html`). `reference_of` gives what it says of one name
  (`the_reference_of_one_name_says_all_that_is_called_so_and_nothing_else`).
- **`laurus scripting --definitions <folder>`** writes `laurus.d.rhai` (`DEFINITIONS`, `definitions_written`), rhai's
  own definition file, which its language server reads in VS Code or Zed: `module static;`, a `type` of each handle and
  of each part (`Lamp` for `lamp`), getters and setters of properties and fields, an `op` of each of a vector's
  operators, `let me`, every verb with its line and example as `///`, and the hooks in an inline `module hooks`, so
  they are explained but not offered as calls. A name rhai keeps for itself, as the part `static`, is reached by
  `me["static"]` and left out. `the_definitions_read_as_a_rhai_language_server_reads_them` reads them by the grammar of
  rhai-lsp's parser, every type declared, and `the_definitions_hold_every_verb_hook_handle_part_and_field` finds each
  there. The writer is the one part of the description that knows rhai.
- **A project holds them in `definitions/`** (`DEFINED_IN`). `Opened::begun` writes them, and
  `keeps_the_definitions_of` writes them again where they are other than this engine's, when a scene of the project is
  played by `laurus` or taken up by the editor; a project without the folder is left without it
  (`a_project_begun_holds_the_definitions_and_they_are_written_again_when_the_verbs_change`). Gathering passes the
  folder over, so it is never packed or cooked
  (`the_definitions_an_editor_reads_beside_the_scripts_are_never_packed`).

## Read without running

**A script is read for the editor by `laurus-script` itself**, so the seam stays the one place rhai is named. None of
it runs a script, and every span is a byte range on whole letters of the text it was given, whatever that is
(`the_tokens_faults_and_names_of_any_text_lie_within_it`).

- **`tokens_in` lexes a text into `Token`s by their `Sort`**: keyword, name, text, number, operator, punctuation and
  remark, the inside of a text's `${...}` read as code, and what is never closed running to the end.
  `Scripting::tokens_of` tells names further by what `Scripting` knows: a verb, a hook after `fn`, `me` and a member
  made of nothing (`vec`) as handles, and after a dot a part or a member.
- **`faults_of` finds what would stop a script before it runs**: rhai compiles it with the engine's own limits and
  nothing registered, and a hook written to take the wrong number of things is found as `Scripts` refuses it, with the
  same words. A `Fault` has its span, where it is in lines and letters (`where_in`) and what is wrong (`Wrong`); rhai's
  own words are kept in `Unread`, which says itself and shows no rhai type.
- **`defined_in` finds each function with what it takes and the span of its body, and each variable** (`let`,
  `const`, a loop's and a `catch`'s name) where it is written (`Defined`).
- **`used_in` finds each file a `use` names and where**, in a text that does not read as in one that does
  (`the_files_a_script_uses_are_found_where_they_are_named_in_a_text_that_does_not_read`), where `files_used_by`, which
  what runs goes by, says nothing of a broken one. The two agree on every text that reads, which the fuzzer holds.
- **What went wrong as a script ran says itself in parts**: the file (`file`), the hook, the place and the words alone
  (`words`), without a line in them or the calls that led there, and `span_of` finds the place in the text
  (`what_went_wrong_is_said_in_words_alone_and_where_it_did_is_found_in_the_text`). `Faults` is touched only as a fault is
  found or a script is taken up again, so its change tick tells whoever shows them that there is something to read.

## Standing still at a mark

**A line can be marked and the script stands still there**, until whoever attends says how it goes on. Only the editor
does (`editor.md`, *Marks and standing still*). The seam names no language: a `Halt` is a file, a line and what must hold (`only_if`),
`Scripts::halt_at` takes them with who is `Attended`, and that one is handed the world and a `Standstill` (whose script it
is, the hook, each call as a `Level` with its file, its line and what it holds, and the entity as `me`) and answers `Onward`:
run on, to the next line, into a call, out of it, or given up.

- **A script stands before a statement**, so what is shown is what it is about to use. `Runs` lists the statements that begin a line of each
  function by where rhai keeps them, which is the same in every script that uses the file, so a mark in a used file stops
  whichever script uses it (`a_mark_in_a_file_that_is_used_stops_there_and_the_calls_name_their_file_and_line`). A mark where nothing runs goes to the next line
  of its function that does (`where_it_halts`, `a_mark_goes_to_the_first_line_from_there_that_runs_and_to_none_outside_of_a_function`).
- **The end of a call comes back to the line it was made from**, where the next call of that line can still be gone into
  (`next_goes_over_calls_into_goes_within_and_out_comes_back_to_who_called`). Past the end of a hook the script runs on.
- **Standing is no work**: the budget counts operations and never time, so nothing runs out however long it stands
  (`a_script_that_stands_for_longer_than_it_may_run_is_no_fault`), and one given up is no fault either
  (`a_script_in_a_loop_without_end_is_given_up_where_it_stands_and_is_no_fault`).
- **A condition is the script's own language and can only ask.** It sees what the line sees, on a copy, with a budget of its own, and calls the
  script's functions and the verbs that change nothing: `THAT_ONLY_ASK` of `laurus-script`, and that of `attending.rs` for the
  runtime's, which `a_verb_the_condition_of_a_mark_may_call_leaves_the_world_as_it_was` holds to every example. A new verb
  that only asks is added there, or a condition is refused it. Whatever else is called or written, a plugin's verbs too, is refused. One that fails, or gives neither true nor false, does not stop the
  script: why is kept beside its mark (`halts_in_vain`, `a_condition_that_fails_or_would_change_the_world_says_so_and_changes_nothing`).
- **What is held is written out before it is handed over** (`Shown`): `MOST_WITHIN` things in each, `MOST_IN_ALL` together, and a text cut at
  `LONGEST_SHOWN` letters (`what_each_call_and_the_entity_hold_is_shown_with_what_is_nested_and_cut_where_it_is_long`).
- **The engine that listens is made when marks first come**, so a game nobody marked has no debugger registered. rhai's
  `debugging` is on in every build, since `laurus` reaches the editor for `laurus mcp` and cargo unites features: without a debugger registered a hook of 1500 turns of
  small statements took 749.1 µs against 745.1 without the feature, the least of eight runs by turns, within what one run differs from the next by, and a program
  is 33 kB larger.
- **The game's side is a thread that steps it** (`Attending`, `attending.rs`): while there are marks, `Stage::advance` hands the whole `Game` to
  one thread, by value over a channel, and waits for it back. Where a script stands, that thread sends the `World` out of the middle of the call and waits;
  the stage holds it, so whatever shows a world shows this one, and the answer goes back with it. So nothing is shared, nothing is `unsafe`, and
  a frame of the editor is as plain as any other. Without marks the game is stepped where it always was.
- **Nothing moves while it stands**: `Stage::advance` returns at once, so no time is owed when it goes on
  (`a_game_stands_still_at_a_mark_is_shown_stepped_through_and_goes_on_with_no_jump_of_its_clock`), its sounds are held as in a pause, and no pad shakes. The keys held as
  it stopped are let go once that step is over. A game is not saved from the middle of a call.
- **Every way out ends the wait**: `Stage::stop`, playing another scene and dropping the stage give the call up, and joining the thread is the last thing
  done (`a_game_that_stands_still_is_stopped_and_played_again_and_no_thread_is_left`). A script saved while it stands runs that call to its end without another stop
  and is then taken up. The marks of a file written again are left out until they are given anew, since their lines were those of the text before
  (`forgets_the_marks_in`).

## A line by itself

**`Slate` runs a line on a world as the script of an entity would** (`making.md`): that script's functions beside it, what the script keeps read and set, `me` the
entity, and what a line lets kept for the next (`runs`). Where an entity has no script a line still has every verb.

- **A line has an engine of its own**, so it stops at no mark, counts its own budgets, and leaves no function behind it. It takes no other file
  (`TakesAFileOnALine`): what the script takes is there already.
- **What it keeps is weighed as a script's is.** Where either grows too heavy, both stay as they were before the line.
- `helps` offers and hints at a place in it, reading the line as the inside of a function under what is kept.
- What it prints is heard apart and given back with what it comes to (`Answered`), instead of the log.

## What a script may take

A script is data, and none may hang or fill the engine
(`a_script_is_stopped_from_taking_all_there_is`): 200 000 operations a call, about five
milliseconds; calls and expressions so deep, text, lists and tables so large; a list of at most 2000,
since rhai walks nested ones by recursion and 10 000 overran a thread's stack; entities made, looked
at and told of in a call (`Allowance`), what was brought and stands at once (`MOST_BROUGHT`), and what waits to be heard; 256 kB kept between calls, map
keys and nesting counted, which rhai does not count.

**One that goes wrong is switched off until its file is written again**, the rest go on, and what
was wrong is logged and put in `Faults` with the file, the line and the hook. rhai says no line for a
budget that ran out.

## What is kept from run to run

**`record(name, what)` keeps something from one run of the game to the next and `recorded(name)` finds it**: a best time, levels
unlocked, a choice. With `()` it is forgotten. It is `Record` (`record.rs`), apart from saves: loading a game or starting over leaves
it as it is, where `keep` and `kept` go back with a save and are gone once the game is left (`scene.md`).

- **It is one file a game, `_record.toml` in the folder of its saves**, a name no slot can have
  (`what_a_script_records_is_there_in_the_next_run_of_the_game_and_nowhere_among_its_saves`): text of the kind `record`, versioned and
  stepped as every authored text is, a value written as a save writes one.
- **It is bounded**: `MOST_NAMES` names and `MOST_BYTES_RECORDED` in all. An entity, a number that is none and what would not be read
  back as the same are refused (`what_could_not_be_read_again_or_is_too_much_is_refused_and_changes_nothing`).
- **It is written off the frame, at once and then no more than once a second** (`Keeper`), however often a script records, and whole
  before a game is left (`what_is_recorded_over_and_over_is_written_at_once_and_then_once_in_a_while`). What could not be written is said
  and tried again. Two copies of one game running at once each hold their own, and the last to write has the last word.
- **A file that makes no sense is neither read nor written over**
  (`what_makes_no_sense_as_a_record_is_neither_read_nor_written_over`): the game goes on with a record of that run alone, which the log
  says. A single value of no sense is left out alone.
- **Only a session and a server open the person's** (`keeps_the_record_of_this_person`). A capture, a `Scenario` and a tape have one of their
  own in memory, so a picture and a test never depend on who made them
  (`a_stage_played_by_itself_as_for_a_picture_neither_reads_nor_writes_a_record`).
- **What is played from the editor records in memory**, from nothing and for as long as the project is open there: what one play recorded the
  next finds, and the person's own is neither read nor written, so a time made by trying a course out is no record
  (`a_game_played_in_the_editor_records_for_as_long_as_it_is_open_there_and_leaves_the_persons_alone`).
- **A tape holds the record its game began with** (`Taped`'s `record`). A game given it before it begins (`has_the_record_of_a_tape`) plays the
  same whatever is kept on that machine, and what is played from a tape is never written
  (`a_tape_plays_the_same_at_any_rate_whatever_is_recorded_on_the_machine_that_plays_it`).
- **Who joined over the network finds the host's** (`net.md`, *What is recorded*).

`scenes/parkour` keeps its best time so. One kept by an earlier release, as the name of a save, is taken over by its script the first time and
the save taken away the next, once the record is known to be on the disk
(`a_best_time_kept_as_the_name_of_a_save_is_taken_over_once_and_the_save_goes_after`).

## Files

`ScriptFiles` (`laurus-runtime`) finds a script as a model is found, beside the scene or among the
sources and never outside them, when an entity first names it, and follows it as any file is (`scene.md`).
**A script written again goes on with what it had come to**
(`a_script_written_again_goes_on_with_what_it_had_come_to`): a variable that had moved from its old
first value keeps the new one where the kind still fits, one that had not takes the new first
value, and `begins` is not called again. One that is no script leaves the old one running. A scene
whose script is missing or makes no sense still opens, and says so. The editor saves a script through a temporary
file and a rename and leaves the rest to this: what it saves is taken up the same way by a game it plays.

**`use "helps.rhai";` takes the functions of another file** (`laurus-script/src/running.rs`), found by the same
rules, wherever in the file it stands:

- Only functions are shared. What the other declares at its top and its hooks stay its own, so a file can be a
  script and be used by others.
- They become the script's own, flat and without a prefix; where two have one name and arity, the script's own
  wins, then the one named first. Files used by used ones come too, each once, so two may use each other; no
  more than `MOST_TAKEN`.
- A script whose used file is not here yet waits for it, and one that is written again puts together anew
  every script that uses it. What goes wrong inside is said of the file it is written in: rhai names each function
  called on the way there and not which of that name, so the calls are followed inwards from the script's own text, each to
  the one that takes as many as are given there, or whose body holds the place where the call does not say
  (`Homes`, `what_goes_wrong_is_said_of_the_file_whose_function_of_that_name_takes_as_many_as_were_given`).
- rhai's own modules stay off: they carry a namespace of their own into every call. An exported game packs what its scripts use (`files_used_by`) and every file their text quotes (`files_named_by`, `scene.md`).

**A key is asked for by what it does**: the project names it (`scene.md`), or
`asks("open", "KeyE, PadWest")` adds an action, with any of
the keys and buttons named, or two together as `ControlLeft+KeyS`, to the context
`scripted`, which the person's bindings rebind like any other though they were read before the script
ran (`a_key_a_script_asks_for_is_the_one_this_person_bound_it_to`).

- `laurus bindings [scene]` starts a headless scenario and prints what is bound after the opening frame,
  including requests made by the scene's scripts and their shared functions. An action added later in
  play will only appear then. No personal bindings or saves are loaded.
- With two texts of keys it is an axis, less and then more; with four a way to go: left, right, back, forward. `Pointer` or
  `Wheel` alone is how far that was pushed or turned. `toward` answers a way or a push, `along` an axis or the wheel.
- A pen is asked for by `PenTip`, `PenEraser`, its buttons, `PenPressure`, which `along` answers from 0 to 1, and the four ways it tilts
  (`a_script_hears_how_hard_and_how_tilted_a_pen_is_and_its_tape_draws_the_same`; the names are in `platform.md`, *Pens and tablets*).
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
- What a script does on the machine of one who joined, a part written, an entity made, taken away, hung elsewhere or named,
  goes back to what the host has unless the host's own script does the same, but for the interface, which is each screen's
  own (`net.md`, *A world played by several*).
- `first_keeps_to_the_keyboard(true)` leaves every pad, the only one too, to who joins.
- A `person` whose `player` is another's is led by them with no script; `leads` is for what is no person.
- `send_away(player)` lets one go. That and `asks_for_players` show in `players()` from the next frame on.
- A plugin calls `ask_for_players` and `send_away` of `Bound`'s controls and reads `asked.0.of(player)`
  (`a_plugin_asks_for_several_and_reads_each_of_them`).

**`words_of(key)` and `words_of(key, #{ coins: 3 })` look words up** in the language the game speaks (`interface.md`, *Words in
every language*), for a text a script makes itself; what a part shows by its `key` follows alone. `given(#{ coins: 3 })`
writes values as `words.given` holds them, `language()` is the code of the language, and the hook `speaks(language)` is
called of every script once it changes, or once a table was written again. They are `VERBS` of `scripted.rs`.

**`voices_in()` is the code of the language voices are asked for in**, `voice_languages()` those the game has them in, none where it has them in one, and `set_voices_in(code)` chooses as the Settings do and is
kept with them, `""` for that of the words (`a_script_has_voices_heard_in_a_language_or_as_the_words_and_in_none_that_is_not_one`). They are `VERBS` of `voices/scripted.rs`. `voices_in` is what the person of
this machine hears, so what a script makes of it is theirs alone where several play (`sound.md`, *In the language that is spoken*).

**`rumble(low, high, seconds)` shakes the pad that is played with**, the slow motor and the quick one from 0 to 1, and `rumble(low, high,
seconds, player)` that player's alone; a plugin calls `feels` or `is_felt_by` of `Rumbling`. Several at once are the strongest of each motor, so one asked for every frame adds up to
nothing more. It ends with the game's pause, when the window loses the keyboard, in the settings and with the scene, and is not
taken up again. The world only holds it (`felt_in`, `felt_by_one`); `Session` tells the pads of what changes.

**A walker is led by `walk`, `leap` and its part** (`me.walker.crouches = true`), and `doing` answers `on foot`, `in the air`,
`climbing`, `swimming`, `sliding`, `vaulting`, `hanging` or `running on a wall` (`physics.md`).

**A vehicle is driven by `drive(car, throttle, steer, brake)`**, with the handbrake as a fifth, and what is asked holds
until it is asked again; a throttle lets the handbrake go (`physics.md`, *Vehicles*). `gear`, `rpm`, `speed` and
`wheels_touching` answer how it goes, `shift(car, gear)` shifts it, `driver(car)` is who sits in a seat that drives it,
and `get_in(walker, seat)` and `get_out(walker)` sit someone down and stand them up as the person's key does. They are
`VERBS` of `driving.rs`, and a script asked in the same step as the person drives after them and has the last word.
**A boat is driven and asked by the same verbs**, but for `shift` and `wheels_touching`, which refuse it, and
`screws_under_water(boat)`, which is its own (`physics.md`, *Boats*).

**A figure with a `ragdoll` is felled by `go_limp(figure)` or `strike(figure, at, impulse)`** and stood up by
`rise(figure)`; `is_limp` asks. A blow lands on the limb nearest `at`, and on a standing figure only if it is as hard as
its `struck_over`, so a script's push and a thrown ball fell it alike. They are `VERBS` of `ragdolls.rs`
(`physics.md`, *Ragdolls*).

**What `breaks` is broken by `strike(thing, at, impulse)`** too, which gives whether the blow is hard enough; it breaks in the step to come,
and `told("broke", thing)` is called of it and all above it. Setting `is_broken` breaks it where it stands. Where `further` says so a piece that
came loose is struck the same way, and one of the last size gives false. Where its `tells_over` is above 0, `told("strikes", hit)` is called of it and all above it for what its
loose pieces strike, and `told("struck", hit)` of what they struck and all above that; `hit` is a table of the `thing` that broke, the `other` that was struck,
`at`, how `hard` in newton-seconds and the `kilograms` of the piece (`breaking.md`, *What pieces strike is told*).

**A mark is left by `leave_mark(met, decal)`** where a ray met something, or `leave_mark(on, at, facing, decal)`
(`decals.md`).

**Particles are let go by `burst(particles, how_many)`, `start_particles(particles)` and `stop_particles(particles)`**,
`VERBS` of `particles.rs` (`particles.md`), on an entity with `particles` or with an `effect`.
