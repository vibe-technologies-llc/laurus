---
paths:
  - "crates/laurus-editor/src/mcp/**"
  - "crates/laurus-editor/src/mcp.rs"
  - "crates/laurus-editor/tests/**"
  - "crates/laurus/src/main.rs"
---

# An agent at work on a project

`laurus mcp [project]` answers the Model Context Protocol over standard input and output, so an AI agent works on a
project as a person does in the editor. The editor is what answers, `laurus-editor --mcp`, since the `Document` and its
deeds are there: the command finds it beside itself and becomes it (`becomes_the_editor_that_answers`), so the program the
agent started is the one it speaks to and signals. No window is opened, and nothing is sent anywhere but down the pipe.

## The conversation

- **Both kinds of client are answered** (`speaking.rs`). The latest revision (`SPOKEN`) has no handshake: every request
  says its revision and what the client can in `_meta`, and `server/discover` says what is here. Those before it
  (`SHAKEN_ON`) begin with `initialize`, after which requests come bare. A revision of neither is refused with those that
  are spoken (`a_client_of_the_latest_revision_asks_at_once_and_one_of_an_older_shakes_hands_first`). Revisions that ask for
  batches are not spoken.
- **Nothing hangs on the session but what is open.** A tool that works on a scene is told which, by its file, and naming one
  opens it, so no call depends on another having come before.
- **A thread reads and one answers.** The reader (`listens`) puts requests in a bounded queue and takes a cancelling at once,
  through the `Halt` of the request it names; the main thread answers one at a time in the order they came, and what was
  called off is not answered (`requests_are_answered_in_order_and_one_called_off_is_not_answered`). Playing asks its `Halt`
  before every frame, a capture before it is drawn, and cooking cannot be stopped midway.
- **Standard output holds answers alone**: it is taken over before anything else runs, and what a library prints goes to
  standard error (`output_kept_for_answers`), where the log is.
- **When the input closes** what was asked is still answered and the program ends well. Changes not saved are said on
  standard error and gone: the folder of work left unsaved (`editor.md`) is the person's own editor's, and a second writer
  would write over what it keeps.
- **A line is bounded before it is held** (`next_line`, `MOST_BYTES_OF_A_MESSAGE`): a longer one is passed over as it is read
  and refused, and the next is read. Nesting is bounded by `serde_json`'s own guard
  (`a_message_that_is_huge_broken_or_deep_is_refused_and_the_next_is_answered`). Both fuzz targets are in `mcp/fuzzed.rs`:
  the bytes of the pipe, and whole conversations over a small project, whose scene must always be written, read back the same
  and be undone to what it was (`what_any_message_changes_can_be_written_read_back_and_undone`).

## The tools

- **A tool is a row of `TOOLS`** (`tools.rs`): its name, what it says, what it takes and its `Effect`, from which the
  annotations come, and the function that does it. What it takes is declared once as data (`Takes`, `given.rs`), and
  the schema a model reads and the check of what it sent are both made from it. Few tools are better than many: each costs the
  model its description in every conversation.
- **A change goes through the document** (`changing.rs`), never around it. `change_scene` takes a list of changes and
  `Document::as_one` makes them one deed: one undo takes all back, and one refused leaves none
  (`a_change_of_three_entities_is_undone_by_one_undo_and_one_that_is_refused_changes_none`). Each `do` says what it needs
  and may take, and what it does not take is refused rather than passed over in silence. `add`, `place` and `hang` take the sibling to stand
  right `before` or `after`, which says the parent too (`where_it_hangs`,
  `an_entity_is_hung_right_before_or_after_another_and_what_cannot_be_is_refused`,
  `what_is_added_or_placed_stands_right_before_or_after_the_sibling_named`); lists stay in the order of ids, which
  their pages go by, and tell an entity's `order` where it has one.
