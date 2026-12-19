---
paths:
  - "crates/laurus-interface/**"
  - "crates/laurus-runtime/**"
  - "scenes/**"
---

# The interface of a game

What a game shows over its world is entities of the scene with the parts `panel`, `words`, `picture`
and `button`, and what a button can be: `tick`, `slider`, `field`, hung from each other as anything else is. So the inspector edits them, scripts change them
(`me.words.says = "3 left"`), prefabs carry them (`scenes/menu.toml`), and they are saved and migrated
like the rest. `laurus-interface` lays them out and draws them as triangles of one sheet; it knows
the scene and neither the renderer nor a device. `interface.rs` of `laurus-runtime` joins the two.

## Player settings

- F10 or the pad guide button opens Settings in a playing session, including an exported
  game. Its `Menu` lays out its own world and sheet over the scene. The scene stops
  advancing and lets go of the pointer while the menu takes input. Navigation uses
  `among_buttons` with its original bindings so a player can always undo a change.
  Escape backs out of capture before it closes the menu.
- Both menus read the same `Setting` declarations for labels, bounds, choices,
  defaults and storage. Graphics chooses a fixed tracing resolution, upscaler,
  frame rate limit and whether the window fills the screen. Native AA is the default. Audio takes its groups from `Volumes`.
  Controls lists actions and their directions from the running game, how strongly a pad shakes
  (`RUMBLE`) and whether crouching is held or pressed once (`CROUCH`), which until a person
  chooses is as the one who is played has it.
  `the_game_menu_takes_the_keys_and_keeps_what_was_chosen` exercises a hosted session.
- **Controls offers to name each pad the system does not know** (`platform.md`), and only those.
  `Naming` walks through the pad part by part and is the same in both menus. It is told by
  where a button is. It goes on by the keyboard alone, since the pad cannot be asked
  (`HOW_TO_GO_ON`), and nothing is kept until the end
  (`a_pad_that_is_not_known_is_named_from_the_controls_page`).

## Where things stand

- **A length is a share of the screen's height**, 1080 of them down it, so an interface takes as much
  of every screen (`an_interface_is_as_large_a_share_of_every_screen`). Letters are rasterized at the
  size they are shown, never scaled.
- **A panel holds what hangs from it** `down`, `across` or `over` each other, in the order of `rank`
  and then of ids; `gap` between them, `within` its own edge, `apart` around it. It is as large as what
  it holds unless it says `wide`, `high` or a `share` of the room, and one that `fills` takes what the
  others leave. What has no panel above it stands over the whole screen where `stands` says.
- **Laying out is arithmetic over plain blocks** (`laid.rs`): sizes from the inside out, then places
  from the outside in, words measured in the room they are given. It is done anew each time, and only
  shaping is remembered, for as long as a line is shown.
- **What is drawn is one list on one sheet** (`Sheet`): letters, rounded corners and a white texel,
  packed on shelves. A full sheet starts over larger, and the list is drawn again.

## Pictures

- **A `picture` is a PNG or a JPEG**, shown in the shape it has within its panel and as large as its
  pixels, `times` so many, where the panel names no size. With an `edge` it is cut in nine: the
  corners keep their size and what is between them stretches over the whole panel, so a frame fits any
  panel (`a_sliced_picture_keeps_its_corners_and_stretches_what_lies_between`).
- **It is read, decoded and halved to a pixel on a thread of its own** (`Bringing`), a sheet each, and
  shown when it has come, so no frame waits for one; a capture waits for all. Its texels are
  multiplied by what they cover before they are halved, so what is clear lends no colour to an edge.
- It is followed as it is written again, and packed with a project, as a font is.

## Labels

- **A `label` makes a panel stand where its entity is seen**, its `stands` saying which point of the
  panel is there: `bottom` stands it on the point. It is laid out by what the eye sees, drawn before
  the panels of the screen and the farthest first, fades out over the last fifth of what it
  `reaches`, and is not there behind the eye. It keeps its size however far it is.
- **One that `hides` is hidden pixel by pixel** by what the picture has nearer than its entity
  (`ahead` of a `Piece`), which is the G-buffer's word and not physics': it costs no ray and is
  right for what has no solid. A button in a label is chosen though it is hidden.
- `the_interface_hears` places labels by the entity that is watched, so a flight without one has no
  buttons in the world.

## Buttons

- **`the_interface_hears` once a frame, in `Sense`**, laying the interface out itself for the screen
  `Pointing` names, so a tape, which holds what was pointed at, plays a menu again without a picture
  (`a_button_is_chosen_where_the_pointer_presses_and_the_same_way_when_played_again`).
- **While a button that `is_on` is shown, the context `interface` is above every other**: arrows,
  the pad and its left stick go to the nearest button that way, Enter, Space and `PadSouth` choose,
  and a press of the pointer chooses what is under it. It takes the push and the wheel as well, so
  nobody looks around behind a menu, and the pointer is let go meanwhile. Other keys go on reaching
  the game.
- **A button chosen `tells`** its entity and everything it hangs from, by the hook `told` with the
  button as `with_it`, so the script of a menu hears all of its buttons. Rust reads `Chosen`.

- **A way that is held goes on**, after 0.4 s and every 0.09 s (`Going`), by the time that passed outside the
  game (`Clock::passed_outside`), since a menu is used while the game stands still.
- **What lies the way one goes is nearest by the gap beside it**, not by its middle, so a narrow button under a
  wide one is not stepped over.

## What a button can be

`tick`, `slider` or `field` beside a `button` says what choosing it does; the button still `tells` once it has
changed, and the script reads the value off the part: `with_it.slider.at`, `with_it.tick.is_ticked`,
`with_it.words.says`.

- **A `slider`** is dragged, also past its ends, and moved by its `step` with left and right, which then do not
  leave it.
- **A `field` holds what is typed in the `words` beside it**, at most `most` letters, its `hint` standing there
  while it is empty, and dots in place of what `is_secret`. Choosing it begins typing; Enter or choosing
  something else ends it and tells, Escape gives back what stood there and tells nothing.
- **While one types, no key is heard by any context** (`Controls::keys_are_typed_with`), the menu's own
  and the window's included, and what is still held when it ends stays unheard until it is let go
  (`what_is_typed_into_a_box_is_heard_by_nothing_else_and_typed_again_when_played_again`). What is typed
  reaches the game as `Strokes`, beside `Pointing` on the tape.

## Lists

- **A panel that `scrolls` is cut to its inside** along the way it holds, `at` so far from its start, and is as
  long as it says, or as its room where what it holds is longer. Everything below it is cut, by
  arithmetic on the corners, and nothing is shown twice.
- The wheel moves the innermost list under the pointer, and going through its buttons brings the next into
  sight. **The buttons of a list come before those beside it**: what is cut off lies over them otherwise
  (`a_list_longer_than_its_room_follows_what_is_chosen_and_hides_the_rest_from_the_pointer`). The
  pointer finds only what is seen.

## How it is seen

- It is laid over the world at reference white, under the editor's panels (`render.md`), in windows,
  captures and the viewport alike, in the world's own area. A debug view leaves it out, and the editor
  can.
- Colours are authored in the working space and drawn in BT.709, eight bits each, as the editor is.
- **Letters are shaped by `cosmic-text`** and come from Inter and two fonts of signs built in,
  or from the file `words` names in `font`, found as a model is. A font that is missing or none is
  said once in the log and stood in for.
