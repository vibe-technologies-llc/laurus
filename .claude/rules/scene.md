---
paths:
  - "crates/laurus-scene/**"
  - "crates/laurus-runtime/**"
  - "crates/laurus/**"
  - "scenes/**"
---

# Scenes, and playing one

## The authored file

A scene is TOML a person writes and a diff can read (`laurus-scene`, `scene.rs`). It opens with
`laurus = "scene"` and `version`; a `[sky]`, `[clouds]`, a `[fog]`, a `[wind]`, a `[weather]` (`weather.md`), a `[flat]` and a `[grain]` (`color.md`) are parts of the scene
as a whole; the
rest is `[entities.<id>]`, each a `name`, a `parent`, an `order` and a line for every part it has:

```toml
[entities.lantern]
parent = "arcade"
place = { at = [1.0, 2.5, 3.0], pitch = -90.0 }
lamp = { lumens = 900.0, kelvin = 2100.0 }
spot = { inner = 20.0, outer = 45.0 }
```

- **The key is the stable id** (`Id`): small letters, digits and dashes, so it is unique by the
  format's own rule, stays when the `name` changes, and is what a parent, a script or an undo
  step holds. `Known` finds the entity that has it now. A slash says what is inside something
  placed (*Prefabs*).
- **An entity stands among its siblings where one with the id its `order` says would**, and without one by its own
  (`stands_by`, `order.rs`), two at one spot by their ids. So a scene that says none reads by id and is written back as
  it was (`an_order_goes_through_a_world_and_back_and_a_scene_from_before_it_is_written_as_it_was`), moving one changes
  one line, and an order names nothing that could go missing. A list on the parent would do neither: any two who add or
  move something below it would be in conflict. `orders_to_stand_in` finds the orders a sequence needs, shorter
  ones first and an entity's own id, which needs no line, before any other; siblings that were not moved are written
  again only where there is no room between them
  (`thousands_of_moves_keep_to_what_was_asked_and_orders_stay_short`). In the world it is the component `Order`. It says how
  things are listed; where a part has an order of its own, the `rank` of a view, a panel or a point and the moment a
  thing in a cutscene begins, that one has the last word.
- **A part is declared once, by `part!`**: its name and a line of what it is for (`says`), and for each field its type, the value it has
  when nothing is said, its `Kind` (the range, the unit, the choices) and a line of what it is for. Both lines are
  data, never a comment, and required: a part or a field without one does not compile
  (`every_verb_hook_and_handle_says_what_it_does_and_shows_it_in_an_example`, which holds a part's and a field's to one sentence). The component, its
  stored form, what it refuses, reading and setting a field by name, and the rows an inspector
  shows all come from that. A game registers its own in the `Registry`. **No two parts share a name**: `register`
  refuses the second and `with`, which the engine lists its own by, stops the program
  (`every_part_the_engine_plays_with_has_a_name_of_its_own`). **A field that names an entity says so
  by its kind** (`Kind::Entity`), which is how the editor finds it as the entity gets another id; any text fits, since
  who is meant may come later. **One that names several, one a line, says so too** (`Kind::Entities`, at most `MOST_ENTITIES`), and all of them are
  named anew at once, so two that swapped their ids stay two (`names_anew_in`). From inside a prefab the nearest of that id is meant (`may_mean_to`). **A field that is
  text with a shape of its own says so by its kind too** (`Kind::Keys`, `cutscenes.md`), so what is wrong in it refuses the scene. **One that is a
  file or several, one a line, says that** (`Kind::Files`, `AnyOf`), and every one of them is read before the scene opens, packed with an export and named
  anew as it is moved in the Files pane (`every_file_of_a_sound_that_has_several_and_of_one_a_script_plays_is_packed`,
  `a_file_that_is_one_of_several_is_followed_where_it_is_moved`).
- **How a part is laid out for a person is declared with it**, `shown:` after its `looks`: its fields in groups (`Group`),
  each with a title, the first without one, and `folded` where a scene seldom needs it. A field may be given a
  label plainer than its name and the range that is usual of it, narrower than what it may hold, which is what a drag runs over
  (`Shown`, `a_part_says_in_which_groups_and_by_which_words_its_fields_are_shown`). A share from 0 to 1 and an angle need no range said.
  It names fields and holds nothing a file stores, so arranging a part again is no change of format. A group that names
  a field the part lacks does not compile, one that forgets a field or has it twice fails
  `every_field_of_a_part_arranged_in_groups_stands_in_one_of_them_once`, and a part with none shows its fields as they
  are declared.
- **Only what differs from the unsaid value is written**, so changing one is a change of format
  and takes a step. **The fields a part names as its `looks` are the exception**, those a style may say in its place
  (`interface.md`): one that was said is written though it says the unsaid value, since it then stands over a style, and one
  said to be nothing is written `{ nothing = true }` (`Value::said`). `Spelt`
  remembers which, beside the parts, wherever a part is read, set or copied, and an entity that said none has no `Spelt`.
- **A part has a version of its own.** `steps` are the migrations it has had; a file says in
  `[versions]` which parts are past their first
  (`a_part_written_by_an_older_game_goes_through_every_step_since`), and `STEPS` are those of the
  scene around them. Steps work on the table, before anything is read from it.
- **What an entity was once called is said by the scene itself**, right under its header (`CalledAnew`, `called.rs` in
  `laurus-scene`), so that a player's save from an older release finds it:

  ```toml
  called_anew = [
      ["lamp", "lantern"],
  ]
  ```

  Each line says what was called one thing is called another from there on; they stand in the order it happened, and are only ever added to. It is a
  log and not a property of the entity, so it outlives one that is taken out and tells apart two that had one name in turn. The ids are
  those of the scene's own entities: a name inside a prefab is said by the prefab's file, once, however many scenes
  place it. A line with a slash, two ids alike or anything but two ids refuses the scene
  (`what_is_no_pair_of_two_ids_of_the_scenes_own_is_refused_by_its_number`), as do more than `MOST_CALLED_ANEW`. Going through the lines
  once each, in turn, is all that is ever done with them, so no ring of names goes on
  (`a_name_becomes_what_it_was_called_last_however_often_it_changed_and_no_ring_goes_on`). A scene without any reads and is written as it was.
- **The editor writes them, for every project** (`editor.md`). It cannot know whether a game was given to anyone, as a folder is copied, pulled or
  exported without it, and what is lost by a wrong guess is a player's progress, against a line for each rename. Someone who edits by
  hand adds the line in the release that renames.
- **A part nothing here knows is kept and written back**
  (`a_part_nothing_here_knows_is_kept_and_written_back`), and said in the log: a scene of a game
  opened without it loses nothing, whatever the part and its fields are called, as a name is written in quotes
  where it needs them (`what_nothing_here_knows_is_written_back_whatever_it_is_called`).
- **What makes no sense is refused before anything is built from it** (`Wrong`, inside the error
  that names the entity and the part): a number out of its range or not finite, a field no one
  reads, a parent that is not there, a chain of them deeper than `DEEPEST` or closed on itself. Fields that one
  other part alone has all of are refused with the name of that one
  (`a_joint_written_as_a_slider_is_told_that_a_rail_is_meant`).
- **Units are said once, in the `Kind`**: degrees for every angle, metres, lumens for a lamp, lux
  above the air for the sun, kelvin for a colour of light, stops for an exposure.
- **North is −Z, a bearing turns clockwise seen from above**, a pitch looks up and a roll leans
  clockwise. A lamp's `spot` and a `view` face the way their place does, so one that shines down
  has a pitch of −90.
- **The sky is the scene's, never a model's.** A sun inside an imported model is ignored; its
  lamps are kept, times `lamps`, and what glows is times `nits`, since exporters write emission
  in no unit.
- **A sky may be a picture** (`picture` of `[sky]`, an OpenEXR or Radiance file of a whole sky, `asset.md`): it is shown, mirrored and lit from
  in either lighting in place of the air's own. `nits` is what a one in the file stands for, ten thousand unsaid, since files are
  written in no unit; `turned` turns it clockwise seen from above, and at 0 its middle is to the north, so its right half is the east.
  `shines` says whose sun shines: the one found in the picture (`picture`, unsaid), the one `sun_height` and `lux` tell (`scene`) or
  `neither` (`Sky::sun_that_shines`), and a picture without a sun has none
  (`a_sun_in_the_picture_of_a_sky_casts_its_shadow_the_right_way_in_either_lighting`). Moon, stars and clouds are not drawn with one,
  since it holds its own; fog, murk and the haze before what is near stay. A scene that names none is written as it was
  (`a_sky_from_before_it_could_be_a_picture_is_written_as_it_was_and_one_that_is_goes_through`).
  `PictureOfTheSky` brings it on a thread, a scene opened to be played waits for it, the one before stays until a new one is here, and where it cannot be
  read it is among the missing and the sky is worked out from the air
  (`a_sky_is_worked_out_until_its_picture_is_there_and_follows_it_as_it_is_written_again`). It is cooked ahead and exported as a
  ground's pictures are (`the_picture_of_a_sky_is_cooked_ahead_and_carried_in_an_export`).
- **A `view` may be graded** (*Display mapping* in `color.md`): `lift`, `gamma` and `gain` for red, green and blue (`Kind::Channels`), `contrast`,
  `saturation`, `warmth` and `tint`; a `table` from a `.cube`, `table_expects` saying what it was made for (`srgb` unsaid, `acescct` or `logc3`) and
  `table_shows` how much of it is seen; and a `vignette` that takes light from the corners, `vignette_reaches` how far in, following the shape
  of the picture. Unsaid all are none, and a view from before them is written as it was
  (`a_view_from_before_it_could_be_graded_is_written_as_it_was_and_one_that_is_goes_through`). They are fields as any other, so a lane, a script and
  the inspector set them (`a_script_sets_the_grade_and_the_table_of_a_view_and_a_vignette_takes_the_corners`).
- **A `view` may have a lens and a shutter** (`lens.md`): `aperture` as an f-number, with `focus` in metres or `focuses_on` a thing, `sensor` and `blades`;
  and `shutter` in seconds. Unsaid there is neither, and a view from before them is written as it was
  (`a_view_from_before_it_had_a_lens_and_a_shutter_is_written_as_it_was_and_one_that_has_goes_through`).
- **`GradingTables` brings the tables of all views there are**, whether looked through or not, so a cut to a graded shot finds its table here. Each is read on a thread and
  named by its file and what it expects; a scene opened to be played waits for them, and a view a script gives another keeps the one before until that is here. One that is
  missing, or written again as what makes no sense, is among the missing and the view is graded without it, as a sky is without its
  picture (`a_table_is_laid_once_it_is_there_and_as_it_is_written_again_and_none_where_it_is_damaged`). It is exported as the plain file it is, since
  it is read on a thread and there is nothing to make of it ahead (`the_table_of_a_view_is_carried_in_an_export`).
- **A night is asked for**: `moon_height`, unsaid, is no moon and `stars`, unsaid, none, so a scene from before them is
  as dark as it was. The phase is not said: it follows from where sun and moon stand, full when they stand opposite.
  `stars_bearing` turns the stars about what is straight up. `above_the_sea` is how high the scene's zero is
  (`a_moon_stands_where_a_scene_puts_it_and_stars_only_where_it_asks_for_them`).
