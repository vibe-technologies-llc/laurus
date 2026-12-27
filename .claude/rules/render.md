---
paths:
  - "crates/laurus-render/**"
  - "crates/laurus-vk/**"
  - "crates/laurus-shader/**"
---

# The renderer

A loaded world is drawn, path traced, reconstructed and mapped to the display; a window with no
scene shows a calibrated test pattern. What is said here and not yet built is the decision its
code is written against, and the order of work is `docs/ROADMAP.md`.

## The frame

1. **Geometry is rasterized, with deferred texturing.** The raster pass writes visibility
   (which triangle of which instance covers a pixel, and depth), not shaded attributes. A
   second pass reads it, fetches the vertices and textures, and fills the G-buffer. A material
   is evaluated once per visible pixel whatever the overdraw, and no pre-pass has to agree
   with a shading pass bit for bit.
2. **Lighting is path traced from the G-buffer**, or rasterized from it where a project asks
   (*Rasterized lighting*). The G-buffer is the primary hit, so no primary ray is traced; traced,
   direct light, shadows, reflections, indirect light and emission all come from rays leaving it,
   with no shadow maps, no clustered light lists, no probes and no screen-space stand-ins.
3. **The traced signal is reconstructed**: reused across pixels and frames, denoised, and
   upscaled where the output is larger than what was traced (`upscaling.md`). What a view asks of its lens and shutter is
   done to that, sharp as it is (*Through a lens*).
4. **Display mapping is last** and dithers what the target quantises (`color.md`).

**A device without hardware ray tracing is refused at start with an error that says what is
missing**, rasterized lighting or not: running it on such a device, with no structures built, is
still to come (`docs/FEATURES.md`). Hans's raster lighting is what most of its renderer rules
guard, so what it learnt of probes is read before those are built.

## What the renderer is fed

- **A `World` is what is loaded, a `Scene` is what stands in it this frame.** A `Loader` takes
  texels, materials and shapes and gives each a number; a scene is `Placings` of meshes, lamps and
  a sky, borrowed for one frame, and an `Eye` is what one view remembers between frames. The
  renderer never learns where any of it came from.
- **A mesh may come in parts and with a hierarchy** (`Part`, `Loader::meshes`): the parts are what is traced and placed, the
  hierarchy what is drawn (*Drawn by clusters*). Parts that do not add up to it are refused (`PartsAreNotTheWhole`).
- **A `View` may be flat** (`Flat`), for a scene seen straight on: `View::drawn` is the eye every pass is given, stood
  far back with a narrow field, and the haze and the sun's cascades leave out the air it stands back over (`2d.md`).
- **A `View` says its own grade** (`Grading`, *Display mapping* in `color.md`), so each eye wears that of what it looks through. It is no part of what
  an eye remembers having seen (`Looked`), so one that changes starts no light over; an eye at rest is drawn anew by it
  (`another_eye_wears_the_grade_of_its_own_view_and_is_drawn_anew_when_that_changes`).
- **A grading table is named by who feeds it** (`TableId`) and lies in the heap, three numbers a node (`Loader::table`). A view that names one the world
  does not have is graded without it. A parcel that brings a table again takes the name over, and one let go takes only
  what it still holds; `stands_in_for` lends a name the table shown before until its own is here
  (`a_table_stands_in_for_one_that_is_coming_and_is_gone_once_it_is_let_go`).
- **What is loaded comes and goes in parcels.** A `Loader` made by a world fills a `Parcel` on any
  thread; `take_in`, `redress` and `let_go` are the world's, between two frames
  (`a_world_takes_in_redresses_and_lets_go_of_what_is_loaded_while_it_is_seen`). A mesh's number is
  never given twice, so a stale one is refused and not mistaken; a material's is, since the table
  of them is a `Ledger`, written between two frames.
- **One of many may wear materials of its own** (an outfit, `world/outfits.rs`): `puts_on` writes some materials of a parcel
  anew under other numbers and gives each mesh that wears one a double that shares its corners, its structure and its
  clusters, `alters` rewrites them where they lie and `takes_off` drops them; the parcel's own stay as they were
  (`an_outfit_changes_what_one_wears_and_leaves_the_others_as_they_are`). So a changing colour costs a row of the table and no
  word in a material or a placing. An outfit has the textures of what it stands in for, streamed with them, and goes with its parcel.
  What a structure and a tree of glowing triangles are made for is settled at the load: a mesh that will let light through
  or glow is loaded as if it did (`Model::materials_at_their_farthest`) and redressed to how it rests.
  **An outfit may be lent instead** (`puts_on_what_is_lent`): its doubles wear materials that another parcel holds, textures and all, so one row
  is worn by meshes of many parcels and `redress` of the lender is seen on every one. When the lender goes first its doubles wear their own
  again (`a_mesh_wears_a_material_of_another_parcel_as_long_as_that_is_there`). What fades by holes or by glass, or is glass of another colour,
  has every kept map of a lamp's shadow drawn again as it changes (`redressed`).
- **A placing keeps its slot until it leaves it.** `Placings` are stood, changed and left, not listed anew a frame;
  each change turns a page, so whoever knows the page it saw (`Edition`) is told what has changed since
  (`changed_since`), and a copy that goes its own way is of another lineage and told whole. The lowest slot left
  is taken again, and what took it is told from what stood there, so nothing shows or moves as the one before it
  (`however_they_come_and_go_a_slot_shows_what_stands_in_it_and_never_what_did`).
- **The device holds what stands, and only what changed is sent** (`berths.rs`). An `Eye` keeps a table of a `Berth` a slot,
  `sent` writes the changes into it where it lies and sets aside where each stood, and `placed` writes from it every
  `Instance`, every record of the top structure and every box of the frame: before is now for all but what changed,
  so motion is exact and ends with the frame a thing stops in
  (`what_moved_is_seen_to_have_moved_and_to_stand_once_it_stands`). A table outgrown is copied on the device
  (`resettled`). Where nothing moves nothing is sent, and the processor walks no placings, lights or meshes
  (`a_frame_sends_only_what_came_went_or_moved_and_nothing_where_all_stands_still`): what they add up to is
  kept while the same meshes stand (`Known`), the lights while none of them changed (`Lighting`), the bodies while no page
  was turned, and what holds the bottom structures alive is the world's own `Bottoms`.
- **What few meshes have costs the others one test of a word** (`beside`, of an `Instance`, its `Berth` and a crowd's
  `Detail`): a `Shape`'s `besides` go into the heap as a stream of their own, a word that says what is in it before
  them, and a mesh without them has `NOTHING_BESIDE`. Wherever a material is read for a hit it is `tinted` by the
  colours there, so the G-buffer, every bounce, a pane a shadow ray crosses and the alpha a ray, a cut and a silhouette
  ask for all agree
  (`the_colours_of_corners_multiply_what_is_scattered_seen_straight_and_in_a_mirror`). Bending moves
  corners and not their numbers, so it knows nothing of this.
- **A texture is read by the set its material says** (`Sets`, three bits a use in the flags): `Laying.by` gives the
  coordinates and the level of that set, from the same triangle and the same width
  (`every_use_of_a_texture_is_read_by_its_own_set_at_the_level_that_set_asks_for`). The colour is always read by the
  corner's own, so what cuts looks in one place. No shader knows of a texture a model moves or turns: that is in the
  coordinates (`asset.md`).
- **How often a material repeats its pictures and how far it moves them is in its row** (`Laid`), since a project's own is laid on
  meshes it shares with others: `textureAt` lays the corner's own pair as it is read, so holes, pixels, rays, lamps' shadows and
  light alike find it (`a_material_lays_its_pictures_as_often_and_as_far_on_as_it_says`,
  `holes_are_where_a_material_lays_the_picture_they_are_cut_by`). What a mesh has beside that pair is not moved.
- **A picture of occlusion darkens what is scattered and what is reflected alike** (`openToTheLight`), by its red and as much as the material
  says (`what_a_picture_says_is_shut_off_from_the_light_is_darker_by_as_much_as_it_counts`). Light that is traced finds what
  the mesh itself shuts off, so this is for what only a relief shows, and only a person puts it there: a model's own is not read.
- **What a surface reflects is its index's, by a strength and a colour** (`Reflects`), worked out as the material is
  written where no texture has a say and all channels are alike. Otherwise `REFLECTS_IN_COLOUR` sends the shader to the end of the
  `Material`, which nothing else loads, and the difference is added to the plain answer: as one interpolation between
  three unlike numbers the driver rounds every other surface another way. Edge on a surface with any strength still
  reflects all, as `reflectedHead` has it. Where light goes through a material its index alone speaks, since the index is
  read back from what it reflects; a ground's covers do the same.
- **Everything the shaders see is relative to the camera.** A `Placing` is a `DVec3` and a matrix. A berth has its
  place as a cell of a metre and how far into it, with what undoes the grid folded in, and the eye's is said
  the same way, so the device subtracts whole numbers and nothing is rounded by how far from the origin it is.
- **A mesh with holds or morphs is bent where it is drawn** (`Bodies`, `bent.slang`): a `Placing` with a `Pose`
  has corners of its own in the heap, in two places by turns, so what was drawn the frame before is
  still there and the motion of every pixel is its corner's own (`cornersBefore`). One that did not change its pose is
  not bent again. Its grid is the
  box the joints' reaches may fill in that pose, so it is never found by reading corners. Every
  ray, light and pixel reads those corners as any others; nothing downstream knows of bending
  (`tests/posing.rs` holds a posed mesh to one made in that shape).
- **A mesh of a hundred morphs costs those that weigh something.** What its morphs do to its corners is loaded once
  (`morphed.rs`): a block of thirty-two corners says in a mask which of them a morph moves and how many it moved before
  them, so a corner finds its shift by counting bits and what is not moved takes no room. A `Pose` has a weight a morph
  (`Pose::weighed`), and only those that are not nothing are listed for the shader, which adds their shifts to a corner
  before its joints move it. Each says how far it takes the corners of each joint, one way and the other, and that times
  its weight widens that joint's reach, so the grid holds what any weight may do and it is still not found by reading corners.
  A mesh with morphs and no holds moves as with one joint that stands still. `tests/morphing.rs` holds a morphed mesh, its
  shadow and its mirror image to one made in that shape, by paths and by raster.
- **Joints are blended as matrices**, as glTF asks, and a `Pose` may keep the volume of what twists between them by a share
  (`Pose::keeping_volume`, `volume.rs`): each joint is taken apart into a turn and a stretch about where it stands at rest,
  the turns are blended as dual quaternions and the stretches as matrices, and the share says how far a corner goes from
  the one blend to the other. Such a blend swings outside what its joints reach, so the grid is widened by as much as two
  joints that hold a corner together may be apart in this pose and as differently turned
  (`what_joints_turn_between_them_bulges_no_farther_than_is_said`). It is not the way of glTF, so it is asked for.
- **What stands in the thousands is a `Crowd`**: a bed of `Sprig`s loaded once (`Loader::bed`), worn by a mesh in
  several `Details`. The processor only says how many of a bed stand, from how near the bed is; `strewn.slang`
  then writes each of them, its instance, its record in the top structure and its box, and picks its detail by
  its own distance. From there on it is judged and drawn as a placing is (*What is drawn*).
- **A crowd thins with distance and keeps covering as much**: a sprig is there while `all_within` over its distance is
  more than its `goes_at`, shrinking away just before, and what is left stands wider, up to `widens_to`
  (`a_crowd_thins_with_distance_and_what_is_left_of_it_stands_wider`). Wind bows it by a shear of its instance, with
  the bow of the frame before beside it, so its motion is exact.
- **A body has a bottom structure of its own, refitted each frame** and built again once
  `MOST_REFITS` have loosened it, one a frame at most so it never falls on one frame. A body nobody
  places gives back its room.
- **One table for the whole frame.** `Frame`, the instances, the materials and the heap are the
  same four bindings in every program that looks at the world (`shows_the_world`); what is
  written once and read by many passes is a `Shared`, and a table that stays and is changed by the
  processor is a `Ledger` (`reads_ledger`).
- **Smoke, flames and sparks are `Emitter`s**, laid over the light and under the upscaler, lit by either way of lighting
  (`particles.md`).
- **A light is a number**: every triangle of every placed mesh that glows, then every lamp
  (`lights.rs`). The numbers stay while the same things shine, however they move or flicker, so what
  was remembered by them is kept.
- **The lights are a tree** (`Boughs`): each bough is a sphere about what shines in it, how much that is and
  the cone it shines into. One stands over every lamp and glowing mesh and is made again as they move,
  split anew only once it has grown loose, and left alone while none of it changed; each glowing mesh has one over its triangles, made as it is
  loaded and kept in the heap. A body that glows has a tree of its own, split as the resting one and grown again by
  `bent.slang` as it bends: the boxes and areas its triangles have now at the leaves, then six levels of parents a
  dispatch, in steps `Graph::bend` runs one after another (`Bend::then`) before it refits. So its triangles are drawn as
  those of a mesh made in that shape would be
  (`what_a_glowing_mesh_lights_is_as_quiet_once_bent_as_if_it_were_made_so`). How much the whole of it gives is only
  reckoned on the processor, from how its joints stretch the area each holds and what a morph adds (`Areas`): that
  says how often it is drawn and never how bright it is. They are said from a place near the eye and not from the eye, so nothing is
  sent while nothing moves.

### Light that seeps

Light that enters some stuffs turns about beneath and leaves at another place of the same thing. A `Material` may say a `Seeping`: the share
of its scattered light that does so, how far it gets in metres in red, green and blue, and how much it goes on ahead at each turn, each
times a picture. What comes back is the material's own colour. No stuff is known by name here: these numbers are all there is, any of them holds, and a
name belongs in a material file of a project.

- **It is walked, not looked up in a profile** (`seeping.slang`). The colour a wide flat piece is to give back is turned into how much is lost at a turn,
  and light walks from the place it entered through the triangles of the thing itself, eight steps, the first four as much ahead as is said and then evenly.
  What is still within goes on along a chord to one of the two faces it lies between, as often as light spreading between them would come to
  each, and keeps what it would have left: the arithmetic for a slab, a ball and one flat face, mixed by how the two faces lie to one another (`roundnessBetween`). So a
  long walk costs no more than a short one, and nothing white is lost. Through what is many times thicker than light gets it spreads a small light a little too wide: a lamp
  8 cm behind a slab twenty times as thick was about a fifth too dim in the middle and too bright at the sides against a walk of 400 steps.
- **A profile was measured beside it and passed over.** Burley's, sent out on a disc and found by a ray along each of three axes, holds for what is flat and
  endless. In an even glow a white cube was 3 % too bright by it, a slab twice as thick as light gets 18 % and thinner ones 59 and 87 %, where the walk was within
  0.01 %. One sample of it spread 1.03 to 1.75 of its mean with a lamp in front, the walk 0.49 to 1.10 (2.35 in the thinnest slab); with the lamp behind, 1.8 to 12.9 against 0.4 to
  10.2. The walk takes 1.7 times as long, 1.8 to 6.5 ms a frame of 512 by 512, traced and all, so it is even or better for the time as well, and it alone knows of
  thin parts, corners and light that goes ahead. The profile is kept where there is no path: by raster.
- **It holds from far below a pixel to farther than the thing is thick.** Under an eighth of a ray's width the share fades, and under a thirty-second it is the plain
  surface to the last digit (`light_that_goes_no_farther_than_a_grain_leaves_as_from_a_plain_surface`); nothing gets farther than 60 m.
- **It leaves by the thing it entered by**: rays within ask only for what light seeps in (`LETS_LIGHT_SEEP`) and pass over every hit of another thing, told by who it was
  placed for (`isOfOneThing`), so two that touch are apart (`light_never_seeps_out_of_one_thing_into_another_that_touches_it`: under 2 % of what one thing would show) and the
  meshes of one model are one. A shell within a shell is gone round, and a sheet with no far side is as deep as it is wide
  (`light_leaves_an_open_sheet_as_it_would_what_has_no_far_side`, within 1.5 % of the same closed).

How true it is, by the tests that hold it, none of whose numbers are a known stuff:

| | traced to the end | played | by raster |
|---|---|---|---|
| white in an even glow, or under an even sky (`a_white_stuff_cannot_be_told_from_an_even_glow_however_far_light_goes_in_it`, `a_white_stuff_is_as_bright_by_raster_as_the_even_sky_it_stands_under`) | 0.2 % | 2 %, walked 3 % | 2 % |
| about the edge of a shadow (`light_about_the_edge_of_a_shadow_goes_as_far_as_worked_out_by_hand`), as shares of the lit side | 0.02 of a walk of any length worked out on the processor | 0.06, and 0.15 within two pixels of it | 0.03 of the profile's own integral, itself within 0.04 of the walk |
| a ball, against the same by hand (`what_is_round_gives_back_as_much_more_than_what_is_flat_as_worked_out_by_hand`) | 0.04, found within 0.007 | 0.04 | |
| in a mirror (`what_seeps_is_in_a_mirror_as_it_is_seen_straight`) | 1 % | 12 % | |

- **What is thin is brighter from behind, and the colour that gets farthest longest**
  (`what_is_lit_from_behind_shows_it_where_it_is_thin_and_the_colour_that_goes_farthest_longest`), under all three.
- **Every path does it** (`maySeep`): the one from the eye settled, bounces, mirrors, probes. At each surface it goes within by chance, as often as its light is of what the surface scatters, and is scattered
  from where it leaves as from white. It costs no bounce. Shadow rays do not go through: light behind a thing is found by who walks to its far side.
- **Played, the first hit's is told apart** (`seeped`): what stays on top is lit, reused and filtered as any surface's is, in `Diffuse` with what seeps taken out of it. One path a turn walks within,
  is lit where it leaves and written with the colour of the place taken out and with how far aside it left, so eight taps about a pixel no wider than 0.4 of the way each colour gets (`seepedAround`) clean it.
  What left farther aside changes more slowly over a surface and is gathered by itself, twice and four times as wide (`RINGS`): a flame's light down the side of a candle, which few
  paths find, was a blotch by one width for all. So
  a picture on the skin of a thing stays as sharp as it is while light beneath goes softly. It joins the scattered light after that and
  goes through the same denoiser, under one albedo with both in it (`diffuseShareOf`). A vendor's guide for skin is that picture.
- **In the G-buffer it is a picture more, of 64 bits** (`seepings`): 9 bits of how far in each colour, doublings from a micrometre, 5 of how far ahead, the roots of what comes back in 24, 7 of the
  share. Like a sheen's it is a pixel wide where nothing loaded has any, and it lies in the same second row.
- **By raster it is spread over the screen** in three passes that run only while something seeps: `sunk` works out what enters, `risen` spreads it, `surfaced` cleans and lays it on. `sunk` sends one ray through the thing and lights both ends: what falls in front comes
  back and what falls behind comes through by the two-stream sums of a slab that thick (`Passage`), which add up to one for white. `risen` takes Burley's profile, eighteen taps drawn evenly from its three colours
  on the plane of the surface, with those of another thing passed over.
- **A world without any runs programs with none of it in them** (`KNOWS_NOTHING_THAT_SEEPS`, `Wandered`, `Uncommonly`), is the same to the bit, and the same but for rounding beside a thing that has some
  (`what_nothing_seeps_in_is_the_same_to_the_bit_and_to_a_rounding_where_another_lets_it`). Whatever follows paths further (`traced`, `bounced`, `glinted`, `fogged`, `basked`) has the
  walk in an entry of its own (`seepingMain`, `LIGHT_SEEPS`), made beside the one without (`Wandered`, `Walked`). **A constant given to the pipeline is not enough for a ray query**: Mesa's RADV puts by a stack
  for each query a program names, 2 KB of what a group shares, before it leaves out a branch never taken. The walk's, never asked, left room for two waves of `glinted` at a time instead of five, and it took a third longer.
  For the same reason the steps of the walk and both ends of its chord are cast from one place in one loop (`wanders`). Programs joined with materials' code always have the walk in them.

What it costs, on a Radeon RX 9070 XT at 2560 by 1440 walked through, in ms a frame beside other work, before there was any and after. Where nothing seeps: `scenes/bistro.toml` 72.7 and 72.4 traced, 12.6 and 12.5
rasterized; `scenes/bistro-fog.toml` 84.8 and 85.0 traced; `scenes/fabrics.toml`, which has sheens, 10.1 and 10.1 traced, 2.46 and 2.50 rasterized. `scenes/skins.toml`, against the same with nothing seeping in its materials:

| | `seeped` | `bounced` | `lit` | `sunk`, `risen` and `surfaced` | in all |
|---|---|---|---|---|---|
| "All of it", traced | 0.55 | 1.04 to 1.43 | 2.19 to 2.52 | | 10.9 to 12.1 |
| "The marble", close, traced | 1.09 | 1.28 to 1.82 | 2.30 to 2.74 | | 11.8 to 13.7 |
| "All of it", rasterized | | | | 0.28 | 2.69 to 2.99 |
| "The marble", close, rasterized | | | | 0.57 | 2.98 to 3.34 |

- **Not there**: where light leaves, a material of code is asked neither for its normal nor for its numbers, only where it enters: the corners' own normal and the material's own relief are used. By raster what is off the
  screen or hidden is not spread, and light comes through the way the surface faces and no other. What a mirror played shows of it loses about a tenth, as what is smooth mirrors is repaid by no filter. There is no layer
  within that differs from the rest, such as bone under a hand.

## The path tracer

- **`visible` and `cut` write which triangle of which instance covers a pixel; `surface` reads
  it back** and evaluates the material once, with the texture's footprint taken from the
  neighbouring rays. Only `cut` reads a texture while drawing, and only for what has holes.
- **`traced` starts from the G-buffer** and gathers the sun, the lights and the sky at every
  surface a path meets. A lobe's ray that finds a light by chance and a ray aimed at it are
  weighed against each other (`heeded`), so light is counted once however it was found.
- **The lights are drawn by what they may give where they are drawn for** (`drawnFor`): down the tree, at
  each parting by power over distance squared, how the surface faces it and whether the cone reaches, so
  a place among ten thousand lamps asks the few beside it
  (`among_ten_thousand_lights_a_place_is_lit_by_those_that_reach_it_without_sparks`: the spread of sixteen
  frames fell from 177% by power alone to 7%). Of several candidates, each from its own part of the
  chances, one is chosen by what it would give there. A bough gives nothing only where none of it can
  reach: a guess of nothing where there was light would lose it. How likely a triangle was to be drawn
  is asked of the tree again for light found by chance (`shareOfTheTriangle`), but not where chance would
  hardly ever find it (`isSeldomFound`), which spares most of the asking.
