---
paths:
  - "crates/laurus-scene/**"
  - "crates/laurus-runtime/**"
  - "crates/laurus/**"
  - "scenes/**"
---

# Scenes, and playing one

## The authored file

A scene is TOML a diff can read (`laurus-scene`, `scene.rs`): `laurus = "scene"` and `version`; parts of the whole (`[sky]`,
`[day]`, `[clouds]`, `[fog]`, `[wind]`, `[weather]` (`weather.md`), `[flat]`, `[grain]` (`color.md`)); then `[entities.<id>]`, each a
`name`, `parent`, `order` and a line per part:

```toml
[entities.lantern]
parent = "arcade"
place = { at = [1.0, 2.5, 3.0], pitch = -90.0 }
lamp = { lumens = 900.0, kelvin = 2100.0 }
spot = { inner = 20.0, outer = 45.0 }
```

- **The key is the stable id** (`Id`: small letters, digits, dashes). It stays when the `name` changes, and is what parents,
  scripts and undo hold. A slash says what is inside something placed (*Prefabs*).
- **Siblings stand by the id their `order` says, else their own** (`stands_by`), so moving one changes one line and names
  nothing that could go missing. A list on the parent was refused: any two edits below it would conflict.
  `orders_to_stand_in` rewrites unmoved siblings only where there is no room. Where a part has its own order (`rank` of a view,
  panel or point, the start of a thing in a cutscene), that wins.
- **A part is declared once, by `part!`**; component, stored form, refusals, access by name and inspector rows all derive from
  it. A game registers its own in the `Registry`.
  - Part and field each need a `says` line, one sentence as data; without it they do not compile.
  - No two parts share a name (`register` refuses, `with` stops the program).
  - The `Kind` says what a field holds, so tools act on it: `Kind::Entity` and `Kind::Entities` (at most `MOST_ENTITIES`, all
    renamed at once so two that swapped stay two) follow an id change; `Kind::Keys` refuses what is wrong in it (`cutscenes.md`);
    `Kind::Files` has every file read before the scene opens, packed and renamed with a move.
- **`known_as` is what entities are called together** (`KnownAs`, `Kind::Names`, `Value::Texts`): a list of at most
  `MOST_NAMES` names of small letters, digits and dashes, `LONGEST_A_NAME` long at most (`is_a_name`). A prefab change replaces
  the whole list. The editor's search over the tree finds by them; its inspector edits them a row each.
- **The inspector's layout is declared with the part** (`shown:`, `Group`, `Shown`). It holds nothing a file stores, so
  rearranging is no format change.
- **Only what differs from the unsaid value is written**, so changing an unsaid value is a format change and takes a step.
  **A part's `looks` fields are the exception**, those a style may say in its place (`interface.md`): a said one is written even
  if equal, since it stands over a style, and `{ nothing = true }` says nothing. `Spelt` remembers which wherever a part is
  read, set or copied.
- **Each part has its own version**: `steps` are its migrations, `[versions]` says which parts are past their first, `STEPS`
  are the scene's. Steps work on the table, before anything is read.
- **The scene says what an entity was once called**, under its header (`CalledAnew`), so older saves find it:

  ```toml
  called_anew = [
      ["lamp", "lantern"],
  ]
  ```

  Lines stand in order and are only ever added to: a log, so it outlives a removed entity and tells apart two that had one
  name in turn. Only the file's own ids (a prefab says its own). Alike ids, two ids with a slash, anything but two ids, or
  more than `MOST_CALLED_ANEW` refuses the scene. Lines are gone through once each, so no ring loops.
- **One side may lie inside a prefab**: `["gate/flame", "gate-flame"]` is what parted from it, `["lamp", "gate/lamp"]` what went
  into it, and the other way round once undone. These cross files, so `takes_across` looks at the scene's own lines before any prefab's.
- **The editor writes them for every project** (`editor.md`): it cannot know whether a game was given away, and a wrong guess
  loses a player's progress. By hand, add the line in the release that renames.
- **An unknown part is kept and written back** and logged, so opening without its game loses nothing.
- **Nonsense is refused before anything is built** (`Wrong`, naming entity and part): out of range or not finite, unread
  fields, missing parent, parent chain past `DEEPEST` or in a ring. Fields belonging to one other part name that part.
- **Units are said once, in the `Kind`**: degrees, metres, lumens for lamps, lux above the air for the sun, kelvin, stops.
- **North is -Z, bearings turn clockwise seen from above**, pitch looks up, roll leans clockwise. A `spot` and a `view` face
  as their place does, so shining down is pitch -90.
- **The sky is the scene's, never a model's.** A sun in an imported model is ignored; its lamps are kept, times `lamps`, and
  its glow times `nits`, since exporters write emission in no unit.
- **A sky may be a picture** (`picture` of `[sky]`, EXR or HDR, `asset.md`), shown, mirrored and lit from in place of the air.
  `nits` is what a one in the file stands for (10 000 unsaid); at `turned` 0 its middle is north. `shines` picks the sun: the
  picture's (unsaid), the scene's or none (`Sky::sun_that_shines`). No moon, stars or clouds over one, which holds its own.
  `PictureOfTheSky` brings it on a thread; a scene opened to play waits; unreadable is told as missing and the air is used.
- **A `view` may be graded** (*Display mapping* in `color.md`): `lift`, `gamma`, `gain`, `contrast`, `saturation`, `warmth`,
  `tint`, a `.cube` `table` (`table_expects`: a finished picture or the log of a camera, `table_shows`) and a `vignette`. Unsaid all are none. They are ordinary fields, so
  lanes and scripts set them.
- **A `view` may have a lens and a shutter** (`lens.md`); unsaid, neither.
- **`GradingTables` brings the tables of all views**, looked through or not, so a cut finds its table. A view given another
  keeps the old until it arrives; a missing or broken one is told as missing and the view is ungraded. Exported as the plain
  file.
- **A night is asked for**: unsaid `moon_height` and `stars` are none. The moon's phase follows from where sun and moon stand.
  `above_the_sea` is how high the scene's zero is.
- **A `day` beside a sky places its sun, and with `moon_age` its moon** (`Sky::led_by_the_day`), as the sky is read: the
  written fields are never touched, so the editor and a still follow an `hour` at once. Bearings turn clockwise from north
  plus `north`; `date` 80 is the spring equinox and the hour is local solar time.
  - `day_goes_on` advances `hour` by fixed steps at `minutes_a_day` (0 stands still and writes nothing), in `f64`, carrying
    into `date` and `moon_age`; a script's hour past either end is carried too. A year is 365 days, a leap year's 366th is
    followed by the first. Saves hold the part; who joined is told and leads none.
  - A cutscene lane has the last word: on `day.hour` it runs after the clock, on a `sky` field it marks that field
    (`SkySetByLanes`) until the cutscene lands or stops.
  - **Stars turn about the celestial pole by the same clock** (`Sky::stars_turned`, in `f64` beside `Day::seen`): a
    direction goes to (hour angle, declination) by `latitude` and `north`, then to right ascension by the sidereal time,
    which is the sun's right ascension plus its hour angle, so a star cannot disagree with sun or moon
    (`a_star_where_the_sun_or_the_moon_is_lies_where_the_day_says`). `stars_bearing` then offsets the right ascension;
    with no `day` it turns the stars about the vertical. The date's wrap moves them as far as it moves the sun.