- **Fog is written by how far one sees in it**: `visibility` in metres, where a dark thing still
  stands out by a fiftieth; `colour` is what it gives back of the light it meets, `forward` how
  much of that goes on ahead, `level` the height it is full up to and `thins_over` the metres in
  which it falls to a third above that.
- **A `murk` is fog in a place of its own**, an entity's: a `shape` (`box` or `ball`) of a `size`, with fog's `visibility`,
  `colour` and `forward`, which `thins_over` so many metres at its edges. It turns, moves and grows with its entity
  (`murk_a_scene_asks_for_stands_where_its_entity_does_and_as_large_as_it`).
- **`particles` are smoke, fire, sparks and dust let go where an entity stands** (`particles.md`), and an
  `effect` plays a file of them made of nodes (`effects.md`).
- **A `decal` lays pictures over the surfaces in a box about its entity** (`decals.md`).
- **A `lamp` is coloured by its `kelvin` and by a `tint`, a gel before it** (`light_through`): linear BT.709 as every colour a
  person authors, brought to the working space, multiplied with the light of the black body and brought back to the luminance
  that had, so `lumens` stay what they say under either lighting
  (`a_tinted_lamp_lights_a_wall_as_brightly_as_an_untinted_one_and_in_its_colour`). A real gel dims; whoever wants that turns
  `lumens` down. So a tint says a colour and no brightness: it is divided by its strongest channel first, a grey one is the
  light of the temperature to the bit, and black gives none, at once and not by degrees, which is why a lamp is faded by its
  `lumens` (`no_tint_and_a_grey_one_are_the_light_of_its_temperature_to_the_bit_and_black_is_none`). Nothing caps what is made
  up, since BT.709 lies within the working space and even its purest colour keeps some light of the other two: no channel goes
  past sixteen times the luminance at any temperature
  (`a_tint_leaves_a_lamp_its_luminance_and_never_needs_a_channel_far_past_it`). A warm lamp colours what its gel lets through,
  as a real one does, so a tint is read as written only near daylight. A lamp is reached by its strongest channel
  (`reach_of`), so a deep blue one is heeded some three and a half times as far as a white one of as many lumens, and costs
  accordingly. `scenes/gels.toml` shows it.
- **A `lamp` may have a `profile` and a `spot` a `picture`** (*Lamps that throw a pattern* in `render.md`): an IES file of how a real lamp was measured, and a picture it shines through, a stencil or a
  slide in colour. Unsaid there is neither, and a lamp from before them is written as it was
  (`a_lamp_from_before_it_threw_anything_is_written_as_it_was_and_one_that_does_goes_through`). `scenes/stencils.toml` shows both.
  - **A profile spreads the lamp's own `lumens` over directions**, so one put for another changes where the light goes and never how much there is
    (`a_profile_spreads_the_lumens_of_a_lamp_and_changes_not_how_much_light_there_is`). What the file says the real lamp gives is told in the log once as it is read, for whoever wants
    to write that; a switch between the two would be a second meaning of `lumens`. **A picture takes light away** as a stencil does: `lumens` are of the lamp behind it, and what is clear in it is black.
  - **What is straight ahead is where the entity faces**, of a bare lamp too: a profile's straight down is ahead, so a lamp in a ceiling is pitched to -90, its first plane lies to the lamp's right and
    a quarter turn on is up. A picture falls upright for whoever looks the way the lamp shines, its shorter side as wide as the cone and no more than 150 degrees, and `roll` turns either
    (`a_stencil_falls_upright_on_a_wall_and_turns_with_the_roll_of_its_lamp`).
  - A bare lamp takes no picture: a lantern cut in patterns is a thing with holes, whose shadows throw them already, from where they are.
  - **`PatternsOfLamps` brings what all lamps throw** (`lamps.rs`), as `GradingTables` does tables: on a thread, named by its file, followed as it is written. A scene opened to be played waits for
    them; a lamp given another keeps throwing the one before until that is here, one that threw none shines on as it did, and one first seen with a file still to come shines once it has it, so nothing flashes bare. One that is missing or makes no sense
    leaves the lamp as it is without it and is said once
    (`what_a_lamp_throws_is_followed_as_it_is_written_and_a_lamp_that_lacks_it_shines_as_without`). A picture is cooked ahead as a decal's is, at most `MOST_ACROSS_A_THROWN_PICTURE` texels of it held, and not
    streamed, since every lamp in reach asks for it; a profile is exported as the plain file it is (`what_lamps_throw_is_carried_in_an_export`).
  - Scripts set both, and a lane does, its keys naming files in quotes
    (`a_script_and_a_lane_change_what_a_lamp_throws_and_a_save_keeps_it`, `cutscenes.md`).
- **`static` says a thing never moves** (`Static`): it is lit as still, which is what a cache of bounced light is made of.
  Unsaid, it moves, so a scene from before it is as it was. One that is posed, or hangs from a `body` or a `walker` however far up, is
  lit as what moves, and that is said in the log once (`what_says_it_is_static_stands_still_unless_it_is_posed_or_hangs_from_a_body`);
  the scene's crate knows no body, so it is not refused. `bakes` says whether its light goes into the cache.
- **`clouds` are of the whole scene**: the share of the sky they `covers`, the `level` of their base above the sea, how
  `thick` the layer is, the `visibility` within them, how far `across` a cloud is and the `pattern` that tells one sky from another. The
  scene's `wind` carries them (`clouds_a_scene_asks_for_hide_its_sky`).
- **A model's `kelvin` colours only what shines white in it**, its lamps and its bare bulbs; a
  coloured bulb and a painted sign keep their colour.
- **A view without `stops` is metered**, `brighter` by so many stops; with them it is held there.
  Views are listed by `rank`, those a `shot` is on after all others, and the first is where a scene is opened.
- **`[flat]` makes a scene 2D**: every view looks straight down −Z, showing `high` metres from bottom to top, and
  `sprite` and `tilemap` are pictures standing in it, a `flipbook` plays a sprite's sheet of frames by clips written as
  text, a clip a line, and the grid of a tilemap is written as text, a row a line
  (`a_flat_scene_its_sprites_and_tilemaps_go_through_a_world_and_back_to_the_same_text`). What they are and how they are
  drawn is `2d.md`.

## Headless scenarios

`Scenario::open` starts a scene, project bindings, prefabs, nearby regions and scripts in a game without a
window or GPU. `advance` feeds timed events through the same input path as the window. Record on the game,
then `replay` the tape on a fresh scenario and compare its `snapshot` with the expected scene
(`replaying_a_headless_session_reaches_the_expected_scene`). `Scenario::of_what_is_edited` starts the same from a scene as
it stands in an editor, with nothing of it written
(`what_is_edited_and_not_saved_is_played_and_the_file_stays_as_it_was`). A snapshot holds authored parts by stable id.
`seen_from` is the view its picture would be drawn from. The caller drives time and supplies text events. Personal bindings, saves, file watching, rendering,
sound output, mesh and terrain collision assets and travel between regions stay outside this harness.

`Scenario::open_undrawn` is the same with what is solid as its mesh, for a game's own tests: what a stage brings in on
threads and hands to a device is brought here on the spot and by halves, the half that is felt (`Undrawn`).

- **Every model, terrain, strewn thing and thing laid along a curve goes through the code a stage has for it**, split where the upload
  begins (`follow_with_no_picture` of each), so that a solid is the same one with a device and without. What only a picture needs is never read.
- **It is brought before the step that first needs it** (`follows_what_is_undrawn`, called by the game itself before every fixed step), and
  time stands still while it is: nothing depends on how fast a disk is, nor on whether the library had it cooked
  (`a_scene_played_with_no_device_comes_to_the_same_whether_its_library_is_warm_or_not`).
- **What cannot be read fails the scene** where a stage would leave it out and say so: a test over a hole in the floor tells nothing.
- **A sprite that breaks is refused by its id** (`CutOnADevice`): its pieces are cut along its picture, which is decoded for a device alone. A film does not roll.

## Projects

- **A project is a folder with a `project.toml`** (`Project`, read by `Opened`): `name`, and `opens`, the
  scene it starts in, which stays inside the folder. It holds no absolute path and no path of the
  engine's, so a project can be moved, shared and diffed. What is not known of it is kept and written
  back. Every authored format opens with the same two lines, read and stepped by `header.rs` (`undated`,
  `headed`).
- **A project says how its game is shown and played**, each thing left out being as the engine has it:
  `window = { size = [1600, 900], fills_the_screen = true }`, `icon`, `frames_a_second`, `flight = false` for a game
  nobody flies out of (`nobody_flies`), `lighting = "rasterized"` for one lit by raster and not by paths
  (`render.md`), and `bindings`, tables as `bindings.toml` has them. Those rebind the
  engine's own actions, and under `bindings.scripted` add new ones of any kind for scripts to ask
  (`a_project_binds_what_its_game_asks_for_and_takes_the_flying_out_of_it`), and the editor shows and writes them
  through the same `Making` (`editor.md`). The order is the
  engine, the project, the person: what they bound for every game, then for this one (`platform.md`), and
  `preferences.toml` (`fills_the_screen`, `frames_a_second`, `tears`, `crouch`) have the last word. `window_for` is the window asked for. `frames_a_second` is a limit and no aim: frames
  wait for it (`begins_at`), and without it for the display alone. The Display choice
  writes "display" to the person's preferences to lift a project's limit. Resetting graphics
  removes the override. `memory_for_regions` is how many megabytes the regions of a world may hold (`regions.md`).
- **A project from before lighting was chosen is stepped to say `lighting = "traced"`** (version 2), so it stays as it
  was made should the engine's own choice change (`a_project_made_before_lighting_was_chosen_stays_traced`); one
  begun since says nothing and is as the engine has it. `--lighting` lights a single capture otherwise.
- **`icon = "file.png"` is the picture of the game's window** (`icon_of`), any file a panel shows (`interface.md`), inside the folder as `opens` is.
  It is halved down to every size worth showing and laid in the middle of a square. One that cannot be read is said in the log
  and the engine's own stands in. The editor keeps the line and has no row for it.
- **`waiting = "panels/opening.toml"` is a panel of the game's own while a scene opens**, a prefab inside the folder as `opens` is
  (*Staging*). A project without it shows the engine's picture alone; the editor keeps the line and has no row for it.
- **`values = "values.toml"` is the file of what every material of the project can read** (`materials.md`, *Values every material can read*), inside the folder as
  `opens` is. A project without it shares nothing.
- **`making_aids = true` leaves in an export what whoever makes a game sees over it** (`making.md`). An export has none otherwise. The editor
  has a switch for it in the project's settings (`an_export_is_given_what_a_maker_has_over_it_in_the_settings_of_its_project`).
- **`language = "en"` is the language the game is made in and `fonts.arabic = "fonts/arabic.ttf"` the font of a script**
  (`interface.md`, *Words in every language*). One laurus does not know is said in the log and left out.
  `subtitle_font = "fonts/film.ttf"` is the font subtitles are written in (`video.md`). All three are
  chosen in the editor's project settings (`editor.md`, *The language of a project*).
