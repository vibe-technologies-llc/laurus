---
paths:
  - "crates/laurus-scene/src/{material,nodes,shared,wears}.rs"
  - "crates/laurus-scene/src/nodes/**"
  - "crates/laurus-runtime/src/{materials,models,portrait,shared_values,workshop}.rs"
  - "crates/laurus-runtime/src/materials/**"
  - "crates/laurus-runtime/src/portrait/**"
  - "crates/laurus-runtime/src/models/**"
  - "crates/laurus-render/src/world/outfits.rs"
  - "crates/laurus-render/src/coded.rs"
  - "crates/laurus-render/src/world/coded.rs"
  - "crates/laurus-render/shaders/{coded,launched,vocabulary}/**"
  - "crates/laurus-vk/src/{code,launch}.rs"
  - "crates/laurus-vk/src/code/**"
  - "crates/laurus-shader/**"
  - "crates/laurus-editor/src/**"
  - "scenes/materials/**"
  - "scenes/shaders/**"
  - "scenes/{dressed,fabrics,polished,skins,wired,worked}.toml"
  - "scenes/puddles/**"
---

# Materials of a project's own

A material is a file of the project, told by its header as a scene is, and what stands in a scene says which one it wears.
The materials a model brings are its own and stay in it (`asset.md`).

## The file

- **`laurus = "material"`, and then what it says** (`MaterialFile`, `laurus-scene`): values and pictures at the top level, under
  no table, by the same `part!` an entity's parts are declared by, so what it refuses, what it says of each field, the groups it is shown
  in and its steps derive from that one declaration (`Material`). It is never on an entity. A field said is kept though it
  says what is usual, since it may stand over another (`a_value_said_is_kept_though_it_is_the_usual_one_and_gone_once_left_unsaid`).
- **Colours are linear and of BT.709**, as every colour a person authors is, and are brought to the space of the colour picture
  as it is dressed. The glow is a colour and absolute nits; neither `nits` nor `kelvin` of the model changes it.
- **A finish picture is cooked over the relief picture beside it** and is rougher from afar where that has lost its bumps
  (`asset.md`), so changing how strongly the relief shows or how rough the material is may cook the finish again, behind the look it has.
- **Eleven pictures, each read by the slot it stands in**: colour with alpha, glow and sheen as colours, the finish with roughness in
  green and metal in blue as glTF has it, relief as a normal map with green up, and occlusion by its red
  (`pictures_of_a_material`). The alpha of the sheen is how rough it is, as glTF has it. How far light seeps is in the colours of its picture and the share in the alpha,
  and how far ahead it goes in the red of another. A coat has two, how much of it there is in red and how rough it is in green of the one and a normal map of its own in the other, and a grain has one, the way it runs in red and green and its strength in blue, all as glTF has them. One read by another role would be brightened as a colour is. Its value multiplies what a
  picture says, so a picture of metal beside `metal = 0` shows none. Colour, glow and sheen of other spaces are each brought into the working one.
- **There is no switch for both sides**: nothing is culled by the way it faces, in 3D or in the plane, so every surface is
  seen from behind.
- **Cloth is told by its sheen**: `sheen`, the colour of the light its fibres send aside, and `sheen_roughness`, from a thin rim to
  one spread over all of it. Black, the usual, is none and costs nothing. Velvet is a dark colour under a bright sheen, linen and
  wool a pale one of about their own colour, and satin a faint, thin one over a low `roughness` with a strong `grain`, since its threads lie side by side. A curtain
  says `lets_through` beside it. A picture of the sheen multiplies the colour, so putting one on in the editor makes a black sheen white, as it
  does with a glow. It is not shown on glass, and `render.md` says how it is lit. `scenes/fabrics.toml` wears one of each.
- **What light goes about in says how much, how far and how straight**: `seeps`, the share of the light it scatters that comes out at another place, `seeps_millimetres`, how
  far red, green and blue get, and `seeps_forward`, how much of the way they keep where they turn. They are measures of a stuff, published for many, and hold whatever the size of the thing: the
  same numbers let light through an ear and not through a head. What comes back is `colour`. Nothing here is a kind of stuff: a name for one is the name of a file. Without a share it costs nothing. It is
  in millimetres in a file, a node and code alike. `render.md` says how it is lit (*Light that seeps*).
  `scenes/skins.toml` wears three: skin on a face, the wax of a candle and marble.
- **Lacquer, varnish and car paint are a coat over what lies beneath**: `coat`, how much of it there is, and `coat_roughness`, which is the coat's alone, so a rough or a brushed base stays as it is under one that
  mirrors sharply. Car paint is a metal that is rather rough under a smooth coat. `coat_relief_picture` is the coat's own relief, and without one it lies level over that of the base.
