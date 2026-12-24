---
paths:
  - "crates/laurus-interface/**"
  - "crates/laurus-runtime/**"
  - "scenes/**"
---

# The interface of a game

What a game shows over its world is entities of the scene with the parts `panel`, `words`, `picture`,
`bar` and `button`, and what a button can be: `tick`, `slider`, `field`, an `option` of a `choice`, hung from each other as anything else is; `aside` lifts a panel out beside its button,
and `drags` and `takes` let what a button holds be carried (*What menus are made of*). So the inspector edits them, scripts change them
(`me.words.says = "3 left"`), prefabs carry them (`scenes/menu.toml`), and they are saved and migrated
like the rest. `laurus-interface` lays them out and draws them as triangles of one sheet; it knows
the scene and neither the renderer nor a device. `interface.rs` of `laurus-runtime` joins the two.
`scenes/heads-up.toml` shows what a game is played under: shares and numbers that follow a script, a compass, a name over
an entity, numbers that rise where something was struck, a world that stops for a moment at the hard ones and a view they jolt, a map from above and a mirror, every look of them from the styles of `scenes/looks.toml`.
`scenes/satchel.toml` shows what a menu is made of: pages, a list that drops down, one of several, things carried between slots, a word over each, a field of several lines and a pointer of its own.

## Player settings

- F10 or the pad guide button opens Settings in a playing session, including an exported
  game. Its `Menu` lays out its own world and sheet over the scene. The scene stops
  advancing and lets go of the pointer while the menu takes input. Navigation uses
  `among_buttons` with its original bindings so a player can always undo a change.
  Escape backs out of capture, then of an action, before it closes the menu; F10 and Guide close it from anywhere.
- Both menus read the same `Setting` declarations for labels, bounds, choices,
  defaults and storage. Graphics chooses a fixed tracing resolution, upscaler and
  says beneath it what runs now in full (`upscaling.md`), the model of DLSS,
  frame rate limit, whether the window fills the screen, whether pictures may tear and latency is kept low (`scene.md`),
  and the language a game speaks (*Words in every language*). Native AA is the default. Audio takes its groups from `Volumes`, and what sound is heard through (`sound.md`).
  Controls lists actions and their directions from the running game (`accessibility.md`), how far a mouse and a stick turn, how strongly a pad shakes
  (`RUMBLE`) and whether crouching is held or pressed once (`CROUCH`), which until a person
  chooses is as the one who is played has it. Accessibility holds how large words are (below), subtitles and their size
  (`video.md`) and what `accessibility.md` says of colours, motion and words over the world.
  `the_game_menu_takes_the_keys_and_keeps_what_was_chosen` exercises a hosted session.
- **A page of the game's menu scrolls** where it holds more than it shows, as Graphics does. A row is as high as `HIGH`,
  and what is said and not chosen, as why a setting is unavailable or what upscales, breaks into more lines where it is
  long, so nothing is cut at any size of words.
- **Controls offers to name each pad the system does not know** (`platform.md`), and beside them, under a heading of
  their own, each one it does know, with the quieter choice to name it again. `Naming` walks through the pad part by part
  and is the same in both menus and for both kinds. It is told by where a button is. It goes on by the keyboard alone,
  since the pad cannot be asked (`HOW_TO_GO_ON`), and nothing is kept until the end
  (`a_pad_that_is_not_known_is_named_from_the_controls_page`). A pad that is named has `Forget` beside it, which for
  a known one goes back to the driver's layout
  (`a_pad_that_is_known_is_named_again_and_forgotten_from_the_controls_page`).
  No button of a pad gives up a naming, since the driver's idea of Guide may be the very button asked for: Escape and F10 do
  (`a_pad_button_the_driver_calls_guide_is_an_answer_and_does_not_give_up_the_naming`).

## Where things stand

- **A length is a share of the screen's height**, 1080 of them down it, so an interface takes as much
  of every screen (`an_interface_is_as_large_a_share_of_every_screen`). Letters are rasterized at the
  size they are shown, never scaled.
- **A panel holds what hangs from it** `down`, `across` or `over` each other, in the order of `rank`
  and then of the scene, by `order` and id (`scene.md`,
  `panels_of_one_rank_stand_in_the_order_of_the_scene_and_a_rank_comes_before_it`); `gap` between them, `within` its own edge, `apart` around it. It is as large as what
  it holds unless it says `wide`, `high` or a `share` of the room, and one that `fills` takes what the
  others leave. What has no panel above it stands over the whole screen where `stands` says.
- **Laying out is arithmetic over plain blocks** (`laid.rs`): sizes from the inside out, then places
  from the outside in, words measured in the room they are given. It is done anew each time, and only
  shaping is remembered, for as long as a line is shown.
- **What is drawn is one list on one sheet** (`Sheet`): letters, rounded corners and a white texel,
  packed on shelves. A full sheet starts over larger, and the list is drawn again.

- **What hangs from the top of a prefab hangs from what that hangs from**, where the top itself shows nothing (`held_by`),
  so a row placed in a list is laid out in the list
  (`what_is_brought_says_what_it_was_given_and_is_laid_out_in_the_panel_it_hangs_from`).

## Styles

A look is written once and taken by many: a style **is an entity** with the part `style`, whose other parts say how what
wears it looks, and `wears` names it.

```toml
[entities.look]
from = "looks.toml"

[entities.health-bar]
wears.style = "look/health"
panel = {}
bar.share = 0.5
```

- **It lives in the scene, or in a file many scenes place as a prefab**, so it needs no format, no editor and no reload of its
  own: the inspector edits it, a rename follows it, scripts change it (`let title = find("look/title");
  title.words.size = 40.0;`) and a file written again is taken up as any prefab is. It is looked for beside its wearer first
  and then outward, as every id is (`a_style_is_looked_for_beside_its_wearer_first_and_then_outward`), and is shown nowhere
  itself.
- **A style fills only what its wearer has and leaves unsaid.** The parts are the wearer's: a style with `words` gives none to
  a wearer without them. The fields are the `looks` a part is declared with (`scene.md`): sizes, colours, fonts, how things are laid. What
  a thing is, and what changes as a game goes on, is never taken: what words say, a share, `shown`, `rank`, what a button
  tells (`what_a_wearer_is_and_not_how_it_looks_is_never_taken_from_a_style`).
- **What a wearer says is its own, though it is what the engine has unsaid**: `opacity = 0.0` over a style of 0.6 is clear
  (`a_wearer_that_says_what_the_engine_has_unsaid_keeps_it_over_its_style`). `Spelt` is what remembers it (`scene.md`). A
  field that may be nothing says so over a style with `wide = { nothing = true }`, and is then as wide as what it holds
  (`a_wearer_that_says_nothing_is_not_as_wide_as_its_style_says`): a script with `me.panel.wide = ()`, the inspector with the box
  of the field, and a style over the one it rests on.
- **It is put on in the copy that is laid out** (`Worn`), as a followed share is, from the world each time. So a style changed while
  edited or played changes every wearer at once, and what is authored and saved never holds a word of it
  (`a_style_changed_in_one_place_changes_every_wearer_at_once_and_none_of_them_as_written`,
  `a_style_changed_in_the_editor_changes_every_wearer_and_nothing_of_them_is_written`). A script reads of a part what is
  written there, not what its style gives.
- **A style's `otherwise` is another style that has the last word over it** for whoever asked for colours to be parted
  (`accessibility.md`), whether it is worn itself or rested on; what that one leaves unsaid is as it was. It is one deep: what it
  rests on itself is not asked. One that is missing is said as any other is.
