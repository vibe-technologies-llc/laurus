---
paths:
  - "crates/laurus-editor/src/mcp/**"
  - "crates/laurus-editor/src/mcp.rs"
  - "crates/laurus-editor/tests/**"
  - "crates/laurus/src/main.rs"
---

# An agent at work on a project

`laurus mcp [project] [--over game]` answers the Model Context Protocol on stdio. The editor answers (`laurus-editor --mcp`), since
`Document` and its deeds are there, and the command becomes it (`becomes_the_editor_that_answers`), so the agent's
signals reach it. No window, and nothing sent but down the pipe.

## The conversation

- **Both kinds of client are answered** (`speaking.rs`): the latest revision (`SPOKEN`) without handshake, older ones
  (`SHAKEN_ON`) with `initialize`. Batching revisions are not spoken.
- **No session state but what is open**: each scene tool names its file, which opens it.
- One thread reads into a bounded queue and takes cancellations at once (`Halt`); one answers in order. Cooking cannot
  be stopped.
- **Standard output holds answers alone** (`output_kept_for_answers`).
- On closed input, what was asked is answered. Unsaved changes are dropped: the unsaved-work folder is the person's
  own editor's (`editor.md`).
- A line is bounded before held (`MOST_BYTES_OF_A_MESSAGE`). Fuzzed in `mcp/fuzzed.rs`.

## The tools

- **A tool is a row of `TOOLS`**; its `Takes` makes both schema and check. Few tools are better: each costs every
  conversation its description.
- **A change goes through the document**; `change_scene` is one deed (`Document::as_one`), all or nothing, and an
  unused argument is refused. Lists stay in id order, which pages go by.
- **`set_down` is G** (*G sets down all that is chosen*, `editor.md`); an unknown id and a flat scene seen from above are
  refused before a device is asked for, and one seen from the side needs none.
  - With no eye, things are looked at from beside them (`neighbourhoods`), lowest first, as far ground is coarse, and
    what fell over 20 m is let down again. No textures are waited for (`brings_every_shape_wanted`).
  - **One `Leadsman` per call**: a `Studio` per neighbourhood took 78 s for 100 things against 2.6.
- What others wrote is taken up first (`takes_up_what_was_written_elsewhere`); nothing is written before `save_scene`.
- **Rooms are two more things `change_scene` does**: `cut_doorway`, refused with what would fit, and `make_model`, which
  writes a file at once. A call that fails or is only tried discards it (`discards_what_was_written`), so the scene a tried
  change played had no such model; `undo` and `redo` move it to the trash and back. A project's own tools reach neither.
- **Prefabs are three more things `change_scene` does and no tool** (`take_back`, `write_in`, `part_from_prefab`); `read_entities`
  tells what differs, by keys that `differences` takes back. What a prefab is given is written by `save_scene`. Scripts that
  still say an old id come as warnings.
- After an id change other scenes still name, `save_scene` is refused until `elsewhere` says `rename` or `leave`
  (`Following`). Saved games are the person's; none is written.
- **What is seen and played is what is edited**, saved or not. Stage and device are dropped after two idle minutes,
  and are given the difference before use (`follows`), prefabs included.
- `aspect` takes what `--shows` does (`OnShow`); over a playing scene, after 2.5 s. A capture is 64 frames and says the
  grain left (`grain_left_in_steps_of_255`), so grain is not taken for a fault. `sounds` plays at least 0.5 s.
- **Sounds are followed only on a stage**, so a `play` whose scripts call `what_is_heard()` (`asks_what_is_heard`: the
  script given, those the scene and its prefabs wear and what each `use`s) is played on one with no `looks` asked for,
  and with no card says so (`what_is_heard_not_answered`). A script only a script brings in while playing is not looked
  into.
- **Played without a device unless something needs one** (`needs_a_stage`, `Scenario::of_what_is_edited`); without a
  device those are left out and said. A game asking to leave or restart ends there; nothing is saved.
- `play` takes `changes` midway, tried and taken back (`tried`), so the scene stays. It goes by a tape's steps
  (`Tape::STEP`), one a frame.
- **`hands` become a `Tape`** (`Hands`), wound as a rehearsal winds one (`Wound`), so nothing else plays them. A name is
  held to the game's actions as its moment comes (`action_asked`), since scripts ask for theirs as they run; what an
  ended game never reached is told, not checked. A `button` is chosen as a reader chooses one, off the tape.