- **Fog is written by how far one sees in it** (`visibility` in metres), `level` the height it is full up to, `thins_over` the
  metres over which it thins above. A `murk` is fog in an entity's own `box` or `ball`, thinning at its edges.
- **`particles`** (`particles.md`), `effect` (`effects.md`) and `decal` (`decals.md`) are parts too.
- **An `outline` (`Outline`) draws a line around an entity and all that hangs from it**, played or edited, captured and
  filmed. A nearer one below takes over for what hangs from it, also with `shown = false`, which a script switches
  (`thing.outline.shown`). Its `behind` is how much shows where something hides it, and `means` colours it as a `sprite`'s
  does. The width is `wide_at` for all, two pixels at 1080 lines and never under one; while the editor points something
  out, the editor's width holds for every line. What the editor has chosen wins (`Outlining`). What is out of sight has
  no placing and so no line. It is told to who joined as any part is.
- **A `lamp` has `kelvin` and a `tint`, a gel** (`light_through`), linear BT.709, brought back to the unfiltered luminance, so
  `lumens` stay true. A tint says colour and no brightness (divided by its strongest channel; grey is the plain temperature to
  the bit; black gives none at once, so fade by `lumens`). No channel passes sixteen times the luminance, so nothing caps it.
  Reach goes by the strongest channel (`reach_of`), so a deep blue lamp is heeded about 3.5 times as far and costs
  accordingly. `scenes/gels.toml`.
- **A `lamp` may have a `profile` (IES) and a `spot` a `picture`** (*Lamps that throw a pattern* in `render.md`;
  `scenes/stencils.toml`).
  - A profile only spreads the lamp's `lumens`, never changes their amount; the file's own figure is logged. A switch was
    refused as a second meaning of `lumens`. A picture takes light away as a stencil does.
  - A profile's straight down is where the entity faces (ceiling lamp pitched -90), its first plane to the lamp's right. A
    picture falls upright, shorter side as wide as the cone, at most 150 degrees; `roll` turns either.
  - A bare lamp takes no picture: a cut lantern's holes already throw the pattern.
  - `PatternsOfLamps` (`lamps.rs`) brings them as `GradingTables` does. The old one stays until the new is here, and a lamp
    first seen waits for its file, so nothing flashes bare; missing or broken leaves the lamp plain, said once. A picture is
    cooked ahead, held to `MOST_ACROSS_A_THROWN_PICTURE` and not streamed, since every lamp in reach asks for it.
- **`static` (`Static`) says a thing never moves**, which is what cached bounced light is made of; unsaid it moves. Posed, or
  under a `body` or `walker`, it is lit as moving and logged once (not refused: the scene crate knows no body). `bakes` says
  whether its light goes into the cache.
- **`clouds` are of the whole scene** and carried by its `wind`.
- **A model's `kelvin` colours only what shines white in it.**
- **A view without `stops` is metered** (`brighter` offsets it). Views go by `rank`, those with a `shot` last; the first is
  where a scene opens.
- **`[flat]` makes a scene 2D**: views look down -Z showing `high` metres; `sprite`, `flipbook` and `tilemap` stand in it
  (`2d.md`).

**A part alone is text too**, for the clipboard and never a file of a project (`CopiedPart`): `laurus = "part"`, `[versions]`
where it is past its first, and one table named by the part. It is read by the steps and checks a scene's parts are.

## Hidden, and at rest

**`hidden` (`Hidden`, `is_hidden`) takes an entity and all that hangs from it, however deep, out of what is seen**: the
G-buffer, every ray, raster lighting, every other view. Lamps, murks, particles, decals, films on a sheet, cables, crowds and
water go too; a hidden sheet of water neither tints an eye under it nor muffles an ear, so the two never part. All else goes on:
it is solid, heard, scripted, animated and met by rays that scripts cast. A panel has `shown` and heeds neither.

- **One derived mark, `OutOfSight`, says it on each entity** (`hidden.rs`), and all that draws asks `Without<OutOfSight>`. It
  stands for two reasons, the part and a far region (`Afar`, `regions.md`), which only `is_far_from_all` and `is_near_again`
  set: neither shows what the other hides. **Whatever draws a new kind asks for this mark; what loads or steps it asks for
  `Afar`**, so a hidden thing stays loaded and is there at once.
- **Set only where something changed** (`what_is_told_to_goes`): a `Hidden` by tick, one taken away by a hook, a
  hanging by an observer that heeds only what is marked or hangs from what is. The reason is read up the parents, then the
  tree below is walked. It runs before each step and again after the scripts in it, likewise in a frame, and in an edited
  world. With nothing hidden it costs about 2 µs at 10 000 entities; 1000 at once about 2 ms to hide, 4 ms to rest and 5 ms to
  wake (an unoptimised build).
- One that goes leaves its slots, so its history goes; one that comes back has new ones and a `Standing` told as changed, so
  no motion is told from where it was.
- The scene's own parts (`Whole`) are never hidden nor at rest, and a mark is never stored.

### At rest

**`resting` (`Resting`, `rests`) puts an entity and all that hangs from it to rest**: hidden, and also no solid, body, joint,
walker or push, no contact, no sound, and none of its scripts, waits, easings, motion, minds, ways or cutscenes. It keeps all it
held and goes on with it on waking.

- **The mark is `OutOfPlay`, which disables**: a query that does not name it passes over what bears it, so **what steps a kind
  need not think of rest, and what has to find it all the same says `EvenAtRest`**: saves, standings, the editor's changes,
  loading, whoever counts what is asked for. `World::get`, `EntityRef` and hooks see it either way (`is_out_of_play`).
- **Clocks stand still and are not run up**: `Later`'s waits, what was brought for a time and what is about to break are pushed on
  by each step or frame at rest; a count kept in a part stops by itself.
- **On waking, whatever changed while it lay is told as changed** (`is_told_anew_of_what_changed`), from the older of two looks of
  the steps and of the frames, since a system asking by tick never saw it. A shove meanwhile is dropped.
- A script finds it by id, reads and writes its parts and wakes it by `other.resting.rests = false`. Its own cannot wake it. What
  is told to it (`tell`) is lost.
- **The person's figure at rest takes no wishes, and the view and ears stay with it** where it stands: a view, its person and what
  they hang from are looked for `EvenAtRest`.

## Headless scenarios

`Scenario::open` starts a scene with bindings, prefabs, regions and scripts, no window or GPU. `advance` feeds events through
the window's input path; record on the game, `replay` on a fresh one and compare `snapshot`, authored parts by stable id.
`Scenario::of_what_is_edited` starts from the editor's unsaved scene and writes nothing. The caller drives time and text.
Personal bindings, saves, file watching, rendering, sound output, mesh and terrain collision and region travel are outside it.

`Scenario::open_undrawn` adds mesh solids for a game's tests (`Undrawn`):

- Models, terrains, strewn and laid-along things go through the stage's code up to the upload (`follow_with_no_picture`), so
  solids match with and without a device.
- All is brought before the step that needs it (`follows_what_is_undrawn`) with time still, so disk speed and library warmth
  change nothing.