- **A style `rests_on` another**, which says what it leaves unsaid, at most `MOST_STYLES_RESTED_ON` deep. One that is missing, is
  no style, rests on itself or on too many is left out from there on: it is said once in the log (`SaidUnworn`) and its wearer is
  shown with what was found before it, or as written
  (`a_style_that_is_missing_or_none_or_rests_on_itself_is_said_once_and_its_wearer_shown_as_written`,
  `styles_rest_on_so_many_others_and_no_more`). What hangs in a prefab is known by its place in it (`Wearer`), so a prefab
  brought in again and again says it once for all its copies, until one of them has its style
  (`a_style_every_copy_of_a_prefab_lacks_is_said_once_until_one_has_it_and_lacks_it_again`).

## Larger words

- **A person asks for words larger than they were made** (`WORDS`, up to twice): every word, button, label and box of a
  game and of its settings menu. `Interface::writes_larger` takes the factor, and letters are shaped and rasterized at the
  size they then have. Only words grow; the world and pictures stay as they are.
- **The layout follows.** What is as large as what it holds needs nothing, and a panel that says a size grows by what its
  larger words lack of it (`grown` in `laid.rs`): words keep up to `AIR_AROUND_WORDS` of the slack they had, what ran over
  before runs over by as much, and nothing grows past the screen
  (`a_panel_grows_by_what_larger_words_lack_and_no_farther_than_the_screen`). A `share` stays the share it says, its words
  broken into more lines. At the size they are made nothing is laid out differently.
- **What `fills` a row beside others parts it by what larger words need** (`shared_by_need`): each gets as much as the next, but
  for one whose words would run over, which takes it from those with room to spare. Where nothing is larger, or all of them
  together lack room, it is parted evenly
  (`buttons_that_share_a_row_part_it_by_what_their_larger_words_need_and_evenly_otherwise`).
- **What a panel came to in a room is remembered within one `Laying`** (`grown_to`) while words are larger, since growing
  works a panel out several times and each would work out all inside it again
  (`larger_words_are_asked_for_in_proportion_to_the_panels_however_deep_they_are`).
- **The factor is in `Pointing` and so on the tape** (`words_are_larger_by`): a button is pressed where it stood for the
  person who pressed it, whoever plays the tape again
  (`a_button_under_larger_words_is_chosen_where_it_stands_then_and_the_same_way_when_played_again`).
- **What is edited or captured is as it is authored**, whatever the person at the machine reads best
  (`words_are_larger_in_what_is_played_and_as_they_are_written_in_what_is_edited`).
- The menu is written anew as the setting changes and brings what is chosen back into sight, so the setting is undone
  from where it was made (`the_menu_itself_is_written_larger_as_it_is_chosen_and_stays_on_the_screen`).

## Pictures

- **A `picture` is any file a texture is read from**, a PNG, a JPEG, a WebP, a KTX2 or a DDS (`Coloured::seen_in`), its blocks unfolded
  to pixels since the overlay reads no others (`a_panel_shows_a_ktx2_as_it_shows_the_picture_it_was_made_of`); one of
  two channels is no picture and is refused. It is shown in the shape it has within its panel and as large as its
  pixels, `times` so many, where the panel names no size. With an `edge` it is cut in nine: the
  corners keep their size and what is between them stretches over the whole panel, so a frame fits any
  panel (`a_sliced_picture_keeps_its_corners_and_stretches_what_lies_between`).
- **It is read, decoded and halved to a pixel on a thread of its own** (`Bringing`), a sheet each, and
  shown when it has come, so no frame waits for one; a capture waits for all. Its texels are
  multiplied by what they cover before they are halved, so what is clear lends no colour to an edge.
- **One of colours past sRGB keeps them** (`Held::PastBt709`): the overlay is blended along the sRGB curve carried on past
  one and below zero (`color.md`), so such a picture is a sheet of half floats in that curve and shows as wide as the display goes
  (`a_panel_of_a_tagged_picture_looks_as_one_of_the_same_colours_in_srgb`). Any other stays bytes. An icon is
  given to the compositor as sRGB, the nearest there is.
- It is followed as it is written again, and packed with a project, as a font is.
- **`save:<slot>` is the picture beside a save** (`picture_meant`, `scene.md`): looked for in the game's own saves and nowhere else,
  never packed, and read again as its slot is saved again.
- **A picture is tinted by its `colour`**: every corner of it carries the colour, and the overlay multiplies what it samples by it.

## What another eye sees

A panel with an `eye` shows the world as it is seen from another entity, a map, a mirror or a screen somebody watches:

```toml
[entities.above]
parent = "someone"
place = { at = [0.0, 24.0, 0.0], pitch = -90.0 }
view = { field = 36.0 }

[entities.map]
panel = { stands = "top-right", wide = 260.0, high = 260.0 }
eye = { of = "above", every = 2 }
```

- **It sees from the entity its `of` names**, looked for beside the panel first and then outward, by its `view` or as a plain one
  there, so what the eye follows is said by what it hangs from
  (`a_panel_shows_what_is_seen_from_something_in_the_scene_wherever_that_goes`). One named wrongly shows its panel alone and is said
  once in the log (`EyesOfPanels`).
- **It is laid as a picture is, but always fills the inside of its panel**, whose shape it takes: 320 by 180 where the panel says no size.
  A `picture` beside it, with no file, says how it is tinted, seen through, filled by a share and turned, and a style gives both
  (`a_panel_with_an_eye_is_filled_by_what_is_seen_and_worn_as_a_picture_is`). `flips` turns it over as a mirror does.
- **What it costs is the game's to say**: `times` how many pixels it draws for each it is shown on, a side, `every` one frame in how many it is drawn
  anew, and `lit` by what. Left unsaid it is as sharp as the panel, drawn each frame and lit by raster.
- **It is closed where nothing of it is seen**: hidden, faded to nothing, of no size or scrolled out of its list
  (`an_eye_is_open_only_where_something_of_it_is_seen`,
  `an_eye_scrolled_out_of_its_list_is_closed_and_a_mirror_turns_over_what_it_sees`), and while an aspect of the picture is looked at.
- **A panel that grows or shrinks keeps the size its eye was drawn at until it has stayed one frame** (`Sizes`), or every frame of an
  easing would begin the eye anew.
- **It sees the world and nothing laid over it**: no interface, no outline, and so never the panel it is shown in (`render.md`, *Other eyes*).
  It meters its own exposure, or keeps the one its `view` says. Regions, ground, plants and textures come for it as for who plays, and
  a capture waits for them.
- **Where one joined another's world** an eye far from who plays sees only what the host tells them of (`net.md`).

Measured in release beside other work, half of 120 frames below each number, as the card's time for one eye that goes slowly forward,
on an RX 9070 XT:

| | 256x256 | 480x270 | 960x540 | 1920x1080 |
|---|---|---|---|---|
| Sponza, rasterized | 0.40 ms | 0.43 | 0.56 | 1.0 |
| Sponza, traced | 0.99 ms | 1.4 | 3.8 | 13 |
| Bistro by night, rasterized | 0.18 ms | 0.22 | 0.39 | 1.1 |
| Bistro by night, traced | 1.3 ms | 1.8 | 4.7 | 17 |

So by raster is the default, and one frame in two for a map halves what is little already: `every` is for what is traced or large. A
frame in between costs the read of a picture and nothing else. Of memory a rasterized eye holds 90 to 200 MB whatever its size, 64 of them the cascades of
the sun and 64 the atlas of the lamps, and a traced one 21 to 46 MB as small as these. Cascades of 512 texels for a small
eye were tried and passed over: the shadows on a map from 24 m up were gone but for a smudge.

