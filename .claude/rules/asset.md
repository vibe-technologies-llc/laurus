---
paths:
  - "crates/laurus-asset/**"
  - "crates/laurus-core/**"
---

# Assets

`laurus-asset` turns what other programs wrote into what the renderer can load, and keeps the
result. It knows nothing of the GPU: what the two share is vocabulary in `laurus-core`.

## What is shared with the renderer

- **A `Corner` is twenty bytes** (`BYTES_OF_A_CORNER`): the position in three signed sixteen-bit
  steps on its mesh's `Grid`, a cube so one scale undoes all three; the tangent as an angle about
  the normal with its handedness in the sign; the normal folded onto an octahedron; and the
  texture coordinates whole. A shader unpacks the same bytes, so packing lives in one place
  (`a_corner_comes_back_within_a_step_of_where_it_was`).
- **A `Hold` is sixteen bytes a corner** (`BYTES_OF_A_HOLD`): four joints of the mesh's skin and
  the share each has in it, which add up to one. glTF may name more; the strongest four are kept.
- **What a morph does to a corner is a `Shift` of twelve bytes** (`morph.rs`): how far it goes in three steps of sixteen
  bits, and in twelve bits each how its normal leans on three axes and how its tangent turns about the leaning normal
  from where the resting one falls in its plane. A `Morph` keeps the shifts of the corners it does move and their
  numbers, in order, with the farthest and the most it leans as the scale of its steps. `Shift::moves` is what the
  shader does, on the processor.
- **What few corners have stands beside them** (`Besides`, `beside.rs`), in a stream of its own that a mesh without it
  does not carry: a colour of four channels of sixteen bits, then up to `MOST_SETS_BESIDE` further pairs of coordinates,
  corner by corner. `Beside` says in one word which of these there are. `Sets` is a material's, and says which pair each
  of its textures but the colour is read by; zero is the corner's own.
- **A `Coding` is how texels are stored**, block compressed or not, and says how many bytes a
  level takes and how levels halve.

## Import

- **Every reader hands on the same thing**: glTF's document (`gltf/document.rs`) and the `Data` its accessors and images are read
  from. `made` (`gltf/made.rs`) turns that into a `Model`, and everything after it, tangents, clusters, rigs, breaking, knows
  of no file. `brought.rs` chooses the reader and asks it, as a `Sourced`, for two things: the `parts` a model is named by, which
  are read without cooking anything, and the model itself where the library has none.
- **glTF is read by a reader of our own** over `serde_json` (`gltf.rs`), text or binary. The
  published crate does not read quantised attributes or what extensions carry without going
  around it. Read beyond the core: punctual lights, emissive strength, specular and gloss, specular (both factors and
  both textures), sheen (the same), clear coat (its three textures), anisotropy, transmission, index of refraction, volume, diffuse transmission (its share alone: its own colour is not
  read), what scatters in a volume, unlit, texture transforms, instances, quantised meshes, meshopt's and Draco's compression and textures in DDS, KTX2 and WebP, in that order where a texture has several, each
  before the picture that stands in for it. A document that requires anything else is `NeedsExtension`, never half read.
- **A link stays inside the folder of its document** (`a_link_stays_inside_its_folder`), counts and
  offsets are checked before they are used, and nodes are walked with a list and a mark, so a
  tangle is `TangledNodes` and no depth overflows.
- **A position that is no number refuses the mesh; a normal, tangent or coordinate that is none is
  put right.** Bistro carries such tangents
  (`a_normal_or_a_coordinate_that_is_no_number_spoils_nothing_but_a_place_does`).
- **A factor, or an angle of a lamp, too large for a 32-bit float refuses the document** (`NotFinite`): JSON may hold
  `1e39`, and nothing that is not finite leaves a loader
  (`a_number_too_large_to_hold_is_refused_wherever_the_document_gives_it`).
- **A mesh is one primitive with one material**, and a `Placing` puts it in the world, so a node
  that shares a mesh shares its corners and its structure. Every mesh is tidied as it is cooked (below).
- **An instance a node asks for is a placing of its own** (`EXT_mesh_gpu_instancing`, `instanced.rs`), within the node,
  so a thousand stones are one mesh placed a thousand times. Its place, turn and size are read where the document gives
  them and are as nothing where it does not; attributes of other lengths are `UnevenInstances`, and what instances
  would place past a million in one document is `TooManyInstances`, counted before anything is read. In a model that moves
  each instance is an unnamed joint under its node's, so it goes with it; what a skin holds is placed once, as its node's
  place is nothing to it.
- **A material is cut only where something can be let through**: one that says it is cut, whose picture and colour
  are nowhere below where it cuts, is solid, and rays skip the test for it
  (`a_material_is_cut_only_where_its_picture_or_its_colour_lets_something_through`). `least_alpha` reads it from the
  blocks' end points, which bound what is in them, so it never claims too much.
- **What a material is made of is guessed for the ear alone** (`Stuff`, `Material::made_of`, `sound.md`): glass where it transmits light or is
  faint all over with no picture, else what it is `said_to_be`, else metal by its factors, else stone. `said_to_be` is settled as the model
  is cooked, from what is not kept after: a whole plain word of the material's name (`Stuff::named_in`, wood or cloth and a few words
  for them, none where two disagree), or metal where the mean of the metalness picture (`Texture::metalness`) times its factor is half or
  more (`what_a_material_is_made_of_is_guessed_from_what_it_says_and_is_stone_where_it_says_nothing`,
  `a_name_says_wood_or_cloth_only_by_a_plain_word_of_it`).
- **How a texture is laid is settled as it is cooked, never in a frame** (`laying.rs`). Each set of coordinates a
  material's textures name, moved, turned and scaled as each asks, is a `Laying`, and equal ones are one. The colour's is
  the corner's own `at`, so whatever cuts by alpha reads one place; each other is a further pair beside the corners,
  dropped again where a mesh's are all the same as its own
  (`a_second_set_of_coordinates_is_kept_for_what_reads_it_and_folded_into_the_first_where_it_may_be`). A transform given
  to every texture of a material therefore costs nothing, as does a set only the occlusion of a glTF
  reads, which no one does: light is traced. The tangents are made along the coordinates the relief is read by. A transform turns coordinates
  anticlockwise as the picture is seen, right becoming `cos·u + sin·v`: the extension's words, its example and Khronos's
  sample say so, and the GLSL beside them the other way round.
- **The colours of corners multiply the material's**, in the same primaries, and are dropped where all are white, as in
  Intel's Sponza; the alpha of a solid material is none
  (`colours_that_are_white_or_only_let_through_what_is_whole_are_kept_nowhere`). The least alpha among them counts towards
  whether a material is cut at all.
- **A sparse accessor is mended as it is read** (`Data::mended`): onto its view, or onto zeros without one, which may then
  ask for `MOST_OUT_OF_A_BYTE` times the bytes the document holds at most, for nothing else bounds it. An element it has not is
  `NoSuchElement`.
- **Meshopt's compression is undone by a decoder of our own** (`squeezed.rs`), both versions of its attributes, its
  triangles and sequences and its four filters, for the extension of either name. Every compressed view is unpacked before
  anything is read, so the rest of the reader knows nothing of it; one that claims more than `MOST_OUT_OF_A_BYTE` times
  its size, or views that together claim more than that of all the document holds, ends early or late, or says what the specification calls invalid is `DamagedView`. No crate was worth taking:
  the one in pure Rust is all of meshoptimizer, and agrees with ours on every stream of its encoders, but that a filter
  may round half a step the other way.
- **Draco's compression is undone by `draco-core`** (`folded.rs`), one thread to a mesh and the meshes side by side.
  Each folded mesh is unfolded before anything is read, and its columns stand in for the accessors that name them, so
  the rest of the reader knows nothing of it; its triangles are a list whatever mode the primitive says. The accessors
  are what the file promises: a mesh that unfolds into more is `DamagedMesh`, and all of them together may promise
  `ANY_MESH_MAY_HOLD_BYTES` or `MOST_OUT_OF_A_BYTE` times the document's bytes, whichever is more.
  An accessor that two of them would fill otherwise is `UnfoldedTwice`.
- **What asks for no light is matt and reflects nothing** (`KHR_materials_unlit`). Its colour is no brightness a world in
  nits could give it, and what is written so is mostly scans and drawings, which are to stand in the scene's light.
- **A sheen is kept only where it gives something** (`Material::sheen`, `KHR_materials_sheen`): most materials have none, so a
  model stores a list of those that do beside its materials (`model/sheens.rs`) and a model stored before there were any is
  stepped up to an empty one (`with_no_sheen`,
  `a_model_stored_before_any_had_a_sheen_is_stepped_up_and_has_none`). Its two textures are read each by the set of coordinates
  it names, colour by its three colours and roughness by its alpha, as often out of one picture
  (`the_sheen_of_cloth_is_read_with_both_its_textures_and_the_sets_they_are_laid_by`).
- **What scatters in a volume is told as light that seeps** (`Material::seeps`, `KHR_materials_volume_scatter`, `gltf/seeping.rs`,
  `what_scatters_in_a_filled_material_seeps_by_how_far_its_light_gets_and_what_it_gives_back`): the share is the one glTF says goes
  through, with the alpha of its texture; how far it gets in each colour comes of the volume's attenuation, of what of it is lost at a turn by the colour
  many of them come to, and of how far ahead it scatters. What it gives back is the material's own colour, mixed with that of the scattering by the share where no texture
  says one: that colour's own texture is not read, nor the colour of diffuse transmission. Without a thickness or a distance
  there is nothing to work it out of, and light goes through as before. It is stored in a list beside the materials as a sheen is
  (`model/seepings.rs`, `with_nothing_that_seeps`,
  `a_model_stored_before_light_seeped_in_any_is_stepped_up_and_it_seeps_in_none`), and the inside a model breaks open to
  lets light seep as its outside does, without the texture.
