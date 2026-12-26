---
paths:
  - "crates/laurus-editor/src/**"
  - "crates/laurus-runtime/src/reading.rs"
  - "crates/laurus-runtime/src/overseer.rs"
  - "crates/laurus-platform/src/reader.rs"
  - "crates/laurus-atspi/src/grafting.rs"
---

# The editor by keys and read aloud

What a game tells a reader is in `accessibility.md`; this is the editor.

## What is told

- **egui makes the `accesskit` tree**; it goes out with `Oversight`, requests come in with `Around`, and the runtime's
  `Aloud` tells it through the same `Reader`. A tree is asked for only while a reader listens. Only a window opens one.
- A reader's request is done by egui's own id, never a separate way.
- **All one can go to or press has a name** (`every_pane_names_all_that_can_be_gone_to_or_pressed_in_it`): rows by
  `name_inputs`, icons by their hint. Every part's inspector rows are walked with no card
  (`every_field_of_every_part_in_the_inspector_has_a_name`).
  - A field's full text is a hover hint of our own, or egui names the field by it. A number is named by its row,
    never its unit (`without_its_unit_for_a_name`).
  - A hint names an empty field before any row does, so a field with one is named by `named_as`.
  - Pointer catchers use `Sense::CLICK`, unnamed containers are hidden, scroll bars are `titled`.
- **What is painted by hand is told by `aloud.rs`** (`things`, `line`).
- The view says what is chosen and where, anew on change; nothing else tells what is drawn in it.
- A stopped game says where (`Stood::told`), and a mark its condition and fault. The last message is said.

## A game that plays

- **Its panels are a tree of their own under the view** (`played.rs`, `Overheard`, `WHAT_IS_PLAYED`), ids apart from
  egui's, placed in the view's scale (`Placed`).
- **Requests to it are taken out before egui hears them**, as egui goes by number alone. The asker is then in the game
  and has its keys; asks of a stopped game are dropped.
- The reader stands in the game while it has the keys; Escape gives them back, Enter goes in. Settings a game asks for
  take the keys.
- **The game's tree is told after the editor's and stood in only after** (`Grafting`): `accesskit` ends the program on
  focus in a tree not yet given. A new reader is told from the start.
- With several players each picture is a stop saying whose it is and its network; only the keyholder's panels hang;
  F4 passes the keys.
- After Escape the chosen is moved by the usual keys and where it came to stand is said, not while it falls.

## By keys

- **F6 and Shift+F6 go pane to pane, Tab into a pane.** Neither stops at egui_tiles' edges; the F6 pane takes the keys
  for them (`dock/carrying.rs`): Shift+arrow moves an edge, Control carries it among tabs, Control+Shift parts it off,
  Control+Page moves its tab.
- **A pane of many things is one stop**, arrows within (`stop`, `pressed`), Shift takes more, Enter opens. What is
  stood on is what is chosen.
- **Control+arrows moves what is chosen** by the snap step chosen (`editor.md`), one hold one undo step (`begins_a_nudge`): states, clips,
  entities and posed joints, by the view's tool.
- One stop each, with Enter or Delete where it makes sense: what a search in all scripts found (Down or Enter in its field goes
  there, Escape closes it), findings, the rows of the tests, nodes of a material, an effect or a story
  (`A` or Space adds, in a story what the node stood on leads to; wires are joined in the rows beside), curve and colour stops, a playing effect, the tile palette.
- A story tried by hand keeps the focus on what it waits for (`where_keys_stay`), so Enter goes on through it, and tells each
  line. Beginning a voice from its middle is left to the pointer.
- G and Shift+G set down the chosen; with *Along surfaces* (Ctrl+G) arrow steps follow what lies under, one deed
  (`SHARE_OF_A_STEP_CAUGHT_WITHIN`).
- In the tree Control+Right and Left hang and unhang. A row says whether it is hidden or held; its eye and lock are no stop
  of their own (`icon_within_a_stop`), *Hide in the editor*, *Hold in place* and *Show everything hidden* being the keys' way.
- A row of the tree says that it differs from its prefab or was added to it. In the inspector the mark on a field that differs is a
  stop of its own, *Take back …*, whose hint says what the prefab says; what no field shows (a name, a part taken out, what is
  inside) is a list under *Source*, and all four commands are in the palette.
- The view is walked by keys while stood in.
- **Corners of a footing's outline** are each told as a thing in the view (`Corner 3 of 5`); period and comma go on and back
  among them, A adds one after, Control+arrows moves the chosen by the metres step, Delete takes it out, Escape lets it go.
- **A held brush is led by arrows, Space being the stroke** (`panels/guided.rs`), through the pointer's own stroke
  (`Walked`). A ramp is Space at each end, not held. A brush led by keys is never out of sight; the pointer leads again once it moves. Work
  that goes on with Space up says `waits`, which keeps Escape for it (`rooms.md`).
- The list of deeds is arrows, Page Up, Page Down, Home, End, Enter and Escape, each row told done or undone; places of the
  eye are arrows, Enter to go, F2 to rename, Delete to remove. Ctrl+Enter in the tree's search chooses all found.
- Ctrl+F5 holds the game that plays or lets it go, Ctrl+Shift+F5 leads it on by a step, in or out of the game; the buttons
  beside Play and the palette say the same. What a script keeps is told row by row in the inspector.
- The run looked back on is a slider in the view that says the moment and what happened there: arrows go by steps, with Shift
  by frames, Page Up and Page Down by what happened, Home and End to its ends. F7 and F8 do so from anywhere
  (`OF_THE_RUN`), and what strays is said once.
- **Keys that are not a command's are listed in `HELD`** of `shortcuts.rs`, shown in settings; add new ones there, and one
  heard wherever the keys are to `OTHER_EDITOR_CHORDS`, which a tool's key is held against (`tools.md`).
- Menu or Shift+F10 asks for a menu. On a part's band it copies, pastes and puts back the part; the palette says the same
  (*Copy … part*, *Put … part back as made*, *Paste part*, *Replace a file in the scene…*), and Ctrl+V pastes a copied part.
- A changed file stood on in the Git pane is thrown away by Delete, asking first (`changes_worked_in`), not the entity chosen.
- What changed in a scene is one stop: arrows, Page Up, Page Down, Home and End walk it, Right and Left unfold and fold an
  entity (Left on a line goes to its entity), Enter chooses it. Each line says its field, before and after.
- **What is dropped has a way by keys**: materials from menus and inspector rows (`materials.md`), shared values by
  *Shared values* in the palette.
- What is stood on wears the `ring`, painted things too, with its hover hint.
- Pointer only, each with a key way instead: the picker's colour square, drawing lines between states or wires between
  nodes, flat shape corners.

## How it is tested

`reads`, `asks_of` and `stands_on` (`editor/tests/aloud.rs`) are what a test hears, asks and is at. A reader also
walks the editor over the hosted bus of `laurus-atspi` with no window
(`a_reader_hears_the_editor_walks_it_and_presses`).