## Shares

- **A `bar` is filled by its `share`** and has none of a `slider`'s handling: it is no button, has no knob and is not dragged.
  Its `way` is `across` from the left, `down` from the top, `up` from the bottom, or `around`, a ring lit clockwise from the top.
  It fills its panel's inside, or is as large as a plain one where the panel names no size: 200 long and `thick` across, or a
  ring 64 across whose band is `thick`. Its `ground` lies under it at `ground_opacity`, and what is filled of it `shines`
  (`a_bar_alone_is_as_large_as_a_plain_one_and_lit_as_far_as_its_share`).
- **A ring is triangles on the one sheet**, over its white texel, in steps of about four pixels round, and both its edges fade
  over a pixel, so it is smooth without a texture of its own (`a_ring_is_lit_around_from_the_top_as_far_as_its_share`).
- **A `picture` is cut to its `share` of itself** the same four ways, `around` being a cooldown's sweep from the top. The cut is
  of the whole the picture covers, so one cut in nine and one that `points` are cut alike
  (`a_picture_is_cut_to_its_share_across_down_up_and_around_and_tinted_by_its_colour`).
- A share below 0, above 1 or not a number at all is held to 0 to 1 where it is drawn (`a_share_out_of_its_range_is_held_to_it`).

## What a part follows

- **`follows` binds what an entity shows to a variable its script keeps**, `follows = { variable = "health", most = 100.0 }`:
  the share of its `bar` and of its `picture` is where the value stands between `least` and `most`. They may be the wrong
  way round, for what empties as the value grows
  (`what_follows_a_value_shows_its_share_between_least_and_most_and_no_more`).
- **The script is the entity's own, or the nearest it hangs from that keeps a variable of that name**, so the bars of a
  panel follow the panel's script, or that of the player the panel hangs from
  (`a_bar_follows_what_the_script_above_it_keeps_from_frame_to_frame`).
- **What is followed is read and never written.** `the_interface_follows` reads every value once a frame, after the scripts,
  and hands the shares to `Interface::follows`. Laying out puts each in place of the authored share in its copy of the part,
  so what is authored, saved and edited stays as it was
  (`what_a_part_follows_is_shown_in_place_of_its_share_and_never_written_into_it`). The binding is a part, so the inspector
  edits it and a scene keeps it (`a_bar_written_with_its_scene_follows_the_same_value_once_it_is_read_again`). Beside a
  `layer` of music the same share is how much of it is heard (`share_followed_by`, `music.md`). Where
  nothing is played, as in the editor, a part shows its authored share.
- **While a scene opens, `opened` is how far it has come** (`scene.md`): in the panel a project shows then,
  `follows = { variable = "opened" }` fills a bar or a picture by that share, from 0 to 1. Nothing else is kept then, so what
  follows another name is said once and shown as nothing
  (`what_follows_the_opening_shows_how_far_it_has_come_and_what_follows_anything_else_nothing`).
- **A value that is missing or no number is said once and shown as nothing**: no script keeps it, or it is text, a list,
  `()` or not finite. `Following` remembers what was said until the value is found again, and the share is none meanwhile
  (`what_no_script_keeps_or_is_no_number_is_said_once_and_shows_nothing`).
- **The `words` beside it say the value as `writes` puts it**, `{}` standing for the number: `writes = "{} left"` reads
  `12 left`. It is a whole number unless it says a number of `decimals`, up to six, and a value that rounds to nothing is
  never written with a minus. `writes` is `{}` unless said, so words beside a `follows` say the bare number; an empty one
  leaves them as written, for a caption beside a bar. What is missing says nothing at all
  (`followed_words_say_the_value_as_they_are_written_to`). The words are put in place of `says` in the copy laid out, as a
  share is, so what is authored never changes (`followed_words_say_what_they_are_given_in_place_of_what_is_written`).
- **A number counts toward its new value** where the part `counts_over` some seconds: each time the value changes, what
  is shown eases from where it stands to the new value by the curve `eases` names (`out` unless said), and lands on it
  exactly. The share of a bar or a picture beside it counts the same way. It goes by the game's clock, so it stands still
  while the game is paused, and a value found again after it was missing is shown at once
  (`followed_words_are_written_as_the_part_says_and_count_up_to_land_on_the_value`). While a scene opens nothing counts.

## Words in every language

- **Words are looked up where a part says a `key`, and plain where it does not.** `words.key` stands beside `words.says`,
  `field.hint_key` beside `hint` and `panel.called_key` beside `called` (`accessibility.md`), so what a scene has said all along is shown as written in every language
  (`a_scene_written_before_there_were_tables_is_laid_as_it_was_in_every_language`,
  `words_by_a_key_follow_the_language_and_words_as_they_are_written_do_not`). A key was not hidden in a sign at the start
  of `says`, since a text could then begin with it by chance.
- **A table is one text file a language**, `words/<code>.toml` (`WORDS`, `file_of`), read as every authored text is
  (`Vocabulary`): `laurus = "words"`, `version = 1`, then keys. A table of names holds more keys, joined by dots:
  `[stall]` with `title` is `stall.title`. It is looked for beside the scene, in the project, then in each pack at
  `packs/<name>/words/`, and the nearest that has a key says it, so a pack brings words and a game may say them otherwise
  (`a_table_beside_the_scene_is_heeded_before_its_projects_and_that_before_its_packs`). It is not looked for among the
  person's `sources`, where an export would not find it. Tables are watched and read again off the frame
  (`WordFiles`, `a_table_written_again_or_anew_is_read_while_the_game_goes_on`). One key that makes no sense is left out and
  told of, and a table too large or none at all is left out whole
  (`a_table_that_makes_no_sense_or_is_too_large_is_left_out_and_the_others_are_read`).
- **The language is the person's** (`LANGUAGE` of the Settings, or the system's), and Settings offers only those the game
  or its subtitles have. `project.toml` says which one the game is made in, `language = "en"`, English unless said. While a scene is
  edited, and for a picture of `laurus capture`, that is the one spoken; `--language` and the viewport ask for another
  (`SpokenIn`).
- **The language of the voices is a row of its own** beneath it, there only in a game whose voices are in several (`sound.md`, *In the language that is spoken*).
- **A key the language lacks is said in the one the game is made in, then in English, then in any that has it**, and one no
  table has is shown as `says`, or as the key itself where that is empty. Never nothing, and each is told of once
  (`a_key_one_language_lacks_is_said_in_the_one_the_game_was_made_in_then_english_then_any`,
  `a_key_no_table_has_shows_what_is_written_or_itself_and_is_told_of_once`). A game with no table of the language asked for speaks the
  first of that order whole, laid out as that one is and with nothing lacking
  (`a_language_no_table_is_of_is_not_spoken_and_lacks_nothing`).
- **Words name values in braces**, `"{coins} coins"`, and a brace that is meant is written twice. They are given by
  `words.given`, a line each (`coins = 3`), which a script writes with `given(#{ coins: 3 })`, and by a `follows` beside
  the words, whose variable is a value by its name and counts on as ever, `decimals` and all, while `writes` is for words
  that have no key (`a_followed_number_is_a_value_the_words_name_and_one_that_is_gone_says_nothing`). A value not
  given shows as its name in braces and is told of once a game has begun to give them
  (`a_value_that_is_not_given_is_told_of_once_what_is_shown_was_given_its_values`).