- **What cannot be read fails the scene** where a stage would leave it out: a test over a hole in the floor tells nothing.
- A sprite that breaks is refused by id (`CutOnADevice`), since its picture is decoded for a device alone. Films do not roll.

## Projects

- **A project is a folder with `project.toml`** (`Project`, `Opened`): `name` and `opens` (inside the folder). No absolute or
  engine paths, so it moves and diffs. Unknown keys are written back. Every authored format opens with the same two header
  lines (`header.rs`).
- **What it says of play**, unsaid as the engine has it: `window`, `icon`, `frames_a_second` (a limit, no aim, `begins_at`),
  `flight = false` (`nobody_flies`), `lighting` (`render.md`), `bindings` (`bindings.scripted` adds actions for scripts),
  `memory_for_regions` (MB, `regions.md`), `[sound]` with groups of sounds (`sound.md`). The order is engine, project,
  person for every game, then for this one (`platform.md`); `preferences.toml` (`fills_the_screen`, `frames_a_second`,
  `tears`, `crouch`) has the last word, and the Display choice "display" there lifts a project's frame limit.
- A project from before lighting was chosen is stepped to say `lighting = "traced"` (version 2), so a later default does not
  change it.
- `icon` is any picture inside the folder; unreadable is logged and the engine's used.
- Other keys, each with a row in the editor's *Project settings* (`editor.md`): `waiting` (panel shown while opening,
  *Staging*), `values` (`materials.md`), `making_aids` (keeps maker's aids in an export, `making.md`), `language`, `fonts`,
  `subtitle_font` and `keys_in_code` (`interface.md`, `video.md`), `summary`, `description`, `made_by`, `homepage` and
  `licence` (for a shop, *Exporting*), `voices` (for export alone, unsaid all, `sound.md`), `tests` (folder,
  `tests` unsaid, `game-tests.md`).
- **`laurus new` and the editor begin one alike** (`Opened::begun`) from a `Template`, named by `new --from` and `Walk` unless
  said, with the plain models it names, `definitions/` (`script.md`) and its own files. What is there is never written over
  (`AlreadyThere`).
- **A beginning is small enough to be read whole in a quarter of an hour**: `Empty`, `Walk`, `Flat` (a level from the side),
  `Several` (a host and who joins) and `Plugin` (a cargo package in `program/`, `program_package`). The last three lie under
  `crates/laurus-runtime/beginnings` as they are written and are carried in the program; each passes `laurus check` with
  nothing found and has tests of its own (`tests/beginnings.rs`).
  - **A package finds the engine at `program/engine`**, a link each person makes to the engine's source, with its lock file
    copied beside; no path of anyone's machine and no address is written. Its `spins.rs` is also built into the runtime's
    tests, and a test left out of the default run builds the whole package (`--run-ignored`).
  - A plain `laurus` passes over the plugin's tests; the package's own program plays them (`game test <project>`).
- **The guide is `docs/guide/`**, a page a subject, each on a beginning. Every fenced block says what it is (`sh`, or `add=`,
  `new=` or `from=` a file of the project), and tests apply it, check and test the project and parse its commands
  (`crates/laurus/src/guide.rs`).
- **A named file is looked for** beside the scene, in the project (nearest `project.toml` above, `Opened::around`), then among
  the sources (`Roots`). An unreadable project is logged and passed over.
- A word asks for a project's folder, a file, or a scene of `scenes/` by name (`scene_asked_for`).

### Samples

`SAMPLES` (`samples/listed.rs`) lists the scenes of `scenes/` the editor's hub offers (`editor.md`, *Samples*), each a
`Sample`. `Samples` reads them from what the program carries (`asset.md`), never the checkout.

- **To add one**: an entry, then `laurus samples <name>`. A scene neither listed nor in the test's `LEFT_OUT` fails
  `every_scene_is_a_sample_with_a_picture_or_is_left_out_by_name`. One made with no card at hand waits in its
  `WAITS_FOR_A_PICTURE`, and the hub shows its card without one.
- **`scenes/plates.toml` is the sample for several**: two persons, a gate that a plate holds, a crate to push onto it for
  whoever plays alone, a count each person's script adds to by telling one that keeps it in its `name` (which every
  screen reads, since what is on a screen is each machine's own), a word over each, and a line that differs for the host
  and who joined. `net/tests/plates.rs` plays it by both and alone.
- **A copy holds what its sample needs and no more**, gathered as an export is (`Gathered`, `begun_with`), laid out as under
  `scenes/` so every name still holds; a sample that is a project comes whole.
- Files not carried are looked for among the sources (`Samples::missing`); while any is missing nothing is made
  (`SampleWithoutItsFiles`). Those found stay where they are, not copied.
- A copy never overwrites (`cave`, `cave-2`), writes `project.toml` last and removes its folder if it fails.

### Packs

- **A pack is a `.laurus` with `pack.toml`** (`Manifest`): name, release, picture, and for pack and each file a `Sort`,
  `from`, `by`, `Licence` (SPDX) and licence `text`; unsaid per file is the pack's (`credit_of`). Names stay inside
  (`is_a_name_within`); unknown keys are kept.
- `laurus pack` (`pack_made`) gathers as an export does, cooks models, completes the folder's `pack.toml` and refuses a named
  picture or licence that is not packed (`NotInThePack`). It goes to the person's `packs` library.
- A `pack.toml` may also lie beside loose files (`fetch.md`). Nested ones merge into the pack's manifest, nearest first and the
  pack's own word on a file before them; a broken one refuses the pack, since a credit would be lost. It is no scene.
- **A project names its packs** (`packs`, laid in order, `is_a_pack_name`), kept as `packs/<name>.laurus` so it travels whole,
  read as at `packs/<name>/` (`asset.md`). Taken out, the file stays but is not laid, so what names it is missing.
- **A pack is kept once** (`brings_in_a_pack`): linked where possible, else copied; same bytes are taken as they are, another of
  the same name is refused (`AnotherPackOfThatName`). `links_a_pack` does only the instant link; `brings_in_a_pack_told` copies
  with progress and stops leaving nothing. A pack that is a symlink is copied, so a project never holds a link out of itself.

### Exporting

- **`laurus export` makes a folder that runs by itself** (`exported`): a program and `game.laurus`, a pack of the project but
  for what is hidden, linked to by a model, itself an export or in `definitions/`, `tests/` or `tools/`. A program with no scene plays the pack
  beside it (`packed_beside`).
- **The program is the plain `laurus`, or one of the game's own** (`exported_with`): `--program <file>`, anywhere, before
  `program` in `project.toml`, a finished one, or `program_package`, a folder of a cargo package (both kept inside the project
  as any path there, not both, and the package not the project itself). A package is built by `cargo build --release` with an
  argument list, no shell, its progress told line by line, and the one binary it makes is packed (none or several are refused).
  **Only an export builds or runs anything**: opening, checking and cooking a project read these two as paths. Neither the
  program nor the package's folder is packed or checked as a file of the game, so keep its `target` inside it. The export
  dialogue says what will be packed or built before it begins, and the plain program beside the editor is not needed then.
- **An export is looked through first** (`Uses::of`), before anything is written or built: what is broken refuses it
  (`ExportOfTheBroken`, told as `laurus check` tells it), and so does a program built by `dev` or `quick`, which lack
  `release`'s optimisation (`ProgramNotReleased`), the plain one included. `--anyway` and the editor's *Export anyway* go
  past both (`Shipping`). The profile is a second stamp beside the engine's (`PROFILE_IT_IS_BUILT_WITH`), read and never
  run; a program without one is let through with a word. The program is copied whole or not at all, with its permissions
  (`write_through`).
- **A program of the game's own is read, never run** (`NotShipped`): an ELF of 64 bits for this processor with leave to be run
  (`Unrunnable`). **Another version of the engine is refused only where its stamp is found**:
  every program that makes a `Game` holds `laurus-engine` and the version of the runtime between two bytes no text has. A
  program with none is taken, and **two builds of one version are not told apart**. The plain program's header and version
  are not checked.
- **An export says which processors its program runs on** (`Processors`, `Exported::runs_on`), from a third stamp of the
  features it was compiled with (`FEATURES_IT_IS_BUILT_WITH`): `x86-64`, `-v2`, `-v3`, `-v4`, or that kind of processor
  alone where it needs something past the levels, as `native` mostly does. What is past the baseline is listed; the
  editor warns of it, and it never refuses. A program without the stamp is taken with a word. Nothing is said of it in
  `--sizes`, which is of sizes. **A `program_package` is built for the baseline** unless the person set `RUSTFLAGS` or
  `CARGO_ENCODED_RUSTFLAGS`; what `RUSTFLAGS` then says replaces the flags of the package's own config. The plain
  program is built for it by `cargo xtask ship` (`build.md`).
- **An export says what takes the room** (`Sizes`): every file it wrote, each entry of `game.laurus` as stored (compressed),
  its index, the program, icons, sums, metainfo and licences, by kind, adding up to the byte; the single file of
  `--one-file` is not counted. Files already in the folder that this
  export did not write are not counted. A cooked file shared by several sources is one entry naming them all; entries holding
  the same bytes under two names are each counted and say which the other is. The kind goes by the name and, for heights and
  holes, by the terrain that names them. `laurus export` prints it with the largest, `--sizes` writes all of it as JSON, and
  the editor shows the same totals and largest when an export is done.
- **An export over an earlier one is a small update** (`Layout::Kept`, `asset.md`): what did not change stays where it lay in
  `game.laurus`. `--from-scratch` (`Layout::Anew`) lays it out as a first export. Both, the editor's dialogue and `--sizes` say
  how much is new against the last export (`Since`), and nothing where there was none. Holes are counted in `Sizes` beside the
  index.
- **What lies outside the project comes too**, under the name asked for, from `sources`, with subtitles and the clips and
  models they are from (`video.md`, `motion.md`). What is not found is said and stops nothing.
- Voices of every language go with their line unless `voices` lists some (one a scene names still goes). The export says which
  lines lack which language (`Voicing`, `Exported::voices_lacking`); only lines voiced in some other, or `sound`s of group
  `voices`, are owed one.
- **A script's quoted texts that look like files are packed** (`files_named_by`, `files_used_by`, `looks_like_a_file`: no space,
  a known extension) and read in turn, and so are those of a table a script reads (`script.md`, *Tables of a project*). A scene
  named by a bare word is not seen.