- **`voices = ["en", "de", "fr"]` lists the languages the game has voices in** (`sound.md`, *In the language that is spoken*). It is for an export alone: a project that says nothing exports the voices there
  are. The editor keeps the line and has no row for it (`a_project_lists_the_languages_of_its_voices_and_one_written_before_it_could_lists_none`).
- **`tests = "checks"` is the folder the game's own tests are in** (`game-tests.md`), inside the folder as `opens` is, `tests` where nothing is said. The editor keeps the line and has no row for it.
- **`laurus new <folder>` and the editor begin one alike** (`Opened::begun`), from a `Template`: scenes, a first
  one, and `models/` with the plain shapes (`asset.md`). `Template::Walk`, which `laurus new` takes, begins with a lit
  ground and a person who walks it; `Template::Empty` with a sky and a view
  (`a_project_is_begun_from_each_template_with_its_own_first_scene`). Each also holds `definitions/`, what an editor
  reads of the scripts (`script.md`, *What a script can reach*). What is already there is never written over
  (`AlreadyThere`).
- **A sample is copied into a project of its own** (*Samples*, below).
- **A file a scene names is looked for** beside the scene, in the project's folder, then among the
  sources (`Roots`). The project is the nearest folder above the scene with a `project.toml`
  (`Opened::around`); one that cannot be read is said in the log and passed over, so a scene still opens.
- **What is asked for by a word** is a project's folder, a file, or a scene of `scenes/` by its name
  (`scene_asked_for`).

### Samples

`SAMPLES` (`samples/listed.rs`) is the list of scenes of `scenes/` that the editor offers on its hub (`editor.md`, *Samples*), each a
`Sample`: the name of its file or folder, what it is called, a short sentence of what it shows, and the view and the moment
its picture is taken at. `Samples` reads them where the program carries them (`asset.md`, *Files a program carries*) and never from the checkout.

- **One is added by an entry in the list and its picture**: the line, then `laurus samples <name>`. A scene of
  `scenes/` that is neither listed nor among those a test leaves out by name (`LEFT_OUT`, parts and fixtures of others and
  not worth opening by themselves) fails `every_scene_is_a_sample_with_a_picture_or_is_left_out_by_name`.
- **A copy holds what its sample needs and no more**: `Gathered`, which an export gathers by, begun with the one scene
  (`begun_with`), so prefabs, scripts, materials, sounds, models and other scenes that are named come along, and a sample that is a
  project (`parkour`) brings its folder whole
  (`a_copy_holds_only_what_its_sample_needs`,
  `a_copy_of_each_sample_holds_all_it_names_and_opens_without_what_was_shipped`). Files lie as they do under
  `scenes/`, the scene at the root of the project, so every name in them says what it said.
- **What is named and not carried is looked for among the person's sources** (`Samples::missing`). While any of it is
  missing, nothing is made and the error says which files and where they were looked for (`SampleWithoutItsFiles`,
  `a_sample_whose_models_are_not_there_says_which_and_leaves_nothing_behind`). Once all is there the copy opens
  with them where they are, since a copy of gigabytes is nobody's wish
  (`a_sample_whose_models_are_among_the_sources_is_copied_without_them`).
- **A copy is never written over anything**: its folder is one that was not there, taken by making it, `cave`, then
  `cave-2` and on (`a_sample_copied_again_goes_beside_the_first_and_never_over_anything`). `project.toml` is
  written last, and a copy that fails takes its folder away with it.

### Packs

- **An asset pack is a `.laurus` pack with a manifest**, `pack.toml` inside it (`Manifest`, kind `pack`, read and
  stepped as every authored text is): its `name`, `release`, a `picture` of what it holds, and for the pack and each
  file under `files` what it is (`Sort`: model, material, sound, prefab, script, picture, font or other, by its
  extension unless said), where it came `from`, `by` whom, under what `licence` (`Licence`, an SPDX expression) and the
  `text` of a licence that asks to be carried, a file of the pack. What a file leaves unsaid is the pack's
  (`credit_of`). Every name stays inside the pack (`is_a_name_within`), and what is not known is kept
  (`a_manifest_is_read_as_it_was_written_with_what_is_not_known_of_it`,
  `a_manifest_that_says_what_it_cannot_or_leads_out_of_its_pack_is_refused`).
- **`laurus pack <folder> [--name …]` makes one** (`pack_made`): everything in the folder as an export gathers it, its
  models cooked, and the folder's own `pack.toml` taken as what is said of it, completed with every file packed and rid
  of what is not; a picture or a licence it names that is not packed refuses it (`NotInThePack`). It goes to the
  person's library of packs (`Folders`' `packs`, `packs` beside the library), named after the pack's name
  (`a_pack_made_from_a_folder_reads_back_as_the_folder_with_what_is_said_of_each_file`).
- **A manifest may lie beside loose files too**: a `pack.toml` in a folder of a project says where what lies in that folder and
  beneath it came from, as what is fetched does (`fetch.md`). One nested in a folder that is packed goes into the pack's own
  manifest, the nearest above a file being believed and the pack's own word on a file before it
  (`a_pack_says_of_each_file_what_was_said_nearest_to_it`); one that makes no sense refuses the pack, since a credit would be
  lost. It is no scene, and the editor does not list it as one.
- **A project names the packs it uses**, `packs = ["forest-floor"]` in `project.toml` in the order they are laid, each a
  name of letters, digits and dashes (`is_a_pack_name`). One is kept in the project as `packs/<name>.laurus`, so the
  project travels whole, and read as if it lay at `packs/<name>/` (`asset.md`), laid as the project is read
  (`Opened::at`). A project written before packs is read with none and written without the key
  (`a_project_written_before_it_used_packs_is_read_without_them_and_written_without_them`).
- **Taken out, what it holds goes with it**: the file stays in `packs/` and is laid no more, so a scene that still names
  one of its files finds it missing as any other
  (`a_project_reads_its_packs_under_their_names_and_a_scene_says_what_is_gone_once_one_is_taken_out`).
- **What takes long is told from what does not**: `links_a_pack` keeps one at once where a link is all it takes and says
  nothing otherwise, and `brings_in_a_pack_told` copies or compares it, saying how far it is and stopping when it is told to,
  with nothing left of it (`a_pack_that_cannot_be_linked_is_copied_told_of_as_it_goes_and_left_out_when_stopped`). A pack
  that is itself a link to a file is copied, so a project never holds a link that leads out of it.
- **A pack is kept once** (`brings_in_a_pack`): linked where the file system allows, copied otherwise, the same bytes
  again are taken as they are, and another of the same name is refused (`AnotherPackOfThatName`)
  (`a_pack_is_kept_in_a_project_once_and_never_over_another_of_its_name`).

### Exporting

- **`laurus export [project]` makes a folder that runs by itself** (`exported`, `export.rs`): the program
  under the project's name, and `game.laurus`, a pack (`asset.md`) of everything in the project's folder
  but what is hidden, linked to by a model, itself an export, or in its `definitions/`. A program started with no scene plays
  the pack beside it (`packed_beside`).
- **What lies outside the project comes too.** Every scene is asked for the files its entities name, and
  one found among the person's `sources` is packed under the name it was asked for, so the machine
  it goes to needs none of them
  (`an_exported_project_is_one_file_that_looks_as_its_folder_does_and_needs_nothing_else`). A file asked
  for and not found is said and stops nothing. The subtitles beside a sound or a video found there come with it
  (`video.md`), and the clips made of a model with the models they are from (`motion.md`,
  `clips_made_of_a_model_are_packed_with_it_and_so_is_the_model_they_are_from`).
- **The voices of every language go with their line**, from the person's `sources` too, with the subtitles laid out for them, unless the project lists its `voices`: then those of other languages stay behind,
  but for one a scene names itself. An export says which lines lack a voice in which language (`Voicing`, `Exported::voices_lacking`): of the languages listed, else of all that any line has a voice in, each line
  that has one in any other or is a `sound` of the group `voices`, as a hum is owed none
  (`an_export_says_which_lines_lack_a_language_the_game_has_voices_in`, `the_voices_of_every_language_are_packed_with_their_line_and_what_each_lacks_is_said`). `laurus export` prints a line for each, the editor one
  message for each language. `laurus cook` does nothing for a voice, as for any sound: it is packed as it is.
- **A script's text is read for the files it names** (`files_named_by`, over `named_in_a_script`): what `use` takes (`files_used_by`), and every
  text quoted in it (`quoted_in`, `laurus-script`) that looks like a file (`looks_like_a_file`: no space, and an
  extension of a kind the engine reads). One is looked for as a file an entity names is, packed under the name it is
  quoted by, and read in turn if it is a scene or a script; of a text of several lines each is a name; one not found is said and stops nothing
  (`a_file_only_a_script_names_is_packed_from_where_it_is_found_and_one_not_found_is_said`). A quoted text with no
  extension, such as a scene named by its word, is no file to it and is not seen.
- **A desktop entry and icons stand in the folder, and nothing is installed** (`entry_written`, `entry.rs`): `<program>.desktop`
  after the freedesktop Desktop Entry spec, and `icons/<side>x<side>.png` of the project's icon (`icon_of`, the project's
  own or the engine's `mark`) at each of the usual sizes it was halved to, or at all of them when none is usual. The
  spec lets `Exec` and `Icon` name a program and a picture only by their absolute path or, for one of the person's
  PATH or theme, by a name, so **the entry names the folder as it was exported** (`Exec`, `TryExec`, and `Icon` as the
  largest picture), and the person installs it by copying the one file to `~/.local/share/applications`. A folder that
  has moved is exported again. `StartupWMClass` is the window's own `APPLICATION`, so a compositor joins the window to the
  entry (`an_exported_folder_holds_a_desktop_entry_that_names_its_program_and_icons`,
  `the_icon_a_project_names_is_the_one_its_exported_folder_holds_at_every_usual_size`). What the entry says is read back as
  the spec reads it, quoting and escapes included
  (`a_desktop_entry_names_the_program_and_icon_as_a_reader_of_the_spec_finds_them`); icons are held covered and written
  straight (`an_icon_is_written_as_straight_colour_where_it_is_held_as_covered`).
- **What a project's packs hold comes too, under `packs/<name>/`**, its cooked models as they are and its textures
  among the game's own `cooked`. A pack is never packed whole, and an export is no project's.
- **What others made is credited** in `licences.txt` beside the program (`LICENCES`): each pack, each `pack.toml` beside
  loose files (`manifests_beside_what_they_say`) and each file they name with its licence, maker and origin, then the words of
  every licence they carry. One that cannot be read is said to say nothing, and with none there is no such file
  (`what_lies_in_a_project_with_word_of_where_it_came_from_is_credited_without_any_pack`).
- **What is added to a game later is laid over it**: the packs of `added/` beside the program, in the order of their
  names, are laid over `game.laurus` as it is played (`packed_beside`, `ADDED`), a file of a later one standing over
  the game's of the same name (`an_exported_game_reads_what_is_added_to_it_later_over_its_own_pack`). They are cooked
  as `laurus pack` cooks.
- **The editor exports too** (`editor.md`).
- **A packed game is cooked**, its models and the pictures of its grounds
  (`an_exported_ground_has_the_pictures_laid_on_it`), so none is cooked where it is played. The device may
  still cache pipelines. Its settings and saves are the person's, as ever.
