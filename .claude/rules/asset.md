---
paths:
  - "crates/laurus-asset/**"
  - "crates/laurus-core/**"
---

# Assets

`laurus-asset` turns what other programs wrote into what the renderer can load, and keeps the result. It knows nothing of the GPU:
what the two share is vocabulary in `laurus-core`.

## What is shared with the renderer

- A `Corner` is twenty bytes (`BYTES_OF_A_CORNER`): quantised position on the mesh's cubic `Grid`, tangent angle with handedness,
  octahedral normal, whole coordinates. A shader unpacks the same bytes.
- A `Hold` is sixteen bytes a corner (`BYTES_OF_A_HOLD`): the strongest four joints, shares adding to one.
- A morph moves a corner by a twelve-byte `Shift` (`morph.rs`), kept by `Morph` for moved corners only; `Shift::moves` is the
  shader's work.
- Colours and extra coordinate sets (up to `MOST_SETS_BESIDE`) are a stream of their own (`Besides`, `beside.rs`) that a mesh
  without them lacks. A material's `Sets` says which pair each texture but colour reads; zero is the corner's own.
- A `Coding` says how texels are stored and levels halve.

## Import

- **Every reader hands on the same thing**: `made` (`gltf/made.rs`) turns a glTF document (`gltf/document.rs`) and its `Data` into
  a `Model`; nothing after it knows of files. `brought.rs` asks a `Sourced` for the `parts` a model is named by (no cooking) and
  the model only where the library has none.
- **glTF is read by our own reader** (`gltf.rs`): the published crate does not reach quantised attributes or extensions. A
  required extension not read is `NeedsExtension`, never half read. Draco, meshopt, DDS, KTX2 and WebP are preferred over their
  stand-ins. Diffuse transmission's colour is not read.
- A link stays inside its document's folder; counts and offsets are checked before use; nodes are walked with a list and a mark
  (`TangledNodes`).
- A position that is no number refuses the mesh; a normal, tangent or coordinate that is none is put right (Bistro has them). A
  factor or lamp angle too large for f32 refuses the document (`NotFinite`).
- A mesh is one primitive with one material; a `Placing` puts it in the world, so shared meshes share corners and structures.
- `EXT_mesh_gpu_instancing` makes placings (`instanced.rs`), within `TooManyInstances` (a million, counted before reading;
  `UnevenInstances`). In a moving model each is an unnamed joint; skinned content is placed once.
- **A material is cut only where something can be let through** (`least_alpha`, from block end points, so it never claims too
  much); else solid and rays skip the test.
- `Stuff` (`Material::made_of`, `sound.md`) is a guess for the ear only: glass if it transmits or is faint without a picture, else
  `said_to_be` (one whole plain word of the name, `Stuff::named_in`; or metal if mean metalness times factor is half or more),
  else metal by factors, else stone.
- **Texture layout is settled at cook, never in a frame** (`laying.rs`): equal transformed sets are one `Laying`; the colour's is
  the corner's own `at`, so alpha cuts read one place. Unused or duplicate sets are dropped. Tangents run along the relief's
  coordinates. A transform turns anticlockwise as seen (`cos·u + sin·v` for right): the extension's text and Khronos's sample say
  so, its GLSL the opposite.
- Vertex colours multiply the material's; all-white ones are dropped, a solid material's alpha is ignored; their least alpha
  counts toward cutting.
- A sparse accessor is mended (`Data::mended`); without a view it may claim at most `MOST_OUT_OF_A_BYTE` times the document's
  bytes. A missing element is `NoSuchElement`.
- **Meshopt is our own decoder** (`squeezed.rs`; no pure-Rust crate was worth it), unpacking all views first. More than
  `MOST_OUT_OF_A_BYTE` expansion, per view or in all, or invalid data, is `DamagedView`.
- **Draco is `draco-core`** (`folded.rs`), unfolded first. Output is bounded by the accessors' promise, `ANY_MESH_MAY_HOLD_BYTES`
  or `MOST_OUT_OF_A_BYTE` (`DamagedMesh`); conflicting accessors are `UnfoldedTwice`.
- `KHR_materials_unlit` is matt, non-reflecting: its colour is no brightness in nits.
- Sheen (`Material::sheen`, `model/sheens.rs`), seeping (`Material::seeps`, `gltf/seeping.rs`, `model/seepings.rs`; needs
  thickness or distance, the scatter colour texture unread), clear coat and anisotropy (`Material::coat`, `Material::grain`,
  `model/polishes.rs`) are lists beside materials, each with a step for older models (`with_no_sheen`, `with_nothing_that_seeps`,
  `with_nothing_polished`). The broken-open inside keeps seeping but no coat or grain. Coat and grain pictures are `Role::Data`
  (plain channels halved to the mean); tangents follow their coordinates (`reads_relief_by`), none without coordinates.
- An index of refraction above the renderer's most, or 0, reflects by its colour (`reflects_of`): converters write 1000 or 0.
- Factors stay in their written primaries (BT.709 for glTF); the shader converts the product (`color.md`).
- A model's `Rig` is joints (each after its parent), skins and clips. With a skin, clip or morph every node is a joint, else the
  rig is empty. A placing `Follows` nothing, a joint or a skin.
