# Features

What is not built, by area, and the decisions still open. `ROADMAP.md` explains the entries
and holds what comes next.

## Rendering

- [M] **What a camera does to a picture** (`color.md`, `render.md`): depth of field and motion blur, each said by a `view`,
  eased by a shot of a cutscene and set by a script as its grade is, and none unless asked for.
  - Depth of field by an aperture and a distance, or by a thing that is followed, traced through the lens in a still and worked out from the depth while played.
  - Motion blur by a shutter, from the motion the upscalers are told already, and never of what a person's own turning smears unless they allow it.
  - A person can turn off motion blur and depth of field among their settings, whatever a game asks.
- [S] **Grades, further** (`color.md`, `scene.md`): the editor's viewport shows a grade as it is changed in the inspector only once one stands at the
  view again, as it does `stops` and `white`, and *Add view from here* carries none. A `.cube` with a curve before its cube, or one marked for video's
  range, is refused, and tables made for PQ or the logs of other cameras are not offered.
- [L] **Weather**: rain, snow and what they do to a place, from one part of the whole scene that a script or a cutscene eases from one weather to the next, with
  the `clouds`, `fog` and `wind` there are led along with it.
  - What falls is seen near and far, lit as particles are, blown by the wind, and kept out from under roofs.
  - What is under the open sky turns wet: darker, smoother, puddles gathering where the ground is flat, drying after; snow lies on what
    faces up, and is trodden down. By the eye and by every ray alike, so a mirror shows it too.
  - Rings on water and on puddles, streaks on panes, the sound of it on what it falls on and muffled indoors, lightning that lights the clouds and thunder after it.
- [M] **Daylight kept out of closed rooms, lit by raster** (`render.md`): by day, probes outside a house of walls 0.2 m thick light its inside,
  grey all over where the tracer has it black. A stored distance cannot tell inside from outside; a ray can. It is to be held by a closed
  house of real walls at noon against the tracer. What was tried halved it and did not close it.
- [M] **Penumbrae of lamps, lit by raster**: a lamp is a point to its shadow map.
- [M] **Sharp light from what glows, lit by raster**: it is smeared within about a metre and casts no shadow of its own.
- [S] **Light tinted by the glass it passes, lit by raster**: shadow maps leave glass clear, so the ground behind it takes no colour.
- [S] **Particles lit by the probes**: lit by raster they still take the unshaded sky, even indoors.
- [S] **Cheaper shafts of light, lit by raster**: `shafted` takes 2.5 ms with 92 lamps in fog.
- [S] **Light going round in dense murk, lit by raster**: about a tenth too dark.
- [L] **Probes filled without ray tracing** (`render.md` has the design): what a device without hardware ray tracing runs, which means
  opening one and building no structures there.
- [S] **Stills of large scenes clean sooner** (`scene.md`): Sponza has 6.9 steps of 255 left after the 2048 frames a capture takes at the
  most, and `valley` 1.5, after six to nine times as long as 256 took. Left: a tracer that is less noisy there, or a filter over what is left.
- [M · blocked: headers of Vulkan newer than 1.3.281 in `ash`] **What came after Vulkan 1.4**: present timing and one
  layout for every picture. `dependencies.md` says what else to weigh once either is needed, `render.md` what of 1.4 was
  passed over.
- [L] **The frame graph, further.** It sorts passes, drops those nothing needs, derives every barrier and lays what a frame makes
  over one another in one stretch of memory (`render.md`). Left, once anything asks for it: state per subresource, for a pass that
  makes mip chains; and passes on the second queue, which loads already have to themselves, so work inside a frame can
  overlap its drawing. Who used a byte last is kept for one queue alone (`Trail`), so the second queue has to begin there.
- [M] **The shader build, further.** Debug information in debug builds and optimisation in
  release, parameter blocks, half-precision fields mirrored, variants chosen by
  specialisation, and reloading a changed shader in the editor without a rebuild.
- [M] **FSR 4, further** (`upscaling.md`). Left: carrying AMD's libraries with an exported game, which their
  licence allows with its notice beside them; telling the upscaler where a reflection or glass moves apart from
  its surface, by a mask; and thin wires, which neither upscaler holds together at half of each side.
- [S · blocked: an NVIDIA card] **NVIDIA's DLSS and DLAA, tried** (`upscaling.md`, *What has not been tried*). They are
  built and tested up to the card. Left: running the slats and the walk on one, which tell whether the signs, the depth
  and the pre-exposure are right; its cost and its distance from the reference beside FSR's; whether validation is silent
  about it; and whether its version is told. A game exported with its library owes NVIDIA's marks, credits and notices,
  which exporting does not check.