- **`others` join the play** (`Company`, at most `MOST_OTHERS`), all in one process over the loopback, so the same call
  gives the same answer: each joins the host by `joins_on_this_machine` over its own `network`, and
  each takes a step after the host's. Each has `hands` and `looks` of its own and is told of under `others`: when it
  joined, whom it plays (by who arrives first; past those the game asks for it watches), where the host has its person
  and where it does, how far apart at the end and at most, what was sent, heard and lost (`Traffic`), what it logged,
  which is kept out of the play's own log (`Messages::is_by`), and why it left. A play is then at most `LONGEST_PLAYED`
  over how many play, and `MOST_LOOKS` counts all their pictures. Rendezvous, voices and marks of who joined are not
  had here. With no `others` no network is made.
- **`said` is the lines of stories and cutscenes as they were shown** (`Game::lines_shown`, asked after every step, a
  line told as it appears): a story's while in a box or subtitles, whether or not subtitles are turned off, who says it
  where the cast or nothing names them, the words in the language played. A cutscene's line names nobody. The last 200
  are told (`said_earlier_left_out`), each as long as any text told. Those who joined are not asked.
- **`looks` are pictures on the way** (`LookAt`, at most `MOST_LOOKS`). With no device the play goes on and it is said.
- What is logged is stamped with the second of the game (`Messages::is_at`). Where the one played is, is told as
  simulated, as a script's `place.at` says it; `stands_in_the_scene` is as drawn, between two steps.
- Tests of a play without a card hide the drivers from the editor: `LAURUS_GPU` is not read by it.
- A script given as text runs on an entity of its own for one play.
- **`costs` asks what the play cost** (`profiling.md`): spans are recorded over its steps alone, the first
  `FRAMES_LEFT_OUT` left out, and a device is wanted and each step drawn at the size asked for. With none there are no
  passes of the card and the answer says so. A look is not in a frame.
- **No tool writes scripts, materials, shared values, nodes, effects, stories, casts or `brought.toml`**: they are files the agent writes.
  `show_as_nodes` is the one deed on a material: reading Slang into nodes is the engine's work, not the agent's
  (*Slang read into nodes* in `materials.md`).
  `describe_parts` tells their form with a whole example (`material`, `values`, `nodes`, `effect_nodes` from `Lore`,
  `mcp/nodes.rs`; `story_nodes`, `cast`, `mcp/stories.rs`), and `read_project` lists them.
- **`show_effect` checks and draws one without a scene** (`an_effect_pictured`, `effects.md`); faults are its answer,
  not a refusal, and need no device. `looked_at` and `metres_down` turn the eye.
- `run_tests` plays the project's tests as saved, failing cases first and those passed over next, with no device; a
  cancelled call stops the case being played (`game-tests.md`).
- **A project's own tools are `run_tool` of `change_scene`**, and `read_project` lists them (`tools.md`).
- `check_project`, `run_tests`, `what_words_lack` and `what_an_export_holds` read what is saved and name what is not
  (`unsaved`, `scene.md`). `saves_first`, off unless asked, saves every changed scene for the first two, and is refused as
  `save_scene` is where others still say an old id, before anything is written.
- `what_words_lack` is the report of `laurus words --json`, both made by `WordTables::document_of`; the tool bounds each of
  its lists by `limit` and `contains`, and says in `left_out` how many of each it left out. `what_an_export_holds` plans an export (`planned_export`) and
  cooks, builds and writes nothing, so its sizes are of the project's files, not of the pack, and leave out the program.
- No tool deletes a file, save that undoing a model made throws it away.
- Warnings, errors and script prints come with each answer (`Messages`); a refusal carries the warnings of its call.

## Over a mod

- **A mod's folder is worked on as a project is**, its game laid beneath before it opens (`lays_its_game_beneath`,
  `mods.md`): the game said by `--over`, else the one the editor last had for that folder. With neither, another game's
  mod, or `--over` beside what is no mod, the server does not start.
- What the mod changes is looked at again before each tool, so a file the agent writes over one of the game's is seen.
- **The game's own is told apart and never written**: `read_project` marks each file `of_the_game` and names the game as
  `is_a_mod_of`, and what a deed changes in a file of the game is saved as changes in the mod, as the editor saves it.
- `check_project` of the whole also tells what `check --over` would (`over_the_game`). `what_an_export_holds` is refused,
  since a mod is packed.

## What is refused, and what is not said

- **Nothing is fetched from the network**: Free assets (`fetch.md`) is a person's alone.
- **A `Refusal` says what to do next** (`Near`, what the field takes). A tool failure is `isError`; a protocol error
  only for nonsense.
- **A path is relative to the project and stays in it** (`Ground::inside`), links included; the project is named only on
  the command line. A scene is not placed inside itself (`would_hold_itself`).
- **No answer says where on this machine anything lies**, as paths hold the person's name (`Held::discreet`).
