---
paths:
  - "crates/laurus-atspi/**"
  - "crates/laurus-color/src/dichromacy.rs"
  - "crates/laurus-core/src/reading.rs"
  - "crates/laurus-input/**"
  - "crates/laurus-interface/**"
  - "crates/laurus-platform/src/reader.rs"
  - "crates/laurus-render/src/overlay.rs"
  - "crates/laurus-render/shaders/laid.slang"
  - "crates/laurus-runtime/**"
---

# A game for whoever plays it

What a person needs otherwise than the author has it is asked for in Settings and reaches every game with nothing written
for it. The `Accessibility` page holds what is seen, `Controls` what is pressed; larger words are in `interface.md`,
subtitles in `video.md`, crouching in `physics.md`. **What is edited, captured or kept as the picture of a save is as it is
authored**, whatever the person at the machine asks for, but that a save is pictured as it was drawn, without the depth of field
or the smear a person has turned off.

## What is pressed

- **Every action a playing session asks for is bound anew by keys alone, by a pad alone and by a pointer alone**
  (`everything_that_is_bound_is_bound_anew_by_keys_alone_by_a_pad_alone_and_by_a_pointer_alone` goes through them all three
  times and reads them back). The wheel has two sides as any action between two has, so a key turns it by a notch a press.
- **An action has a page of its own.** Its row says all it is bound to; choosing it shows each source to replace or remove,
  one more to add, how it is held and what puts it back. Any number of sources do one thing. Leaving the page stands on the
  row it was opened from.
- **Listening gives up by itself** after `LISTENS_FOR`, since the click that would call it off is itself something to bind
  (`listening_for_a_key_gives_up_by_itself_so_that_no_hand_is_caught_in_it`).
- **A source that already does something else then is said to, and by whom, before anything is bound** (`Clash`): it is used
  here only, shared, or left (`a_clash_is_said_and_a_key_is_taken_from_what_had_it_or_shared_or_left`). Two actions clash in
  one context, or where one is heard whatever is played (`are_heard_together`: the window's, a script's own and those of a game that is being made, `making.md`). On foot,
  flying and at the wheel are never heard at once, and an interface takes its keys from all of them.
- **A key may be held with another** (`Source::Together`, written `ControlLeft+KeyS`): any key, button or trigger held, and
  another or a turn of the wheel struck while it is. Struck so, the second does what the two do together and nothing it
  does alone, until it is let go and struck again, though the first is let go before it
  (`a_key_held_with_another_does_its_own_and_not_what_the_other_does_alone`), and nothing of it is left for what lies below
  (`two_together_that_close_a_menu_do_nothing_to_what_is_below_it`). The one held goes on doing its own. So a key alone and
  one held with another are no clash. A stick is neither, and three are not asked for.
- **What is bound is heard as it is let go**, so that a second may be struck with it (`Picking`); the wheel and a stick at once.
  While one is held the page says so
  (`a_key_held_with_another_is_picked_as_the_second_is_struck_and_kept`).
- **An action is said by what it does** ("Scroll down", "Fly faster", "Steer left") and never by its side (`title_in`,
  `the_wheel_and_what_goes_two_ways_are_said_by_what_they_do`), from the engine's words, in the editor's settings too, where
  the hint says the name a script and a file know it by.
- **What is held is pressed once instead where a person says so**, for each side of each action played
  (`is_pressed_once`, `press-once` in `bindings.toml`, by context). A press turns it over; pressing a side lets go of the one
  against it, so walking back ends walking on. `pressed` is still heard at each press, so what asks for no more than that is
  as it was. Crouching has a setting of its own, shown on its page, since the one who is played says how it is made.
- **How far a stick turns is the person's** (`STICK_SPEED`, `INVERT_STICK`, `STICK_REST`), beside the mouse's. The first is
  a root of what is chosen (`follow_the_stick`), since what a stick turns goes by the square of its lean. All of it is
  applied before taping.
- **Going left or right stays in the row** while the row has something further that way, however far off, and down from a
  tab of the menu goes into its page
  (`a_button_far_off_in_its_row_is_gone_to_before_a_nearer_one_of_another_row`).

## What is seen