- A head's width and height are measured from the corners it holds most (`Skull`, `measures_its_skulls`), at
  `SHARE_OF_THE_CORNERS_WITHIN_ITS_WIDTH`, so a stray corner does not widen it; a model cooked before has none.
- `Rig::stands` blends clips by share against rest, so clips fade from rest and unmoved joints stay. `bends` gives skin matrices.
- Unnamed clips are `clip N`; bad times or too few keys are `UnevenClip`. A skinned placing's `rows` are its first joint at rest
  (for solids); drawing uses the pose alone.
- **Morphs** (`Mesh::morphs`): every primitive has the same number (`UnevenMesh`), none if none moves it (stays still, with
  hierarchy). Missing normals and tangents are made per shape (`Moves::with_flat_normals`, `Moves::with_tangents`). Corners merge
  only if all morphs move both alike; a triangle flat at rest is kept if a morph opens it.
- Morph names and weights are the rig's (`Rig::morphs`, `Morphing`, `Placing::morphs`), named from `targetNames` else `morph N`,
  weights from node else mesh; `Morphing::joint` is the joint layers move it with. Clip `weighings` are split per morph with idle
  keys dropped (`Rig::weights_under`); borrowed clips match by name.
- **Plain shapes are made as glTF** (`Plain::as_glb`, `laurus plain`) and written into a project as files, so models come in one
  way: among them `Plain::Reed`, `Plain::Figure` (1.8 m, faces +Z, arms out; `figure/nimble.rs` in-place gaits,
  `figure/climbing.rs`), `Plain::Runner`, `Plain::Rover` (planned footsteps for a repertoire, `motion.md`), `Plain::Face`
  (`lips.md`), `Plain::Flag` and `Plain::Cape` (`cloth.md`), `Plain::Cushion` (`soft.md`), `Plain::Crate` and `Plain::Wall` (`breaking.md`). `blocks_as_one_glb` writes blocks drawn
  in the view (`rooms.md`). `Block::as_glb` is
  a box or drum with eased edges, a file per size since scale is one number. `Plant::as_glb` is all real geometry so rays ask no
  texture; grass is a wide mat, as few wide boxes overlap less than many small. `Swatch::as_glb` makes a slab from loose pictures,
  joining `rough_and_metal` and `cut_out` (uneven sizes refused), a two-sided sheet if cut out.
- **Variants** (`KHR_materials_variants`, `gltf/varied.rs`, `Model::variants`, `Worn`, `Model::wears`): a variant shares a mesh
  cooked alike, else cooks an `alternates` mesh climbed in its place. Stored as made (`with_no_variants`).
- Material names are kept (`model/slots.rs`, `Model::slot`, `material N`), since scenes wear by name (`scene.md`); a break's
  inside is no slot (`Model::slots_of_its_own`).
- **`KHR_animation_pointer`** (`gltf/pointed.rs`): node pointers are channels; material factor and lamp ones are `Dial`s with
  `Turns` (`turnings`, `Rig::dials_under`, `Blending`, `Model::turned_materials`). What a clip moves is judged as moved, not at
  rest (a lit lamp is kept, a clearing material not made solid; glow and strength dial together). Unmovable targets (picture
  layout, camera, cone, index) are told once (`tells_what_is_not_moved`); a missing material or lamp refuses. `with_no_dials`.
- Pieces (`chips`, `with_no_chips`, `model/levels.rs`, `with_no_piece_that_breaks_further`) are stored beside and named by their
  model, so a new cook recuts (`breaking.md`).

### Formats that are not glTF

A model is known by extension, any case (`EXTENSIONS_OF_MODELS` in `laurus-core`, the one list), and is the same to a scene.

- Each is told as a glTF document in memory (`Told`, `brought/told.rs`), so the cook asks nothing of origin.
- A material is a `Look` (`brought/look.rs`): `Look::told` joins pictures into finish and alpha, turns heights into normals
  (`Drawn`), cuts where alpha is binary. A block picture is taken whole or not. One warning per material names all not shown.
- Files are looked for beside the model and never outside its folder (`Beside`): any path tail, then the name in any case in the
  folder or exporters' subfolders, then the same stem in a read coding. Missing ones are told and skipped, as these formats often
  name what never shipped.
- Polygons are ear-clipped (`brought/polygon.rs`), a fan past `MOST_CLIPPED`. Missing normals are made before cutting
  (`brought/smoothed.rs`): by smoothing groups, else under 40 degrees of fold.

**A figure of cut-out pieces** (`figure.rs`, a `.figure`) is made straight into a `Model` with no document between: its pictures are
laid into one, and `Rig::pieces` tells it from a model. A library's older rigs are read as having none
(`with_no_piece_that_is_cut_out`). Its design is in `2d.md`.

**OBJ** (`obj.rs`):

- Our own reader: published ones fan hollow polygons, ignore smoothing groups and read on one thread. Scans of hundreds of MB are
  the case: counted then read in parallel pieces into exact columns (`obj/scanned.rs`), each freed once welded.
- Metres, Y up. A model over a kilometre out is recentred and placed by its node.
- An object is a node, else its groups are. Misspellings give the line (`MisspeltObj`); a missing normal or coordinate goes
  without, a missing position refuses.
