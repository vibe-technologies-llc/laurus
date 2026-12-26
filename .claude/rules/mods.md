---
paths:
  - "crates/laurus-scene/src/altered.rs"
  - "crates/laurus-scene/src/altered/**"
  - "crates/laurus-scene/src/release.rs"
  - "crates/laurus-scene/src/manifest.rs"
  - "crates/laurus-asset/src/files.rs"
  - "crates/laurus-runtime/src/mods.rs"
  - "crates/laurus-runtime/src/mods/**"
  - "crates/laurus-runtime/src/interface/menu/mods.rs"
  - "crates/laurus-runtime/src/interface/menu/mods/**"
  - "crates/laurus-runtime/src/net/greeting.rs"
  - "crates/laurus-runtime/src/saves/**"
  - "crates/laurus/src/checking.rs"
  - "crates/laurus-editor/src/over_a_game.rs"
  - "crates/laurus-editor/src/editor/modding.rs"
---

# Mods of a finished game

A mod is a pack (`asset.md`) whose `pack.toml` has a table `[mod]` (`Modifies`): `game`, by the name its project has,
`from_release` and `to_release`, `needs` and `cannot_be_with`, by pack name. Name, release, author and licences are the pack's
own. Names are compared as `words_of` makes them, so case and spaces do not matter.

- **A game takes mods where its `project.toml` says `takes_mods = true`**, and may say its own `release` (`Release`: up to six
  numbers with dots; a highest of `1` lets in `1.5`). A game that says no release suits every mod.
- **Only an exported game has them** (`ModsOfAGame::around`): in a project a file is just edited.
- They lie in `added/` beside the game or in `mods/<game>/` beside the person's saves (`Folders::mods_of`), `MOST_MODS` at
  most. A pack in `added/` without the table is laid as ever: always on, in name order, beneath all mods. One that cannot be
  opened, or that is garbled and speaks of the table, counts as an unreadable mod and is
  not laid.

## What is on

- **The choice is the person's** (`Choice`): `games/<game>/mods.toml` in their settings, in order, by name and release. A new
  mod is off. One turned on and since replaced by another release is off until it is turned on again. A file that cannot be
  read plays no mod and is never written over.
- `left_out_by_what_they_say` leaves out what does not fit and says why (`LeftOut`), going round until nothing changes: what
  needs a mod left out is left out too, and of two at odds the later is.
- **Mods are laid when the game is started or begun anew from the menu** (`lays_the_mods_of`, `lays_the_mods_anew`), never
  while a scene is played. What is played is one answer a game's file, for the process (`ModsPlayed::over`), lent to every
  world as a resource.
- **No mod locks anyone out**: `is_trying` is written before mods are laid and taken away once a scene was shown for
  `FRAMES_UNTIL_ITS_MODS_WENT_WELL`, a server has opened, or a game with a frame shown was closed (`Trying`). Found at the
  next start, it plays none, sets `has_failed`, and the menu opens on its Mods page. Any change there takes that back.

## What a mod changes

- **Whole files** lie over the game's own of that name, the later on top.
- **`first.changes.toml` changes `first.toml`** (`altered_by`, `Alters`, `Altered`): of a scene or prefab `[entities.<id>]` by
  field, `[added.<id>]`, `gone`, `without` and the scene's own parts; of any other authored TOML its tables, merged deeply,
  and `without` of dotted paths. Changes of two mods both hold; where they set one field to two values the later wins and
  `Met::ByBoth` names both. A change to what is not there is said and passed over.
  A key that holds a dot is named by a list of keys in `without`, as `["a", "c.d"]`, and `as_placed = ["gate/bar"]` drops what
  the file itself says of something inside a prefab, so that it is as its prefab has it again.
- **`Alters::leading` is the way back**: the changes that lead from one file to another, field by field, a field spelt anew
  with the same meaning being no change. It tries what it found before giving it, and gives none where changes have no words
  for the difference: a file of another kind or version, names called anew taken back. Changes made earlier that find nothing are carried
  over, as long as they stay without effect.
- **They are applied once, in order, after whole files are laid** (`reckoned.rs`), and what comes of it is one more layer on
  top (`lay_with`), held in memory. Every reader goes through `files`, so scenes, prefabs, regions, words, stories, casts,
  materials and a table of a game's own are all covered and no reader knows of mods.
- **Not let in**: `project.toml`, `pack.toml` and cooked files are not changed, and a mod's own `project.toml` is hidden.
- **Slang is not let in**, neither `.slang` nor `cooked/surfaces`: an exported game has no compiler, and code cooked elsewhere
  would run on the card with nothing that bounds it. A mod's materials are those of plain values and pictures; one made of
  nodes or code that the game did not cook is drawn as one whose code is missing.
- Scripts are let in, under the budget every script has. Nothing of a mod is read beyond its manifest until it is turned on.

## Told