- **`set_down` sets things down as G does for a person** (`lowering.rs`; *G sets down all that is chosen* in `editor.md`): the same
  lines, the same falls and the same slope, one deed over all that is named
  (`an_agent_sets_things_down_one_upon_another_and_is_told_by_name_what_nothing_lies_under`,
  `an_agent_sets_a_thing_down_turned_as_it_is_or_leaned_with_the_slope`). It says how far each came down, names what nothing lies under, which
  stays, and what has no place to be set down by. A flat scene is refused, as is an id that is not there, before a graphics card is asked for.
  - **An agent has no eye, so it is looked at from beside each thing** (`neighbourhoods`): what stands within 30 m of the lowest is let down together from
    just above it, then the lowest of the rest, since a far region is not brought in and far ground is coarse
    (`what_stands_high_over_a_region_far_from_all_else_is_set_down_on_what_is_brought_in_there`). The shapes it may lie on are brought as fine as a look
    down at each thing by itself wants them (`brings_every_shape_wanted`), and no texture is waited for.
  - **What fell more than 20 m is let down again from where it came to**, or it would lie on the ground as it is seen from high up
    (`what_falls_far_onto_hills_lies_where_it_would_had_it_been_let_down_from_close_by`).
  - One `Leadsman` lets all lines of a call down. It holds a `Studio`, and one made for every neighbourhood took 78 s for a hundred things spread
    over 1.4 km where this takes 2.6, in a debug build.
- **What another program wrote is taken up before anything is done to a scene** (`Held::takes`), by
  `takes_up_what_was_written_elsewhere`, so a person with the same scene open in the editor loses nothing and neither does the
  agent (`what_is_saved_is_read_by_others_and_what_others_wrote_is_kept`). Nothing is written before `save_scene`.
- **A save that would leave other scenes behind says so first.** Where an id changed and scenes that place this one still say
  it (`Following`, `editor.md`), `save_scene` is refused with their names until `elsewhere` says `rename` or `leave`
  (`a_save_after_an_id_changed_says_first_which_scenes_still_say_it_and_renames_or_leaves_it_there`). Saved games are the person's
  and lie outside the project, so an agent writes none, and none has to be: they find who is meant as they are loaded (`scene.md`).
- **What is seen and played is what is edited**, saved or not (`seeing.rs`). One stage and one device are kept between captures and
  let go of after two idle minutes, so a server that is left running holds nothing of the graphics card. Before each use the
  stage is given what differs between what it was last given and the document (`follows`), the document's prefabs among it: a prefab
  placed since the stage was opened is not among its own, and playing would refuse it.
- **A capture's `aspect` is all that `--shows` takes** (`OnShow`), where one walks among them: drawn over a still scene once all of it is laid, and over one that plays after two and a half
  seconds of it at the least, which the answer says
  (`a_capture_shows_where_walkers_can_stand_over_a_scene_edited_and_one_that_plays_and_not_after`).
  `sketches` shows what scripts draw and watch (`making.md`), which only a scene that plays has any of.
- **A capture is of 64 frames and says how much grain is left** (`grain_left_in_steps_of_255`, `scene.md`): an agent looks often, so it is not made to wait
  until the picture is clean, but is told not to take grain for a fault of the scene.
- **A scene is played without a device where nothing in it needs one**, through `Scenario::of_what_is_edited` (`scene.md`). Terrain,
  solids shaped by a model, motion, ragdolls and regions need what models bring, so with any of them (`needs_a_stage`) it is
  played on the stage, and where there is no device it is played without them and the answer and its log say so. A game that asks
  to go elsewhere, begin again or be left ends there, and what it asked for is told, not done: nothing is saved by it.
- **`play` takes changes made as it plays** (`changes`, the same as `change_scene` takes, and `changes_after_seconds`, halfway without it): they are
  tried on the document and taken back (`tried`), and the game that plays takes them as it does a person's (`scene.md`). So an agent sees what a change does
  to a game under way, and the scene stays as it was
  (`a_game_that_is_played_takes_changes_by_the_field_and_the_scene_is_left_as_it_was`). The answer says whether the game was still
  going to take them and what it could not take. What proves right is made with `change_scene`.