- MTL `Pr`, `Pm`, `Ps`, `norm` are taken as is; old words are converted (`Ns` to roughness, `Ks` to reflectance, half is glass;
  `illum` 0 and 1 none). Blender's `Ns` scale differs and it says who it is. `map_Bump` may be heights or normals, so the picture
  is asked.
- Materials and pictures are part of its name (`Sourced::parts`) and `links_of`.

**FBX** (`fbx.rs`), binary and text 7.1 to 7.7, 5.8 to 6.1 partly, else `FbxOfVersion`:

- Read by `fbx-rs` (`dependencies.md`), which knows each exporter's habits; it yields metres, right-handed, Y up.
- What the crate omits is walked beside it (`Walked`, `fbx/walked.rs`), including skew on meshes shown by several nodes, which it
  loses. `links_of` needs only the walk.
- Unfolding is capped by `MOST_OUT_OF_A_BYTE_WE_UNFOLD` times the length and `MOST_UNFOLDED`, before allocating.
- Only the first level of a group, no hidden ones, lamps, cameras or non-faces; one warning a model. No given smoothness: the 40
  degree rule.
- A skin has a joint for its own mesh, holding boneless corners which would else fall to the origin. Four bones at most;
  girth-keeping is not taken.
- In-between morph steps are a morph each (`fbx/morphs.rs`), weighted so one weight runs through them; their normals are ours
  (exporters write zeros).
- Clips are baked (`fbx/clips.rs`), curves at 30 Hz, cut to the take's length, layers mixed, names stripped before the last `|`
  unless that collides. Clips without a mesh make a model to borrow from (`clips_of`, `motion.md`).
- Phong and Lambert convert like old MTL; Blender's Phong words mean otherwise and it says so. Subsurface and thin film are left
  out and told. Coat colour is dropped; anisotropy narrows and widens in these programs but glTF only widens, so roughness is
  lowered (`Look::coat`, `DrawnOut`, OBJ `Pc`, `Pcr`, `aniso`, `anisor`; 0.5 rough assumed under a picture; 3ds Max counts down
  from one).
- A picture's scale is its repeat count (the crate's matrix takes it the other way); Blender's turn is radians, reversed.

Blender's glTF export of the same scene is the reference, corner, material and bone at clip moments (`tests/bringing.rs`,
`tests/fbx.rs`, `tests/brought`); what Blender never writes is hand-written. Test files carry no path or author name.

## Tidied meshes

`Rough::tidied` (`tidied.rs`) makes what is kept, for every mesh, in order:

1. Missing normals are flat, missing tangents MikkTSpace's (`leaning.rs`), remade too where normals were missing, with handedness
   turned since glTF coordinates run down. Any mesh on a picture with coordinates that differ has tangents (it may wear relief
   later), along the relief's set.
2. Coordinates round to 2^-16 of a repeat (`Spots::InFineSteps`) after tangents; from 128 repeats floats stay.
3. Corners merge only where every kept byte matches, holds included; unused ones go and the `Grid` is laid again.
4. A triangle with two corners at one grid place goes; three collinear stays, closing the seam between a long edge and two short.
5. A triangle over another, either winding, goes where indistinguishable (nothing is culled by facing, `render.md`); cut ones only
   if coordinates match; see-through or chance-drawn layers all stay.
6. Cut into `Clump`s by area (`clumped.rs`), each its own bottom structure and placing for rays, one mesh for raster
   (`render.md`), on one `Grid` so no seam opens. A deforming mesh (`Mesh::deforms`) is one clump.
7. Triangles ordered for the vertex cache (`ordered.rs`, tipsify), corners by first use.

- Loss is reported (`Tidied`: `moves_a_place_at_most`, `slid_at_most`), summed in `Cooked`, the same for any thread count.
  `"laurus_exact": true` in `extras` of a mesh or scene keeps coordinates to the bit; no other step loses anything.
- MikkTSpace recurses round a place: over `MOST_ROUND_ONE_PLACE` corners it goes in stretches, non-unit tangents dropped.
- Clumps take 5 to 11 % off the traced pass.

Tried and refused: space-filling curve order (more raster); clumps of 512 or 64 (no better than 128); a grid per clump (seams);
welding near tangents (0.3 %); marking single cut triangles solid (2 %).

## Hierarchies of clusters

`Model::in_hierarchies` (`clusters.rs`) gives every mesh no joint holds a `Hierarchy` of clusters, grouped, simplified and recut
repeatedly. `Hierarchy`, `Cluster`, `Group` and their test are in `laurus-core` (the renderer is blind to this crate); climbing,
storing and checking are here.

**It stands beside the clumps and changes nothing of them**, which the traced world loads. Finest clusters are the same triangles;
coarser ones name mesh corners, so no level adds corners (`render.md`, *Drawn by clusters*).

### The layout

- A `Cluster` has at most `MOST_CORNERS_OF_A_CLUSTER` corners and `MOST_TRIANGLES_OF_A_CLUSTER` triangles; offsets are summed,
  never written.