- **A clear coat and a grain are kept where they are asked for at all** (`Material::coat` of `KHR_materials_clearcoat`, `Material::grain` of
  `KHR_materials_anisotropy`; `a_clear_coat_is_read_with_its_three_textures_and_the_sets_they_are_laid_by`,
  `a_highlight_drawn_out_is_read_with_its_turn_and_the_picture_of_its_ways`), both in one list beside the materials (`model/polishes.rs`,
  `with_nothing_polished`, `a_model_stored_before_any_had_a_coat_or_a_grain_is_stepped_up_and_has_neither`). Their pictures hold numbers and no colours and are read by three
  channels, so they are cooked by a role of their own, `Role::Data`: four plain channels, halved to their middle
  (`numbers_kept_in_a_picture_halve_to_their_middle_and_colours_to_their_light`). A mesh whose material has no relief gets its tangents by
  the coordinates the grain's picture is read by, or the coat's relief (`reads_relief_by`); one with no coordinates at all has no tangent and shows no grain. What a coat or a
  grain would do to the inside of what breaks is left out: a fresh face is neither lacquered nor brushed.
- **An index past the most the renderer bends light by reflects by its colour** (`reflects_of`): converters write 1000,
  or 0 for one without end, to let the specular colour alone say what is reflected.
- **Factors stay in the primaries they were written in** (BT.709 for glTF, which says to ignore
  what an image claims); the shader multiplies factor by texel first and converts the product
  once (`color.md`).

- **What moves in a model is its `Rig`**: joints, each under one that comes before it; skins, which
  name joints and what brings a corner into each; and clips of tracks. Every node of a document with
  a skin, a clip or a morph is a joint, so anything in it can be gripped by name; a model with none has an
  empty rig. A
  placing `Follows` nothing, a joint or a skin, and a lamp may have a joint of its own.
- **`Rig::stands` blends by share**: what several clips give a joint is weighed against each other
  and what is left of one is the rest it was written in, so a clip fades in from rest and a joint no
  clip moves stays there. `bends` is what a skin does to its corners from that.
- **A clip without a name is `clip 1`, `clip 2`**, and one whose times run backwards or whose keys
  are fewer than its times refuses the model (`UnevenClip`).
- **A skinned placing's own `rows` are its first joint's at rest**, which is what a solid model is
  made from; what is drawn is placed by the pose alone, as glTF asks.

- **A mesh's morphs are glTF's targets** (`Mesh::morphs`), the same number of them on every primitive (`UnevenMesh`
  else) with those that move nothing left empty, and none at all on a primitive none of them moves, which stays a still
  mesh with a hierarchy. Their deltas may be sparse, normalized or both, as any accessor's. A primitive without normals
  or without tangents it needs is given each shape's own (`Moves::with_flat_normals`, `Moves::with_tangents`), as it is
  given those at rest; one whose target says nothing of normals keeps those it has. Corners are one only where every morph
  moves both alike, and a triangle flat at rest is kept if a morph opens it.
- **A morph's name and weight are the rig's** (`Rig::morphs`, a `Morphing` each), a run of them for every node that has
  the mesh, which its `Placing::morphs` names the first of: names from the mesh's `targetNames`, else `morph 1`,
  `morph 2`; resting weights from the node, else the mesh. Every node of a document with morphs is a joint, as
  with clips. `Morphing::joint` is the joint that goes with it, for a layer that moves only a branch: its node's, or the one
  that pulls most of what it moves if a skin holds the mesh.
- **A clip's weights are its `weighings`**, one a morph, split from glTF's keys of all of them at once, with keys that say
  nothing new dropped, so a face of a hundred shapes keeps the few its clip moves. `Rig::weights_under` blends them as
  joints are, by share, layer and branch, and what a clip borrowed from another model weighs goes by the morphs' names.
- **Plain shapes are made as glTF** (`Plain::as_glb`), a metre apart in their grid, and written into a
  new project as files like any other, so there is one way a model comes in and a person can replace
  them. Some of them move: `Plain::Reed`, four joints and the clips `sway` and `bow`, and `Plain::Figure`, a person of
  1.8 metres who faces +Z and rests with arms held out, with `stand`, `walk` and `turn`. The last two of these carry `hips`: 0.9
  metres a round and a quarter to the left, without a foot sliding. The rest (`figure/nimble.rs`) stay in place, as who is
  moved by a `walker` wants them: `jog`, `run`, `sprint` and `creep` at 2.5, 6.5, 9.6 and 1.9 metres a second, `leap`,
  `fall`, `slide`, `vault`, `hang`, `pull up`, `wall at the left`, `wall at the right` and `cheer`, and for a ladder (`figure/climbing.rs`) `climb up`, `climb down` and
  `climb still`. `Plain::Runner` is the same
  figure dressed, by a picture of its cloths, and `Plain::Rover` the figure with a minute and a half of clips that go over
  the ground, for a repertoire (`motion.md`): walks and jogs straight and round, and from each to another, to a halt, to the
  sides and about. Its feet are planned as steps on the ground, so none slides
  (`a_figure_that_roams_sets_off_turns_and_halts_without_a_foot_sliding_or_a_joint_jumping`).
  `Plain::Face` is a head on a neck with ten morphs, `smile`, `frown`, `gape`, `blink` and `puff`, which the clip `moods`
  weighs and `nod` does not, and `aa`, `ih`, `ou`, `ee` and `oh` for a voice (`lips.md`). Each is written as the corners it moves alone.
  `Plain::Flag` and `Plain::Cape` are sheets to hang (`cloth.md`), and `Plain::Crate` and `Plain::Wall` things of
  closed parts to break (`breaking.md`). `laurus plain <what> <file.glb>` writes any of them.
- **A variant of a model's materials is what it wears otherwise** (`KHR_materials_variants`, `gltf/varied.rs`,
  `Model::variants`): a name and, for each mesh it changes, a `Worn` material. The mesh is shared where that material would
  have it cooked alike: the same layings of its coordinates, tangents where the relief reads them, the same triangles kept
  over another. Where not, the mesh is cooked once more for it and stands among the `alternates`, with a hierarchy that
  is climbed in the place of the mesh it stands in for, so borders are held as theirs are
  (`a_variant_shares_the_mesh_it_only_paints_and_brings_its_own_where_it_lies_otherwise`). Everything else a model has,
  its placings, rig, lamps and views, is the same in every variant. `Model::wears` puts one on; what is stored
  is the model as it was made, and a model stored before has none (`with_no_variants`). The textures of all of them
  are the model's. A variant without a name is `variant 1`, `variant 2`.
- **A model keeps what its materials are called** (`model/slots.rs`), since a scene says by that name which of them wears
  a material of the project's own (`scene.md`). `Model::slot` calls one without a name `material 1`, `material 2`, by its
  place in the document, and so every one of a model stored before they were kept
  (`a_model_stored_before_its_slots_were_named_is_stepped_up_and_calls_them_by_number`). The inside a break adds is no slot of the model's
  (`Model::slots_of_its_own`).
- **A clip moves more than joints by `KHR_animation_pointer`** (`gltf/pointed.rs`). A pointer at a node's place, turn, size or
  weights is what a plain channel says. One at a factor of a material (colour, metalness, roughness, glow and how many times it
  glows, how far its relief stands out, where it is cut, transmission) or at a lamp's colour or strength is a `Dial` of the rig: what it `Turns`,
  what it says at rest and the joint it goes with, none for a material. A clip's `turnings` are its keys, one a part, and
  `Rig::dials_under` blends them as weights are (`Blending`), by share, layer and branch; a layer below a joint turns no
  material. `Model::turned_materials` makes the materials of what the dials say, each held to what it may be.
- **What a clip moves is not judged by how it rests**: a lamp of no strength is kept where a clip lights it, and a material whose
  opacity or whose cut is moved is not made solid by a picture without holes
  (`a_material_a_clip_makes_clearer_is_not_taken_for_a_solid_one`). A glow and its strength are both dials as soon as one is.
- **What no clip can move is told once, as the model is cooked** (`tells_what_is_not_moved`): where a picture lies, since that is
  baked into the coordinates (`Layings`), a camera, a cone, an index, and what a material that is unlit or of specular and gloss does not have.
  A pointer at a material or a lamp the document lacks refuses it. A model stored before has no dials (`with_no_dials`).
- **A model may be stored cut into pieces** (`chips`, none in what was stored before they were; `with_no_chips`), beside the one it was cut from
  and named by it, so a new cook of the model cuts it anew (`breaking.md`). How many pieces each piece was cut further into stands behind its slots
  (`model/levels.rs`), and none of a model stored before that breaks again (`with_no_piece_that_breaks_further`).
- **A block is a painted box or drum with eased edges** (`Block::as_glb`, `laurus block <WxHxD> <file.glb>`), so an edge
  catches the light. A place's scale is one number, so every size is a file of its own, of a few kilobytes.

- **Plants are made the same way** (`Plant::as_glb`, `laurus plant <what> <file.glb>`): grass, a bush, two trees and
  a stone, all of them real geometry and no cut-outs, so a ray never asks a texture whether a leaf is there. Grass is a
  wide mat and not a tuft: rays pay for every box they pass, and few wide boxes overlap less than many small ones.

- **A material alone is made the same way** (`Swatch::as_glb`), for one that comes as loose pictures: a slab two centimetres
  thick that stands on the ground, as wide as its pictures are in life, each laid once across its top, naming them as files
  beside it. One whose colour is cut out is a sheet without thickness, seen from both sides (`a_swatch_is_imported_as_wide_as_its_pictures_are_and_lies_on_the_ground`,
  `a_swatch_wears_every_picture_it_names`). What glTF has in one picture and others give in two is joined texel by texel, two of
  uneven sizes being refused: roughness with metal (`rough_and_metal`), colour with what it lets through (`cut_out`).