- **A count has a form for each its language counts by**: a table of `one`, `other` and what else Unicode's CLDR gives that
  language, `zero`, `two`, `few` and `many`, chosen by the first number `other` names or by the one `by` names. `other` is
  owed always and stands for a form left out (`a_count_is_said_in_the_form_its_language_has_for_it`). Numbers are
  written as the language writes them (`a_number_is_written_as_its_language_writes_it`). `icu_plurals` and `icu_decimal`
  hold both (`dependencies.md`).
- **Two made-up languages show what is wrong before a translator does**, CLDR's own pseudo-locales (`MadeUp`): `en-XA`, the words of the language the
  game is made in with accents on their Latin letters, at least a third longer and in brackets, and `ar-XB`, the same words each turned around, laid out as a
  language written from the right. What stands without accents is in no table, and what lacks its last bracket is cut. They are worked out from the phrase
  as it is said, so no table of them is ever made or written; values, keys of actions and the forms a count has are the real language's
  (`a_made_up_language_counts_as_the_one_the_game_is_made_in_and_lacks_what_that_one_does`), and so is what scripts hear from `language`, what subtitles
  are looked for in and what voices are heard: no script or file knows the code. They are for who makes a game: `--language` and the language menu of the viewport
  offer them, never the Settings, and an export speaks neither unless its project keeps its `making_aids`
  (`a_made_up_language_is_spoken_while_a_game_is_made_and_in_no_export_but_one_with_making_aids`).
- **What a language lacks is told beside the language the game is made in** (`Speech::incomplete`): a key, a form its counts take, a value its phrase leaves out or
  names alone, and what makes no sense in it. A value is owed by the form called `other` and by words without forms, for a form that stands for one count alone may
  well say it in letters (`what_a_language_lacks_beside_the_others_is_told_whole`). `laurus words [project]` (`WordTables`) says each by its table and key, as the game hears
  them, packs included, and ends with an error where there is any, for a script to go by
  (`a_table_that_lacks_a_key_a_form_or_a_value_is_told_and_fails_until_it_is_translated`). A key lacking is told by the table it would go into. It looks where the scene the project
  opens does, and names the tables only other scenes hear; one of those scenes in the project's place looks at them.
- **Translators are given gettext's `.po`**, which every tool of theirs opens, one a language: `laurus words --out <folder>` and `--in <file or folder>`, `--language` for one alone or
  for one there is no table of yet. The key is `msgctxt`, the words of the language the game is made in `msgid`, and forms are CLDR's in its order, with a
  rule in the header that counts as the language does (`plurals.rs`, held to ICU in `a_tool_is_told_to_count_as_the_language_does_in_every_language_there_is`). That is a form more in Polish
  or Czech than most files have, for counts with a fraction, since a table owes it; a file whose forms are fewer is refused by its key. A form a language never counts by, as `zero` in English, is never shown, is left out of the file
  and stays in the table.
- **A table is amended and never written anew** (`Vocabulary::amended`, `toml_edit`): what says the same is not touched, so a table that goes out and comes in is the same to the byte and a word changed
  is a line changed, its remark kept (`the_tables_of_the_samples_go_out_and_come_in_again_as_the_same_to_the_byte`, `one_word_changed_by_a_translator_changes_one_line_of_the_table`). A new key goes into the
  table of names it belongs to, beside the table that says it in the language the game is made in. What was written is read back before it goes to the
  disk and must say what was meant and all it said before, or nothing is written. All tables are worked out before the first is written, through `write_whole`.
- **What comes in is distrusted** (`Catalogue`): capped in bytes, entries, letters of a text and forms, refused by its line and what is wrong there (`Slip`), the language told by the file's name or by `--language` and by nothing in
  it. A translation no table would take is left out, told by its key and fails; one that names other values is brought in and told by the next look. What is marked fuzzy is a guess and is left out
  (`a_translation_no_table_would_take_is_refused_by_its_key_and_the_rest_is_brought`).
- **What changed since it was last told is marked fuzzy, by the file that is there**: taken out over an older one, a translation whose `msgid` is another now is marked and
  keeps the older beside it, as `msgmerge` does, and so do remarks and lines of the header that others wrote
  (`words_that_changed_since_they_were_told_are_marked_until_somebody_looks_at_them`). Nothing else remembers what was told. A file that holds what the tables do not say is never written
  over (`Error::TranslationsNotBroughtIn`), which also holds up whoever changed a translation in its table by hand and takes out over the older file: that cannot be told from a translator's work. In the
  language the game is made in it can, so its words may change between (`words_told_in_the_language_a_game_is_made_in_and_left_as_they_were_never_undo_a_later_change`).
- **The engine's own words are a table like a game's**, `words/en.toml` of `laurus-runtime` under `engine.`
  (`EngineWords`), so the menus follow the language with everything else, and a game's table says any of them otherwise or
  in a language laurus has none for
  (`a_game_says_the_engines_words_in_its_own_way_and_what_it_leaves_is_the_engines`). Only English is there: another
  is a file beside it and a line in `TABLES`, once somebody can vouch for it. A new setting or action owes its line
  (`the_english_table_says_all_the_settings_and_actions_show_and_as_the_editor_does`). The editor is English and reads
  the same table through `in_english`.
- **All of it changes at once while a game plays.** `Speech`, a resource of the world, is what is asked: laying out looks
  each key up anew, so nothing shown remembers a language. Scripts hear `speaks(language)` and look up with `words_of`
  (`script.md`), and the language is on the tape
  (`a_language_changed_while_a_game_plays_is_shown_heard_by_its_scripts_and_replayed`).
- **In a language written from right to left the interface is mirrored** (`mirrored.rs`): where a panel stands, the order
  of a row, the side words begin at and the end a bar or a slider grows from. A panel that is not to be, as a map or a
  dial, says `mirrors = false`. Plain words in a game with no table never bring it about
  (`a_row_begins_at_the_right_in_a_language_that_does_and_stands_across_the_screen`,
  `a_slider_grows_from_the_right_where_it_is_mirrored_and_goes_the_way_it_is_pushed`,
  `a_game_with_no_words_by_a_key_is_laid_as_ever_whatever_language_is_asked_for`). Left and right of a pad or a key go by
  sight, in a field too (`a_field_begins_at_the_right_and_its_caret_goes_by_sight`).
- **Which way a line runs is its language's, not its first letter's**: what is looked up opens with a mark of its direction,
  and a value that runs the other way is set apart by isolates, so a Latin name in an Arabic line moves nothing around
  it (`what_runs_otherwise_is_set_apart_and_a_line_runs_as_its_language_does`).
- **A project names a font for each script it shows**, `fonts.arabic = "fonts/arabic.ttf"`, by the script's Unicode name in
  small letters. The words' own font writes what it can, that font the rest, and it is read once a letter asks for it
  (`the_font_of_a_script_is_asked_for_when_a_letter_of_it_is_shown_and_not_before`). An export takes them along
  (`the_tables_of_words_and_the_fonts_of_their_scripts_go_with_an_export`). No more are built in, since fonts for
  every script weigh tens of megabytes, and those of the machine are never used, since a game would look otherwise on
  another. A letter no font has is told of once with its script
  (`a_letter_no_font_has_is_told_of_once_for_its_script_and_one_that_is_not_seen_never`).
- **`leftward.rs` puts right what `cosmic-text` 0.19 places wrong**: in a word that runs left and takes two fonts, as Arabic
  with a Latin exclamation mark, it lays the parts in the order they are written
  (`a_sign_of_another_font_stays_where_the_letters_of_its_word_run_to`). It goes once a release does so itself.