- A `Group` gives one `Sphere` and error to the clusters going into it and those `made_by` it; the first `topmost` go into none.
- **Coarsest first**: any prefix of groups is a hierarchy (`Hierarchy::begun_with`), which pages are cut along. No counts limit a
  mesh beyond those within a cluster.

### The test a cluster makes

A group is served (`Seen::is_served_by`) when `error <= told_apart_a_metre_away * max(|eye - centre| - radius, 0)`. **A cluster is
drawn when what made it is served or nothing did, and what it goes into is not or it goes into nothing** (`OneCluster::is_drawn`).
Exactly one covering results because each group's error and sphere hold those below, kept larger than a shader's rounding.
`Hierarchy::cut` is the reference; `Hierarchy::off_by_at_most` cuts without an eye (hearing, `sound.md`).

- Error is judged at the picture's middle (`Seen::by_an_eye`); corners see up to 2.4 times more.
- Sphere and error are mesh metres, grown by a placing's greatest stretch: never too small.
- Inside a group's sphere nothing is served, so what is touched is finest.

### What an error says

Measured on the result, not taken from the simplifier's quadrics.

- No finest corner is farther than the error, counting texture slide and normal turn (`A_TURN_IS_WORTH`), capped at its piece's
  reach.
- No place of the group is farther from the finest mesh (`farthest_off`); fixed sample places were wrong by 22 %.
- Always against the finest, so it does not accumulate.

### What meets and what does not

- Places two groups share stay, so any two levels meet; seams are simplified from both sides, none spanned.
- An open border moves along itself unless another placing's border is there (`that_must_stay`); past `MOST_PLACES_COMPARED` all
  are held. Holding every border cost twice the triangles.
- Vertex-on-edge contacts and separate model files may part by up to the error, under a pixel.

### What becomes lighter

- A group keeping more than `MOST_LEFT_OF_A_GROUP` is left; the climb ends at one cluster or a round keeping more than
  `MOST_LEFT_OF_A_ROUND`.
- Foliage stops early: no piece is dropped, since a crown would thin (`lighter` does that with new corners).
- Skinned or morphed meshes have none. Older stored models have empty ones (`with_no_hierarchy`); the library recooks
  (`with_no_morphs`).
- What is read is checked (`Hierarchy::is_of`), so cutting never looks outside the mesh.

Tried and refused: two tries a group (twice the time); clusters built for rays; other than `CLUSTERS_IN_A_GROUP`; a finest-ward
error counting texture and normal (minutes).

### Pages

A mesh with a hierarchy is read a page at a time, coarsest first (`streaming.md`); `Mesh::pages` counts them.

- **A beginning of a mesh is a mesh** (`Mesh::begun_with`, `Pages::begun_with`), so nothing that draws, traces or cuts knows of
  pages and no crack shows.
- Groups are laid by error, greatest first (`laid_in_pages`, `clusters/pages.rs`), a page about doubling the triangles; the first
  ends at `FEWEST_TRIANGLES_BEGUN_WITH`; a last gaining under a quarter joins the one before.
- Pages cut through the whole mesh, not by place.
- A page holds corners no earlier page names, its clusters, and in the last the mesh's triangles; the whole is the mesh to the
  bit.
- A `Stage` says what a beginning comes to without reading it; `Pages::count_off_by_at_most` answers for an error.

## Lighter meshes

- `Mesh::lighter`: many pieces (foliage) lose pieces and widen the rest (`sparser`), since collapsing would eat them; one or large
  pieces are clustered into cells (`coarser`), sheets apart (`loose.rs` carries besides).
- `Model::as_one_thing` is one mesh a material for strewing, in resting morph shape; no sparser mesh morphs.
- Results are laid out as cooked meshes (`tidied::laid_out`); strewn loads one mesh, since a clump each would multiply instances.

## Textures

- **Cells** (`Cells` of a `ReadAs`, `cells.rs`): each tile (wide by high) or frame is padded with its own edge texels so coarse smooth levels
  take no neighbour; blocks align at the coarsest level kept, cells at least eight texels. Over `LONGEST_SIDE`, fewer levels or
  left whole. `Laid` is stored only with cells; the cut is part of the name, so whole and cut coexist.
- Halving is in linear light, colour weighted by alpha, normals renormalised, a cut-out keeps its coverage at every level.
- **What a relief loses in coarse levels, its finish is made rougher by** (`texture/bumps.rs`, `Bumps`, `Over`), at cook, Toksvig:
  with r the mean normal's length, roughness^4 grows by 2 (1 - r) / r. Full widening measured best; half is worse.
  - Relief strength and finish factor are part of it (`Bumps::that_stand_out`), in eighths of a doubling so materials and sliders
    share cooks. A factor under one caps widening.
  - Gloss widens too (colour alpha), blocked finishes too (only changed blocks recoded).
  - A relief leaning one way changes nothing to the bit. Relief digest and `Bumps` are in the name (`name_of_a_finish`).
  - Paired only where both are laid alike; material files, grounds and decals too (`Pictured`, `Library::levels_of_a_finish`).
    Not where code reads pictures or roughness has no picture.
- **How a texture is read is per use** (`Edged`, `Model::edged`, `Sampling`, `Edges`, `Filter`): one texture kept once, stored as
  a byte compatible with earlier edge numbers (`with_textures_that_repeat`). Unknown wraps (`Unsupported::Wrap`) refused.
