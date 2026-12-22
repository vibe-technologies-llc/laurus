---
paths:
  - "crates/laurus-editor/src/**"
  - "crates/laurus-runtime/src/reading.rs"
  - "crates/laurus-runtime/src/overseer.rs"
  - "crates/laurus-platform/src/reader.rs"
---

# The editor by keys and read aloud

What a game tells a reader is in `accessibility.md`; this is the editor.

## What is told

- **egui says the tree and the seam carries it.** Each frame the editor hands what egui made for `accesskit` out with its
  `Oversight`, and what a reader asks comes in with its `Around`; `Aloud` of the runtime tells it through the same `Reader` a
  game's `Reading` goes through. The editor asks egui for a tree only while a reader listens
  (`nothing_is_told_until_somebody_listens_nor_once_nobody_does`). A window opens the reader; a picture, a test and what an
  agent works on open none.
- **What a reader asks is done as egui does it**: focus, a click, a number set, all by the id egui gave
  (`a_button_a_reader_presses_does_what_a_click_on_it_does`), so nothing is done by a way of its own.
- **All one can go to or press has a name** (`every_pane_names_all_that_can_be_gone_to_or_pressed_in_it`,
  `tab_stops_at_nothing_that_has_no_name_and_comes_round_again`), in what opens over the editor too
  (`what_opens_over_the_editor_names_all_that_is_in_it`). A row names what is typed in it through `name_inputs`, an icon by its
  hint. A number is named by its row and never by its unit, which egui takes for its name (`without_its_unit_for_a_name`).
  What only takes the pointer from what lies beneath senses it without taking the focus (`Sense::CLICK`), and a container egui
  gave no name to is hidden from the reader.
- **What is painted by hand is said by `aloud.rs`**: `things` tells each box, bar or tile of a pane as an option of one list, with its name,
  what is chosen and which is stood on, and `line` what is only read. A row of painted costs says its numbers.
- **The view says what is chosen and where it stands**, how far from the eye, and says it anew as it changes while one stays
  in it (`the_view_says_what_is_chosen_and_where_it_stands_and_arrows_move_it`). What is drawn in it is told by nothing else.
- **The last message is said as it comes** (`the_last_message_is_said_as_it_comes`), by the status bar.

## By keys

- **F6 and Shift+F6 go from pane to pane and Tab into what is in one**
  (`f6_goes_from_pane_to_pane_and_tab_from_there_into_what_is_in_it`). Neither stops at the edges between panes, which egui_tiles
  would have.
- **A pane of many things is one stop for Tab**, and arrows go through what is in it (`stop`, `pressed`): the nearest that way in
  a plane, one after another in a list, a page by Page Up and Page Down, the ends by Home and End. Shift takes more in, Enter
  opens. Which one is stood on is what is chosen, so a pane remembers nothing beside it.
- **Control with arrows moves what is chosen**, by what the pointer snaps to, and one hold of the key is one step to undo
  (`begins_a_nudge`): a state on its canvas, a clip along the timeline, an entity in the view. In the view the tool says whether it is moved,
  turned or made larger, along the axis that most nearly runs where the arrow points; with Shift four times as far.
- **In the tree Control and Right hangs an entity under the one above it and Control and Left lets it go again**
  (`an_entity_is_hung_from_the_one_above_it_and_let_go_again_by_keys`); what lies in a folder is moved to another by its menu, *Move into*.
- **The view is walked by keys while it is stood in** (`arrows_turn_the_eye_and_walk_it_while_the_view_is_stood_in`): arrows turn the eye, Shift
  slides it, Page Up and Page Down walk, plus and minus go nearer and further, Enter frames.
- **A menu is asked for by the Menu key or Shift+F10** where one stands
  (`a_menu_is_asked_for_by_a_key_and_what_it_was_asked_of_is_gone_back_to`).
- **What is stood on wears the ring** (`ring`), painted things too, and a hint a pointer would have shown is shown there as well.
- By the pointer alone: strokes on a terrain and tiles, the square of colours in the picker, whose numbers are typed instead, lines
  drawn between states, which their menus make too, and the edges between panes. A played scene's own panels are not told.

## How it is tested

- `reads`, `asks_of` and `stands_on` of `editor/tests/aloud.rs` are what a test hears, asks and is at.
- **A reader reads the editor over a bus of its own** (`a_reader_hears_the_editor_walks_it_and_presses`): the hosted bus of
  `laurus-atspi`, on which the test's own program tells the editor's tree with no window.