- **Brushed and hair-lined metal and satin have a grain**: `grain`, how far what is mirrored is drawn out along it, and `grain_turned`, in degrees from the way the pictures run across. `roughness` is how rough it is across the grain. The scratches themselves are a picture's
  to show; a grain is what they do to light from too far to see them. Without a strength neither costs anything. Putting a picture of either on in the editor gives it a strength of one. `render.md` says how both are lit
  (*Coats and grains*). `scenes/polished.toml` wears car paint, lacquered wood, brushed steel and satin.
- **One made after another says only what differs** (`after`, `resolved`): a field no file of the chain says is the usual one. A ring is
  refused by the name it comes back to, and so is a chain of more than `MOST_MADE_AFTER`
  (`a_ring_of_materials_one_too_long_and_one_that_is_not_there_are_told`).
- **Who asks a material for its values asks one place**: `resolved` for what a chain says and `dressed` (`materials.rs`) for what the
  renderer is handed. What a scene names is a file and never a list of values, so a file that says them another way
  is worn as this one is.

## What wears it

- **`model.wears` is one line a wearing** (`Wears`): a file alone is worn by all of the model, `slot: file` by one slot, and `slot:` with
  no file leaves that slot its own. A slot is what the model's file calls a material, or `material 1` by its place (`asset.md`). It is text as `variant` is, so a prefab,
  a style, a script and a cutscene set it
  (`a_model_wears_the_material_a_scene_names_and_the_one_a_script_changes_it_to`).
- **It changes nothing but the look.** What a thing sounds like, how it is solid and how it breaks go on by the model's own material, and the inside a break
  shows is the breaking's.
- **Things that share a mesh go on sharing it whatever they wear** (`models/dressed.rs`): what wears the same lines has one outfit of
  doubles together (`World::puts_on_what_is_lent`, `render.md`), which point at the one row of the table the material's own parcel has. So a hundred things in one
  material cost one row, and a value changed in it is one row written. A slot dressed so no longer shows what a clip turns in the model's own.
- **A mesh is made for what it wears where it was not** (`MadeFor`): one whose own material neither glows nor has holes nor lets light through
  has no tree of glowing triangles and a structure that asks nothing of what a ray meets. The first time a slot of it wears one that does, the
  model is brought again as if it did, on its thread, and until then it lights nothing
  (`what_glows_in_a_worn_material_lights_what_stands_by_as_the_models_own_would`).

## In the editor

- **What is changed in a material is of the document as the scene is** (`document/own_files.rs`): each change is a deed beside the scene's
  own, one a drag, undone and done again with them, worn at once by all that wears it, and written as the scene is saved and before it
  (`a_change_of_a_material_is_one_deed_a_drag_and_is_written_with_the_scene_alone`). So one Save and one Undo hold for a thing and what
  it wears. A document holds only the materials that were opened, by the name the scene has for each. What was not saved
  as the editor stopped is offered again with the scene (`what_was_changed_in_a_material_and_not_saved_is_taken_up_again`).
- **One written elsewhere is taken up a field at a time** beside what was changed here
  (`a_material_written_elsewhere_is_taken_up_beside_what_was_changed_here`), looked for every half second and before a save. One that makes
  no sense any more is said once and never written over (`a_material_that_makes_no_sense_any_more_is_never_written_over`).
- **The inspector shows one in place of what is chosen** (`panels/inspector/material.rs`, `Bench::opens_a_material`), and choosing in the scene
  shows that again. Its rows are drawn from the declaration as a part's are: a value said here is bright and has its reset, one
  from what it is made after or the usual one is dimmed and shown as it comes out
  (`Bench::material_in_whole`). Why a chain does not hold is said above them.
- **A picture that shows nothing without a value brings it in the same deed**: a finish picture brings `metal = 1` where the metal is none, a glow picture
  a brightness (`a_picture_that_waits_for_a_value_is_given_it_in_the_same_deed`).
- **It is seen on a ball or on a model of one's choosing** in a grey room with two soft lamps (`Portraits::of_a_material`,
  `portrait/studio.rs`), traced by the renderer of the scenes, with what is drafted and not saved. It is drawn on the thread the
  models' portraits are, the newest asked for alone, and the one before stays until then (`FittingRoom`). The Files pane shows each
  material as such a ball, as its file is (`a_material_among_the_files_is_a_ball_that_wears_it_and_one_click_opens_it`), drawn again once anything it is made of was
  written. Neither is kept on the disk.