- **The folder holds no `.desktop` entry, and nothing is installed by exporting.** The spec wants absolute paths, so an entry
  made at export breaks when the folder moves. The plain program writes one where it lies now, asked by `--install-entry`
  (`entry_installed`), with icons, under the person's own `XDG_DATA_HOME` alone, and takes both out with `--remove-entry`
  (`entry_removed`). Run again after a move, it mends it. A path no entry can spell (`=`, a control character) is refused.
  **A program of the game's own answers these only if its `main` calls the two**, so the export says how only for the plain
  one. The `<program>.desktop` of an earlier export is removed; one without `StartupWMClass` of `APPLICATION` is not ours.
  Icons are written to `icons/` with straight alpha.
- **The id is `laurus.game.<name in plain letters>`** (`id_of`), with a digest where the name has other letters, so two games
  do not take one another's entry.
- **`SHA256SUMS` says what `sha256sum --check` reads, for every file this export wrote** (`sums_written`); what else lies in
  the folder is not named. `laurus check` knows nothing of it.
- **`--one-file` makes `<name>-<release>-linux-<arch>.tar.gz` beside the folder, with `.sha256` beside it**
  (`one_file_written`): the files the sums name and the sums, in one folder named likewise. ustar with pax for long names,
  no time and no owner, names in order, so the same export is the same bytes. A file so named is never gathered into a game.
- **Words for a shop are AppStream metainfo** (`metainfo_written`), written only when a project says something of `summary`,
  `description`, `made_by`, `homepage` or `licence` and has name, summary and description; else the export says which are
  lacking. Every one is empty unless typed, **nothing is filled from the machine or git**, and there are no `releases` (they
  want a date). The words about the metainfo itself are under `FSFAP`.
- A project's packs go under `packs/<name>/`, cooked textures among the game's `cooked`; a pack is never packed whole.
- **`licences.txt` is always written** (`LICENCES`): first the fonts built into the engine with their licences' words
  (`embedded_fonts`), then what others made (`manifests_beside_what_they_say`) with licence texts.
- Packs in `added/` are laid over `game.laurus` in name order (`ADDED`), and mods over those where the game takes them (`mods.md`).
- **A packed game is cooked**, models and ground pictures, so nothing is cooked where played (pipelines may still be cached).
- `--frames n` in a window counts presentations; the gate runs an exported program so with source and library removed.

### Cooking ahead

- **What a project needs is gathered once** (`Gathered`) for both `exported` and `laurus cook` (`cooked_ahead`). A part that
  names a file says so in one table, `FIELDS` (`named.rs`); ground pictures are cooked by use (`pictures_of`).
- Of sounds only those a rule is for are cooked (`sounds_asked_of`; `asset.md`, *What is done to a file as it is brought in*).
- Nothing is left to cook on opening but what lies on the ground (`along.md`); a failure is said, stops nothing and ends the
  command in error.
- Models and pictures cook `COOKED_AT_ONCE` at a time and wait past `MOST_BYTES_OF_SOURCES_AT_ONCE` of sources, to bound
  memory.
- `laurus sweep` frees the library (`asset.md`); `laurus words` handles tables of words (`interface.md`).

### What uses a file, and what is broken

`laurus check`, the editor's Findings pane and delete warning (`editor.md`) and `check_project` (`mcp.md`) all ask `Uses::of`.

- **What names a file is known once**: `FIELDS`, over parts and materials, used by exporter, check and inspector. A file field
  missing there fails `every_field_that_says_it_holds_a_file_or_a_picture_is_known_to_name_one`. The editor's move check
  (`filing.rs`) reads looser on purpose (any quoted text): a missed name dangles, one too many only refuses.
- **Naming is wide, missing is narrow.** Any TOML text or quoted script text that names a file counts as use. Missing is told
  only for `FIELDS`, model links, Slang imports, and script `use`, set `FIELDS` or the first word of `play`, `bring`, `go_to`,
  `make_ready`, `table_of` unless put together (`How::ToBeThere`). Remarks name nothing.