- **`--frames n` in a window counts presentations of the game** after it opens. The gate starts an exported
  program on a hosted compositor and runs it for five such frames with the source and library removed
  (`the_exported_program_presents_its_game_without_the_project_or_library`).

### Cooking ahead

- **What a project needs is gathered once, for both** (`Gathered`, `gathered.rs`): `exported` packs it and
  `laurus cook [project]` (`cooked_ahead`, `cook.rs`) cooks what of it is cooked, so a part that names another file
  says so in one table, `FIELDS` (`named.rs`), and all of them know of it. A ground's pictures are cooked by what each is for, which
  `pictures_of` says to them and to the terrain alike.
- **Nothing is left to cook when it is opened** (`a_project_cooked_ahead_is_opened_with_nothing_left_to_cook`), and
  a second cook makes nothing. One that fails is said, stops nothing, and the command ends with an error.
- **Models and pictures are cooked `COOKED_AT_ONCE` at a time**, sharing one pool of threads, and wait while more than
  `MOST_BYTES_OF_SOURCES_AT_ONCE` of sources are being cooked: a model holds its buffers for as long as it takes. One larger
  than that is cooked alone. Both Sponzas and the valley, 1.9 GB of cooked files, take 16 to 22 s and 4.5 to 5.1 GB of memory on
  a busy machine, no more memory than Intel's Sponza takes alone.
- **`laurus sweep [--remove] [--days n]`** says what can go of the library and frees it (`asset.md`).
- **`laurus words [project]`** says what the tables of words lack and takes them out for translators and in again (`interface.md`, *Words in every language*).

### What uses a file, and what is broken

`laurus check [project|scene]`, the editor's Findings pane and its word before a file is deleted (`editor.md`), and an agent's
`check_project` (`mcp.md`) all ask one function, `Uses::of` (`uses.rs`): who names each file, and what is wrong over the whole.

- **What names a file is known once.** `FIELDS` (`named.rs`) is every field of a part, and of a material, that names one, what kind
  it takes and how several are spelt in it (`Spelt`); the exporter, the check and the inspector's lists of files go by it, with a lane's
  keys where what it sets is such a field. A new field that says it holds a file and is not there fails
  `every_field_that_says_it_holds_a_file_or_a_picture_is_known_to_name_one`, and
  `an_export_and_a_check_miss_the_same_files_in_every_field_that_names_one` holds the two readers together. A move in the editor
  asks another question and reads more loosely on purpose (`filing.rs`): whether any quoted text at all may lie in what moves, since one missed
  is a name left dangling, while one too many only refuses.
- **What counts as naming is wide, and what counts as missing is narrow.** Any text of a TOML file and any quoted in a script that is the name
  of a file there names it, so it is not told as unused; a file is told as missing only where a field of `FIELDS` names it, a link of a
  model, an import of Slang, or a script in a place that can hold nothing else: `use`, a field of `FIELDS` it sets, or the first word of
  `play`, `bring` and `go_to`, unless it puts the name together (`How::ToBeThere`). Remarks name nothing
  (`a_script_does_not_surely_name_what_it_puts_together_compares_or_only_remarks_on`).
- **A finding is data** (`Found`: a `Where` and a `Finding`), and says itself as `file:line: entity: what`. `Finding::is_broken` parts what is named and
  not there or does not read, which fails the command, from what nothing names and what is larger than it need be, which is told and
  fails nothing. They come in one order whatever the threads that read did.
- **Named and missing**: files, packs, a script or a prefab that does not read (with its line where there is one), ids in fields that take one,
  a change to an entity that is not in what is placed, clips no model has, and keys of `words` that no table has and that say nothing beside.
  A prefab's names of others are looked for in every scene that places it and told only where none has them
  (`what_a_prefab_names_around_itself_is_looked_for_wherever_it_is_placed`). A scene with a prefab missing cannot be laid out, so what its ids and
  clips name is looked at once that is mended. What scripts say of ids is not looked at, nor the clips of an FBX, which are known once it is cooked.