- **One is made** by *New material* of the palette, the Scene menu and the menu of a folder or of the room below the files, in the folder shown or in
  `materials/`; of a picture by the picture's menu, with that as its colour; and after another by that one's
  (`a_material_is_made_plain_of_a_picture_and_after_another`). The file is written as it is made and undo leaves it, as with a prefab.
- **One moved in the Files pane is named where it went** by the scene, by the lines of `wears` and by the materials made after it, as is a picture
  by the materials that name it, in the deed of the move
  (`a_material_moved_among_the_files_is_named_where_it_went_by_all_that_names_it`).
- **What a model wears is a row for all of it and one for each of its slots** (`panels/inspector/wears.rs`), which `Stage::slots_of` tells and what is
  written adds to; a slot that says nothing shows, dimmed, what the rest wears. Beside a material a pen opens it
  (`what_a_thing_wears_is_a_row_a_slot_and_opens_the_material`).

- **One let go over the view is worn by the slot under the pointer, with Shift by all of the model** (`Viewport::would_dress`,
  `a_material_let_go_over_a_thing_is_worn_by_the_slot_beneath_or_with_shift_by_all_of_it`). The slot is asked of the frame at that
  pixel (`Pointed`), while it is carried for the hint, which names the slot and the thing, and once more as it is let go. Over what has no model
  nothing changes and the hint says why (`a_material_let_go_over_what_wears_none_is_refused_and_changes_nothing`). On a row
  of the tree it is worn by all of that entity, since a row has no slots.
- **All that is chosen wears one from a menu**: *Wear a material* of the menu of an entity, in the tree and over the view, whose first entry gives it back its
  own, and *Put it on what is selected* of a material's own menu (`what_is_chosen_wears_a_material_from_its_menu`). Both are reached by
  keys, as the rows of the inspector are (`editor-aloud.md`).
- **One from outside the project is copied in and worn in the one drop**
  (`a_material_from_elsewhere_let_go_over_a_thing_is_copied_into_the_project_and_worn`), and a picture let go over a slot of a material is
  copied and put into it (`a_picture_from_elsewhere_let_go_over_a_slot_of_a_material_is_copied_and_put_into_it`). A material comes alone: what it
  names is looked for in the project by the same names, and is said where it is not there.
- **A material fetched from a library has a file of one beside its slab** (`fetch.md`).

## How it is brought in and followed

- **`Materials` belongs to `Models` and brings each on a thread**, its pictures by their coarsest levels and the rest streamed (`streaming.md`), in a parcel of its own.
  It is let go of when nothing has worn it for half a minute.
- **A change of values loads nothing**: the chain is read again, a few small files, and the row rewritten in the same frame. A
  picture that changed is fetched on the thread with the one that was there still worn. What cuts holes keeps their share in the smaller levels of its
  picture for the threshold it is cut at, in eighths, so dragging that threshold cooks a picture at most eight times.
- **All it is made after and each picture it names are watched** (`scene.md`, *Files written again*). One written again that makes no sense stays as it was.
- **What is missing is said, and the model wears its own** (`a_model_wears_its_own_where_a_material_is_not_there_or_makes_no_sense`); a picture that is
  missing leaves its slot of the material empty and is said by its own name.
- **What is drafted stands before what is on the disk** (`Stage::drafts_a_material`), for whoever edits one before it is saved
  (`a_material_is_worn_as_it_is_written_again_and_as_it_is_drafted`).
- **Every material of a project is cooked ahead and exported with what it names** (`Gathered`), worn in a scene or only by a script, and one a scene names among the
  sources comes too (`a_material_and_its_pictures_are_cooked_ahead_and_carried_by_an_export`).

## A surface worked out by code

A material's file may name a text of Slang instead of saying values, and that text works out the surface where it is met.
`scenes/worked.toml` wears five such texts.

```slang
import laurus;

struct Properties
{
    [Colour(0.05, 0.11, 0.015)] [Hint("What colour the moss is")] float3 moss;
    [Number(0.5, 0.0, 1.0)] float grown;
    [Picture("relief")] Picture bumps;
};

Surface surfaceAt(Place place, Properties my) { … }
```

- **One function over one small vocabulary** (`shaders/vocabulary/laurus.slang`), which is all the text is given: a `Place` (where it is in
  the world and on the thing, `spot` on its pictures, the other sets, tints, which way it faces, `seconds`) gives a `Surface` (colour, metal,
  roughness, reflectance, occlusion, normal, glow, `alpha`, `letsThrough`, `sheen`, `sheenRoughness`, `seeps`,
  `seepsMillimetres`, `seepsForward`, `coat`, `coatRoughness`, `coatNormal`, `grain`, `grainAlong`). The last is a way in the world, and `Place` turns the tangent by degrees for it (`alongTurned`). Colours are linear and of BT.709 and glow is in nits, as all a person authors is. A picture
  of the finish gives roughness in red and metal in green, however it is stored. A change of the vocabulary changes its digest, so
  everything is worked out anew.
