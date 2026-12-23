---
paths:
  - "crates/laurus-scene/src/{material,wears}.rs"
  - "crates/laurus-runtime/src/{materials,models,portrait}.rs"
  - "crates/laurus-runtime/src/portrait/**"
  - "crates/laurus-runtime/src/models/**"
  - "crates/laurus-render/src/world/outfits.rs"
  - "crates/laurus-editor/src/**"
  - "scenes/materials/**"
  - "scenes/dressed.toml"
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
- **Five pictures, each read by the slot it stands in**: colour with alpha and glow as colours, the finish with roughness in
  green and metal in blue as glTF has it, relief as a normal map with green up, and occlusion by its red
  (`pictures_of_a_material`). One read by another role would be brightened as a colour is. Its value multiplies what a
  picture says, so a picture of metal beside `metal = 0` shows none. Colour and glow of two spaces are both brought into the working one.
- **There is no switch for both sides**: nothing is culled by the way it faces, in 3D or in the plane, so every surface is
  seen from behind. Cloth and sheen are no fields, since nothing shades them.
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

- **What is changed in a material is of the document as the scene is** (`document/materials.rs`): each change is a deed beside the scene's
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