- A TOML file of no kind that a script reads by `table_of`, or that such a table names, is checked as a table, not told as of
  no kind (`Unread::Table`). What a table names counts as use; missing is told, with the key, only under a key that is a
  `FIELDS` field (`model.file`).
- A finding is data (`Found`); `Finding::is_broken` (missing or unreadable) fails the command, unused and oversize only tell.
  Order is stable.
- Named and missing: files, packs, unreadable scripts and prefabs, ids, changes to what is not in a placed prefab, clips,
  the clip, joints and shapes of a made clip, `words` keys, a `means` that names no style with a colour (`NoColourToMean`). A prefab's outward names are told only if no placing scene has them. A
  scene with a prefab missing has its ids and clips checked once mended.
- **What only cooking tells is said to be unknown** (`NotKnownUntilCooked`, once a model, no fault): the clips of an FBX and
  the joints of any model are read from the library (`rig_once_cooked`), never cooked by the check.
- **An id a script finds is only remarked on** (`NoEntitySeemsSought`), and only for a whole quoted `find` in a script a scene
  wears, over a whole project. Any scene, prefab, `known_as`, `name` or literal `make` whose last word matches silences it, and
  nothing is said at all where one script makes or brings what is worked out, brings from outside the project, a scene does not
  read, or the game has a program of its own.
- **"Nothing names it" is no proof** (names built at run time), so nothing is deleted or offered for deletion by it. It is said
  only within a project or folder, of kinds only ever named; word tables, packs, `definitions/`, hidden files, tests and tapes,
  companions (voices, subtitles, clips, links) and nested projects are left out.
- Oversize only when certain: identical files of 64 KiB and more, a sound recorded faster than played, a spot-only picture
  wider than thrown.
- Material pictures out of real bounds are only remarked on (`DarkerThanReal`, `BrighterThanReal`, `HalfAMetal`, sampled up to
  256 by 256): the colour picture of a non-glowing, non-coded material of `metal` 0 where over half of its texels with alpha above half
  have linear BT.709 luminance times colour factor under 0.01 or over 0.92 (only when it holds for every material naming it),
  and a finish picture where over a quarter of its texels have blue times `metal` in 0.25 to 0.75.
- **`brought.toml` is read as a file of ours, never unused** (`uses/brought.rs`). Broken: one that does not read, an unknown key, a
  number out of range, a name out of its folder. Only remarked on: a rule that asks for nothing, names no file or means nothing to all
  it names (`ARuleMeansNothing`), a picture wider than asked that stays so as its texels are counted (`NotHeldTo`), a film's voice, and
  a sound quiet all through, known once cooked. Read over a whole project or folder, not for one scene.
- It reads only, cooks nothing. `nothing_in_the_scenes_of_this_repository_is_broken` holds `scenes/`.

### What the command says to other programs

- `laurus --version` (or `version`) says `laurus` and its version.
- `check` (also `--over`), `cook`, `words` and `test` take `--json [file.json]`, parsed as `--costs` is. Printed, the document
  is all of standard output and errors stay on standard error; into a file it is written whole and the prose is as ever.
  Either way it is written before the command fails, and the exit code is the same.
- One object, `version` first, then totals and a list (`Document`, `documents`). A thing found has `kind` (snake_case of its
  variant), the names it is about, `file` and `line` where known, and `said`, the sentence printed otherwise.
- Every variant is named by an exhaustive match, never through `Debug`. A field renamed or removed raises `VERSION`.
- `words --json` is refused beside `--out` and `--in` (`TranslatedAsJson`), and a printed `test --json` beside a printed
  `--reached` (`ReachedBesideJson`).

### Files written again

- **Disk changes are followed while the game runs**, between frames, in game and editor: scripts, materials and their surface
  texts, models, sounds, fonts, prefabs, scenes. One `Watcher` a stage, four times a second on its own thread; readers hold an
  `Eye`. A file is told once found the same twice (so a half-written one waits); a missing one as it appears. **It is stamped
  by the asker before reading**, so a write between ask and read is seen. Nothing in a pack is watched. The stamp holds what
  `brought.toml` asks of the file too.
- Project settings and bindings reload together (`BindingFiles`, `Controls::remade`: engine and plugins, project, actions added
  in play, person last). A bad revision keeps the old keys and suspends writes until files read cleanly. Window, first scene
  and save location are chosen only on opening.
- **What was there stays until its replacement is here, and for good if that is broken.** A model's meshes, solid and rig are
  exchanged, and a pose for the old rig is not worn by the new. Its clips are watched apart (`motion.md`).
- **A scene is followed field by field** (`rewritten`): only what the file changed is put in; what the game moved is left, what
  the game removed stays gone. Merging two versions is `Merge` (`git.md`, *A scene in conflict*).

## Prefabs

Any scene is a prefab to another (`prefab.rs`):

```toml
[entities.gate]
from = "lantern.toml"
place.at = [4.0, 0.0, 0.0]

[entities."gate/flame"]
without = ["sound", "lamp.kelvin"]
lamp.lumens = 70.0

[entities."gate/soot"]
gone = true
```

- Contents have ids under the placed one, to any depth; roots hang from it. Its sky, clouds and fog stay behind.
- **An entry with such an id changes a field at a time**: `without` removes a part, resets a field, or `name`, `parent`,
  `order`, `from`; `gone` removes the subtree. The change nearest the opened scene wins.
- An `order`, like a `parent`, is an id from where it is written, so order holds wherever placed.
- **`Prefabs::unfolded` flattens before anything else looks**, so spawning, staging and preloading know no prefabs (`MadeFrom`
  stays). `Prefabs::folded` writes only the differences, so a prefab change reaches every place.
- **A change to what its prefab no longer has is kept, never dropped** (`Strays`, `Amiss`): written back, logged, children
  moved up.
- **What differs is reckoned in one place** (`Prefabs::differing`), which `folded` writes by too, so what the editor marks is what
  would be written (`what_differs_is_what_is_written_over_many_made_scenes`). Every difference is against the file the scene itself
  places, the outermost: only that entry is the scene's to change. What the placing entity itself says is the scene's own. A part
  the prefab lacks differs whole, else field by field; `Scene::added_to` is what hangs in it from outside, by any chain.
- **`Piece` and `Said` name a difference** (`Scene::moves_out`): all, an entity, or one of its fields by the key `without` uses.
- What a prefab says laid flat is kept between asks (`Flattened`) and goes once any file is read anew: 1000 entities take
  5.5 ms unoptimized.
- Files in a prefab are looked for as the opened scene's are, so it sits in its scenes' folder.
- A prefab inside itself, past `DEEPEST` or over a million entities is refused before building.
- One with a `region` is there only while someone is near (`regions.md`).
- The verb `bring` places them at run time (`script.md`; `interface.md`, *What is made many times*).

## The next scene made ready

`make_ready` opens another scene while this one plays, `how_ready` tells how far it is, `let_scene_go` drops it and `go_to`
goes over to it (`ahead.rs`, `ahead/readying.rs`, `stage/ahead.rs`).

- **It is opened as far as it can be without beginning** (`Begins::OnceGoneOverTo`): read, models and solids brought, entities
  spawned and standing, regions around the first view in, scripts compiled, ground, sky, tables and lamps here. No script of it
  has run and its clock stands at nothing. Ready means that: what the `waiting` panel waits for, textures and geometry coarse.