### Formats that are not glTF

A model is known by its extension, however its letters are written (`EXTENSIONS_OF_MODELS` in `laurus-core`, the one list the scene, the
runtime and the editor ask), and is the same to a scene whatever it was made in.

- **What is read of another format is told as a document of glTF in memory** (`Told`, `brought/told.rs`): columns the accessors name,
  meshes, nodes, materials, and pictures to be drawn. So all that is known of glTF's meshes and materials holds for them, and nothing in the cook asks which it was.
- **A material of another format is a `Look`** (`brought/look.rs`): factors and pictures by what they mean, each picture with
  the part of it that is read. `Look::told` makes it glTF's: two pictures joined into one finish, a picture of what it covers put into the colour's
  alpha, heights turned into normals (`Drawn`, `brought/drawn.rs`), a cut where the picture lets through all or nothing. A picture in
  blocks cannot be taken apart, so it is taken whole or left out. **One warning a material names all of it that is not shown.**
- **A file is looked for beside the model and never outside its folder** (`Beside`, `brought/beside.rs`). What exporters write is as often a path of
  another machine, so any tail of the path will do, then the name alone, in any case, in the folder or in those
  exporters make (`textures`, `maps`, `<model>.fbm` and their like), then a picture of the same stem in a coding that is read
  (`a_picture_named_by_a_path_of_another_machine_is_found_beside_the_model_and_nowhere_else`). One that is not found is
  told and the material goes without: these files name what was never shipped more often than not.
- **A polygon of any number of corners is cut by its ears** (`brought/polygon.rs`), hollow ones too, a square across its shorter way
  (`a_polygon_of_any_shape_is_cut_into_triangles_that_cover_it_once_and_no_more`). One of more than `MOST_CLIPPED` corners is a fan.
- **Normals that are not given are worked out before anything is cut** (`brought/smoothed.rs`): by smoothing groups where the file
  has them, each face weighed by its angle, and where it says nothing of smoothness wherever two faces fold by less than 40 degrees
  (`a_ridge_is_smooth_where_a_group_or_a_gentle_fold_says_so_and_sharp_elsewhere`).

**OBJ** (`obj.rs`):

- **A reader of our own.** The published ones cut every polygon as a fan, which is wrong for a hollow one, know nothing of smoothing
  groups, and read a line at a time on one thread; what is left of the work once those are ours is a loop over lines.
- **A scan of hundreds of megabytes is the case to be ready for**: the text is counted and then read, both in pieces on
  all threads (`obj/scanned.rs`), into columns of the counted length, and each is let go once its corners are welded. 484 MB of 4.5
  million triangles take 2.7 GB at the most and no more time than the same as GLB but for 10 s in 80, for it is the cook that takes both.
- **Metres, Y up, as written**: the format says neither. A model further than a kilometre from the origin, as scans of land are, is brought back to it
  and placed there by its node (`a_scan_far_from_the_origin_keeps_its_shape_and_one_with_colours_wears_them`).
- **An object is a node with a mesh; where the file has none its groups are.** A mesh has a primitive for each material.
- **What is misspelt is told with its line** (`MisspeltObj`). A corner whose normal or coordinate the file does not have goes without,
  as writers get those wrong; one whose place is missing refuses the file.
- **MTL's materials with `Pr`, `Pm`, `Ps`, `norm` and their pictures are taken as they are.** The older words are turned into what they
  look like: `Ns` into the roughness whose highlight is as wide, `Ks` into how much it reflects, half being what glass does, `illum` 0 and 1 into
  none of it (`what_an_mtl_says_the_old_way_is_a_material_as_near_as_it_can_be_said`). Blender counts `Ns` its own way and says who it is.
  `map_Bump` holds heights with some and normals with others, so the picture itself is asked.
- Its materials and their pictures are part of its name (`Sourced::parts`), so a changed one is cooked again
  (`an_obj_links_to_its_materials_and_their_pictures_and_is_another_once_one_of_them_changes`), and `links_of` names them, so they are
  watched, copied into a project with it and left out of an export as glTF's are.

**FBX** (`fbx.rs`), binary and text, 7.1 to 7.7, and 5.8 to 6.1 as far as they go; another version is refused by its number (`FbxOfVersion`):

- **Read by the crate `fbx-rs`** (`dependencies.md`), which knows what no reader of our own would for years: how each program fills the format, pivots,
  orders of turning, scales that are not handed down, tangents of every kind, the materials of Maya, 3ds Max and Arnold. It gives metres, right-handed, Y up,
  and a transform for each node with its pivots worked in. The rest is ours and is what glTF is told by.
- **What the crate does not say is walked over beside it** (`Walked`, `fbx/walked.rs`), without unfolding an array: how a picture lies, whether a mesh says what
  is smooth, which node is a group of levels, which pictures are not in the file, and what lies askew in a node.
  That last is lost by the crate for a mesh several nodes show, as 3ds Max's instances are, and is laid by us
  (`a_node_turns_in_its_own_order_about_its_pivots_and_carries_what_lies_askew_in_it`). `links_of` needs the walk alone.
- **What a file may unfold into is `MOST_OUT_OF_A_BYTE_WE_UNFOLD` times its length**, and never more than `MOST_UNFOLDED`, checked before anything is allocated.
- **The first level of a group is shown, and what is hidden is not**: levels are ours to make. Lamps and cameras are left out, as is what is not faces;
  a warning a model says what.
- **A mesh with normals keeps them; one without is smooth by its groups if it says anything of them**, by the 40 degrees of any other
  format if not (`a_mesh_without_normals_is_smooth_where_it_hardly_folds_unless_it_says_where`).
- **A skin has a joint for its own mesh beside the bones**, which holds the corners no bone does, so they stay where they were modelled instead of falling to the origin
  (`a_corner_no_bone_holds_stays_with_its_mesh`). Four bones hold a corner, the strongest; how a skin keeps its girth is not taken.
- **A morph with steps between is a morph a step** (`fbx/morphs.rs`), named after the last with the percent put after its name, each weighed so that one
  weight goes through them as it was meant to (`a_morph_with_a_step_between_goes_through_it_at_rest_and_in_a_clip`). Its normals are worked out by us, exporters write noughts for them.
- **A clip is baked into straight keys** (`fbx/clips.rs`): held and straight ones stay as they are and a curve is taken 30 times a second, as turns about three axes
  cannot be told in one curve of glTF. It is cut to what its take says it plays and lasts as long though nothing moves at its end, and its name is without the object
  before the last `|`, as Blender and Maya write, unless two would be alike then. Layers are mixed into it. What moves and is neither a node nor a morph is told once a clip.
- **A file with clips and no mesh is a model** for others to take clips of (`clips_of`, `motion.md`).
- **Phong and Lambert are turned into what they look like as MTL's older words are.** Blender writes roughness and metal into words of Phong's that mean otherwise, and says that it is
  Blender. What a program says physically is taken as it is; light under the surface and thin films are left out and told.
- **A coat is glTF's, with its colour left out, and a highlight drawn out is a grain that draws it as far** (`Look::coat`, `DrawnOut`, OBJ's `Pc`, `Pcr`, `aniso` and
  `anisor` alike): these programs say a share by which it is narrowed across and widened along at once, glTF widens it along alone, so the roughness is brought
  down with it (`a_coat_and_a_highlight_drawn_out_that_an_mtl_says_are_read`). Where the roughness is a picture it is reckoned as half rough. 3ds Max counts that share down from one.
- **A picture's scale is how often it is repeated**, as Maya, 3ds Max and Blender write it and engines read it, though the crate's own matrix takes it the other way;
  its place and turn are those of the frame laid over the coordinates. Blender's turn is in radians, the other way round
  (`a_picture_an_fbx_moves_turns_and_scales_lies_as_in_the_gltf`). A picture in the file is taken from it, one beside is looked for as any is.
- 201 MB of 4.5 million triangles take 2.5 GB at the most and are cooked as fast as the same as GLB.

Blender's export of one scene as glTF is what the others are held to, corner by corner, material by material and bone by bone at moments of a clip (`tests/bringing.rs`,
`tests/fbx.rs`, `tests/brought`; `an_obj_stands_and_is_worn_as_the_gltf_of_the_same_scene`, `the_clips_of_an_fbx_move_its_skin_and_its_morphs_as_those_of_the_gltf_do`).
What Blender never writes is written by hand in the test. The files carry no path and no name of who made them.

## Tidied meshes

`Rough::tidied` (`tidied.rs`) makes what is kept out of what a file holds, for every mesh, with nothing to author.
In order:

1. **A mesh without normals is flat, and one without tangents is given MikkTSpace's** (`leaning.rs`), which is what
   glTF says and what normal maps are baked in. Where normals are missing the tangents beside them are made again too.
   glTF's coordinates run down the picture, so the handedness is MikkTSpace's turned over; Khronos's Sponza carries it
   so (`tangents_run_along_the_picture_and_turn_over_where_it_is_mirrored`). A mesh that lies on a picture has
   them whether or not its own material has relief, since it may wear one that has
   (`a_mesh_that_lies_on_a_picture_has_tangents_though_its_own_material_has_no_relief`); one with the same coordinates at
   every corner has none. Where the relief is read by coordinates beside the corner's own, the tangents run along those.
2. **Texture coordinates are rounded to steps of 2^-16 of a repeat** (`Spots::InFineSteps`), those beside a corner with its
   own, once the tangents are worked out: at most half a step, a thirty-second of a texel of a picture of 4096. The last
   bits of a float are noise nothing sees and no code can press. From 128 repeats on a float is no finer than that
   anyway, and stays as it is.