- **`HELPED_TO_SEE` parts the colours a dichromat takes for one** (`Dichromacy`), by `HELPED_BY`. Who lacks a cone is worked
  out as Viénot, Brettel and Mollon do (*Digital video colourmaps for checking the legibility of displays by dichromats*,
  1999): in the cones of Smith and Pokorny, the one that is missing is stood in for by the other two so that white and one
  primary of the display, blue for protan and deutan and red for tritan, stay as they are. The published figures come out of
  the published display (`the_cone_that_is_missing_is_stood_in_for_as_vienot_brettel_and_mollon_published`).
- **What is lost is moved to where it is told.** How much the missing cone would have said is added along the primary the
  person does tell apart, with as much light taken off evenly. So grey stays grey, nothing grows lighter or darker, and one
  matrix does it, linear in the light and the same whichever primaries hold it
  (`what_is_helped_is_as_light_as_it_was_and_with_no_strength_what_it_was`,
  `a_colour_is_helped_alike_in_whichever_primaries_it_is_held`,
  `colours_that_look_alike_are_told_apart_the_better_the_stronger_the_help`).
- **It is the last thing done to a picture before it is encoded** (`Helped` of a `Cover`, in `laid.slang`): the world, the
  interface over it, a film and the pictures between two drawn alike, in the light of the display, brought back to what
  the display shows as any colour is
  (`colours_are_corrected_in_the_world_and_over_it_alike_and_nothing_is_touched_where_none_are`). In the editor it is over
  the played world alone and not over the editor.
- **A colour is named by what it means as a style** (`interface.md`, *Styles*), and its `otherwise` is another style that has the
  last word over it for whoever asked for colours to be parted (`Sees`): danger is then blue, or larger, and not only
  moved (`a_style_says_by_another_what_it_means_to_whoever_sees_colours_otherwise`). A script takes such a colour with
  `colour_seen` for what wears no style, a sprite or a decal
  (`a_script_takes_a_colour_by_what_it_means_as_whoever_plays_is_shown_it`). `struck-hard` of `scenes/looks.toml` shows it. In
  the editor what is edited is as it is made
  (`who_asks_for_colours_to_be_parted_is_shown_what_styles_say_otherwise_while_playing`).
- **Off, nothing is drawn otherwise**: no pass is added and no number changed
  (`what_is_drawn_with_nothing_laid_over_it_and_no_correction_is_what_is_drawn_alone`).
- **What a text names by an action follows who binds it anew** (*Words that name a key* in `interface.md`), so no text need say a key a person moved.
- **Less motion** (`CALM`) leaves nothing of the interface sliding, growing or shaking: it stands at once where it was
  going, and only fades (`at_without_moving`). How long an ease takes stays as it is, so what a script waits for comes when
  it did. A view that moves as a body does (`physics.md`, *Through the eyes*) stands still too, and `VIEW_MOVES` beside it says
  how much it moves otherwise. What a script shakes by `jolt` is
  kept still by it, one that shakes a camera by its own hand asks `moves_less` first. What was asked is in `Pointing`
  and so on the tape (`a_panel_only_fades_where_a_person_asked_for_less_motion_and_scripts_are_told`).
- **A person turns off what a game's camera blurs** (`DEPTH_OF_FIELD`, `MOTION_BLUR`, *What a person says* in `lens.md`), whatever the
  game asks, and `CALM` takes the smear of what moves away by itself. What their own turning smears is off until they choose it.
- **Words that stand over the world are backed** where a person asks (`BACKED`): by black, or by white under dark letters,
  wherever what the words stand on hides less than `ENOUGH_OF_A_GROUND` of what is behind
  (`words_with_nothing_behind_them_are_backed_where_a_person_asks_and_no_others_are`). It is drawn and never laid out, so
  nothing moves for it.

## Reaching the settings

- F10 and Guide open Settings from anywhere. A person with a pointer alone is offered them by the game's own menu, through
  the verb `open_settings`, as `scenes/menu.toml` does
  (`the_sample_menu_opens_the_settings_for_whoever_has_a_pointer_alone`). In the editor's play mode the editor's open.

## What is told to a screen reader

- **What is on the screen is told as data, a `Reading`** (`laurus-core`, as the interface and the backend are blind to one
  another): the parts one could read or press, what each is (`Is`), its name, what it says now, where it lies, what it holds,
  the one stood on, the language and the way it runs. `Interface::reads` makes it of what was laid out last, so a game's panels
  and the settings menu are told alike and in the language they are shown in. Speech is the reader's own affair.