- `magFilter` `NEAREST` reads nearest at every level (`FILTERED_TO_THE_NEAREST`), else smooth; `minFilter` ignored; levels always
  made; coordinates never wrapped into 0..1.
- Uncompressed is cooked in pure Rust (`block.rs`): colour BC7, normals BC5, roughness and metalness BC5, occlusion BC5 red.
- A PNG is opened in one place (`png_in`): a claimed size its bytes cannot inflate to is refused before allocating, as is a torn
  palette, on which the `png` crate panics.
- Tags are part of `ReadAs` (`Tags`, `color.md`) and of the name only where they change something (`tag_of_its_colours`);
  `flags_of` holds space and cells.
- **A loose sheet** (`loose_sheet.rs`, `2d.md`) is found from the alpha of the colour and laid as an even grid before anything
  else sees it, normals and glow by the same boxes. Its name holds the colour's bytes (`name_of_a_loose_texture`), so a file
  read loose and not are two entries, and no side is held to (`most_across`). Exports and packs cook it so
  (`Pictured::laid_by`).
- A DDS is taken as is; tiles and frames are unfolded and given our levels (`unfolded_for`, `2d.md`), named so (`is_in_blocks`).
- KTX2 (`ktx2.rs`): BC5 and BC7 as is; BC1, 3, 4 (`Older`) and Basis are unfolded to pixels and cooked, since direct Basis
  transcode loses more and brings wrongly halved levels. zstd levels unpack to the exact length. Cubes, layers, depths, other
  formats, flipped or swizzled and two-channel Basis are `Unsupported`.
- WebP lossy and lossless; animated refused.
- **Aseprite's own files** (`aseprite.rs`, told by their first bytes) are composed to the byte as Aseprite does with its new blending:
  its eight-bit arithmetic (`Blend`), cels lifted past layers, groups mixed apart only where the header says so.
  - **Whoever asks for frames gets them in an even grid** (`Film`, `grid_for`: the shortest longest side, then the fewest cells),
    carried by `Cells` and so part of the name. Read `Whole` or as tiles it is **its first frame alone**, so a material, an interface,
    a tileset, a decal and particles show that one.
  - `Film::read` tells frames, times, `Tag`s and the grid without unpacking a pixel, and refuses what could not be laid.
  - Bounds come before memory: `MOST_FRAMES`, `MOST_TAGS`, layers, groups within groups, pixels laid and pixels mixed over all
    frames (`Bound`), since one packed cel may be linked from every frame.
  - What is seen and cannot be shown rightly is refused by name (`Unsupported::AsepriteBlend` and its neighbours: tiles in another
    file, pixels that are not square); on a hidden layer it hinders nothing. Profiles but sRGB are read as sRGB and said
    (`Misread::ProfileOfAseprite`).
  - Of slices only the pivots by key are kept (`Slices`); 9-patches are passed over. `MOST_SLICES` and `MOST_SLICE_KEYS` bound
    them before memory.

### Pictures of a whole sky

- A `Panorama` is 2:1 (`NotAWholeSky`), at most `MOST_ACROSS_A_PANORAMA` wide (24 576; `SkyTooWide`), file to 2 GB; middle north,
  right half east.
- **Never held whole as light**: rows are handed on in batches (`Opened::rows`) and levels built as they pass (`Rungs`,
  `panorama/levels.rs`), to the bit as whole.
- Radiance HDR is ours (`panorama/radiance.rs`; XYZ and column order refused). OpenEXR through `exr` (`panorama/openexr.rs`),
  first RGB or luminance layer, base level; cubes and very tall tiles (`ExrTiles`) refused; sizes and block counts are checked
  before allocating, since the crate would make the room promised.
- Stored as `Coding::LightBlocks`, levels weighted by row solid angle, or poles would light as the horizon.
- Levels at most `MOST_ACROSS_FROM_AFAR` wide are also kept as `Coding::SharedExponent` (`Panorama::from_afar`): coarse blocks
  were off by an eighth. The renderer gathers from them (`render.md`).
- Sun and afar stored before the levels under their own digest (`panorama/kept.rs`), so a sky reads from any level.
- **A small sun is taken out** (`SunWithin`, `panorama/sun.rs`): brightest above the horizon, 16 times its surroundings and a
  hundredth of light from above; only its excess over the ring is removed, kept as direction, light and size for a sharp shadow.
- A tile preview (`sky_shown_in_srgb`, `panorama/shown.rs`) averages rows to `ACROSS_A_SKY_SHOWN` without cooking, self-exposed
  by the solid-angle log mean (`ITS_MIDDLE_IS_SHOWN_AS`), bending highlights.
- **A sky opens without reading its source once cooked** (`NOTES`, `Kind::Note`): the cooked sky keeps its digest name, while a
  small derived note holds that 32-byte name beside it. For a loose file the note is named by its absolute path, length and
  nanosecond modification time, never written or trusted while that time lies within `NOTE_SETTLED_AFTER` of now or ahead of it.
  Within a pack it is named by the sky's name in the pack and its length (`packed_sky_note`), carried by exports and packs and
  read from the layer holding the sky so a laid-over sky wins; a loose library caches an older pack's sky by its chunk digests.
  `Library::levels_of_a_sky` and `Library::portrait_of_a_sky` share the note and fall back to the source when it is missing,
  broken or names nothing kept.