- **How wide a pixel or a ray is comes with the spot**, and the code never asks for a derivative of the screen, which a ray has not:
  `Spot` is scaled, turned and moved with its width, `Sides` reads a picture from three sides, and `metresAcross` says how
  wide it is for whoever fades a pattern of its own out before it is finer than a pixel. What is read through them also asks the levels of
  its pictures as any material does (`streaming.md`).
- **Properties are declared in the text and read from the compiler's reflection**: a number within its range, a colour, a switch, or a
  picture and what it holds: a colour, a relief, a finish, one value (`data`) or four of them as they are (`channels`). One of another kind is refused by its name (`PropertyNotHeld`), as are more than `MOST_PROPERTIES`.
- **`code` names the text and `[values]` sets its properties**, by the names the text gives them. Each is kept, inherited by `after`, renamed with its
  picture and merged as any field is. One the code does not declare, or of another kind, is left be and said; a number past its range is held to it. **A value set
  anew is a row written**: nothing is compiled
  (`a_value_set_anew_changes_the_picture_and_compiles_nothing`).
- **`import` and `#include` bring in texts of the project** by the name they lie under, looked for beside the text and then in every folder above it, nearest
  first, with `_` standing for `-` too.
- **It is the same surface wherever it is met** (`render.md`, *Materials of code*): in the G-buffer, in a mirror, along a path, behind glass, by fog and in rasterized light
  (`a_material_in_code_is_the_picture_of_the_plain_one_wherever_it_is_met`).
- **Code cuts holes and lets light through**: `alpha` is 1 as a surface begins, 0 is a hole, and between that share of it is there, by chance and never blended.
  `letsThrough` is the share of what it scatters that comes out behind, as with leaves. The eye, every ray, a shadow by raster, an outline and a line let down go by the same
  holes (`a_surface_cut_by_its_code_is_the_picture_of_the_one_cut_by_its_texture_wherever_it_is_met`,
  `a_line_let_down_and_the_line_drawn_around_a_thing_go_by_the_holes_its_code_cuts`). A mesh is made anew for code that begins to cut
  (`what_is_written_to_have_a_hole_has_it_in_a_mirror_too_and_closes_once_it_is_not`).
- **Whether code cuts is read from its text** (`what_is_heeded_of`): one that names a field `.alpha` anywhere does, one that names `.seconds` beside it cuts otherwise as time
  goes, one that names `.letsThrough` lets light through, one that names `.sheen` has a sheen, one that names `.seeps` lets light seep, one that names `.coat` or `.grain` has one, and any other is compiled as if there were no such fields
  (`only_code_that_speaks_of_them_cuts_lets_light_through_seep_or_has_a_sheen_a_coat_or_a_grain`). A property called `alpha` is taken for it too, which costs time and changes no picture. A node
  `surface` says any of them only where its socket is wired or set (`a_surface_says_its_holes_and_what_goes_through_it_only_where_it_has_any`,
  `a_surface_says_its_sheen_only_where_it_has_one`,
  `a_surface_says_how_light_seeps_only_where_some_does`, `a_surface_says_its_coat_and_its_grain_only_where_it_has_them`). The sheen code gives is the one a file says, and so is what seeps
  (`a_sheen_given_by_code_is_the_one_a_material_says`, `what_code_lets_light_seep_through_is_what_a_material_says_of_it`,
  `a_coat_and_a_grain_given_by_code_are_those_a_material_says`).
- **What code does not do is refused with a word**: beside `code`, a file that says `alpha`, `transmission` or `lets_through` shows that it does not work and
  says which field it was (`NotByCode`): the first and the last are the code's to say, and it is never glass. What it makes glow is found by light that happens on it and never aimed at,
  so a small bright one is grainy; a lamp or a plain material is meant there. It moves no corner. Everything
  else the file says is not heeded.

### How it is compiled and kept

- **`slangc` is a program the person has, run and never linked** (`Workshop`, `workshop.rs`, over `worked_out` of `laurus-shader`). It takes about a
  quarter of a second a text, on the thread that brings the material, and no more than `AT_ONCE` run together. What a frame draws with does not wait for it.