- **A script handed over as text** runs on an entity of its own for that one play. Scripts are files the agent writes with
  tools of its own, so none here writes one.
- **A material is a file the agent writes with tools of its own too**, so none here makes one: `describe_parts` tells `material` as it tells a part, with how the
  file begins, `read_project` lists those there are, and `change_scene` sets `model.wears`
  (`a_material_written_as_it_is_described_is_among_the_files_and_worn`). The next capture shows it.
- **So is the file of values a project shares**: `describe_parts` tells `values` with a whole example and which file it is, and `read_project` lists under `shares` each value with its kind, its
  range and its hint, those of packs too (`values_a_project_shares_are_written_as_described_and_told_with_the_project`). What a game sets is the part `sets`.
- **One made of nodes is such a file too**: `describe_parts` tells `nodes`, how they are written with a whole example
  (`the_example_told_is_a_material_with_nothing_wrong`) and every sort with what it takes, gives and says (`every_sort_is_told_with_what_it_takes_and_gives`), read from the table the
  editor reads. What is wrong with one is told at its node with the next capture
  (`a_material_is_made_of_nodes_by_its_file_and_what_is_wrong_with_one_is_told_at_its_node`).
- **An effect of particles is written the same way**: `describe_parts` tells `effect_nodes` from the same `Lore` (`mcp/nodes.rs`) the materials are told by, with the sorts an effect
  can be made of and a whole example (`the_example_of_an_effect_is_one_with_nothing_wrong`), and `change_scene` sets `effect.file` and hangs a `value` for what it offers.
- **`show_effect` is where one is checked and looked at** (`mcp/effects.rs`), with no scene, since a scene hides one effect among all else and says nothing of what it offers. Faults are its
  answer and no refusal, each at its node, and need no graphics card
  (`an_effect_is_written_as_described_checked_at_its_nodes_and_told_by_what_it_offers`). With none it tells the emitters, what lets each go, what is offered and how long it plays, and draws it at
  `at_seconds` by what draws it beside its canvas (`an_effect_pictured`, `effects.md`), so an agent sees what a person does. An agent cannot turn the eye by hand, so it says `looked_at` and `metres_down`,
  and is told both back (`an_effect_is_drawn_by_itself_at_a_moment_and_then_plays_in_a_scene`).
- **`check_project` is `laurus check` asked by an agent** (`scene.md`, *What uses a file, and what is broken*): what is broken first, each with its file, line and entity, or who names one file or
  folder. It reads what is saved, so its answer names the scenes that are not
  (`a_project_is_checked_as_it_is_saved_and_who_names_a_file_is_told_without_where_it_lies`). No tool deletes a file.
- **The log of a call comes with its answer** (`Messages`, cleared before each): warnings and errors, and what scripts print.

## What is refused, and what is not said

- **Nothing is fetched from the network**: the Free assets pane (`fetch.md`) is a person's alone, and no tool reaches it.
- **A `Refusal` says what to do next**: what was not found with what is near it (`Near`), and a value that does not fit with
  what the field takes, in the words `part!` declares. A tool that could not do it answers with `isError`, which a model
  reads and mends; a protocol error is for a message or a tool that makes no sense.
- **A path is written from the project's folder and stays in it** (`Held::inside`): no step out, no absolute one, and none
  through a link that leads out, which is told by where the nearest thing that is there truly lies
  (`a_path_out_of_the_project_is_refused_and_nothing_tells_where_it_lies`). The project is named on the command line and by no
  message. A scene is not placed in itself, straight or through another (`would_hold_itself`), since the file it leaves would
  not open.
- **No answer says where on this machine anything lies**: a path holds the person's name, and what is answered goes to
  whoever runs the model. Every text of an answer is gone through (`Held::discreet`): the project's folder is left out, and the
  folders of the person are called by what they are. The tests read every line for it.