### Grading tables

- `.cube` is ours (`cube.rs`, `grading_table`): curves to 65 536, a cube to 129, or curves before a cube, sizes checked before
  reading, only finite half-float values; two sizes of one kind or unknown words refused with the line (`GarbledTable`,
  `Garbled`), since an ignored word might change meaning. Read in place, not cooked (`color.md`).
  - **With both**, the curve's rows come first however the sizes are ordered, `LUT_1D_INPUT_RANGE` and
    `LUT_3D_INPUT_RANGE` are each their own, and `DOMAIN_MIN`/`DOMAIN_MAX` are the curve's.
  - **Video's range** (`LUT_IN_VIDEO_RANGE`, `LUT_OUT_VIDEO_RANGE`, alone on a line) is undone while reading
    (`full_of_video`, 10-bit codes 64 to 940), IN on the range read first and OUT on the nodes of the last stage, so
    nothing downstream knows of it.

### Lamps as they were measured

- IES LM-63 is ours (`photometry.rs`, `photometry_of`; `dependencies.md`), read by numbers not lines; only numbers after `TILT=`.
- Types A, B, C, turned so ahead matches; symmetry from where planes end; past the last angle, dark.
- Tilt, ballast factor and tube candela are ignored (strength is `lumens`); the multiplier is only logged.
- Counts capped, angles rising and in range, finite only, lamps with no output refused (`MisprintedPhotometry`, `Misprint`).
- Becomes a `Photometry` table, 512 x 256 (one column if symmetric) `SharedExponent`, mips solid-angle weighted, with peak over
  mean and lit extent; not cooked.

### Colour in blocks

`chosen_for` picks a BC7 mode and `Coded` writes:

1. Mode 6 (`ONE_LINE`) first, kept if within `UNSEEN`.
2. All 64 partitions are guessed cheaply (`guess.rs`); the best `TRIES` are fitted (`Line::through`).
3. Three parts only if two were not good enough.

- Error is squared distance in the stored curve, alpha a channel.
- **An opaque block stays opaque to the bit** (`SetInBoth` in mode 6), as cutting and `least_alpha` rest on it.
- Shared low bits cost more than their place (`times_more_is_left_by_sharing`), or fine modes are never tried.
- Partitions, anchors and fields are written twice, in `modes.rs` and `tests/specified.rs`; `laurus-vk` tests take that file by
  path (no crate edge).
- Tried and refused: mode 5 (0.01 dB); eight tries for four; half of `UNSEEN`.

### Light in blocks

BC6H: fourteen modes, one line or two over 32 partitions. `of_light` (`block/light.rs`) chooses as for colour.

- Works in half-float bits (`TIMES_AS_FINE_AS_A_HALF`), near logarithmic, so error weighs alike in shade and cloud (`Line::fitted`
  over `Steps`).
- One part first (`UNSEEN`), then `TRIES` partitions; the finest mode whose ends reach.
- Unsigned form: negatives are already gone (`color.md`); a sign costs a bit.
- About 0.03 stops off, a quarter the size. Four tries refused.

## The library

- **Cooked things are named by a digest of source and purpose** (`Library`), so cooking is incremental, deduplicated and
  disposable. Raise `TEXTURES_COOKED_AS` or `MODELS_COOKED_AS` when the cook would make something else; a model's name carries
  both. A model is named by document plus length and time of linked files, to avoid reading gigabytes.
- **Every stored file has one header** (`stored.rs`: writer, `Kind`, version, length, digest), checked whole before reading,
  except levelled textures and paged models. Older versions run every `Step` since; a version is its step count plus one.
- **Models are pressed** (`pressed.rs`, `Model::pressed`): the plain layout (`Model::packed`) cut by `Writer`/`Told` into streams,
  meshoptimizer codecs then LZ4 where smaller; unpressed it is the plain layout to the byte, so old steps apply
  (`pressed_not_at_all`). Bistro goes 81 MB to 26.
  - **Paged geometry is behind the rest** (`model/pages.rs`): a digest-sealed head with emptied meshes and page table, every first
    page, then the others coarsest first (`begun`, `Shelf::in_pages`). A damaged page is refused, earlier ones still read;
    `imported` recooks.
  - Older models are whole (`with_no_pages`), for packs; the library recooks.
  - The triangle codec rotates triangles, so each rotation is stored in two bits, or finest clusters would not be the mesh to the
    bit (`render.md`).
  - A piece the codec cannot keep is kept another way. Expansion is capped by `MOST_OUT_OF_A_BYTE` per step and in all.
- **Textures are read a level at a time** (`texture/apart.rs`, `Library::texture_since`, `Since`): a sealed index with per-level
  digests, then levels **coarsest first**; lengths follow from size and coding, never stored, and are checked against the file
  before allocating. Old one-piece ones are read whole, stepped and rewritten, except in packs.