3. **Corners are one where every byte kept of them is the same**, their hold and what stands beside them among it, so one that differs in normal
   or coordinates stays two. Corners nothing names are gone and the `Grid` is laid round what is left.
4. **A triangle with two corners in one place of the grid goes.** It is a line, and its two other edges are the same
   edge, so what lies beside it still meets
   (`a_closed_surface_stays_closed_when_what_is_flat_or_double_is_dropped`). One with three places in a line stays: it
   is what closes the seam between one long edge and two short ones
   (`a_flat_triangle_that_fills_the_seam_between_one_long_edge_and_two_short_ones_stays`).
5. **A triangle over another, wound either way, goes where it could not be told**: nothing is culled by its facing
   (`render.md`), so of a pair made for two sides only the first is ever seen. Under a cut it goes only if its
   coordinates are the same too; where light goes through or a layer is drawn by chance, each counts and all stay.
6. **The mesh is cut into `Clump`s** (`clumped.rs`), as a bounding hierarchy is cut, by the area a ray may hit. Each is
   a mesh of its own once loaded, with its own bottom structure and a placing a clump, so the top structure tells parts
   that lie apart from each other; the raster draws them as one, by the hierarchy of the whole (`render.md`). All are on the mesh's one `Grid`, so no seam opens between them. A mesh that deforms
   (`Mesh::deforms`), held or morphed, is one clump, since it is bent whole.
7. **Triangles are put in the order the vertex cache is kind to** (`ordered.rs`, tipsify) and corners in the order
   they are first named.

- **What a step loses is said of every asset and can be forbidden.** `Tidied` says how far a place moved at most, by
  the grid (`moves_a_place_at_most`), and how far a coordinate slid at most, in repeats, as measured (`slid_at_most`).
  `"laurus_exact": true` in the `extras` of a mesh, or of the scene for all of them, keeps the coordinates to the last
  bit (`a_file_says_that_its_coordinates_are_kept_exactly`); a custom property of a scene or a mesh is written there by
  what models are made in. Chips are cut from what was cooked and round nothing again. No other step loses anything the
  picture is made of.
- **`Tidied` is what the cook did**, summed over a model, in `Cooked` when it was cooked just now and logged. It is the
  same, as the bytes are, whatever the number of threads.
- **MikkTSpace walks by recursion round a place**, so a mesh with more than `MOST_ROUND_ONE_PLACE` corners in one is
  given its tangents a stretch at a time, and a tangent that is no unit vector is not taken.

What it buys (RX 9070 XT, Bistro and Sponza): clumps take 5 to 11 % off the traced pass and 7 to 8 % off a whole frame,
for 0.03 ms more of building the top structure. Welding and order take 7 % off the raster of what is cut, which the
clumps' many draws give back, so raster stands within 5 % of where it was, a hundredth of a millisecond. Bistro loses
2.2 % of its triangles, 30 000 of them leaves laid twice, and its meshes are cooked in 0.75 s where it was 0.61 s.

Measured and passed over:

- **Triangles along a space-filling curve**: nothing traced, and up to a third more to raster what is cut.
- **Clumps of at least 512 triangles**, which give back most of what 128 gain; of 64, no better. **A grid a clump**, 5 %
  of a raster of a quarter of a millisecond, for seams that open.
- **Welding tangents that are nearly the same**: 0.3 % of the corners.
- **Marking single triangles of a cut material solid**: 2 % of Bistro's cut triangles, 0.05 % of their area.

## Hierarchies of clusters

`Model::in_hierarchies` (`clusters.rs`) gives every mesh no joint holds a `Hierarchy`: its triangles in clusters, groups
of clusters made lighter together and cut anew, again and again, so that each part of it can be drawn as coarse as its
distance allows. The `Hierarchy`, its `Cluster`s and `Group`s and the test they make are in `laurus-core` (`clusters.rs`), for the
renderer draws by them and is blind to this crate; climbing one, storing it and checking what was read stay here.

**It stands beside the clumps and changes nothing of them.** Corners, indices and `Clump`s are what they were to the last
bit, and the traced world is loaded from them. Its finest clusters are the same triangles over the same corners
(`the_finest_clusters_are_the_mesh_to_the_last_bit`), and coarser ones name corners of the mesh too, so no level brings a
corner of its own: one buffer of corners serves both, and a cluster costs four bytes a corner and three a triangle, on the card a
corner less and a triangle six (`render.md`, *Drawn by clusters*).

### The layout

- **A `Cluster` has at most `MOST_CORNERS_OF_A_CLUSTER` corners and `MOST_TRIANGLES_OF_A_CLUSTER` triangles**, its
  corners as indices into the mesh's and its triangles as three bytes into those. Both lists are cut up in the order of
  the clusters, so where a cluster's begin is added up and never written.
- **A `Group` says one `Sphere` and one error for two sides**: the clusters that go into it, which follow in the order of
  the groups, and those it `made_by`, which name it. The first `topmost` clusters go into none, the finest are made by none.
- **The coarsest come first.** A cluster is made by a group that stands after the one it goes into, so any beginning of
  the groups is a hierarchy whose finest are not there yet (`Hierarchy::begun_with`). That order is what pages are cut along.
- **No count is a limit a mesh can meet**: every number but those within a cluster is as wide as an index of the mesh.

### The test a cluster makes

A group is served by a view (`Seen::is_served_by`) when `error <= told_apart_a_metre_away * max(|eye - centre| - radius, 0)`.
**A cluster is drawn when what made it is served, or nothing did, and what it goes into is not, or it goes into nothing**
(`OneCluster::is_drawn`). Each decides alone, and exactly one covering comes of it because a group's error and sphere hold
those of every group that made its clusters: served above is served below, whatever the eye, in the arithmetic of a
shader as well, for both are kept larger by more than its rounding. `Hierarchy::cut` is the reference a shader is to agree with.
With no eye at all, `Hierarchy::off_by_at_most` takes the coarsest covering off by no more than an error, which is what a model is heard by (`sound.md`,
`a_mesh_taken_off_by_at_most_so_much_is_closed_and_has_fewer_triangles_the_more_it_may_be_off`).

- **What is told apart is measured in the middle of the picture** (`Seen::by_an_eye`). In the corner of one of 16 by 9 with a
  field of 60 degrees the same error spans up to 2.4 times as much.
- **The sphere and the error are in metres of the mesh.** Under a placing the centre is moved as a corner is, and both the
  radius and the error grow by the most it stretches anything. Between scales that differ by axis that is more than is
  needed and never less.
- **Nothing is ever served where the eye is inside a group's sphere**, so what is touched is always at its finest.

### What an error says

It is measured on what was made, not taken from the simplifier, whose quadrics are no distance:

- **No corner of the finest mesh under a group is farther from it than its error**, counting how far its texture slid,
  in metres of the surface, and how far its normal turned (`A_TURN_IS_WORTH`, over the longest edge it leans on). The last two count no more
  than the reach of the piece the corner is of.
- **No place of the group is farther from the finest mesh.** It is asked at as many places of a triangle as finest corners
  stand behind it, then closed in on from the farthest (`farthest_off`). Four fixed places a triangle were wrong by up to
  22 % on coarse lumps; now 12 by 12 find nothing beyond it
  (`no_place_of_a_cut_or_of_the_mesh_is_farther_from_the_other_than_the_cut_says`).
- It is asked of the finest every time, so it does not add up from level to level.

### What meets and what does not

- **Places two groups share stay**, all corners there with them, so two neighbours of any two levels meet
  (`any_cut_of_a_closed_mesh_is_closed_whatever_levels_meet_in_it`). Next time the groups are drawn otherwise and other
  places stay. A seam of normals, coordinates or colours is simplified from both sides at once, and no triangle spans it.
- **An open border moves along itself, but where a border of another placing stands at the same place** (`that_must_stay`,
  within what the two grids may have moved it). Holding every border cost up to twice the triangles from afar. Past
  `MOST_PLACES_COMPARED` all are held.
- **Two things may still part by no more than the error, under a pixel**: meshes that meet where one has a corner and
  the other only an edge, and meshes of two model files, which are cooked apart.

### What becomes lighter

- **A group that keeps more than `MOST_LEFT_OF_A_GROUP` is left as it was** and its clusters may be grouped otherwise next
  time; the climb ends at one cluster or when a whole round keeps more than `MOST_LEFT_OF_A_ROUND`. What is left is the top,
  whatever its size.
- **Leaves, blades and twigs stop early.** No piece is dropped, since a crown would thin: `lighter` drops them and
  widens the rest, which takes corners of their own that no level here has. So a mesh of a thousand pieces hardly goes below
  a few triangles a piece, whether its material is cut or not.
- **What a joint holds or a morph moves has none**, for its spheres and errors would be those of a body at rest.
- A model stored before this, in a pack for one, has empty hierarchies (`with_no_hierarchy`); one in the library is cooked again, as one from before morphs is (`with_no_morphs`).
- **What is read is checked** (`Hierarchy::is_of`): counts that add up, indices the mesh has, as many finest triangles as the mesh, and each group
  above what made its clusters, all of it finite. So what was read is cut without a look outside the mesh, and no
  cluster is drawn together with one above it.

### Pages

A mesh with a hierarchy is read a page at a time, coarsest first, so that a world holds of it what is looked at
(`streaming.md`). `Mesh::pages` says how many groups each beginning but the whole has; a mesh with none comes whole.

- **A beginning of a mesh is a mesh** (`Mesh::begun_with`, `Pages::begun_with`): its corners, clumps, triangles and hierarchy are
  those of the coarse covering it ends at, checked as any is. Nothing that draws, traces or cuts a mesh knows of pages, and since all of
  it is as fine as its pages reach, there is no crack where one is missing
  (`a_mesh_begun_with_any_of_its_pages_is_closed_however_it_is_cut`).