- **What it begins with is taken as it is gone over to** (`GoesAlong`): players, `Kept`, `Record`, time played, music that
  carries, the network with its muted voices and sides, whether sketches show. From the person's files again: settings, volumes, languages, pads and
  bindings. What else goes from game to game is added to `GoesAlong`, which every `go_to` of a session uses; what the opening
  reads of the person's to `heeds_what_the_person_set_meanwhile`.
- Files written meanwhile are followed from its first frame on, as in a scene that plays.
- **Ready, it is shown by the next frame**: no panel, no pattern. That frame waits for the old scene's saves, runs `begins` and
  a first frame of the new world and gathers it; the old stage is freed on a thread (`LettingGo`).
- Still opening, `go_to` goes on with that opening behind the panel, its share kept. Failed, it opens it as if never asked.
- **One at a time**: another replaces it, and begins only once the one before has let its room go. `start_over`, a load, a
  `go_to` elsewhere, joining another's game and closing let it go; hosting and `go_on_alone` keep it.
- **The one played is not robbed**: the other holds its coarsest levels alone and waits up to `WAITS_FOR_ROOM` before each model
  for a sixteenth of the card to be free, which streaming makes by shedding what nothing asks for. It fails for want of room,
  or is let go later, once the one played makes do with coarser levels or fewer regions than as it was asked for (`MakesDo`).
  Gone over to while still opening, it waits for nobody's room (`GivesWay`). Cooking has no order: both cook side by side.
- **Without a window it is ready the moment it is asked for**, whatever the machine: a rehearsal opens it whole then
  (`Scenario::open_ahead`); a film, whose end a `go_to` is, and the editor, whose `go_to` opens on the frame, only read the
  scene (`Stage::makes_ready`). A served game, which goes nowhere, an agent's play
  without a stage and who joined in the editor are told `not-to-be-had`.

## A scene that fails as it opens

A scene that reads well may still fail as it opens: a stage, an asset, a plugin. **The one that plays goes on**: a session
keeps it aside, silent, until the next is open, and only then lets it go (`Behind`), so for that time both hold memory.
`could_not_open` says it: the log, `how_ready` for one asked for (`failed`), `network_ended` `not-opened` for one joining
or following another's, and `not loaded` to whoever asked for a load. The editor's `Stage::plays` changes nothing until the new game has
begun. A game's very first scene ends the game with the error.

## The world and its schedule

`Game` (`game.rs`) is a `bevy_ecs` world and its schedule.

- A frame is `Sense`, `Think`, `Move`, `Settle` (`Phase`) after due fixed steps of `Decide`, `Step`, `Collide` (physics,
  `physics.md`), `Answer` (`Fixed`). Nothing runs outside them.
- **A step is a sixtieth of a second at any frame rate**; a too-long frame is dropped, not caught up, or frames would grow. A
  window's frame time goes by when its picture will be seen (*When a frame is begun*).
- **`Place` is the truth, `Standing` what is seen**: with `Between`, shown between the last two steps (`everything_stands`);
  `truly_standing` within a step.
- One `Clock`, `passed` meaning the running step or frame. `goes_at` is `pace` (plugin, test) times `slowed` (scripts,
  `slow_down`); slowing means fewer steps of the same length.
- **Systems touching the same thing must be ordered** (`has_one_order`). They run in parallel in release, in turn in debug
  (waking threads cost more than the work), to the same bit (`Systems::of_this_build`).
- A `Plugin` is how a game comes in; the engine's features too.
- Controls come through `Asked` and `Bound`; `Seat` is the person's view and pointer. Watching nothing, they fly (`Walk`).
- A game asks leaving, loading, restarting, another scene or others to play with (`net.md`) by a `Wish` (`course.rs`, `Wished`), granted after the frame by
  session or editor. Restart keeps the stage and models; so a game is given as what makes it (`Makes`, `another_after`).
- **Who is seen through** is `Seat`'s view unless a script chose another (`LookedThrough`, `eyes_of`): `watched` answers with
  it, so sound, interface, regions and a cutscene's first and last blends follow, while `Seat` still says who plays, whose
  surroundings stay loaded. A view that is gone gives back; going over is by game time from the picture as it stood (`blended`)
  and is no cut unless broken off. Kept in saves (`looks_through`), not the going over.
- **The renderer is told when the view jumps** (`Cuts`): other eyes, farther than 340 m/s and 2 m, shot cuts (`Take`), a panning
  view's cut (`times_it_cut`), restart or load. Else ghosts stay (`Eye::jumps`).
- `Kept` goes from scene to scene, plain values by name, no entities; restart resets it to as the scene began. What outlives
  the game is recorded (`script.md`).
- **A save is what the scene has become** (`saves.rs`): differences from the scene as begun (`Changes`), scripts' state, timers,
  physics, walkers, motions, cloths, soft bodies, hair, views, wind, breaking, videos, clock, dice, `Kept`. Versioned text of kind `save`
  at `saves/<project>/<slot>.toml`. Loading opens the scene anew and applies it, so later scene edits show wherever the game
  changed nothing. Made entities get ids (`made-1`); those on their way out are left out (`on_their_way_out`). A broken save
  leaves the game running.
- **A save written over is kept once** (`saves/before.rs`): the new one is written whole beside it, the old one renamed to
  `<slot>.toml.before` and the new one into its place, so a crash leaves a whole save at any moment. One that does not read
  is never renamed over the one before. Where the newest does not read or is gone, the one before is listed under the slot
  and loaded, which is logged. Removing a save removes both. No menu or verb names the one before.
- **A save says what it holds at its start** (`saves/head.rs`): after `head_bytes`, that many bytes of TOML with `scene`,
  `time_played` and `says`, so a list reads at most `MOST_BYTES_READ` of each file. In the file and not beside it: one rename
  writes and one removal takes both, so none is torn from or older than its save. A torn or oversized head is not known and
  the save is still listed. A save from before heads gives its scene where it is found within those bytes.
- **Time played** is the `Clock` since the scene began plus `PlayedBefore`: it goes over `go_to` and joining, comes back with
  a save, returns to what the scene began with on `start_over`, and is nothing in a new game. A save from before it counts
  from its clock.
- **A save is copied on the frame and written off it** (`Moment`, `Taken`, `Scribe`): at 30 000 things the frame spends 2.3 ms,
  not 320. Half-loaded regions settle first, on the frame.
- A save holds `players` (without it: one), since `begins` is not called again, not who they are.
- A save names the loose bodies that slept (`asleep`), which sleep on where they lay (*What slept when saved* in `physics.md`); without
  the list all load awake.
- `saved` is told once the file is there, only to the same game. Slots are written in order, a waiting slot once as last asked;
  load and remove wait; a leaving stage waits for all. More than `MOST_WAITING` slots make the frame wait.
- **Renames are followed on load** (`Saved::with_the_names_of_now`): a save keeps each file's `called_anew` lines, those since
  are applied (`CalledAnew::since`) to everything naming an entity, prefab by prefab, outermost first, brought and away regions
  included. A reused old name means the first in older saves and the other in newer; what was said of a removed one is dropped.