- `scenes/market` is a stall in English and Arabic with a count, a value, the keys of two actions, a field and a bar:
  `laurus capture scenes/market --language ar` shows it mirrored. Its font holds the letters of its table and no others, so
  a new word there may need a new font.

## Words that name a key

- **`{open}` in a text shows what the action `open` is bound to**, whatever a person bound it to, in words of a table and in
  words as they are written alike. `Keys`, a resource of the world, is asked for each name as the words are looked up, so the interface knows
  no key and what is bound anew is shown at the next frame
  (`an_action_bound_anew_shows_its_new_key_and_one_bound_to_nothing_says_so`). `keys_of` (`interface/keys_shown.rs` of `laurus-runtime`)
  answers it, for the actions of scripts first, then those of a context one is in, then any other.
- **A value given by the same name stands before it**
  (`a_table_names_the_key_of_an_action_and_what_it_is_given_stands_before_it`). A name that is neither is a value not given, as above, in
  a table. In words as they are written it is left as it stands and nothing is told, since a brace there was always just a brace; there
  `{{open}}` is `{open}` and only around the name of an action
  (`a_brace_written_twice_around_an_action_is_meant`).
- **The keyboard's or the pad's by what was used last** (`is_by_a_pad` of `Pointing`, so it is on the tape): a key or a button of the mouse
  pressed, or a button, a stick or a trigger moved past half. The pointer merely moved is no use of either
  (`an_action_shows_the_key_until_a_pad_is_used_and_the_key_again_after_it`). The first source of that one is shown, and that of the other where it has none.
- **A way to go shows a key a side as they lie**, W A S D, and a whole stick or cross of a pad as one sign
  (`a_way_to_go_shows_its_keys_as_they_lie_and_a_whole_stick_as_one`); two together are both shown with a plus between.
- **A key is its letters in a cap, and what has a picture is our own** (`Shows`): parts of a mouse, the place of a button among
  four, a cross and a stick with the way it goes. They are letters past those any language has (`Sign`), in a font put together from outlines in
  code as the interface begins (`font_of_signs`), so they are shaped, coloured, sized, wrapped and run from right to left as letters are, and no
  file of pictures is kept. None is a maker's: a pad known to write letters on its buttons shows those in a disc, as they stand on it, and every
  other the place, which is true of any (`Pads`,
  `each_kind_of_pad_shows_its_buttons_as_they_are_written_on_it_and_several_kinds_by_their_place`). Pads of several kinds at once show the place too.
- **A cap is drawn behind the letters it holds in their own colour, faint** (`caps` of `Shaped`), and is never broken from them nor in two
  (`a_cap_stands_around_its_letters_and_is_never_broken_from_them`). It is set apart by isolates, so in Arabic it stands where it is named
  (`a_sign_is_written_by_the_font_of_signs_and_the_same_from_right_to_left`).
- **A screen reader is told the name** (`called`), never the sign
  (`a_screen_reader_is_told_a_key_by_its_name_and_never_by_its_sign`), and so is what is written in a hint or as what a panel is `called`. The name is the one the
  Settings show. A table says one in its language under `engine.source`, the source in small letters: `engine.source.space`; else it is English.
- **A key is called what the person's own board writes there** (`Caps`, `platform.md`), in a text, in the Settings and to a screen reader
  alike, so what is told to be pressed is what stands on the cap: the key a French board writes A on is A
  (`a_key_is_what_the_persons_board_writes_there_and_its_place_where_that_is_nothing`,
  `the_settings_name_a_key_as_the_persons_board_writes_it_and_a_reader_is_told_the_same`). It changes at the next frame as the person
  switches layouts. That comes before a table, whose words are for the keys that write nothing (`Space`, `Escape`, the arrows); those, and every
  key where no board is known, as in a capture, keep the name of the place on a board of the United States. So does a letter no font here
  writes (`has_a_font_for`): one the built-in font lacks is shown only where the project names a font for its script, since an empty box
  tells less than a wrong name. What the board writes stands beside the pads in `Pointing` and so is on the tape: a tape shows the same wherever it is played
  (`a_tape_shows_a_key_as_the_board_it_was_made_at_writes_it`).

## What eases

- **A script fades, slides, grows or shakes a part over a time** (`script.md`): `me.fade(0.0, 0.5, "out")`. What it eases
  is the whole panel, with all that hangs from it, and it is laid out first as it is authored and then moved, so nothing
  beside it makes room. `the_interface_eases` hands what each part has come to (`Eased`) to `Interface::eases` once a
  frame, after `the_interface_follows`, and laying out puts it in place of the authored values in its copy, as a followed
  share is: the authored part is never written by the engine
  (`an_eased_panel_is_faded_moved_and_grown_with_all_it_holds_and_never_written`).
- **The curves are `linear`, `in`, `out` and `in-out`** (`CURVES`), cubic and never past their ends, so nothing overshoots
  where it was sent (`every_curve_begins_at_nothing_ends_whole_and_stays_between`). An ease lands exactly on what it was
  sent to, and one of no seconds is there at once
  (`an_ease_lands_exactly_where_it_goes_and_one_of_no_time_is_there_at_once`).
- **A fade is to an opacity**, which multiplies every colour of the part and what it holds. **A slide is to an offset** from
  where it is authored, in lengths of the screen, across and down. **A grow is to so many times** its authored size about
  its middle, up to eight, its words shaped at the size they then have; it goes in the steps a label shrinks in, 24 to a
  doubling, so letters are not made anew each frame
  (`a_panel_grows_in_the_steps_a_label_shrinks_in_and_no_farther_than_eight_times`). Each is held where it ended until
  another is started; a fade back to 1, a slide to 0 0 and a grow to 1 are how a part goes back.
- **What is faded out or grown to nothing is no button**: it is laid out still, drawn clear, and neither the pointer nor the
  keys reach it (`what_is_faded_out_or_grown_to_nothing_is_no_button_and_is_not_drawn`).
- **A second ease of the same kind starts from where the first stands**, toward its own end over its own seconds, so a fade
  turned back half way turns there and never jumps (`a_second_ease_of_a_kind_starts_from_where_the_first_stands`,
  `a_fade_a_script_turns_back_mid_way_turns_from_where_it_stands`). Eases of other kinds go on beside it.
- **A shake moves a part about where it stands** by so much at first, dying away to nothing over its seconds by its curve.
  Which way it is thrown is a function of the time since it began, two waves of 13 and 17 a second, so it plays again
  the same from a tape and needs no dice. A second shake starts as strong as the stronger of the two, so shakes never
  cut each other short (`a_shake_dies_away_over_its_time_and_a_second_never_cuts_the_first_short`).
- **Eases go by the game's clock** (`Clock`'s time since the start): paused, they stand still, and slowed, they go slowly
  (`a_script_fades_and_moves_a_panel_over_frames_and_paused_time_holds_it`). `Easing` holds them by entity, lets go of
  those whose entity is gone, and is not saved: a game loaded shows each part as authored until a script eases it again.
  Where nothing is played, as in the editor, nothing is eased.

- **An ease of what shows nothing itself is of what is nearest below it** that does (`nearest_shown`), so what `bring` gives, the top
  of a prefab, is faded and slid as one.

## What is made many times

A number that rises over who was struck is a prefab brought in for each strike and let go of (`brought.rs`,
`scenes/scripts/heads-up.rhai`).