- [M · blocked: an NVIDIA card] **NVIDIA's Ray Reconstruction**: DLSS's denoiser and upscaler in one, a second
  `Denoiser` behind the seam our `Filters` sit behind (`render.md`, *Behind a seam*), already first in the order on
  NVIDIA's cards and refused there as not taken in. Left: its library taken in and run through NGX as DLSS's is
  (`upscaling.md`); a pass handing it the guides its way (specular albedo from `specularShareOf`, normals
  and roughness, linear depth, the distance of mirrored paths on every pixel) and the noisy light composed; the
  upscaler set aside while it runs and its menus saying so; and a card to try it on.
- [M · blocked: an NVIDIA card] **NVIDIA's frame generation** (DLSS FG): a frame between each two on NVIDIA's cards, as
  FSR's is on the others, through NVIDIA's Streamline, whose frame generation runs on Vulkan, with Reflex beside it as it
  asks.
- [S] **XeSS, further** (`upscaling.md`). Left: running it on an Intel card, whose path through the driver's store and
  the configuration manager has not been; and the slats test moving, which XeSS passes at 0.152 against 0.16.
- [M · blocked: the Windows backend] **Intel's frame generation** (XeFG): the 3.0.2 SDK offers it for Direct3D 12 alone,
  through a swapchain of its own.
- [M] **FSR frame generation, further** (`upscaling.md`, *Frame generation*). It runs on 3.1.6. Left: 4.0.2, which
  is refused on RADV until AMD writes valid SPIR-V or Mesa takes storage images of 16-bit floats, then held
  to the RADV that does; a frame between where the refresh varies or pictures tear, where none is made yet; a hosted
  check that the generated picture and the frame's own are each shown a refresh, where only the pace's model holds it;
  and `Lags`, which counts a frame seen when its generated picture is.
- [S] **Grain as a look, further** (`color.md`). Left: looking at it in a window on a real display, in HDR and between generated frames; keeping
  it off what glows a little under white, as the shade of a lantern, where a traced picture has none; and off the pictures of single passes a
  person opens to look inside.
- [M · 0.1.0] **A meadow walked through as clean as it was** (`render.md`): its blades are blurred by the wide gather on the move, so its walked error is
  still above what it was before reuse, and gathering more sharply gives half as many specks again. The aisle of `intel-sponza` has more specks walked too, most of them lit threads beside dark folds.
- [S · 0.1.0] **The bakery's frame as cheap as before reuse**: 19.4 to 19.9 ms where it was 14.6 at 1280x720 on an RX 9070 XT, for a view that looks through a
  shop window now pays for the light on its panes. `render.md` has what was tried: sharing lamps or paths every other frame saves 0.5 ms and costs light in a dim room.
- [S] **A weave lit by one lamp far aside keeps its light** (`render.md`): it has 0.63 to 0.83 of it, by the estimate of how each thread faces the light
  (`answeredAgainstTheFlat`), without which it is whole.
- [S] **The truth of the arcade settled** (`scene.md`): it is 12 % brighter after 16384 frames than after 1024, for no reason found, and `--scored` stops at 4096, so its
  errors are held to what is not yet the truth.