- **What it made is kept in the library by a digest of the texts**, the one named and all it brings in, seen from that one, so a folder moved whole is not compiled again
  (`a_folder_moved_whole_is_the_same_sources_and_a_text_changed_or_renamed_is_not`). Beside it stand the digest of the vocabulary and the
  version of the compiler: where either differs and a compiler is there it is worked out anew, and where none is, what was cooked goes on
  (`what_was_cooked_with_another_vocabulary_or_compiler_is_worked_out_anew_where_one_is_there`,
  `without_a_compiler_what_was_cooked_goes_on_and_what_was_not_says_how_to_get_one`). A cooked file that is broken is worked out anew
  (`what_was_cooked_and_is_broken_is_worked_out_anew`).
- **The texts are followed as they are written** (`scene.md`, *Files written again*). **The last that compiled stays in the picture** while the new one is compiled, joined, or wrong
  (`code_is_worn_followed_as_it_is_written_and_kept_where_it_no_longer_compiles`). One that never compiled is seen as a plain raspberry surface
  (`LOOK_WHERE_CODE_DOES_NOT_WORK`,
  `code_that_never_compiled_or_is_told_to_be_cut_shows_that_it_does_not_work_and_is_said`), so that nobody takes it for a choice, and so is a new
  one for the moment its pipelines are still being made.
- **Cooked ahead, exported and packed**: `laurus cook` and an export work it out, and what is exported carries what was cooked, so a game asks for no
  compiler on a player's machine (`code_is_cooked_ahead_and_played_out_of_an_export_that_asks_for_no_compiler`). A pack is looked through for
  what it carries cooked before our own library is.

### What is guarded and what is not

A text of Slang in a project somebody else made is code that runs on the person's card, compiled by a program that runs as the person. Whoever would not run its
scripts should not open it either.

- **A compile cannot go on or grow without end**: it is stopped after ten seconds, heard for 256 KB and 64 messages, and on Linux held to 4 GB of memory and
  16 MB a file (`desk.rs`). A text is at most a megabyte and brings in at most 64 files.
- **It reads nothing outside the project.** Only the texts that were gathered are laid in a fresh folder, where the compiler runs. A text is read as the compiler reads it, lines
  spliced within a word and raw strings included, so what names a file outside is refused before anything runs
  (`nothing_outside_the_project_is_brought_in`, `a_text_is_read_as_the_compiler_reads_it_so_nothing_is_brought_in_unseen`), and so is a name that only a
  macro would spell. What the compiler then says it read is held to that folder (`ReadsWhatIsElsewhere`).
- **What it compiled to is distrusted, cooked files most of all** (`laurus-vk`, `code.rs`): it is held word by word to an
  allowed list of instructions, and has no buffer, picture or variable of its own that outlives the call, no recursion, no numbers but of 32 bits, and
  a length written out under a cap (`Refused`). So it reaches the values of its material, the pictures those name, and what is said of the
  place it is met at, by asking us, and each of those asks is checked again where it is answered. It reads no other memory of the card and writes none.
- **The compiler itself is not shut in.** It runs with all the person may do, so a text that turned a flaw of `slangc` against it would have that too. A game that
  was exported is handed no compiler, whatever is installed (`Workshop::with`, `Roots::are_packed`), so whoever plays one meets only what the check took.
- **A loop that never ends is left.** What one call may go through is a budget (`MOST_A_CALL_GOES_THROUGH`), which every loop that is not seen to end pays from at
  each turn, those of its functions with it. Where it is spent the call gives nothing and the thing shows the plain raspberry surface there, pixel by pixel, so the
  card always comes back (`code_that_has_no_end_is_left_and_seen_as_a_material_whose_code_does_not_work`). 256 layers of relief with two more looks each take
  half of it (`code_that_looks_through_many_layers_is_done_before_it_is_left`). A loop counted by a whole number from one constant to another, or to the lesser of one and
  something, is seen to end and is left as it was written. Code whose one pass is over the budget is refused (`WeighsTooMuch`).
- **Slow code is slow.** The budget keeps the card from being lost and not the frame on time: code that spends all of it on all of a screen takes up to half a
  second a frame (`render.md`, *Materials of code*).
- **An index past the end of an array of its own** is the card's to answer: what it reads there means nothing.

### Written in the editor

- **What the code declares is rows of the inspector** (`coding.rs`, `panels/inspector/coded.rs`) in place of those it does not heed, each by its kind and range
  with its hint, set and undone as any field is (`what_code_declares_is_rows_of_the_inspector_and_is_set_as_values_of_the_material`). Values no property takes stand
  below them and can be taken away. What is wrong is said above, with the rows of the last that compiled kept
  (`code_that_no_longer_compiles_says_why_beside_the_material_and_keeps_its_rows`).
- **A material is given code by the plus in its empty Code row** (`WRITES_ITS_CODE`): a text beside it that begins as the material was, with its values and
  pictures as properties (`a_material_is_worked_out_by_code_that_begins_as_the_material_was`). A pen opens one that is there. One made of nodes is taken over
  as Slang there instead (*A surface made of nodes*).