- **`bring` makes it with what is its own**: `bring("struck.toml", at, #{ number: #{ words: #{ says: "25" } } })` changes the
  copy as an entry of a scene changes a prefab, and refuses what that would. `at` is a place, or an entity to hang from: a panel for a row of
  a list, a figure for what goes about with it. Rows are ordered by the `rank` they are given, since `brought-10` comes before
  `brought-2` by its id.
- **It is let go of in one of three ways**: `remove` now, `goes_after` some seconds, or `goes_once_eased`, which waits until nothing of
  it or below it fades, slides, grows or shakes. Both go by the game's clock, so a pause holds them
  (`what_is_let_go_goes_after_its_seconds_or_once_it_is_eased_and_a_pause_holds_it`), and are done after
  `the_interface_eases`, once a frame.
- **What is on its way out is not kept by a save**, with all below it, whoever made it: a game that is loaded has no number half
  risen, since no ease is saved, and an authored thing sent on its way is gone. What was brought and not let go of is kept as
  anything made is (`a_save_keeps_what_was_brought_and_nothing_that_is_on_its_way_out`).
- **No more than `MOST_BROUGHT` stand at once**, those that came back with a save counted too; the next is refused, which says
  that something is not let go of (`no_more_are_brought_than_may_stand_at_once_until_one_of_them_goes`).
- **Nothing is left of one that went**, and one costs about 30 microseconds from its making to its going with 300 made a
  frame (`an_hour_of_strikes_leaves_nothing_of_them_behind`,
  `the_sample_heads_up_display_plays_through_a_run_of_strikes_and_leaves_nothing_of_them_behind`).

## Labels

- **A `label` makes a panel stand where its entity is seen**, its `stands` saying which point of the
  panel is there: `bottom` stands it on the point. It is laid out by what the eye sees, drawn before
  the panels of the screen and the farthest first, fades out over the last fifth of what it
  `reaches`, and is not there behind the eye. It keeps its size however far it is, unless it
  `shrinks_from` a distance: past it the whole panel is as much smaller as the entity looks, to
  `smallest` and no less. Its size goes in steps, 24 to a halving, since letters are rasterized at
  the size they are shown and one walking away would fill the sheet with them
  (`a_label_shrinks_as_it_goes_farther_and_no_smaller_than_it_says`).
- **One that `stays_on_screen` is held at its edge**, the panel's `apart` away from it, once what it is of
  is out of sight or behind the eye. While held it is hidden by nothing, and the distance it reaches is
  the true one, since nothing behind an eye is ahead of it
  (`a_label_held_on_screen_points_at_what_is_out_of_sight_and_is_hidden_by_nothing`).
- **A picture that `points` is turned** toward what its label is of, drawn pointing up in its file, and is
  shown only while the label is held. It is not a bearing a script reads: no part can be turned by a
  script, and a bearing written into a part would be the engine editing what is authored.
- **One that `hides` is hidden pixel by pixel** by what the picture has nearer than its entity
  (`ahead` of a `Piece`), which is the G-buffer's word and not physics': it costs no ray and is
  right for what has no solid. A button in a label is chosen though it is hidden, unless the label
  `must_be_seen`.
- **What must be seen is known from a frame before** (`Interface::sights`, `render.md`), so nothing waits
  on the device. `Unseen` names by their ids the buttons of which less than a quarter was seen, until half
  of one is again, so an edge does not make it flicker; they are no buttons meanwhile, to the pointer and
  the keys alike. It is on the tape, so it is replayed without a picture
  (`what_the_picture_hid_cannot_be_chosen_and_is_hidden_again_when_played_again`,
  `a_label_behind_a_wall_is_known_to_be_unseen_until_the_wall_is_gone`). An entity without an id, spawned by
  a game, is never known to be hidden.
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
- **What lies the way one goes is nearest by the gap beside it and the gap ahead of it**, not by its middle, so a narrow
  button under a wide one is not stepped over, and a wide button's neighbour in its own row is gone to before a button
  of the row above (`a_wide_button_is_left_toward_its_neighbour_in_its_row_and_not_toward_the_row_above`).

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
- **A `Stroke` is what was meant, not which key it was** (`Strokes::hears`): go a letter or a word on and choose
  the way there, write this, copy. So pasted and composed text is on the tape as written and is
  written again without a clipboard or an input method
  (`what_is_composed_copied_and_pasted_is_heard_again_from_a_tape_alone`). Shortcuts go by the letter a key
  spells, as the editor's do.
- **The caret stands between graphemes** (`typed.rs`), at the letter's own edge as it was shaped. Left and
  right go the way they say through both directions of writing, Home, End and what is chosen follow the order of the
  text, so a part chosen across two directions is lit in pieces. Up is the beginning and down the end. A double press chooses a word and a third all.
- **What is written is bounded and one line unless the field has several**: control characters go, breaks become spaces, and what
  is past `most` is cut between graphemes. The text may be changed by a script at any time, so a caret is brought
  back to a boundary before it is used (`nothing_that_is_typed_stops_the_game`).
- **A secret is never copied or cut**, and its words are not told by a double press or by going word by word
  (`a_secret_is_never_copied_and_its_words_are_not_given_away`).
- **What is chosen in a field is offered as the primary selection once it settles** (`Interface::take_what_is_selected`):
  not while a press is still dragging it, not twice for the same words, and never for a secret
  (`what_is_chosen_is_offered_once_it_settles_and_a_secret_never_is`,
  `what_is_chosen_is_offered_as_the_selection_and_a_secret_never_is`).
- **A middle press over a field pastes the primary selection there**: `Strokes` hears the press, the session asks the
  window only when the pointer is over a field, and the text that comes frames later is a `Stroke::PastesAt` that
  carries the point of the press. It begins typing in that field if it was not, puts the caret at the point and
  writes there, with no selection to take. So a tape replays it as written
  (`a_paste_at_a_point_begins_typing_in_the_field_there_and_puts_the_caret_where_it_was_pointed`,
  `a_middle_press_over_a_field_pastes_the_selection_there_and_is_heard_again_from_a_tape_alone`).
- **What an input method composes is drawn at the caret, underlined, and is in no part** until it is written.
  Any other stroke or press breaks it off, and `writes_at` then answers nothing for a frame, which is
  how the input method is told (`platform.md`).
- **An input method is told what the field says around its caret and takes letters back there** (`Stroke::TakesBack`), beside what is
  chosen and what is composed, neither of which it breaks off; a secret is not told
  (`an_input_method_is_told_what_a_field_says_and_takes_letters_back_out_of_it`,
  `letters_are_taken_back_beside_what_is_chosen_while_something_is_composed_there`).
- A box too narrow slides as far as the caret needs and no farther
  (`a_box_too_narrow_slides_only_as_far_as_the_caret_needs`).

A `field` of several `lines` holds a note, a letter or a message; one of a single line is what it always was, and a secret has one whatever it says
(`a_secret_and_a_wrong_number_of_lines_end_in_a_field_that_is_sound`):

- **`lines` is how many are seen**, and how high it is where its `panel` says no `high`, at every size of words
  (`larger_words_make_a_higher_field_that_still_holds_its_caret`). How many can be written is bounded by `most` alone. What is too wide is
  broken as `words` that wrap are (`a_field_of_several_lines_is_as_high_as_they_are_and_breaks_what_is_too_wide`), and only a break a person
  made is in its `words`, as `\n`, whatever ending a line had where it was pasted from.