- **Eight shelves** (`Shelf`): `models` (also drawn-along parts, `along.md`), `textures` (named by models), `pictures` (cooked for
  themselves, kept apart or they look orphaned; `Library::picture`, `Library::levels_of_a_picture`), `portraits`, `panoramas`
  (`Library::levels_of_a_sky`, `PANORAMAS_COOKED_AS`), `surfaces` (`Library::worked_surface`, `SURFACES_WORKED_AS`,
  `materials.md`), `sounds` (`Library::sound`, `SOUNDS_COOKED_AS`, `sound.md`), `notes` (`NOTES`), with `desk` for compiling and `laurus-vk`'s `pipelines`. Nothing is written into a pack.
- A portrait (`PORTRAITS`, `Library::portrait`, `keeps_a_portrait`, `portrait_in`, `PORTRAITS_DRAWN_AS`) is a PNG so it uses the
  fuzzed reader; named by the model's name (`name_of_a_model`, no cook). The runtime draws it (`scene.md`); skies' here
  (`Library::portrait_of_a_sky`).
- Stored files begin with the cook versions; older say zero. Later steps keep these numbers first.
- Writes go beside, sync, rename (`write_whole`, `write_through`).
- Read data is checked for sense; names over `LONGEST_NAME` are cut at import so what is kept is readable.

### Sweeping

`Library::stale` lists and `Library::swept` frees (`library/sweep.rs`, `laurus sweep`). The library serves all projects and no
file says whose.

- Older cook version goes at once; newer or unsaid by age, as another build may read it.
- A texture stays while a kept model names it, else goes (`NamedByNothing`); a changed model's old version goes by age.
- Age is the modification time, set on read once per `MARKED_AGAIN_AFTER` (access times are unreliable).
- Unreadable (`Unreadable`) goes at once, unfinished after a day.
- **Nothing else goes within a day of use** (`A_DAY`): textures are written before their model. Models, panoramas and portraits go
  first, each only if unused since listed, then the rest is judged anew.
- Portraits, panoramas, surfaces and sounds are judged as pictures; notes go when idle, unreadable or once neither their panorama
  nor portrait stays (`NamesNothing`), and never keep a sky.
- Only regular files with our name and header on the eight shelves; links neither followed nor removed; a folder with no shelf or a
  link is `NotALibrary`.

## What is done to a file as it is brought in

`brought.toml` in any folder says it for the files there and below (`tailored.rs`: `Rules`, `Rule`, `Tailored`); nothing is ever done
to the file itself.

- Eleven things may be said (`Field`): `mono`, `silence_under`, `loops_over` of a sound; `most_across`, `turns_green`, `as_numbers`
  and `packs` of a picture; `scale`, `turned`, `leaves_out` and `clips_a_second` of a glTF, GLB, OBJ or FBX model. `Field::suits`
  tells by extension what each means something to; asked of any other file it does nothing and `laurus check` says so.
- **For each field the nearest folder that says it holds, and in one file the last rule** (`Around::said_of`). Looking up ends at the
  folder of `project.toml`. A file within a pack is told nothing: what was asked of it was done as the pack was made.
- `named` is a path within the folder: `*` within one name, `**` over folders (`tailored/pattern.rs`). Matching goes back to the last
  star alone, so its cost is a product of two lengths.
- **What is amiss is kept, told and passed over** (`Rules::amiss`): an unknown key or a number out of range stays in the file as
  written when the editor writes it again, and the other rules hold. A file that is not one at all is refused.
- **A model's scale, turning, left-out nodes and clip thinning** are applied once in `gltf/made.rs`, so every format shares them:
  - `scale` (`SMALLEST_SCALE` to `LARGEST_SCALE`) and `turned` (`[x, y, z]` degrees in `-FURTHEST_TURN` to `FURTHEST_TURN`, `YXZ`
    order) sit on an unnamed root node above the document's roots (`root_of`) before anything is derived, so skins, morphs and clips
    keying a root node all follow;
  - `leaves_out` drops nodes whose name matches any `Pattern` and all beneath them, except joints of a staying skin (which lose
    their mesh alone) and their ancestors; leaving out everything is `AllLeftOut`, and unmatched patterns are told by `laurus check`
    (`nodes_of`);
  - `clips_a_second` (`FEWEST_CLIPS_A_SECOND` to `MOST_CLIPS_A_SECOND`) thins tracks, morph weighings and dials closer than the rate
    by sampling the curve (`Clip::thinned_to`), keeping first and last keys and never adding any.
- **A picture is held to a side by leaving out its finest levels** (`Texture::held_to_as`), made as for the whole one: halved in
  linear light, coverage and roughness as ever, a power of two staying one. Blocks that come without a level that fits are unfolded.
- **A picture's green, colour reading and packing** (`Asked`): `turns_green = true` flips green (`255 - g`) before levels are made
  only where read as a normal map (unfolding blocks if needed); `as_numbers = true` reads a colour picture as plain numbers (no curve,
  no primaries) and `false` reads plain numbers (`Role::Data`) as colour, never touching normals, roughness or occlusion; `packs = false`
  keeps raw four-byte texels (`Coding::FourCurvedBytes` for colour, `Coding::FourBytes` otherwise, roughness in green).