- **It is written in the pane the scripts are** (`editor.md`, *The Scripts pane*), checked as it is typed and worn once it is saved. What the compiler says stands on its
  line, and among the messages (`what_the_compiler_says_stands_beside_the_text_as_it_is_typed_and_goes_once_mended`).
- **A text that works out no surface, and is there for others to import, is checked through one that imports it**
  (`text_that_others_import_is_checked_through_what_imports_it`); where none does, nothing is said of it.
- **One moved in the Files pane is named where it went by the materials** (`code_moved_among_the_files_is_named_where_it_went_by_its_material`), and not by the texts that import it:
  the compiler then says what is not there.

## A surface made of nodes

A material may be made of nodes joined by wires on a canvas, and what they come to is a text of Slang as one a person writes: what is said above of
code, its cost and what it cannot do holds for it. `scenes/wired.toml` wears two such materials, and one made after another.

```toml
laurus = "material"
version = 1

[nodes.paint]
is = "colour"
lies = [-496.0, 0.0]
usual = [0.03, 0.09, 0.16]
hint = "What it is painted with"

[nodes.end]
is = "end"
colour = "paint"
roughness = 0.4
```

### What the file says

- **The nodes stand in the material's own file, under `[nodes]`** (`Nodes`, `laurus-scene`), a table a node by its name: what it `is`, where it `lies` on the
  canvas, its settings, and what each socket takes. A text there is a wire, `node` or `node.output` past the first of those it gives
  (`a_wire_names_what_it_comes_out_of_only_past_the_first`), and a number or a list is the socket's own value. So wires are read in a diff where they end, a file says only what is not
  usual, and one written by hand without places is laid out by what reads what (`nodes_that_say_no_place_are_laid_before_what_reads_them_and_beside_nothing`).
- **The Slang is derived and never stored.** `Nodes::told` writes the same text for the same graph, a line a node called as the node is
  (`the_same_graph_gives_the_same_text_with_a_line_a_node_called_as_it_is`). It is cooked, kept, exported and packed as any text is.
- **A number changed is a value and no compile.** What is worn (`As::Worn`) reads each number of the graph from the row of the material, so that dragging one
  is a row written, and only another wire, sort or choice is another text
  (`a_number_changed_is_a_value_changed_and_no_other_text_and_a_wire_changed_is_another`,
  `a_number_of_a_node_changes_the_picture_at_once_and_a_wire_once_it_is_compiled`). Past `MOST_WORDS_HELD` numbers stand in the text and are compiled
  (`a_graph_of_more_numbers_than_can_be_held_is_worn_all_the_same`). What is read (`As::Read`) says them where they are, for a person, and is the same picture
  (`a_graph_told_as_slang_to_be_read_is_the_same_picture`).
- **A number, a colour, a switch and a picture are properties**, by their names, with their hint and range. One that says `offered = false` is the graph's own business: no row, and no `[values]` reaches it
  (`a_picture_that_is_not_offered_is_no_property_anyone_can_name`). A material made after another sets what it offers and copies nothing of the graph
  (`a_material_made_after_one_of_nodes_sets_what_it_offers_and_nothing_else_of_it`). Such a row set on the material of the nodes itself changes the
  node, so one number is never said in two places (`what_a_node_offers_is_a_row_of_the_material_and_changes_the_node`).
- **In a chain the nearest file with code or nodes counts, and in one file `code` stands before the nodes**, which are then kept aside
  (`code_said_in_the_same_file_counts_and_the_nodes_are_kept_aside`).
- **A file changed elsewhere is taken up a node at a time**, as fields are (`a_node_changed_elsewhere_is_taken_beside_one_changed_here`).

### What joins what

- **A wire carries one kind** (`Carries`): a number, two, three, a colour, a switch, a picture, a spot on pictures, three sides, or a surface. A socket takes its own and what
  widens without a guess: a number into two, three or a colour, two into three, three and a colour into each other, a switch into a number, a spot into two or three. Nothing is narrowed: a part of
  something is taken by `apart`. A node of sums is `of` one kind, and a wider wire widens it in the same deed
  (`a_wire_that_would_lead_back_or_does_not_fit_is_not_made_and_one_that_widens_its_node_does`).
- **A socket with no wire has its own value, or the usual one it says**: the spot of the thing, its place, its normal, or a number.
- **What is wrong is a `Fault` at its node**: a ring, a node that is not there, a wire that does not fit, no end or two, a group that takes what it does not
  (`a_ring_a_missing_node_and_a_wrong_wire_are_told_at_their_node_and_make_no_text`). The editor makes none of them, saying why (`NotDone`); a file may. Then there is no text, and
  the last that compiled is worn on, or raspberry
  (`nodes_that_never_worked_are_seen_as_code_that_does_not_and_say_where_they_are_wrong`).