- **Enter breaks a line and Control with Enter is done**; choosing something else ends it too. The window tells of Enter as `Stroke::Breaks`,
  which a field of one line takes as done, so nothing before the field has to know which one is typed in
  (`a_line_is_broken_where_one_asks_and_the_field_is_done_with_where_one_says_so`,
  `enter_breaks_a_line_where_a_field_has_several_and_is_done_with_it_once_control_is_held`). The pad's keyboard has a key of its own for it,
  shown only over such a field (`a_pad_writes_a_new_line_only_in_a_field_that_has_several`).
- **Up, down and a page go by the rows that are seen** and keep the place along them past a shorter one; Home and End are of the row, and with
  Control of the whole (`a_caret_goes_by_lines_and_keeps_its_place_along_them_past_a_short_one`). Left and right pass from row to row the way
  the row is written (`what_is_written_from_right_to_left_breaks_into_lines_that_begin_at_the_right`), which is how a pad's shoulders reach
  every one.
- **It follows its caret, and the wheel looks through it** without moving the caret, until the next stroke brings that back into sight
  (`a_field_follows_its_caret_down_and_is_looked_through_by_a_wheel_until_something_is_typed`). It takes the wheel only while it is typed in, so a
  list around it scrolls as ever. While it is not typed in it shows its beginning.
- A reader is told a line a person broke as a line, and not where a wide one was wrapped (`accessibility.md`); an input method is told the box has
  several lines (`Writing`).

## What menus are made of

- **A `choice` is one of several, and the truth is one word of it**: `chosen` is what the option that is chosen `means`. Its options are the
  buttons with an `option` that hang anywhere below it, so the author lays them in a row, a column or a grid. Choosing one writes `chosen`
  and, where that changed it, the choice `tells` like a button, with itself as `with_it`
  (`one_of_several_is_chosen_by_keys_and_by_the_pointer_and_told_of_once_it_changes`); a script or a style that writes `chosen` is followed
  and told nothing. So a save keeps a choice as it keeps a word (`what_was_chosen_and_set_down_is_the_same_after_a_save_and_no_list_is_open`).
- **What makes no sense is said once and something sound is shown** (`Amiss`): `chosen` that no option means chooses none, and of several that
  mean the same the first is chosen (`what_no_option_means_chooses_none_and_what_several_mean_the_first_and_each_is_said_once`).
- **A tab is an option that `opens` a page**: the panel it names, looked for beside it first and then outward, is shown only while it is
  chosen, and the first page stands in where nothing is
  (`a_page_is_shown_only_while_its_tab_is_chosen_and_the_first_where_none_is`). It needs no part of its own. Ctrl with Tab, Page Up or Page Down and
  the shoulders of a pad turn the pages, round past those that are off, and stand on the first button of the new one: of the pages around what one stands on, else the
  first shown (`Interface::turns_the_page`).
- **An `aside` is a panel lifted out of the button it hangs from**: laid after everything else, beside that button by its `stands` and `apart`, on the other side where
  there is more room there, no longer than the screen leaves and never past its edge (`lay_beside`,
  `a_list_opens_upward_where_it_does_not_fit_below_and_never_past_the_screen`), at larger words and from right to left alike. It is cut by no list its button is in.
- **One that comes once `chosen` is a list that drops down**, or any panel of buttons. A `choice` beside the button, whose options lie in the aside, has the button's `words` say the first words of what is
  chosen, and `sign` draws the wedge at its end. It is as wide as its button at least and opens standing on what is chosen. While it is open it alone is reached: arrows,
  Home, End and Page Up and Down go through it, letters typed within a second find the option that begins so and the same letter again the next
  (`an_option_is_found_by_its_first_letters_and_by_the_same_letter_again_the_next`), and what is typed is heard by nothing of the game, as in a field. Choosing in it, going back or a press
  beside it closes it, and that press does nothing else (`a_list_is_closed_by_going_back_and_by_a_press_beside_it_which_does_nothing_else`). A tick, a slider and a field within leave it open.
  One with no button in it does not open.
- **One that comes once `pointed-at` is a word over what is pointed at or stood on**, `after` that long, and any panel with words and pictures. It stands clear of its button,
  is never reached itself, and does not come while a list is open elsewhere, something is carried or typed. A press sends it away until one points at something else.
- **What `drags` is picked up by dragging it past a few units, by a press that does not move, by choosing it or by `pick-up`** (X, the left button of a pad). A pointer that held it sets it down where it lets go;
  otherwise the next press or choosing does, so nothing need be held (`a_press_that_does_not_move_picks_up_and_the_next_sets_down_so_no_button_need_be_held`). With
  `by_choosing` off its button tells as any other and only dragging and the key pick it up. Carried, it is drawn over everything where the pointer or the place stood on is, and
  **the places are what the keys go through**: every panel shown that `takes`, whether or not it is a button. Going back gives it up and `pick-up` once more drops it beside everything.
- **The engine moves nothing.** A place `takes` the `kinds` it says, and the script nearest it may refuse by `would_take`; the place is drawn in its `colour` or its `refuses` while
  something is over it. Then `picks_up`, `sets_down` with the place or `()` and `puts_back` are called on the thing, the place and everything they hang from, once each
  (`script.md`), and the script hangs it where it belongs, stacks it, swaps it or takes it away. What is refused or set down where it was is put back and nothing else is told. What is gone meanwhile is no longer carried.
- **Three contexts of the engine's hear them** (`OPENED`, `PAGES`, `CARRIES` of `handling.rs`), entered above every other only while there is something to go back from, a page to turn or
  something that drags stood on, so a shoulder or Escape is the game's at every other time. They can be bound anew like the rest.
- **What is open, carried or pointed at is the `Interface`'s and never saved**; it follows from what was heard, so a tape opens the same list and carries the same thing
  (`the_satchel_is_gone_through_by_a_pointer_and_the_same_way_again_from_a_tape`).
- **While edited, a panel lifted aside or a page that is not chosen is shown once it or what it holds is selected** (`Interface::looks_into`), and nothing is written.
- **What it costs is laying out**, which goes by every row there is, seen or not, and is done twice a frame (once to hear, once to draw). A list of a thousand rows took about 1.3 ms each time while shut and
  1.8 ms open, of ten thousand 16 and 35, and of a hundred 0.1 and 0.2 (`what_a_menu_of_a_thousand_rows_costs_a_frame`, half of 41 frames below, on a busy machine and in release much the same). Drawing goes by what is seen: a row
  scrolled out of sight is passed over (`is_scrolled_out_of_sight`), 0.04 ms at a thousand rows. So hundreds of rows are free and a list of thousands is brought in a part at a time by its game.

## Letters on the screen

- **A field typed into with a pad brings a keyboard over the game** (`Keyboard`). It comes when typing begins and the last
  thing pressed was a button of a pad (`LastPress`, which `Game::hear` keeps and a tape never holds), and goes when typing
  ends, however it ends. A key or a button of the mouse never brings it
  (`a_press_of_a_key_never_brings_the_keyboard_on_the_screen`), so who types on a keyboard never sees it. It is a QWERTY of the
  Latin alphabet with the digits above it, a second page of signs (`?123`, `ABC`), a `Shift` that lasts one letter, `Space`,
  `Del` and `Done`, and `New line` where the field has several. Other layouts are not built.
- **It is the engine's and not the scene's**: it lays out a world and an `Interface` of its own as the settings `Menu` does,
  stands at the bottom, and is drawn by `Screen` after the game's interface from a sheet of its own. No script sees it and
  nothing of it is saved. Only the pad goes through it: its keys are not pressed by the pointer.
