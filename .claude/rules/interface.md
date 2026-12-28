---
paths:
  - "crates/laurus-interface/**"
  - "crates/laurus-runtime/**"
  - "scenes/**"
---

# The interface of a game

What a game shows over its world is entities with the parts `panel`, `words`, `picture`, `bar` and `button` (plus `tick`,
`slider`, `field`, `choice`/`option`, `aside`, `drags`, `takes`), edited, scripted, prefabbed and saved like any other.
`laurus-interface` lays them out and draws triangles of one sheet, knowing the scene and neither renderer nor device;
`laurus-runtime`'s `interface.rs` joins them. Samples: `scenes/heads-up.toml`, `scenes/satchel.toml`, looks in
`scenes/looks.toml`.

## Player settings

- F10 or pad Guide opens Settings in play, exported games too: a `Menu` with its own world and sheet, the scene stopped.
  Navigation uses `among_buttons` with its original bindings, so a change can always be undone. Escape backs out of capture,
  then of an action, then closes; F10 and Guide close from anywhere.
- Both menus read the same `Setting` declarations (`upscaling.md`, `scene.md`, `sound.md`, `accessibility.md`, `video.md`;
  `RUMBLE`, `CROUCH`). Native AA is the default; `CROUCH` follows the played one until chosen.
- Menu pages scroll, rows `HIGH`, long text wraps, so nothing is cut at any word size.
- Controls names pads the system does not know, and renames known ones (`Naming`, `platform.md`), going by button position,
  by keyboard alone (`HOW_TO_GO_ON`), keeping nothing until the end. **No pad button gives up**, since the driver's Guide may be
  the button asked for; Escape and F10 do. `Forget` returns a known pad to the driver's layout.

## A game's own menu

- **Verbs over the declared `Setting`s, none per setting** (`choices.rs`): `settings`, `setting`, `set_setting`; over actions
  `actions`, `bind`, `give_up_binding`, `settle_clash`, `hold_action`, `restore_action`, `restore_actions` (`accessibility.md`).
  `scenes/menu.toml`'s *Choices* page is made with them.
- **Scripts see a copy, `AsSet`**, which the `Stage` fills before the steps and empties after them through `Stage::adjust`,
  so what is set is checked, applied and stored as the menu does. Where there is no `Stage` (a rehearsal, a `Scenario`) the
  copy is the defaults and nothing is written. Volumes are the world's `Volumes` resource, as `set_volume` has them.