- **Groups are laid by their errors** (`laid_in_pages`, `clusters/pages.rs`), the greatest first, which keeps every group behind the one its
  clusters go into, and a page ends where the covering has about twice the triangles it began with
  (`a_page_does_not_much_more_than_double_what_is_drawn_without_it`). The first ends at `FEWEST_TRIANGLES_BEGUN_WITH`, so a small mesh is one
  page and comes whole, and a last page that gains less than a quarter is joined to the one before. Within a page the groups stay
  in the order they were climbed in, neighbours by neighbours.
- **Pages are cut through all of a mesh and not by place**: a wide mesh seen from one end comes as fine at the other.
- **A page holds the corners that no page before it names**, by their numbers in the whole mesh, its clusters, and in the last one the
  mesh's own triangles too. The whole is the mesh to the last bit
  (`a_model_comes_back_from_its_pages_as_it_was_to_the_last_bit`); a beginning gathers its corners clump by clump, a triangle going with
  the clump its first corner is of.
- **A `Stage` tells what a beginning comes to without reading it**: corners, triangles, clusters, and the one `Group` that holds
  whatever its last page brings, which is asked as any group is whether that page is needed. `Pages::count_off_by_at_most` answers for an error in metres.

At a pixel of 1440 and 60 degrees, the share of all triangles a cut draws from the middle of the scene and so far beside it:

| | triangles | clusters, finest and all | topmost | at 0 m | 10 m | 100 m | 1 km | the cook, s | the model, MB |
|---|---|---|---|---|---|---|---|---|---|
| Bistro | 1 713 854 | 16 339, 36 967 | 280 317 | 85 % | 78 % | 58 % | 25 % | 0.9 to 5.2 | 56 to 81 |
| Khronos's Sponza | 262 205 | 2 291, 4 892 | 22 569 | 99 % | 92 % | 42 % | 14 % | 0.1 to 0.5 | 7 to 10 |
| Intel's Sponza | 3 746 624 | 30 078, 64 419 | 32 983 | 64 % | 56 % | 17 % | 3 % | 0.9 to 5.9 | 86 to 130 |
| its curtains | 1 997 358 | 15 788, 33 735 | 4 708 | 91 % | 75 % | 15 % | 2 % | 0.3 to 5.0 | 46 to 69 |

Nearly all that stays of Bistro is foliage in pieces of two to twelve triangles. Reading a model again takes 3 to 30 ms more.

Measured and passed over: **two tries a group**, at half and then three quarters, 5 to 8 % fewer triangles for twice the
time and a quarter more to store; **clusters built for rays**, no fewer triangles; **groups of other sizes than
`CLUSTERS_IN_A_GROUP`**, no better; **a way back to the finest that counts texture and normal too**, minutes
of a processor's time on Intel's curtains alone.

## Lighter meshes

- **`Mesh::lighter` is what a mesh is from afar.** One of many pieces, as leaves, blades and twigs are, loses pieces
  (`sparser`): the large outlast the small, and what is left grows wider by what is gone, so as much is covered
  (`a_sparser_mesh_has_the_share_asked_for_and_covers_as_much`). Collapsing edges would eat them instead. One of
  a single piece, or with pieces too large to lose, is gathered into cells (`coarser`), its sheets of texture kept
  apart. What stands beside the corners comes along (`loose.rs`), as it is or as a mean.
- **`Model::as_one_thing` is a model as a mesh a material**, every placing folded in: what is strewn is an instance a
  material, however many nodes its file has, in the shape its resting weights give it. No sparser mesh has morphs.
- **What is made so is laid out as a cooked mesh is** (`tidied::laid_out`): in clumps, its triangles in the order the
  cache is kind to and its corners in the order they are named
  (`what_is_made_lighter_is_in_clumps_and_in_the_order_the_cache_is_kind_to`). What is strewn loads it as one mesh all
  the same, since a clump each would multiply its instances.

## Textures

- **A picture may be cooked in cells** (`Cells` of a `ReadAs`, `cells.rs`): cut into squares of so many pixels or into so
  many frames, each laid with room around it filled with the texels of its own edge, so a level coarser than the finest
  read smooth takes in none of its neighbours. What a cell and its room take up is a whole number of blocks of
  compression at the coarsest level kept, with two texels of room there on each side, and levels are kept while a cell is
  at least eight texels across; for a side that is a power of two that is two and a quarter times the texels. A set
  too long for that (`LONGEST_SIDE`) keeps fewer levels, and one too long even for one, one that is a single cell or
  one that comes in blocks is left whole. `Laid` says where the cells are, in shares of the picture that
  hold at every level, stored in the index of a texture only where there are cells, and behind the levels of one kept in
  one piece
  (`a_texture_in_cells_is_read_back_as_it_was_stored_in_one_piece_or_by_its_levels`), and how it is cut is part
  of its name, so the whole picture and the cut one lie side by side
  (`a_picture_in_cells_is_kept_beside_the_whole_one_and_the_whole_one_keeps_its_name`,
  `every_cell_keeps_its_texels_and_is_surrounded_by_those_of_its_own_edge`).
- **Texels are halved in linear light**, colour weighted by its alpha so what is cut away does not
  bleed in, normals made unit again, and a cut-out keeps the share of it that is kept at every
  level (`a_coarse_level_covers_as_much_as_the_finest`), so foliage does not thin with distance.
- **What a relief loses in its coarse levels, its finish is made rougher by** (`texture/bumps.rs`, `Bumps`, `Over`). Seen from
  afar many normals fall into one texel, their mean says which way they lean together, and how far they spread is gone: a
  bumpy floor turned smooth with distance. The mean of unit normals is as much shorter than one as they spread, so each level of a finish but the finest is
  widened where it is cooked, as Toksvig does: with r that length over what a texel of the finish covers, the square of the width of
  GGX, which is roughness to the fourth, grows by 2 (1 - r) / r
  (`a_coarse_level_is_as_rough_as_what_its_relief_has_lost_and_the_finest_is_as_it_was`,
  `a_finish_widens_from_the_level_its_relief_is_lost_at_whatever_the_size_of_each`). Nothing is worked out as it is played, and no shader
  knows of it.
  - **How strongly the relief shows and what the finish is multiplied by are part of it** (`Bumps::that_stand_out`), for the normals
    lean as the material leans them and it is the roughness that is seen which widens. Both are taken in eighths of a doubling, so
    many materials of one pair of pictures come to a few textures and a slider dragged in the editor to a few cooks. A finish
    multiplied by less than one is widened no further than that.
  - **Gloss widens too**, kept in the alpha of a colour as `KHR_materials_pbrSpecularGlossiness` has it, and so does a finish that came in blocks: of its
    coarse levels the blocks that change are drawn out and coded anew, and every other stays as it was given
    (`gloss_in_blocks_goes_where_its_relief_is_lost_and_every_other_block_is_as_it_was`).
  - **A relief that leans one way all over changes nothing, to the bit**
    (`a_relief_that_leans_one_way_changes_nothing_of_a_finish_to_the_bit`), and a finish without one is cooked and named as
    ever. The digest of the relief and its `Bumps` are part of the name of one that has it (`name_of_a_finish`).
  - **A material of a model pairs them where both lie alike**, by the same coordinates, moved alike and going on past their edges alike
    (`a_finish_is_cooked_over_the_relief_of_its_material_only_where_both_are_laid_alike`). A material that is a file, a
    ground and a decal pair theirs too (`Pictured`, `Library::levels_of_a_finish`), cooked ahead under the same names
    (`a_finish_is_cooked_ahead_and_brought_over_the_relief_it_is_worn_with`). A material whose code reads its pictures
    does not, since what it makes of them is not known, nor one that says its roughness with no picture.
  - Against the truth, the light a bumpy surface of roughness 0.22 throws averaged over 1500 of its facets, by the share of it
    that goes elsewhere:

    | how far the slopes stray | roughness | left as it was | widened | the best GGX there is |
    |---|---|---|---|---|
    | 0.05 | 0.22 | 57 % | 22 % | 22 % |
    | 0.12 | 0.22 | 114 % | 32 % | 31 % |
    | 0.25 | 0.22 | 148 % | 38 % | 37 % |
    | 0.25 | 0.6 | 28 % | 10 % | 10 % |
    | 0.4 | 0.6 | 47 % | 13 % | 12 % |

    Both sides count, so two hundred is all of it. Half the widening, which some use, is worse at every one but the roughest.
    In a picture of a floor of no metal with bumps three centimetres across under a low sun, against the same one drawn at eight times the size and
    brought down, light strayed 44 % where its bumps were just lost and strays 19 %, and the glitter is as wide as it is there.
    Farther off a picture eight times as large has lost them too and is no truth.
  - What it costs is the cook's alone: a finish waits for its relief to be opened and averaged, so Intel's Sponza takes 293 s of work over all threads
    where it took 277, and Bistro, whose blocks were only copied before, 75 s where it took 45, 9.7 s by the clock at best for 8.4. Up to 2 GB
    more is held at the most as they cook. A finish several reliefs share is kept once for each: 27 textures and
    167 MB more of Bistro's 1.9 GB, none in either Sponza. A frame costs what it did.
- **How a texture is read is said once a pair** (`Edged`): a model's textures are named once each, and `Model::edged`
  follows them with one of those by its place and the `Sampling` it is used by, its `Edges` and its `Filter`, so a
  material counts through both and a picture clamped here and repeated there, or smooth here and nearest there, is kept
  and loaded once (`a_texture_used_past_its_edges_in_two_ways_is_kept_once`). Any use a material gains is read so
  without asking. What repeats smoothly is not listed, and a model stored before has none (`with_textures_that_repeat`).
  The pair is stored as one byte, the number of its `Sampling`, and a smooth one keeps the number its edges had alone,
  so what was stored before textures could be read nearest reads as it did with no step of its own. A document that
  wraps by a number glTF does not know is refused (`Unsupported::Wrap`), as is one that names no sampler it holds.