- **A context of its own, `keyboard`** (`on_the_keyboard`), is entered above every other while it is shown. The stick and the
  d-pad move between keys as they move between buttons, `PadSouth` types the key, `PadEast` deletes, the shoulders move the
  caret, `Start` or the `Done` key ends typing as Enter does, and the back button of the pad, or `PadEast` on an empty
  box, gives back what stood there as Escape does (`east_deletes_and_on_an_empty_box_gives_back_what_stood_there_as_escape_does`,
  `back_gives_back_what_stood_there_and_the_shoulders_move_the_caret`). A context takes what it is bound to, so the buttons
  beneath hear nothing of the pad meanwhile
  (`what_is_taken_by_the_keyboard_is_not_heard_by_the_buttons_beneath`), and a way held goes on from key to key as it does
  between buttons. A key held as the keyboard comes or goes is not heard until it is pressed again, so the press that chose
  the field types no key.
- **What it types is `Strokes`.** `the_interface_hears` types what the keyboard made after the window's strokes and before
  the pointer and the keys, and puts it on the frame's `Strokes`, so a tape holds it where it would hold a keyboard's and
  replays the typing with no keyboard drawn and none of the pad it was gone through with
  (`a_pad_that_chooses_a_field_brings_the_keyboard_and_types_into_it_and_the_tape_needs_none`). A secret shows dots as ever
  while it is typed (`a_secret_shows_dots_while_the_keyboard_types_it`).
- **The field stays in sight above it.** The keyboard tells the game's `Interface` how much of the screen it takes
  (`makes_room_below`), and while a field is typed in, the whole top panel it hangs from is lifted so the field ends a little
  above that room and no farther than its own top allows
  (`a_field_that_lies_in_the_room_taken_is_lifted_above_it_while_it_is_typed_in`,
  `a_field_low_on_the_screen_stays_in_sight_above_the_keyboard`). Subtitles are lifted above it too (`video.md`).
- **It follows `WORDS`**: its keys grow by what larger words lack of them and the room it takes is what it came to
  (`the_keyboard_follows_how_large_words_are_and_stays_on_the_screen`).
- A key held down does not repeat; only a way does.

## Lists

- **A panel that `scrolls` is cut to its inside** along the way it holds, `at` so far from its start, and is as
  long as it says, or as its room where what it holds is longer. Everything below it is cut, by
  arithmetic on the corners, and nothing is shown twice.
- The wheel moves the innermost list under the pointer, and going through its buttons brings the next into
  sight. **The buttons of a list come before those beside it**: what is cut off lies over them otherwise
  (`a_list_longer_than_its_room_follows_what_is_chosen_and_hides_the_rest_from_the_pointer`). The
  pointer finds only what is seen.
- **A list with no button in it is gone to as a button is** and then read by the way it holds, until its end,
  where the next press leaves it; its bar is thicker meanwhile
  (`a_list_without_buttons_is_gone_through_and_left_at_its_ends`). Where no button is shown at all a list
  takes the keys only if it `takes_the_keys`, since a log beside a game would take its arrows otherwise
  (`a_list_alone_takes_the_keys_only_where_it_says_so`).

## What lies under a point

- **`Interface::lies_at` tells every panel under a point**, the topmost first and from the innermost out, with how far
  ahead it is for a label; `Interface::is_laid_in` tells the rectangle of one, cut as it is seen. They answer from the
  last layout and are for whoever edits an interface, not for a game's buttons. A panel with nothing to see of
  its own is told of only within or around one that is seen there, so a clear panel over the whole screen takes no click
  from the world (`what_lies_under_a_point_is_told_the_innermost_first_and_what_nobody_sees_is_not`).
- `Stage::panels_at` and `Stage::panel_of` say the same by stable ids, and nothing while the interface is not shown.

## The pointer

- **A `pointer` is the picture the pointer is drawn by**: beside a `panel` while it is over that or anything that hangs from it, the innermost
  first, and on an entity without a panel over all of the game
  (`the_innermost_panel_under_the_pointer_says_what_it_is_drawn_by_and_elsewhere_the_whole_game`, `Interface::points_with`). A script writes its
  `file` as any other value and a style lends it its look. It is the compositor's own cursor and never drawn by the renderer, so it is never late, and
  neither a capture nor a tape has it (`platform.md`).
- **Its size is in points of the display and not in units of the screen**, since a person's hand does not grow with the picture: `high` points, at
  the sharpness the display has (`a_pointer_is_as_high_as_it_says_in_points_and_as_sharp_as_the_display`). `across` and `down` are where in it
  the spot is that points, as shares, so another picture of the same shape points with the same spot.
- **It is the person's own pointer until the picture has come**, which is read away from the frame (`PointerDrawn`), and where there is none or it cannot be read,
  which is said once (`a_pointer_is_the_persons_own_until_its_picture_has_come_and_where_none_is_there`). What was read is kept until another
  game is shown, so going from panel to panel reads nothing.
- In the editor it shows while the game has the viewport, and over the editor's own panes never. Over Settings the one of the whole game stays.

## How it is seen

- It is laid over the world at reference white, under the editor's panels (`render.md`), in windows,
  captures and the viewport alike, in the world's own area. A debug view leaves it out, and the editor
  can.
- **Colours are authored in the working space and reach the display whole.** They go to the overlay as
  BT.709 along the sRGB curve, which is carried on below nothing and past one, so a wide colour is wide
  there, and what `shines` is so many times as bright as reference white (`color.md` for what a display cannot show).
  It is said by the part whose colours it is for: a `panel`, `words` and a `picture` whole, a `button` in the colour it has
  while it is chosen, a `tick` in its mark, a `slider` in what is filled of it and its knob, and a `bar` in what is filled of it. The `ground` of either
  never shines, or the mark would not stand out of it
  (`the_mark_of_a_tick_shines_and_the_ground_under_it_does_not`).
- **Letters are shaped by `cosmic-text`** and come from Inter and two fonts of signs built in,
  or from the file `words` names in `font`, found as a model is. A font that is missing or none is
  said once in the log and stood in for.
- **Words with an `Emphasised` beside them lean, are heavy or are underlined in parts** (`emphasis.rs`): no part a scene
  stores, but a component the runtime spawns with the words, made with them out of spans (`Emphasised::read`) and heeded while
  the panel shows just what is written in it. One font is enough: a leaning letter is slanted unless its font leans already,
  a heavy one's outline is grown on every side by the pen (`HEAVY`, a flag of ours in the letter's `CacheKey`, so it has a spot
  of its own on the sheet), and neither moves a letter, so what joins stays joined and what is laid out is as wide as if it
  were plain (`letters_that_join_stay_joined_where_their_emphasis_changes`,
  `heavy_letters_cover_more_and_stand_where_plain_ones_do`). The line below the underlined goes under the blanks between words
  and not under those at its ends
  (`a_line_is_drawn_below_what_is_underlined_on_each_line_and_not_below_the_blank_around_it`).
- **Letters are drawn by `swash`, through `Pen` (`pen.rs`)**, which asks for a letter's bounds first: an outline
  farther out than `FARTHEST_FROM_ITS_PLACE`, larger than `MOST_PIXELS` or of more than `MOST_LAYERS` colours is not drawn,
  as it would be filled in memory nobody has. **The pictures a font holds of its signs never reach `swash`**, whose
  reader of them loops over counts and makes room for sizes it only read: `ttf-parser` finds such a picture,
  and `laurus-asset` reads it as it does every PNG
  (`a_font_that_claims_more_sizes_of_its_pictures_than_it_holds_draws_none_of_them`). A sign held as bare
  pixels rather than as a PNG is drawn by its outline, if it has one.