- **What the compiler says is told at the node its line comes from** (`Told::node_at`, `a_line_of_the_text_is_known_by_the_node_it_comes_from`), which is almost always a node of
  Slang: the others are ours.
- **A graph is capped**: `MOST_NODES`, groups `DEEPEST_GROUP` deep, `MOST_ONE_AFTER_ANOTHER` in a row. Any text at all is refused or read and written as the same
  (`a_material_of_any_nodes_is_read_and_written_as_the_same_and_told_whole_or_refused`).

### Which nodes there are

- **They are the table in `nodes/sorts.rs`** (`Sort`), which effects share (`effects.md`): `Making` says which of them a file is made of, and a material refuses
  those of an effect at their node. Each says what it takes and gives, its settings and a hint, and the editor, the text and `describe_parts` (`mcp.md`) all read it there. They come to calls of the vocabulary,
  so what fades with the width of a pixel does so in one place and what a person reads as Slang is short.
- **Each is told by its arithmetic a second time in Rust** (`nodes/by_hand.rs`), which draws the small pictures on the canvas, and
  `every_node_draws_what_its_arithmetic_says_by_hand` holds the card to it. A new sort is given both, and an example in `panels/nodes/examples.toml`.
- **A node may be written in Slang** (`code`), a body with what it takes and gives named. That is the one way Slang comes onto the canvas: a text is never turned back into nodes. Such a one
  has no small picture, since only the card knows it.
- **A group is a node with a graph of its own**, told as a function, which takes and gives by its `takes` and `gives`
  (`nodes_grouped_look_as_before_and_ungrouped_are_as_before`). It is of its material: copied into another it is a copy.
- **`relief` asks its height three times**, one step across the screen each way, so what is wired to its height is told as a function and costs three times what it does; the step is
  that of the pixel, and it shades alike in a mirror and in the G-buffer.

### On the canvas

- **The Nodes pane (`panels/nodes.rs`) shows the material the inspector has**, or an effect opened there (`effects.md`), a tab beside the view when it is first asked for: by *Open its nodes* or *Make it of nodes* there, *Open its nodes* of the
  file's menu, or *Make a material of nodes* of the menu of a folder. It is in no layout until then, and
  while it stands before the view nothing of the world shows between the panes (`nothing_of_the_world_shows_between_the_panes_while_a_tab_is_before_the_view`). One made of values becomes nodes that give what it said
  (`a_plain_material_is_made_of_nodes_that_give_what_it_said`).
- **Every edit is one deed of the document** through `noding.rs`, a drag one, undone with the scene's
  (`a_node_is_made_joined_moved_cut_and_deleted_with_the_pointer_and_each_is_undone`), and shown at once on the ball and on all that wears it.
- **A node is added by searching for it**, by the plus, a double click, `A` or Space, or a wire let go over nothing, which offers only what fits and joins it. Places are snapped to a grid but with
  Control, a small map stands in a corner where there is room, and each node wears a small picture of what it gives there, worked out by hand on a thread
  (`panels/nodes/pictured.rs`). The stops of a `ramp` and a `curve` are dragged on a strip beside (`panels/nodes/stops.rs`, `effects.md`).
- **Below stand how long it took to compile, how many nodes, and what is wrong**, each fault a way to its node, which is ringed.
- **A picture let go over the canvas, or pasted there, is a node**: from the Files pane, from outside, or from the clipboard, copied into the project where it is not of it
  (`a_picture_dropped_or_pasted_becomes_a_node_with_what_it_holds_guessed`). What it holds is guessed by the words of its name, and of a pasted one by its texels, said in a note
  and changed beside it.
- **What is copied is text** (`Copied`), the nodes as a file has them, so they go to another material, a chat or an editor of texts and back
  (`what_is_copied_among_nodes_is_pasted_among_those_of_another_material`).

### Going on in Slang

- **It is read as Slang at any time and that changes nothing** (*See it as Slang*).
- **Taking it over is one deed, asked for once with what it does**: the text as it is read is written beside the material as a `.slang` of its own, and the material names it. The nodes stay in
  the file, kept aside and said so on the canvas, and undo or *Go back to the nodes* wears them again
  (`a_material_is_read_as_slang_taken_over_undone_and_taken_back_to_its_nodes`). The text file stays, as every file made does.

## Values every material can read