- What does something is in the name (`name_held_to`, `name_tailored` over the name it has without; `what_is_asked_of_a_model` on a
  model's parts only where active), so nothing else is cooked again. A model's linked pictures bring it into its own name
  (`what_is_asked_of`); one drawn out of several is held only where all are.
- **`most_across` is left alone where texels are counted**: sheets and tilesets (`Cells` but `Whole`), Aseprite, heights and holes,
  skies, and pictures of the interface, which are not cooked. `laurus check` also tells where `turns_green`, `as_numbers` or
  `packs = false` does nothing for a named picture.
- A pack holds a tailored picture under the name it has without a rule (`Cooked::unheld`), beside its source, so a game finds it with
  no rule at hand; a project that takes the pack in takes the cooked picture straight from it (`Library::picture_of_a_pack`), cached
  by its entry's length and chunk digests so later openings stream from the library without reading the pack's picture.
- **An export and a pack hold what was made and no `brought.toml`** (`cooked_for_a_pack`): a model or a sound under its own name in
  place of its source, a picture as said above. Where two names hold the same picture asked to be held differently, the larger is kept.
  A sound that cannot be made goes as it is.
- **Followed**: what is asked of a file is part of its `Stamp` (`scene.md`, *Files written again*), so a rule written, changed or taken
  out has the files it is for read again and no others.
- **Rules that go along with a moved file**: rules without a star that name a file or a file within a moved folder are respelled in
  place (`Rules::names_anew`, keeping their position, fields and unknown keys) where the file stays under that `brought.toml`, or
  taken out and appended (`Rules::hands_over`, farther folders first so the nearer rule still holds) into the destination folder's
  `brought.toml`; `Rules::touches` checks whether a file is named. Starred rules stay as they are.
- `Around` remembers the folders it looked in and is made anew for each look around; a broken file is logged once.

## Packs

- **A pack is one file read as the folder it was made from** (`pack.rs`, `files.rs`): a path through `.laurus` goes inside.
  Readers of project files use `files::{is_file, read, opened, when_written}`; only settings, saves and library go to disk.
- Header, files, index: the index is the last bytes of the file, so that what a change does to it moves nothing. The header
  digest covers the index, the index says where each MiB lies and digests it, so opening reads only the index and no unchecked
  byte is returned. A reader refuses chunks that overlap or leave the data, and data that does not end where the index begins.
  Version 1 and 2 had the index after the header and summed offsets; `with_places` steps them.
- Each MiB is independent LZ4 if it shrinks; stored bytes are checked first and decoded into exactly the remaining space; an
  unreachable length is refused (`MOST_ONE_BYTE_DECOMPRESSES_TO`). `with_stored_lengths` migrates the old index.
- A packed model is cooked, textures under `cooked/textures` of its own pack (`Library::of_the_pack_around`); `imported` imports
  nothing. An export leaves out `links_of`.
- `Pack::written_with` packs in-memory things, as a manifest.

### Packs written over an earlier one

- A pack depends on the names and bytes given it, in their order, and nothing else. `Pack::written` and `written_with` (so
  `laurus pack`) lay chunks one after another.
- `Pack::written_after` (an export) keeps each chunk whose stored bytes and length the pack at that path already holds where it
  lay (`laying.rs`): under its own name and number first, else under any, so a renamed file is not sent again. What is new goes
  where its old version lay, else into the smallest hole that takes it whole, else at the end. Holes are zeros, and past one in
  `HOLES_AT_MOST_ONE_IN` of the data the whole is laid anew.
- **The earlier pack is only a hint of places**: its index is read as any pack's and every byte written comes from the source.
  One that is broken, hand-made or newer is passed over (`Earlier::PassedOver`), never a failed write. The old file is replaced,
  not written into.
- `Moved` counts bytes of the new file that differ from the old at the same offset, and the aligned MiB holding any, which is
  what a shop's difference sends again. Measured exporting 300 files and 20 MB, one of them 6 MB: before, a small change moved
  18.6 MB (19 of 20 MiB), a large one 13.8 MB and one file more 20.8 MB (all 20); now 70 KB (3), 6.8 MB (10, the large file and
  the hole it left), 56 KB (3) for one more and 42 KB (2) for one fewer.
- A kept layout breaks the name order files are read in. After ten updates of 400 files and 31 MB, 119 places in name order
  were no longer next to the one before (1 from scratch), holes were 1.8 %, opening took 142 µs against 137 and reading every
  file 16.1 ms against 17.1, from the system's cache; a cold disk was not measured.

### Packs laid one over another

- `files::lay` (`Laying`) lays packs at a place; lookups try the last laid first, then below. Projects use `packs/<name>`, games
  lay additions over their pack (`scene.md`).
- Below that place it is the pack (`pack_around`): read only, unwatched, cooked, and no path leads out.
- Listings ask all layers at once (`files::names_in`, `names_under`; `motion.md`, `sound.md`).
- Laying replaces; a pack that cannot open is returned as error and left out. Laying again reads it anew. `laid_over` says what
  lies where.

### Files a program carries

`files::carry` lays `Shipped` files compiled into a program (plain or one LZ4 block) as a folder on no disk, read as a pack is,
inflated whole on open. The editor's samples (`scene.md`, *Samples*).