- **Where it cannot be told, nothing is guessed**: that file's names stay and it is logged (a new line shares a name the save
  knew that is now gone or further down, or an unknown file, unless its known list lies whole within a moved prefab's). A save
  with no lists is from before every line. Plugin holdings keep their text (`Holding`).
- Done once at load, reading every region file the save touches (0.3 ms each).
- **A save has `<slot>.png`**, 480 px sRGB without overlays (`Renderer::wants_a_likeness`), made off the frame, the old one
  removed first; its failure only warns. `saved` follows both. None without drawing or in the editor. The scribe gives up
  pictures still coming before the thread that would bring them waits. `saves()` gives it as `save:<slot>`, a slot and no path.
- **A plugin's state outside parts is saved by name** (`Holding`, `Game::holds`) with its own `STEPS`, naming entities by id,
  put back last. Unheld names are written back; duplicate names and non-finite numbers are refused.
- `pause` stops the `Clock`: no step, silence, but scripts and menus go on at their own pace.
- `Standing` is world, `Place` from the parent; worked out in `Settle` only for what moved and its subtree.

## Crashes

A panic, or an error that ends a run, is written beside the saves (`crashes.rs`) for the person to send if they choose;
**nothing is sent by itself**.

- `Session::play`, `Server::open` and the editor (`looks_out_for_crashes`) begin a `Lookout` of `Crashes`: a chained panic
  hook, a locked `<pid>.playing` mark removed on a clean exit, and a log. Captures, lone stages and tools begin none.