How hard it rains and whose colours a yard flies are said once for a project, in a file of its own, and any material of code or of nodes reads
them. `scenes/puddles` turns paving of nodes, a wall and painted things wet by one of them.

```toml
laurus = "values"
version = 1

[values.rain]
is = "number"
least = 0.0
most = 1.0
usual = 0.25
hint = "How much rain has fallen"
```

- **`values = "values.toml"` in `project.toml` names the file** (`SharedFile`, `laurus-scene`), one a project, which begins without. A value is a `number`, a
  `colour` or a `switch`, with what is usual, a range and a hint, at most `MOST_SHARED` of them.
- **Code reads one as a property that says its name**, `[Shared("rain")] float rain;`, a `float3` a colour and a `bool` a switch, and a node as the sort `shared`,
  which `reads` a name `of` a kind. It is no property of the material: no row, no `[values]` and no `after` sets it
  (`a_shared_value_is_laid_as_it_is_now_past_any_range_and_a_material_sets_none_of_it`).
- **It lies in the row of each material that reads it**, a word among its own, and the names are known only as it is laid there. So the card
  reads nothing more than of a property, a value changed is a word written in each of those rows (`World::rewords`) and nothing is compiled
  (`one_value_changes_every_material_that_reads_it_at_once_and_compiles_nothing`). A block that every shader read would have been one write for all and a
  buffer bound in every pass for the projects that share none.
- **What compiled is kept with the names and kinds it reads**, held against what is shared as it is brought in. One that is gone or of another kind is told at its
  line, or at its node, and the last that compiled goes on with the value it had
  (`a_value_gone_or_of_another_kind_is_told_where_it_is_read_and_what_compiled_is_worn_on`).
- **A pack brings its own, which go by its name**, `forest/rain`, so that no two clash. What lies in the pack says `rain` and means its own (`as_shared_in`), and
  a project that would lead it sets `forest/rain` (`what_a_pack_brings_goes_by_its_name_and_is_meant_by_what_lies_in_it`,
  `a_pack_brings_values_of_its_own_and_an_export_holds_them_all`).

### Set by a game

- **The project says what a value is, and a game sets it by a part**, `sets` on any entity (`Sets`, `shared_values.rs`): a value by its name and what it is while that part is there. It is held
  within its range, the first by its id wins where several set one, and once it is gone the project's own is back
  (`a_value_is_as_the_project_has_it_until_something_sets_it_and_again_once_that_is_gone`). Being a part, it is kept by a save
  (`a_value_set_goes_on_in_a_save_and_is_never_written_into_the_project`), told to who joined
  (`who_joined_is_told_the_values_a_host_sets_and_keeps_to_its_own_where_it_sets_none`) and led by a lane
  (`a_lane_leads_a_value_to_the_same_at_every_frame_rate`) with nothing of its own for any of it, and no game writes the project's file.
- **`set_shared_value("rain", 0.8)` finds the entity that sets it or makes one**, whose id is told by the value's name, since what has no id is told to nobody.
  `shared_value("rain")` is what it is now.
- **A change does to what is remembered of the light what a changed lamp does.** A value that changes no light says `lights = false` in the file, as
  one that turns a pattern no brighter; then nothing is forgotten, and only a still picture that settles begins again. It is for whoever wrote it to
  know: said wrongly, light trails behind.
- **It costs the processor a little and the card nothing**: 64 materials told another value every frame add 0.7 ms to a frame in a debug build, a row written each, and a project that shares none, or
  whose values stand still, pays nothing.

### In the editor

- **The values are rows of the inspector** in place of what is chosen (`panels/inspector/shared.rs`), opened by *Shared values* of the Scene menu and the palette, by the file among the files, and from a node that reads one.
  There a value is added, set, given its range, hint and kind, renamed and removed, by the pointer or by keys
  (`the_values_a_project_shares_are_begun_listed_changed_renamed_and_removed_without_a_pointer`). A project with none gets its file there, listed in the same step.
- **They are of the document as a material is** (`document/own_files.rs`): deeds beside the scene's, one a drag, seen at once on all that reads them.
- **A node that is joined to a socket reads the first value that fits it**, and which is a menu beside it
  (`a_node_reads_the_value_that_fits_where_it_is_joined_and_the_one_chosen_after`). In the Scripts pane the names are offered within the quotes of `Shared("`
  (`within_the_quotes_of_a_shared_name_the_values_of_the_project_are_offered`), and code open there is checked again as they change
  (`a_shared_value_is_no_row_of_a_material_and_a_name_no_longer_shared_is_told_at_its_line`).
- **A name changed is not followed** into what reads it: each says at its line or node that it is gone.
- **What a ball and a small picture show is the value as the project has it**, since no game is played there.