- `PlayedMod::notes` hold what is amiss (`Note`), in the log and under the mod's row; six are shown and the rest counted.
- **A save's head names the mods it was made with** (`Head`), and `brought_by_mods` the entities in it that a mod brought.
  Loaded where others are played it asks first, naming the missing and the new (`OthersThan`, `Wish::LoadAllTheSame`); what a
  missing mod brought is dropped by `Lacks` in `called.rs`. What a mod changed of an entity since stirred stays as saved. A
  save in a scene only a missing mod has is not loaded, and says so.
- **Two play together only with the same mods** (`Greeting`): name, release, order and a digest of the files the game is
  played by. Sounds, films, fonts, words and cooked textures do not count (`is_played_by`); pictures do, since ground is made
  of them. A mod of none but those is told to nobody. Both sides know what differs (`mods_that_differ`).
- `laurus pack` refuses a mod whose changes do not read, and `laurus check <mod>... --over <game>` holds one or more mod
  folders or `.laurus` packs in order against the game and each other (`mods_checked_over`, `CheckedOver`, `FoundOver`,
  `met_by_a_folder` for a lone folder's changes): `left_out_by_what_they_say` tells another game, other releases, missing
  `needs`, `cannot_be_with` and unreadable mods, changes are reckoned over the game and each other (`Met::ByBoth` and
  `AlsoBroughtBy` are told with the later winning and fail no check), and `--json` carries every finding typed.

## Making one

- **A mod is made in a folder of its own with the game beneath it** (`GameToMod`, `files::lay_beneath`): what the folder lacks
  is read out of the exported game, `pack_around` is of those files alone, and `files::lies` says of each whether it is the
  folder's, made by its changes or the game's. The game's folder is never written, and its packs are opened anew for a read
  and held by nothing a running game would wait for. The mods it `needs` are laid between where the person has them; one that
  is missing is said (`LeftOut::Lacks`), as is a release it does not fit.
- **The folder does not say where the game is**: that is of this machine, and a pack is made of all the folder holds.
- **Saving goes through `saved_over_a_game`** wherever an authored file is written, and it settles how the file is kept
  (`KeptAs`): a file of the game becomes its changes, one that comes to what the game has loses them, one the mod holds
  itself or that is new stays whole, and one changes have no words for is written whole and said in the log. What no
  game lets in is refused with the same `Note` packing goes by (`Note::of_what_is_not_let_in`).
- **Changes a person or another program writes meanwhile** are found by `looks_again_at_what_it_changes`, which walks the
  folder and so is asked twice a second and not each frame.
- **`--mod <file>` tries one for a run** (`tries_the_mod`), window or served: it goes by `left_out_by_what_they_say` as any
  other, is refused with the reason where it would be left out, and neither reads nor writes what the person has chosen. A
  game whose program is its own has the option only where that program reads it.
- **`laurus new <folder> --mod-of <game>`** begins a mod through `GameToMod::at` and `GameToMod::begins_a_mod`, for a game
  given by the folder of an export or of a project that takes mods, refusing one that does not (`TakesNoMods`) or a folder
  that is not empty (`AlreadyThere`).
- **The check of a mod's folder** (`Uses::of`) reads each file as it comes out over the game, says every note of the changes
  and every file no game lets in as `Finding::OfAMod`, and does not call a file unnamed that the game has too.

### In the editor

- **A mod is begun from the hub or by its command** (`Ask::NewMod`, `editor/modding.rs`); a game refused leaves the dialog open
  with the reason and makes no folder. It then opens as a project does, with no `project.toml` of its own.
- **The memory holds where each mod's game is** (`OverAGame`), of this machine and never in the mod. Every way into a scene goes by
  `lies_over_its_game` first: a game that is gone, no longer takes mods or is another release than the mod is for asks
  where it is (`Dialog::WhereTheGameIs`) before anything opens. The person's answer is taken even where the release does
  not fit, which is then said.
- **Every authored file is written by `writes_text`** (`over_a_game.rs`), which goes to `saved_over_a_game` in a mod. A new
  writer of files uses it, and asks `is_there` and `files::is_file` rather than the disk, or it would not see the game.
- **What is the game's is not moved, renamed or deleted** (`Refused::OfTheGame`), and a file of changes stays beside the name
  it changes. *Change it whole* (`holds_whole`) copies the file as it now stands into the mod; a script or a picture of the
  game can only be changed so.
- **A brush over a picture of the game asks first** (terrain heights, holes and what is painted): its ring is drawn as ever,
  its first press changes nothing and asks to change the file whole (`Dialog::HoldWholeToShape`), and once that is said the
  brush goes on, each stroke one deed. A picture that a stroke begins is the mod's own and asks nothing.
- **No surface of nodes is made in a mod** that the game was not cooked with, since it would be drawn as one whose code is
  missing. Every material deed refuses it (`brings_a_surface`, `Error::SurfaceOfAModsOwn`), comparing the Slang the nodes
  come to with what the material and the game's file of that name come to, and so does beginning a material of nodes.
  Moving nodes, changing what is read from the material's row and going back are let in, as are a material of plain values
  and one made after a material of the game.
- **Packing refuses the game's folder.** *Try it in the game* packs into the settings' `tried/` and starts the game's own
  program with `--mod`; the pack goes when the game ends, and an ending that failed is said.