- **A sampler whose `magFilter` is `NEAREST` is read nearest** (`FILTERED_TO_THE_NEAREST`,
  `a_texture_whose_sampler_magnifies_it_to_the_nearest_texel_is_read_nearest_and_kept_once`); any other, or none, is
  smooth. Its `minFilter` is passed over: what is read nearest is nearest at every level, as `render.md` says, and
  levels are always made. Coordinates are never brought back between zero and one, which would undo the edges.
- **What is not already compressed is, in pure Rust** (`block.rs`): colour in BC7, each block in the
  mode that serves it (below), normals in two independent channels of BC5 with the third derived, and
  roughness and metalness in BC5, where they cannot pull on each other, occlusion in BC5 of its red
  alone (`each_role_keeps_the_channels_it_reads_and_a_plain_value_is_not_taken_for_a_colour`). Intel's Sponza, 80
  textures of 4096 pixels, is cooked in thirteen seconds on sixteen threads, where one mode took seven
  and a half; that crate is compiled optimised even in a debug build for it.
- **A PNG is opened in one place** (`png_in`), heights too: one whose bytes could not inflate to the size it claims is
  refused before room is made for it, and so is a palette that ends within a colour, on which the `png` crate panics
  (`a_palette_that_ends_within_a_colour_or_holds_too_many_is_refused`).
- **How a picture's tags are taken is part of a `ReadAs`** (`Tags`, `color.md`): passed over, heeded, or heeded and
  brought into the working space, which is asked for where two pictures share a material and are not of one space.
  It is part of a cooked picture's name only where it changes something (`tag_of_its_colours`), so what was cooked of a picture that
  says it is sRGB, or says nothing, keeps its name. The space is stored in the byte that also says whether there are cells
  (`flags_of`); a texture stored before is of BT.709, and a space not known is refused.
- **A DDS is taken as it is**, its blocks read in the curve its role asks for, but for a finish over a relief (above). Roughness then sits
  where glTF puts it, which `RoughnessIn` says. One that holds tiles or frames is unfolded and given levels of our own
  instead (`unfolded_for`, `2d.md`), of two channels and of four alike, and so is a KTX2 of blocks. What it is kept under then
  says so (`is_in_blocks`), so one cooked with the levels it brought is not taken for it.
- **A KTX2 is a file around one of three things** (`ktx2.rs`). BC5 and BC7 are ours already and are taken as a DDS is, to the
  bit and with every level they bring. BC1, BC3 and BC4 are unfolded to pixels (`Older`), and what Basis Universal packed,
  ETC1S or UASTC, is drawn out to pixels too, and both are cooked as a PNG would be, with levels of our own: blocks made
  straight from Basis would stay in the two modes it can reach, lose more, and bring levels that were not halved in light nor kept a
  cut-out's share. Levels packed by zstd are unpacked into the length their size asks for and no other.
- **What a KTX2 says that would show a wrong picture is refused by name** (`Unsupported`): cubes, layers and depths, other formats
  and packings, a picture turned over or with its channels exchanged, and Basis' two ways of keeping two channels where
  colours would be, which glTF allows none of.
- **A WebP is read with and without loss** in `decoded`, so a panel may show one too; one that moves is refused.

### Pictures of a whole sky

- **A `Panorama` is a sky by its width and height**, twice as wide as high or `NotAWholeSky`, at most `MOST_ACROSS_A_PANORAMA` texels
  across, 24 576, the widest the libraries give away; one wider is refused by its width and that number (`SkyTooWide`), and its file may be
  2 GB. Its middle is the north and its right half the east.
- **It is never held whole as light.** `Opened` finds its size and where its rows lie, and hands them on from the top, four million texels or so
  at a time (`Opened::rows`), read on every thread. What a level still needs of its rows is kept a few rows deep and no longer
  (`Rungs`, `panorama/levels.rs`), so all levels are made as the rows go by, to the bit as from a whole picture
  (`a_sky_read_a_few_rows_at_a_time_is_cooked_as_one_read_whole`). The file and the blocks made are held whole: 16 384 across
  takes 0.8 GB and 4.4 s on sixteen threads, 24 576 takes 1.5 GB and 9 s, 0.5 of it the file.
- **Radiance's HDR is read by us** (`panorama/radiance.rs`), both of its ways to press a row and rows laid upside down or mirrored;
  one in XYZ, or laid by columns, is refused by name. A row says nothing of where the next begins, so all are passed over once, unread, to find
  where they are. **OpenEXR is read through `exr`** (`panorama/openexr.rs`), the blocks of a few rows at a time, whatever order the file has them in: the first
  layer with red, green and blue or a luminance, its whole level alone; a cube is refused, and so are tiles so tall that a row of them
  holds more than a whole sky of 8192 (`ExrTiles`). Sizes are held to the cap before
  room is made, and a block's own counts before it is unfolded, since the crate would make the room they promise
  (`a_block_that_promises_more_than_it_covers_is_refused_before_room_is_made`).
- **It is stored as `Coding::LightBlocks`**, a byte a texel (*Light in blocks*), each level the mean of the one before weighed by how much of
  the sky a row covers, or the poles would light a scene as much as the horizon.
- **What is read from afar is kept apart, uncompressed** (`Panorama::from_afar`): the levels at most `MOST_ACROSS_FROM_AFAR` texels across once
  more as `Coding::SharedExponent`, 175 KB. A block of a coarse level holds a great part of the sky, which no two
  colours span, and the light from one side came out up to an eighth off at 16 texels across. The renderer reads them for whatever gathers over a wide angle (`render.md`), so
  the light, the mirrors of rough things and the haze a sky gives are what they were
  (`as_much_light_comes_from_every_side_once_a_sky_is_in_blocks_and_every_texel_is_near_its_own`).
- **The sun and what is read from afar are stored before the levels**, under a digest of their own (`panorama/kept.rs`), so a sky is read since
  a level without the finer ones. One stored in a single texture is stepped up by taking its own coarse levels
  (`a_sky_kept_in_one_texture_is_read_as_it_was_and_from_afar_by_its_own_coarse_levels`).
- **A small sun is taken out as it is cooked** (`SunWithin`, `panorama/sun.rs`): the brightest place above the horizon, where it is
  sixteen times what is around it and a hundredth of the light from above. What it has over the brightest of the ring about
  it goes out of the texels, so the glow around it is left without an edge
  (`a_glow_about_a_sun_that_is_taken_out_is_left_without_an_edge`), and is kept as the way to it, its light and how wide it looks.
  It is looked for before the levels are made, over the rows above the horizon and then over the few about the brightest place.
  So the light of the sky stays the same in all, and the renderer casts a sharp shadow from it, where a path would find a few
  texels by chance and sparkle.
- **A sky is shown small without being cooked** (`sky_shown_in_srgb`, `panorama/shown.rs`): its rows are averaged as they are
  read into at most `ACROSS_A_SKY_SHOWN` texels, so a tile never holds the whole sky: 0.1 s
  for one of 8192 across and 2.4 for one of 24 576. Its files are written in no unit, so it is exposed by itself: the mean of its logarithms, weighed by the sky each row covers, is
  shown as `ITS_MIDDLE_IS_SHOWN_AS` and what is brighter bends toward white, which a sun hardly moves
  (`a_dark_sky_and_a_bright_one_are_shown_by_their_own_middle_and_a_sun_moves_neither`).

### Grading tables

- **A `.cube` is read by us** (`cube.rs`, `grading_table`): curves up to 65 536 nodes or a cube up to 129 across, with a domain or a range. The size is held to
  its cap before a node is read, room grows with the nodes that are there and not with those promised, and no number is taken that is not finite or lies
  beyond a half float. A file with both sizes, or with a word that is none of a table's, is refused by its line (`GarbledTable`, `Garbled`), since a word
  passed over might have said that its numbers mean something else
  (`a_damaged_table_says_in_which_line_and_what_is_wrong`).
- It is read where it lies and is not cooked. What it is laid over and how is `color.md`'s.

### Lamps as they were measured

- **An IES file, LM-63 of any year, is read by us** (`photometry.rs`, `photometry_of`), as no reader there is could be taken (`dependencies.md`). Its text is
  found by its numbers and never by its lines, since real files break them anywhere and part them by commas: a line of words is passed over until `TILT=`, and after
  it only numbers may come (`a_lamp_gives_what_was_measured_and_straight_lines_between_however_its_lines_break`).
- **All three ways of measuring are taken**: C about where the lamp points, B about its breadth and A about its height, each turned so that straight ahead is the same way
  (`what_was_turned_about_its_breadth_or_its_height_points_where_a_lamp_points`). What the planes leave out is told by where they end, as the standard says: one plane is
  all of them, a quarter or a half is mirrored, and planes that go all the way round are joined
  (`planes_are_mirrored_where_they_end_and_joined_where_they_go_all_the_way_round`). Past the last angle measured there is no light.
- **What only scales a whole lamp is passed over**: how it dims leant over (`TILT=INCLUDE`, read so that what comes after is found), the factor of its ballast and the candela of a
  bare tube. How strong it is, `lumens` says. The multiplier of its candela is heeded, since it says how much the file's lamp gives, which is told in the log and used for nothing.
- **Nothing it says is trusted**: counts are capped before a number is taken and room grows with the numbers that are there, angles must rise and lie where their way of measuring has them, and no
  number is taken that is not finite. What is wrong is refused by its line (`MisprintedPhotometry`, `Misprint`;
  `what_is_misprinted_says_in_which_line_and_what_is_wrong`), as is a lamp that gives nothing at all.