- **A button is named by the author's word, else its words, else the words beside it.** `called` of a `panel` (`called_key` in
  every language) is that word, shown in the inspector: a button that is only a picture needs one, and a panel, a picture or a
  bar is told only if it has one. Where a button is called something and also says something, the second is what it is set to
  (`what_is_shown_is_told_by_its_kind_its_name_and_what_it_says`). A row of words and one slider needs nothing said
  (`the_sample_menu_is_told_to_a_reader_and_gone_through_by_one`).
- **An option is told with whether it is chosen**, as one of a list where it lies in one that dropped down and as a tab where it opens a page; what opens a list says whether it is open
  (`options_are_told_with_which_of_them_is_chosen`). **The word that comes over a button is told as its description** (`described`) whether or not it has come
  (`a_word_comes_for_whoever_goes_by_keys_and_is_told_as_a_description_before_it_does`), and what can be picked up says so there. While something is carried the places are told in its stead, each with whether it takes it as soon as that
  is known, and a reader carries a thing by choosing it and then the place (`the_satchel_is_told_to_a_reader_and_gone_through_by_one`).
- **A panel that says nothing is passed over** and what it holds is told in its place
  (`a_part_is_told_inside_what_holds_it_and_what_says_nothing_is_passed_over`). What is hidden or faded out is not told; what
  a list has scrolled out of sight is.
- **`speaks_up` has a panel spoken as it appears or changes**, wherever one stands: for what a game says once (a warning, what
  was found). Settings uses it for what it waits for and for a clash. It is never for what counts or ticks.
- **A field of several lines is told as one, line by line** as a person broke them, so a reader goes by those and says on which the caret is; where a
  wide one was wrapped is not told (`a_box_of_several_lines_tells_each_as_a_run_and_where_among_them_one_stands`).
- **A secret is told as dots**, as many as are drawn
  (`a_box_one_types_in_tells_its_words_what_is_chosen_of_them_and_never_a_secret`).
- **What a reader asks is done as a hand would** (`Asks`): stand on it, choose it, set it, a step more or less, write into it,
  for buttons alone (`nothing_is_asked_of_what_is_no_button_or_is_not_shown`). In a game it is a `Stroke` by the stable id, so
  it is on the tape like a key; in Settings it goes to the menu (`a_reader_goes_through_the_menu_and_changes_what_it_holds`).
  A page of Settings built anew tells its parts under other ids (`told_as`), so nothing meant for one page reaches another.
- **`Reader` of `laurus-platform` is the seam and `laurus-atspi` fills it on Linux**, by AT-SPI through `accesskit_unix`. A
  thread of its own compares and tells, at most once in `BETWEEN_TELLINGS` and always the latest, so no frame waits for a bus.
  The adapter speaks only once the desktop says a reader is on; until then `is_listening` is false and a frame does nothing
  but ask it (`Aloud`), and where there is no bus nothing is ever told.
- **What the one stood on is set to is spoken as it changes**: AT-SPI has a value for numbers alone, so the words are part of
  the name, announced while one stays on it and not as one comes to it
  (`a_change_of_what_one_stands_on_is_spoken_and_coming_to_it_is_not`).
- **Only a window opens a reader**: the `laurus` command's (`told_to_a_screen_reader`) and the editor's, which tells a tree of
  its own and that of a game it plays under it (`editor-aloud.md`); captures and tests open none on the person's bus. The bus is the person's own session: the title and what is on the screen go to it and nowhere else.
- **The hosted test starts a bus, `at-spi-bus-launcher` and the registry of its own** in a scratch folder and reads a game
  through `busctl` as a reader would (`a_reader_hears_a_game_and_plays_it`), touching neither the person's bus nor their
  settings. All of it, and the game, goes with a test that is done or killed
  (`a_hosted_machine_of_a_reader_is_gone_with_a_test_that_is_killed`; `platform.md`, *Testing a window*).
  `LAURUS_HOSTED_READER=skip` passes over it.
- **The keyboard on the screen is told over the game while it is up** (`reads_the_game`), as it comes, its signs by their names
  ("Question mark") and Shift as ticked or not. What a reader presses on it types as the pad does, as `Strokes`, so a tape
  needs no keyboard (`the_keyboard_on_the_screen_is_told_to_a_reader_and_typed_on_by_one`).
- Not told: subtitles, which are heard, and labels' places in the world. What `Captions` shows beside them is told, at once as it
  comes: how many want to skip a cutscene (`cutscenes.md`).