- A report is `crashes/<game>/<UTC>.toml` of kind `crash` (engine, scene, system, device `Description`, `[panic]` with its
  backtrace or `[error]` with its causes, last log lines and the log's name), written temp, sync, rename, never read back.
- **Which errors are reported** is `Error::ends_a_run`: the window, the renderer, a thread that would not start, and a lost
  card at any depth. They are reported only from a frame (`Session::frame_under`, the editor's loop), through
  `ends_the_run`, so what fails before anything is shown is not. A new variant that is the engine's failure is added there;
  one that is the person's is not. A server's steps fail in no way but by a panic.
- **A lost card** is `ERROR_DEVICE_LOST`, told by `is_device_lost` on `laurus-vk`'s, `laurus-render`'s and the runtime's
  errors, the last asking down the sources by type. It is said in plain words with what to try.
- **A report and a log name nobody** (`Private`): home is `~`, the person `someone`, the machine `this-machine`; no other
  environment variable is read.
- Bounded: `MOST_LINES` log lines in a report (`Lately`), cut lines, `MOST_CAUSES`, `MOST_REPORTS` kept, one report a run.
  The hook never panics or waits long on a lock.
- The next start says once what the last run left (`Ended`), with the report or as ended without one; a locked mark is a
  running copy. A run that left a report keeps its mark.
- Signals are not caught (needs `unsafe` outside `laurus-vk` and `laurus-pe`); the mark tells. Release is stripped, so no
  symbol names; symbolication and minidumps are not done.

## Logs

`RunLog` (`crashes/logs.rs`) is a tracing layer of both binaries, filtered by `LAURUS_LOG` or warnings, whichever lets
more through. A run's lines go to `logs/<game>/<UTC>.log` beside `crashes`, each with seconds since the program began.

- **Logging never waits for a disk**: a thread writes over a queue of `MOST_LINES_QUEUED`; what does not fit is counted and
  said in the file. Written out every second and at an error; a panic and a run's end wait `WAITS_FOR_THE_DISK` at most.
- What is logged before a run begins is held, `MOST_LINES_BEFORE_A_RUN`, and opens its log.
- `MOST_BYTES_OF_A_LOG` a file: the first half stays, then the newest lines, with a line saying what is missing between.
- The newest `MOST_LOGS` a game stay. A folder that cannot be written is said once and the game plays on.

## When a frame is begun

`Pace` (`pace.rs`) is arithmetic over instants, tested against a made-up display. Only a session has one; captures, lone stages
and `Scenario` are told the time.

- **The world is advanced to when its picture will be seen**, never by less than nothing, so it neither drifts nor goes back.
  Stepping by when frames began was out 4 ms in the mean.
- Frames that do not fit a refresh are held a whole number of them (`refreshes_each`), by the trimmed mean of the last sixteen:
  two over 1.15 refreshes, back to one at 1.05 or less.
- How early the compositor takes a picture up is learnt (`taken_up_ahead`, KWin moves it), and a held frame is begun to be ready
  half a refresh from it. A fixed moment gave uneven pictures.
- A limit of whole refreshes is held to them, any other waits its own time.
- With varying refresh, nothing heard for 250 ms, or pictures not waiting their turn, the step is the time since the last
  frame's start. Every smoothing tried was worse.
- `tears` (`TEARS`) is off unless asked, never in the editor; only fullscreen tears, else pacing returns to refreshes.
- **Low latency** (`LATENCY`, `waits_before_input`, on unless said; `--latency`; *Latency* in `render.md`) keeps the display
  queue short, waiting before input is read and not counted as work, never unpaced. A light frame is seen after 2 refreshes, not
  6, at the price of slack. `Lags` is what `--frames` says.
- How many frames are on their way is learnt (`OnTheirWay`, `frames_on_their_way`): two, three once more than a fifth of the
  last sixteen pictures lag past two frames' time, four at most, since CPU, device and compositor take turns. Fewer are retried
  after 2 s, doubling to a minute. Nothing is learnt on a varying display.
- **A frame that looks lighter only while held is not flipped back and forth** (`HeldForLess`): on a shared card the driver's
  blocking reads as work. A failed retry waits 2 s, doubling to 16.
- A frame with a generated one is held two refreshes at least (`shows_pictures_a_frame`, `upscaling.md`).
- `--unpaced` (`Session::unpaced`) measures, with no display wait or limit.

## Staging

`Stage::open` reads the file, imports models through the library (`asset.md`), coarsest levels first (`streaming.md`), and
spawns into the `Game`. `gather` turns what stands into placings, lamps, sky and the rest; **the renderer sees no entity**, only
a number (`whose`) for picking.

- **Only what changed is placed anew** (`Placed`): a model is looked at again when its `Model`, `Standing` or `Posture` changed
  or `Models::changes`. So **write these parts only where they differ**, and mark a posture changed only if it stands otherwise.
  Terrains and waters are asked each frame.
- Entities of one file, `nits`, `kelvin` and `Guise` share meshes (`Shade`); the guise is whole, cloth (`cloth.md`), soft
  (`soft.md`) or pieces (`breaking.md`).
- `model.variant` is by name (stable under reorder) and an ordinary field; unknown is said once and shown as made. Cloth weave
  and pieces are kept by `Dress` (file and variant), the solid by the file alone. `model.wears`: `materials.md`.
- **What a running game asks for is brought in as it plays**: one model at a time on a thread, seen before only felt, dropped
  after half a minute unworn. The old glow stands in meanwhile, and a sole wearer is only redressed, so dragging loads nothing.
- **Askers are counted as they change, never scanned** (`Askers`, `Ask`): each entry is rebuilt from the entity, never added to,
  so repeats are harmless; it is a resource of the world it counts.
- **A change is heard by tick** (every `part!`, `Standing` and `Posture` have a summary tick, `Rows`), and removal and `Afar` by
  hooks. **A part newly asking goes into `asks_of`, the watched and the hooks together.**
- **At rest a frame looks at no entity** (`Elsewhere`, about 2 µs at 100 000; `Found::looked_at` is held at none). `ChildOf` is
  bevy's with no tick, so an observer keeps one (`Hung`).
- `Moved` remembers entities whose `Between` differs from `Place` until a step catches up. `bodies_take_their_places` rebuilds a
  solid only from what changed.
- A model that fails is left out, said once, retried when named anew; only the opened scene's names refuse the scene.
- A capture and `play_for` wait for loads, so disk speed never shows; `play_for` listens (`Stage::hears_in_silence`) so sounds
  end.
- Models are looked for beside the scene, then in `sources`, by a relative path that may not climb; `Folders` is
  `$XDG_DATA_HOME/laurus`.

The samples in `scenes/` are committed, their models never:

- `bistro`, `bistro-fog`, `bistro-day`: Amazon Lumberyard Bistro. `intel-sponza`: Intel's Sponza and curtains (`NewSponza/`).
  `sponza`, `sponza-night`: Crytek's.
- `valley`, `valley-night`: a lake among hills, made by `laurus hills` and `plant`, ground pictures from Poly Haven; the night
  views say `white = 4100.0` for an eye used to moonlight.
- Made or synthesised by program, nobody's: `scenes/sounds/`, `scenes/models/`, `yard`, `court` and `puppet` (flat), `crowd` and `climbs`
  (`navigation.md`), `tunes` (`music.md`), `speaks` (`lips.md`), `chimes` (`sound.md`), `marks` (`decals.md`), `fabrics`
  (`materials.md`, `cloth.md`), `polished` (coats and grains), `cables` (`ropes.md`), `soft` (`soft.md`), `skins` (light that seeps).
- `roams`: a figure matched to its walk (`motion.md`).
- `parkour`: a game over rooftops (`physics.md`, *Nimble moves*, *Through the eyes*), all nobody's. A tape runs both ways
  through it in tests; who moves a block runs them. Its `tools/` are the sample of a project's own (`tools.md`).
- `market`: a project in two languages, its font a few letters of Noto's under the licence beside it.
- `street`: a rainy night street, all by program, nobody's, no name in it anyone's.
  - **Lamps light it, glow is only seen**: one strong lamp a sign side (a thin tube cannot light by raster, `kindled_from`), a dim
    bulb with a lamp under it (a bright globe lit walls through single probe rays).
  - Its puddles are the weather's, fixed in the world; who moves the ground checks the low view.
  - Traced it takes 21.8 to 27.8 ms at 1080p on an RX 9070 XT, over 16.7, no one pass dear; rasterized 5.6 to 6.6.

- **A scene opens on its own thread** and the window keeps answering (`Session::play`, `Showing::Waiting`,
  `is_ready_for_worlds`); errors come from a later frame. Closing or replacing tells the `Library` through `Wanted` to give up,
  and waits for the picture being cooked, so no thread is left in the driver.
- A project's `waiting` panel (`waiting.rs`) is read first and drawn until the world shows; its scripts and models do not run,
  and editing shows none. A broken one is refused like a scene, said once, and the engine's picture shown.
- Progress (`Progress`) is nothing until the scene is read, never goes back, and is whole as the world shows; panels read it as
  `opened`.
- A played stage shows in the window, flown by `Walk` until the game watches a view.
- `settled_picture` returns a PNG and writes nothing (`mcp.md`).
- **`laurus capture` writes a PNG** settled by the reference, same display mapping as a window, tagged by cICP. `--walking` takes
  the last frame of a walk at 60 (`Filming`), `--after` plays first, `--traced` sets the share. `--graph` writes the `Account`
  (`account_into`), never read back, so unversioned.
- **A still settles until clean** (`Filming::UntilClean`, `Studio::settled_under`, `grain.rs`): grain at most
  `GRAIN_TOO_FINE_TO_SEE` (1.25/255) or `MOST_FRAMES_UNTIL_CLEAN`. No clock, so it ends alike everywhere.
  - `--frames` is exact (`Filming::Settled`); walks, `--scored` and `--shows` default to 256 (`filming_of`). The last frame never
    holds a grain look.
  - Grain is how far the mean moved after as many frames again (`grown_to_the_whole`); a variance would take jitter for noise.
  - Judged after exposure and display mapping in sRGB steps over 8x8 blocks, the 99th hundredth.
  - Looks fall on rounds of `FRAMES_THAT_COVER_A_PIXEL` (36) or edges read as grain; 73 frames are the fewest. Overlaid other
    eyes are not judged; the editor uses a count.
  - Some scenes (`valley`, Sponza) end at the most, 6 to 9 times as long: use `--frames` to look at a change.
- **`laurus film` settles every picture of a film the same way** (`filming.md`).
- `--scored` (`scored`, `Studio::played`) holds a played walk to settled truth (`truth_of`, `FRAMES_THE_TRUTH_SETTLES_OVER`):
  `error_against`, `bias_against`, `flicker_against` (`render.md`, *Reconstruction*). No picture.
- **Portraits** (`Portraits`) draw a model alone in its own `World` and `Studio` at held daylight exposure, backdrop cleared by
  the G-buffer (`gathered`), on whichever thread holds it. Materials are shown in a room (`materials.md`).
- **A stage opened to edit** (`Stage::open_to_edit`) stands still and silent; `change` applies only differing ids
  (`followed_by`).
- **Playing from the editor is a second `Game`** from the scene as written; `stop` discards it, so nothing is undone. A restart
  or `go_to` of the edited scene reads it as written then.
- **Edits while playing go in by field** (`led`, `stage/edits.rs`), only those differing from before, so physics, scripts and
  weather are untouched. Parts go on and off whole, tile grids whole, built things rebuild, motion keeps its speed.
  - A written place takes effect at once, from rest (`stands_at`); `HeldByHand` keeps it after every step.
  - A made entity is spawned as a script's; a deleted one takes what the game hung on it, but scene things are left where they
    stand; game-removed stays gone; a rename keeps everything; rehanging follows only a scene change.
  - What the game cannot take is said (`Unled`); `Changed`'s `kept` changes the scene alone.
  - Paused games take changes at once, one held at a mark when it runs on (`owes_the_game_a_change`); a joined game takes none,
    and the host tells joiners.
- **An `Overseer`** (`frame_under`) sets view, events, overlays and other eyes (*Other eyes* in `render.md`). Picking reads the
  G-buffer, so what is picked is what is seen; `asks_for_an_account` and `peeks_at` look into the graph (*Looking inside*).
- It may seat a `Guest`, a second stage from what the host's began with (`plays_what_another_does`, `Arriving`, `Around`,
  `plays_another`). Guests get no film, game pointer, colour help or see-through (`Unseen`): the renderer has these for the
  frame's own picture alone.
- `asks_for_a_snapshot` and `take_the_snapshot` give a save-like picture; a stage given up lets it land first.
- `LAURUS_LOG` sets logging (`log.rs`, warnings unsaid); libraries speak only through `tracing`.