- **It becomes a table of the whole sphere** (`Photometry`), 512 rows from straight ahead to straight behind and 256 columns about, or one where it is the same all round, in `SharedExponent`, its
  strongest one and its coarser levels weighed by the sphere each texel covers, so the coarsest is the mean of all it gives
  (`the_coarsest_of_a_table_is_the_mean_of_the_sphere_whichever_way_it_was_measured`). Beside it are how many times its mean the strongest is, and how far ahead, how far around and within what
  angle it lights at all (`the_ball_a_lamp_lights_holds_all_it_lights_and_is_small_about_a_narrow_beam`). It is read where it lies in a few milliseconds and is not cooked.

### Colour in blocks

A block of BC7 is sixteen bytes in one of eight modes, and its first bits say which. `chosen_for` picks, and
`Coded` writes:

1. **One line through the block, with alpha (`ONE_LINE`, mode 6), is tried first** and kept where it is off by about
   a step of 255 a channel or less (`UNSEEN`, a sum of squares over the block). Four blocks of five of Intel's
   Sponza stay in it, which is what makes the rest affordable.
2. **What else might serve is guessed before it is tried** (`guess.rs`): for every partition, what a line through each
   part would leave, from the spread of the part's pixels about its mean, with what the steps of the indices and of
   the ends add. All 64 partitions go side by side in plain arrays. `TRIES` of the lowest guesses are fitted in full
   (`Line::through`) and the least true error wins.
3. **Three parts are guessed only where nothing with two was good enough.**

- **Error is squared distance in the curve the texels are stored in**, alpha counted as a channel. What a `Coded`
  claims is exactly what is unpacked (`every_mode_that_is_taken_is_unpacked_to_the_error_it_claims`).
- **An opaque block is opaque to the last bit**: it takes a mode without alpha, or one whose alpha ends are 255
  (`SetInBoth` in mode 6), since what is cut and `least_alpha` rest on it
  (`an_opaque_block_stays_opaque_whatever_mode_it_takes`).
- **A lowest bit shared by the channels of an end costs more than its place says**, for it cannot suit them all:
  2.4 times the error of a bit of their own over three channels, 2.9 where both ends share it
  (`times_more_is_left_by_sharing`). Without it the modes of fine steps are never tried.
- **The partitions, anchors and fields are the specification's** (Khronos Data Format, BPTC), written twice: as masks in
  `modes.rs`, and as it draws them in `tests/specified.rs`, whose decoder shares nothing with the encoder. Pillow's
  decoder agrees with it on a block of each mode, and the GPU on every partition of every mode: `laurus-vk`'s tests take that
  file by its path, so no crate reaches another
  (`a_block_of_any_mode_is_unpacked_by_the_gpu_as_the_specification_says`).

In decibels over every pixel of the finest level, against mode 6 alone:

| | mean | worst block in a thousand | worst block |
|---|---|---|---|
| Intel's Sponza, 25 textures | 46.6 to 48.7 | 30.0 to 36.2 | 20.8 to 29.3 |
| Khronos's Sponza, 25 textures | 39.9 to 43.1 | 25.3 to 32.0 | 16.5 to 21.8 |
| blocks of two unrelated hues | 41.9 to 47.8 | 38.2 to 41.8 | 35.6 to 40.8 |
| blocks of three | 22.4 to 43.0 | 14.6 to 39.1 | 12.5 to 35.4 |

What each mode is worth, left out of Khronos's hued and cut textures: two parts (1) 0.6 dB; one channel kept apart (4)
0.2, and 1.1 in their coarse levels, where alpha follows no colour; three parts (0 and 2) 0.07, with 11 in the worst
block of three hues; two parts with alpha (7) 0.1 to 0.2; two parts in fine steps (3) nothing there, and 0.4 in flat
blocks of two hues. Measured and passed over: **mode 5**, 0.01 dB; **eight tries for four**, 0.05 dB for half as much time
again; **half of `UNSEEN`**, 0.05 dB for as much.

### Light in blocks

A block of BC6H is sixteen bytes of light in one of fourteen modes: one line of colours through all sixteen texels, or two through the
parts of one of 32 partitions, its ends in ten to sixteen bits, the finer ones kept as how far they are from the first. `of_light`
(`block/light.rs`) chooses as `chosen_for` does for a colour:

- **It works along the steps the block interpolates in**, the bits of a half float (`TIMES_AS_FINE_AS_A_HALF`), which are nearly even in the
  logarithm: a squared step off is as much off seen in the shade as in a cloud a thousand times as bright, and the line through a block is found
  by what finds one for a colour (`Line::fitted`, over any `Steps`).
- **One part is tried first** and kept where it is unseen (`UNSEEN`); then `TRIES` of the partitions a line through each part would leave the
  least of. The finest mode whose ends reach as far apart as the line's do is written.
- **What is claimed is what is unpacked**, for every mode by a decoder that is not ours
  (`every_mode_of_light_is_unpacked_to_the_error_it_claims`) and by the card
  (`a_block_of_light_of_any_mode_is_unpacked_by_the_gpu_as_by_what_its_encoder_is_tried_with`).
- **It is the unsigned form**: nothing below zero reaches a block, for what a colour outside the working space lacks is already gone
  (`color.md`). A sign would take a bit from every end and keep nothing.

Three photographed skies of 2048 across, a clear one, one of bright clouds and a street, against their own texels: 0.023 to 0.029 stops off
in brightness and 0.031 to 0.038 a channel (root of the mean square; a shared exponent leaves 0.001 to 0.002), 0.11 at most in 99 of a
hundred, 0.19 in 999 of a thousand, 0.62 at the worst texel. All the light together stays within a ten-thousandth, and what comes from
one side of 22 degrees within a seven-hundredth. An 8192 sky is 43 MB on disk where it was 171, and is cooked on sixteen threads in 1.1 s where it
took 0.8, in 2.5 where it took 0.9 in a debug build. Measured and passed over: **four tries**, 0.0003 stops for a third more time.

## The library

- **Everything cooked is named by a digest of what it was cooked from** and what it is for
  (`Library`), so cooking is incremental with no list to keep, the same picture is stored once, and
  the folder can be thrown away. `TEXTURES_COOKED_AS` or `MODELS_COOKED_AS` is raised when the cook
  would make something else of the same source, apart so that meshes cooked anew leave the textures
  be. A model holds the names of its textures, so the version of both is in its own name, and one already cooked takes up
  better textures by being cooked again
  (`a_model_is_cooked_again_when_either_it_or_its_textures_would_be_cooked_otherwise`).
  A model is named by its document and by the length and time of every file it links to, since
  reading two gigabytes to see that nothing changed is what a library is for avoiding.
- **Every stored file starts with one header** (`stored.rs`): what wrote it, its `Kind`, its
  version, its length and a digest of the rest. It is checked whole before anything reads it, but for
  a texture read a level at a time and a model read a page at a time, and an older version goes through every `Step` since, in order
  (`each_older_shape_goes_through_every_step_since_and_the_newest_through_none`). A kind's version
  is the number of its steps and one more, so a step cannot be forgotten in it.
- **A model is pressed as it is kept** (`pressed.rs`, `Model::pressed`): the plain layout `Model::packed` writes, cut into
  pieces where a `Writer` was `Told` what a stream holds. Corners, holds, what stands beside them and shifts go through
  meshoptimizer's code for attributes, triangles through its code for triangles, a mesh's named corners through the one
  for sequences, and a cluster's triangles through the one for triangles too, numbered on from cluster to cluster so
  that it finds its edges. Each piece then goes through LZ4 where that is smaller, and pieces are pressed and unpressed
  on every thread. **Only the bytes on the disk differ**: what is unpressed is the plain layout to the last byte, so
  every check and every older step reads what it always did, and one from before is a single plain piece
  (`pressed_not_at_all`).
  - **The geometry of a mesh in pages stands behind the rest** (`model/pages.rs`), as a texture's levels do: first a head, which is the
    model with such meshes emptied and a digest, a length and counts of every page, sealed by a digest of its own; then the first page of
    every mesh, and then each mesh's others, coarsest first. So a model is begun in one short read (`begun`, `Shelf::in_pages`), a
    page is checked by itself when it is read, and a damaged one is refused while every page before it is read
    (`a_damaged_page_is_refused_and_every_page_before_it_is_read`). `imported` reads all of them and cooks the model again if any is damaged.
  - **A model kept before that is held whole** (`with_no_pages`): its geometry all stands in the head, and nothing of it is streamed
    (`a_model_stored_before_any_came_in_pages_is_stepped_up_and_read`). One in the library is cooked again; this is for packs.
    One stored before it was told what its materials are said to be keeps its pages and is said nothing of
    (`a_model_stored_before_it_was_told_what_it_is_made_of_is_stepped_up_and_read`).
  - **The code for triangles begins a triangle at another corner than it did**, so how far each was turned stands behind it in
    two bits (`triangles_that_begin_at_any_corner_begin_there_again`). A triangle begun elsewhere has other last
    bits of what lies between its corners, and the finest clusters are to be the mesh to the last bit (`render.md`).
  - **A piece is unpressed once as it is made and kept another way if it differs**
    (`what_a_code_cannot_keep_is_kept_another_way`).
  - The readers are the ones glTF's `EXT_meshopt_compression` is read by, and a piece may come to no more than
    `MOST_OUT_OF_A_BYTE` times what is held of it at each of its two steps, and all of them together to no more than
    that of the whole (`a_piece_that_claims_more_than_it_may_or_ends_early_is_refused`).

  | | plain | pressed | read, plain and pressed |
  |---|---|---|---|
  | Bistro | 80.8 MB | 26.2 MB | 0.055 s, 0.063 s |
  | Intel's Sponza | 130.4 MB | 45.7 MB | 0.076 s, 0.089 s |
  | its curtains | 69.3 MB | 24.5 MB | 0.039 s, 0.048 s |

  | | in pages | read whole | its first pages, plain | read |
  |---|---|---|---|---|
  | Bistro | 29.8 MB | 0.055 s | 19.8 MB | 0.030 s |
  | Intel's Sponza | 50.0 MB | 0.067 s | 4.6 MB | 0.006 s |
  | its curtains | 26.5 MB | 0.040 s | 0.7 MB | 0.001 s |

  The least of four rounds or five, on a machine at other work. Cooking takes as long as it did, 4 to 11 s of which pressing is
  lost in the noise. Coordinates left exact are 1.9 MB more of Bistro and 3.7 MB of Intel's Sponza; steps of 2^-10 would
  save 1.1 and 2.4 MB more and be seen. A corner cut in two streams saves 2 to 3 %. How the triangles are turned is
  1.0 MB of Bistro and 2.7 MB of Intel's Sponza.