- **A ray carries a width**, so a hit far along a rough path reads a coarse texture level.
- **A rough surface gives back all the light that went in among its facets** (`wholeOf`, `brightened`). What leaves its lobe at
  once is less than what came, the more the rougher it is and the more slanted it is seen: the rest met another facet and
  leaves after more of them. How much is lost at once, and how much of what leaves is reflected as an edge, are the integrals
  of that very lobe, its masking taken at both heights together, fitted over roughness and slant to within 1 % of the light
  (`lostAmongFacets`, `reflectedAsAnEdge`; a dielectric's few percent to within a twentieth of them). They belong to
  one lobe: changed, it needs them fitted anew, and a fit made for another masking left rough metal a quarter too bright
  seen straight and three quarters seen aslant, which raster never shows, since it divides by the same sum it multiplies by.
  What is lost is laid over the lobe again, dimmed once more by each facet it met, as if from every one after the first it left
  as often as the root of what leaves at once. That is within 5 % of a walk among facets, where counting one facet more
  and no others gave rough gold up to a seventh too much. `what_reflects_all_light_cannot_be_told_from_an_even_glow_however_rough_or_slanted`
  holds metal and paint to 1.5 % settled and 3.5 % played, still and walked, and
  `a_metal_that_keeps_some_light_gives_back_what_a_walk_among_its_facets_does` the rest to 4.5 and 6 %.
- **A surface smoother than its triangles casts its rays from the surface it stands for**
  (`bulge`): the place is lifted to where the normals say it is, or a coarse curved mesh is
  covered in black facets where the light grazes it. A pixel of a coarse cluster leaves from the finest triangles
  (*Drawn by clusters*).
- **A pane passes light straight on, a solid bends it** (`Inside`): a glTF material with a
  thickness is filled, any other that transmits is a pane, one sheet standing for both its faces.
  Rough glass of either kind scatters what it passes (`intoASolid`, `throughAPane`). What a
  surface reflects comes of its index; inside a solid it is the exact share and whole past the
  critical angle (`reflectedFrom`). Blended materials are cut away by chance, so all of it is one
  path and needs no order. Which side a triangle is seen from is told by its normals, so a solid
  is closed and faces out; an open sheet that is filled is water without a floor (`water.md`).
- **A path knows what it is inside of** (`Ray`: `inside`, `absorbed`), so what stands in water is
  dimmed by the water before it. A solid within a solid is bent as if it stood in air, and water within water is one (`water.md`). Crossing
  glass and being reflected inside it cost no bounce, up to `MOST_PASSED_FREELY`.
- **Light through glass is counted once.** A shadow ray goes straight through, dimmed by
  how much lies between entering and leaving (`Dimmed`, in whatever order the crossings come, which
  needs each told of once), and a path that crosses glass keeps the density it last
  scattered with, so the two share the light as they do with nothing in between. Light gathered by a
  solid's shape into a bright patch is therefore not shown. A face seen from inside is lit by
  its own path alone (`mayBeLitFrom`). The `glass` tests hold all of it to arithmetic.
- **A leaf scatters a share of its light on its far side** (`Material::lets_through`): what is matt of it is parted
  between the side the eye is on and the other, one colour for both, so nothing is gained or lost
  (`a_leaf_in_a_room_that_glows_evenly_cannot_be_told_from_the_room`), and a path that leaves behind has been scattered,
  not let through: it costs a bounce and a shadow ray still stops at the leaf. Whatever asks which side light may come
  from asks the `Surface` (`mayReach`, `leftToward`, `stands`), and how much of it comes is asked of `diffusedToward`
  alone. `a_leaf_shines_on_either_side_by_the_share_of_the_light_it_lets_through` holds a lamp, a glowing square and the
  sun to arithmetic, live and traced to the end. **A share of its directions is drawn evenly**
  (`SHARE_A_LEAF_SENDS_EVENLY`): behind a leaf no mirrored light keeps the density up where a direction grazes it, and
  one such path, used again by a blade turned another way, was a white speck in the grass.
- **The sky is computed, not painted**: transmittance (`passed`), light scattered more than once
  (`gathered`), the dome from where the eye is (`sky`), from eight heights for what paths meet, and the
  light in the air at each height (`aloft`) are small tables (`Charts`), made again only when the sky,
  the exposure or the eye's height changes. They are in photometric units and **in eight bands of
  wavelength**, not in three colours: ozone takes yellow light, and in three colours a twilight came out
  purple where it is blue. The air is said once, in `air.rs`, which gives the shaders their `Dome`. The
  sun is a disc with an angle, so its shadows soften, and shines by how high the place it lights is.
- **A sky may be a picture instead** (`PicturedSky`, `shared/pictured.slang`): what lies past everything, what a path ends in, what a
  mirror shows and what the nine terms and the probes gather are all read from it, at the level as wide as what asks
  (`picturedToward`), so one bright texel is no speck. What asks for wider than a texel of the picture kept to be read from afar is given that
  one (`pictureReadBy`, `asset.md`), whose light from every side is exact, and what looks sharply the compressed one
  (`what_gathers_the_sky_over_a_wide_angle_reads_what_is_kept_to_be_read_from_afar`). A `SkyPicture` names both by their parcel, and their slots are
  looked up a frame (`words_of_the_sky`), so either may be exchanged beneath it. A sun it had arrives apart (`PicturedSun`) and shines as
  the sky's own does, at the light it was found with: no air takes from it. What is far is hazed as thickly as by the computed air, toward the
  picture's own light over the horizon (`hazeOfThePicture`), and the picture itself by nothing. Clouds, moon and stars are passed over.
  A sky without one is worked out to the bit as if there were none to be had, which is why what draws the clouds asks for the haze of the
  air alone (`hazedByTheAirBefore`, `hazedByTheAirAlong`): they are never drawn with a picture, and a shader that may read one is rounded otherwise.
- **The eye is at a height above the sea** (`above_the_sea` and its own), and the planet is round to the
  air alone: the dome is spread about the horizon where it dips to, up to the edge of the air at 100 km.
  Heights are kept apart from the planet's radius, or single precision would lose them
  (`the_sky_is_as_bright_from_any_height_as_the_air_above_it_adds_up_to`, against a sum in the test's own
  constants: within 4.5% up to 11 km, 9% at 70).
- **What is seen through clear air is hazed by the air the sky is made of** (`haze.slang`,
  `shared/haze.slang`): the light of the air before the eye is summed over directions and distances to 400 km,
  so a ridge there is the sky behind it (`a_ridge_at_the_limit_of_sight_melts_into_the_sky_behind_it`,
  `far_things_are_hazed_as_much_as_the_air_before_them_adds_up_to`). It is laid on in `composed`, after the
  filters, so nothing of it is noise. A path sums what its own ray crosses (`hazedAlong`) from `aloft`, with the
  source taken at the middle: that is why a mirror and water show the same haze as a look
  (`a_mirror_shows_far_things_as_hazed_as_they_are`). Shadow rays to lamps are dimmed by it; light scattered
  aside between a lamp and a place is left out.
  The shadow of a mountain on the air before it is not taken away: that needs marching.
- **The nearest hundred metres of air hardly count** (`METRES_THAT_HARDLY_COUNT`), and under 25 m a path does not
  ask at all. They are a few parts in a thousand outdoors, and a room whose air were lit as the open
  sky is would glow.
- **In `gatheredAlong` the haze comes after `surfaceOf`**: before it, it stays live across the textures and `bounced`
  needs 256 registers for 240, a wave less at a time and 0.6 ms.
- **One body shines at a time** (`Heavens`): the sun while it reaches 10 km up, or the eye if that is higher, then the
  moon through the same machinery, so a night costs what a day does. The sun still lights the air as a
  second source down to 20° under the horizon, so a twilight fades and does not switch off.
- **A moon's light follows from where the two stand**: a full one gives a 400 000th of the sun's (14 magnitudes), and
  less by Allen's law of the phase (`share_of_a_full_moon`), reddened to 4100 K. Its disc is lit from the sun's side
  and as bright as its light says (`a_moon_shows_the_phase_it_lights_by`,
  `the_moon_lights_the_ground_as_brightly_as_it_is_measured_to`, within a fifth). It has no seas on
  its face and no earthshine.
- **Stars are made from a number** (`shared/stars.slang`): some 9000 down to magnitude 6.5, hashed by the cell of a
  cube they stand in, over a faint glow with a band across it. The renderer is told one rotation, from directions of the
  scene to those the stars are fixed in (`Stars`, `turned`), which the single stars go through and the band by its
  inverse. It says nothing of days. Together they give the ground a thousandth of a lux
  (`a_night_without_a_moon_gives_the_ground_about_a_thousandth_of_a_lux`). **Single stars never pass through the
  filters**: each is a soft dot of one width in pixels, wherever it is, drawn live by `starred` at the shown size and
  without the jitter once the picture is whole, where nothing else covers the sky
  (`stars_stay_where_they_are_and_as_bright_as_the_eye_turns`). Paths, and so mirrors, see only their mean.
- **Fog is a medium the paths pass through** (`Fog`, `shared/fog.slang`): as thick everywhere below
  a level, thinning by e every `thins_over` metres above it, so how much lies along a ray is an
  exact sum and nothing is marched. Every ray that reaches light loses what the fog takes, and a
  path may scatter in it and go on, turned by `forward` (Henyey and Greenstein). Where along a ray
  it scatters towards a lamp is chosen together with the lamp, by what that place receives
  (`fromTheLightsAlongTheFog`): chosen by the fog alone, the glow about a lantern was all sparks.
  It reaches no end sideways, so a fog that does not thin hides sun and sky altogether; a ray that meets nothing
  ends where the ground at the level of the sea would be (`metresOfNothing`), or a low fog seen from above was lit
  from beyond the horizon. Light out of it is hazed by the clear air before where it was met.
  `fog_that_takes_nothing_leaves_a_room_as_bright_as_its_walls` and
  `what_is_seen_through_fog_is_dimmed_by_as_much_of_it_as_lies_between` hold it.
- **`Murk` is the same medium in a place of its own** (`shared/murk.slang`), a turned box or a ball squashed as one likes:
  smoke in a room, mist in a hollow. It is full inside and thins smoothly to nothing over the last metres. Its core is an
  exact length and each of its two edges is summed in four panels, and the same panels say where along it a
  ray is stopped, so how much is seen through it and where light meets it never disagree
  (`what_is_seen_through_murk_is_dimmed_by_as_much_of_it_as_the_look_crosses`, against a sum of twenty thousand steps).
- **Where several murks and the fog lie on one ray nothing is counted twice**: what passes is the product of what each lets
  pass. A path draws a distance from each and is stopped by the nearest (`isMetFirst`). What hangs before
  the eye is drawn from one of them by its share and weighed by what the others take before it (`metAmongAll`), so half a murk
  standing in the other half is the whole one
  (`murks_that_stand_in_one_another_and_in_fog_are_one_murk_as_thick_as_all_together`).
- **A frame holds the `MOST_MURKS` nearest the eye**, written into `Frame` itself, so every program knows them and none is
  bound a table. Every ray that asks goes through them all. One that fills a hall costs 0.75 ms more than a fog as thick;
  without any, and without fog, nothing is asked.
- **Clouds are one layer of real height** (`Clouds`, `shared/cloud.slang`), a shell about the planet that bends down to
  the horizon, filled from pictures made here from a number: `weathered` says where a cloud stands and how high it grows
  (`bodyAt`), read twice, once aslant and shorter, so no tile is seen to repeat; `billowed` holds slices of a solid noise
  that eats into it. `covers` is the share of the ground beneath that has cloud over it, led through a curve measured for it
  (`share_of_the_weather`, `clouds_cover_as_much_of_the_ground_as_they_are_asked_to`). They drift whole, at twice the wind
  felt below, and so are the same again at the same time.
- **How much cloud lies towards the light is charted, not marched** (`shadowed`): two pictures about the eye, of 24 m and
  160 m a texel, seen along the light, each holding the thickness passed at 21 depths. They are held to texels of the clouds' own
  frame, so a drift or a step of the eye only slides them and they are made again when the eye leaves a texel, the light
  turns or the clouds change. Beyond both the mean is taken. Everything asks the same chart: the cloud for its own light, and
  `sunlightAt` for ground, water, fog and what a path meets, so a shadow lies under its cloud
  (`a_place_is_shaded_by_as_much_cloud_as_is_seen_from_it_before_the_sun`).
- **The light in a cloud is a model, not paths**: what comes straight, what is turned a little (both by Henyey and
  Greenstein), and the rest by the two-stream sum of a flat layer, lit by the mean sky above and the mean ground below. So
  both efforts trace the same cloud and only the reference marches it finer
  (`a_cloudy_world_is_as_bright_live_as_traced_to_the_end`). A light lower than `LOWEST_LIGHT` is taken to stand there: the
  clouds of a late dusk are lit from above and never from beneath.
- **The sky under clouds is darker than the sky over them**: `weighed` keeps the mean the layer lets through, and the
  clear air's own light is dimmed by it as far as it lies beneath (`leftUnderTheClouds`, `skyPast`), or a closed sky had a
  bright blue haze under it.
- **What the eye sees of clouds is marched at half of each side** (`clouded`) and laid on in `composed` with a tent of nine
  taps (`cloudsSeenBy`), which no history is needed for. What a rough path sees is read from a picture of the sky's half
  (`vaulted`); narrow rays, as of mirrors and water, and all rays from within or above the layer, march it
  (`a_mirror_shows_the_clouds_that_are_seen_without_it`). By raster a mirror reads that picture too (`skyMirrored`), so its clouds are softer than the eye's. Between clouds and fog the nearer is laid over the other whole
  (`throughCloudsAndFog`). Clouds cost 0.25 to 0.4 ms at 1920x1080; a scene with none binds blanks and asks nothing.
- **The meter counts clouds apart from the rest**: it holds a cloud 2.5 stops over the middle at most and otherwise
  reads what is not cloud, so a dark valley under a bright sky burns neither out; where less than a tenth of the view
  is anything else, the clouds are the picture (`a_meter_keeps_the_clouds_over_a_dark_ground_from_burning_out`).
- **`Effort` is what a frame spends**: bounces, candidates, and the brightest light from beyond
  the first surface may be, in what the meter shows as white. What the first surface receives and
  gives is never held down, so a lamp is as bright as it is. As played, what the limit takes is
  measured and given back (*Reconstruction*).
  `Effort::REFERENCE` is the ground truth, accumulated by `settled` for as long as nothing in the
  shot changes; `Effort::LIVE` is the window's.
- **A picture that settles is held down by one meter from its first frame to its last** (`metered`: its red is what the
  picture is shown by, its green what light is held down by). A meter counts pixels by their stops, and after a few frames of
  one path a pixel most are black, so it asks for a brighter picture, white means less light, and more of what is found is
  thrown away. Read again as the picture settled it opened little by little, and the arcade of Sponza grew
  brighter for as long as one looked. So `Studio` first plays the view for `FRAMES_PLAYED_TO_METER_BY` frames at half of each
  side, where the filters fill what one path a pixel leaves black, and what that meter says stays while the picture settles
  (`a_picture_that_settles_is_no_brighter_after_many_frames_than_after_a_few`): the arcade is as bright after 16 frames as after 1024, to a thousandth.
- **The first frame an eye ever sees is held to no meter, so nothing of it is remembered** (`was_held_to_no_meter`): the one
  after it starts over as after a cut, with a meter to go by. A path that found a bulb in it was as bright as that is, its
  neighbours took it up and the history kept it, so a dim pillar had patches a tenth of its height wide for a hundred
  frames (`what_is_found_before_a_meter_has_spoken_leaves_no_bright_patch_still_and_walked`).
- **It is held to arithmetic, not to pictures** (`laurus-render`'s `lighting` tests): a closed
  glowing room is as bright as its reflections sum to, a lamp falls off with the square of its
  distance, a glowing square lights by the share of the view it fills, and a clear day's ground
  receives what a clear day gives
  (`a_closed_room_that_glows_is_as_bright_as_its_reflections_add_up_to`,
  `a_high_sun_lights_the_ground_as_brightly_as_a_clear_day_does`).

### Cloth and its sheen

Fibres that stand off a cloth catch light that grazes it, so velvet has a bright rim and wool is paler at its edges. A `Material` may
say a `Sheen` over all the layers it has: a colour and a roughness, each times a picture.

- **The sheen is that of glTF, told as a cosine lobe stretched and leant** (`lobe.rs`, `sheenedBy`, `sheenOf`). glTF's own has no way of
  being drawn from that fits it, and sampled as an even hemisphere it is grain at every rim; a cosine that is stretched is drawn from exactly,
  has its density in one line, and never gives back more than it meets. How far it is stretched and leant and how much it
  gives are three small polynomials over roughness and slant (`NARROWED`, `LEANT`, `GIVEN`), fitted by the test that holds them
  (`what_a_shader_is_told_of_a_sheen_is_what_a_fit_to_the_one_of_gltf_finds`) and written into a Slang module by the build script, so none is
  typed into a shader. It gives as much as glTF's to within 1.5 % of the light, and at most a sixth of that goes elsewhere where cloth is rough
  (`a_sheen_gives_back_as_much_as_the_one_of_gltf_and_never_more_than_it_meets`,
  `a_sheen_is_spread_as_the_one_of_gltf_is_wherever_cloth_is_rough`).
- **Under a roughness of 0.25 it is as at 0.25** (`LEAST_ROUGHNESS`): glTF's gives back more than it meets there.
- **What lies beneath gets what the sheen leaves**, one less the strongest of its colours times what it gives from where it is seen, one number for all
  colours so that a red sheen turns nothing beneath it green. So nothing is gained, and with a white sheen over white nothing lost
  (`a_white_sheen_over_white_cannot_be_told_from_an_even_glow_however_rough_or_slanted`: 0.5 % traced to the end, 1.5 % played, and 4.5 %
  played over smooth paint, whose own reflection is most of that; by raster 0.5 % under an even sky,
  `a_white_sheen_over_white_is_as_bright_by_raster_as_the_even_sky_it_lies_under`). The sun and a lamp give what arithmetic
  says to 3 % (`a_sheen_in_the_sun_and_under_a_lamp_is_as_bright_as_worked_out`).
- **It is of the scattered light, not of the mirrored**, wherever the two are kept apart: it is wide and has no place it is a picture of, so the
  denoiser follows it with the surface and not with what is reflected. `diffuseShareOf`, by which scattered light is taken
  apart from its surface before it is smoothed and put back after, counts the sheen in, so a rim is not smeared over the cloth. An upscaler is told nothing of it, as it
  is handed no colour of surfaces at all.
- **One more draw is not made for it**: the number that picks between what is mirrored and what is scattered picks it too (`shareOfSheen`), so what has none
  goes the ways it always did.
- **Everything that meets a surface knows it**, since all ask the one `Surface`: paths, mirrors (`a_sheen_seen_in_a_mirror_is_the_one_seen_straight`), probes,
  fog, raster. It lies on the side that is seen, and a curtain that lets light through shows both that and the light. Occlusion darkens it as it does the sky's light,
  a decal, a puddle and snow cover it, and rain flattens it. What transmits, water and the covers of a terrain have none.

- **What most materials have none of lies in a row of its own** (`world/uncommon.rs`, `Uncommon`): the row every material has stays
  as it was, marked `UNCOMMON`, and names a second row of the same table by the number that a terrain's material keeps its ground in, since none is both. So a material
  that has none of it costs neither room nor a read. A second row has 11 words left, and that is where a further layer of a few materials belongs, not in the
  row of all. It is written, dressed anew, worn over another and let go with its own
  (`a_sheen_is_put_on_and_taken_off_with_the_materials_that_say_it`).
- **In the G-buffer it is a picture more, of 32 bits**: the roots of its colour in eight bits each and its roughness in eight (`packedSheen`).
  It is of the frame's size only while something loaded has a sheen (`Uncommon::sheens` of a `Readied`), and a pixel wide else.
- **A world without one runs programs with none of it in them** (`KNOWS_NO_SHEEN`, `Uncommonly`), as with weather and water: `lit`, `reused`,
  `bounced`, `composed`, `withheld`, `shone` and `traced` are made twice, since a branch never taken took a ninth of `lit`. `glazed`
  and `glinted` have one form for neither weather nor anything uncommon and one for all of it (`Weathered`), and so have `beyond` and `probed` beside their patterns (`Spared`), so no more of them are compiled. A material that has none is
  the same to the bit in such a world, and beside one that has it differs by what another program rounds, the last bit
  (`what_has_no_sheen_is_the_same_to_the_bit_and_to_a_rounding_where_another_has_one`).

What it costs, on a Radeon RX 9070 XT at 2560 by 1440 walked through, in ms a frame beside other work: `scenes/bistro.toml`, which has none, takes
70.1 traced and 12.8 rasterized, as it did before there were any. `scenes/fabrics.toml`, against the same with no sheen in its materials:

| | `surface` | `bounced` | `lit` or `shone` | in all |
|---|---|---|---|---|
| traced | 0.22 to 0.23 | 1.89 to 2.03 | 1.63 to 1.90 | 10.0 to 10.5 |
| rasterized | 0.21 to 0.22 | | 0.84 to 0.85 | 2.76 to 2.79 |

The programs made twice take a third more of the processor's time to compile, once on a machine.

- **Not there**: glTF's fibres that let light through the cloth itself, and a sheen on glass. Threads that run one way are a grain (*Coats and grains*).

### Coats and grains

Lacquer, varnish and the clear over car paint mirror sharply over what is rough beneath, and brushed metal, hair-lined steel and satin draw what
they mirror out along one way. A `Material` may say a `Coat`: how much of it there is, how rough, and a relief of its own, each with a picture; and a `Grain`: how strong
and how far turned from the tangent, with a picture that holds both.

- **A coat is that of glTF**: a dielectric that gives back 0.04 straight on (`REFLECTED_BY_A_COAT`), mirrored by the same facets as any surface, by its own roughness and its own
  normal, and laid over the sheen as over the base. What it gives back, times how much of it there is, is taken from all that lies beneath
  (`Coated`), so white under a coat stays white. Without a relief of its own it is level over the relief beneath. What glows beneath is not dimmed by it.
- **A grain is that of glTF**: along it the facets are as rough as `alphaAlongTheGrain` says, a mix of their own roughness and the roughest there is by the square of its strength, and across it as rough as the surface is.
  They are drawn from as they are seen (`facet`), whose density is one line
  (`the_density_of_what_is_drawn_along_a_grain_adds_up_to_one_over_all_directions`). A mesh without a tangent shows none.
- **What light finds only after several facets is given back along a grain too.** How much that is, and how much of an edge is seen, are polynomials over both roughnesses, the slant and how far
  one looks along it (`LOST`, `NEARER`, in `brushed/fit.rs`, written into a Slang module by the build script), laid over the ones of a surface without
  (`what_facets_along_a_grain_lose_and_give_at_an_edge_is_as_near_as_it_is_said_to_be`: within 5 % and 3 % of the light against facets drawn one by one).
- **One is picked by the number that picks a sheen or a mirror** (`shareOfTheCoat`), so what has neither goes the ways it always did.
- **What is sharp is mirrored and what is dull is scattered, wherever the two are kept apart.** Under `SMOOTH_AS_A_MIRROR` a surface repays what it mirrors and reuses only the rest. A coat and what
  lies beneath it each have a roughness, so where only one is smooth, the other joins the scattered light and is counted in `diffuseShareOf` (`dulledOf`, `mirroredOf`); where both are of a kind both are mirrored. The
  roughness the denoiser and the upscaler are told is that of the smoother of the two (`roughnessOfTheSmoothest`): it is whose reflection moves and may be smeared.
- **In the G-buffer it is a picture more, of 64 bits** (`polishes`): the coat's normal in 32, how much of it there is in 7, a roughness in 8, the grain in 7 and its turn about the normal in 8, half a turn being all
  there is. Under 256 steps of a turn a narrow highlight was seen as a fan of streaks, so a surface with a grain takes 6 bits more for it from the coat's normal, which is held in 26 there
  (`a_grain_turned_by_a_hair_turns_its_highlight_by_a_hair`). The roughness there is the rougher of the two, as the smoother stands where every surface's does. It is a pixel wide where nothing loaded has either, and lies in the same second row as a sheen.
- **Everything that meets a surface knows both**, since all ask the one `Surface`: paths, mirrors
  (`what_is_coated_or_brushed_is_in_a_mirror_as_it_is_seen_straight`), probes, fog, raster. A picture of occlusion darkens a coat; a decal, a puddle and snow cover both; rain smooths a coat, fills its relief, and hides a grain, and
  what is coated soaks less (`snow_hides_a_coat_and_a_grain_and_what_is_wet_keeps_its_coat_and_loses_its_grain`). What transmits, water and the covers of a terrain have neither.
- **By raster a coat asks the probes and the sky a second time**, along its own mirrored way, and the screen is searched and a ray sent for the smoother of the two alone (`Mirror`). Along a grain the sky is asked five times,
  at leans that share the facets evenly (`LEANS_ALONG_A_GRAIN`), each weighed by what passes among them, and the probes once.
- **A world without any runs programs with neither in them** (`KNOWS_NOTHING_POLISHED`, beside those of a sheen and of light that seeps in `Uncommonly`), is the same to the bit, and the same but for rounding beside a thing that has one
  (`what_is_not_polished_is_the_same_to_the_bit_and_to_a_rounding_where_another_is`). There is no program that knows of a sheen and of no coat, which would double what is compiled.

How true they are:

| | traced to the end | played | by raster |
|---|---|---|---|
| a coat over white paint, white metal and brushed white metal, in an even glow or under an even sky (`a_coat_over_white_cannot_be_told_from_an_even_glow_however_rough_or_slanted`, `what_is_coated_or_has_a_grain_is_as_bright_by_raster_as_the_even_sky_it_lies_under`) | 2 % | 5.5 %, most where a smooth coat lies over what is dull and mirrors all | 4 % |
| white with a grain of any turn, the same (`a_white_metal_with_a_grain_cannot_be_told_from_an_even_glow_however_it_is_turned`) | 2.5 % | 4.5 % | 0.5 % |
| the sun and a lamp (`a_highlight_drawn_out_along_a_grain_is_as_bright_as_worked_out`, `a_highlight_on_a_coat_is_as_bright_as_worked_out_and_is_taken_from_what_lies_beneath`, `a_coat_with_a_relief_of_its_own_mirrors_by_it_and_leaves_what_lies_beneath_level`), against arithmetic | 3 % | 3 % | 3 %, and what the probes add, up to 0.04 of white |
| in a mirror | 2 % | 2 % | |
| a sky that is no even one, against the tracer (`what_is_coated_or_brushed_mirrors_a_sky_by_raster_much_as_it_does_traced`) | | | 15 % |

What it costs, on a Radeon RX 9070 XT at 2560 by 1440 walked through, in ms a frame beside other work, medians of six or seven runs in turn, before there was any and after. Where nothing has either: `scenes/bistro.toml`
73.2 and 73.2 traced, 13.4 and 13.5 rasterized; `scenes/fabrics.toml` as it was, whose sheens are drawn by the programs that know of a coat too, 10.6 and 10.8 traced, and nothing told from noise rasterized. `scenes/polished.toml`, against the same
with neither in its materials:

| | `surface` | `lit` or `shone` | `aired` | in all |
|---|---|---|---|---|
| "All of it", traced | 0.33 to 0.36 | 1.82 to 1.95 | | 12.9 to 13.1 |
| "Steel and satin", traced | 0.46 to 0.53 | 2.19 to 2.39 | | 16.2 to 16.6 |
| "All of it", rasterized | 0.38 to 0.43 | 0.87 to 1.07 | 0.40 to 0.28 | 3.35 to 3.54 |
| "Steel and satin", rasterized | 0.52 to 0.58 | 0.98 to 1.21 | 0.83 to 0.53 | 4.10 to 4.06 |

`aired` falls in every view, all of which have the car in them: the screen is searched by its smooth coat and no longer by the rough metal beneath. Compiled with nothing cached, the programs of a world with a sheen or with materials of code take about a fifth
more of the processor than they did.

- **Not there**: a coat with a colour of its own or thin as a film, one on glass, and layers of more than one. A coat's relief does not make it rougher from afar as a surface's own does (`asset.md`), so far away it is
  smoother than it was near. A grain changes neither the probes a raster mirror asks nor how the screen is searched for it, which go by the roughness across it.

## Reconstruction

`Effort::LIVE` is a path a pixel every other frame, made whole by `Reconstruction`
(`lasting.rs`); what it remembers between frames is a `Lasting` inside the `Eye`.

- **Light is reused, not only smoothed.** `reused` keeps one chosen light a pixel (`Reservoir`:
  which light and where on it, never where it was seen from) and `bounced` with `merged` one
  chosen path (`Bounce`: where it struck, what came from there). Each is merged with what the
  pixel held a frame ago and, in `lit`, with one neighbour; a path is weighed by how the solid angle
  stretched between the two (`stretchedBetween`). Neighbours and history are matched by the triangle's
  facing, never the shading normal, or a woven cloth shares nothing. What `lit` shares is what the next frame
  remembers (`lightsKept`, `bouncesKept`), so one neighbour a frame reaches as far as many would. Without any, an
  arcade lit through its curtains lost a fifth of its light.
- **A neighbour is heeded for as much as it could have chosen itself, and what it could not see it could not have chosen**
  (`shared`, `sharedBounce`, `heeded`). The two weigh a sample against each other alone, and `isLitFrom` and `isReachedFrom` send
  a ray from the neighbour toward the pixel's own. Counted without one, neighbours behind a pillar claimed light
  they never had: an eighth of it was lost under the lanterns of intel-sponza. A chosen sample that is not reached
  is forgotten, unless it is the pixel's own.
- **What a pixel remembers is heeded for as much as it could have been chosen where it was remembered** (`asItWasSeen`): `reused` and
  `merged` weigh the new sample and the old one against each other by how much either is wanted on both the shading normal of now and that of a frame ago.
  The jitter hands a pixel another thread of a weave each frame, and one turned from a lamp remembers twenty frames that never saw it: counted
  by frames alone they said the lamp was not there, the curtains of the aisle had four fifths of their light and a plain weave lit from both sides
  half of it as one walked, in blotches wherever a few frames had agreed (`a_weave_lit_from_both_sides_is_as_bright_as_the_truth_still_and_walked`).
  It costs `reused` 0.2 ms in the bakery, and finding the share a lamp has of the tree once for both normals saved none of it. Remembering fewer
  frames of lamps only hid some of what was lost; of paths, fewer left a third more blotches in the arcade and more took 5 % of its light.
- **Rays between neighbours are most of what reuse costs where all is glass**, so a path spends them by chance: a pixel's own is
  left to the neighbour as often as the neighbour's part in it comes to, and the ray asks only then (`isLeftToThem`); and a path
  that is the pixel's own is asked for again every other frame (`isAskedAgain`). Lamps are asked for every time: one lamp over
  a floor is no chance at all until a ray is thrown by chance, and then it is grain. Sharing paths only every other frame
  would save half a millisecond more in the bakery, and a dim room then falls short by seven percent and Sponza's gallery and arcade have a tenth more
  blotches; sharing lamps so saves as much, and the dim room falls short by six and ten thousand lights leave a third more spread, though no scene of ours shows it. Taking a pixel's own lamp for
  reached, or not, as it was a frame ago saves 0.1 ms once light dimmed by glass is asked for again, and drawing two lamps a pixel and not four
  0.3 ms for 0.6 % of the light: neither is worth it. What is asked every
  other frame is asked by tiles of eight pixels (`PIXELS_OF_A_TILE`): a wave of threads waits for the one that casts a ray, so pixels
  that take turns one by one save nothing.
- **`lit` casts all its rays from two places in its code** (`asksInTurn`): first the sun's, the neighbour's towards the pixel's light and
  the neighbour's towards its path, then the pixel's own towards what was chosen of the two. Written out where each was wanted, five
  loops over what a ray meets cost registers and code whatever they cast: any one of them taken away saved a third of the pass, and
  gathered so the same rays cost a fifth less. Not casting the neighbour's ray where it holds the very same light saved nothing,
  for a wave waits; nor did letting each thread skip ahead to its own next ray.
- **A pixel that heard of no path says so** and is not black: where neither it nor its neighbour had a turn, `lit` writes less
  than nothing into the alpha, and `blended` keeps what was remembered or takes in the pixels beside it. Counted as
  darkness, first sight of a room was a twentieth too dark
  (`a_room_is_shown_alike_on_every_frame_while_the_sun_sinks_outside_of_it`).
- **Bounced light must be reused before it is smoothed.** Sunlight that reaches a vault by one
  path in twenty is a spark, and a filter that tames sparks threw away half the light there.
- **Paths are traced over a dense grid of the pixels whose turn it is** (`Turns`,
  `pixelWhoseTurnItIs`), never by leaving threads idle in a full one: idle lanes cost what busy
  ones do.
- **A surface smoother than `SMOOTH_AS_A_MIRROR` reuses only its diffuse half**; what it mirrors
  is its own path, followed through time by where the reflected thing seems to be.
- **What was mirrored there counts only as far as the surface there leant as this one does**
  (`mirrorsAlike`), judged by how wide its lobe is, and the rest is taken from where the surface
  itself was. `smoothed` asks for as like a lean before it hears a neighbour, however few frames a
  smooth surface remembers. Without both, wet setts and the shores of their puddles ran into one
  another as they were walked over
  (`what_wet_stones_mirror_is_neither_lost_nor_smeared_as_they_are_walked_over`).
- **Diffuse and mirrored light are filtered apart, each divided by what the surface reflects**
  (`diffuseShareOf`, `specularShareOf`), so texture is never blurred: `blended` mixes frames and
  measures the spread, `smoothed` widens five times by that spread, `composed` puts the surface
  back, `resolved` takes the stairs off the edges with the jitter. `shaded`, `leaned`, `blended` and `smoothed`
  with `owed` and `repaid` are our `Filters`, behind the seam a vendor's reconstruction takes the place of (*Behind a seam*).
- **The filters may lose light, and what they lose is paid back.** A noisy bright pixel is averaged down by the dark ones around
  it, and they, being quiet, refuse it: a filter that spares no specks loses light, up to half where few paths find any. So
  `blended` also mixes how bright each frame was before anything was held down (`whole`), `owed` widens that and the filtered
  light side by side at half of each side, over one surface (`Beside`), asking nothing about how bright either is,
  and `repaid` lifts the filtered light by what the one is above the other
  (`a_room_lit_by_a_bounce_is_as_bright_live_as_traced_to_the_end`). Energy is so spread over some fifty pixels and
  never handed back to the pixel it was taken from: one brighter than what is about it is lifted by no more than they are.
  It is at most `MOST_REPAID` times, and, but on a wire, less where a pixel was only just seen, or the few paths of a first frame show as blotches.
  What a smooth surface mirrors, or lets through, is not lifted: panes side by side show different things.
- **What a path may not bring is given back over the cells about it.** A path is held to `Effort::LIVE`'s limit so that
  a rare find is no speck, and the limit goes by the meter, which reads the picture the limit has darkened: a closed room whose
  lamp lights a spot of its ceiling fell to a quarter of its light in 48 frames and a thirteenth in 200. So `bounced` tells the share of each find
  that was kept, `withheld` sums what was not over cells of 32 pixels and over time (0.98 of it a frame, following what moved), `restored` sets it
  against what the picture shows there, and `composed` multiplies the scattered and the dully mirrored light by the ratio
  (`shared/withholding.slang`, `withholding.rs`), in every denoiser alike, since it is laid on after them. A lower limit withholds
  as much more as it shows less, so the two no longer pull each other down
  (`a_closed_room_lit_by_one_small_bright_spot_keeps_its_light_as_it_is_played_still_and_walked`,
  `a_room_does_not_swing_as_its_lamp_is_turned_up_and_down`).
  A cell is told apart into eight rungs of two stops by the light that arrives (`Rungs`): one ratio a cell gave a dim wall what the bright backs of the lanterns
  before it lacked, five times its light. How many finds a ratio rests on is told from their squares, so what a cell takes over from the four
  it lay between a frame ago is a part of the finds of each and not each find made weaker (`takesAPartOf`): split among cells and heard together again, one find counts as one. Weakened, it
  would pass for twice as many every frame a cell stood halfway between two, and one that nobody walks past moves too, being followed by what its middle pixel does, which is a blade in the
  wind or the jitter alone. Within some hundred frames the count then passes the largest number and the ratio is the most there is, a patch 10 to 35 times too bright near metal under a low sun
  (`no_bright_patch_spreads_near_dull_metal_under_a_low_sun_as_one_sways`), or no number, a hole (`a_lamp_close_behind_a_thick_piece_leaves_no_hole_in_it_as_one_walks`); and long before that one
  rare find is believed whole and lights all about it, up to three times too bright (`one_rare_find_lights_nothing_about_it_as_one_sways`). Holding the count to a largest one hides the first and
  leaves the second. A ratio is heard over three widths of cells, the narrower the more is found, and
  believed by how many finds it is made of, or one path that meets a bulb in a pane lights the room. How many it takes grows with the square of the share that light not brought has of all
  (`FINDS_TO_BE_HALF_BELIEVED` where it is the whole): one find that would add a twentieth is taken at its word and nothing goes missing for want of others, one that would
  multiply what is shown is not. Asked of every find alike, a closed room lit by few fell to six sevenths of its light. A cell is followed about its own middle, so that one
  nothing moves in takes itself over whole (`Remembered`).
  So what is found hardly ever comes back late, as history gathers, and in part. What a smooth surface mirrors is not given back, nor what is seen through a pane.
  A ratio is never more than `MOST_TIMES_WHAT_IS_SHOWN`: where a rung is met by next to nothing in a cell, at the edge of a light in fog or on a thin
  thing against a dark sky, it is of two numbers near nothing and passes what a half float holds, and `sound` turns what it multiplies black
  (`what_is_withheld_where_next_to_nothing_is_shown_is_not_given_back_without_end`).
  With no limit the fog hangs in blotches and cloth sparkles, and held to what the reservoir of a pixel remembers a quarter
  of the light is lost still, and more frame by frame.
- **What a lamp is owed stays with the lamp.** Another surface is heard hardly at all (`HEED_OF_ANOTHER_SURFACE`) and as no brighter
  than the one that hears it (`hears`), or what a bright lantern is owed draws a lattice of light on the dim wall behind. Not
  at all would leave blades of grass, each a surface alone, unpaid. A frame counts for at most `MOST_OWED` times what is around it or
  was there, so that a path of a kind hardly ever found does not light what is about it; where all of that is black there is nothing to measure by, and it counts
  whole: at first sight most pixels of a room lit by a bounce are black, and held to them it stayed dark. `what_far_lanterns_are_owed_draws_no_lattice_on_the_dim_wall_behind_still_and_walked`
  holds the first two over ten small lanterns, whose backs their own bulbs light, before a wall some metres behind.
- **A speck is stopped in three places, and none of them loses it.** `blended` holds a sample to `SPARK` times what is around it or was
  there, whichever is more, and to more behind glass (`SPARK_BEHIND_GLASS`), where nothing is paid back; `smoothed` holds a pixel to its second brightest neighbour
  before each widening, but for what a smooth surface mirrors, and judges by a pixel's own spread, so the bright cannot pour into
  the dark; and `resolved` averages pressed light, half as much as the display will (`PRESSED`). The rule is that no pixel is far brighter than the brightest the truth has within two pixels
  (`woven_cloth_played_live_has_no_pixel_far_brighter_than_any_the_truth_has_about_it`).
- **A wire a pixel wide is known for one, and held to less** (`isOfAWire`, `shared/wire.slang`: what is two pixels away lies behind it in six
  of eight ways). The jitter gives a pixel its lit side only now and then, and so to every hold each frame of light on it is a spark: one beside
  a bulb came out at an eighth of the truth. The wires over the terrace of `bistro` had 0.31 of their light and have 0.74; the holds and `resolved` took about half each of
  what was lacking, and what is sampled there falls short by little. So on a wire `blended` also holds a sample to what lies along it and, finding no history where it was, takes that of
  the nearest pixel alike; `smoothed` holds it to its brightest neighbour; `repaid` gathers at the full size over two pixels along the wire what it is owed and
  pays it whole, what it mirrors too, half the size having hardly a pixel that stands for it; and `resolved` presses it less
  (`PRESSED_ON_A_WIRE`) and holds its past to a wider box, in which only what is of the wire counts past the nearest pixels, or a bulb gone by
  stays beside a twig. Still, its past is hardly held at all (`SPREADS_KEPT_ON_A_WIRE`). `a_wire_a_pixel_wide_beside_a_bulb_is_as_bright_as_the_truth_still_and_walked`
  holds it, with 0.98 of the light still and 0.87 walked. A leaf is no wire though it is as thin: held to as little, the
  meadow walked strays 0.40 and has five times the specks. Nor does `lit` ask nearer neighbours again where those it chose were of something else: the curtains
  of the aisle had a third more blotches for it, and as many more when `reused` looked beside a pixel for its past.
- **The weave of a cloth outlives the smoothing, for the light is divided by how each thread faces it.** `lit` tells where scattered
  light came from and how much of it (`leaning`, `leaningOf`), `leaned` gathers that over one surface at half of each side and mixes
  it through frames, and `answeredAgainstTheFlat` says of it how much of that light a thread takes against what the flat triangle under
  it would. `blended` divides by that, so threads side by side hold nearly the same light and are smoothed together, and `repaid`
  multiplies it back. `a_weave_lit_from_aside_keeps_its_threads_still_and_walked` holds it: smoothed by how alike shading normals are
  instead, the same cloth strayed 0.55 from the truth.
  Against the flat triangle and not against the mean of all directions, or a floor without any relief is multiplied by what is
  measured, noise and all: a plain one among ten thousand lights had three times the blotches
  (`among_ten_thousand_lights_a_place_is_lit_by_those_that_reach_it_without_sparks`). Against its own triangle it gets exactly one.
  It is one lobe and has no colour, so a neighbour turned another way is still heeded less, by the 32nd power of the cosine: without
  that, relief between lamps of two colours lost nine tenths of its colour
  (`threads_between_a_red_glow_and_a_blue_one_keep_a_colour_on_either_side`). Holding rare bright paths down harder in it, or asking
  it to say less (`LEAST_ANSWERED`), left the curtains of the aisle worse.
- **What is behind a clear pane is the primary surface, and the light on the pane is laid over it** (`glazing.rs`, `shared/layered.slang`).
  `glazed` follows the look through up to `MOST_LAYERS` panes and what is painted on them, hands `surface` the triangle behind
  (`behind`), and keeps how much of it passes and what the layers scatter and mirror (`shares`, `passed`, `glass`). So what stands
  behind is reused, smoothed and followed as anything seen without a pane, and writing on the glass is cut by its own picture and not by
  the filters. `glinted` traces what falls on the layers for one pixel in four, by turns, in one of the two ways chosen by its
  share (`chanceToScatter`); `wiped` mixes frames of it, a mirrored thing followed to where it seemed to be, and widens it three
  times; `composed` puts both together. It is done only where a pane is drawn (`sees_panes`), traced and reconstructed: the reference,
  raster and what a path meets see panes as before. Held still and walked by
  `writing_behind_a_pane_is_as_sharp_as_without_the_pane_still_and_walked` and
  `writing_on_a_pane_is_as_sharp_as_the_same_writing_on_nothing_still_and_walked`, and to the light of the truth by
  `a_painted_pane_stared_at_is_as_bright_as_the_truth`.
- **What asks for the front of a pane is told of it**: a pointer finds the glass (`found`), and `fronted` gives `resolved`, the
  particles and the upscalers the depth and motion of the glass where less than half of what is behind passes.
- **A rough pane, a solid and water are still traced through** (`CLEAR`), and there what is seen is spread over two pixels
  (`isAPane`, `PIXELS_A_LOBE_SPREADS_OVER_BEHIND_GLASS`) and refuses less for being bright (`SPREAD_BEHIND_GLASS`): it is neither
  reused nor paid back. An opaque mirror and water are left sharp
  (`what_is_not_drawn_still_throws_its_shadow_and_is_still_reflected`).
- **The first widening is the history**, so while a pixel stands still its neighbours are heeded a tenth there
  (`HEED_OF_A_NEIGHBOUR_WHILE_STILL`), or each frame would blur what the last one had blurred. Moving, they are heeded whole
  and what is mirrored spreads two pixels at least, or the rows of a shop window tear into streaks.
- **`resolved` counts the frames it has mixed** in its alpha, so the first are averaged evenly, and then takes in as little as
  `LEAST_NEW_LIGHT`, which is what keeps a still picture from flickering. What it had is recalled by a cubic through the pixels about,
  and by a plain mean of the nearest four where the cubic leaves what those four hold (`recalled`): beside a bulb it falls below nothing, and held there to the darkest
  of what it read, half of what lies within two pixels of a bulb turned dark as one walked by
  (`what_lies_beside_a_bulb_does_not_fall_dark_as_one_walks_by`). On the move it takes in more
  (`LEAST_NEW_LIGHT_ON_THE_MOVE`) and gathers it from wider (`SHARPNESS_OF_A_PIXEL_ON_THE_MOVE`): gathered as sharply as
  when still, single blades of grass sparkle as one walks by.
- **What is filtered of the sun is only how much of it arrives.** `lit` writes that share
  (`sunReached`), `shaded` mixes it through time and drops what it remembered where its
  neighbours say the shadow moved, and `composed` multiplies it by the sun on the surface itself.
  Filtered as light, the shadow of a cable and the weave of a cloth were smeared away
  (`a_floor_half_in_the_shade_is_sunlit_alike_live_and_traced_to_the_end`).
  On the move what is remembered is held to the spread of the pixels about on the same plane, and for `MOST_FRAMES_ON_THE_MOVE` at most: read between
  pixels every frame it spreads a little each time, and over 32 frames a sliver of sun below a curtain was smeared ten pixels wide along the way one walked,
  most of what the arcade got wrong (`slivers_of_sun_on_a_floor_are_as_sharp_walked_as_still`).
- **Fewer pixels are traced than are shown** (`Traced`, the share of each side). Everything up to
  `composed` runs at the traced size, on the texture detail of the shown one; `resolved`, or FSR 4
  in its place (`upscaling.md`), and `settled` gather the shown picture from where the jitter put each sample. Two thirds of each
  side costs about half and is hard to tell from the whole.
- **A change of the traced size forgets nothing.** Every history is read through `sizeBefore`
  (`amongThePixelsBefore`); dropping them darkened the picture for a dozen frames, the light being
  found again by chance (`what_is_remembered_outlives_a_change_of_how_much_is_traced`). Nor does it
  restart what a still view has settled into (`however_hurried`).
- **What has just come into view is filtered without asking for the same shading normal or the same
  brightness** (`smoothed`, by the frames in `moments`): a woven cloth's neighbours never agree on
  the first, and a spark disagrees with all of them, so it sparkled for a dozen frames. The relief
  comes back over sixteen
  (`cloth_lit_by_what_a_wall_returns_does_not_sparkle_at_first_sight_or_stared_at`).
- **Light hanging in fog is a picture of its own, at half of each side**, and made only where the
  scene has fog. `fogged` meets the fog once behind every fourth pixel, a different one of the
  four each frame; `drifted` mixes frames, and `softened` widens four times; `composed` lays it
  over the surface by how much fog lies before it. It is kept divided by that share, so a
  silhouette is cut by the pixel's own depth and not the half-size one, and `fogged` writes the share of each block for
  the filters to compare by. What comes straight from
  sun and lamps is kept apart from what was around (`Glimpsed`): shafts have edges, so past the second widening it is mixed only with
  what is nearly as bright (`APART_AS_AN_EDGE`), the rest is smooth and is traced for a quarter of the threads a frame
  (`fogLooksAround`), which took two fifths off the pass and changed the picture by one percent.
  Not widened past the second at all, light that lamps out of sight throw through fog hung in soft blotches over half-lit halls, on
  walls that had none (`fog_lit_by_lamps_out_of_sight_hangs_without_blotches`); mixed more freely, faint shafts blur.
  History is recalled through the middle of the block, not the pixel met this frame, or it crept
  and darkened; and nothing is clamped as a spark, which threw away the fog of a whole nave
  (`light_through_a_gap_hangs_in_the_fog_alike_live_and_traced_to_the_end`). What comes straight is held to nothing but `MOST_LIGHT`; what was around is held
  as a path is, and given back the same way.
- **The glow about a lamp is followed back from where it hangs**, not from the middle of the fog: `fogged` keeps how far off the
  light that came straight was met, and `drifted` finds its history there. The rest of the ray slides against that as one
  walks, so history is heeded for fewer frames the further its two ends part (`stillHeeded`)
  (`a_lamp_in_smoke_that_is_walked_past_leaves_no_trail`).
- **A still view settles into the truth.** `lit` also writes `raw`, made only from this frame's
  own samples; the mean of it has no bias from reuse, and `eased` hands the picture over to it
  between 48 and 304 still frames, and only where its spread (`squares`) says it has converged:
  handed over by the clock alone, a dim arcade turned to grain the longer it was looked at
  (`a_still_view_played_live_settles_into_the_mean_of_what_was_traced`,
  `light_reused_across_pixels_and_frames_is_as_bright_as_it_should_be_still_or_moving`).
- **What is kept in half floats is rounded by the shader** (`toTheNearestHalf`): the driver cuts
  off instead, and a history mixed a hundred times grew dark.
- **A triangle seen edge on has no barycentrics.** One pixel that was not a number spread over the
  picture through the filter and stayed in its history, so `surface` writes none.
- **What a frame costs is measured, not guessed**: `laurus capture --times` prints how long the
  device took over each pass. **How far the live picture is from the truth is measured too**:
  `laurus capture --scored` sets frames of a walk as played beside their views settled (`scene.md`). Measured at
  1280x720 with `--upscaler laurus --frames 48`, so that our `resolved` is what is held to it, against truths of 1536
  frames. The mean of three frames, the 24th, 36th and 48th, still and walked at 1.5 m/s; the error is relative and squared, the light is what is missing or too much of the whole, and
  of all but the brightest thousandth of pixels:

  | View | Error, still | Light | All but the brightest | Blocks | Error, walked | Light | Blocks |
  |---|---|---|---|---|---|---|---|
  | sponza atrium | 0.022 | −1.4 % | −1.3 % | 0.006 | | | |
  | sponza arcade | 0.243 | −5.4 % | −4.2 % | 0.044 | 0.321 | −6.4 % | 0.049 |
  | sponza gallery | 0.092 | −3.3 % | −3.0 % | 0.012 | 0.128 | −5.6 % | 0.029 |
  | intel-sponza nave | 0.075 | −19.9 % | −3.3 % | 0.021 | | | |
  | intel-sponza aisle | 0.154 | −19.2 % | −6.2 % | 0.026 | 0.459 | −22.7 % | 0.041 |
  | intel-sponza lanterns | 0.302 | −21.1 % | −8.4 % | 0.030 | | | |
  | bistro terrace | 0.121 | −17.2 % | −9.3 % | 0.019 | 0.427 | −16.3 % | 0.020 |
  | bistro bakery | 0.131 | −12.5 % | −8.0 % | 0.016 | 1.169 | −14.3 % | 0.099 |
  | bistro-fog terrace | 0.025 | −9.1 % | −4.1 % | 0.009 | | | |
  | valley meadow | 0.101 | −7.8 % | −7.8 % | 0.073 | 0.310 | −7.8 % | 0.068 |

  Blocks are the same error of the light of blocks of eight pixels, which is what an eye takes for a blotch or a room too dark. The
  arcade is walked at 0.3 m/s, there being a wall ahead, and the terrace at 0.5. What intel-sponza lacks is in its flames and the
  cracks of its doors, a thousandth of the picture that holds much of its light; what the arcade gets wrong is in slivers of sun below
  its curtains. A figure says something only beside another measured
  against the same truths. **Nothing a path brings is held down in a truth**, or what the limit of `Effort::LIVE` costs is in no figure: with nothing given back the
  arcade lacks 40 % of its light, the aisle 41 to 44, the lanterns 50, and their blocks stray by 0.16, 0.10 and 0.17. After 200 frames the arcade lacks 5.3 % still and 6.8 walked. The error of single pixels says the
  opposite, for it weighs dark pixels most and being too dark costs it little: 0.24, 0.12 and 0.15 with nothing given back. The blocks of
  the terrace in fog and of the atrium stray as much with it as without, 0.009 and 0.006.
  Gathering `resolved` more sharply on the move takes a twenty-fifth from the error of the meadow walked for half as many specks again, and
  holding samples to twice what is about them takes a sixth of the specks from the aisle and up to 1 % of the light everywhere.
  **The error of a whole view hides what is seen through a pane**: the bakery walked reads 1.04 with its shop window smeared and 1.05
  with it sharp, while over that window alone the error went from 0.235 to 0.043.
  Specks are counted besides: pixels brighter than one and a half times the brightest the truth has within two pixels, and than one and
  a half times the median about them, in ten thousand, still and then walked: arcade 0.1 and 0.4, aisle 0.2 and 2.6, meadow 0.0 and
  0.3, gallery 0.0 and 0.2, bakery 0.4 and 1.9, terrace 0.7 and 1.2. The aisle walked had 0.5 while half its light was missing. Many of those of the aisle are lit threads beside dark ones in its curtains, and
  those of a lamp behind glass are its flame, neither of which is a spark.
  On a Radeon held to 250 W at that size reuse and filters take `lit` 1.1 to 4.7 ms, `reused` up to 2.1, `smoothed` 0.75, `owed` 0.3
  to 0.4, `leaned` 0.25 to 0.3, `blended` 0.18, `repaid` and `resolved` 0.05 to 0.06 each and `composed` 0.04, `withheld` 0.10 to 0.11 and `restored` 0.02 at 1920x1080, and before a shop window `glinted` takes 1.1 to 1.2,
  `glazed` 0.3, `wiped` 0.13 and `fronted` 0.02.
  What is kept between frames is 48 bytes a pixel of
  reservoirs and 62 of pictures, 101 MB in all where each pixel is traced, 4 more where there is fog, 24 where a pane is drawn and half a byte a pixel for what was withheld.
- **Nothing about the picture moves by itself.** A game is traced and shown whole, at
  `Effort::LIVE`, so the upscaler is given every pixel and only takes the stairs off the edges; a
  frame that takes longer is a slower frame, never a coarser one. What is traced sparser is so always and by
  design: paths every other pixel, fog at half of each side. Less is traced only where a person asks for it.
  `fixed_quality` changes the share of each side alone. Native AA, Quality, Balanced
  and Performance use 100, 67, 59 and 50 percent respectively
  and keep the path rate of `Effort::LIVE`.

### Behind a seam

What filters the traced light is one `Denoiser` (`reconstructor.rs`), chosen per card as an upscaler is
(`upscaling.md`). Ours, `Filters`, is the one built; AMD's FSR Ray Regeneration and NVIDIA's DLSS Ray
Reconstruction are to take its place on their makers' cards. Reuse (`reused`, `bounced`, `merged`, `lit`) is
the tracer's and stays ours whichever runs, and so does the fog, filtered at half of each side by
`drifted` and `softened` and laid on in `composed`.

- **The order is the maker's own, then ours** (`ReconstructedBy::by_default_on`): AMD's first on AMD's cards,
  NVIDIA's on NVIDIA's, ours alone on any other. What keeps one from a card is `kept_from` (`Unreconstructed`):
  another maker's card, or AMD's being shipped for Direct3D 12 alone. Past that it is opened, and NVIDIA's fails
  there as not taken in until its library is. Each passed over is logged and the next tried, ours last
  (`Denoiser::chosen`, `NotReconstructedBy`). While ours is the only one that can run there is no menu and no
  preference: the choice is in code, and `Renderer::reconstructed_by` says which runs
  (`laurus_reconstructs_on_any_card_until_a_vendors_library_is_taken_in`).
- **It is handed the noisy light and its guides, each a picture of the frame graph at the traced size** (`Guide`,
  its `format` and the pass that writes it, `every_guide_a_reconstruction_is_handed_is_made_at_the_traced_size_in_its_stated_format`):

  | Guide | Written by | Format | Holds |
  |---|---|---|---|
  | `Scattered` | `lit` | `FourHalves` | light the surface scatters, divided by `diffuseShareOf`; alpha one, or less than nothing where no path was traced |
  | `Mirrored` | `lit` | `FourHalves` | light it mirrors, divided by `specularShareOf`; alpha how far the mirrored path went to what it struck, in metres, where one was traced, and less than nothing where none was or it went through |
  | `Sun` | `lit` | `FourHalves` | the share of the sun that arrives, coloured by what it passed (`sunReached`) |
  | `Diffuse` | `surface` | `FourHalves` | what the surface scatters, by colour; alpha what it lets through |
  | `Specular` | `surface` | `FourHalves` | what it reflects head on, by colour; alpha its roughness as glTF says it, the square root of the lobe's width |
  | `Facing` | `surface` | `FourHalves` | its shading normal and its triangle's facing, each folded onto an octahedron, in the world's axes |
  | `Away` | `surface` | `OneFloat` | metres along the eye's forward axis; nothing for the sky |
  | `Motion` | `surface` | `FourHalves` | pixels of the traced size from where it is to where it was, y down; then how far it was along the eye's axis a frame before |

  Behind a clear pane the surface told of is the one behind it, and the light on the pane is laid on in `composed`, so a vendor's filter
  is handed what is behind as anything else. Where the light came from (`leaning`) is handed to our `Filters` beside the light and is no guide.
  The rest of what a vendor asks is in `Frame` already: the jitter, both frames' views, how far the eye moved
  (`moved_by`) and the frame's number.
- **Its history is told it** (`History`): the facing and depth of the frame before, or none where the view does not
  follow (its first frame, the shown size changed, it was lit otherwise, or the frame before was not reconstructed),
  and the traced size before. A view that does not follow starts it over; a change of how much is traced does not,
  since every history is read through `sizeBefore`
  (`a_view_that_does_not_follow_starts_the_reconstruction_over_and_a_change_of_what_is_traced_does_not`). A cut
  is told by whoever holds the eye (`Eye::jumps`): the next frame follows nothing, so every history here, the reservoirs, the
  fog's and `resolved`'s start over, and an upscaler and the making of frames between are told as much. The meter goes on, as an eye
  that adapts does (`a_cut_remembers_nothing_of_what_was_seen_and_the_frame_after_it_remembers_again`; `scene.md` says when
  a session tells one).
- **It gives back the picture at the shown size** (`Remade`), so one that upscales fits as one that does not. It is
  lent the frame's own last steps (`Finishing`): `composed`, which puts the surface back over light at the traced
  size, and `resolved`, which lays the particles over it with their depth and motion (`mingled`), makes the shown size by
  `resolved` or the upscaler and lays the stars on. Ours filters,
  composes and resolves. AMD's would filter in our place and the rest is the same. NVIDIA's would compose the noisy
  light and make the shown picture itself, in place of the upscaler (`ReconstructedBy::upscales`, `upscaling.md`).

#### What each vendor asks, and what of ours it is

[AMD's FSR Ray Regeneration](https://gpuopen.com/manuals/fsr_sdk/techniques/denoising/) 1.2.1, of FSR SDK 2.4
(October 2026), runs on a Radeon RX 9000 or later under Direct3D 12 and Windows 11 alone. It denoises at the traced
size and leaves the jitter to an upscaler after it.

- Signals, each chosen as its context is made: diffuse and specular light, direct and indirect, with the first
  bounce's albedo taken out, the indirect ones with how far the ray went in alpha. That is `Scattered` and `Mirrored`,
  direct and indirect together, `Mirrored` with its distance where AMD wants it. The visibility of one dominant light,
  as how far the ray went before something shaded it (FP16's largest where nothing did), with the light's direction,
  colour and angular radius: our `Sun` is a share and not a distance. Ambient and specular occlusion, which we do not
  trace apart and need not ask for.
- A signal may be traced in a checkerboard and packed to half the width, which is what our turns are: paths every
  other pixel.
- Guides: linear depth, signed (`Away`, turned into its view space); motion in UV from now to before, with the change
  of depth (`Motion` over the traced size, and its third number less `Away`); normals folded onto an octahedron with
  the roughness and a type of material (`Facing` and the alpha of `Specular`, folded its way); diffuse and specular
  albedo, under a square root unless told not (`Diffuse`, and `specularShareOf` evaluated, which no picture holds);
  the jitter in pixels, the eye's move, the view and the unjittered projection, the frame's number, where a gap
  resets it, and a flag that resets it.

[NVIDIA's DLSS Ray Reconstruction](https://github.com/NVIDIA/DLSS) (DLSS 3.5 on, through NGX, which has a Vulkan path
on Linux; NVIDIA's RTX cards) denoises and upscales in one and writes the shown size.

- The colour: the noisy picture as lit, before any denoising, at the traced size. That is `composed` of the light
  `lit` wrote, so haze, fog and clouds pass through it.
- Diffuse albedo (`Diffuse`), specular albedo, the view's integral of what the surface mirrors (`specularShareOf`),
  normals with the roughness packed or apart (`Facing` unfolded, `Specular`'s alpha), linear depth (`Away`), motion in
  pixels (`Motion`, scale one, as `handed` writes it for the upscalers), the jitter and a reset.
- A guide of what is mirrored: how far a mirrored path went, with the view and projection (`Mirrored`'s alpha), or
  the motion of what is reflected. Optional: what is laid over transparent, a mask of how fast to follow, and guides
  for skin and depth of field: what comes out of things light goes about in is a picture of its own (`seeped`, *Light that seeps*).

#### What taking one in adds

- A pass that hands it our guides in its own conventions, as `handed` does for the upscalers: specular albedo
  written from `specularShareOf`, normals folded its way, depth signed or as `NEAREST` over the distance, and the
  distance of mirrored paths where they were not traced this frame (told every other pixel), unless the checkerboard
  is asked for.
- For AMD's: the sun as a distance to what shaded it, which the ray `asksInTurn` sends meets and drops, or the sun handed in as
  direct light already multiplied out; and how far the diffuse bounce went, which the records `merged` keeps hold.
- For NVIDIA's: no `Upscaling` made while it runs, and `handed`'s depth and motion still made for frame generation;
  the stars laid on after its picture as after ours.
- A cut handed on to it, where it wants a reset on one: `History` holds nothing before it on that frame.
- Its library taken in, pinned and loaded as FSR's and XeSS's are (`upscaling.md`), and a row in the menus once two
  can run.

## Rasterized lighting

A project may light its game by raster instead of by paths (`Lit`, chosen through `Effort`; `lighting` in its
`project.toml`, `scene.md`). Paths stay the reference and the default. Both start from the same G-buffer, materials,
lamps and sky, and what either makes goes through the same meter, glare and display mapping, so a scene is authored
once and nothing of colour is written twice.

- **`shone` lights each pixel of the G-buffer once**: its glow, the sun, the lamps and the sky, hazed, fogged and clouded
  as `composed` does it, into the picture `traced` would have written, in the same units under the same exposure. A still
  capture settles it with the jitter as it settles a traced one; played, it goes through `resolved` or a vendor's upscaler
  (`resolved_whole`), in halves as those ask (`format_of_the_light`), and is eased into what settled. A frame that changes how it is lit follows nothing before it.
- **The sun casts its shadows from four cascades** (`sunward.rs`), out to 384 m. Each is a sphere about one slice of the
  view, so turning the eye changes nothing in it, held to whole texels of the world, so a step of the eye slides it and
  nothing shimmers (`a_step_of_the_eye_moves_the_shadows_by_whole_texels`), and sees 1000 m toward the sun past its
  sphere for what casts into it. Its depth is reversed as everywhere else.
- **A cascade draws only what may cast into it.** A copy of the `Frame` with the cascade's view in place of the eye's is
  judged by the same `early` and `compacted`, and `cast`, or `holed` for what is cut, draws depth alone. What a frame
  casts follows what stands near what is seen, never the size of the world.
- **The bias is a lift, not a slope of depth.** A place is looked up from where its triangle's facing lifts it toward
  the sun: half a texel, and two more as the sun grazes it, as far as the filter reaches (`liftedToward`), so a surface
  does not shade itself and a shadow does not leave its caster. The filter is a tent of three bilinear taps a side,
  sixteen texels. The last tenth of each cascade fades into the next, and the last into sunlight.
- **The sky lights by nine terms** (`skyward`): the sky a path would see, clouds and all, read in 2048 directions and
  kept as harmonics. A surface takes their irradiance and a mirror their light toward its reflection, smoothed by its
  roughness. That is the light past the last probe, and all there is of it in an effort of no bounces, where nothing shades it. Two more hold what comes down
  from the upper half and up from the lower (`TERM_FROM_ABOVE`, `TERM_FROM_BELOW`), for the fog.
- **Fog under the open sky is a bank as deep as what is above and below a place** (`skyInTheFogBy`, `Bank`): how light goes round within it is worked out in two streams, with what goes nearly
  straight on counted as not met (delta-Eddington), once more turned by the fog where it is seen. It is lit by the sky from above, by the ground from below and by the sun, and gives shafts, mirrors and probes all their light of the sky.
  Its few constants are fitted to random walks through such a bank, never to a picture. Under a thin veil it is exactly the sky by its bands. Held to the tracer to within 8 % together and 15 % a block from a kilometre of sight to a hundred metres, and 14 % and 22 %
  where `forward` is 0.7; fog that takes no light at all is up to 11 % and 15 % too dark (`thick_fog_under_the_open_sky_is_as_bright_as_traced_until_it_scatters_no_more`). Past that, a mirror under a high sun shows it a quarter too bright at 0.8: the probes know light by two halves of all directions, too wide for such a fog.
- **Eight bounces do not settle thick fog.** At a hundred metres of sight they give 0.66 to 0.8 of its light where the fog takes a twentieth of what it meets, and 64 as much as 256; where it takes none they give 0.4 and 64 still 0.95. So fog that lets one see less than some hundreds of metres is held to `UNTIL_IT_SCATTERS_NO_MORE`.
- **What is given back is heard by probes** (*Probes*, below): the sky as far as a place sees it, what surfaces give back of the sun and the
  lamps, and what glows. A pixel asks them for its irradiance and for what a dull mirror of it shows.
- **A lamp reaches as far as its light can be told** (`reach_of`): to `LEAST_LIGHT_A_LAMP_REACHES`, a thousandth of what
  the exposure makes one, about the first step out of black of eight bits, eased out so nothing ends in an edge. What the
  tracer sees past it is what a frame leaves out. A beam lights the ball about its cone and no more (`lit_by`).
- **What glows in one place is a lamp too** (`kindled.rs`), or its light would be smeared as far as probes stand apart and throw no shadow: it takes a place among
  the lamps after those of the scene, and is asked by cells, given a map and softened by its size as they are.
  - **What is one is told by its shape and its neighbours, never by the eye.** Its surface must fill a fifth of the square of its reach (`kindled_from`), so a string of
    bulbs in one mesh is none; what is longer than twice its width is up to `MOST_PARTS` lamps along it. Of each cell of the world of `METRES_OF_A_CELL` the `MOST_OF_A_CELL` strongest
    are taken, by doublings, so nothing changes as one walks. All 377 of Bistro took 1.7 ms, these 0.36 and look the same. What is not taken lights through the probes.
  - **How it shines is asked of its surface on the device** (`Kindler`): 128 fixed spots over its triangles, by their area, give its colour through its picture and tint,
    and which way it faces, so a panel lights what is before and behind it and little beside, and its disc is turned as it is.
  - What a material of code makes glow is none, since only running it tells how it shines: it lights through the probes (`what_code_makes_glow_lights_what_is_around_it_in_the_air_too`).
  - One disc stands for the whole, so what glows as wide as the room it lights is too dark: a floor of six metres in one of its own size by a seventh, where the probes alone were astray by a sixteenth.
  - It is left out of its own map, by a bit of its slot (`SHINES_AS_A_LAMP`), or it would stand in its own light. The processor knows its mean strength alone, which says how far it reaches and how fine a map it is given.
  - **It lights what is dull and no mirror**, which finds the thing itself on the screen or in the probes. So probes still aim at it, but keep that light for what is ahead of a mirror alone.
  - Held to the tracer: the floor and the edge of a wall's shadow under a glowing panel, where no place across the edge is off by more than 12 % and none elsewhere by 2 %
    (`what_glows_throws_the_shadow_of_a_wall_as_traced`). A scene seen straight on kindles nothing (`Kindles`).
- **A pixel asks the lamps of its cell alone** (`celled`, `shared/cells.slang`). A tile of 32 pixels and a slice of
  depth, 64 of them between the nearest and the farthest light, each keep a bit a lamp, and a pixel's cell is what both say: tiles and slices are worked out and
  not tiles times slices. A bit a lamp cannot overflow, so a cell never drops one
  (`no_tile_and_no_slice_of_the_view_leaves_out_a_lamp_that_lights_what_is_in_it`), and a bit a word over them spares a
  pixel the words that are empty. Only the frame is bounded: at most `MOST_LAMPS_SHONE`, 4096, and past it those that light least of the
  picture are left out and told (`LampsLit::left_out`,
  `past_the_most_lamps_those_that_light_least_of_the_picture_are_left_out`).
- **A lamp's shadow is a depth map in one atlas** (`lampward.rs`), 4096 texels a side and 64 MB, there only while a lamp is in view. A beam no
  wider than 60° from its middle is seen from one side, all else from six. `Plots` hands out squares of 64 to 1024 texels by
  halving, so nothing is ever moved to make room, and each view is two texels wider than its share, so the filter never reads a neighbour or
  misses at an edge of the six. The lift and the tent are the sun's, the texel taken where the light meets the
  surface.
- **The shadow of a lamp is as soft as the lamp is large** (`Penumbra` of `shared/mapped.slang`). The map is seen from the middle of the lamp, so a pixel asks
  how far what blocks it is, opens a disc as wide as the lamp seems through there, and counts what of it is blocked by twenty texels, turned anew each pixel and frame.
  - **What blocks is looked for in crests** (`crested`, `crested.rs`): the nearest in each 8x8 texels of the map, kept as the map is, 1 MB for all. Four reads of them
    look over a thousand texels, where as many of the map itself missed a quarter of what blocked at the rim of a penumbra and left it too bright. It looks as wide as a
    fifth of the way to the lamp asks for and `WIDEST_PENUMBRA_SOUGHT` at the most, so what is right before a large lamp has a harder shadow than it should.
  - Each texel is held against the plane of the surface where that texel meets it, so the lift is what the map is astray by and no more. The lift of the tent put the edge of
    a shadow 0.2 m off at three metres. A blocker is not asked whether it is as near the lamp as the disc was opened for: asking it let light through the caps of lanterns.
  - Where nothing blocks, one read of the map and four of the crests do for the sixteen texels of the tent; where the disc is under a texel and a half the tent does. What gives a pixel less
    than `LIGHT_A_PENUMBRA_BEGINS_AT` is a point to it, softening up to `LIGHT_A_PENUMBRA_IS_WHOLE_AT`. Shafts in the air still ask one texel, and a scene seen
    straight on has the tent (`isSeenStraightOn`), since its shadows are drawn to be crisp and it stays as it was.
  - Held to the tracer: across the edge of a wall's shadow, by lamps of 5 and 30 cm, no place is further off than 12 % of the full light, played or settled, where a hard edge was 49 %
    (`the_shadow_of_a_wall_is_as_soft_as_the_lamp_it_is_thrown_by_is_large_as_traced`). It costs 0.25 ms in Bistro with its 92 lamps, 0.05 of them in `beyond`.
- **How fine a map is follows how much of the picture its lamp lights** (`Wanting`), a texel for a pixel where it is
  strongest. Where that is more than the atlas holds, all are made as coarse as it takes, then the most important take what is
  left over. A size changes only once it is wrong by three quarters of a doubling, all grow finer only where that
  leaves a quarter free, and who has a map counts a quarter more than who has none, so an eye that sways draws
  nothing (`an_eye_that_sways_never_takes_a_map_away_and_gives_it_back`).
- **A lamp the atlas has no room for shines through everything** (`Shines::ThroughEverything`): there are 4096 of the least plots, 682 lamps of six
  sides in view at once, and past that those that light least of the picture throw no shadow, told as
  `LampsLit::without_room`. Light where there should be none, dimly and far off, was preferred to a lamp gone dark. One
  that is given room shines on as it did until its map is drawn.
- **What did not change is not drawn again** (`stood.rs`). The processor keeps a ball about each placing and follows only
  what the `Placings` say changed and what was bent; a map is drawn anew where its lamp moved or grew brighter by a
  doubling of its reach, or where what changed stood or stands in its light
  (`a_map_is_drawn_again_only_where_something_moved_in_the_light_of_its_lamp`). Crowds disturb it as they are blown
  and as the eye moves, since they thin by its distance. A map is kept while its lamp is out of view, until its room is wanted or something moves in it. A moved
  caster's shadow is where it is in that very frame
  (`the_shadow_of_what_moves_is_where_it_moved_in_that_very_frame`).
- **What a frame draws is bounded**: eight million triangles, each lamp counted as if it saw the whole scene, and 384 sides, but four lamps whatever they cost.
  Past it a map that is there shows the shadow of a frame before, and a lamp with none does not shine yet
  (`Shines::NotYet`) rather than flash through walls; who waited longest presses the most, so none starves
  (`a_costly_scene_brings_its_lamps_in_over_frames_and_starves_none_of_them`), and a still picture does not begin to
  settle before all are there. So on a cut to a hundred lamps some light up over a few frames.
- **What is glass throws no shadow but its colour, of a lamp and of the sun** (`stained.rs`): a map leaves it out, as a lamp in its lantern or a room
  behind its panes would be lit by nothing otherwise (`glass_throws_no_shadow_of_a_lamp`), and beside the map lies a stain, what the glass between leaves of
  each colour and how near the light the first of it is. **A stain is traced and not drawn**: `tinged` sends a ray from the lamp to the nearest thing in the map
  through every second texel each way, `stained` one toward the sun from each of 512 a side of a cascade, and both take of the light what a shadow ray of the tracer would, solids by
  their depth and water too (`stainedAlong`). The order of panes never matters so, and nothing has to be blended. They meet nothing but what `LETS_LIGHT_THROUGH`, a bit of the top structure's masks.
  A lamp's stains are kept as its map is and traced with it, also where glass takes another colour
  (`glass_that_takes_another_colour_has_the_maps_of_the_lamps_about_it_drawn_again`); the sun's are traced each frame.
  - What is lit past them has the tracer's colour to within 3 % (`what_lies_past_coloured_glass_is_lit_in_its_colour_as_traced`,
    `the_sun_falls_through_coloured_glass_in_its_colour_as_traced`), and so have shafts in dust to within 4 %, which look whether they are past the glass at all
    (`shafts_of_light_through_dust_are_coloured_by_the_glass_before_them_as_traced`). A pane itself is lit as if none stood before it, what a crowd wears stains nothing, and
    a lamp without a map stains only what is seen through what is filled.
  - `shone`, `shafted` and `beyond` are each there with stains and without (`ByGlass`), so a scene with no glass pays nothing and is the same to the bit. In Bistro
    stains cost 0.07 ms in `shone` and 0.1 altogether, by day 0.07 of it for the sun's; the lamps' take 32 MB while there is glass.
  - What is blended away by chance keeps the holes it had when its map was drawn.
- **Light falls in shafts through fog and murk** (`shafted`), at half the size each way: `STEPS_THROUGH_THE_AIR` places along the way of the eye, each where an equal
  share of it is met (`metInTurn`), so none is wasted on clear air. At each the sun is asked of its cascades with one texel, one lamp drawn from
  those of its cells by what it gives is asked of its map for all of them, and at every fourth what comes from around of the probes; a murk colours what it sends on. `aired` lays it over the
  picture by what each pixel has met, as `composed` does. The way of the light to a surface goes through the fog too, and the rays of a probe see it glow, so its light goes
  round. Held to the tracer: shafts beside a roof under the sun and under a lamp to within 4 %
  (`light_falls_in_shafts_through_dust_as_traced`), as is, to within 5 %, dust under sixty lamps too far to tell apart
  (`many_lamps_too_far_to_tell_apart_light_the_dust_together_as_traced`), two murks of two colours, a dense one
  among them, to within 13 %, and darker, since light that goes round within one is known no finer than the probes are apart.
  - **What it costs is how many lamps it visits**, not their maps, so four steps are worked out at once for each lamp (`StepsOfTheEye`) and few lamps are visited: a cell also keeps a
    bit for each lamp within `SHARE_OF_ITS_REACH_NEARBY`, a quarter, of its reach (`firstWordOfTheNearOf`). Those are all asked, and of the rest, which give the air less than a
    step of black each, one in four for four times as much, another at each of any four neighbours, of the steps and of the frames. Played it is as noisy as with all asked,
    settled the same to 0.2 of 255, and 1.2 ms where it was 3.1 in Bistro.
  - **`aired` takes the air from sixteen of its pixels, by a tent two of them wide each way**: whose turn a dim lamp has and where a step falls go by
    twos, so a tent of that width holds as much of each turn wherever it stands. From the four nearest alone the steps were seen as a weave over fog by
    night while played (`the_steps_a_frame_takes_through_fog_lit_by_a_lamp_are_not_seen_in_it`). It costs 0.03 ms at 1920x1080.
- **Where a map or the G-buffer cannot say, a ray does** (`beyond`), before `shone`, which adds what it found. What is seen through glass
  and water: the path the eye takes, bent as a traced one is, tinted and taken by what fills it, through `PANES_SEEN_THROUGH` surfaces. What it
  meets is lit by the lamps of the cell it falls in on the screen, by the probes and by one ray to the sun, which knows what glass and water
  are between, so nothing in it is by chance but the disc of the sun, penumbrae and what is frosted, and it needs no reconstruction. The fog past the glass
  is met once, in its middle, lit by the sun and the probes but by no lamp (`the_fog_behind_a_pane_glows_as_traced`),
  0.16 ms of 1.29 in the yard of `scenes/weather.toml`. And
  ground the sun grazes, below `COSINE_A_MAP_IS_TOO_COARSE_FOR`: the lift that keeps a map from shading its own surface there clears the very rise that shades it, so
  hills in deep shade showed their triangles. A pixel of neither kind asks for nothing.
- **A mirror shows the screen, and past it what a ray finds** (`glimpsed`, `followed`, `aired`, `shared/glanced.slang`). `shone` gives each surface what the probes know ahead of its mirror
  (`ahead`), and `aired` puts what the two passes before it found in the place of that. What mirrors little for how dull it is (`LEAST_MIRRORED_DULLY`), or is rougher than `ROUGHEST_GLANCED`, keeps the probes.
  - **`glimpsed` goes along the mirrored way over the depths of the picture**, for what is smooth: at most 32 steps, crowded toward the start, then halved to the crossing, the light being that of this very frame. What is
    behind something nearer, seen from its back or past the edge is left to the ray, faded over the last of the picture.
  - **`followed` sends one ray where that knew nothing, and for all that is dull** (`seenAlong` of `shared/gazing.slang`, as `beyond` has it). It takes the picture's own light where what it meets is seen there; else it is lit by one light of
    the tree, by the sun and by the probes. A still picture asks every pixel, a played one a pixel in four by turns, and `aired` gathers eight of those that lie and face alike.
  - **What glows is also drawn for by its light where the mirror is dull**, weighed against the ray as a path does (`litByWhatGlows`), or a neon tube would be all sparks. A lamp drawn so gives what `shone` left out past its reach
    (`leftPastItsReach`), so its glint goes on. Played, a sharp mirror is asked in the middle of its lobe alone.
  - **Haze and fog lie before all it shows** (`Before` of `shared/mapped.slang`), lit by the sun and the probes and by lamps. `glimpsed` asks `STEPS_THROUGH_MIRRORED_FOG` places along the mirrored way for the lamps of the cell they fall in on the screen, by their maps
    (`fogOfTheLampsOnTheScreen`); one alone lost a tenth more of a narrow beam to the clamp, and four were no nearer than two. `followed` draws one light of the tree and looks for its fog near it, as a probe does (`arrivingAlongTheFogByALamp`), by a ray. Only what shines as a lamp is asked, since the
    probes have told the fog of what glows already. A shaft in a mirror is as bright as traced to within 7 % together and 15 % a block (`a_mirror_shows_the_fog_a_lamp_lights_as_traced`), where it was not there at all. The two cost 0.9 ms in `scenes/street` and 1.1 in `scenes/bistro-fog.toml` at 1920x1080.
  - Held to the tracer (`glanced` tests), a block of the picture each: what is on the screen and past its edge, smooth and dull, what a lamp lights there, a pane with what is behind the eye and the glint of a lamp past its reach to within
    3 % together and 8 to 10 % a block. The open sky at noon and under a low sun is within 1 % in clear air, 2 % in haze and 10 % in fog one sees a kilometre through, 20 % a block. As one looks down until a light has left the screen, its mirrored light never jumps by 3 %.
  - It costs 1.4 ms in `scenes/bistro.toml` at 1920x1080, 9.8 ms of the device where it was 8.4 (the one scene measured, four rounds by turns).
- **The air is laid over what was lit and mirrored** in `aired`: haze, fog and clouds.
- **Held to the tracer, not to pictures** (`rasterized` tests): the shadow of a roof takes the sun away, as traced
  without bounces, to within 2% and leaves the sky
  (`the_shadow_of_a_roof_takes_the_sun_away_and_leaves_the_sky`, played as well as settled), and ground in full sun is
  as bright rasterized as traced with one bounce to within
  `SHARE_TRACED_AND_RASTERIZED_MAY_DIFFER_BY_IN_FULL_SUN`, five percent
  (`ground_in_full_sun_is_as_bright_rasterized_as_traced`). It measured 1.2%, the sky's own part 11% brighter
  rasterized than traced. A wall takes the light of a point, a beam and a wide beam from the floor behind it and leaves
  it beside, within 3% of what is traced without bounces
  (`a_wall_takes_the_light_of_a_lamp_from_the_floor_behind_it_as_it_does_traced`), a sheet cut out by its picture
  lets through its holes what the tracer does and nothing behind the rest
  (`a_lamp_shines_through_the_holes_of_a_cut_out_sheet_onto_the_floor_as_it_does_traced`), and 117 lamps each light
  the floor of their own room, all together within 1.5%
  (`a_hundred_lamps_and_more_each_light_the_floor_of_their_own_room_as_traced`).
- **What lamps cost**, at 1920x1080 on the one card it was measured on (RDNA 4), against the same lamps before, each
  asked by every pixel and none throwing a shadow: with 200 lamps in Sponza by night `shone` takes 1.9 ms where it took
  4.0, with the scene's own eight 0.59 where it took 0.28, and with the one of `yard` 0.20 where it took 0.13, the shadows
  being the difference. `celled` takes 0.02 ms for the 200. Their maps are drawn once, in 42 ms of the device all told, 4.9 of them
  in the first frame for the 90 lamps it has room for, and nothing after (`thrown` and `pierced`). Choosing among the 200 takes the
  processor 0.2 ms while the eye moves. `laurus capture --times` says how many were lit, by maps, without room, waiting
  and left out.

### Probes

`Probes` (`probes.rs`, `shared/probes.slang`) hold the light that is given back, by raster alone and where its effort has bounces. Each is a
point of a lattice laid in the world that knows, by direction, the light arriving at it, a narrower picture of what it sees and how far away
that is.

- **Four lattices, one coarser than the other** (`METRES_BETWEEN_PROBES`: 1, 2.5, 6 and 15 m), stand about the eye, each `BLOCKS_OF_A_WINDOW`
  blocks of 4x4x4, so 300 blocks reach 7.5 m finely and 112 m at all. What they cost follows from that and never from the world. A pixel asks the
  finest that reaches it and fades into the next over its last cell, and past the last into the harmonics of the sky.
- **A probe is a place in the world, not beside the eye.** A block is known by its tier and where it stands, and holds a slot of an atlas for as long
  as someone asks for it, so walking moves nothing that was learnt and a place come back to is still lit. One unasked for `TURNS_KEPT_WHILE_UNASKED`
  frames is let go when another wants its room.
- **Eyes share them** (`Eye::hears_as`): what one has lit the next is given, and since they hold nits and not what an exposure makes of them, eyes
  adapted differently read the same. A small eye does not ask for the finest and lights `FEWEST_BLOCKS_LIT_BY_A_SMALL_EYE` blocks a frame or a share by
  its pixels (`eyes_near_one_another_ask_for_the_same_probes`). So six panels in a room cost the light of one.
- **Lighting a probe is `RAYS_OF_A_PROBE` rays and `AIMED_OF_A_PROBE` aimed at what glows** (`probed`), the rays of a spiral turned anew each round. What
  they hit is lit by the sun, by one lamp drawn as a path draws one and by the probes as they were, which is every bounce after the first for the price
  of a read. Glass is gone through, up to four panes, with its tint. A ray that meets what glows by itself tells nothing of it, as aiming does, so what a
  hit is given by it is whole and not the share a path would weigh it by (`arrivingByTheLightsAlone`), but in a scene seen straight on. `steeped` lays the rays into the atlas.
- **What a lamp lights of the fog is looked for near the lamp** (`arrivingAlongTheFogByALight`): one light is drawn whichever way it faces, as it lights fog that is not where
  the probe is, and the place along the ray is taken by the angle it is seen under from there (`metAbout`), so what comes back grows as the ray nears the lamp and not as its square.
  A place taken anywhere along the ray lay at the lamp once in some thousand rays, and then lit a house across the street for ten frames
  (`fog_close_about_a_lamp_never_flashes_over_a_wall_far_from_it`). In a murk it is still taken anywhere.
- **What is heard in the air is blended by its root** (`isInTheAir`), and squared again: near a lamp the light of its fog falls as one over the distance, and drawn straight between probes 2.5 m apart it lay half too bright beside the shaft of a stencil
  (`a_stencil_and_a_profile_hang_in_dust_and_are_given_back_by_raster_as_traced`). Surfaces are still told it straight.
- **`BLOCKS_LIT_A_FRAME` blocks are lit a frame**, those longest unlit first, the finer oftener. One never lit goes before all, the coarsest first and all
  of it at once, so nothing is black on a cut. A round weighs four in as many as were heard, so the first, which knew no bounce, are soon
  forgotten. After `ROUNDS_BEFORE_REST` rounds in a still world a probe is lit no more
  (`probes_of_a_still_world_rest_and_are_lit_again_once_something_moves`); a still capture waits for `ROUNDS_BEFORE_A_STILL_PICTURE` of them
  and does not settle before.
- **What changes is forgotten where it did** (`Stirred`). While anything moves no more than `ROUNDS_HEEDED_WHILE_THINGS_MOVE` count, beside what
  moved fewer, where a lamp was lit or put out one, and everywhere one when the sun turns or a hundred lamps change
  (`what_was_heard_is_forgotten_beside_a_lamp_that_changed_and_far_from_it_kept`).
- **A probe knows the walls about it as planes, and is not heard past one.** By day what is outside is some thousand times as bright as what is within, so a
  probe outside must weigh nothing at all, and what is told by a mean of distances is never nothing. So `walled` casts a ray along each of the 16x16
  directions of a probe, two cells far, and keeps the nearest surface it meets as a plane, its facing and how far off it is (`packedWall`, four bytes). A place is beyond a wall
  if it is behind the plane kept for its direction: a wall of 0.2 m is as sure as one of a metre, and a place near an edge as sure as one in the middle, where a depth
  by direction would have to be as fine as the wall is thick. It is a record and not a ray a pixel, so it costs no noise, and could be filled without rays.
  - **Four directions about the place are asked, and by their shares** (`notWalledOff`). In the two finer lattices a probe is mute once a third of them is behind a wall
    and fades in below that, so no line is drawn where a direction gives way to the next; in the two coarser, where a house is a few directions across, the least share is enough.
  - **What is asked for is a place known to be on the same side** (`Stand`): not the surface but half a cell from it toward whoever sees it, the eye or the probe whose ray hit
    it, since that way is clear. Lifted along its facing, as it still is to choose its probes, it may land in the next room.
  - **Where that hears next to nothing, it is asked again from a cell and a half back** (`furtherBack`), which lights what is behind a cupboard by the
    room before it. An eye that is itself in a gap no probe sees into finds it dark.
  - **Only what is opaque is a wall.** Rays pass panes and what is cut out by its picture, so a window lights a room and a leaf hides no meadow. What a hedge keeps out is told by the distances below alone.
  - **A probe seen for the first time casts all 256, and a quarter of them each round after**, so a door that shuts is known within four.
  - **Probes stand a little off round numbers** (`CELLS_OFF_ROUND_NUMBERS`), below them, since walls and ceilings are built on those: a probe in the very plane of a ceiling is on both sides of it.
- **Two more keep it on its own side of what is no wall.** How far a probe sees by direction, its mean and its square, tells how likely it sees the
  place at all, cubed; the lobe that learns it is narrow (`NARROWNESS_OF_DEPTH`), since a wide one takes the depth of a doorway for that of
  the wall beside it. A probe behind the surface weighs next to nothing. One that hits the backs of what surrounds it is buried, and is heard only where
  no other is.
- **Where no probe is heard it is dark, never the sky.** A probe that is missing or buried is not made up for by the sky, or a cellar would be lit by it:
  the light fades to nothing with what is heard (`LEAST_HEARD`).
- **The atlas grows by rows of 32 blocks**, 6 MB a row, a third of it the walls, from `FEWEST_ROWS` to `MOST_ROWS`, 60 MB to 120, and what was learnt is copied over
  (`regrown`). With no room left what is longest unasked goes, and a block that finds none is left to the coarser lattice about it.
- **Held to the tracer** (`probed` tests): a room lit by a lamp, one lit through a window the size of its wall and one lit by what glows, all of
  matt walls, are each as bright as traced with eight bounces to within 5 %, 5 % and 7 %, and every sixteenth of the picture to within a
  half, of the last to within a quarter. A closed room beside a bright one is lit by less than 0.3 % of it (`a_dark_room_beside_a_bright_one_stays_dark`) and one under a bright sky by less
  than half a thousandth (`a_closed_room_keeps_the_sky_out`), through walls of no thickness.
- **A closed house is dark at noon** (`closed` tests). In one of slabs 0.2 m thick with boxes in it, and in a hall of 30 m walked through, where all lattices but the last take
  part, daylight comes to less than a ten thousandth of what a lamp of 3000 lm gives there, and in no pixel to a hundredth. With a doorway or a window in it, it is lit to within
  62 % of the tracer, two of four views to within a sixth, where probes heard through the walls made up to twice too much
  (`a_house_of_real_walls_is_lit_through_its_openings_and_not_through_its_walls`). What is left is the light of a doorway spread over the cell before it.
- **Light is known no finer than its lattice.** A place nearer than a metre to a small thing that glows is lit as if it were further off, and what is
  smaller than a cell throws no shade of its own into what is given back.

What was taken over of hans's probes, and why. Taken: a narrow lobe for depth, buried probes known by the backs they hit, no sky around a probe that is not
heard, hits lit as matt from the probes of the frame before, and a mirror never shown what another room holds. Not taken: probes
placed by hand or by the bounds of a scene, since a world is streamed and has none; probes moved out of walls, since telling the buried ones apart and
standing them close was enough in the scenes held to the tracer; and geometry captured per probe to be lit again, since a device that is let in
traces rays.

**What the light of raster costs**, ms of the device at 1920x1080 while walking (RDNA 4, measured beside other work). Before any of it Sponza took 1.78
together:

| Pass | Sponza | Bistro, 92 lamps | Bistro in fog |
|---|---|---|---|
| `walled` | 0.03 | 0.07 | 0.07 |
| `probed` | 0.25 | 0.65 | 1.03 |
| `thrown` | none | 0.19 | 0.19 |
| `beyond` | 0.15 | 1.33 | 1.41 |
| `shone` | 0.48 | 3.39 | 3.64 |
| `shafted` | 0.36 | none | 1.23 |
| `aired` | 0.65 | 0.49 | 0.51 |
| the whole frame | 3.36 | 7.74 | 9.69 |

In Bistro 0.04 of it is light on particles by the probes, 0.1 what glass tints, 0.25 how soft the shadows of lamps are and 0.4 what glows shining as lamps, 48 of them beside the 92.
The walls about the probes are 0.24 of it in Sponza and 0.4 to 0.6 in Bistro, measured by turns with and without: some 0.1 to 0.5 for asking after them in `shone`, the rest
for asking in `shafted` and `probed` and for `walled` itself. They are bytes, which the device turns to numbers for nothing, in records and not in a picture: four gathered from a picture
took 0.3 ms longer in Bistro.

**On a device that cannot trace rays**, which is refused today, the same atlases would be filled another way: a block's probes each drawn once by raster
into a small picture of albedo, normal and depth by direction, of what does not move, which are the walls as they are kept now, and `probed` would read those and light them again where it now traces, with the maps of
the sun and the lamps for its shadows. All that reads a probe would stay as it is. Nothing of that is built.

## Lamps that throw a pattern

A beam may shine through a picture, and any lamp may be spread as it was measured (`Pattern`: a `ThrownPicture`, a `LampProfile`, or both, which multiply). What a
scene says of them is `scene.md`'s, how a measured file is read `asset.md`'s.

- **One place in the shaders says how much a lamp gives toward a place**: `patternOn` of the `Lamp` in `shared/shedding.slang`. Surfaces, the air, probes, puffs, what is behind
  glass and every path ask it, traced and by raster alike. Both patterns are textures asked by direction: a picture by where the way to the place goes through it, its shorter side as wide as
  the cone and no cone wider than 150° for it, and a profile by the angle about and from where the lamp points.
- **It is filtered by how wide what asks is** (`Catching`): a pixel by its ellipse on the surface, long where it is seen aslant, a ray by how far it has spread, a place in the air by the pixels it stands
  for. So bars too fine for a pixel dim what they fall on evenly (`bars_too_fine_for_a_pixel_dim_a_floor_evenly_straight_on_and_aslant`).
- **It is sharp whatever the size of the lamp**, asked from its middle as a lens throws a slide. The size still softens the shadows of what stands in the light. A stencil that ought to blur is a blurred picture.
- **A white picture is the lamp without one to the bit** (`a_white_picture_leaves_a_lamp_as_it_is_without_one_to_the_bit`): what is read as white is one and is not turned through any colours.
- **A lamp with a profile is reached and shadowed by where it lights** (`Throws`, `shines_within`): it lights the ball about what it gives, and one that gives nothing past 60° from its middle has a map of one side as
  a beam has (`a_narrow_profile_lights_and_is_shadowed_by_raster_as_it_is_traced`).
- **What lamps are chosen by knows roughly how strong they are that way**: a leaf of the tree of lights says that its lamp has a pattern (`HAS_A_PATTERN`), and is weighed by a read a sixty-fourth of the pattern wide
  (`roughlySentTo`), never under a fiftieth, since what is not chosen where it does light would be missing. What is chosen among the candidates is weighed by the pattern itself. Under 64 beams through dots that leave 6 % clear
  the grain of 8 frames is 0.217 of the light where it is 0.275 with the tree blind to it, and of 64 frames 0.081 where it is 0.096; under three such among 48 bulbs there is nothing between them. It costs 0.2 ms of `reused` in the first.
  Means for the upper boughs of the tree and a table of bounds were passed over: the candidates heed the pattern as it is and that does most of it.
- **A scene where no lamp has a pattern runs programs that know of none**: `KNOWS_NO_PATTERN` is a specialization constant, and `lit`, `shone`, `shafted` and `glimpsed` are made with it and without (`Patterned`), `beyond` and `probed`
  for neither, for patterns alone and for all with weather and sheens (`Spared`). `lit` and `shone` are made with and without a sheen as well, each on its own. In Bistro by night in fog, at 1920x1080, with one faint beam far under the ground through a picture and without it, so that only the programs differ, what knows of patterns took 9.73 ms for 8.75 in `lit`, nearly all
  of it for the read in the tree of lights, 1.33 for 1.18 in `shafted` and one to two hundredths more in `shone`, `beyond` and `probed`. `reused`, `bounced` and `fogged` were no slower for it, nor were `glazed` and `glinted`, so none of them is made again for it.
- **Held to what is worked out by hand**, traced and by raster: `a_floor_lit_through_a_stencil_is_lit_as_worked_out_by_hand_and_turns_with_its_lamp` and
  `a_floor_is_lit_by_a_profile_as_worked_out_by_hand_by_what_it_gives_each_way`; the air and the light that goes round by one another, `a_stencil_and_a_profile_hang_in_dust_and_are_given_back_by_raster_as_traced`; and many at once by the sum of each,
  `many_lamps_that_throw_stencils_light_a_floor_together_as_each_of_them_does_alone`.
- **What patterns cost**, at 1920x1080 on the one card it was measured on (RDNA 4) while other work built and drew beside it, medians of five interleaved rounds of 96 frames of a walk. Without any, Bistro by night takes what it took: 40.1 ms
  for 39.9 traced and 8.18 for 8.20 by raster, within what rounds differ by.

  | Scene | Traced, without and with | By raster, without and with |
  |---|---|---|
  | 64 beams, through a picture | 7.29, 8.05 ms | 3.9, 3.5 ms: what is dark asks no shadow |
  | 64 bare lamps, by a profile | 7.35, 8.53 ms | 6.75, 8.80 ms, 2.0 of it in `shone` |
  | `scenes/stencils.toml`, both, in fog | 9.37, 10.48 ms | 2.81, 3.38 ms, 0.4 of it in `shafted` |

## What is drawn

- **The device decides what is rasterized, and only that** (`culling.rs`). Every placing and every sprig stands in a
  slot, which numbers its `Instance`, its record in the top structure and its `Boxed`; what is left out of the
  picture stays in the traced world, so it still throws its shadow and is still reflected
  (`what_is_not_drawn_still_throws_its_shadow_and_is_still_reflected`).
- **In two passes, by what hides.** `early` draws what was seen the frame before and is in view; the farthest depth of
  every tile of that picture is worked out (`farthest`, `farther`); `late` judges everything in view against it, draws
  what turns out seen and was not drawn, and writes what is seen for the next frame. What was seen before is a
  guess that only costs time when it is wrong: nothing is ever missing after a cut, a resize or on a first frame,
  and the picture is the one with nothing left out, pixel for pixel
  (`a_picture_with_what_is_hidden_left_out_is_the_whole_one_pixel_for_pixel`). It is the `Eye` that remembers, so two
  views never share it.
- **What is farthest is records, not a picture with levels**: a graph knows one state of a picture, a pass that reads
  one level and writes the next would need one a level, and a buffer is read at exact places whatever the size.
  A tile covers four pixels a side and each level twice that; a tile past the edge has what is left of it, so a size
  that is no power of two loses nothing. No sampler that takes the least is asked for: it would spare few of nine
  loads and need a picture a level.
- **A box is the mesh's own**, worked out from its corners as they are loaded (`reach_over`), never from its grid,
  which many meshes may share; a posed body's is what its joints may reach in that pose, and a sprig's is sheared by the wind as it is. It is
  hidden only where its nearest depth is behind the farthest of every tile it touches, half a pixel wider than
  it is; one that reaches the near plane never is.
- **Draws are written in the order of their slots** (`compacted`): a mask a group of sixty-four says who is drawn, sums
  over blocks of groups say how many come before, so two surfaces at the very same depth fall the same way
  every frame. Between what `early` and `late` draw they may not, for the one frame a thing takes to be seen.
  A sprig is one of the `times` of its detail. What is solid is one call and what is cut another, each with the count the device wrote.
- **Many looks are judged at once** (`thrown_onto`): for the sides of lamps `early` judges every slot for each of up to
  sixty-four views in one pass, a group being a group of slots by a look, and `compacted` lists them all, each draw
  carrying its look in the top bits of its instance. `thrown`, or `pierced` for what is cut, then draws them all into the
  atlas with one call each, the vertex shader laying each look into its plot and four clip distances holding it there.
  One pass a side would be a thousand passes for two hundred lamps. How many looks go at once is bounded by the draws
  and the sprigs they could list (`looks_at_once`), and no processor walks the world for any of them.
- **A mesh with a hierarchy is drawn cluster by cluster** (*Drawn by clusters*); its slot is judged as any other first.
- **Looking for what hides costs about forty microseconds whatever stands there**, so a scene of fewer triangles than
  `LEAST_WORTH_HIDING` is only judged against the view. `Eye::culls` forces it either way, which is how it is tested.
- **How many were drawn, outside the view and hidden is told** (`Culled`, `Renderer::culled`, `laurus capture --times`) by the
  frame before last, without waiting, and of clusters the same with the triangles drawn (`CulledClusters`).

### Drawn by clusters

- **Each frame the device cuts through every hierarchy in view** (`asset.md`, *Hierarchies of clusters*), taking of each part of a
  mesh the coarsest whose error comes to no more than `PIXELS_TOLD_APART`, one, of the pixels shown, not of those rendered. Each cluster decides alone
  from its two groups, the placing and the eye, so detail follows distance, field and resolution, no level belongs to an
  object, nothing is remembered and nothing is faded. The answer is that of `Hierarchy::cut` under any placing, stretched unevenly
  too: an error and a radius grow by the most a matrix can stretch, bounded from above
  (`the_device_cuts_through_a_hierarchy_as_the_reference_does_from_any_eye_and_under_any_placing`).
- **Close up it is the finest mesh to the last bit** (`close_up_what_is_cut_is_the_finest_mesh_to_the_last_bit`), and from any
  distance no pixel lies deeper or nearer than what the finest shows within a pixel of it by three pixels' worth of metres,
  step after step of an eye that comes nearer, which is why nothing pops
  (`coming_nearer_step_by_step_a_cut_stays_within_pixels_of_the_finest_so_nothing_pops`).
- **All clumps of a mesh are loaded at once** (`Loader::meshes`), over one run of corners and indices: each has its own
  `MeshId` and bottom structure over its share of the triangles, and the first is rasterized for all of them (`Raster`),
  a hierarchy knowing nothing of clumps. Where a scene is cut the others have a box with nothing in it; where it is not, each draws its own.
  One buffer of corners serves every level.
- **A cluster names its corners by a list of its own and its triangles by numbers into that list.** The list holds each corner as steps
  from the least of them, in no more bits than the farthest needs (`Pressed`, 11 in the middle of Bistro and Sponza), and a triangle is three half
  words, the cluster within its page of 64 above and the corner within the cluster below. So an index says its cluster, and a run
  of neighbours stays one draw. The vertex shader looks its corner up (`Vertex`), which costs nothing that could be measured.
- **What a pixel sees is a cluster and a triangle within it**, or, with its highest bit clear, a triangle of the mesh by its number, which is all a ray ever
  meets. Clusters are numbered the finest first (`finest_first`), so what is at or past `coarseFrom` is coarse. `cornersSeen` finds
  the corners of either; it costs `surface` 0.04 ms of 0.45 at 2560x1440.
- **A slot that is drawn is listed a page of 64 clusters at a time** (`compacted`), leaving out the pages whose errors cannot meet the
  cut; `parted` judges a page a group, as many groups as were listed (`compute_as_written`), and `joined` makes one draw of every run of
  neighbours taken. Neighbours in the order of the climb are neighbours in space, so runs are long, and a draw costs the card about
  five nanoseconds. Draws keep the order of slots and of clusters within them. Whole meshes are listed before them and apart
  (`Stretches`), since their indices are words. `SV_PrimitiveID` starts again with every draw, so
  a draw brings the page and the triangle within it that it begins at as the first corner of its call (`runFrom`), which `SV_StartVertexLocation` reads.
- **Clusters outside the view or hidden are left out too, and the picture stays the whole one pixel for pixel**
  (`a_picture_with_hidden_clusters_left_out_is_the_whole_cut_pixel_for_pixel`). Which clusters were seen is not kept, since a cut is
  another one every step: `early` asks the farthest depths of the frame before, seen from where that eye stood, and what they
  hide `late` asks again of this frame's. In Intel's Sponza that spares a third of the triangles drawn and of `visible`.
- **There is no cone to a cluster**: every triangle is drawn from both sides (`asset.md`), so none is left out by how it faces.
- **There is room for every page and for half of all clusters apart, up to a bound**; a pass with more runs than that draws each page's
  finest clusters whole, which is more than was asked and never a hole. An eye told to `lists_apart_no_more_than`, which
  the tests alone tell, makes the room that small
  (`with_more_runs_than_there_is_room_for_the_finest_clusters_are_drawn_and_nothing_is_lost`).
- **Rays meet the finest triangles that are held (`streaming.md`), so a coarse pixel's leave from there** (`grounded.slang`). `surface` marks what is coarse by a
  negative lift of a pixel beside its glow, and `grounded` looks a pixel out and in along the facing for the finest triangle of the same
  mesh, wound the same way, and puts in its place how far off that lies and how much that triangle bulges. Every shader that starts a ray finds it
  in its `Surface`, and knows nothing of clusters. A lift of the whole pixel was tried: it jumps the layers of dirt that Sponza's columns
  wear, and they came out a tenth brighter; the coarse triangle's own bulge lit the edges of shadows by 5 %. It asks only for
  coarse pixels, only where light is traced, and costs 0.05 to 0.15 ms at 2560x1440.
- **Lit it comes to the same**, traced and rasterized: blocks of twelve pixels within 3 % of the mean, all together within a thousandth
  (`from_afar_what_is_cut_is_lit_and_throws_its_shadows_as_the_finest_does_traced_and_rasterized`).
- **Shadows drawn by raster are cut by their own texels**: a cascade to `TEXELS_TOLD_APART`, half of one, the same everywhere in it as its light is
  parallel; a side of a lamp by the distance from the lamp. What that may move is added to the lift of the bias.
- **What has no hierarchy is drawn as ever**: posed bodies, what is strewn, and models of older packs. **What glows is drawn at its
  finest though it has one**: the eye takes glow from the material and could take it from any level, but a bulb is far brighter than what
  it stands before, so an outline off by part of a pixel dims it (Bistro's by 1 to 3 %, 8 % where they are small), and a scene's lamps
  are too few triangles for a coarser level to save any time.
- **A scene of fewer triangles than `LEAST_WORTH_CUTTING` is not cut**; `Eye::cuts` forces it either way (`Cuts`).
- **Mesh shaders were passed over**: indirect draws of runs need no second pipeline a pass, and `visible` is a tenth of a millisecond.

What it buys, ms at 2560x1440 while walking (RX 9070 XT, measured beside other work, six rounds by turns, before and after):

| | Bistro, traced | Sponza, traced | Bistro, rasterized | Sponza, rasterized |
|---|---|---|---|---|
| `compacted`, `parted`, `joined` | 0.004, 0.028 | 0.003, 0.034 | 0.010, 0.120 | 0.004, 0.042 |
| `visible` and `cut` | 0.250, 0.233 | 0.368, 0.238 | 0.230, 0.218 | 0.434, 0.252 |
| `surface` and `grounded` | 0.326, 0.380 | 0.406, 0.543 | 0.346, 0.346 | 0.496, 0.475 |
| `cast` and `holed` | | | 1.119, 0.892 | |
| `thrown` and `pierced` | | | 0.457, 0.370 | 0.180, 0.118 |
| the frame | 45.7, 45.7 | 41.4, 41.1 | 6.1, 5.8 | 4.7, 4.2 |

Both are scenes seen from within, their nearest parts at their finest, so there it breaks even traced and gains a little rasterized.
It is for what stands far and dense: 24 sets of Sponza's curtains, 30 to 180 m away, went from 2.3 to 0.6 ms of `visible` and from 4.8 to 1.3 of
`cast`, for 0.5 of `grounded`. On the card the hierarchies take 26 MB in Bistro and 85 in Sponza, half to two thirds of the corners and indices they stand
beside (`bytes_of_a_hierarchy`, which `makes_do` counts before textures are given their room), where every index in a word took 40 and 140. What a page not yet read
will take is reckoned from above (`most_bytes_of_clusters`), since how far apart its corners lie is not known before.

Measured and passed over, both of which would hold a triangle in three bytes: **a draw a cluster**, its indices bytes, 17 MB in Bistro and 51 in Sponza, but
the draws cost `cast` a third and the frame of `bistro-day` 0.35 ms of 11; and **corners fetched with no index buffer**, which shades each once a
triangle, half as much again for `cast` and 0.6 ms of the frame.

## Through a lens

What a view's lens and shutter do is in `lens.md`; here is what the passes cost while played, ms at 2560x1440 while walking (RX 9070 XT, the
median of five, measured beside other work). A still pays for no pass: it leaves through the lens.

| | Sponza's arcade, f/1.4 | the same, f/0.5 | a row of balls, f/1.4 | the same, all of it out of focus, f/0.5 |
|---|---|---|---|---|
| `focused` | 0.087 | 0.087 | 0.073 | 0.073 |
| `narrowed`, `reached`, `widened`, `evened` | 0.057 | 0.057 | 0.050 | 0.064 |
| `dispersed` | 0.032 | 0.140 | 0.498 | 0.781 |
| `lensed` | 0.171 | 0.145 | 0.106 | 0.123 |
| the lens | 0.35 | 0.43 | 0.73 | 1.04 |

| | Sponza's arcade, 0.02 s, at 0.3 m/s | a row of balls, 0.02 s, at 0.5 m/s | close to posts, 0.04 s, at 3 m/s |
|---|---|---|---|
| `strode` | 0.113 | 0.132 | 0.133 |
| `hurried`, `neared` | 0.023 | 0.025 | 0.027 |
| `smeared` | 0.226 | 0.271 | 0.679 |
| the shutter | 0.36 | 0.43 | 0.84 |

What a frame pays goes by how much of the picture is blurred and how wide, and both have a most (`lens.md`). A view that asks for neither
pays nothing. `focused` hands light and blur on in one picture of halves, for the light as it comes is four whole floats, slow to read between pixels.

## Counting rays

- **Every ray the tracer casts is counted into the pixel it was cast for**, and only where it is asked for. `struck` and
  `reachingThroughNothing` are the two places a ray leaves, and each adds one to a number the thread keeps
  (`castsARay`); the end of `reused`, `bounced`, `lit`, `fogged` and `traced` hands it to the pixel's word
  (`tallysTheRays`). A ray of fog, of water, of a bounce or of a light all pass through those two, so none is left out. A
  pixel of the fog's picture, which is half of each side, is the pixel it is met behind.
- **Asking is a specialization constant, not a branch** (`COUNTS_RAYS`, `Switches`, `Either`): the five programs are made twice,
  the second only once it is used, and a frame that is not asked runs the one with no counting in it. It binds a record of
  four bytes where the counts would be (`Tally::room`), which nothing writes.
- **The counts are reduced where they are made** (`Counter`). `unrayed` clears one word a traced pixel and the totals,
  every counted pass adds to the word of its pixel, and `rayed` turns the words into a picture, the total, the most and the
  number of pixels. Only those three words land, a frame late as `Culled` does (`Rays`, `Renderer::rays`), so
  nothing waits for them. The total is of the pixels traced, not the ones shown.
- **It is looked at as `Aspect::Rays`**: a heat from none to thirty-two a traced pixel, on a scale that is also drawn
  at the foot of the picture, and asking for it counts by itself (`the_picture_of_rays_is_a_heat_and_asking_for_it_counts_by_itself`).
- **The picture is a running mean of the frames, the totals are not.** A frame's own count is chance: a path ends or goes on,
  a light is picked or not, so the raw picture is speckle and says little of where the cost lies. `rayed` keeps a mean per pixel in
  records that stay in `Eye` (`records_staying_in`, updated in place), each frame's share of it the larger of one over the
  frames counted so far and `LEAST_SHARE_OF_A_FRAME` (a quarter), so the first frames are a plain mean and later ones
  forget what is older than about four. The mean follows no motion, as a mean in place cannot, so a walk smears it along;
  an eighth or a sixteenth smeared it into a blur that hid the structure, and a quarter keeps the structure and
  still takes the speckle down (a still view's picture changes several times less from frame to frame,
  `the_picture_of_rays_of_a_still_view_changes_far_less_once_frames_are_counted`). A tile's mean
  was passed over: it blocks the edges that the heat is looked at for. What is told beside the frame (`Rays`) stays each
  frame's own count, which the pane averages itself (`editor.md`).
- **The mean starts over** where nothing it holds is true any more: the first frame a pixel is counted, a frame after one
  that was not counted (`counts_rays`, so asking for the picture again never shows an old one), `Eye::start_over` (`Eye::jumps`,
  and the end of the frames that meter the light) and a change of the traced size, where the records held no longer fit
  their size and are made again (`a_change_of_traced_size_starts_the_count_of_frames_over_and_nothing_leaks_across`).
- **It costs the two small passes, about eighty microseconds at 1920x1080 (`unrayed` 19, `rayed` 59 with the mean, 28
  without; sponza, a walk on a Radeon), and the shaders no time that could be measured** (bistro-day, 42.1 ms with it and
  42.2 without, before the mean). Rasterized lighting casts none and counts none.
- **What it says is held to what the settings allow** (`a_pixel_lit_by_the_sun_alone_casts_one_ray_and_one_lit_by_the_sun_and_a_lamp_two`,
  `a_bounce_that_leaves_the_floor_for_the_sky_casts_about_one_ray_more_a_pixel`,
  `what_is_played_casts_as_many_rays_as_the_settings_allow_and_no_more`): a path may end early, so a bounce adds at most
  one a pixel.
- **A name a frame's picture or buffer lands under is a number**: `THE_TALLY`, `THE_LIKENESS` and `THE_RAYS` are the first, and
  what is asked for by sight starts after them.

## Looking inside

- **An `Aspect` of the picture can be shown instead of it**: what the G-buffer holds, light by itself,
  how much a pixel remembers, what one frame traced, the mean of all of them. A `Shot` says which
  (`Reveal`), and from how far across, so the picture can stand to the left of it. `revealed` writes it
  over a frame made in full, so nothing is forgotten by looking, the meter goes on reading the
  picture, and `bared` puts it through the same display mapping: a light is developed as the picture
  is, and what is already a colour only encoded
  (`what_is_revealed_is_what_the_surface_holds_and_the_picture_stays_beside_it`).
- **`levels` shows what was cut**: each cluster in a shade of its own, from violet for the finest to yellow for the coarsest, grey where a
  mesh has no hierarchy
  (`each_cluster_is_shown_in_the_colour_of_its_level_and_what_has_none_in_grey`).
- **`clusters-held` and `textures-held` show what is held against what is wanted** (`streaming.md`).
- The list is one enum (`aspect.rs`), which the build script also reads to number it for the shader.
- It is the engine's, not the editor's: a game sets `Revealed` in its world, `laurus` goes through
  them with F3 and captures one with `--shows`, the editor has a menu. Where walkers can stand is shown beside them and is no aspect: it
  lies over the picture (`navigation.md`, *Seen*). So are what scripts draw and what is solid, which F3 does not come to
  (`making.md`).
- **Any picture of the graph can be shown instead of the world, as it stood right after the pass that wrote it**
  (`Peeks`, `peeks_at` with a `Spot`). It is read in the graph by the version that pass wrote, so it outlives what
  later replaces it, and nothing is copied out or read back. The frame is made in full beneath, its light and its
  histories untouched (`a_picture_peeked_at_is_shown_where_the_world_is_and_the_frame_is_made_as_ever`), and what
  lies over the world still does. It costs a frame nothing unless asked.
- **Looking is seen in what is looked at**: the `Account` of a frame peeked at has the passes of it, `gauged`,
  `peeked` or `numbered`, and `framed`, and the picture lives until they have read it.
- The chosen picture is taken by one pass and laid over the world by another, `framed`: a single pass reading both
  would have to run before whatever replaces the chosen picture and after the whole of the world is developed, which
  is a cycle where the second follows from the first.
- How its numbers become colours is told by its format and by a coarse measure of what it holds (`gauged`): one
  number is a ramp, in doublings where it spans many; two are a way, grey where still; whole numbers are a colour each; a
  colour is as it is, a light is developed by its own mean, and what goes below nothing has grey for nothing. What is
  no number is magenta. A picture of another shape is fitted in, the world dim around it.

## Scale

Laurus is for open worlds and dense photorealistic scenes. Every structure is chosen for the
world it must eventually hold, not for the test scene in front of it.

- **A frame's cost follows what is loaded and seen, never the size of the world.** No pass
  walks every object, light or texture that exists, only those that are loaded, and those on the
  device; the processor walks what changed (*What the renderer is fed*).
- **Everything streams, against a budget.** Geometry, textures, acceleration structures and
  scene cells come and go as the view moves; each has a memory budget and a per-frame work
  budget, and a request past the budget waits or is served at a coarser level rather than
  hitching the frame or failing.
- **Coordinates are relative to the camera on the GPU.** World positions are wide on the CPU
  and are rebased before upload, so precision does not fall with distance from the origin.
- **Detail is continuous.** Geometry is stored in clusters with levels of detail chosen per
  cluster on the GPU (*Drawn by clusters*). What a ray hits is the finest there is, and a ray leaves a coarse pixel from
  there, so the traced world and the rasterized one do not visibly disagree.
- **Many lights are the normal case.** Sampling scales with the lights that matter to a
  pixel, not with the lights in the world.
- **Quality is what was asked for.** Resolution and rays a pixel are never moved to keep a frame on
  time: that was built, and the person who owns the project had it taken out.

## Vulkan

- **Vulkan 1.4 through `ash`, called only inside `laurus-vk`** (`dependencies.md`). The
  renderer sees safe types: a handle that cannot outlive its device, a buffer that knows its
  size, a command that cannot be recorded in the wrong state.
- **Required**: Vulkan 1.4 (`BASELINE`), asked of the loader and of the device by number; the
  extensions of `EXTENSIONS` (acceleration structures, ray tracing pipelines, ray queries, the
  deferred host operations they lean on, and pipeline libraries, which materials of code are linked from); and every `Feature`: buffer device addresses,
  the descriptor indexing a global table of textures needs, timeline semaphores, the scalar
  block layout every shader is compiled to, the draw parameters Slang writes a vertex's index
  with, block-compressed textures (`TextureCompressionBc`, or one scene's textures fill the
  memory), buffers bound a piece at a time (`SparseResidencyBuffer`, which every device that
  traces rays in hardware has, and without which a heap is copied whole to grow), storage images
  read and written without a format in the shader (the format is the picture's, said once in
  Rust), dynamic rendering, synchronization2, draws whose count the device wrote (`DrawIndirectCount`) and an index buffer
  bound with its size (`Maintenance5`), the three of ray tracing, samplers that reach along
  a slope (`SamplerAnisotropy`, or every floor is a blur), `ShaderClipDistance`, which holds each side of a
  lamp to its plot of the atlas while all are drawn at once, and `GeometryShader`, which no one uses
  but without which a fragment is not told its triangle: `REQUIRED`. Beside them, a compute shader adds up over
  its subgroup (`SumsOverSubgroups`), which compacts what is drawn. What is merely useful is optional: what
  FSR 4, XeSS and DLSS ask for is enabled whole where a device has it (`OF_FSR`, `OF_XESS`, `OF_DLSS`, `upscaling.md`), so is what
  keeps latency low (`Lowering`, *Latency* below), and mesh shaders, present timing and HDR metadata are probed when
  their code lands.
- **Passed over of what 1.4 offers**, each measured or read on RADV:
  - Copying pictures from the host without staging: the 1.9 GB of Bistro's textures land 55 ms
    sooner of a second, one thread laying them out at 7 GB/s; it takes 64 MB more of the device and a
    second path beside staging, which a device without it still needs.
  - Pushing what a pass binds in place of a flight's pools: 32 at once is all that is promised and
    all there is here, `lit` reads 35, and a frame recorded with it took the processor no less.
  - Reading back what was just drawn within one rendering: nothing here blends or lights in the
    raster, and a compute pass cannot use it.
  - Robustness told a pipeline at a time: none is asked of the device, and turned off by name the
    same code comes out.
  - One layout for every picture: an extension, so `State` would keep its layouts for the devices
    without it and grow a second way.
  - Indices of 64 bits and rotation over a subgroup: no mesh comes near 32 bits, and no shader
    passes values around a subgroup.
- **A feature is declared once.** `Feature` is the list; the one `match` in `features.rs`
  ties each to its field of Vulkan's structures, and both asking a device what it offers and
  asking for it at creation go through that match
  (`every_feature_asked_for_is_the_one_answered`).
- **A device that cannot run laurus is refused with everything it lacks.** `missing` is pure
  and names each lack; `NoAdequateDevice` lists every device found with all of its, and says
  so when none was found. `each_feature_left_out_is_named_alone` and
  `each_extension_left_out_is_named_alone` break it one requirement at a time.
- **Of the devices that can, the kind decides**: discrete, integrated, virtual, other, and a
  software one only when nothing else will do (`Kind`); of two of a kind, the first the
  loader lists.
- **A requirement is added with the reason it cannot be optional.** Hans required
  `VK_KHR_unified_image_layouts` for the driver it was written on and could not start
  elsewhere; Windows is promised, so a requirement is weighed against every driver.
- **Validation and synchronization validation run in debug builds**
  (`Validation::of_this_build`) where the layer is installed. An error the layer reports is
  logged and kept as a `Complaint`; every test that touches a device asks for
  `Validation::Required` and ends by asserting that none was heard, and
  `an_error_from_validation_is_heard_and_kept` proves the ear works. The tests need a device
  that can trace rays; `LAURUS_GPU=skip` passes over them.
- **What is inside the shaders is checked where a test asks for it**, by `Validation::RequiredOfShadersToo`. The layer
  reads all of a shader's code over again for every pipeline made of it, which was nine tenths of what every test on
  the card cost, and what it finds depends on the program and never on the frame. So all else (`Required`, a debug
  build) leaves that one check out, and a few tests of whole scenes hold every pipeline between them: every one the
  engine makes at once in the one that begins with `checks_too(Shaders::All)` for a frame and the one for a material of
  code, what is compiled only once it is used in those that say `Shaders::ThoseUsed` or open their device by
  `gpu_checking_every_shader_it_uses`, and all of `laurus-vk`'s own. **A new pass or a new variant of one goes into one
  of them.** Every other check, of synchronization too, runs in every test.
- **A test's pipelines are compiled once they are used** (`Gpu::compiling_once_used`): a studio has some 134 and a
  picture is drawn with a quarter of them, and the layer takes its time over each. What a pipeline compiles to is no
  different for it, and the tests of when pipelines are compiled open their device without it.
- **What a handle was made from, it keeps alive.** A device holds its instance, as everything
  made from a device will hold the device, so nothing is destroyed under what still uses it
  and no order of dropping is wrong (`a_device_outlives_the_instance_it_was_opened_from`).
- **There are two lanes**, `Lane::Frames` and `Lane::Loads`: the main queue, and where the
  device has a family that computes, binds memory and does not draw, a queue of it for loads, so bringing in
  a scene and building its structures does not hold up the frames drawn meanwhile. A device
  without one runs both lanes on the main queue
  (`loads_go_to_a_family_that_computes_and_does_not_draw`). Each `Queue` sits behind a lock of
  its own, so any thread may submit. Where the device decodes AV1 there is a third, `Lane::Films`, a queue of the
  family that does and of no other use (*Films*, below).
- **What both lanes touch is shared, never handed over**: buffers, and images that are copied
  into, are concurrent between the two families; a picture a graph makes stays exclusive to the
  main one. A frame's submission waits on the timeline of the loads for the newest one that has
  landed, once, which costs nothing since it has, and makes what it wrote visible there.
- **The frame is a graph that is sorted, not a list that is ordered by hand** (*The frame
  graph*, below). Hans executed passes in registration order with one state per image, which
  made work on a second queue "a replacement graph".

## Presenting

- **A surface is made from what the window says it is presented through**
  (`presented_through`, `platform.md`): on Linux libwayland's surface, which `laurus-vk`
  alone looks inside. The surface keeps the window's surface and its connection alive for as
  long as Vulkan holds their pointers. A window of no kind it knows is `WindowNotKnown`.
- **A device is opened for the surface it will present to** (`open_to_present`), so the main
  queue is one that can; a swapchain asks again and answers `DeviceCannotPresentHere` rather
  than trusting the caller, and a surface and a device of two instances are
  `OfAnotherInstance`.
- **A surface format is rated with the colour space it is paired with, never alone**
  (`preferred`): the pass-through colour space before the sRGB one and no other, since the
  window describes the pixels and the driver must not (`color.md`); ten bits before eight;
  never a format the hardware would encode itself, since the display mapping does the
  encoding. Half floats passed through are taken only where values past one are to be carried
  (`Carries::PastOne`), which extended linear alone asks for, and ten bits otherwise.
- **The renderer encodes for one description at a time** (`pixels`), which the session
  declares to the window before the frame that uses it (`follow_the_display`); `encoding_for`
  is what it would encode given what the compositor prefers and what the swapchain could carry
  (`could_carry_past_one`). An encoding that needs another format marks the swapchain stale, so
  it is made again before that frame is drawn and its pipelines follow its `Canvas`.
- **The swapchain is the size of the window in pixels** where the surface leaves the size to
  it, as Wayland does (`extent_for`); one image more than the surface's least and never fewer
  than three, within its most (`image_count`).
- **A picture is presented one of three ways** (`Presents`): in its turn, which is how a game is shown; the newest
  alone, which is how one is measured unpaced; at once, tearing, where a person asks for it. One the surface does not
  offer gives way to the first and is said once
  (`a_way_to_present_that_is_not_offered_gives_way_to_first_in_first_out`): a compositor without the tearing protocol
  offers no tearing. Changing it makes the swapchain again as a resize does.
- **In its turn, no picture is shown for less than one refresh, and nothing holds one for two.** Mesa sets a barrier with
  each commit and names the refresh after the last as its time, so frames of a refresh and a half came out at 2, 1, 2, 2.
  The time of a commit cannot be named from here: the older extension for it is not offered on Wayland, and the newer,
  present timing, is in no header of `ash` (`dependencies.md`). So what is paced is when a frame is begun (`scene.md`).
- **How long a frame waited is told apart from how long it worked** (`Renderer::waited`): for an image and for the
  recorder's turn.
- **An acquired image is always presented.** `acquire` lends the swapchain to a `Frame`, and a
  frame can only be cleared and presented (`clear`) or lent on to a graph (`presenting`), which
  presents it when it is run, so nothing else touches the swapchain meanwhile and no image is
  left acquired: a graph that is wrong, or draws nothing into the frame
  (`NothingDrawnIntoTheFrame`), presents it cleared before the error is returned. A wait that
  runs out is `NotReady`, not an error, so a hidden window never stalls the loop that also
  answers the compositor. The hosted window test
  `a_refused_graph_presents_its_frame_and_the_window_can_show_the_next` waits for presentation
  feedback on each failure and on a good frame afterwards, with validation on.
- **A swapchain that no longer fits says so and is rebuilt before the next frame**
  (`Presented::Stale`, `Acquired::OutOfDate`). Rebuilding waits for nothing: the old one is
  retired past the next submission, since what presents it waits on its semaphores and no
  submission of its own says when that is over. It brings its command pool with it, so the
  thread that frees it never touches a pool another is recording from.
- **The whole path is proven in a window**: `laurus-runtime`'s tests open one in the hosted
  compositor (`platform.md`), present through Vulkan under validation, and pass when the
  compositor has put the window on screen, the picture has followed the output's scale and
  validation has heard nothing
  (`frames_presented_through_vulkan_put_the_window_on_screen`,
  `the_picture_follows_the_scale_of_the_output_it_is_on`).

## Latency

A light frame was seen six refreshes after it was begun: Mesa gives a swapchain that presents in turn four images on a
compositor with the fifo protocol, and nothing waits in `vkQueuePresentKHR` while the card is the game's own (beside another program's drawing it blocks, `scene.md`), so the queue before the display fills. Laurus
keeps it short where a person lets it (*Low latency*, `scene.md`).

- **A frame waits for the one before the last to be shown before it is begun** (`waits_before_input`), so one picture
  waits for the display while the next is made. Where the way to the display takes longer than two frames are shown for, the pace
  lets three or four on it and the wait is for one earlier (`frames_on_their_way`, *When a frame is begun* in `scene.md`,
  `as_many_frames_are_let_on_their_way_as_is_asked_each_time`). Only where pictures are shown in their turn: one that tears or replaces
  the one before builds no queue there
  (`a_swapchain_that_shows_pictures_out_of_their_turn_waits_for_none_and_is_marked_still`). It waits by the second present
  wait where the device has it and the surface says it serves it, which is asked through `VK_KHR_get_surface_capabilities2`
  where the loader has it, by the first otherwise, and not at all where neither is offered (`PresentWait`). A present id rides every present of a swapchain that has them; a
  swapchain made anew never waits for an id of the one it replaced, and a wait gives up after `LONGEST_WAIT_FOR_A_PRESENT`,
  so a hidden window goes on (`the_frame_before_the_last_is_waited_for_and_never_one_of_a_swapchain_before`).
- **The vendor's marks are laid over it** (`Marks`): NVIDIA's Reflex (`VK_NV_low_latency2`) where the device has it and
  present ids, else AMD's Anti-Lag 2 (`VK_AMD_anti_lag`). Anti-Lag is told when input is read and before the present, by
  one index a frame, and told it is off when it is turned off, so RADV stops timing every submission
  (`anti_lag_is_told_of_input_and_of_the_present_by_one_index_a_frame`). Reflex has the swapchain made for it, its sleep
  mode set on every swapchain and at every turn, the sleep before input waited out on a timeline semaphore for no longer
  than `LONGEST_SLEEP_BEFORE_INPUT`, and its marks in the order NVIDIA asks, each with the id the frame is presented by
  (`reflex_is_marked_in_the_order_nvidia_asks_with_the_id_each_frame_is_presented_by`). Submissions are not told their
  present id: the third revision is the first to heed it. Reflex has been run on no NVIDIA card (`docs/TESTING.md`).
- **What a device offers decides the path, and nothing is refused for lacking one**
  (`a_path_is_chosen_for_what_the_device_offers_and_none_for_what_it_does_not`): each extension is enabled with the
  features it needs or not at all (`what_a_path_needs_is_what_is_asked_of_the_device`). A device opened with no window
  enables none.
- **The plan of a frame is pure** (`Latency`, `Step`): what to wait for and what to mark is worked out apart from the
  calls, which is what the tests hold, and a frame begun again without a present between is held back once
  (`a_frame_begun_again_without_a_present_between_is_not_held_back_twice`).
- **Measured in the hosted compositor at 60 Hz**, from when a frame is begun to when its picture is seen, in the middle
  (`laurus <scene> --frames n` says it): the lantern scene 99 ms as it comes, 33 ms (two refreshes) with the present
  wait, the first as the second, with Anti-Lag 2 or without; Anti-Lag 2 alone 99 ms, as it shortens the queue before the
  device and not the one before the display. Sponza 98 ms as it comes. Bistro in fog, whose frames are held to two
  refreshes and begun just in time (`scene.md`), 38 ms either way, but 101 ms against 44 at the 95th hundredth. Where it
  tears, so nothing waits for the display and the device draws as fast as it can, Anti-Lag 2 is what helps: 30 and 56 ms
  in two runs against 69 and 84 without it, 67 to 75 as it comes, and at the 95th hundredth 44 and 134 against 210.
- **Intel's XeLL is not built**: the XeSS SDK (3.0.2, July 2026) ships it for Direct3D 12 alone (`xell_d3d12.h`, and no
  header for Vulkan, where XeSS's upscaler has one), so a renderer that draws through Vulkan cannot call it on any system
  yet. It waits for the Windows backend and a Vulkan path of Intel's (`docs/FEATURES.md`).

## What lies over the world

- **An `Overlay` is corners, indices and pieces**, each piece of one sheet and cut to an area, in
  pixels of the whole picture and premultiplied. It names no toolkit: the editor's and a game's own
  panels come in the same way, one `Overlay` each, laid in the order a `Cover` lists them.
- **A `Cover` is the overlays and `world_in`**, which says where in the picture the world is seen and
  at what size it is rendered, so a viewport costs what its own pixels cost.
- **A `Piece` may stand in the world** (`Standing`): how far ahead it is, and what share of it is left
  where something nearer is seen there, which is nothing of a label and a quarter of an editor's mark.
- **How much of a place is seen is asked with a frame and heard some frames later** (`Sight`, `Seeable`,
  `sighted.slang`): sixteen points of a rect against what was nearest there. `Graph::read_once_it_lands` copies a
  small picture where the processor reads it, and it is read when the frame's slot comes round
  again, its fence already waited for, so asking never waits and what was asked last may be unheard
  (`what_is_read_once_it_lands_is_there_when_its_frame_comes_round_again_and_once`).
- **What a line would meet is asked the same way** (`Plumbs`, `Sounded`, `plumbed.slang`), of what the rays of the frame meet, so
  behind the eye and under a roof too, which no pixel can say. A `Plumb` passes the things it is told to, what is strewn and what is
  cut out of a surface; it says how far off the first of the rest is, which thing it is and how it faces. One with `ItsOwn` first finds
  the underside of what it passes along a line of its own and measures from there. It then begins from half way through the lowest part
  of it, and faces seen from behind until its underside are no floor, so what is sunk a little rises and what stands against a wall does not fall by
  the wall's inside (`what_falls_is_measured_from_its_own_underside_and_rises_where_it_is_sunk`). With nothing asked nothing of it runs.
- **What is outlined is drawn again, alone, at the size the picture is shown at** and through a view
  that is not jittered (`silhouettes`), so its line neither shimmers nor has the steps of a picture traced
  smaller, and is whole where something hides it. Each line (`Lined`) says its colour and how much of it
  shows where hidden. The line lies outside of it and is made of how far the nearest pixel of it is
  (`outlined.slang`). One width holds for all lines of a frame. With nothing outlined nothing of this runs
  (`what_is_outlined_has_a_line_around_all_of_it_and_a_fainter_one_where_it_is_hidden`).
- **A video over the whole screen is `Showing::Footage`** (`video.md`): a `Footage` holds its last still, four halves in
  the working space, and `screened.slang` draws it with bars into the working picture the pattern is drawn into, so it is
  developed for the display as the world is and an interface lies over it all the same
  (`footage_fills_the_screen_as_far_as_its_shape_lets_it_and_is_shown_as_any_light`).
- **`Sheets` are its pictures**, put up whole whenever they change, and one that is asked for and not
  there is `NoSuchSheet`.
- **`Layer` draws it in two passes**: the pieces into a picture of their own, and that over the
  world while both are encoded (`color.md`). With nothing to lay over a whole picture the world is developed straight into
  the swapchain. `Studio::filmed_under` gives the same without a window, which is how a panel is
  looked at by a test.

## Other eyes

- **What else is looked at in a frame is a `Glance`** (`eyes.rs`): an `EyeId`, a `Shot` of its own, one frame in how many it is
  drawn and after how many settled frames it rests. A `Cover` lists them, `Eyes` keeps what each remembers, and a `Piece` that
  `Shows::Eye` lays out what one saw last. Who draws the world lends the `Eyes` beside its own `Eye` (`Seen`), so a session, a
  picture and a test each have their own.
- **An eye looks at the world of the frame unless its `Glance` names another** (`world`), lit, placed and streamed by itself: how one who joins a game from the
  editor is seen beside its host (`an_eye_that_looks_at_another_world_than_the_frames_sees_what_it_would_there`).
- **Each eye culls, cuts its clusters, streams, meters, denoises and accumulates by itself**: all of that is in its `Eye`, and its
  graph runs on a `Recorder` of its own, so what the device tells a frame later is told of that eye alone. Any number of them see to
  the bit what one alone would (`eyes_open_at_once_each_see_to_the_last_bit_what_one_alone_would`).
- **But probes are shared** (*Probes*), so by raster and with bounces an eye sees what others taught the probes it asks: the same light, further
  settled and not the same bits. An eye that rests lights none.
- **Another eye is a graph of its own, run before the frame's**, and not passes within it. Its developed picture is kept
  (`Kept`) and read as any other, so a frame that shows it and does not draw it costs one read, the plan of the frame's graph is the
  same either way, and a graph's one permitted `bend` stays the frame's.
- **It is developed for the same display, in light and not yet encoded**, and turned by `shared/signal.slang` into what an overlay is
  laid in, so it is tinted, cut and seen through as any picture
  (`what_an_eye_sees_is_laid_out_tinted_and_cut_as_any_picture_is`).
- **It is made whole by our own resolve and never by a vendor's upscaler, nor are frames made between its own**: a
  vendor's holds a context a view (`upscaling.md`), made anew each time a size changes, and what is laid in a panel or beside others is
  small.
- **Eyes drawn one frame in the same number take turns** by where they stand in the list, so four drawn every fourth frame are one a
  frame and not four at once; an eye that is new, back from being unasked or of another display is drawn at once. One unasked for
  `FRAMES_KEPT_WHILE_UNASKED` frames is let go with all it held. One that `rests_after` a number of frames is not drawn while
  nothing it sees changes (`an_eye_is_drawn_as_often_as_it_is_asked_for_and_rests_once_it_has_settled`).
- **What an overlay is made of is seen by no other eye**: interfaces lie over the picture on the screen and are not in the world, so
  an eye that looks at a panel showing what it sees has nothing to look into without end.

## Memory

- **Memory is taken from the driver in blocks and divided inside `laurus-vk`.** A driver
  grants a few thousand allocations and no more, and a world streams in far more buffers and
  images than that. The device owns one `Allocator`; a block is `BYTES_OF_A_BLOCK`, or the
  size of the one thing that needs more (`bytes_of_a_block_holding`). An image larger than a block,
  or one the driver says is better served so, has an allocation made for it alone (`Needed`).
- **A block that empties is kept two seconds** (`KEPT_AFTER_IT_EMPTIES`) for what comes next, counted
  apart from what is in use, and given up at once when the driver has no memory left, which is
  then asked again (`a_block_that_empties_is_kept_a_while_for_what_comes_next`).
- **`Room` is what the device can spare**: the driver's own budget and use of the heap textures go to,
  which count every program, through an extension asked for where it is offered; without it four
  fifths of the heap and what is held here. `hold_to` holds it to less, which is how a smaller
  device is tried: `laurus capture --memory 2000`, and `--times` says what is in use, and how much of it meshes and structures hold.
- **What does not fit sheds its finest levels, the largest textures first and all alike** (`Fitting`),
  among those that are held whole; what is streamed has a policy of its own (`streaming.md`):
  the size none may be over is halved until what is held and what comes fit into four fifths of the
  room, the rest being for the frame's pictures. A `Loader` made by a world leaves those levels out
  as it loads; what stands there already is copied without them on the device (`Device::coarser`),
  into slots of their own, so no frame on its way reads what is gone, and the materials are told
  (`textures_that_shed_their_finest_levels_show_the_coarser_ones_and_give_room`). Intel's Sponza asks
  for 3.3 GB whole, looks the same in 2 and holds together in 1.2.
- **A running game looks at the room every frame** (`keeps_to_the_room`): with less than a sixteenth
  to spare it lets go of models nothing wears, and then sheds, a second apart, since memory comes
  back only once the frames that read it have landed. What is held whole grows no finer again until it
  is brought in anew.
- **What is left alone in a block mostly empty is moved out when a running game sheds**
  (`closes_holes_and_sheds_textures_over`), or the block would keep its whole size until the last
  thing in it goes. A block is mostly empty while less than a quarter of it is used
  (`is_mostly_empty`). Every texture the world holds is handed to `Device::coarser`, and one that loses
  no level is copied into a slot elsewhere when everything in its block was handed in with it and all
  of it finds room in other blocks of its kind (`to_empty`): the emptiest go first, and never into a
  block being emptied or out of one that took what another gave. A block holding anything else, as
  the white texel or a picture a graph keeps apart, is left, since moving the rest would give nothing
  back. Nothing new is put in a block being emptied until it empties or the next choice is made, so it
  empties once the frames that read the old copies land, and is then kept and given up like any other.
  The materials are told as with shedding
  (`a_texture_left_alone_in_a_block_mostly_empty_is_moved_and_the_block_given_back`,
  `a_texture_moved_out_of_a_block_mostly_empty_is_still_what_its_material_shows`). Buffers and a
  graph's stretches are not moved.
- **Dividing a block is arithmetic with no device in it.** `Spans` keeps a block's free
  stretches in order, gives the first that fits at the alignment asked for and joins what
  comes back to its neighbours, so a block whose contents are all returned is whole again
  (`spans_taken_and_given_back_at_random_never_overlap_and_all_come_back`).
- **Buffers and images never share a block** (`Holding`), so the granularity a device asks
  between the two never has to be padded for, but for the `Stretch`es a graph lays both in: there each fills
  whole pages of that granularity, so no two alive at once touch one page
  (`what_fills_whole_pages_shares_none_with_what_is_alive_beside_it`), and a stretch is in a block with stretches alone. Blocks are also apart by the kind of memory:
  `kind_of` takes the first kind the driver lists that fits and has what is wanted, which is
  the order the driver prefers them in.
- **Memory the host reads is mapped once, for the life of its block**; a buffer in it reads
  through its own offset and nothing maps or unmaps per use. A block taken for the device alone is not mapped though its
  kind may be one the host could see, as what a film's session stands on is, so what the host touches is put in mapped
  blocks alone (`what_a_session_stands_on_is_never_shared_with_what_the_host_writes`).
- **A buffer or an image knows its size and gives its memory back when dropped**: `memory` on the
  device says what is reserved for what is held and what of that is used, and a device just opened holds one white texel
  (`a_device_just_opened_holds_one_small_texture_and_one_block`,
  `what_is_dropped_gives_its_memory_back_and_the_blocks_with_it`,
  `small_things_share_the_blocks_already_reserved`,
  `what_is_larger_than_a_block_is_given_one_of_its_own`).

## Retiring

**Dropping a GPU object never waits and is never too soon.** Every submission
goes through the device, which numbers it and has it signal its lane's timeline semaphore; a
`Submission` is that lane and number. What is dropped goes to the device's `Graveyard` under the
numbers last submitted to each lane and is destroyed, its memory given back, once every timeline
has passed them (`what_is_let_go_waits_for_every_lane`): at
once when nothing is in flight, otherwise at the next submission or when something is retired
after it. So no caller counts frames, and a pipeline, a buffer, an image or a swapchain
replaced in the middle of play stalls nothing. A command buffer waits on the same numbers.
Waiting until the device is idle destroys what was retired before the wait and nothing since:
another thread may submit and retire the moment the queues are let go
(`what_another_thread_lets_go_meanwhile_outlives_a_wait_for_the_device`).

## Films

`FilmDecoder` (`laurus-vk/src/films`) decodes AV1 through `VK_KHR_video_decode_av1`, a session for one `Sequence`; what is
parsed and why is in `video.md`, whose vocabulary (`laurus_core::av1`) both sides share.

- **Optional, asked for when the device is opened.** `Films` is there only where a family of queues decodes AV1 and the
  extensions are offered; `Offered` then asks what is taken of the very profile a stream is in (depth, 4:2:0, with or
  without grain), and what is not is `FilmNotDecodedHere` with the reason (`Undecoded`), before anything is made
  (`a_film_of_another_depth_or_with_all_its_colour_is_not_decoded_here`).
- **Nothing a stream says reaches the driver unchecked.** `decode` holds the size, the tiles, their bytes, the points of
  the grain, the modes and every reference to what the session and the specification allow and answers
  `FilmMisdescribed` (`a_picture_that_does_not_hold_together_is_refused_before_the_driver_hears_of_it`), whatever the
  parser before it looked at.
- **What is referred to and what is shown are two images.** The pictures referred to are layers of one image only the
  decoder touches, nine for AV1's eight slots and the one being decoded, each told by which `Picture` is in it and not by
  the stream's slot numbers, so a picture kept in several is held once. What is shown is an image of its own from a pool,
  taken again once every `FilmPicture` of it is let go; only there is film grain, which references must not have.
- **One picture is decoded at a time**, on the thread that asked: `decode` submits and returns, and the next waits for it,
  since the bytes are written over. A frame waits for none of it.
- RADV answers no status query and tells of no damage inside a tile, so none is asked.

## Loading

- **What goes onto the GPU to stay goes through a `Load`**, a transaction: things are placed
  into it, and `finish` copies them all, builds the structures over them and waits. Until then
  none `has_landed`, a graph that would draw or trace one is `NotLoadedYet`
  (`what_has_not_landed_is_not_traced_and_indices_are_held_to_their_heap`), and a load dropped
  unfinished leaves nothing behind. It is filled and finished on any thread, so
  what must not wait for a load puts it on another.
- **No frame waits for a load.** What is taken in has landed on the other lane already, and the table of materials is a
  `Ledger`: `write` puts the runs that changed (`runs_that_differ`) in order on the frames' own lane, behind the
  frames that read what was there and before the next, and nobody waits
  (`what_is_written_between_two_frames_is_seen_by_those_after_and_not_by_those_before`). It has memory of its own and
  is no stretch of a heap, whose chunks are bound on the lane of the loads. A sheet of an interface, put up in the
  middle of a frame, goes the same way (`finish_among_the_frames`). A still of a video has landed before a frame hears of it, painted
  and waited for on the thread of its film (`Projector`), and is only put in place: held by a `Footage`, or taken for a
  texture of a parcel (`World::repaint`, which writes the parcel's materials anew,
  `a_texture_painted_again_glows_as_its_new_texels_say`). Waiting on a busy card held a stroke up for 250 ms;
  its worst frame is 12.
- **Loads finished together are one** (`takes_along`, `Loader::parcels`): each of its own waits twice for the card, once
  for its structures and once for their compacting.
- **Structures are built at a pace** (`Pace`): a load that `builds_at_the_pace_of` one builds and compacts no more triangles
  between two of its `turns` than a turn has room for, each turn's a submission of its own, waited for by the thread of the load
  (`structures_are_built_and_compacted_within_what_a_frame_has_for_them`). The two lanes share the card, so a second queue alone keeps
  no frame on time: a whole region built at once would be in the way of the frame beside it. A structure larger than a turn has one to
  itself and the turns after pay for it. Where nobody turns a pace, before the first frame or where a capture waits, and on the thread
  that turns it, nothing is held back: nobody waits for what he alone could bring
  (`who_turns_it_is_never_kept_waiting_by_what_it_builds_itself`). A card with one queue does the same on that one, a turn between two
  frames (`where_there_is_no_second_queue_structures_are_built_on_the_one_there_is`, `Device::open_with_one_queue`).
- **A `World` has one pace for all its loaders** and turns it once a frame, first thing in `World::streams`: `TRIANGLES_BUILT_A_FRAME`,
  131 072 for whatever comes at once, pages, models, regions and ground together, a compaction counting as much as a build. `World::built`
  says what was built and the most in one frame
  (`shapes_that_come_while_frames_are_drawn_are_built_a_little_a_frame_until_all_are_whole`,
  `shapes_come_as_well_to_a_card_that_has_one_queue_for_all`). Walked at 3 m/s down the nave of Intel's Sponza from the moment it is
  opened, 1280x720 on an RX 9070 XT, the worst of the first sixty frames, in which nearly all of it arrives, is 8.8 ms and was 12.9 with
  everything built as it came (medians of seven rounds by turns, beside other work); over the whole walk and in Bistro the difference is
  lost in the noise. Half the budget gains nothing more and brings a fifth less in while one walks.
- **A load may paint a texture itself** (`Load::painted`): a `Painting` is a compute shader, what it sees (textures that
  have landed, and the luma or the chroma of a `FilmPicture`), and the texture it writes, which lands with the load like any
  other. What it is given is checked against what the shader declares, and the submission waits on the lane of the films
  for the newest picture it sees, on the card and not on a thread. It is always finished on the lane of the loads, so a
  thread of its own waits for it and no frame does.
- **Vertices and indices live in one `Heap`**, a buffer that is at once read by shaders, drawn
  from and traced from, so what is rasterized and what is hit cannot differ. A `Placed` is a
  stretch of it that goes back when the last holder lets go and no frame can still read it
  (`a_heap_gives_back_what_was_dropped_and_says_when_it_is_full`).
- **A heap is as large as a shader may read and holds memory only under what is placed in it.**
  It is a sparse buffer (`Buffer::holding_nothing`), so nothing is said beforehand of how much
  will be loaded, an offset never moves while a world streams, and no shader learns of a second
  buffer. `Ground` binds memory a chunk of sixteen megabytes at a time as stretches are taken, and
  unbinds what is empty past two chunks, kept so that a world going in and out does not ask for the
  same ones again
  (`a_heap_holds_memory_under_what_is_placed_in_it_and_gives_it_back`). Binding is work of the
  lane loads go to: it waits for what that lane was given before and the next submission waits for
  it. Read this way a frame costs what it did from an ordinary buffer.
- **Textures are staged side by side** (`Load::textures`). Slots are taken in order, then workers write the levels
  straight to separate mapped buffers, each level starting on a 16-byte boundary. `Loader::textures` counts the padding
  after shedding levels and splits the batch at the same 256 MiB limit as other uploads. In five warm development
  runs of Bistro the median time spent staging textures including intervening submissions fell from 407 to 241 ms
  (`textures_staged_together_keep_their_order_and_their_padded_levels` checks the pixels).
- **A texture is a slot in one table for the whole device.** A shader declares
  `Texture2D textures[]` first in a set, with nothing beside it but the samplers below, and the
  table is bound to it without the pass saying so; a material holds the number. The table is only
  written once a texture has landed, and a slot nothing holds shows a white texel, so no number a
  shader can form reads a missing descriptor
  (`a_texture_is_sampled_by_its_slot_and_a_slot_let_go_is_white`).
- **How a texture is read belongs to its use, not to the texture** (`Sampling`): how it goes on past its edges
  (`Edges`: across and down, each `Repeated`, `Held` or `Mirrored`) and how it is filtered (`Filter`: `Smooth` or
  `Nearest`). The eighteen are eighteen samplers made with the device and fixed in the table's own set
  (`a_texture_goes_on_past_each_of_its_edges_as_its_sampler_says`), and the number of one sits above the slot in the
  word a material holds (`SAMPLING_FROM`), put there by `TextureId::past_its_edges` and `TextureId::filtered`. Five bits
  hold it, the slot has the lowest sixteen, as many as the most textures a table holds, and between them stands how a
  level fades (`streaming.md`). `sampled` is the one place that
  reads the word, so a cut, a shadow ray, an outline and the cascades' `holed` see the same edge and the same texels as
  the surface (`what_is_cut_past_the_edge_of_its_texture_is_cut_for_the_eye_and_for_the_light_alike`), and what swaps
  slots swaps the bits of the slot alone. Repeating smoothly is number zero and costs nothing: over five runs in turn
  Bistro's and Sponza's medians lay within 0.2 ms of the build without it, and picking the sampler by a branch was no
  faster.
- **What is read nearest is nearest both ways and blended between levels**: magnified and minified it takes one
  texel of a level, with no anisotropy, which a driver may otherwise filter across texels by, and it blends two
  levels where it falls between them
  (`a_texture_read_nearest_shows_each_texel_whole_where_a_smooth_one_blends_its_neighbours`). Minified smoothly, a
  texel of a tileset would take in the tile beside it at every level coarser than its inset (`2d.md`); nearest, one
  that lies inside a tile reads that tile at every level its texels keep apart. Levels are still made and blended, or
  pixel art from afar would crawl. glTF's minifying filter is not followed for the same reason (`asset.md`).
- **A bottom structure is compacted as it is loaded** (`Triangles` to `Bottom`), built in
  batches whose scratch memory is bounded. The first bytes of a vertex are its position, four
  normalised sixteen-bit integers, read by the build as they are stored; what undoes the
  quantisation is part of the instance's placing.
- **A `Bending` is a bottom structure that is never compacted**, since it is written again, and
  `Graph::bend` is the one pass that does it: it bends the corners, then refits or builds. A `Bend` of
  no structure only writes what others read of the heap, as the rings on water are (`water.md`). One a graph
  (`BentTwice`), and every pass after it that reads the heap or traces waits for it without saying
  so.
- **The top structure is built by the graph**, from the instances a frame names (`Traced`) or from records a pass
  wrote (`Graph::structure_of_records`, which is lent the `Bottoms` they may name), on
  the frame's own timeline, and keeps what it traces alive until that frame has landed.
- **Every triangle has two sides**, to a ray and to the rasterizer: nothing is culled by its
  facing, so a wall cannot be there for one and not the other.

## Pipelines

- **A pipeline is made for a `Canvas`**, which is what a swapchain or a `Recorder` says its
  pictures are: a pixel format on a device. `fits` says whether it still does after a
  swapchain was rebuilt, and drawing through one that does not is `PipelineOfAnotherFormat`,
  never a wrong picture; one made on another device is `OfAnotherDevice`.
- **`Pipeline::filling` covers the picture with one triangle** and no vertex data, from a
  program's vertex and fragment entry points; `Compute` runs a compute entry point over a size
  in pixels, the group it works in read from the SPIR-V. An entry the program does not hold at
  that stage is `EntryNotInTheProgram`. What is pushed must be exactly as many bytes as the
  program declares (`PushedBytesDiffer`).
- **A pipeline's layout is made from the bindings its program declares** (`Laid`), and a pass
  binds by the constants the shader build writes for them (`shown::bound::WORKING`), never by
  number. A shared module declares more than one program reads, so the shader build also says
  which bindings the compiled code uses (`used`, read from the SPIR-V) and only those must be
  bound. Before anything is recorded every pass is held to its program: something missing is
  `NothingBound`, something twice or not declared `NotBoundHere`, something of another kind
  `BoundAsAnotherKind`
  (`a_pass_that_does_not_bind_what_its_program_declares_is_refused`). Descriptor sets come from
  pools a flight owns and starts over when its turn comes again (`Sets`); bytes a pass is given
  are copied into one buffer a flight owns the same way. That buffer
  lies on the device where the host can write there (`OnTheDeviceWrittenByTheHost`) and in the
  host's memory only where it cannot: every pass reads the frame's description from it, and over
  the bus that was a quarter of a millisecond for `drifted` and for `merged` alone.
- **No shader module is made**: what a program compiled to is handed over in the stage that
  runs it (`Maintenance5`). Its 64-bit buffer usages and the second forms of binding and
  pushing would ask for another feature and more code to say what is said already.
- **What pipelines compiled to is kept for the next start** (`compile_beside`), in the folder
  whoever opens the device hands it: `pipelines` in the library. The file is named by the
  device, then by a digest of its driver and of the shaders (`DIGEST`, which the shader build
  writes), and one of the same device under another name makes way when it is written. It is
  derived, so nothing migrates: a file cut short, changed or of another device is compiled over
  (`taken_out_of`, `was_compiled_by`), since a driver trusts what it is handed, and one that
  cannot be written is a warning. It is written only when something new was compiled,
  which its length tells: a driver pads what it hands over by the order it holds it in, so a length a few bytes off is
  the same pipelines (`LESS_THAN_ANY_PIPELINE_TAKES`).
  What a game compiles takes over half a second, and a millisecond to take in; a driver that keeps
  its own cache is as quick until it drops it to make room for another program's. The driver fills the one cache from
  any thread (`FILLED_FROM_ANY_THREAD`) and only its destruction has to be alone, so that takes the cache itself
  (`pipelines_compiled_side_by_side_are_all_kept_and_taken_in_whole_by_the_next_start`).
- **A pipeline is declared where it is named and compiled when its `Device` says** (`Compiling`): at once from a device
  as it was opened, side by side with all else declared in the same `compiling_together` or, while who asked goes on, in the same
  `compiling_behind`, or when a pass first runs with it from `compiling_once_used`. A `Canvas` says the same for what is drawn. So `Painter`
  and what is below it name their pipelines one by one and know nothing of threads, and `Studio::new` compiles them
  all before it returns, unless its own `Gpu` compiles once used, which wins over both. The longest shader is begun first, and the error is the first in the
  order they were declared, whichever thread met it
  (`the_first_declared_of_those_that_fail_is_told_whichever_failed_first`). Binding a pipeline is what asks for it
  (`Laid::compiled`), so none reaches a command buffer uncompiled, and one that fails there is an error of `run`.
- **What no game draws with waits for who asks**: `traced`, which only a still capture uses and which alone takes
  1.7 s, `Peeks`, `Revealer` and `bared`
  (`what_is_for_looking_inside_or_standing_still_is_compiled_only_once_it_is_asked_for`). The frame that asks first is
  late by them, 10 ms for a peek. What a game may come to in the middle of play (clouds, water, an outline) is compiled
  at the start instead, since a world streams it in without warning.
- **A window is drawn to while what draws worlds is still compiled.** `Renderer::new` compiles what the pattern, the
  waiting picture and an overlay are drawn with, and leaves the rest to a thread behind it (`Behind`), so a first picture
  is up 25 ms after the device is open, 50 where AMD's upscaler is loaded, instead of after 0.75 s. Every pipeline is there and laid out from the
  start, so nothing is drawn with one that is missing: a pass that comes to one not yet compiled waits for it on
  binding it. The session shows a world only once `is_ready_for_worlds`
  (`a_window_moves_and_answers_while_what_draws_its_world_is_still_compiled`), and what failed to compile is the error of the
  next frame, whatever that shows. The thread keeps what was compiled for the next start, gives up what it has not begun
  when the session is left and is waited for, so leaving takes as long as the shaders being compiled, 0.4 s at most
  (`letting_go_of_what_compiles_behind_gives_it_up_and_waits_for_it`).
- **AMD's upscaler compiles its own at its first dispatch**, not when its context is made, so the first frame of a world is
  late by 0.8 s the first time it runs on a machine.
- **A first start compiles for as long as its longest shader takes**: `fogged` 0.38 s, `bounced` 0.37, `lit` 0.3, with the
  driver's own cache off; four threads are as quick as sixteen. Two things made shaders slow to compile, and neither shows in the Slang:
  - **RADV unrolls a loop of up to 128 turns over memory a group shares**, which made `metered` take 250 ms. Its loops over
    the bins and those over `PANELS_OF_AN_EDGE` say `[loop]`, and it takes 2.
  - **Everything is inlined, once for each place that calls it**, and a shadow ray is long. So the sun and the lights are
    two turns of one loop that share one ray (`Aimed`), which also took two fifths off the frame time of `fogged`. The same
    goes for where a light is chosen: the first meeting with the fog, a later one and a surface are one place, `arrivedAt`
    over a `Scatterer`, in the one loop of `gatheredAlong`, so `fogged` went from 0.58 s to 0.38 and `bounced` from 0.44
    to 0.37, and their frames got no slower. A new kind of light is added there and not beside it. What is left of
    `fogged` is the fog sampled twice (`metSomewhere`) and met along the path (`isMetFirst`), the textures of a
    surface and the shadow ray. The first meeting could join the loop that chooses its lights, for one `metSomewhere`
    less: 40 ms quicker to compile and 0.6 ms slower for every frame of `fogged`, from the registers it holds, so it stays apart.
- **`Raster` draws a list of `Draw`s from a heap** into several pictures and a depth picture.
  There is no vertex input: the vertex stage reads the heap by the index it is given, and a
  draw's number arrives as its first instance. Depth is reversed, cleared to nothing and passed
  by what is nearer, in the pipeline and nowhere else. `raster_flat` draws without a heap, each
  `Flat` so many corners cut to a `Clip`, and `laying_over` blends premultiplied colour, into as many pictures as it is given formats.
  Over what is there or over nothing is said as each target is named (`Over`). What is drawn is what a ray through the pixel hits
  (`what_is_rasterized_is_what_a_ray_through_the_pixel_hits`).
- **A pass also draws what another pass wrote** (`Pass::draws_as_counted`): a `Counted` names draws in records, the most
  there may be, where their count is and whether their indices are words or half words (`IndicesIn`), and a pass takes several, drawn in their order, so how much is drawn is decided on the device and never past the
  room there is. What the records hold is the shader's word; draws or a count past their end are
  refused (`MoreIsDrawnThanWasWritten`, `CountedPastTheEnd`,
  `what_a_pass_strews_about_is_drawn_at_once_and_traced_where_it_was_strewn`).
- **`laurus-vk`'s own tests draw with shaders of their own**, `tests/shaders`, built by its
  build script through `laurus-shader`.
- **The renderer's shaders are built by its build script** over `laurus-shader`, into a
  module of the crate, `shaders`, whose vocabulary is `laurus-vk`'s `shader` module.

### Materials of code

A material may be worked out by code that was compiled after the engine was built (`materials.md`). `Loader::coded` takes that code
(`SurfaceCode`, checked and never trusted), its values laid in rows of the table of materials, and how it looks until its code is ready.

- **Each code is a callable shader, and what meets surfaces is a launch that calls it.** Nine programs meet surfaces: `surface`, `traced`,
  `bounced`, `fogged`, `glazed`, `glinted`, `beyond`, `probed` and `basked`. Each is built twice from the one source: as it always
  was, with `plain/coding.slang`, and as a launch of rays with `coded/coding.slang`, where a row marked `CODED` is asked of the shader of its number.
  A launch differs from the program in that alone, so both light and trace alike.
- **What codes ask of a frame is its last field** (`ForCodes`), which the plain programs have empty and `what_codes_ask` gives to be written after the rest, for the maps of the sun too, so a field added to the
  frame goes before it (`what_codes_ask_is_the_last_that_a_frame_says`).
- **A world that wears no code draws with the plain programs**, which are the same to the byte as if there were no other, and opens no launch
  and makes no pipeline of one (`Codes`). The launches ship packed.
- **Writing the codes into the nine programs was measured and passed over.** The driver writes a function out at every place that
  calls it, so ten codes took `glinted` to 12 s of compiling and `traced` to 11, fifty to more than five minutes, and all of it again at each change of one.
  As callables one code takes 20 to 31 ms a program, side by side, the pipelines are linked in 2 to 3 ms, and what the others made is kept.
- **Code is joined to what answers it by our own hands** (`code::joined`): `launched/answered.slang` is compiled with the engine, holds everything code may ask for
  and has one hollow function; what a project's compiled to is put in its place, SPIR-V into SPIR-V, once it was checked (`Refused`). So the shape of the frame's
  bindings may change with the engine, and what a project cooked need not. The seam is a list of plain numbers (`SEAM`), and holds no struct.
- **No call goes on without an end** (`code/bounded.rs`). A card that does not come back is reset and the device is lost, so each loop is made to count as code is
  checked: where a turn begins, what the turn weighs is taken from what is left of `MOST_A_CALL_GOES_THROUGH`, and where that is too little the function returns.
  The number left is a variable of the hook, handed by pointer to every function that counts, so loops within loops and loops in what a loop calls draw on one
  budget. A turn weighs the words of its instructions, and more for what takes a card longer: a question asked of us, a matrix, a division, a function of the set, a
  place in an array found by a number, an array held whole. Recursion is refused, as is a function that gives a pointer.
- **Leaving is by returning, not by the loop's own way out**, so no value that way out would hand on has to be made up. The hook then puts back what it was handed,
  and `worksOut` finds `NOT_WORKED_OUT` where the reflectance would be and leaves the plain look standing.
- **A loop that is seen to end is left as it was written, to the bit** (`Turns`): one local variable set to a constant before it, moved on by a constant in one place each turn
  goes through once, and tested against a constant where each turn passes. Such a loop multiplies what its turns weigh, and is counted after all where that is over a
  quarter of the budget. That is no saving of the count itself: a counted loop is no longer unrolled by the driver, and its sums then round otherwise. None of the loops of
  `scenes/worked.toml` is counted
  (`a_loop_that_is_left_uncounted_ends_whatever_it_begins_steps_and_stops_at`, `a_loop_whose_number_may_not_move_on_as_it_says_is_counted`).
- **It is linked behind the frame** (`device.compiling_behind`): until a new code is linked its material looks as it was told to
  (`until_its_code_is_ready_a_material_looks_as_it_was_told_to`), and the pipelines there were are drawn with. Values are written with nothing linked
  (`values_are_set_anew_with_nothing_joined_and_other_code_once_it_is_ready`). A capture waits for it.
- **The same material said plainly and in code is the same picture** to a relative difference of 0.001 a pixel straight on, in a mirror, by paths through
  eight bounces and lit by raster, and of 0.005 once reconstructed from many frames
  (`a_material_in_code_is_the_picture_of_the_plain_one_wherever_it_is_met`). Measured, they part by 0.00008, 0.0009 and nothing at all by raster.
  Where it glows only the mean is the same, since it is found by chance and not aimed at
  (`what_code_makes_glow_lights_what_is_around_it_in_the_air_too`).

- **Code that cuts is asked twice**: what it looks like, and in a callable of its own (`holedMain`) whether it is there, which hands over four words and not the
  whole surface. `SOME_ARE_CUT` specializes the launches, so where no code worn cuts they hold no such call. Only a row marked `CUT_BY_CODE` is asked.
- **What cuts and is no launch has the codes written in** (`Holes`): `cut`, `holed`, `pierced`, `silhouette`, `lit`, `reused`, `bathed`, `flown`, `roofed` and `plumbed` are
  built a second time with `holing/coding.slang`, and `code::joined_among` puts every code that cuts into them, chosen by its number. They are made only
  while some code worn cuts, kept while the codes that cut are the same, and drawn with in place of the plain ones.
- **The plain programs do not ask**: `CODES_CUT` is false in them, and the compiler leaves nothing of the question but a branch or two with nothing in it.
- **Holes that move let the light in where lamps keep their maps**: a code that cuts by a value set anew, or as time goes, marks its material (`Holing`), and
  `Stood` counts what wears it among what changed
  (`holes_that_come_by_a_value_or_by_the_clock_let_the_light_in_however_it_is_lit`). So code that cuts as time goes has the maps around it drawn every frame.

What it costs, on a Radeon RX 9070 XT at 1920 by 1080, in ms a frame, with no code that cuts:

| All that is seen wears | `surface` | `bounced` | traced, in all | rasterized, in all |
|---|---|---|---|---|
| 50 plain materials | 0.21 | 1.6 | 9.1 to 9.5 | 3.3 to 3.8 |
| 1 of code | 0.72 to 0.77 | 1.9 to 2.1 | 8.3 to 8.6 | 4.2 to 4.3 |
| 10 of code | 0.78 to 0.83 | 2.1 to 2.3 | 8.5 to 8.9 | 3.7 to 4.4 |
| 50 of code | 0.81 to 0.86 | 2.2 to 2.6 | 8.7 to 9.0 | 3.9 to 4.5 |

The plain ones are not the slower: their glowing squares are aimed at, which the ones of code cannot be. So the cost is in being called at all, half a millisecond in
`surface` where all of the screen is, and hardly in how many there are. One ball of code among plain things costs nothing that can be told from the noise of the
whole frame. Ten codes seen for the first time are linked in 0.4 to 0.7 s and fifty in 2.9; from what was kept for the next start fifty take less than 70 ms.
**What the budget comes to**, on the same card: a loop through 64 layers of relief, three looks each, needs an eighth of it and one of 256 layers a half. All of a screen of
1920 by 1080 on code that never ends takes 9 to 41 ms a frame traced by paths, and the dearest found, which reads and writes places of an array found by numbers, 0.42 s and
1.4 s at 3840 by 2160; the system resets a card after ten. Counting costs the relief 1 to 3 % of `surface`, and code whose loops are seen to end nothing.

**From a text saved to its picture** goes 1.2 to 1.5 s on a busy machine and about 0.4 s of work: up to half a second until the file is found the same
twice, a quarter for `slangc`, and the linking. The launches add 4.3 MB to the engine.

## The frame graph

- **Every command of a frame is recorded through a graph, and the graph is in `laurus-vk`.**
  The layouts and barriers that make a command valid are preconditions of the foreign calls,
  so the types that make them true sit with the `unsafe`; the renderer declares the frame and
  records nothing itself. A pass is a kind of work (`fill`, `raster`, `compute`, `structure`,
  `upscale`, `read`), never a closure handed a command buffer, so what it reads and writes is what it does and cannot be declared wrongly.
- **Writing a picture gives a new version of it, and a pass names the version it reads.** From
  that alone the planner (`Declared`, arithmetic with no device in it) derives the frame: a
  pass runs after the one that wrote what it reads and before the one that replaces it,
  however they were declared
  (`a_reader_of_an_older_version_runs_before_the_pass_that_replaces_it`); a pass whose work
  reaches neither a reading nor the frame is not run
  (`a_pass_whose_work_reaches_nothing_kept_is_not_run`); passes that each wait on another are
  `PassesWaitOnEachOther`, never a hang. The order of declaration breaks every tie, the same way every frame.
- **No order is sought that puts work between a writer and who waits for it.** Tried and measured at 2560x1440: of the passes
  free to run, the first that does not wait for the one just run. It carried the fog, the metering and what is handed to the
  upscaler in between the passes of the light, took 16 MB more or less, and gained nothing that could be told from noise: over eight rounds by turns the middle
  difference was 0.3 ms of 28 in Sponza, 0.1 in Bistro and in its fog and none in the valley, while rounds of one scene differed
  by up to 4 ms, and by the fastest round it was slower in Bistro and the valley. A frame is nearly one chain, its few free passes end behind one that fills the device, and
  one that begins a thing waits for the stages that used its memory anyway. With those waits left out, which is not
  allowed and so the most any order could win, it was 0.3 ms of 69 in Bistro's fog and 0.2 of 31 in the valley.
- **What a frame makes and is done with lies in one stretch of memory, whatever its shape**: pictures, records, structures
  and the scratch they are built in are laid over one another wherever one is done before the other starts, so a
  frame holds the bytes that are alive at once and not those it names. `Placing` is arithmetic with no device in it:
  from how long each lives and what the driver says it needs (asked of the description, before anything is made) the
  largest is laid first, at the lowest offset that nothing alive beside it reaches
  (`however_a_graph_is_declared_no_two_things_alive_at_once_meet_in_a_byte`), which comes within a tenth of the least
  there could be (`things_take_little_more_than_what_is_alive_at_once`). There is a stretch for each kind of memory,
  one in all where one kind serves everything, and more where the driver grants none so large. What is kept, left or stays,
  and an image the driver would rather allocate for alone, lie apart, shared as ever by what has the same shape and uses.
  At 2560x1440 as played, all a graph holds went from 1435 to 1187 MB in Sponza, 1378 to 1158 in Bistro, 1442 to 1204 in
  its fog and 2206 to 1667 in the valley, whose structure of a million instances needs its scratch for one pass. Frames take as
  long as they did, but for a third of a millisecond of 30 in the valley, nearly all of it where its structure is built. A stretch
  for buffers alone takes most of that back and 288 MB more, 96 in Bistro, so it seems that records are written slower
  where pictures lay before, on the one card it was measured on (RDNA 4); why is not known.
- **Who takes memory over waits for everyone who used a byte of it**, in this frame or the one still in flight before it,
  since both are of one queue and a barrier reaches back over submissions. `Trail` keeps for each byte of a stretch
  who used it last, and a thing that begins starts from that (`State::over`), so its image comes from no layout and
  nothing of before is carried over, which is also all the specification asks of an image that was written through another.
  A barrier on an image speaks only of writes through that image, so one over all memory goes beside it (`take_over`):
  validation hears the difference between buffers and is deaf to it between images, so
  `the_account_of_a_frame_of_a_scene_holds_together_and_names_what_it_is_made_of` reads the barriers themselves. A graph that fails
  while it is recorded leaves the trails as they were (`steps_back_to`), since what it recorded never ran.
- **A pass that replaces a thing writes all of it that anyone reads.** What it leaves out is whatever another thing had there, no
  longer what the last frame drew. `spoils_what_is_taken_over` fills memory with a word each time it is taken over, and
  `a_frame_is_the_same_whatever_lay_in_its_memory_before` holds the frame to the same bits under three of them; a new pass is
  tried the same way.
- **A pass replaces what it writes or builds upon it.** Replacing needs nothing of the version
  before and does not carry its pixels over; building upon one (`writes_upon`) needs the pass
  that wrote it and keeps what is there
  (`a_shader_that_stores_builds_upon_what_was_drawn_before_it`). Pictures and `Records`, bytes
  a shader reads and writes, go by the same rules.
- **A pass may run as many groups as an earlier one wrote** (`compute_as_written`): the counts are read from `Records` as any
  others are, and a place past their end is refused (`DispatchedPastTheEnd`).
- **Barriers follow from what each pass does.** `Use` is what a pass does to a resource: the
  stage, the access, the layout and whether what is there must survive. `State` is what has
  happened to one so far, its last writer and everyone who has seen that write since, and
  `moved_to` gives the barrier from the one to the other, or none when a reader comes to what
  its stage has seen already (`a_second_reader_at_the_same_stage_waits_for_nothing`). A resource
  keeps its state from frame to frame, and an image a swapchain has just lent starts as
  `ACQUIRED`, waiting at the stage its semaphore is waited at.
- **A place is found again while the plan stays the same**, so a steady frame makes nothing
  (`a_steady_frame_makes_nothing_and_a_changed_one_only_what_it_needs`, `Ran::made_anew`). One not in use is held for
  `RUNS_A_PLACE_OUTLIVES_ITS_USE` graphs, its memory being shared anyway, so a pass that comes and goes costs nothing
  after the first time. A stretch stays while what is asked fits and fills three quarters of it, and one larger than
  a block grows by steps, so a window drawn larger by hand does not ask the driver for memory every frame.
- **An image is made for the uses the plan gives it**, so one that is only drawn into and
  sampled is never made storable, which costs it the hardware's compression.
- **What outlives a graph is put in a `Kept`.** `keep_picture` says that a picture is there for
  the next graph, which asks with `picture_left_in` and is answered nothing where the size or
  the format is another, or nothing was kept: the first frame, a resize and a cut are one case
  a pass must answer, never a stale read. What was there before goes back to the pool and is
  drawn into again, so a history is two images that trade places. What an earlier graph left is
  only read (`Misdeclared::OnlyRead`), but for what is asked for with `records_staying_in` or `picture_staying_in`, which is built upon where
  it lies and stays there
  (`records_that_stay_are_built_upon_where_they_lie_and_a_graph_that_fails_adds_nothing`,
  `a_picture_that_stays_is_drawn_upon_where_it_lies_and_loses_only_what_is_wiped`; a picture asked for uses it was not made
  with is refused, `StaysForOtherUses`), and a graph that fails leaves it where it was
  (`a_graph_that_fails_leaves_what_was_kept_where_it_was`).
- **What is wrong with a graph is said when it is run.** Declaring never fails in the
  caller's hands: the first fault is kept (`Misdeclared`, a pipeline that does not fit, a
  picture with no pixels) and `run` returns it, after presenting cleared the frame the graph
  was lent. So a frame is presented in one place whatever went wrong before it
  (`what_is_wrong_with_a_graph_is_said_when_it_is_run`).
- **A `Recorder` runs graphs and keeps between frames what they need**: the images pictures
  live in, and `FRAMES_IN_FLIGHT` command buffers, each waited for only when its turn comes
  again, so recording a frame never waits for the one before it.
- **Memory no graph uses any more is let go**, and so retired like anything
  else (*Retiring*, above;
  `an_image_no_graph_uses_any_more_is_given_back_once_its_last_frame_has_landed`).
- **Every pass is timed by the device** between two marks (`Clock`), read without waiting when
  the flight that wrote them comes round again: `Recorder::timed` is the frame before last.
  `Recorder::measured` says which run they were of and when it began (`profiling.md`).
- **A graph that asks for it is accounted for** (`is_accounted_for`, `Account`): passes in the order they ran with
  what each read and wrote, as which version, through which binding and after which barrier, what was dropped and
  why (`Dropped`), and for each picture and buffer how long it lives, where it lies to the byte (`Lying`) and what shares any of
  those bytes, what it weighs and whether it is kept. It is plain data, no handle and nothing borrowed, and a graph that does not ask pays a branch
  a pass. **It travels with its flight**, so the times in it are of that very graph: `Recorder::account` is the frame
  before last as `timed` is, and `waits_for_the_account_of_the_last` waits, for a capture
  (`an_account_comes_with_its_own_frame_and_only_where_one_was_asked_for`).
- **Nothing in a graph is given a name by who declares it.** A `Spot` is made of what wrote a thing: the pass, which
  of that name it is, and the name the shader gives the binding (`NAMES`, beside a program's bindings), so
  `surface.diffuse` or `smoothed#2.after`. Within one `Account` a pass is its index; from frame to frame, as passes
  come and go, it is found by its `Spot`, which `Graph::picture_at` answers with the version that pass wrote
  (`a_picture_is_found_by_the_pass_that_wrote_it_and_seen_as_it_was_right_after`).
- **What is read once it lands comes back the same way** (`Graph::read_once_it_lands` of a picture,
  `Graph::read_records_once_they_land` of records, `Recorder::landed`), into buffers the flight keeps for the
  next time. Each is given a name by who asks: the tally of what was culled has one of its own (`THE_TALLY`)
  that no question about what is seen is ever given, and so has the small picture kept beside a save (`THE_LIKENESS`).
- **A likeness is the frame made small** (`likened.slang`, `likeness.rs`): the developed light before anything is laid over it, every
  small pixel the mean of those beneath it, drawn only in a frame that was asked for one (`wants_a_likeness`). It is taken where
  it has landed (`take_likenesses`), and who is about to stop drawing lands it with `wait_for_likenesses`.
- **Reading a picture back waits for its frame to land**, so it is for tests and captures;
  a frame that is presented waits for nothing it reads. A picture is of a `Format` named for what it holds;
  tests draw into thirty-two bit floats, so what a shader wrote is compared without the
  rounding of a display format.

## Shaders

- **Slang, compiled to SPIR-V by `slangc` while building**, and never linked in. What the engine draws with is all
  compiled then; only a material a project writes itself is compiled later, on the machine it is written on (`materials.md`). A BSDF, a light and a material are interfaces with implementations, not `#define`
  variants.
- **`laurus-shader` is the build step**, a library a build script calls (`build`, with a
  `Request` naming the folder, where to write, and where the vocabulary lives). Every `.slang`
  file directly in the folder is a program, compiled whole with all its entry points and
  named as a Rust module is; a folder beneath holds the modules programs import, and
  `also_imported_from` names further folders, which is how a module generated while building
  is found. Beside each
  program's SPIR-V it keeps the compiler's reflection, and it reports every source read
  (`read`) so the build script can tell cargo what to watch. Programs are compiled side by side, and one is compiled
  again only when something it was made of has changed (`Bench`): beside its outputs lies a digest of the compiler, how
  it was asked, every source it read, what the folders it imports from hold, and the outputs themselves
  (`only_a_program_whose_sources_changed_is_compiled_again`,
  `a_program_compiled_into_what_was_spoiled_since_is_compiled_again`).
- **A specialization constant is no binding** (`[vk::constant_id(0)]`): the reflection lists it and the build leaves it out
  (`a_specialization_constant_is_no_binding_and_leaves_the_program_as_it_was`). `Compute::switched` makes a pipeline with those
  of its `Switches` on, and a pipeline that sets none is made exactly as it was, so what is kept for the next start is kept.
  What only some scenes ask for is left out of the rest the same way (`Weathered`, `weather.md`; `Uncommonly`, *Cloth and its sheen*).
  A part that asks rays is left out by an entry of its own instead (*Light that seeps*).
- **A shader that warns does not build**, and a compiler that is not installed is
  `CompilerMissing`, which says what to install.
- **One layout, and it is the scalar one.** Every program is compiled with scalar block
  layout and column-major matrices, so a field sits where C would put it, a matrix is its
  columns as `glam` stores them, and no vector drags sixteen bytes of alignment behind it.
  The device feature it needs is required (`ScalarBlockLayout`).
- **A struct shared between Rust and a shader is declared once, in Slang.** Every struct a
  buffer or the push constants hold is mirrored in Rust from the compiler's reflection, with
  the padding spelled out as fields so no byte is left unnamed, a `ZEROED` constant, and a
  compile-time assertion of its size, its alignment and every field's offset: a mirror that
  disagrees with the shader does not compile
  (`a_layout_assertion_that_is_wrong_stops_the_mirror_from_compiling`). Each mirror
  gives its `bytes`, written field by field at the offsets the shader reads them from, so a
  crate that forbids `unsafe` hands a struct to the GPU without a cast
  (`the_bytes_of_a_mirror_are_its_fields_at_their_offsets`). A struct two programs
  share is written once and must be laid out the same by both (`StructDiffers`). What has no
  Rust counterpart is refused by name and reason (`FieldNotMirrored`, `Unmirrored`). Hans
  declared each struct twice and kept them equal by test, and layout drift was still one of
  its largest classes of bug.
- **Entry points are read from the SPIR-V itself** (`entry_points`), since the compiler's
  reflection leaves the stage of a ray tracing entry point out; bindings (set, binding, kind,
  count) and the size of the push constants come from the reflection. A compute entry point
  carries the size of its group, read the same way.
- **The generated module names its vocabulary by path.** The stage, entry, binding and
  program types belong to whoever consumes them; the tool writes the path it was given in
  front of each, and its own tests compile the result against a stand-in
  (`the_mirror_compiles_and_its_layout_assertions_hold`).
- **Shader source keeps the no-comment rule**; the lexer reads `.slang` (`rust-style.md`).

## Carried over from hans

Each of these cost hans a bug no validation layer reported.

- **A GPU object replaced while a frame may still use it is retired for the frames in flight,
  never dropped.**
- **A non-fatal error in a pass never loses an acquired swapchain image.**
- **Staging is a transaction**: once recorded it is submitted, and a failure rolls back the
  one asset, not the batch.
- **Depth is reversed with an infinite far plane, everywhere**: every comparison, reduction
  and bias follows the one convention.
- **Temporal history belongs to a view.** A cut, a teleport or a new view resets every
  consumer of history, and a history read names the pixel grid it was written in.
- **An acceleration-structure instance follows its object's transform every frame**, static
  or not, and is built from the same vertices the rasterizer drew.
- **A ray names the instances it may hit** with an explicit mask; none is traced against
  everything by default.
- **The mask of an instance says whether it moves** (`Stillness`, `stillness.rs`): `MOVES`, `STILL` or `STANDS`, which
  nothing carries though nobody said it is static (`decals.md`), written into the
  high eight bits of its record in the top structure and into its `Instance`. All lie inside `NOT_CUT`, so a live
  trace sees them alike, and what traces still things alone names the one. The Slang constants are generated from the Rust
  enum while building (`generated/stillness.slang`), and what is strewn is always `MOVES`, as the wind bows it.
- **Light is counted once.** An emitter that is sampled as a light does not also contribute
  through a path that happens to hit it.
- **A resource shared across queues carries its dependency on a timeline**, and one queue's
  stage mask is never copied into another queue's barrier.
- **A surface format is rated with the colour space it is paired with**, never alone.
- **A vendor runtime is loaded by full path against a pinned digest**, never by a bare name
  the working directory could answer.