- **"Nothing names it" is said of a kind of file that is only ever named**, within a project or a folder and never for a lone scene, and is no
  proof: a name a script puts together as it runs is not seen, as those of the sounds of `scenes/parkour`. So nothing is deleted by it, and
  nothing offers to. Not told are tables of words, what a pack or its `pack.toml` holds, what stands in `definitions/` or is hidden, a project's tests and their tapes (`game-tests.md`), what goes along with a file that
  is named (a voice in another language, subtitles, a model's clips and what it links to), and a project within the project, which is checked by itself
  (`what_goes_along_with_a_file_that_is_named_is_not_told_to_be_named_by_nothing`).
- **Larger than it need be is said only for certain**: two files of 64 KiB and more that hold the same bytes, a sound recorded faster than is
  played, and a picture named by spots alone that is wider than one is ever thrown. How large a picture is seen on a wall depends on where one stands, so nothing is said of it.
- **All of it is read from what is written**, on as many threads as there are, and nothing is cooked: `scenes/`, some 580 files, takes a few hundredths of a second once they are in cache.
  `nothing_in_the_scenes_of_this_repository_is_broken` keeps them so, but for what of the sources is fetched apart.

### Files written again

- **What is written again on the disk is followed while the game goes on**, between two frames, in a game as
  in the editor: scripts, materials and the texts their surfaces are worked out by, models, sounds, fonts, prefabs and the scene itself. One `Watcher` a stage looks at
  every file that was asked for four times a second, on a thread of its own, and whoever reads a kind
  of file holds an `Eye` to ask with and hears back by the name the file was asked for. A file is told of once
  it was found the same twice, so one still being written is waited for; one that is missing is told of as it
  comes. What a file was like is stamped by who asks, before they read it, and kept when what it links to becomes
  known, so a write between the ask and the read is told of
  (`a_file_written_right_after_it_is_asked_for_is_told_of`). In a pack nothing is watched.
- **Project settings and key bindings reload together.** `BindingFiles` watches the open project and
  both the global and per-game bindings, including personal files outside a pack. `Controls::remade`
  starts with the engine and plugin declarations, then project defaults, then actions added during play.
  The person's bindings apply last. A bad revision leaves both the playing game and the one set aside
  with their previous keys, and suspends writes until the files read cleanly. The frame limit,
  the fullscreen preference, the language the game is made in and the fonts of its scripts follow the project. Window creation, the initial scene and save location are
  chosen on opening.
- **What was there stays until what replaces it is here, and for good if that makes no sense**
  (`a_model_written_again_is_seen_and_felt_as_it_is_now_and_a_broken_one_as_it_was`). A model is watched with
  the buffers and images it links to; its meshes, its solid form and its rig are exchanged, and a pose
  made for the rig before is not worn by the new one. The clips made of it are watched apart, and only its rig is
  exchanged for them (`motion.md`).
- **A scene is followed field by field** (`rewritten`): what the file says otherwise than it did is put into
  the world, and what the game has moved or the file still says is left alone
  (`a_scene_and_a_prefab_written_again_are_followed_while_the_game_goes_on`). What the file takes away
  goes, and what the game took away stays gone. It asks nobody; two versions of a scene that a git merge brings
  together are merged by `Merge`, which finds what to ask (`git.md`, *A scene in conflict*).

## Prefabs

A prefab is a scene placed in another, and any scene is one (`prefab.rs`):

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

- **What is in it is known by ids under the one it was placed as**, as deep as prefabs go, and what
  hung from nothing hangs from that entity. Its sky, clouds and fog stay behind.
- **An entry with such an id is a change, a field at a time**: a field said replaces, `without` takes
  away a part, or a field back to what it is unsaid, or `name`, `parent`, `order` and `from`; `gone` takes the
  entity and what hangs from it. The change nearest the opened scene has the last word, and another
  `from` there puts another prefab in the place of one.
- **An `order` is an id from where it is written, as a `parent` is**: in the prefab's file among its own, and among those
  under the one placed once it is, so siblings in it keep their order wherever it is placed, under whatever id, and a scene
  may say another (`an_order_in_a_prefab_holds_wherever_it_is_placed_and_the_scene_may_say_another`).
- **`Prefabs::unfolded` makes one flat `Scene` of it before anything else looks**, so spawning,
  staging and preloading know nothing of prefabs; `MadeFrom` is what is left on the entity.
- **`Prefabs::folded` is the way back**: what differs from the prefabs is written and nothing else,
  so a change to a prefab reaches every place it stands
  (`a_world_made_from_prefabs_is_written_as_what_changes_in_them_alone`). What is no longer made from
  a prefab gets ids of its own.
- **A change to something its prefab no longer has is kept, never dropped**
  (`changes_outlive_a_change_to_what_they_are_changes_of`): it waits in `Strays` and is written back,
  what hung from the missing thing hangs from what it was in, and both are said in the log
  (`Amiss`).
- **Files in a prefab are looked for as those of the opened scene are**, beside it and among the
  sources, so a prefab sits in the folder of the scenes that place it.
- **A prefab inside itself, more than `DEEPEST` deep or of more than a million entities is refused**
  before it is built (`what_cannot_be_placed_is_refused`).
- **One with a `region` is there only while someone is near it** (`regions.md`).
- **A running game places them too**: the verb `bring(scene, at)` stands one as `brought-1` and so on, with changes to what is in
  it if it is given any, and an id the prefab does not hold is refused where a scene would keep the change
  (`script.md`; `interface.md`, *What is made many times*).

## The world and its schedule

`Game` (`laurus-runtime`, `game.rs`) is a world of `bevy_ecs` and when its systems run.

- **A frame is `Sense`, `Think`, `Move`, `Settle`, in that order** (`Phase`), after as many fixed
  steps as have come due, each `Decide`, `Step`, `Collide`, `Answer` (`Fixed`); physics runs in
  `Collide` (`physics.md`). A system says which it
  belongs to and nothing runs outside them.
- **A step is a sixtieth of a second whatever the display does**, so what moves by steps goes as
  far on every machine
  (`what_moves_by_steps_goes_as_far_however_long_the_frames_are`). A frame that took too long is
  dropped rather than caught up with, or each would make the next one longer.
- **How much time a frame of a window has in it is when its picture will be seen, less when the one before it will be**
  (*When a frame is begun*).
- **What moves by steps is shown between the last two.** A thing with `Between` remembers its place
  before the step, and `everything_stands` puts it as far along as the frame is
  (`what_moves_by_steps_stands_between_the_last_two_of_them`): `Place` is the truth, `Standing`
  what is seen. Where something truly is, in a step, is `truly_standing`.
- **There is one `Clock`**, and `passed` is the time of what is running, a step or a frame, so a
  system reads the same field in both. It is scaled by `goes_at` and nothing when paused;
  `share_of_a_step` says how far the frame stands between two steps.
- **`goes_at` is `pace` times `slowed`.** `pace` is a plugin's or a test's to set, `slowed` is what scripts asked for
  (`slow_down`, `script.md`) and the engine writes it every frame. A step is as long as ever and only as many of them come as the
  world's time is due, so what a world does while it is slowed is what it does at any frame rate.
- **Systems that touch the same thing say which goes first.** `has_one_order` refuses a schedule
  that leaves it open, and the engine's own is held to it; a plugin's test asks the same
  (`systems_that_may_run_either_way_round_are_refused`).
- **Systems run side by side in a release build and in turn in a debug one** (`Systems::of_this_build`). Bevy's threads
  are woken and parked for every system, which a debug build of the tests paid for with more time than the systems took,
  each test process waking sixteen of them. What a world comes to is the same to the bit
  (`systems_that_run_side_by_side_make_the_world_they_make_in_turn`, over samples of every kind); `runs_systems` asks
  for either.
- **A `Plugin` is how a game comes in**: it registers parts, adds systems, resources and verbs for
  scripts, and the
  engine's own features come in the same way.
- **What is asked of the game is in `Asked`**, of the step or the frame that is running, and
  `Bound` holds the controls (`platform.md`). `Seat` is the person's place in it: the view they
  look from and whether the pointer is held. Watching nothing, they fly (`Walk`), bound as the
  context `flying` like any other; `F` sets them on their feet (`physics.md`).
- **What a game asks of who runs it is a `Wish`** (`course.rs`): to go to another scene, start over or
  leave, by the verbs `go_to`, `start_over` and `leave`, to save or load, or written to `Wished` by a plugin. It is granted after the
  frame, by the session for a played stage and by the editor for one it plays, where leaving stops
  the play. Started over, a scene begins anew on the same stage, its models still there; another one
  is opened as the first was. A game is therefore given as what makes it (`Makes`), once for each scene, and `another_after` has the players of the one before.
- **A session tells the renderer when the view has jumped** (`Cuts`, `cuts.rs`): when it looks through other eyes than a frame
  before, when the eyes moved farther than anything carries them (340 m/s, and two metres at least), when a cutscene cuts from one shot to the next however
  near they stand (`Take`, `cutscenes.md`), when a view that pans says it cut (`times_it_cut`, `2d.md`), and when a scene is started over or a save comes back. The frame then follows nothing (`Eye::jumps`, `render.md`) and no ghost of where one was is left
  (`a_step_across_the_world_is_a_cut_and_the_frame_after_it_is_not`).
- **`Kept` goes from scene to scene**: plain values by name, `keep` and `kept` for scripts. Started over,
  it is what it was as the scene began. An entity is of its own scene and is refused. What outlives the game is recorded
  (`script.md`, *What is kept from run to run*).
- **A game is saved as what its scene has become** (`saves.rs`): `save("slot")` writes what each entity
  and part differs in from the scene as it began (`Changes`), what scripts keep, what is asked for later, how
  bodies move, how walkers go and what they hold (`walking`, `physics.md`), what motions are midway through (`motion.md`), how a limp figure's limbs lie (`physics.md`), how cloths and ropes hang (`cloth.md`, `ropes.md`), how hair and tails swing (`motion.md`), where a view that pans had come to (`2d.md`), how much of the wind reaches what it blows on and how far it has blown (`physics.md`), what is about to break (`breaking.md`), where videos stand (`video.md`), the clock, the dice and `Kept`. It is text of the kind `save`, migrated like the rest, at
  `saves/<the project's name>/<slot>.toml` beside the library. `load` opens the scene anew, makes the
  changes to it and puts the rest back
  (`a_game_that_comes_back_goes_on_as_the_one_that_was_saved_did`), whichever scene it was saved in, so a scene
  edited since shows its edits wherever the game had changed nothing. An entity made while playing is given an id, `made-1`, as it is saved, and
  what is on its way out (`goes_after`, `goes_once_eased`) is left out with all below it (`on_their_way_out`). Who
  asked is told `saved`, `not saved` or `not loaded`, with the slot; a save that makes no sense leaves the
  game going on (`a_save_that_makes_no_sense_is_refused_and_the_game_goes_on`).
- **A save is taken on the frame and written off it.** What must see the world is copied there: every part as it is, a
  kind at a time (`Moment`), what scripts keep, bodies, motions midway and what is asked for later (`Taken`). Nothing is written as tables,
  compared or made into text until a thread of its own has it (`Scribe`), and what the scene began as and what regions left are shared,
  not copied. Of 30 000 things, a tenth of them moved, the frame spends 2.3 ms where it spent 320 to 440, and the file is there after
  170; in `bistro` and `valley` 0.1 ms where the disk alone took 2.5
  (`what_a_save_costs_the_frame_that_asks_for_it`). A region that is half here or half gone is settled first, on the frame.
- **A save holds how many may play** (`players`), since `begins` is not called again, and nothing of who does: they are
  who sits there as it is loaded, or join anew. One without it is of a game for one
  (`a_save_from_before_there_were_several_players_comes_back_to_one_and_none_to_more_than_may_be`). That the game asked the
  first to keep to the keyboard is held beside it.
- **`saved` is told once the file is there** (`a_game_goes_on_while_it_is_saved_and_hears_of_it_once_the_file_is_there`), to
  whoever asked in the game that goes on: one loaded or started over since has other entities. Slots are written in the order they
  were asked for, and one asked for again while it waits is written once, as it was last asked for. Loading a slot or taking it away waits for it
  (`a_slot_saved_to_again_and_loaded_at_once_comes_back_as_it_was_last_asked_for`), and a stage that goes waits for all it was asked to
  save, so none is lost to leaving (`a_save_asked_for_as_the_game_is_left_is_on_the_disk_whole`,
  `a_game_that_saves_and_leaves_at_once_is_saved`). More than `MOST_WAITING` slots at once make the frame wait.
- **A save goes on with whoever was called anew since it was written**, with nobody asked (`Saved::with_the_names_of_now`,
  `saves/called.rs`), by the `called_anew` of the scene and of every prefab it is made from (*What an entity was once called*
  above). A save holds, for each of those files, the lines it had (`called_anew`, empty ones too), so the lines it lacks are what
  came since (`CalledAnew::since`), and all of them are gone through in order as the save is laid over the scene: what changed, what is gone,
  who hangs from whom, what fields and variables name, what scripts keep, what waits, bodies, limbs, films, blows and regions
  (`everything_in_a_save_that_names_an_entity_names_it_as_it_is_called_now_and_nothing_else_does`). An id is read a prefab at a time, the
  outermost first, each part by the list of the file it stands in, inside what a script brought and in regions that are away too
  (`a_name_within_a_prefab_is_followed_wherever_it_is_placed_and_within_prefabs_of_prefabs`,
  `a_name_within_a_region_is_followed_whether_the_region_is_there_or_was_left_behind`). So a rename of a rename, one made back and two that swapped
  are each found from any release before (`one_called_anew_twice_is_found_by_a_save_from_before_between_and_after`,
  `two_that_swapped_their_names_are_told_apart`).
- **An old name taken by another means the first in a save from before it and the other in one from after**
  (`a_name_another_took_means_the_first_in_a_save_from_before_and_the_other_in_one_from_after`). What a save from before says of one that
  was taken out, and whose name another got by a rename, is let go rather than laid on that other
  (`what_a_save_says_of_one_taken_out_is_let_go_where_another_has_its_name_now`).
- **Where it cannot be told, nothing is guessed**: the names of that file stay as the save says them and the log names it. That is
  where a line that came since shares a name with one the save knew and the scene no longer has, or with one further down that it knew, as after an edit by hand
  (`a_scene_edited_by_hand_moves_nothing_it_cannot_tell_of`), and where the save never heard of the file, unless the list it knew under a
  name that is gone lies whole in this one, as when a prefab was moved
  (`a_prefab_that_was_moved_is_known_by_its_list_and_one_that_was_copied_is_left_as_it_is`).
- **A save that holds no lists was written before scenes had any**, so it is from before every line. Only a line written by hand
  for a rename older than that could be wrong of it, which shows where the save already names someone by the new name: that file is
  then left as it is. What plugins hold keeps what it says (`Holding`), since only they know what in it is a name.
- **It is done once, as the save is loaded**, and reads the file of every region the save holds something of, whether or not it is near:
  0.3 ms for each, 34 ms in all for a save of 100 and 0.6 s for one of 1600, of ten things each.
- **A save has a picture beside it**, `<slot>.png`, of the world as it looked in the frame the save was asked for, without what is
  laid over it: 480 pixels at the longer side, in sRGB as a capture is. The session asks the renderer for it as it sees the wish
  (`Renderer::wants_a_likeness`), it is read once it lands and made into a PNG by the same thread, so no frame waits
  (`a_save_has_a_small_picture_beside_it_of_the_world_without_what_is_laid_over_it`). The save itself is there before it and never
  depends on it: one that cannot be written is a warning in the log. `saved` is told after both. A picture of what the
  slot held before goes first, and a game played with nothing drawn, or in the editor, makes none
  (`a_save_made_with_nothing_drawn_has_no_picture_and_a_menu_shows_the_one_a_save_has`). The scribe's waits give up pictures still
  coming before they wait, since the thread that waits is the one that would bring them; the session lets them land before it leaves a stage.
- **`saves()` gives each save's `picture`**, `save:<slot>` or nothing, which is what a `picture` part takes as its `file`
  (`interface.md`). It names a slot and no path (`a_picture_of_a_save_is_named_by_its_slot_and_never_climbs_out_of_the_folder`).
  `remove_save` takes the picture too.
- **What a plugin holds outside parts is saved by a name it gives** (`Holding`, `Game::holds`, `holdings.rs`): a resource that is
  copied as the game is saved, `handed_over` as a table and `taken_back` from one, with `STEPS` of its own for what
  it wrote before. It names an entity by its id. It is put back last, over what the game was made with, and a save that says nothing
  of it leaves that as it is (`a_save_from_before_a_plugin_held_anything_loads_and_one_the_plugin_refuses_does_not`).
  A name nobody holds is kept and written back, as an unknown part is
  (`what_a_plugin_holds_comes_back_with_a_save_and_outlives_a_game_without_the_plugin`). Two of one name are refused as the
  game is made, and a number that is not finite is refused both ways, so nothing is saved that could not be loaded.
- **`pause` stops the `Clock`**: no step runs and the world is silent, while frames go on with no time in
  them, so scripts and menus are heard (`a_game_that_is_paused_stands_still_and_hears_that_it_goes_on`). What slows the world waits
  with it, and a menu goes at its own pace whatever the world does (`a_pause_and_a_menu_hold_a_slowed_world_as_it_is_and_are_not_slowed`).
- **`Standing` is where a thing is in the world, `Place` where it is from its parent.**
  `everything_stands` works out the first from the second in `Settle`, for what moved and what
  hangs from it and nothing else.

## Crashes

What a game was doing when it panicked is written down beside its saves (`crashes.rs`), for the person to send if
they choose; nothing is ever sent by itself.

- **A run is looked out for once it plays**: `Session::play` and `Server::open` begin a `Lookout` of the game's
  `Crashes`, and the editor its own (`looks_out_for_crashes`, `laurus-editor`). It chains a panic hook to the one
  there was (`a_panic_is_still_told_to_the_hook_there_was_before`) and marks the run with `<pid>.playing`, held
  under a lock of the file. A run left as it should be takes its mark away. A capture, and a stage opened by itself, are not looked
  out for.
- **A report is `crashes/<the game's name>/<when, in UTC>.toml`**, beside `saves/` (`Folders::crashes`), the
  game named as its saves are and the editor as `laurus-editor`. It is text of the kind `crash`: the engine and its
  version, the game, the scene within its project, when, how long it had played and how many frames, the system
  and the desktop (`XDG_CURRENT_DESKTOP`), the device and its driver as `laurus-vk` read them (`Description`, noted
  by the session as plain text), the panic's message, place and thread, the last lines the log said and a
  backtrace (`a_game_that_panics_leaves_a_report_beside_its_saves_that_names_nobody`). It is written through a
  temporary file, a sync and a rename, and never read back, so it has no steps.
- **A report names nobody** (`Private`): the home folder is written `~`, the person's name `someone` and the
  machine's `this-machine` wherever they are said as words
  (`the_home_folder_the_person_and_the_machine_are_hidden_wherever_they_are_said`); no other variable of the
  environment is read.
- **It is bounded**: the log is the last `MOST_LINES` lines the log said, kept by `Lately`, a layer each command adds
  to its logging, each line cut, and so are the message and the backtrace; the newest `MOST_REPORTS` of a game are
  kept (`only_the_latest_reports_are_kept`, `a_log_too_long_is_cut_to_its_last_lines_and_a_report_stays_small`).
  One panic of a run is written; a failure to write it is a warning in the log and nothing more. The hook never
  panics and never waits on a lock for long, so a panic with one held still ends.
- **The next start says what the last run left**, once, as `Ended`: a warning in the log of a game, a line in the
  editor's messages, with the report's path. A mark no live run holds whose report is gone or was never written is
  said as a run that ended without one; a mark still locked is of a copy that runs and is left alone
  (`a_run_that_ended_without_a_report_is_told_and_one_still_running_is_not`). A run that panicked keeps its mark even
  if it went on and was left as it should be.
- **What is not caught**: a signal (a driver's segfault, `SIGKILL`, the power going) writes no report, since
  catching one needs `unsafe` outside `laurus-vk` and `laurus-pe`; its mark is what tells the next start. A release
  build strips its symbols, so its backtrace has addresses and no names; symbolication and minidumps are not done.

## When a frame is begun

`Pace` (`laurus-runtime`, `pace.rs`) is arithmetic over instants, tested against a display made up of numbers. Only a
session has one: a capture, a stage played by itself and a `Scenario` are told how much time has passed.

- **The world is advanced to when its picture will be seen.** The refreshes to come are counted from the last one heard
  of (`platform.md`); a picture is due at the first that comes after the one before it and after it is ready. What is
  added is the way from where the world is to there and never less than nothing, so a wrong guess is made up for by the
  next and the world neither drifts nor goes back (`the_world_keeps_to_real_time_whatever_the_frames_do`). In a hosted
  compositor what moves evenly is within a millisecond of its place in every picture of a second, though one frame in eight takes
  28 ms where the queue before the display is let fill
  (`frames_that_keep_up_but_for_one_in_eight_are_shown_at_every_refresh_where_the_queue_is_let_fill`); stepped by when
  frames were begun it was out by 4 ms in the mean and 17 at most with frames that kept up.
- **Frames that do not fit a refresh are shown for a whole number of them** (`refreshes_each`), by the mean work of the last
  sixteen without the two longest and shortest. Over 1.15 refreshes of work goes to two, and 1.05 or less comes back to one, so a
  frame that just fails to fit is now and then late, not halved
  (`frames_of_a_refresh_and_a_half_are_shown_at_an_even_two_with_the_world_in_its_place`,
  `a_frame_that_is_late_once_changes_nothing_of_how_long_the_rest_are_shown`).
- **How long before a refresh the compositor takes a picture up is learnt** (`taken_up_ahead`) from pictures that came
  sooner than thought or missed a refresh they were ready for. KWin moves it from one millisecond to two refreshes by how
  long it last took to compose, and goes between two and three buffers. A frame that is held is begun so
  that it is ready half a refresh from that moment, where it can be early or late by most of half a refresh
  (`frames_are_begun_clear_of_when_the_compositor_takes_pictures_up_wherever_that_moves`). Held to a fixed moment, frames
  begun evenly were still shown at 2, 2, 1, 2, 3.
- **A limit of whole refreshes is held to them, any other waits its own time**
  (`a_limit_of_whole_refreshes_is_kept_evenly_and_any_other_by_its_own_time`).
- **Where the refresh varies, or nothing is heard for a quarter of a second, or pictures do not wait their turn, the step is the time
  since the last frame was begun** and nothing is held but a limit. A varying display shows a picture as long after its frame was
  begun as the frame took, and every smoothing of that tried was farther off than none (1.8 to 3.1 ms against 1.7).
- **`tears` lets a game's pictures tear** (`TEARS`, *Allow tearing*): off unless a person asks, for a game that is played and never in
  the editor. The compositor tears only what fills the screen, and the world steps by whole refreshes again once it does not
  (`pictures_wait_their_turn_until_a_person_lets_them_tear_and_again_once_they_do_not`).
- **The queue before the display is kept short before input is read** (`waits_before_input`, *Latency* in `render.md`)
  while *Low latency* asks for it (`LATENCY`, `low_latency` in `preferences.toml`), which is on until a person says
  otherwise (`frames_wait_before_input_while_a_person_keeps_latency_low_and_not_otherwise`), and `--latency low` or `usual` says it for a run; never while unpaced. The wait comes before a frame is begun, so
  it is not counted as its work. A light frame is then seen two refreshes after it was begun, where it was six
  (`a_light_frame_is_seen_two_refreshes_after_it_is_begun_while_latency_is_low_and_later_otherwise`). What that gives up
  is slack: frames that keep up are still shown at every refresh
  (`frames_that_keep_up_are_shown_at_every_refresh_while_latency_is_low`), and one in eight of 22 ms is hidden, but one of
  28 ms is late once (`a_frame_in_eight_that_is_late_while_latency_is_low_lets_no_more_on_their_way`). `Lags` keeps how long
  after its frame was begun each picture was seen, which `--frames` says.
- **How many frames are let on their way is learnt** (`OnTheirWay`, `frames_on_their_way`): two, until more than one in five
  of the last sixteen pictures were seen later after their frame was begun than two frames are shown for, then three, and
  four at most. A frame whose processor, device and compositor each keep up takes the three of them one after another, so 14 ms and
  14 ms taken up 8 ahead are 36, and with two let on their way it was shown for 1, 2, 1, 2 refreshes for as long as that
  lasted, while it waited 15 to 22 ms before input each second frame
  (`frames_that_fit_are_shown_evenly_while_latency_is_low_however_long_their_way_to_the_display_is`,
  `frames_with_one_generated_between_are_shown_evenly_however_long_their_way_is_too`). Beside a capture on the same card,
  pictures of 12 ms were shown for one refresh 66 to 77 of a hundred times with two let and 85 to 97 with up to four, seen 49 ms
  after they were begun and not 42. Fewer are tried again after two seconds, and after twice as long each time it fails up to a
  minute, but never where the frames' own work alone takes longer; a trial that fails costs a few uneven pictures
  (`fewer_frames_are_let_on_their_way_again_once_the_way_is_short`,
  `trying_fewer_frames_on_their_way_costs_a_few_uneven_pictures_and_ever_more_seldom`). Where the refresh varies nothing is learnt.
- **Frames that look lighter once they are held for longer are not flipped between the two** (`HeldForLess`). On a card another
  program draws on, handing a picture over blocks for 5 to 26 ms inside the driver, which reads as work of the frame's own: it is
  held for two refreshes, blocks for less, looks light and goes back to one, every sixteen frames (the window of `Works`) for as
  long as the card is shared. Being held for less that proves too little within two seconds is tried again after two, then after
  twice as long up to sixteen; one that lasted is tried at once the next time
  (`frames_that_only_seem_lighter_while_they_are_held_for_longer_are_not_held_now_for_one_and_now_for_two`: 38 turns in 600 frames
  without it, 4 at most with it).
- **A frame with one generated before it is held two refreshes at least** (`shows_pictures_a_frame`, *Frame generation*
  in `upscaling.md`), so each of its pictures is shown a refresh
  (`frames_shown_with_one_generated_between_are_two_refreshes_apart_and_heavier_ones_three`).
- **`--unpaced` is for measuring** (`Session::unpaced`): no display is waited for and no limit kept, and with `--frames n` it says how long a frame took
  (`a_session_that_is_not_paced_draws_more_than_the_display_shows`).

## Staging

`Stage::open` (`laurus-runtime`) reads the file, imports its models through the library
(`asset.md`), textures and geometry by their coarsest levels (`streaming.md`), loads materials and meshes into the renderer's
`World`, and spawns the entities into the `Game` it was given. After each frame of the game
`gather` turns what stands in it into the placings, lamps, sky, clouds, fog and particles the renderer is fed; the
renderer never sees an entity, only a number (`whose`) by which what is pointed at is found again.

- **Only what changed is placed anew** (`Placed`, `placed.rs`): a model keeps its slots in the renderer's `Placings`
  from frame to frame, and is looked at again when the world says that its `Model`, its `Standing` or its
  `Posture` changed, or when `Models` took in, redressed or let go of one (`Models::changes`)
  (`what_a_game_moves_takes_away_and_brings_back_is_what_is_placed`,
  `a_scene_that_stands_still_sends_nothing_after_its_first_frame`). So whoever writes one of these parts writes it
  only where it differs, and a posture is marked as changed only where it stands otherwise, by its clip, by what
  bends it or by its feet alone (`a_figure_whose_feet_alone_find_other_ground_is_placed_as_it_now_stands`,
  `a_figure_is_said_to_have_moved_by_its_feet_alone_and_only_while_they_do`). One that went is found by there being
  fewer than were placed; one that comes near again was marked by whoever took its `Afar` away. Terrains and waters are
  few and are asked each frame, and what is the same of them is sent no more than the rest.

- **Entities of one file, `nits`, `kelvin` and `Guise` share their meshes** (`Shade`, `models.rs`); the guise says whether the
  model is drawn whole, as a cloth (`cloth.md`) or with the pieces it breaks into (`breaking.md`).
- **`model.variant` names what the model wears** of the variants of its materials (`asset.md`), by a name because a name is
  what its maker gave and what stays when they are put in another order. It is text like any other field, so a script, a
  prefab, a style and a cutscene set it, and changing it brings the model in dressed so, as another `nits` that no redress reaches
  does (`a_model_wears_the_variant_a_scene_names_and_the_one_a_script_changes_it_to`); until then it goes on as it was.
  A name the model has not is said once and the model shown as it was made
  (`a_model_with_no_variant_of_that_name_is_shown_as_it_was_made`). A `Dress`, the file and the variant, is what the
  weave of a cloth and the pieces of a thing that breaks are kept by, since a variant may bring meshes of its own;
  the shape it is solid by is the file's alone.
- **`model.wears` dresses it in materials of the project's own**, slot by slot (`materials.md`).
- **What a running game asks for is brought in while it plays.** `Models` goes each frame over what is asked
  for, each thing once however many ask for it, sends for what is lacking one model at a time on a thread of its own,
  what is seen before what is only felt or moved by and the one asked for longest first, and takes it in between two frames; what nothing has worn for half a minute is let go of
  (`a_model_nobody_had_when_the_scene_was_opened_arrives_while_it_plays`). Until another glow of a
  model is here the one there is stands in, and where nobody else wears that one it is only
  redressed, so a glow being dragged loads nothing.
- **Who asks is counted as it changes, never gone over** (`Askers`, `askers.rs`): an `Ask` is a file seen with a `Shade` and
  a cast, one only felt, or one whose clips are worn, and is there while anything asks it. What is remembered of each entity
  is put right from the entity as it is now, never added to, so being told twice of a change, or of what is no change, is no harm
  (`what_is_kept_is_what_a_full_count_finds_after_every_change_and_after_many_unseen`). `Askers` is a resource of
  the world it counts, so playing, stopping and loading bring the right count with the world they bring
  (`what_a_stage_keeps_is_a_full_count_through_play_saves_regions_and_files_written_again`).
- **A change is heard of in two ways.** What is written or put on is found by its tick: every `part!`, `Standing` and `Posture`
  have a summary tick, one for a whole table, and a table in which it has not moved is passed over without a look
  (`Rows`), so at rest the frame looks at no entity
  (`nothing_is_looked_at_while_nothing_that_asks_changes_however_many_there_are`); in a table where one changed the ticks of
  all its rows are read, and a part that surely asks as before costs no more than that, as a motion that plays writes its own every
  frame. What is taken away, or goes `Afar` and comes back, is told by hooks, and only of entities already
  counted, so a game nobody stages gathers nothing. A part that comes to say what is asked for is added to `asks_of`,
  to what is watched and to the hooks together.
- **At rest `Models::follow` takes 2 µs and what is placed another 2, whether 10 000 or 100 000 entities stand there**, and so do
  `everything_stands` and, in a step, `bodies_take_their_places`: 4 to 6 µs for 100 000 places, with or without a solid each. Both
  ask `Elsewhere` (`elsewhere.rs`, `Rows` is in `changed.rs` of `laurus-scene`) what was put in another place, by the summary tick of
  `Place`, and `Between` has one too. What hangs from another has no summary tick, as `ChildOf` is bevy's: `Elsewhere` makes its own, an
  observer of each insert of a `ChildOf`, put in the world by the system that asks (`Hung`) and read once a run, so a run in which nothing
  was hung reads no `ChildOf` and one in which something was reads them all as before. 90 000 children at rest cost 5 µs where they
  cost 40. `Found::looked_at` counts the rows whose ticks were read, and
  a test holds it at none (`nothing_is_looked_at_while_nothing_that_stands_changes_however_many_there_are`,
  `what_hangs_from_another_is_looked_at_only_while_something_is_hung`,
  `no_place_and_no_solid_is_looked_at_while_nothing_changes_however_many_there_are`).
- **What stands between two steps is remembered, not looked for.** `Moved` keeps the entities whose `Between` still says another place than
  `Place`, which only begins where one of them is written, and asks them again each frame until a step catches them up
  (`a_thing_between_two_places_is_found_each_frame_until_a_step_catches_it_up`); a full pass over every entity agrees with it after every
  change (`what_stands_is_what_a_full_pass_finds_after_every_change`). `bodies_take_their_places` rebuilds a solid from what changed in its
  `Solid`, `Model`, `Terrain` or `Fluid` and from what hangs elsewhere, and one that holds no `InSolids` yet each time.
  One whose `Between` is taken away is stood once more, where it is
  (`what_no_longer_moves_by_steps_stands_where_it_is_and_not_on_the_way_there`).
- **A model that cannot be brought in is left out and said once**, and asked for again when someone
  names it anew; only what the opened scene names refuses the scene.
- **A capture and `play_for` wait for what is coming**, so a picture never depends on how fast the
  disk is. `play_for` also goes on as if someone listened (`Stage::hears_in_silence`), so a sound ends and a voice
  moves its lips there too.

- **A model is looked for beside its scene and then in the person's `sources` folder**, by a
  relative path that may not climb
  (`a_model_is_looked_for_only_inside_the_folders_models_are_read_from`). `Folders` is
  `$XDG_DATA_HOME/laurus` with `sources` and `library` in it. The sample scenes in `scenes/` are
  committed and their models never are: `bistro` at dusk, `bistro-fog` and `bistro-day` (Amazon
  Lumberyard Bistro in `bistro/`), `intel-sponza` by lantern light (Intel's new Sponza and its curtains in
  `NewSponza/`), and `sponza` at noon and `sponza-night` under lanterns that scripts sway
  (Crytek's, in `Sponza/`), each a `lantern.toml` placed there, and `valley`, a lake among hills grown over (in `valley/`:
  hills and plants made by `laurus hills` and `laurus plant`, pictures of ground from Poly Haven), and `valley-night`,
  the same under a moon, whose views say `white = 4100.0`, since an eye there has got used to that light.
  `scenes/sounds/` is synthesised, so it is committed and is nobody's. `yard` is a flat scene of sprites and tilemaps
  whose pictures were drawn by a program, nobody's too (`2d.md`).
  `crowd` is walkers crossing a wall of boxes and climbing a stair (`navigation.md`), over the plain models a new
  project is given, which a program makes and so are in `scenes/models/`, nobody's.
  `climbs` is walkers sent over a ladder, a gap, an edge and a wall and round the trunks of a wood (`navigation.md`), its blocks made by
  `laurus block`, its hill and pines by a program, nobody's too.
  `roams` is a figure matched to its walk (`motion.md`), going a course of its own until one leads it by the keys.
  `parkour` is a game to play, over rooftops through the eyes of a runner with every move of the walk (`physics.md`, *Nimble
  moves* and *Through the eyes*): a clock, a disc to come back to after each fall, two ways home. Its blocks, hills and
  bushes are made by `laurus block`, `laurus hills` and `laurus plant`, its sounds and music synthesised, all nobody's. Its
  best time is recorded from run to run (`script.md`, *What is kept from run to run*). A tape runs
  the whole course in tests, by both ways and at any number of frames a second
  (`the_course_is_finished_by_the_way_it_teaches_and_by_a_quicker_one`); who moves a block of it runs them.
  `tunes` is music brought in by where one walks (`music.md`), composed by a program, nobody's.
  `speaks` is a plain face that says a line by its voice alone (`lips.md`), both made by a program, nobody's.
  `chimes` is a face that speaks now and then before chimes of five notes, another each time, and the air of a night, both of which make way for
  it (`sound.md`), its notes synthesised, nobody's.
  `marks` is a wall and two crates shot at, with a sign and dirt over them (`decals.md`), its pictures made by a program, nobody's.
  `fabrics` is velvet over a ball, linen over a crate, satin from a post, a curtain with a lamp behind it and a figure in a woollen cape
  (`materials.md`, `cloth.md`), in a low sun; its one picture, a weave, is made by a program, nobody's.
  `polished` is a car and a ball in car paint, a crate of lacquered boards, a barrel and a ball of brushed steel and satin over a ball, for looking at coats and
  grains (`materials.md`, *Coats and grains* in `render.md`); its boards are worked out by code, nobody's.
  `cables` is power lines over a hill, a tyre and a barrel on ropes and a rope thrown over a crate (`ropes.md`), its rope's picture made by a program, nobody's.
  `skins` is the plain face, a candle that burns and a slab of marble before a lamp, by night, for looking at light that seeps
  (`materials.md`, *Light that seeps* in `render.md`); the candle and the slab are made by a program, nobody's.
  `market` is a project in two languages (`interface.md`), whose font is a few letters of Noto's under the licence beside it.
  `street`, a project of its own, is a street at night in the rain to walk down: a café, a bookshop, a hotel and a bar by their signs, setts and puddles that mirror them, water that runs
  off an awning, a canopy and two spouts, a letter of the hotel's sign that fails, a flag in the wind, and the rain heard in it, quieter under a roof. Its houses are prefabs turned to either side, its models,
  pictures and sounds were made by a program, nobody's, 7.5 MB in all, and no name in it is anyone's
  (`a_letter_of_the_hotel_of_the_street_fails_and_comes_back_and_faults_nowhere`, `whoever_walks_the_street_climbs_its_kerb_and_is_kept_by_its_walls_and_ends`).
  - **What lights it are lamps in its models and beside them, and what glows is only there to be seen**: a sign has one lamp a side in the colour of its tubes, since a tube of a centimetre is too
    thin to shine as a lamp by raster (`kindled_from`), and a bulb in a shade glows dimly with a lamp under it. A globe of 16 000 nits lit the inside of its shade so that whichever
    probe's ray fell there lit a whole wall for ten frames. One strong lamp and not three weak ones, since by raster a lamp ends where what is dull hardly shows it, and its glint in wet setts with it.
  - Its puddles lie where the weather's do, which are fixed in the world (`weather.md`), and the low view stands before one: who moves the ground looks at it again.
  - **What a frame of it costs**, ms of the device of an RX 9070 XT held to 250 W, nothing upscaled from less, walking at 1.4 m/s, the median of three rounds while others compiled on the processor,
    from the cheapest of its four views to the dearest: traced 21.8 to 27.8 at 1920x1080 and 38.1 to 48.7 at 2560x1440, rasterized 5.6 to 6.6 and 9.0 to 10.9. So traced it is not the 16.7 of 60 frames a second
    at either size. Down the street, at 1920x1080:

    | Traced | | Rasterized | |
    |---|---|---|---|
    | `bounced` | 6.9 | `shone` | 1.7 |
    | `fogged` | 3.8 | `shafted` | 0.8 |
    | `reused` | 3.5 | `aired` | 0.7 |
    | `lit` | 3.2 | `probed` | 0.5 |
    | `smoothed` | 1.5 | `upscaled` | 0.4 |
    | the whole frame | 24.8 | the whole frame | 6.4 |

    No one thing in it is dear: without its fog it is 5 ms less, and with nothing in it glowing 8.
- **A scene opens on a thread of its own** and the window answers all the while: `Session::play`
  starts it, the picture is `Showing::Waiting` until it is done and what draws worlds is compiled
  (`is_ready_for_worlds`), and what was wrong with the
  scene is the error of the frame that finds out
  (`what_is_wrong_with_a_scene_is_said_by_a_frame_after_it_was_asked_for`). Closing the window,
  or playing another scene, tells the `Library` through its `Wanted` that the work is given up,
  and the session waits for the picture being cooked and no further, so no thread is left in
  the driver when the process ends.
- **A game shows its own panel over that picture** (`waiting.rs`), the one its project names as `waiting`. The opening
  thread reads it before anything else, with the game's own parts, and hands it over; the session lays it out and draws it
  in every frame until the world is shown, and nothing waits on it: its pictures are shown as they come. Only what the
  interface draws of it is shown, so its scripts do not run and its models are not drawn, and a scene opened to be edited shows none.
- **How far a scene has opened is a share of the steps it takes** (`Progress`): reading the scene, each model it needs, the
  forms of its ground, the game begun, its ground with what is strewn over it, and what draws worlds compiled, each counting the
  same. It is nothing until the scene is read, since only then is it known how many there are, it never goes back, and it is
  whole as the world is shown (`how_far_a_scene_has_opened_is_nothing_until_it_is_known_and_grows_to_the_whole`). A panel reads it
  as `opened` (`interface.md`). `Session::opened_as_far_as` is the share the panel was drawn with, and nothing where no panel is
  drawn (`a_game_shows_its_own_panel_while_its_scene_opens_and_how_far_it_has_come`).
- **A panel that is missing or makes no sense is refused as a scene would be**
  (`a_panel_that_is_missing_or_makes_no_sense_is_refused_as_a_scene_would_be`), said once in the log, and the engine's picture
  is shown alone while the scene opens (`a_panel_that_makes_no_sense_leaves_the_engines_own_picture_and_the_scene_opens`).
- **A played stage is shown in the window** and a `Walk` moves the view until the game
  watches one of its own: WASD or the arrows, E and Q up and down, shift to hurry, the wheel for
  pace, a held button to look, which holds the pointer so it never meets an edge, the digits to
  stand at a view.
- **`settled_picture` hands back the PNG** of a still view and what it took, and writes no file, for whoever sends it on (`mcp.md`).
- **`laurus capture` writes a PNG** of a view as the reference settles it, through the
  same display mapping as a window, with a cICP chunk that says what it is: sRGB in eight bits,
  or BT.2020 under PQ in sixteen
  (`a_scene_is_staged_as_it_is_written_and_captured_with_its_colour_described`). With
  `--walking <pace>` it is the last frame of a walk to the view at sixty frames a second, as a
  window would show it (`Filming`), which is how the live picture is set beside the reference;
  `--after <seconds>` plays the game so long first; `--traced <percent>` traces it at that share of each side, where a window
  traces the whole by default (`render.md`). `--graph <file>` writes the `Account` of the last frame (`render.md`)
  as text, whole with its developing and its readings: a report a person or a diff reads, never read back, so it
  carries no version and is free to change (`account_into`). Plain, it is of the reference's graph; with `--walking 0`
  of the one a game runs.
- **A still capture goes on until it is clean** (`Filming::UntilClean`, `Studio::settled_under`, `grain.rs`): the mean of 256 frames is
  fine by day and grainy where little light comes from small things. It ends once what is left of the grain is no more than
  `GRAIN_TOO_FINE_TO_SEE`, a step and a quarter of the 255 of eight bits, or after `MOST_FRAMES_UNTIL_CLEAN`, and says how many frames it took, how
  much is left and which of the two it was. The clock has no say in it, so one scene ends alike on every machine.
  - **A count is taken to the letter**: `--frames` is `Filming::Settled`, exactly so many, and tells its grain too. A walk, `--scored` and
    `--shows` are of 256 frames unless told otherwise (`filming_of`); of an aspect no grain is told, since it is not the light that is
    shown. `--graph` and `--hdr` settle as any still does, and the last frame, whose graph is written, never holds a look at the grain.
  - **What is left is read from the mean itself**: a mean that took in as many frames again has moved by as much as it is still
    off, whatever the noise is like, so the mean is kept at each look and set beside the one at the next (`grown_to_the_whole` for looks
    not twice as far apart). It costs nothing in the frames between, where halves summed apart would cost each of them a picture. The
    variance kept for `eased` would not do: it takes the jitter for noise, so every edge and leaf would seem grainy for ever.
  - **It is judged as it is seen**: both means go through the exposure and the display mapping and are set apart in steps of the sRGB curve,
    on a display that shows brighter than white as well, over blocks of eight by eight pixels (`grained`), and what counts
    is what all but a hundredth of the blocks stay under: one grainy corner is not hidden by a clean sky, and a few sparks do
    not keep it going (`what_a_few_blocks_have_is_not_heeded_and_what_a_corner_has_is`). It comes out within three tenths of the distance
    from many more frames (`the_grain_told_is_how_far_the_picture_is_from_one_of_many_more_frames`).
  - **Looks fall on whole rounds of 36 frames** (`FRAMES_THAT_COVER_A_PIXEL`), where the jitter has been once in each of 4 by 9
    parts of a pixel, or edges would pass for grain; the jitter as a whole repeats only after 4096. The first look only keeps
    the mean, so 73 frames are the fewest, counted from when the picture begins to settle, after what the probes and the maps of lamps wait for
    (`render.md`). The next look is where the grain should have fallen far enough, after a quarter as many frames again to as many again.
  - A look is one pass and a read of a number a block, under 0.1 ms at 1920 by 1080, and there are seven or so. The pictures of other eyes laid over it
    settle by themselves and are not judged.
  - The editor's pictures are of a count.
  - At 1920 by 1080, by turns with 256 frames on an RX 9070 XT held to 250 W: the figure by day takes 181 frames and 0.9 times
    as long, the campfire at dusk 1657 to 2048 and 3 to 5 times. The meadow of `valley` ends at the most with 1.5 left, and Sponza with 6.9 where
    256 frames left about 18, both after 6 to 9 times as long: a look at a change to either is worth a `--frames`.
- **`laurus capture --scored` holds a walk as played to the truth** (`scored`, `Studio::played`): the walk, a still one
  without `--walking`, is begun as one in play, its first view played for 64 frames with the eye adapted at once, and four
  pairs of its frames are each set beside their own view settled over `FRAMES_THE_TRUTH_SETTLES_OVER` frames, traced as deep
  as played and with nothing a path brings held down (`truth_of`). It prints for each how far it strays (`error_against`, the mean of the square of the
  difference over the square of the truth, a hundredth of the truth's mean taken for dark), how much brighter or darker it is
  (`bias_against`) and how much it changed from the frame before beyond what the truth did (`flicker_against`), and with
  `--times` the passes of the walk. It writes no picture (`render.md`, *Reconstruction*).
- **A model is drawn alone for its portrait** (`Portraits`, `portrait.rs`), for the tile the editor shows of it: cooked or
  read as a stage would, loaded into a `World` of its own, framed so the eight corners of its reach fill a square, lit by a
  sun over the left shoulder and the sky, at a held daylight exposure so a dark model looks dark, and filmed by a `Studio` of
  its own at twice `PIXELS_ACROSS_A_PORTRAIT` a side, the live effort settled over a few frames. What the sky shows is made
  clear by what the G-buffer saw at each sample (`gathered`), so the tile's own backdrop is behind it. A model is named
  without being cooked, so one drawn before is read back from the library and nothing is loaded
  (`asset.md`); the studio is made at the first one drawn and kept. It runs on whichever thread holds it, so a window
  draws on meanwhile. A material is seen on a ball or on a model instead, in a room of its own (`materials.md`).
- **A stage can be opened to be edited** (`Stage::open_to_edit`, `Session::edit`): its world stands
  still, nothing of the game runs in it, no sound is heard, and its models arrive while one
  already looks around. It keeps the `Scene` it is of; `change` gives it the next one and the ids
  that differ, and the world follows those alone (`followed_by`), so what did not change is not
  touched (`a_world_follows_what_is_changed_in_its_scene_and_back_again`).
- **Playing from the editor is a world of its own**: `play` makes a second `Game` from the scene as it
  is written now and sets the edited one aside, `stop` throws the played one away, so nothing a game
  did has to be undone (`a_scene_is_edited_and_played_and_edited_again_by_who_oversees_it`). A game started over, or that goes to
  the scene that is edited, begins as that is written by then (`a_game_started_over_begins_as_the_scene_is_written_now`).
- **What is changed while it plays goes into the game by the field** (`led`, `stage/edits.rs`): `change` notes what each entity was before,
  and only the fields that differ from that are put on the running thing. All else stays as the game has it, its weather, what physics
  or a script moves and what a script keeps among it, so no unrelated change puts anything back
  (`what_is_changed_while_it_falls_or_is_led_goes_to_the_game_and_nothing_else_is_put_back`). A part is put on and taken off whole and a grid
  of tiles is laid whole; what is built from a part, a body from its solid or a form from its model, is built anew by what does so
  for a script's change, and what moves goes on as fast as it did.
- **A place that is written is where it stands from now on** (`stands_at`): at once, with nothing between, from rest, and led on from there by
  whatever leads it. While a handle holds it, `HeldByHand` keeps it there after every step
  (`what_is_held_by_hand_stays_there_until_it_is_let_go`).
- **Entities come, go and are called anew with it** (`what_is_made_deleted_and_called_anew_comes_goes_and_keeps_its_own`). One made is spawned as
  a script's is and its script begins. One deleted takes along what the game hung from it, but what the scene still has is let go where
  it stands; one the game took away itself stays gone. One called anew is the same thing under another id and keeps all it has.
  One hung elsewhere follows only where the scene changed that
  (`what_is_deleted_goes_with_what_the_game_hung_from_it_but_for_what_the_scene_still_has`).
- **What the game cannot take is left out and said** (`Unled`): what would hang from itself as the game has things hung, what is placed under
  something the game hung it away from, and what hangs from a thing that is gone.
- **What is kept from the game changes the scene alone** (`Changed`'s `kept`), and so does undoing that: the game has it already
  (`what_is_kept_from_the_game_changes_the_scene_alone`).
- **A paused game takes a change at once, in a cutscene as well; one that stands still at a mark takes all that is owed as it runs on**
  (`owes_the_game_a_change`, `a_paused_game_takes_a_change_at_once_and_one_held_at_a_mark_as_it_goes_on`), since a script holds the world till then.
  Whoever joined is told by the host as of any change (`what_is_changed_in_a_game_others_joined_is_changed_for_them_too`), and a
  game that joined another takes none, being told what holds. While nothing is changed or held a frame costs a few looks at empty lists,
  however large the scene.
- **An `Overseer` stands between the window and the stage** (`frame_under`, `overseer.rs`): shown the
  events and the stage before each frame, it answers where the world is seen, which events the game
  hears, where to stand, what else to look at besides (`beside`, *Other eyes* in `render.md`), and what to lay over it. Asked what is at a pixel, the next
  frame says which entity and how far ahead, read from the G-buffer, so what is picked is what is
  seen. What the frame's graph did is asked for and answered the same way (`asks_for_an_account`), two frames
  later, and is nothing where nobody asked. `peeks_at` names a picture of that graph to be seen where the world is
  (`render.md`, *Looking inside*).
- **An `Overseer` may have others play beside the stage of the session** (`Guest`, `guest.rs`): a stage of its own that hears, advances, looks and lays out its interface as
  the session's does, seen as a `Glance` with its own world under what the overseer lays over all (`overlays_beneath_it`, `glances`). `Around` lends it the pads, the rumble's wiring and the `Desk`, and
  `plays_another` says that the pointer and the rumble go by it and that the stage of the session is not heard meanwhile. It plays from what the host's stage began with
  (`plays_what_another_does`), and is opened on a thread that is given up and waited for when it is let go (`Arriving`). It is not shown a film over the whole screen, a pointer its game draws, colours
  helped or what is hidden behind what (`Unseen`): the renderer has these for the picture of the frame alone
  (`one_who_joins_plays_beside_the_host_in_its_window_and_leaves_it_to_go_on`).
- **A snapshot of the world is asked for the same way** (`asks_for_a_snapshot`): the likeness a save's picture is made
  from, of that frame's world, handed over as a `Snapshot` by `take_the_snapshot` once it lands. A stage given up, by
  `Session::closes` or by opening another, lets it land first, so one asked in the last frame of a stage is not lost
  (`a_scene_is_edited_and_played_and_edited_again_by_who_oversees_it`).
- **`LAURUS_LOG` says what the command logs** to standard error (`log.rs`), as `warn` or
  `laurus_runtime=debug`; warnings are, without it. A library only ever speaks through `tracing`. What is logged is
  also kept by `Lately` for a crash report (*Crashes*).