- **A texture is read a level at a time** (`texture/apart.rs`, `Library::texture_since`): behind the versions it was
  cooked by stands an index, what it is and a digest of every level, sealed by a digest of its own, and then the levels,
  **coarsest first**, so the index and the tail come in one short read and nothing finer is touched
  (`the_coarse_levels_are_read_whatever_became_of_the_finest`). How long a level is follows from the size and the coding
  and is never stored, so there is no length to distrust; the whole must be as long as they come to before a byte is
  allocated. Read so, the header's digest is not checked and the index and each level read are
  (`a_texture_damaged_anywhere_or_cut_short_is_refused_whole`). `Since` says from which level: by its number, or the
  first with sides no longer than so many texels. One kept in one piece, as the first two versions were, is read whole,
  stepped up and written again as they are today, unless it is in a pack, with the versions it was cooked by left as they
  were (`a_texture_kept_in_one_piece_is_read_by_its_levels_and_kept_so_from_then_on`).
- **There are six shelves** (`Shelf`, `library/shelf.rs`): `models`, where the parts drawn out along a curve lie too (`along.md`), `textures`, which models name,
  `pictures`, textures cooked for themselves as a ground's are (`Library::picture`, `Library::levels_of_a_picture`), kept apart because no model
  would name them and they would look like orphans, `portraits`, `panoramas` (`Library::levels_of_a_sky`, `PANORAMAS_COOKED_AS`), and `surfaces`, what a project's own code compiled to
  (`Library::worked_surface`, `SURFACES_WORKED_AS`, `materials.md`), named by a digest of its texts. Beside them `desk` is where that is compiled, a folder at a time that goes as the compile ends. One found among the textures is copied over rather
  than cooked again. `pipelines` beside them is `laurus-vk`'s. Inside a pack nothing is ever written.
- **A portrait is the picture of a model the editor shows on its tile** (`PORTRAITS`, `Library::portrait`,
  `keeps_a_portrait`): a PNG with its alpha, behind the header and `PORTRAITS_DRAWN_AS`, its own `Kind`. A PNG and no
  layout of our own, since the picture reader is already given broken input; read back through `portrait_in`, under a
  cap on its bytes and on its sides (`a_portrait_of_any_bytes_is_a_picture_or_refused`). It is named by the model's
  name and `PORTRAITS_DRAWN_AS`, which is raised when portraits would be drawn otherwise, and the model's name is worked
  out from its source without cooking it (`name_of_a_model`), so one changed has another portrait and the one before
  goes by its age
  (`a_portrait_is_named_by_its_model_read_back_whole_and_goes_by_its_age_once_the_model_changes`). Drawing it is the
  runtime's (`scene.md`); a model of a pack has its portrait in the person's library.
- **A sky has a portrait too** (`Library::portrait_of_a_sky`), made here since it takes no card, and named by the name its `Panorama` has,
  which is worked out from its source (`a_sky_is_drawn_small_once_without_being_cooked_and_again_once_its_picture_changes`).
- **What is stored begins with the versions it was cooked by** (`TEXTURES_COOKED_AS`, for a model `MODELS_COOKED_AS`
  before it), so a file tells how it was cooked though its name is a digest. What was stored before that says
  zero, put there by a step: not said. Every later step keeps these numbers first.
- **Written beside, synced and renamed** (`write_whole`, and `write_through` for what is written a piece at a time).
- What is read back is checked again for sense: an index names a corner the mesh has, a material a
  texture the model names (`a_model_that_names_what_it_does_not_hold_is_refused`). So nothing is kept that would not be
  read again: a name is at most `LONGEST_NAME` bytes, and the importer cuts a longer one short
  (`a_name_longer_than_is_kept_is_cut_short_and_the_model_is_read_again`).

### Sweeping

`Library::stale` lists what can go and `Library::swept` frees it (`library/sweep.rs`, `laurus sweep`). The library
serves every project of the person and no file says whose it is, so only this is known of one:

- **Cooked by an older version: goes at once**, as no name this build works out leads to it. By a newer one, or not
  said: by its age, since another build may be reading it
  (`what_an_older_laurus_cooked_goes_at_once_and_what_a_newer_one_did_goes_by_its_age`).
- **A texture stays while a model that stays names it**, whatever its age, and goes when none does
  (`NamedByNothing`). A model whose source changed has another name, so the one before it is only an unused
  model: it goes by its age and its textures with it
  (`what_a_model_was_before_its_picture_changed_goes_and_what_it_is_now_stays`).
- **Unused for so many days**, read off the file's modification time, which the engine sets as it reads one, once in
  `MARKED_AGAIN_AFTER` at most (access times are not kept everywhere). Nothing else reads that time of the
  library's files. A look marks nothing.
- **What cannot be read goes at once** (`Unreadable`): damaged, or of a shape from before its kind had steps. What
  was never finished goes after a day.

**Nothing else goes within a day of its last use**, whatever is asked for (`A_DAY`): textures
are written before the model that names them, so one just cooked or read looks like an orphan until its model is there.
A texture is read without a second try once its model was, so models go first, each only if nobody has used it since it
was listed, and the rest is judged anew against the models left.

A portrait, a panorama and a surface are judged as a picture is: by their age, at once where they are broken or made as an older laurus did
(`a_panorama_is_kept_while_it_is_used_and_goes_by_its_age_once_its_picture_changes`).

It takes regular files with a name and a header of the library's own, on its six shelves; links are neither followed
nor removed, and a folder that holds no shelf, or is a link itself, is `NotALibrary`
(`links_and_what_strangers_put_there_are_left_alone`).

## Packs

- **A pack is one file that is read as the folder it was made from** (`pack.rs`, `files.rs`): a path that
  goes through a file ending in `.laurus` goes on inside it. `files::{is_file, read, opened, when_written}`
  are how every reader of a project's files looks, so a scene, a script, a font, a sound and a model
  are found in a pack by the same lines that find them in a folder. Only what is never packed
  (settings, saves, the library) goes to the disk around them.
- **It is the stored header, an index and the files one after another.** The header's digest covers the
  index, and the index has a digest for each mebibyte of each file, so opening a pack of gigabytes
  reads its index alone and no byte reaches a caller unchecked. Where a file begins is added up from
  the lengths rather than written, so no index can name a place twice or outside the pack.
- **Each mebibyte is an independent LZ4 block if it shrinks.** The index gives its stored length and
  digest. A reader checks the stored bytes before decoding into exactly the space left in that chunk. A length that its
  stored bytes could not reach is refused with the index (`MOST_ONE_BYTE_DECOMPRESSES_TO`), so what a file says it
  holds never makes room for more than 255 times the pack.
  `with_stored_lengths` migrates the original index in memory. Data still starts just past the index
  as it was on disk.
- **A model in a pack is already cooked**, under the name of the document it was cooked from, and its
  textures are in `cooked/textures` by their digests, where `Library` looks as it does on the disk.
  `imported` reads it and imports nothing.
- **`links_of` is what a document brings with it**, which an export leaves out, as it is in the cooked
  model.
- **The textures of a packed model are in its own pack** (`Library::of_the_pack_around`): the pack's `cooked`,
  whatever library the scene was opened with, so a pack in a project brings its textures along.
- **`Pack::written_with` packs what was made in memory beside files**, as a pack's manifest is.

### Packs laid one over another

- **A pack is laid at a place inside a folder or another pack** (`files::lay`, a `Laying` each), and a path
  through that place is looked for in what is laid there, the last laid first, then as it would be without them
  (`packs_laid_one_over_another_are_read_the_later_first_and_what_neither_holds_from_beneath`). A project lays
  each of its packs at `packs/<name>`, a game what is added to it later over its own pack whole (`scene.md`).
- **Below the place a pack is laid at, it is the pack** (`pack_around` names the place): read only, not
  watched, its models cooked, and a path that leads out of it is read in none
  (`a_pack_laid_under_a_name_is_read_as_a_folder_of_that_name_and_nowhere_else`).
- **What a folder holds is asked of all of it at once** (`files::names_in`): what is laid over it, what is packed there and
  what lies loose beside them, as the clips made of a model are found (`motion.md`), and `names_under` of all the folders in it as well, as the languages of a game's
  voices are (`sound.md`, `what_lies_at_the_root_of_a_pack_is_listed_as_what_lies_deeper_is`).
- **Laying again replaces what was laid**, and laying nothing takes all of it away. A pack is opened as it is
  laid, so one written again is read anew; one that cannot be opened is handed back as its error and left out,
  and the rest is laid. `laid_over` says what lies where, the names each pack holds with it.

### Files a program carries

`files::carry` lays files that are part of the program itself (`Shipped`: a name, a length and the bytes as they are stored,
plain or as one LZ4 block) over a folder that is on no disk, and they are read there by the same lines as a pack's
(`what_a_program_carries_is_a_folder_to_whoever_reads_what_is_in_it`). A file is inflated whole when it is opened, as
the ones carried are small. The editor's samples are what is carried (`scene.md`, *Samples*).