- [M · blocked: AMD's ray regeneration on Vulkan] **AMD's ray regeneration** on AMD's cards, as a `Denoiser` behind
  the same seam (`render.md`, *Behind a seam*), already first in the order on AMD's cards and kept from them as
  shipped for Direct3D 12 alone: FSR SDK 2.4 carries Ray Regeneration 1.2.1 for it and Windows 11 alone, on an RX
  9000 or later. Once a Vulkan one exists: its library taken in, pinned and loaded as FSR's is (`upscaling.md`), and a
  pass handing it the guides its way, the sun as a distance to what shades it and the distance of the diffuse bounce
  among them.
- [M] **Particles that meet what is around them** (`particles.md`): chosen for each `particles` part and off unless asked. What is let go meets walls, ground, things that move and water, whether or not they are
  in view, and as the part says it bounces, slides down, stays where it struck or is gone; drops that strike let go a splash of another `particles`, and may leave a wet mark that dries. To be
  settled: where a particle is follows from its birth and its age alone, which nothing that depends on its way can, so those that meet things keep a little on the card, its last bounce and when, and the rest stay as they are.
- [M] **Particles, further** (`particles.md`). Left: smoke that shades the ground and itself; particles seen in mirrors, through glass and in water; flames that light what
  is around them without a lamp hung in them.
- [M] **Decals, further** (`decals.md`). Left: marks on skin that stretches, which go stiffly with one joint and slide; a mark across a
  crack, which stays on one piece as the thing breaks; and a dropped picture whose box has the proportions of the picture, and not a
  square's.
- [L] **A material model for photorealism.** Layered surfaces (coat, sheen, transmission,
  subsurface), grain along the tangent, thin films, hair and cloth, measured against a reference, each a Slang implementation of
  one interface; glTF's extensions say most of them (`asset.md`).
- [M] **Clouds, further** (`render.md`). Left: a second, thin layer high up; clouds lit from beneath once the sun is
  under the horizon, whose light is now never taken to stand lower than a steepness of 0.1; what a cloud takes of a
  lamp's light where the ray between them crosses the layer; and a scene of `scenes/` that has clouds.
- [M] **Smoke and mist, further** (`render.md`). Left: an uneven murk that drifts, since it is even and stands still;
  more than sixteen in a frame, chosen by what is seen and not only by what is near; and less grain in the dark parts
  of a smoky room while one walks, where history is heeded for few frames.
- [M] **The shadow of a mountain and of a cloud on the air before it**: shafts of light at dusk and dawn and through
  gaps in the clouds. The haze before the eye is lit as if nothing stood in the sun's way.
- [M] **Light of lamps that is lost live**: flames and what comes through the cracks of doors in `intel-sponza`, whose aisle is 20 % short of the
  reference; what comes back off the pool of a lamp or the spot of a tight beam; and a floor seen straight down through a very narrow view.
- [S] **The sky by night, further**: single stars in still water and in mirrors, which show their mean; seas on the
  moon's face, and the light of the earth on its dark side; and a fog that follows the curve of the ground, since a
  flat one covers the horizon seen from the edge of the air.
- [M] **Leaves lit by the sky alone** are still darker live than in the reference: `valley`'s meadow by 8 %, and noisier walked than still.
- [M] **Refraction, further.** Solids bend and absorb (`render.md`). Left: light gathered into
  bright patches by glass and water, which shadow rays pass straight through; a solid inside
  another, a drink in a glass, bent by what they share; textures of transmission and
  thickness; and the colours of a prism.
- [M] **Rivers, further** (`water.md`). Left: rivers that part and meet; rings in them and foam against banks and rocks; bends sharper than
  half the width, whose inner side folds; and water over water, where a wave that runs up over a mouth shows a patch a little darker
  with a straight edge.
- [S] **Wakes that are felt** (`water.md`): nothing rides the wake of another, since rings lie about the eye of who sees them.
- [S] **Where a river meets the sea** (`water.md`): seen from above, the end of the river's sheet is a hard straight edge and the
  reach the two share is plainly darker (the `above` view of `scenes/cove.toml`), and a hollow of dry sand below the sea's level holds a
  pool no wave reaches.
- [S] **Shores of large waters** (`water.md`): a sheet over three kilometres has none.
- [M] **Alpha-tested geometry at scale.** Foliage makes every ray pay for a texture read;
  opacity micromaps where the driver has them (RADV does not offer them here yet).
- [S] **Solid shapes follow the shapes of a mesh** (`motion.md`): what is solid, how far a model reaches and what is strewn of it go
  by the weights it rests at.
- [S] **A switch eased by inertia keeps its speed** (`motion.md`): for one taken as a frame starts, `eased` is given a time before
  it and takes the speed of the joints for nought; weights of shapes do it right.
- [M] **Mesh shaders for the visibility pass**, optional and probed.
- [S] **Pacing on displays no test has.** The hosted compositor neither varies its refresh nor tears, so
  both are worked out by numbers alone (`scene.md`). Look at a game on a display whose refresh varies and at
  one that fills the screen with *Allow tearing*, and at whether a card that slows its clock while frames are
  held to two refreshes comes back to one.

## World and scale

Laurus is for open worlds. These are what "a frame's cost follows what is seen" asks for.

- [L] **A top structure over what is near enough to matter**, with coarse stand-ins beyond it, for worlds of far more placings than Bistro's
  2 909, whose top structure is built in 0.2 ms. What is left out needs a stand-in: leaving out all that is under half a pixel would take the
  shade from under distant trees.
- [M] **Structures traced as fast in the order of clusters as in the mesh's own**: they were 2 to 4 % slower in a trial, for no reason found.
  Once it is known, the cook lays clusters out accordingly.
- [M] **Textures as they are wanted, further** (`streaming.md`). Left: the pictures of sprites, decals, particles and portraits, which
  are whole; large textures packed closer in memory, where two of 4096 texels a side leave a third of a block of 64 MB over; and a
  ray that asks by the coordinates each texture is laid by, where it asks by the first set.
- [M] **Thick growth that costs fewer rays** (`plants.md` says what was measured and does not help): a meadow's grass makes its light three
  times as dear. Left: fewer overlapping tufts near the eye without it standing in clumps, such as sowing more evenly.
- [L] **Ground that overhangs** (`terrain.md`): a terrain is a picture of heights, so it has one height at a place, and a cave is a model entered through a
  hole. Shaped with brushes as the rest is, in blocks of its own that join the heights without a seam.
- [S] **Holes, further** (`terrain.md`, `water.md`): a sheet of water covers a hole that lies below it. No test drives a vehicle over a hole or lays a road across one.
- [M] **Relief of covers** (`terrain.md`): stones and ledges that stand out of a terrain. It needs a picture of heights for a cover,
  imported and cooked; marching it costs under 0.1 ms, but outlines and shadows need finer tiles near the eye.
- [S] **A brush over the border of two terrains shapes both** (`terrain.md`): today the neighbour follows by half until it is shaped too.

## Level of detail

Detail is chosen every frame from what the view can resolve, never authored as a switch at a
distance. One system decides it for everything the frame pays for, by the error it shows and never by the
clock: nothing is made coarser to keep a frame on time (`render.md`).

- [M] **Foliage lighter within its hierarchy.** Leaves, blades and twigs are pieces of a few triangles, and no piece is dropped, so
  280 000 of Bistro's 1.7 million triangles are left at the top (`asset.md`). Dropping pieces and widening the rest, as
  `Mesh::lighter` does, takes corners of their own, which no level has today.
- [L] **Detail the rays agree with.** A cut of its own for the traced world, coarser and picked with hysteresis, for the memory of its
  structures and not for speed: on an RX 9070 XT coarser triangles made no ray cheaper, and a trial cost 2 to 4 % of a frame while the
  structures of Intel's Sponza went from 231 to 203 MB at two pixels of error and to 118 at eight. It pays once structures keep the triangle
  order of the mesh, or where memory is short. Such a cut is to be shared by mesh and level, parted clump by clump and triangle by triangle,
  and picked alike by all clumps of a mesh. How far the surface a pixel shows lies from the one its rays leave is bounded by the two errors
  and carried into the ray's offset, so no shadow or reflection betrays it.
- [M] **Detail that streams, further** (`streaming.md`). Left: pages laid out by place within a mesh, so a large one seen from
  a corner asks for that corner alone; streaming what glows and what bends; cooking a page again
  that is found damaged; and what finer textures cost once geometry is coarser, 128 MB more in
  Intel's Sponza.
- [L] **Stand-ins for the far field.** A cell of the world seen from far away is one object:
  its geometry merged and simplified, its materials baked down, built by the cook in a
  hierarchy so a whole region is a handful of draws and a handful of instances to trace.
  Vegetation beyond the reach of its geometry becomes impostors lit by the same paths. A
  stand-in is derived data with its sources named, so a change to a cell rebakes it. Hans
  baked proxies and impostors a scene at a time, by hand.
- [S] **Another eye lit by raster holds less** (`interface.md`): 90 to 200 MB whatever its size, for its cascades and its lamps' atlas are
  those of a whole screen. Cascades of 512 texels blurred away the shadows on a map seen from high up.
- [M] **The same idea for what is not a triangle.** A material sheds layers and samples a
  coarser texture level by the footprint of the path that reached it; distant lights are
  gathered into fewer emitters; a skeleton far away is posed less often and with fewer bones;
  foliage and particles thin by coverage, not by a hand-set distance. Each has an error it
  can state in pixels, so one threshold governs all of them.
- [M] **Simulation that follows attention.** Entities far from every view tick less often:
  scripts, animation graphs, physics asleep or on a coarser step, with the rule that nothing
  the player can observe changes its outcome because of it.
- [S] **Seeing the detail.** `--shows levels` colours clusters by level. Left: views that colour them by projected error
  and show where the traced cut and the rasterized one differ.

## Assets

- [S] **Free assets, further** (`fetch.md`). Left: ambientCG's models, which come as OBJ and USD alone; and several skies let go over the view at once, of which each is set in turn
  and undone by itself, and a ring that is shown for one while it is copied from outside.
- [S] **A sky from a picture, further** (`asset.md`, *Pictures of a whole sky*): one of more than 8192 texels across, which the libraries give away
  and which is refused today; and its finer levels streamed as they are seen, since a whole one takes 179 MB.
- [M] **Stored formats, further.** Cooked files have one header and a chain of steps
  (`asset.md`). Left: the authored text formats beyond the first. Hans's header had no type and
  one global version, and a changed component vanished from every scene.
- [M] **Import, further** (`asset.md`). Left: transmission and the colour of diffuse transmission by texture, which want two more words in
  the material the GPU reads and a second diffuse colour in the G-buffer; and fonts. Pure-Rust readers throughout.
- [M] **Indices of 16 bits where a mesh allows** (`asset.md`): the passes read them as 32-bit words from the heap, so the shaders and
  the acceleration structures change together.
- [M] **Automatic optimization across a scene.** Meshes that are the same by content are
  stored once and placed as instances, however many files they came from; small static
  pieces that share a material are gathered by cell; a mesh larger than a cell is split so
  it streams; faces nothing can ever see are found and dropped. Each is derived data that
  names its sources, so an edit rebuilds only what it touched.
- [M] **Texture compression, further** (`asset.md`). Left: high dynamic range in BC6H, a quarter of what the picture of a sky takes now;
  and roughness widened where a coarse normal level has lost its spread.

## Scene and runtime

- [S] **A script sets how fast the world goes** (`scene.md`, `script.md`): slowed for a finishing blow or stopped for sixty milliseconds at a hit, for a while said in a person's time and eased there and back.
  The clock has a `pace` that sound and cutscenes follow already, and no verb sets it. To be settled: over the network it is the host's alone, or is refused.
- [S] **A view that shakes** (`scene.md`, `accessibility.md`): jolted by a script, by how hard and from where, so that what is far off shakes it less; several jolts add up and die away, the same at every frame rate.
  *Less motion* keeps it still, and what is aimed at does not move with it.
- [M] **The wind moves what hangs and what is light** (`physics.md`): a sign on its hinge swings, a door bangs, an empty barrel rolls, sheltered as cloth is. A loose body feels only a `fluid` told to blow today. To be settled: what is asked, since
  bodies the wind keeps awake cost a step; a body may have to say that it is blown.
- [M] **What a script draws and watches while a game is made** (`script.md`): lines, boxes, balls and words in the world, and values by name in a corner, for a frame or for some seconds, on in the editor and by a key in a
  game that is being made. A script may leave them in: an exported game draws none and pays nothing.
- [M] **A console in a game that is being made** (`script.md`, `interface.md`): opened by a key, it runs a line of the scripts' own language on the world, on the entity chosen or looked at, with what may be written offered as it is typed and what was
  typed before kept. Not in an exported game or for who joined over the network, unless the game says so.
- [S] **Feet, further** (`motion.md`): a sole at the edge of a stair, where one ray may flicker between two heights and
  toes go into the riser; and figures no one sees, which ask for the ground as those in view do.
- [S] **Palms between skeletons of other poses**: how a bone is turned about its own length is not seen from where it
  points, and not corrected (`motion.md`).
- [S · blocked: glTF has no word for a moment of a clip] **Marks a model brings with it.**
- [S] **A walk that does more, further** (`physics.md`): something loose, as a raft, climbed onto out of the water; and a
  `fluid` in the lake of `valley`, which is walked through on its bed.
- [S] **Shelter from the wind, further** (`physics.md`): a leaf that a clip swings within a model without a solid shelters as it rests, and what is
  cut out by its picture, as leaves are, keeps no wind off.
- [M] **Cloth met thread by thread** (`cloth.md`): cloth crosses cloth by its corners alone, thin bars within a `mesh` are met so
  too, and what is once tangled is not undone.

## Animation

- [M] **Clips made in the editor, further** (`motion.md`, *Clips made of others*). Left:
  - Shapes of a face keyed as joints are, with a row and a slider each: a number a morph beside the `joints` of the file, laid into the clip's weights.
  - Made clips listed in the Files pane, and a clip named anew followed by the scenes, graphs and scripts that name it.
  - A model that another's clip is taken from is moved without a word, and the clip then says why it plays no more. Two models of one stem in one folder share their clips.
  - A pose keyed in the seconds over which the ends are joined is blended with the rest, so it is not wholly the one shown.
- [S] **Every field of the inspector named for a screen reader** (`editor-aloud.md`): the text of a file, as a model's, has no name.
- [L] **A graph of how a body moves, seen whole.** States and the ways between them are drawn in the Motion pane (`editor.md`, *Graphs of
  motion*), while layers, gazes, reaches, feet and grips (`motion.md`) are parts on children that no picture shows together. Left: one clean graph
  a pose flows through from left to right, as from the body's states to the layers over them, to where the feet stand, to what is shown.
  - Nodes for states (opened into the graph of them there is), a clip, a space, a repertoire, a layer with its joints and its weight, a gaze,
    a reach, feet and a ragdoll, each with what matters written on it and all of it beside it once chosen. While it plays, the wires and
    nodes a pose comes through are lit by how much of it they give.
  - In a tab of its own: on the left the values, with a *Fire* for a trigger, and every clip there is, with how long it lasts and how fast it
    goes, searched, played by a click and dragged in as a node; on the right the model moving by the graph over a plain floor, its
    joints shown on asking; a bar of time below to pause and drag; Space to add a node, a small map, and undo.
  - A graph is a **file of its own** that many figures take, each with its own model and values, one based on another and saying only what
    differs, and beginnings to choose from, as a walker of two feet or of four. It is text and is migrated; graphs written as children in a scene
    keep working and can be made into a file.
  - What is drawn stays what is played: the graph says the order poses are worked out in, which is fixed today, with the same budget of time a figure.
  - The canvas is to serve this and the materials made of nodes (*Editor*) alike: it draws states and ways alone today, with no pins and
    no typed wires.
- [M] **Motion matching, further** (`motion.md`): moments over uneven ground and stairs, and a repertoire tried on captured
  clips, where only made ones were.

## Cutscenes and video

- [S] **Lips judged on real voices** (`lips.md`): what a mouth does was made and tried on voices put together in code. Listened to and looked at beside
  recordings of several people, languages and rooms, and what it goes by mended where it misses.
- [M] **Lips, further** (`lips.md`): m told from n; the front round vowels of French, German and Turkish, told as wide or as round now; and an ah in a dull recording, told as oh.
- [S] **Lips to the sound of a film** (`lips.md`, `video.md`): a face that speaks by the sound a film carries, where only a `sound` moves one now.
- [M] **AV1 on cards that show what they refer to** (`video.md`): a device whose decoder writes the picture shown over the one
  later pictures refer to is left to rav1d.
- [S] **Films with no colour on the card** (`video.md`): monochrome AV1 goes to rav1d.
- [S · blocked: RADV tells no status of a decode] **Damage told by the card** (`video.md`): damage inside a tile ends a film
  decoded by rav1d, and on the card the film plays on wrong until its next key picture. The status of a decode asked for where
  the queue offers it would hand such a film to rav1d.
- [S] **Subtitles, further** (`video.md`): a project's own leaning and heavy faces, or the weights of a variable font, for
  emphasised words, which are slanted and thickened out of one font now.
- [S] **Who has asked to skip, shown** (`cutscenes.md`): while a skip waits for the others nothing is shown by itself; a game asks
  `asked_to_skip` and shows it as it likes.

## Interface

- [S] **Words that name the key** (`interface.md`, `accessibility.md`): `{open}` in a text shows the key an action is bound to, or the pad's button once a pad was used last, as its own small picture where there is one, and
  follows whoever binds it anew. In every language and told to a screen reader by its name. To be settled: pictures of our own for each family of pads, since the makers' are not ours to give.
- [S] **Another eye in a world one joined** (`net.md`): far from who plays it sees only what the host tells of around them.
- [S · 0.1.0] **Languages, further** (`interface.md`, *Words in every language*): the engine's menus in further languages, a
  table each once somebody can vouch for it.
- [S] **A colour by its meaning on things of the world** (`accessibility.md`): a sprite or a decal takes one only from a script.

## Editor

- [L] **A running game takes what is changed in the editor** (`editor.md`, `scene.md`): a lamp moved or a number set while the game plays is seen in it at once, and what was tuned in play is kept in the scene where a person says so. The document
  can be changed while a game plays today, but the world hears of it only once it is played again. To be settled: what wins where the game has moved the thing since, by the field and not by the thing; and what is made, taken away
  or hung elsewhere.
- [S] **Things set down on what is under them** (`editor.md`): one key lets all that is chosen down onto what lies below, turned to its slope or upright, and a thing that is dragged can follow the surface under the pointer and catch at the corners and
  edges of others. By what is seen, as a thing let go over the view already stands.
- [M] **Materials of a project's own, made in the editor** (`editor.md`, `asset.md`): a material is only ever part of a model today. It becomes a file, text and
  migrated, with a tile in the Files pane that shows a ball wearing it, made from there or from a picture.
  - Chosen, it is changed in the inspector under a ball or a model of one's choosing wearing it: colour, metal, roughness, relief, occlusion,
    glow, how it is cut or seen through, both sides, how often its pictures repeat and from where, each as a number, a colour or a picture. What is changed shows in the scene at once.
  - It is worn by letting it go over a thing in the view, by one slot of a model or all of them, and a scene, a prefab, a script and a cutscene say which.
  - One may be made after another and say only what differs, following it in the rest.
  - A picture goes into any of its slots from the Files pane, from a file dialog or straight from outside the editor, copied into the project on its way.
- [L] **Materials made of nodes.** The same file, with a graph laid out in the editor in place of plain values, on a canvas shared with
  the graph of how a body moves (*Animation*): nodes joined by typed wires, which end in a surface that takes its colour, metal, roughness, normal, occlusion,
  glow, reflectance and displacement, or a whole surface at once. After the materials of a project's own.
  - In a tab of its own beside the scene, with undo, a search for the node to add, groups, a grid that is snapped to and a small
    map; beside it a ball or a model of one's choosing wearing the material as it is changed, lit as the scene is, and below how
    long it took to compile, how many nodes it has and what is wrong, shown at the node it is wrong in.
  - A picture let go over the canvas, from the Files pane or from outside the editor, or pasted there, comes into the project and is a node that reads it, told by itself for a colour, a relief or a plain value.
  - Its **properties** (a colour, a number with its range, a picture, a switch) are named, have a default and a hint, and are what a
    model that wears it sets anew in the inspector, a lane of a cutscene and a script; one graph serves many materials that way.
    Its settings say how it is lit, whether light passes through it, whether it is seen from both sides.
  - **It opens as Slang**: the graph is told as a `.slang` file a person can read, with its nodes' names, in the Scripts pane or an editor of their own. As long as
    it is only read the graph is what counts and writes it anew; to go on in Slang it is made a material of a `.slang` of its own, whose
    properties are read from its text, and the graph is kept beside it as it was. A node may be written as Slang too, and a graph may be used as a node of another.
  - It is text a diff can read and is migrated as every stored format is.
  - Settled: a graph and a `.slang` alike are compiled by `slangc`, run beside the editor as a program and never linked, and cooked into the project, so an exported game compiles nothing and
    carries no compiler. A project without one of its own needs no `slangc`, and where it is not installed the editor says so and goes on with what was cooked.
    To be settled: how what is compiled is reached by the G-buffer, by what a ray meets and by lighting by raster, so that all three read the same surface from it.
- [M] **Values every material can read.** A file of a project's own holds named values, as how hard it rains: numbers with or without a
  range, colours, switches, each with a hint and whether it changes the light. Any graph and any code of a node reads them, the
  inspector and scripts change them in one place, and a change costs no compiling. After the materials made of nodes.
- [S] **The debugger for scripts, further** (`script.md`, *Standing still at a mark*). Left: a variable changed while the game stands, which rhai allows in the innermost
  call alone; every mark of every file in one list; a script a scene names with a leading `./`, whose marks are not found; and a game that runs
  outside of the editor, on its own, over the network or for an agent.
- [L] **Effects made of nodes** (`particles.md`): what is let go, how it moves, looks and ends laid out as a graph on the canvas that materials and motion share, with several emitters
  in one effect, curves and colours over a life, one effect letting go another, and values a scene and a script set. In a tab of its own with the effect playing beside it. To be settled first: where a
  particle is follows from its birth and age alone, which is what makes it cheap and the same at every frame rate, so either the nodes are held to
  what can be worked out so, or an effect that asks for more keeps a state on the card and pays for it. After the materials made of nodes.
- [S] **Other eyes in the profiler** (`profiling.md`): their passes are not in the card's lane.
- [S] **Lockable files a plain `git` checks out while a project is open** (`git.md`): they stay writable until the next deed of ours or the
  next opening.
- [S] **Players' saves after an id changed, further** (`scene.md`): what a plugin holds keeps the ids it was given, entities that get another
  id as a prefab is unpacked or cut into regions are not said to have been called otherwise, and loading a save of 1600 regions takes half a
  second more though nothing was renamed.
- [S] **Several views, further** (`editor.md`): a plane that cuts away what stands before a view seen straight on, where the front of a
  closed room shows its outer wall; lines between views dragged; true outlines and hidden marks in views not worked in, and navigation
  drawn there; and one that stays on a cutscene's camera while another is worked in.
- [S] **The redesigned editor used by hand** (`editor.md`): its workspaces, palette, foldable groups and motion have been seen in
  pictures and driven by tests, and no one has worked in it.

## Input

- [S] **Rumble felt on real pads** (`platform.md`): an Xbox, a PlayStation and a Steam pad, for how strong each motor is.
  Only the kernel's virtual pads have been shaken.
- [M] **Several at one screen, seen and met as one is** (`platform.md`, *Players*): regions follow the first player alone, minds take only
  the first for the player, and all share one picture.
- [S] **Seats, pens, input methods and the frame tried for real** (`platform.md`): a GNOME session, a tablet, two seats and an input method
  that takes letters back, which the tests have only from a compositor of their own.
- [S] **Rings, strips and dials of a tablet** (`platform.md`), which are not heard.

## Sound

- [M] **Music that follows the game** (`sound.md`): a piece in several layers that go in step, each brought in and out by a value a script or a mind sets, and one piece going over into another on the next beat or bar, by the tempo the piece says it has.
  To be settled: the beat is the sound card's and not the world's, so music goes on evenly while a game is slowed or paused, unless it is told to stop.
- [S] **Two ears, listened to** (`sound.md`): what headphones get is held to a sphere's numbers and has been heard by no one. To be tried with
  headphones in a socket and over Bluetooth, for whether they are known for what they are and how well ahead, behind and above are told apart.
- [S] **Echoes and doors, listened to** (`sound.md`): held to numbers and heard by no one. A door opening slowly on a steady sound, a
  clap beside a lone wall, walking along a wall, headphones, a scene of many models without a `solid`, a gate opened by its clip, a
  film on a sheet heard from the next room, and the output changed while a panel of volumes is open.
- [S] **A gate of skinned leaves** (`sound.md`): it is taken for a figure and stops nothing without a `solid`.

## Platform

- [M] **Colour on compositors that take less.** Colour is managed only where a compositor
  takes explicit primaries and luminances, as KWin does. One that takes named primaries
  alone, or no luminances, could still be told of sRGB, Display P3 and BT.2020 pixels by
  name and of PQ by its own defaults; none is on the development machine to test against.
- [L] **More than one window.** A second window is a connection of its own, which already works. As one process with several, the seam's
  events must say which window they are of, the backend's state must part into the connection with its seats and each window's own, the
  renderer must part into the card with its pipelines and each window's swapchain and history, and the editor needs a face for each.
- [L · blocked: a Windows machine] **Windows.** A window and events backend, a sound backend,
  the swapchain's colour space described the Windows way, the upscaler DLLs loaded directly,
  and the workspace cross-checked from Linux before each push.
- [M · blocked: the Windows backend] **DirectStorage on Windows.** What is loaded is read through it there, batched past the
  file cache and into memory the graphics card copies from, behind the seam `laurus-asset` reads files through, so nothing above
  knows. To decide: what becomes of the digests and the LZ4 blocks of a pack (`asset.md`), which are checked and undone on the
  processor today, and whether it may write straight into memory shared with Vulkan, since it knows Direct3D 12 alone.
- [S · blocked: the Windows backend and XeLL for Vulkan] **Intel's XeLL.** The XeSS SDK (3.0.2) ships its low latency for
  Direct3D 12 alone, so laurus, drawing through Vulkan, cannot call it anywhere yet (`render.md`, *Latency*). Once Intel
  ships a Vulkan path it is one more of the vendor's marks beside Anti-Lag 2 and Reflex, its library taken in and pinned
  as FSR's and XeSS's are (`upscaling.md`).

- [L] **Mods of a finished game** (`scene.md`, *Exporting*): the packs of `added/` are laid over a game today by whoever puts them there. Left: a manifest that says what a mod is, by whom, for which release
  of the game and what it needs or cannot be with; a list in the menu to turn them on and off and order them, saying where two change the same file; parts of a scene and tables changed without
  replacing the whole file, so that two mods of one scene both hold; saves that say which mods they were made with and load without one; players of one game told whose mods differ; and an editor that opens a game's
  own files as something to build on where the game allows it. A game says whether it takes any. Scripts of a mod are held to what every script may take.
- [M] **Platform services**: achievements, friends, saves kept online and what a storefront asks of a game it sells,
  through the storefront's own library behind a seam that names none, off unless a game asks and sending nothing about
  the person otherwise.

## Sample games

- [M] **The parkour game at full rate** (`scenes/parkour`): about 30 ms of the device a frame at 2560x1440 native on an RX 9070 XT,
  measured beside other work, a third of it bounced light and a fifth fog.
- [S] **The parkour game played by hand**: its feel, sounds and music judged by a person, with keys and with a pad. It has been
  finished by tapes alone.

## 2D

- [M] **Layers that go by more slowly** (`2d.md`): hills drift past behind a street and clouds behind the hills, each layer by a number of its own, across and up, and round again without an end. The flat eye stands so far back that depth
  shows none of it. To be settled: what such a layer is to light, to mirrors and to a pointer, since it is moved only as it is seen.
- [M] **Flat shapes and sprites that break** (`breaking.md`): only a model has a `breaks` that does anything. A flat `shape` has an outline that could be cut the
  same way; a sprite needs a closed outline worked out from its picture first.
- [S] **What a step costs while pieces tumble in a flat scene** (`breaking.md`), which was measured in 3D alone.