- **What a person set is theirs** (`SincePressed`): a script sets, binds or restores only within a second of a key, pointer
  or pad button of theirs being pressed or let go, of a click or choice held on the interface, or of a screen reader's
  asking. A scene as it loads has none. The tape carries it (`Pointing`'s `has_pressed`, and the actions of each step).
  Refused otherwise (`NothingWasPressed`), so a script that answers something later must catch it.
- A tape and a rerun hear again the press `bind` waited for, and a listening given up (`game-tests.md`, `rerun.md`).
- Only the machine at the screen: each reads its own copy, and a player from afar presses nothing here.
- A setting the menu hides is not listed, is read by id and cannot be set; a value is a `value` of its sort (a switch a
  flag, a range a number held to it, a choice its written name), and an unknown id or choice names the nearest.

## Where things stand

- **A length is a share of the screen's height** (1080 down it). Letters are rasterized at shown size, never scaled.
- A panel lays its children `down`, `across`, `over`, `wraps` or `grid`, by `rank`, then scene `order` and id (`scene.md`). It is
  as large as content unless `wide`, `high` or `share`; `fills` takes the rest; a panel without a parent panel stands by
  `stands`.
- `within` and `apart` are all four sides unless `within_across` or `apart_across` say left and right.
- Layout is arithmetic over blocks (`laid.rs`), redone only where something changed (*What is kept*).
- Drawing is one list on one `Sheet`; a full sheet starts over larger.
- What hangs from a prefab top that shows nothing hangs from that top's parent (`held_by`).

## Edges and shadows

- `panel` has `edge` (with `edge_colour`, `edge_opacity`) and `shadow` (with `shadow_across`, `shadow_down`, `shadow_colour`,
  `shadow_opacity`): looks, so styles say them; lengths like any other, and neither takes room. 0 draws nothing and costs nothing.
- The edge lies within the box, follows `round`, is over the fill and under what the panel holds, on whole pixels and never
  under one (`Drawn::edge`, a ring corner on the sheet). `shines` counts for it.
- The shadow is the box blurred by a Gaussian of half `shadow`, at most `MOST_PIXELS_OF_BLUR`, within 2 of 255 of that
  (`a_shadow_is_the_blurred_box_within_two_of_255_whether_its_corners_are_stretched_or_not`). `Blurred` is worked out on the
  sheet once a corner radius, spread and side too short to stretch.
- Only what cuts the panel cuts its shadow, never its own box, and nothing of it is pressed. `shadow_across` and `shadow_down`
  are a direction of light: not mirrored.
- For who needs more contrast they are treated as the panel's own colours: an `otherwise` style says them and
  `HELPED_TO_SEE` moves them as all that is drawn. `BACKED` judges what is behind words by the fill alone, so neither an edge
  nor a shadow counts as a ground.

## Words of several looks

- Off unless `words.marked`: `<b>`, `<i>`, `<u>`, `<c name>` and their closings, `<<` for the sign, at most `DEEPEST_MARKS`
  deep (`Marking`, `marked.rs`). What is left open lasts to the end. Tags are read by `Tag` of `laurus-core`, as subtitles read
  theirs.
- A colour is a name of `words.colours` (a look, a line each as `warn = [1, 0.4, 0.2]`, at most `MOST_COLOURS`), so a translator
  types no colour.
- What is not understood is shown as written, logged once (`Lack`) and found by `laurus check`, in the scene's words and every
  language's.
- **Marks are read from the words and the tables, never from what is put into them**: values may be what a player typed. A
  field's text is never marked. A screen reader is told the words without marks.
- `en-XA` and `ar-XB` keep marks whole, `.po` carries them as written, and a translation whose marks are not those of its line
  is reported (`MarksDiffer`).
- Heavy and slanted shape as subtitles do (`Emphasised`); an underline takes the colour of what it lies under and breaks around
  a key's cap or disc so it never cuts it.

## What is kept

`Interface::lays_all_out` keeps what it laid out and gives **bit for bit what laying all out anew gives**: words that are stale
are worse than a slow list. Each `Interface` keeps its own and nothing of another world (`Gathered::is_of`), so what is loaded,
gone to or restarted begins with nothing.

- **What may change it is named in three places**:
  - `Notices` follows the parts by ticks and by which entities stand in each table. `OneRead::of` is handed only the parts
    `Watched` lists, so a part that is not followed cannot be read.
  - `ReadBy` and `Gathered` compare what is read beside them: the speech, `Sees`, what is unseen, followed and composed, the
    answers of `Keys` (no tick follows it, so every name asked is asked again), and ancestors that show nothing (`Climbed`).
  - `GoesBy::of` takes the `Interface` apart field by field, so a new field does not compile until it is said whether places go
    by it. Fonts and pictures tell by a `revision`; where labels stand is compared by value, for `Standing` is written untracked.
- **What differs says how much is done** (`Differs`): nothing, places alone, the size of a block and of all above it, or the tree.
  A new field of `Shown` does not compile until it is sorted; one that alters which blocks there are or their order is
  `InTheTree`. The tree is built from what was read, not read again, and sizes go over to it.
- **Sizes are remembered by the room asked** (`Sizes`), and a panel remembers those of its children (`OfChildren`), so a row that
  changes is measured alone and the rest move by sums. The room down is part of what was asked only where `heeds_the_room_down`.
- Block numbers mean nothing in another tree (`with_children_numbered_anew`).
- `what_is_kept_is_bit_for_bit_what_laying_all_out_anew_gives` plays random runs both ways, and says so where they no longer reach
  what they are to compare (`Reached`). What a layout newly goes by is added to its changes.

## Rows that wrap, and grids

- `wraps` lays children across at their own size and goes on in the next row where the width is used up; a child wider than the
  row is alone.
- Rows break at a `wide` or `share` of its own, or at a width it is **given**: stretched by a `down` parent, `fills` in an
  `across`, `over` or `grid` one, or `fills` standing on the screen (`settles_widths`). Else it is one row.
- **Where a width and what is in it go by each other, two passes settle it in one layout** (`high_once_as_wide_as`): the width is
  that of the contents measured at the room offered (rows going on there), then heights are measured again at that width, and
  at their shares in an `across`. A width that is said or given is used at once. Such blocks are remembered by room (`sized`),
  or nesting would double the work each level.
- `grid` has `columns` equal columns over its width; without one of its own the widest child sets every column. A child's
  `share` is of its cell and `fills` takes the whole cell.
- In both, a row is as high as its highest and `gathers` places each child up and down in it, as `across` does in its panel.
- `rows_stand` puts a row that is not full (a grid's last, too) at the `start`, `middle` or `end`, mirrored right to left.
- Both scroll downwards, mirror as `across` does, and grow with larger words.

## Styles

A style **is an entity** with part `style`; `wears = "look/health"` names it.

- It lives in the scene or a prefab file, so needs no format, editor or reload of its own. It is looked up beside the wearer,
  then outward, and is shown nowhere.
- **A style fills only what the wearer has and leaves unsaid**: the `looks` fields, never what a thing is or what changes in
  play (words said, share, `shown`, `rank`, what a button tells).
- **What a wearer says is its own even when it equals the engine's default** (`Spelt`, `scene.md`). Saying nothing over a style is
  `wide = { nothing = true }`.
- It is applied to the laid-out copy (`Worn`), so a change reaches every wearer and authored data never holds it. A script reads
  what is written, not the style.
- `otherwise` is another style with the last word for who asked for parted colours (`accessibility.md`), one deep.
- `rests_on` fills the unsaid, at most `MOST_STYLES_RESTED_ON` deep; a missing, self-resting or too deep one is logged once
  (`SaidUnworn`, `Wearer`, once per prefab) and ignored from there.

## Larger words

- `WORDS` (to twice) shapes all words larger (`Interface::writes_larger`); world and pictures do not grow.
- A sized panel grows by what larger words lack (`grown` in `laid.rs`), keeping up to `AIR_AROUND_WORDS` of slack, never past the
  screen; a `share` stays. At 1x nothing changes.
- Rows that `fills` part by need (`shared_by_need`). `sized` memoises within one `Laying`, or deep nesting re-lays
  exponentially.
- **The factor is on the tape** (`Pointing`'s `words_are_larger_by`), so replays press where the player saw.
- Edited and captured scenes are as authored. The menu rewrites itself and keeps the choice in sight.

## Pictures

- Any texture file (`Coloured::seen_in`; blocks unfolded, two-channel refused). Natural size times `times` unless the panel says;
  `edge` slices it in nine.
- Read, decoded and halved on a thread (`Bringing`), a sheet each; a capture waits. Premultiplied before halving.
- Colours past sRGB stay (`Held::PastBt709`, half floats in the extended sRGB curve, `color.md`), else bytes. Icons go to the
  compositor as sRGB.
- Followed on rewrite and packed with the project.
- `columns`, `rows` and `frame` cut a sheet as a `sprite`'s do (`2d.md`): natural size, `edge`, `share`, `keeps_its_shape` and
  `times` go by the frame, one past the last is not drawn, and it is sampled half a texel inside. `play_frames` and `flipbook`
  are a sprite's alone.
- `turned` is clockwise degrees about the middle, the same in every language, added to what `points` does. Layout, pointing and
  cuts keep the unturned room.
- `save:<slot>` is the save's picture (`picture_meant`, `scene.md`): only the game's saves, never packed, re-read on save.
- `colour` tints by multiplying.

## What another eye sees

A panel with `eye = { of = "above", every = 2 }` shows the world from another entity (map, mirror, screen).

- `of` is looked for beside the panel, then outward, using its `view` or a plain one; a wrong name shows the panel alone and is
  logged once (`EyesOfPanels`).
- It fills the panel's inside (320x180 if unsized); a fileless `picture` beside tints, fills and turns it; `flips` mirrors.
- `times`, `every`, `lit` set cost; default is sharp, every frame, **raster** (traced 1080p costs 13 ms against 1).
- Closed when nothing of it is seen (hidden, faded, sizeless, scrolled out) or an aspect is viewed.
- A resizing panel keeps the drawn size until it is still a frame (`Sizes`), or easing restarts the eye each frame.
- It sees no interface or outline, so never itself (*Other eyes* in `render.md`). It meters its own exposure; streaming serves it
  and a capture waits.
- A joined player's far eye sees only what the host tells (`net.md`).
- Memory: 90 to 200 MB rasterized at any size, 21 to 46 MB traced small. 512 shadow cascades for small eyes were refused: map
  shadows smudged.

## Shares

- A `bar` fills by `share`; no button. `way` is `across`, `down`, `up` or `around` (clockwise ring), `thick`, `ground`,
  `ground_opacity`, filled part `shines`.
- The ring is triangles on the white texel, edges faded a pixel.
- A `picture` is cut by its `share` the same ways, over the whole (nine-slice, frame or turn alike).
- Shares outside 0 to 1 or NaN are clamped.

## What a part follows

- `follows = { variable = "health", most = 100.0 }` sets bar and picture share between `least` and `most` (reversed allowed).
- The script is the entity's own or the nearest above keeping the variable.
- **Read, never written**: `the_interface_follows` once a frame after scripts, into `Interface::follows`; laying replaces the
  share in its copy. On a music `layer` it is how much is heard (`share_followed_by`, `music.md`). Unplayed, the authored share.
- While opening, `follows = { variable = "opened" }` is progress 0 to 1 (`scene.md`); other names are said once.
- Missing or non-finite values are said once (`Following`) and show nothing.
- `words` say it per `writes` (`{}`, `decimals` to six, no minus on zero; empty leaves a caption), replacing `says` in the copy.
- `counts_over` eases to the new value (`eases`, `out`), share too, on the game clock; a returning value shows at once; nothing
  counts while opening.

## Words in every language

- **Words are looked up where a part says `key`** (`words.key`, `field.hint_key`, `panel.called_key`), else shown as written. A
  sign at the start of `says` was refused: text could start with it by chance.
- A table is `words/<code>.toml` (`WORDS`, `file_of`, `Vocabulary`: `laurus = "words"`, `version = 1`, nested names joined by
  dots), looked for beside the scene, project, then `packs/<name>/words/`, nearest key wins; not in `sources`, which an export
  would not have. Watched off frame (`WordFiles`). A bad key is left out; a bad or oversized table wholly.
- Language is the person's (`LANGUAGE`); `project.toml` `language` is the game's, English unless said, and what editing and
  capture speak (`SpokenIn`; `--language`, viewport). Voice language is separate (`sound.md`).
- **Never nothing**: a missing key falls back to the game's language, English, any; else `says`, else the key, told once.
- Values go in braces (`{coins}`, doubled for a literal), from `words.given` (script `given(#{ coins: 3 })`) and a `follows` of
  that name. A missing value shows its name, told once a game gives values.
- Plural forms are CLDR's (`zero`, `two`, `few`, `many`, `one`, `other`, by the first number or `by`); `other` is owed.
  `icu_plurals`, `icu_decimal`.
- **A form `zero` is said for exactly 0 in every language**, before CLDR's rule is asked, so a table may have words for
  none; without one CLDR's form stands. It is owed only where CLDR counts by it.
- Made-up `en-XA` (accented, a third longer, bracketed) and `ar-XB` (turned, right to left) (`MadeUp`) are computed, never
  written; they reach no script, subtitle or voice, only `--language` and the viewport, and exports only with `making_aids`.
- `Speech::incomplete` and `laurus words [project]` (`WordTables`) report missing keys, forms and values (owed by `other`) and
  fail.
- **It also says which keys nothing asks for and which letters no font draws**, and neither fails (`looked_through`; `--json`
  lists them as `unasked` and `unlettered` beside what is lacking).
  - A key is asked for by a part (`PLACES_OF_WORDS`), a lane that sets one, a variable a scene gives a script, any text of
    another TOML file but a table of words, and any text of a script. A script's text that ends in a dot or is joined to
    something asks for all that begins with it, since what it becomes is not known. Keys under `engine.`, those a pack says
    too and all of a mod's are not told.
  - **What a game's Rust asks for is said by the project**, as the engine cannot read it and a plugin registers no words:
    `keys_in_code` of `project.toml`, a key or a beginning ending in `*` (`key_in_code`; `*` alone and one inside are
    refused), with rows in *Project settings*.
  - Letters are those of the tables, values and marks left out, asked of the same faces the game draws with (`Lettering`:
    the built-in ones, `fonts`, `words.font`, `subtitle_font`), told once a language and script of writing.
- **`--gather <scene|folder>` moves words written in scenes into the table of the game's own language** (`gathered`,
  `keyed_into`), with a key of the scene's name and the entity's, made free by a number; one text twice in a scene is one key.
  - Only the text and the key change in a scene (spliced by where they stand), and a table is amended as ever. All is worked
    out and each scene read back and compared before anything is written, the table first.
  - The phrase shows what the words showed: a brace that named nothing stays a brace, and `{open}` still names its action.
  - What has a key, no letter, a field's typed text or words that a `follows` replaces is left. So is a place another scene
    writes over without a key being made for it too, since the key would win over what is written.
  - A script that writes into such a place is named, as a key is looked up before what it writes.
- **Translators get gettext `.po`** (`--out`, `--in`, `--language`): key as `msgctxt`, game language `msgid`, CLDR forms
  (`plurals.rs`); forms never counted by are left out, too few forms refused by key.
- **The form for none has no place in gettext's forms** of a language that does not count by it: it goes as an entry of its
  own, `msgctxt` the key and `#zero`, after the key's, where the language or the game's words have one. It is not counted
  among the keys, and it comes in only beside an `other`. A real key spelled so is itself.
- **A table is amended, never rewritten** (`Vocabulary::amended`, `toml_edit`), byte-identical where unchanged, read back before
  writing, all worked out before any is written (`write_whole`).
- Incoming `.po` is distrusted (`Catalogue`: capped, `Slip` with line; language from file name or `--language` only). Fuzzy
  entries are left out; a translation no table takes is refused by key.
- Changed `msgid` over an older file is marked fuzzy, keeping others' remarks. A file holding what tables lack is never
  overwritten (`Error::TranslationsNotBroughtIn`).
- Engine words are `laurus-runtime`'s `words/en.toml` under `engine.` (`EngineWords`, `TABLES`), overridable by a game. Only
  English, until someone can vouch. A new setting or action owes a line. The editor reads it `in_english`.
- **All changes at once in play**: `Speech` is asked anew each layout; scripts hear `speaks` and use `words_of` (`script.md`);
  language is on the tape.
- Right to left mirrors the interface (`mirrored.rs`) unless `mirrors = false`, only via tables. Pad and key left and right go by
  sight.
- A line's direction is its language's (direction mark), other-direction values isolated.
- Fonts per script, `fonts.arabic = "..."` by Unicode script name, read on first need and exported. No more built in (size) and
  never system fonts (they differ per machine). A letter no font has is told once.
- `leftward.rs` fixes `cosmic-text` 0.19 misplacing mixed-font right-to-left words; remove when a release does.
- `scenes/market` is the Arabic sample; its font holds only its table's letters.

## Words that name a key

- **`{open}` shows what action `open` is bound to**, now, in any words: `Keys` resource, `keys_of`
  (`interface/keys_shown.rs`), script actions first.
- A given value of the same name wins. In words as written an unknown brace is left; `{{open}}` is literal only around an action
  name.
- Keyboard or pad by last use (`Pointing`'s `is_by_a_pad`, on the tape; pointer motion is neither); a way shows keys as laid,
  W A S D.
- A key is a cap; mouse and pad parts are **our own sign glyphs** (`Shows`, `Sign`, `font_of_signs`), shaped like letters, no
  maker's art: known letter pads show letters, others position (`Pads`).
- Caps (`caps` of `Shaped`) never break from their letters. Screen readers get names (`called`), from the table
  (`engine.source.space`) else English.
- **A key is called what the person's board writes** (`Caps`, `platform.md`), also in Settings and readers, before tables; US
  position names where unwritten, unknown (capture) or no font has it (`has_a_font_for`). On the tape via `Pointing`.

## What eases

- Scripts fade, slide, grow, shake (`me.fade(0.0, 0.5, "out")`, `script.md`). The whole panel with children is moved after
  layout, so neighbours do not make room. `the_interface_eases` feeds `Interface::eases` after follows (`Eased`); authored data
  is never written.
- `CURVES` are `linear`, `in`, `out`, `in-out`, never overshooting; zero seconds is immediate.
- Fade is to an opacity, slide to an offset, grow to a factor (to eight, in 24 steps a doubling, or letters remake each frame).
  Ends are held.
- Faded out or grown to nothing is no button.
- A new ease of a kind starts where the last stands; kinds run together.
- A shake dies away by time-since-start waves, so tapes replay it; a second starts at the stronger.
- Game clock, so pause holds. `Easing` is not saved; unplayed, nothing eases.
- An ease of what shows nothing applies to the nearest below that does (`nearest_shown`), so a brought prefab moves as one.

## What is made many times

Floating numbers are prefabs brought and let go (`brought.rs`, `scenes/scripts/heads-up.rhai`).

- `bring("struck.toml", at, #{ ... })` overrides like a scene entry; `at` is a place or parent. Order rows by `rank`, since id
  `brought-10` sorts before `brought-2`.
- Let go by `remove`, `goes_after` seconds or `goes_once_eased`, on the game clock, after `the_interface_eases`.
- **What is leaving is not saved** (eases are not saved); what was brought and kept is.
- At most `MOST_BROUGHT` at once, loaded ones counted; past it refused. About 30 us per one, nothing left behind.

## Labels

- A `label` stands the panel where its entity is seen (`stands` picks the point); farthest first, fading in the last fifth of
  `reaches`, hidden behind the eye. `shrinks_from` shrinks to `smallest` in 24 steps a halving (the sheet would fill otherwise).
- `stays_on_screen` holds at the edge (`apart`), hidden by nothing.
- A `points` picture (drawn pointing up) turns toward the target only while held. Not a script bearing: the engine would be
  editing authored data.
- `hides` hides per pixel against the G-buffer (`ahead` of a `Piece`), not physics. Buttons stay unless `must_be_seen`.
- **Visibility is known a frame late** (`Interface::sights`, `render.md`): under a quarter seen is `Unseen` until half, so no
  flicker; on the tape. Entities without ids are never hidden.
- `the_interface_hears` places labels by the watched entity; a flight without one has no world buttons.

## Buttons

- **`the_interface_hears` once a frame in `Sense`** lays out for the `Pointing` screen, so a tape replays menus without pictures.
- While an `is_on` button is shown, context `interface` is above all: navigation, Enter, Space, `PadSouth`, pointer, wheel; other
  keys reach the game.
- A chosen button `tells` its entity and ancestors (hook `told`, `with_it`); Rust reads `Chosen`.
- A button that comes to be stood on calls `stands_on(what, button)` on it and its ancestors, once a change, whether or not it
  `tells` anything (`take_what_is_newly_stood_on`). One `Interface` has one stood-on button, so whose menu it is shows by where
  the script sits.
- **A double press and the second button of the mouse are told by a third thing `told` is handed**, `how`:
  - `"double"` for the second press in a row of the pointer on one button, within `PRESSED_AGAIN_WITHIN` and
    `PRESSED_AGAIN_AS_NEAR_AS` as a word is chosen in a field. The first press is told at once, never held back, and a third
    is a single one again. A script whose `told` takes two hears it as any press.
  - `"second"` for the second button pressed over a button, which does nothing else: nothing is chosen, ticked, typed in or
    stood on. A script whose `told` takes two hears nothing of it (`ToldOfAPress`, `HowPressed`). It is read off the events
    (`has_pressed_second` of `Pointing`, so replays hold it, and a tape has gestures of its own for both, `game-tests.md`)
    and not bound, and the game's own bindings hear it as ever.
  - **Whoever has one button, keys or a pad reaches neither, so a game offers the same another way**: a button of its own,
    or a list opened from the one stood on.
- A held way repeats (0.4 s, then 0.09 s; `Going`) by `Clock::passed_outside`, as menus run paused.
- Nearest the way is by gap beside and ahead, not centres. In `wraps` and `grid` the rows win first: left and right stay in
  the row, up and down take the next row that has a button, however much straighter a farther one stands.

## What keeps to itself

- **A panel with `keeps_to_itself` holds keys, pad, pointer, wheel and typing** while it shows: not hidden, not faded out, not in a
  hint. Of several the one laid last holds. An open `aside` is the same mechanism (`innermost_that_keeps`): the innermost open
  list within the holder, else the holder. What it opens from within is reached; a list opened behind is closed.
- A press outside it does nothing, and the interface is above the game even where it has no button. Beside an open list the press
  only closes the list. What was carried from behind is given up, what was typed in behind is done.
- **As it comes the first button (the chosen option where there is one) is stood on; as it goes, the one stood on before**, if
  still there (`settles_who_keeps`). One that goes from under another hands its own on. A script's `stand_on` picks another.
- A button that is off (`is_on`) is stood on by nothing; `off`, `off_opacity`, `off_shines` say how its panel looks, and
  `held`, `held_opacity`, `held_shines` how it looks while the pointer or `CHOOSE` holds it. Unsaid they change nothing.

## What a button can be

`tick`, `slider` or `field` beside `button`; it `tells` after changing.

- A `slider` drags past its ends; left and right move by `step` without leaving it.
- A `field` holds typed `words` (`most`, `hint`, `is_secret`); Enter or leaving tells, Escape restores silently.
- **While typing no key reaches any context** (`Controls::keys_are_typed_with`); keys held at the end stay unheard until
  released. Input is `Strokes`, on the tape.
- **A `Stroke` is what was meant, not the key** (`Strokes::hears`), so paste and composition replay without clipboard or input
  method. Shortcuts go by the letter.
- Caret between graphemes (`typed.rs`); left and right go visually, Home and End logically. Input is bounded, controls dropped,
  breaks become spaces in one-line fields; a script may change text, so the caret is reclamped.
- **A secret is never copied, cut, offered or told.**
- A settled selection is offered as primary (`Interface::take_what_is_selected`), not mid-drag or twice.
- Middle click pastes there: the session asks only over a field; the answer is `Stroke::PastesAt` with the point.
- Composition is underlined at the caret and in no part; any other stroke breaks it (`writes_at` answers nothing a frame,
  `platform.md`). Input methods are told surroundings and may `Stroke::TakesBack`.

A field with `lines` over one (secrets have one):

- `lines` is visible height (not the length bound); wraps are display only, `\n` only where typed or pasted.
- Enter breaks (`Stroke::Breaks`, done in one-line fields), Ctrl+Enter is done; pads have a new-line key there.
- Up, down and pages go by shown rows keeping position; it follows the caret, the wheel looks without moving it (only while
  typing). Readers are told the same rows (`accessibility.md`).

## What menus are made of

- **A `choice` is one word**: `chosen` is what the chosen `option` `means`; options hang anywhere below. A user change `tells`
  with the choice; script or style writes do not. Unmatched chooses none, duplicates the first, said once (`Amiss`).
- A tab is an option that `opens` a page (beside, then outward; the first where none). Ctrl+Tab, Page Up and Down or shoulders
  turn pages (`Interface::turns_the_page`).
- **An `aside`** is lifted out of its button, laid last by `stands` and `apart`, flipping and clamped to the screen
  (`lay_beside`), clipped by no list.
  - `chosen`: a dropdown (`sign`, button says the choice). While open only it is reached, type-to-find, outside press closes and
    does nothing else. Empty ones do not open.
  - `pointed-at`: a tooltip after `after`, never reachable.
- **`drags`**: picked up by drag, still press, choose or `pick-up` (`by_choosing` off: drag and key only); **no button need be
  held**. Keys go through shown `takes` places; back gives up, `pick-up` again drops.
- **The engine moves nothing**: places take `kinds`, the nearest script may refuse (`would_take`, `refuses` colour), then
  `picks_up`, `sets_down`, `puts_back` run on thing, place and ancestors (`script.md`).
- Contexts `OPENED`, `PAGES`, `CARRIES` (`handling.rs`) are entered only when needed, so Escape and shoulders are otherwise the
  game's; rebindable.
- Open, carried and pointed state is the `Interface`'s, never saved; tapes reproduce it.
- While editing, asides and hidden pages show when selected (`Interface::looks_into`).
- **A long list needs no bringing in by parts**: at 10 000 rows a frame of two layouts and a draw takes about 0.09 ms still, 1 ms
  scrolled and 1 ms with a row's words changed (`what_a_long_list_costs_a_frame`), and 5 ms at 50 000; only laying out places
  still goes by its length. The first layout, a style that changes and a window of another height read or measure every row.
- **Past `MOST_BLOCKS` entities whole last rows of the longest list are left out** (`left_out`), the screen itself counting as
  one: a list never goes and leaves its rows loose; warned of once (`LeftOut`).

## Letters on the screen

- A pad typing into a field brings an on-screen `Keyboard` (`LastPress`; a key or mouse never does).
- It is the engine's own world, sheet and `Interface` like `Menu`, drawn by `Screen`; no script or save sees it; pad only.
  The project's fonts are brought to it as to the game's interface.
- Context `keyboard` (`on_the_keyboard`) above all; `PadEast` deletes or on an empty box restores; keys held across its
  appearance are not heard.
- **It types `Strokes`** (after window strokes, before pointer and keys), so tapes need neither keyboard nor pad.
- It lifts the field's top panel above itself (`makes_room_below`), subtitles too (`video.md`); follows `WORDS`; keys do not
  repeat.

### Alphabets

- **A layer is an `Alphabet`** (`interface/keyboard/alphabets.rs`, the one place for layouts and marked forms): Latin, Greek,
  Cyrillic, Arabic, Hebrew, Devanagari and Thai, each in the order its people type in (ЙЦУКЕН, Arabic 101, SI-1452,
  InScript, Kedmanee), Ukrainian and Persian with their own letters where `uk` or `fa` is spoken or asked. Each key
  lies where it does on a real keyboard, those of Arabic and Hebrew too (ض and ק where Q is); their marked forms alone run from
  right to left. Figures and signs are the same on all.
- **The layer of the language spoken is shown first** (`Alphabet::of`), one key goes round the others from Latin on, so an
  address or a code can always be typed.
- **A layer whose letters no font at hand draws is passed over** (`has_a_font_for`). The engine's own draw Latin, Greek and
  Cyrillic; the others need a font the project names under `fonts` for their script.
- Shift is capitals where an alphabet has them, the second page of Devanagari and Thai, and absent from Arabic and Hebrew.
- **Chinese, Japanese and Korean have no layer** and get Latin: thousands of signs want an input method, and kana or hangul
  alone would be half of one.
- Every letter of every menu language but those three is typed (`every_letter_of_the_alphabet_of_each_language_of_the_menu_is_typed_on_its_layer`):
  a language added to the menu owes its alphabet there.

### Marked letters

- **A press types the plain letter at once.** Held on (`HELD_UNTIL_MARKED`), or with `PadWest` at once, its marked forms
  take the place of the figures: left and right pick, letting go types, East or Back puts them away.
- A letter held on was typed already, so a pick takes that one character back (`Stroke::TakesBack`, not `Takes`, which would
  take a whole cluster of a Hindi or Thai syllable), and only where the press wrote something.

## Lists

- A `scrolls` panel clips its inside by arithmetic on corners.
- **What scrolls is cut by the round corners of its list**, and of the lists that one scrolls in: the triangles are cut
  against the outline as they are drawn (`is_rounded_by`), faded over a pixel at the arc, with no shader and nothing done
  where corners are square or nothing reaches one.
- **What is cut away takes no pointer** (`is_cut_by_a_corner`): no press, hover, hint, wheel or paste there, and nothing
  that scrolls in the list lies there; it goes to what is behind, the list's own panel or one beneath. The point is held
  against the arc, the middle of the faded pixel, by the `Rounding` the drawing cuts by, for each list it scrolls in.
  - A button's own round corners and those of a panel that does not scroll cut nothing: it is pressed over its whole
    rectangle. A list's bar is no row of its list and is cut only by the lists that list scrolls in; where a row under it
    is cut away, the bar takes the press as where no button lies.
  - `place_to_press` and `place_in_sight` give a place inside the arcs while any part of the thing is (`place_no_corner_cuts`),
    and one wholly in a corner is `OutOfItsPanel`. Keys, pads and a screen reader still reach it.
- **The bar of a list is dragged by the pointer, and a press beside it goes a page toward it** (`presses_a_bar`); keys and
  pad go through the list as ever. The platform seam has no touch.
  - It takes a press over `WIDE_TO_BE_PRESSED_AT_LEAST` (24) across where no button lies under the pointer. Where one does,
    the button has it, but under the bar as it is drawn, so rows that reach the edge lose nothing that was seen to be theirs.
  - A bar that is not seen (`opacity` 0 of a list not gone through) takes none. One dragged is drawn wider and whole.
- The wheel moves the innermost list; button traversal scrolls; **list buttons come before those beside it**; only seen ones are
  pointable.
- A list without buttons is focused and read to its end; where no button shows it takes keys only with `takes_the_keys`, or a log
  would take the game's arrows.

## What lies under a point

- `Interface::lies_at` (topmost, innermost first) and `Interface::is_laid_in` are for editors, from the last layout; a panel with
  nothing to see counts only around one seen. `Stage::panels_at`, `Stage::panel_of` by stable id.

## The pointer

- A `pointer` picture beside a panel (innermost wins) or on a panel-less entity (whole game) (`Interface::points_with`). It is
  **the compositor's cursor**, never late, absent from captures and tapes (`platform.md`).
- Sized in display points (`high`), hotspot `across`, `down` as shares.
- The system pointer stays until the picture is read (`PointerDrawn`) or if it fails. In the editor only while the game has the
  viewport.

## How it is seen

- Laid over the world at reference white, under editor panels (`render.md`); debug views omit it.
- **Colours are authored in the working space and reach the display whole** (extended sRGB over BT.709, `color.md`); `shines`
  multiplies reference white, on the part whose colours it is; a `ground` never shines.
- Shaped by `cosmic-text`; Inter and two sign fonts built in (`EmbeddedFont`, each with the licence an export carries), or `words.font`; a missing font is logged and stood in for.
- `Emphasised` (`emphasis.rs`, a runtime component, stored by no scene) leans, bolds (`HEAVY` in `CacheKey`), colours or
  underlines without moving letters.
- **`swash` is guarded by `Pen` (`pen.rs`)**: bounds first, `FARTHEST_FROM_ITS_PLACE`, `MOST_PIXELS`, `MOST_LAYERS`. **Embedded
  font pictures never reach `swash`** (it allocates sizes it only read): `ttf-parser` finds them and `laurus-asset` reads the
  PNG.
