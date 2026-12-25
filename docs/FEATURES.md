# Features

What is not built, by area, and the decisions still open. `ROADMAP.md` explains the entries
and holds what comes next.

## Rendering

- [S] **Grades, further** (`color.md`, `scene.md`): the editor's viewport shows a grade as it is changed in the inspector only once one stands at the
  view again, as it does `stops` and `white`, and *Add view from here* carries none. A `.cube` with a curve before its cube, or one marked for video's
  range, is refused, and tables made for PQ or the logs of other cameras are not offered.
- [M] **A lens and a shutter, further** (`lens.md`): while played, what a mirror shows is focused and smeared as the mirror's surface is, and what is
  inside rough or filled glass as the glass. What a blurred near edge hides is made up from what is about it, and no disc is wider than a twentieth of
  the height. A walking capture holds the world still, so what a script moves is seen smeared in play alone.
- [M] **Weather, further** (`weather.md`): lightning lights the clouds and draws no bolt; the wind drives no rain in under a porch, which a map of heights asked straight up cannot tell; and rain
  sounds the same whatever it falls on.
- [M] **The light of a doorway spread over a cell, lit by raster** (`render.md`, *Probes*): the wall and floor beside an opening are up to 57 % brighter than traced, since light
  about a place is known no finer than the lattice.
- [S] **Gaps no probe sees into, lit by raster** (`render.md`, *Probes*): an eye that stands in a gap of a third of a metre, as behind a cupboard, finds it black where it is dim when traced.
- [M] **What glows and is wide, lit by raster** (`render.md`, *What glows in one place is a lamp too*): one disc stands for the whole of it, so a floor that glows six metres wide leaves its own room a seventh too dark.
- [M] **What glows and is no lamp, lit by raster**: past the four strongest in a cell of the world, strewn in spots or made to glow by code, it is still smeared by the probes, throws no shadow and is counted twice in what they give back.
- [M] **Shadows finer than a lamp's map, lit by raster**: the stripes a fence throws on the terrace of Bistro are lost.
- [S] **What stands right before a large lamp, lit by raster**: its shadow is harder than it should be, since what blocks is not looked for that widely.
- [S] **Penumbrae in shafts of light, lit by raster**: the air still asks one texel of a lamp's map.
- [S] **Light going round in dense murk, lit by raster**: about a tenth too dark.
- [L] **Probes filled without ray tracing** (`render.md` has the design): what a device without hardware ray tracing runs, which means
  opening one and building no structures there.
- [S] **Stills of large scenes clean sooner** (`scene.md`): Sponza has 6.9 steps of 255 left after the 2048 frames a capture takes at the
  most, and `valley` 1.5, after six to nine times as long as 256 took. Left: a tracer that is less noisy there, or a filter over what is left.
- [M · deferred: headers of Vulkan newer than 1.3.281 in `ash`] **What came after Vulkan 1.4**: present timing and one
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
- [S · deferred: an NVIDIA card] **NVIDIA's DLSS and DLAA, tried** (`upscaling.md`, *What has not been tried*). They are
  built and tested up to the card. Left: running the slats and the walk on one, which tell whether the signs, the depth
  and the pre-exposure are right; its cost and its distance from the reference beside FSR's; whether validation is silent
  about it; and whether its version is told. A game exported with its library owes NVIDIA's marks, credits and notices,
  which exporting does not check.
- [M · deferred: an NVIDIA card] **NVIDIA's Ray Reconstruction**: DLSS's denoiser and upscaler in one, a second
  `Denoiser` behind the seam our `Filters` sit behind (`render.md`, *Behind a seam*), already first in the order on
  NVIDIA's cards and refused there as not taken in. Left: its library taken in and run through NGX as DLSS's is
  (`upscaling.md`); a pass handing it the guides its way (specular albedo from `specularShareOf`, normals
  and roughness, linear depth, the distance of mirrored paths on every pixel) and the noisy light composed; the
  upscaler set aside while it runs and its menus saying so; and a card to try it on.
- [M · deferred: an NVIDIA card] **NVIDIA's frame generation** (DLSS FG): a frame between each two on NVIDIA's cards, as
  FSR's is on the others, through NVIDIA's Streamline, whose frame generation runs on Vulkan, with Reflex beside it as it
  asks.
- [S] **XeSS, further** (`upscaling.md`). Left: running it on an Intel card, whose path through the driver's store and
  the configuration manager has not been; and the slats test moving, which XeSS passes at 0.152 against 0.16.
- [M · deferred: the Windows backend] **Intel's frame generation** (XeFG): the 3.0.2 SDK offers it for Direct3D 12 alone,
  through a swapchain of its own.
- [M] **FSR frame generation, further** (`upscaling.md`, *Frame generation*). It runs on 3.1.6. Left: 4.0.2, which
  is refused on RADV until AMD writes valid SPIR-V or Mesa takes storage images of 16-bit floats, then held
  to the RADV that does; a frame between where the refresh varies or pictures tear, where none is made yet; a hosted
  check that the generated picture and the frame's own are each shown a refresh, where only the pace's model holds it;
  and `Lags`, which counts a frame seen when its generated picture is.
- [S] **Grain as a look, further** (`color.md`). Left: looking at it in a window on a real display, in HDR and between generated frames; keeping
  it off what glows a little under white, as the shade of a lantern, where a traced picture has none; and off the pictures of single passes a
  person opens to look inside.
- [M] **A meadow walked through as clean as it was** (`render.md`): its blades are blurred by the wide gather on the move, so its walked error is
  still above what it was before reuse, and gathering more sharply gives half as many specks again. The aisle of `intel-sponza` has more specks walked too, most of them lit threads beside dark folds.
- [S] **The bakery's frame as cheap as before reuse**: 19.4 to 19.9 ms where it was 14.6 at 1280x720 on an RX 9070 XT, for a view that looks through a
  shop window now pays for the light on its panes. `render.md` has what was tried: sharing lamps or paths every other frame saves 0.5 ms and costs light in a dim room.
- [S] **A weave lit by one lamp far aside keeps its light** (`render.md`): it has 0.63 to 0.83 of it, by the estimate of how each thread faces the light
  (`answeredAgainstTheFlat`), without which it is whole.
- [M · deferred: AMD's ray regeneration on Vulkan] **AMD's ray regeneration** on AMD's cards, as a `Denoiser` behind
  the same seam (`render.md`, *Behind a seam*), already first in the order on AMD's cards and kept from them as
  shipped for Direct3D 12 alone: FSR SDK 2.4 carries Ray Regeneration 1.2.1 for it and Windows 11 alone, on an RX
  9000 or later. Once a Vulkan one exists: its library taken in, pinned and loaded as FSR's is (`upscaling.md`), and a
  pass handing it the guides its way, the sun as a distance to what shades it and the distance of the diffuse bounce
  among them.
- [M] **Particles, further** (`particles.md`). Left: smoke that shades the ground and itself; particles seen in mirrors, through glass and in water; flames that light what
  is around them without a lamp hung in them; and ribbons drawn behind what moves, as a blade, a tyre's smoke or a spark, by the trail an emitter keeps already.
- [M] **Particles that meet things, further** (`particles.md`, *Meeting what is around them*). Left: rings raised on water by what strikes it; sprites and tiles, which
  are not in the traced world, so all pass in a flat scene; things that sweep over what is slow or rests, which do not push it, and the speed of a moving surface, which a
  bounce does not take; drops of a splash that meet something themselves.
- [M] **Decals, further** (`decals.md`). Left: marks on skin that stretches, which go stiffly with one joint and slide; a mark across a
  crack, which stays on one piece as the thing breaks; and a dropped picture whose box has the proportions of the picture, and not a
  square's.
- [M] **Light that seeps, further** (`render.md`, *Light that seeps*). Left: layers within a thing that differ, as bone under a hand and the coats of a skin; a material of code asked for its normal and its numbers where light leaves and not only where it
  enters; by raster what is off the screen and light that comes through another way than straight; the texture of glTF's scattering colour and the colour of its diffuse transmission; and `seeped` handed to the makers' upscalers as their guide for skin.
- [M] **Coats and grains, further** (`render.md`, *Coats and grains*). Left: a coat with a colour of its own, as tinted varnish and candy paint have, which takes more of the light the longer its way through; a coat on glass; a coat's relief that
  makes it rougher from afar, as a surface's own does; the 5 % of the light a smooth coat over dull metal loses as it is played; and by raster the screen and the probes asked along a grain and not only across it.
- [S] **A sheen on what transmits** (`render.md`, *Cloth and its sheen*): dusty glass and gauze show none, and the light of fibres that comes through a cloth is told by `lets_through` alone.
- [L] **Lamps with a face** (`render.md`): a rectangle, a disc and a tube that shine as wide as they are, with their own highlights and soft shadows. A lamp is a ball or a cone today, and what glows stands in for them: grainy
  where it is small, and by raster one disc for the whole of it.
- [S] **A pattern blurred by the size of its lamp** (`render.md`): what a lamp throws is sharp however large the lamp is, where a wide one would soften it with the distance as it does a shadow; it needs the picture blurred by that width before it is read.
- [M] **Relief a surface is looked into** (`materials.md`): cobbles, brick and gravel are flat from aslant, since a material has a normal map and no heights. A picture of heights marched where a surface is seen, or cut
  into finer triangles by the cook: to be weighed by what rays, shadows and outlines see of each. Shares its cooked picture with *Relief of covers*.
- [L] **Hair and fur** (`render.md`): strands with a shading of their own, thin enough to need their share of a pixel, traced and by raster, coarser from afar, and moved as cloth is; cards of hair, as most models have, shaded
  so too.
- [M] **Eyes** (`render.md`): a clear, wet cornea that bends what is seen of the iris behind it, a white that light goes about in and the gleam at the lid.
- [M] **What a lens does to light, further** (`lens.md`, `color.md`): ghosts and streaks from what is bright, and colours that part toward the corners of the picture. Off unless a view asks.
- [M] **A game's own effect over the whole picture** (`materials.md`, `render.md`): a project's Slang works out surfaces alone. One function over the finished picture, with its depth and what is chosen by an entity, and values a script
  sets: a scanner, a drunken sway, ink. It runs before the interface, is told to the upscalers for what it is, and reaches nothing else, as code of a material does not.
- [L] **A material model for photorealism.** What is left once coats, grain, light under a surface, hair and eyes have entries of their own: thin films, as on soap and oil, and all of
  it measured against a reference as one model, each a Slang implementation of one interface; glTF's extensions say most of them (`asset.md`).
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
- [S] **Rings in rivers, further** (`water.md`): the field of rings drifts one way as a whole, so far ones go astray round a bend and over a mouth; and they lean a river's face but do not lift it.
- [S] **Two waters in a mouth, lit by raster** (`water.md`): the face of the lower one is still seen, and the light under both is dimmed twice.
- [M] **Alpha-tested geometry at scale.** Foliage makes every ray pay for a texture read;
  opacity micromaps where the driver has them (RADV does not offer them here yet).
- [M] **Solid shapes follow the shapes of a mesh** (`motion.md`): what is solid, how far a model reaches and what is strewn of it go
  by the weights it rests at. A form is shared by all that wear a file, and a pose is known by the frame and not by the step, so each such model
  would need a form of its own made anew as it changes, and weights worked out by the fixed clock.
- [M] **Mesh shaders for the visibility pass**, optional and probed.
- [S] **Pacing on displays no test has.** The hosted compositor neither varies its refresh nor tears, so
  both are worked out by numbers alone (`scene.md`). Look at a game on a display whose refresh varies and at
  one that fills the screen with *Allow tearing*, and at whether a card that slows its clock while frames are
  held to two refreshes comes back to one.
- [M] **Particles that bend what is behind them** (`particles.md`): nothing shows hot air over a fire, a wave of pressure or a ripple. Left: how far a particle bends the picture behind it, by its shape or a picture of normals, only what lies
  farther than it, and what the upscalers are told where it does.
- [M] **Particles born on a model, or that fly to one** (`particles.md`, `effects.md`): `from` is a point, a ball or a box. Left: the surface, the edges or the corners of a model, in its colours, and a place of their own on one to end at, for
  things that come apart and together; points strewn evenly by area once, and the rest by age as now.
- [L] **Particles that are models** (`particles.md`): leaves, shells and coins that tumble, are lit as things and cast shadows; nearer to what is strewn, moved as particles are, than to sprites.
- [M] **What each eye sees and does not** (`render.md`, *Other eyes*, `scene.md`): every view shows everything, so one's own head cannot be left out of one's own eyes and kept in the mirror and the shadow, nor a mark on a map be seen by the map alone.
  *Something hidden, or put to rest whole* hides from all; this chooses by eye, for raster and for rays.
- [M] **Materials that know the ground they stand in** (`materials.md`, `terrain.md`): a stone or the foot of a wall ends in a hard line. Left: the colour, the roughness and the way up of the terrain there, asked by code and by a node, the same for the eye and
  for every ray, so that a model melts into it.
- [S] **Views that find what was authored wrong** (`render.md`): `--shows` tells a colour and not that it is darker or brighter than anything real, that something is half a metal, or how many texels a metre a surface has. The first two could be said by
  `laurus check` from the pictures alone.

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
- [M] **Relief of covers** (`terrain.md`): stones and ledges that stand out of a terrain. It needs a picture of heights for a cover,
  imported and cooked; marching it costs under 0.1 ms, but outlines and shadows need finer tiles near the eye.
- [S] **A brush over the border of two terrains shapes both** (`terrain.md`): today the neighbour follows by half until it is shaped too.
- [M] **A model joined end to end and bent along a curve** (`along.md`): a balustrade, a rail or a gutter that comes as one modelled length. A model is stood in a row or an outline drawn out today. Its triangles cut where the stations are and carried by them:
  the frame, the parts, the library and the ground are there.
- [S] **Parts laid along a curve cooked ahead** (`along.md`): `cook` and an export leave them to the first time they are played, 50 ms a kilometre on a thread.
- [M] **A rope that holds by what it lies over** (`ropes.md`): a `rope` joint knows its two ends alone, so a body on one led over a beam or a crate hangs as if nothing were there. The way the solved rope
  goes round what it meets, told to the joint as places it bends at, with what is left of its length beyond the last. It decides where bodies go, so it belongs to the step and to what is told and saved.
- [M] **Ropes that are climbed** (`ropes.md`, `physics.md`): a walker has nothing to hold on a `cable`. Its way asked for as a ladder's is, hands and feet put on it, and the rope drawn down and swung by who hangs from it, which a rope that never pushes back cannot be.
- [S] **Ropes that are cut** (`ropes.md`): a joint that `is_broken` lets go of what hung from it and the whole rope hangs from the joint. Parted at a place along it, each half held by its own end and as long as was left, by a script and by what cuts.
- [M] **Ropes that meet one another and themselves** (`ropes.md`): coils, knots and cables that cross go through each other, and through cloths. Strand against strand, as thread against thread is wanting for cloth.
- [S] **Thin bars of a mesh and ridges of ground met between a rope's corners** (`ropes.md`): strands meet solids that bulge everywhere, and a `mesh` or a terrain by corners 15 cm apart alone.
- [S] **A solved rope shown lying over things in the editor's still** (`ropes.md`): it hangs as a catenary through what it lies over until the scene is played. Draped there once and again as its ends or what is under it move.
- [S] **Wires that hang behind what shelters them** (`ropes.md`): one that only hangs takes the scene's whole wind, also between houses.
- [M] **Covers that meet by the shape of their stones** (`terrain.md`): two covers fade into one another. Left: a height for each texel, by which the higher one wins at a border, so sand lies between stones; the same picture as *Relief of covers* asks for.
- [M] **Ground that carries the meadow on** (`plants.md`, `terrain.md`): past the last plant the bare cover shows. Left: the mean colour, roughness and share covered of what is strewn, measured from the plants themselves, taken on by the ground as they thin.
- [M] **Snow and wet by place** (`weather.md`): `wet`, `pools` and `lies` are numbers of the whole scene, roofs aside. Left: a part that says more or less of each within a box or by a picture, for a drift, a cleared path or a dry yard; authored, so nothing is saved.
- [M] **Tracks in soft ground** (`weather.md`, *Snow*): `Tracks` are laid only where snow lies. Left: how soft a cover is, ruts and prints darkened and shaped in mud and sand, and wet standing in them first.
- [S] **A clock for the day** (`scene.md`): `sun_height`, `sun_bearing` and the moon's are set by hand, and a lane leads a number and no arc. Left: an hour, a day of the year and a latitude that place the sun and the moon and turn the stars about the pole,
  going by the game's clock at a pace of its own; saved as one number and told to who joined.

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

- [S] **Free assets, further** (`fetch.md`). Left: ambientCG's models, whose OBJ is read now and which nothing takes out of their archive or offers; and several skies let go over the view at once, of which each is set in turn
  and undone by itself, and a ring that is shown for one while it is copied from outside.
- [S] **A sky opened without reading all of it** (`asset.md`, *Pictures of a whole sky*): it is named by a digest of its whole source, so up to 2 GB is read at every opening.
- [M] **FBX, further** (`asset.md`, *Formats that are not glTF*), each told now as left out: light under the surface, thin films, displacement, layers of texture past the first, and textures of ShaderFX, Stingray and OSL; skins by dual
  quaternions, more than one set of colours, NURBS and shapes kept frame by frame; constraints, and clips that move anything but nodes and morphs; lamps and cameras. And one modelled far from its origin is not brought back to it, as an OBJ is.
- [L] **USD weighed** (`asset.md`): what scenes of films and of Omniverse come as, now that FBX and OBJ are read. Pure Rust or not at all.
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
- [S] **Roughness widened where there is no picture of it** (`asset.md`): a material with a relief and only a number for its roughness still turns smooth from afar, and so does one whose own code reads its pictures.
- [M] **What is done to a file as it is brought in** (`asset.md`, `sound.md`): silence cut off, a loop's end faded into its beginning, a sound made mono or a picture held to a largest side ask for another program. Said beside the file or for many by their names,
  in the names of what is cooked, and never done to the file itself.

## Scene and runtime

- [S] **What sketches cost a frame** (`making.md`): what as many lines as may be drawn cost, where only the calls were measured.
- [S] **Feet, further** (`motion.md`): a sole at the edge of a stair, where one ray may flicker between two heights and
  toes go into the riser; and figures no one sees, which ask for the ground as those in view do.
- [S] **Palms between skeletons of other poses**: how a bone is turned about its own length is not seen from where it
  points, and not corrected (`motion.md`).
- [S · deferred: glTF has no word for a moment of a clip] **Marks a model brings with it.**
- [S] **A walk that does more, further** (`physics.md`): something loose, as a raft, climbed onto out of the water; and a
  `fluid` in the lake of `valley`, which is walked through on its bed.
- [M] **Shelter from the wind, further** (`physics.md`): a leaf that a clip swings within a model without a solid shelters as it rests, since a clip is
  posed by the frame and shelter is asked by the step; and what is cut out by its picture, as leaves are, keeps no wind off, for want of how much of it is filled.
- [M] **Cloth met thread by thread** (`cloth.md`): cloth crosses cloth by its corners alone, thin bars within a `mesh` are met so
  too, and what is once tangled is not undone.
- [M] **Rooms of water, further** (`water.md`, *Rooms that hold an amount*). Left: falling water that meets what is in its way, throws drops and has ragged edges, where it goes through everything as a smooth sheet cut straight; the room that floating things take and
  air that cannot get out; walls that stay wet for a while after a flood, where what is wet is told of the whole scene and not of a place; a handle in the viewport that drags a level, which is a number in the inspector, and openings that run in an editor at rest; and a sound
  of running water shown in a sample, which a script can make of `water_through`.
- [S] **A sheet of water cut where a dry room lies in it** (`water.md`): a basin that `keeps_out` the sea is dry for the eye, for what floats and for who swims, and the sheet of the sea is still drawn through it.
- [L] **Liquid that pours** (`water.md`, `particles.md`): what runs out of a bucket or a tap, over a ledge and down a slope, splashes and gathers in a vessel, for small amounts near the eye, over what fills and floods. To be weighed: particles
  joined into a face on the card, for looks alone, against a liquid the game feels, which has to be the same at every frame rate.
- [M] **Walkers go around what moves** (`navigation.md`): what lies loose and is at rest is gone around. Left: one that moves is stepped around as a walker is, a lift is a way between floors, and what a joint holds, as a door that stands open,
  is laid into the mesh too.
- [S] **Ways that keep in from the border of a kind of ground** (`navigation.md`): a way runs along the very edge of a road or of a lawn never walked, half the walker over it. Left: as much room as the walker is wide wherever the kind is
  wider than that, and a crowd that steps round one another without stepping onto what one of them never walks.
- [S] **The corners of a footing dragged in the view** (`editor.md`): an outline of a kind of ground is typed as points in the inspector and drawn over the view. Left: a handle at each corner, one added on a side and one taken out, as the points
  of a curve have.
- [L] **Soft bodies** (`physics.md`): jelly, tyres, cushions and flesh that give and spring back, met by bodies and pushing them, the same at every frame rate and in a save, drawn as cloth is.
- [M] **Something hidden, or put to rest whole** (`scene.md`): a `panel` has `shown` and nothing of the world has, so a roof, a prop or a bridge is taken out and made again. Left: a part that hides an entity and what hangs from it from the eye and from every ray, and one
  that also takes it out of the solids, the sounds and the scripts; in saves and told to who joined.
- [S] **A save that says what it holds** (`scene.md`): `saves()` gives a name, an age and a picture. Left: the scene, how long was played and a few words of the game's own, read without reading the whole save.
- [S] **Bodies that are kept from moving some ways** (`physics.md`): a loose body in 3D turns and goes every way, so one that must stay upright needs a joint.
- [S] **A rail that goes to a place, and joints that say where they stand** (`physics.md`): a `hinge` has `rests_at` and a `rail` only a speed; and no script asks how far a lever is turned or a drawer drawn.
- [M] **An export with a program of its own, and what it is made of** (`scene.md`): `laurus export` packs the plain `laurus`, so a game with a plugin is put together by hand; and it says how large the whole is and not what takes the room.
- [L] **The next scene made ready while this one plays** (`scene.md`): `go_to` opens a scene once the frame is done, behind a still `waiting` panel. Left: one read ahead, how far it is and whether it failed told to scripts, and gone over to when they say, the old one
  heard and seen meanwhile.
- [S] **A lost card leaves a report** (`scene.md`, *Crashes*): only a panic does. A run that ends by an error of Vulkan takes its mark away in `Lookout`, and the next start thinks it was left. Left: a report as a panic's, with the card and the scene, a plain
  sentence of what happened, and later the pass it stood in.
- [S] **What a run logged kept in a file** (`scene.md`): it goes to standard error and nowhere, so a game begun from a menu leaves nothing to send. Left: the last few runs beside the saves, bounded, a long one keeping its beginning and its end, with what `Private` takes out taken out,
  and a folder that cannot be written no reason not to play.
- [M] **Updates of an exported game that are small** (`scene.md`, *Exporting*): it is not known how much of `game.laurus` moves as one asset changes. Left: that measured, and what did not change kept where it lay in the last export.

## Scripts

- [S] **Where the pointer is, and what lies under it** (`script.md`, `interface.md`): a script hears how far the pointer went and not where it stands, so nothing in the world is chosen, aimed at or ordered about with a mouse. Left: where it is on the
  screen, the ray that leaves the eye through a point of the screen, and where on the screen a place of the world is seen. `Pointing` and the view know all three, and tapes hold the first.
- [S] **A view chosen by a script** (`script.md`, `scene.md`): only a `person` and a shot of a cutscene say which `view` is looked through, so a security camera, a scope or a map seen from above asks for a cutscene. Left: a verb that looks through one, going over in a cut
  or over some seconds, and one that says which it is.
- [S] **Entities asked for by what they are called together** (`script.md`, `scene.md`): `find` knows one id and `all_with` one part. Left: a part of names, as *flammable* or *checkpoint*, all that have one asked for, and the editor's search over the tree hearing them.
- [M] **Tables of a project read by scripts** (`script.md`, `scene.md`): waves, prices and recipes are written into scripts, since no script reads a file. Left: a TOML file beside the scene read as a table, bounded, followed as it changes, packed by an export and told by `check` as what
  scripts name is, and a target for broken input.
- [M] **What a blow was like, and what lies within a sensor** (`physics.md`): `touches` says who and not where, which way or how hard; and nothing asks what touches something now, so each script counts what came and went.
- [S] **What eases, in the world too** (`script.md`, `interface.md`, *What eases*): `fade`, `slide` and `grow` are for panels. A number or a colour of any part brought somewhere over some seconds on the game's clock, told to who joined and kept in saves.
- [M] **Others kept together by scripts, further** (`net.md`, *Hosted and joined by scripts*): who joined is let go as the host goes to another scene and is not taken along, which asks for a new message and a higher `PROTOCOL`; a host cannot send one of them away; and a
  scene that reads well and fails as it opens ends the game with an error instead of leaving one in the menu, as any `go_to` does.
- [S] **A game joined from a menu, played for real** (`net.md`): menus that host, join and leave were tried over loopback with no window. Left: two windows, one going over from its menu into the other's scene behind the waiting panel, by an address and by a code.
- [M] **Parts of a level brought in and let go when a script says** (`regions.md`): a region comes and goes by how near one is. Left: one that waits for a script, and a word to scripts before a region goes, as `came` is said once it is there.
- [M] **A game's own menu of settings and controls** (`interface.md`, `script.md`): a script opens the engine's *Settings* and sets volumes and voices, and no more. Left: verbs over the settings as they are declared, one pair and not one for each: which there are, what each may be
  and what this card does not do; and the actions, what each is bound to, and one bound anew. What a person set stays theirs until they change it.
- [M] **What a ray met, and which part of a body** (`physics.md`, `script.md`): `ray` gives the entity, the place and the facing. Left: what it is made of, as the ear already guesses (`sound.md`), and the limb of a figure that stands, by the shapes it falls limp in.
- [M] **Weight that rests on something** (`physics.md`, `breaking.md`): nothing says how many kilograms stand on a plate, through a heap too, and only a blow breaks. Left: a verb that asks, and a weight past which a thing gives way.
- [S] **What each wheel does** (`physics.md`, *Vehicles*, `script.md`): `wheels_touching` counts them. Left: for each what it stands on, how much it carries and how fast it slides, for squeals, smoke and marks of a game's own.

## Animation

- [M] **Clips made in the editor, further** (`motion.md`, *Clips made of others*). Left:
  - Shapes of a face keyed as joints are, with a row and a slider each: a number a morph beside the `joints` of the file, laid into the clip's weights.
  - Made clips listed in the Files pane, and a clip named anew followed by the scenes, graphs and scripts that name it.
  - A model that another's clip is taken from is moved without a word, and the clip then says why it plays no more. Two models of one stem in one folder share their clips.
  - A pose keyed in the seconds over which the ends are joined is blended with the rest, so it is not wholly the one shown.
- [S] **Every field of the inspector named for a screen reader** (`editor-aloud.md`): the text of a file, as a model's, has no name.
- [M] **What swings after, further** (`motion.md`, *What swings after*). Left:
  - Ground, solids and water are met by nothing that swings, so long hair of who lies limp sinks into the floor. Chains do not meet one another either.
  - A steady wind holds a ribbon out straight and never lets it flutter.
  - A head's limb is guessed small, so long hair wants a `bone` of its own width there, as `scenes/swings.toml` has.
  - The still view of the editor has no wind.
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
  - The canvas of the nodes of a material (`panels/canvas/wired.rs`) has sockets, typed wires, groups and a map already, and is to serve this too.
- [M] **Motion matching, further** (`motion.md`): moments over uneven ground and stairs, and a repertoire tried on captured
  clips, where only made ones were.
- [S] **Elbows and knees told which way to bend, and a gaze shared along the back** (`motion.md`): a `reach` bends as the skeleton does at rest, and a `gaze` turns one joint, so a head goes round alone where neck and chest would go along.
- [L] **Curves of keys drawn by hand** (`cutscenes.md`, `motion.md`, `editor.md`): a key goes on by one of a few eases, chosen by name. Left: one bent by two handles, in the text of lanes and of made clips, and a view of the Timeline and the Clips pane that
  shows values over time and takes the handles, by keys too.
- [M] **A clip that ends on a place** (`motion.md`): `reach` brings a hand over and moves no body, so each chair, ledge and door wants a clip of its own. Left: a stretch of a clip over which the body's way and turn are bent so that it, or a joint of it, is at a place
  as the stretch ends, wherever it began and at any frame rate.
- [L] **Far figures posed less often, and alike** (`motion.md`): each figure is posed and refitted every frame however small. Left: fewer poses a second for those small in the picture, and a few poses shared by those that play one clip far off, skinned once; marks and
  ways gone stay exact, and shadows and mirrors are weighed (*Simulation that follows attention*).

## Cutscenes and video

- [L] **Stories made in the editor, further** (`story.md`, *In the editor*; `cutscenes.md`). A talk is made on a canvas, said in every language, tried by hand and played from a node. Left, most of it with no field in the file yet:
  - **What starts one**: a trigger said in the story itself, where the entity that plays it or a script starts it today; and staged sequences listed beside the talks, with how long they last.
  - **Staging within a talk**: cues of a line that move a camera, take a shot or play an act, where only a whole cutscene is staged between two nodes.
  - **How a line is shown and heard**: *Shown as* a bubble over who speaks beside the box and the subtitle, for one line and not for all of the story; *Letters keep pace with the voice*; *Music steps back*.
  - **Tweaks**: every node and line may go beyond what is usual: pauses, speed of the text, ducking and pitch of the voice, framing and easing of the camera, looks, further conditions, what it does besides and hooks of scripts.
  - **In the pane**: words of a key taken out of its table, and counted ones changed; a game played from a node with the variables of the trial; and a voice begun from its middle by keys.
- [S] **Stories, further** (`story.md`): a line that goes on by itself does not know how long its voice is, since a tape and who joined have read no sounds, so it says its `seconds` by hand; who joined chooses no
  answers, and on a served game a script gives them; answers pressed from a screen reader are not on a tape; the box has one look and one story is laid out at a time; and no test answers by a pad.
- [S] **Films written faster** (`filming.md`): at 1920x1080 `rav1e` with no assembly takes half a second to a second a picture. Weighed anew as pure Rust encoders grow up, or AV1 encoded by the card through Vulkan.
- [M] **A film's shutter over all that moves** (`filming.md`, `lens.md`): surfaces are smeared, and moving shadows and what mirrors show stand sharp in each picture. The
  world traced at several moments of one open shutter would smear them all, where the reference has frames enough to spend.
- [S] **Clean pictures beside a fire** (`filming.md`): the campfire of `arrival` has 2.1 steps of 255 left after the 2048 frames a picture takes at the most,
  where its first shot is clean. Goes with the stills of large scenes above.
- [S] **A game with a plugin filmed from the Timeline** (`filming.md`): the editor knows none, so its films lack what a plugin does.
- [S] **Films in more speakers than two** (`filming.md`): the mixer has up to eight and the film takes a pair.
- [S] **Lips judged on real voices** (`lips.md`): what a mouth does was made and tried on voices put together in code. Listened to and looked at beside
  recordings of several people, languages and rooms, and what it goes by mended where it misses.
- [M] **Lips, further** (`lips.md`): m told from n; the front round vowels of French, German and Turkish, told as wide or as round now; and an ah in a dull recording, told as oh.
- [S] **Lips to the sound of a film** (`lips.md`, `video.md`): a face that speaks by the sound a film carries, where only a `sound` moves one now.
- [M] **AV1 on cards that show what they refer to** (`video.md`): a device whose decoder writes the picture shown over the one
  later pictures refer to is left to rav1d.
- [S] **Films with no colour on the card** (`video.md`): monochrome AV1 goes to rav1d.
- [S · deferred: RADV tells no status of a decode] **Damage told by the card** (`video.md`): damage inside a tile ends a film
  decoded by rav1d, and on the card the film plays on wrong until its next key picture. The status of a decode asked for where
  the queue offers it would hand such a film to rav1d.
- [S] **Subtitles, further** (`video.md`): a project's own leaning and heavy faces, or the weights of a variable font, for
  emphasised words, which are slanted and thickened out of one font now.
- [S] **Answers that are locked, given once, and ways by chance** (`story.md`): an answer whose `when` does not hold is not shown, one asked before needs a value of its own, and no node goes one of several ways. Left: an answer shown and not to be chosen, with why; one that goes
  once given; and a node that goes by chance, never the same way twice running.

## Interface

- [M] **Screens within the world** (`interface.md`, *What another eye sees*): what another eye sees, or a panel with its buttons, is shown only over the picture. On a sheet or a slot of a model instead: a monitor of a camera, a terminal one presses, a
  sign whose words are in every language, lit and mirrored as anything that glows is, pressed by looking at it, and closed where nobody sees it.
- [S] **Keys whose letters no font here can draw** (`interface.md`, *Words that name a key*): they keep their name on a board of the United States unless the project names a font for their script.
- [S] **Another eye in a world one joined** (`net.md`): far from who plays it sees only what the host tells of around them.
- [S] **Languages, further** (`interface.md`, *Words in every language*): the engine's menus in further languages, a
  table each once somebody can vouch for it.
- [S] **A colour by its meaning on things of the world** (`accessibility.md`): a sprite or a decal takes one only from a script.
- [S] **A pen's cursor by the game's own picture** (`interface.md`, *The pointer*): a `pointer` draws a mouse's alone, and a pen's is always a shape of the system.
- [S] **Where a wide line of a field was wrapped, told to a reader** (`accessibility.md`): it hears the breaks a person made and no others, so up and down go by rows it does not know of.
- [S] **A list of thousands of rows laid out by what is seen** (`interface.md`, *What menus are made of*): laying out goes by every row twice a frame, about a millisecond for a thousand, and a game brings a longer one in by parts.
- [M] **Menus that hold on to who is in them** (`interface.md`): beside what an `aside` opens, the keys of a question laid over a menu go on to the buttons behind it, and a click goes through. Left: a panel that keeps keys and pointer to itself, a word to scripts as another
  button is stood on, and a look for a button that is held down and for one that is off.
- [S] **Rows that wrap, further** (`interface.md`, *Rows that wrap, and grids*): only a panel with a `wide` or a `share` of its own goes on in the next row, and not one that is stretched or fills; and a row that is not full stands at the start, never in the middle or at the end.
- [M] **Edges, shadows and words of several looks** (`interface.md`): a panel is a filled, rounded box, and words have one colour and one weight. Left: an edge and a shadow; and heavy, slanted and coloured words within a line, in tables of languages too, for which
  subtitles have most already.
- [M] **A panel that blurs what is behind it** (`interface.md`, `color.md`): words over a bright scene ask for a dark plate. Left: how far the picture behind is blurred, in the working space, one copy for as many panels as can share it.
- [M] **A panel drawn by a project's Slang** (`interface.md`, `materials.md`): dials, sweeps and what dissolves are pictures today. As materials of code are, with the panel's size, its own values and the time.

## Editor

- [S] **A picture of the editor after a click that opens a project** (`editor.md`, *Testing and looking*): `--picture` with `--clicks` on a card of the hub shows an empty editor, since that way never loads the scene that was asked for.
- [S] **A game's own tests, further** (`game-tests.md`). Left: what a scene does only with a device, as sprites that break, which are refused, and films, which stand still; a pointer over buttons, typed text and several players, in a test and on a tape;
  claims about a picture; which scripts and lines no test came to; and cases played beside one another, where they go one after another now. A scene or a model that lies among the tests is packed by an export with the rest of the project.
- [L] **A run played again and gone through** (`scene.md`, `script.md`): a tape is played by tests alone (`game-tests.md`), and holds what was asked and not what came of it. Whoever makes a game records a run, has the last of one kept beside a crash, and goes back and forth through it in the editor, looking about freely, at
  every part as it was and at what scripts did then. Nothing leaves the machine.
- [S] **Rooms drawn in the view, further** (`rooms.md`, `mcp.md`). Left: an agent has no tool that cuts a doorway or makes a model of blocks, and a block added by one is in no test; and undoing
  *Make a model of its blocks* brings the blocks back but leaves the `.glb` in `models/`.
- [L] **Tools of a project's own in the editor** (`editor.md`, `mcp.md`): commands and small panels written in a project's scripts, each an entry of the palette and one deed that undo takes back, with the reach an agent's tools have.
- [S] **A deleted file put back by undo** (`editor.md`, *The Files pane*): it goes into the trash of the desktop and a file manager puts it back, but undo does not, as it does a file that was moved.
- [S] **More that is named and missing, told** (`scene.md`, *What uses a file, and what is broken*): clips of an FBX, which are known only once it is cooked; the clip and the joints a made clip is made of; and entities a script names by a quoted id.
- [S] **Editing a game that plays, further** (`editor.md`): brushes over terrain and tiles, setting down and following surfaces, framing, and files dropped into the view
  wait until nothing plays, since they go by the scene as written.
- [S] **Things set down, further** (`editor.md`). Left: in a flat scene, where G and *Along surfaces* do nothing; and a thing dragged over a slope or up a wall turned to it, which keeps its turn now.
- [S] **Materials of a project's own, further** (`materials.md`). Left: what a material let go from outside the project names, which stays behind and is only said to be missing; the balls of
  the Files pane, drawn anew each time the editor is opened and kept nowhere; and the slots of a model, which an agent is not told.
- [M] **Materials made of nodes, further** (`materials.md`, *A surface made of nodes*). Left: a graph kept in a file and used as a node by several materials, where a group is copied today;
  a property set by a lane of a cutscene or a script on one that wears it, which takes a material made after it now; the ball lit as the scene is and not by the lamps of a studio;
  and a property called anew followed into the `[values]` of the materials made after it.
- [L] **Slang written out as nodes** (`materials.md`, *Going on in Slang*): nodes are told as Slang and never the other way, so a surface written by hand is not opened on the canvas, and one taken over as Slang and changed
  goes back only to the nodes it had. Left: a `.slang` of a surface read and written as `[nodes]`: its sums, its calls to the vocabulary and its properties as the nodes that say the same, functions as groups, and whatever no node says, as loops,
  kept word for word in a `code` node. It is one deed that leaves the text file where it is, laid out to be read, and drawn as the code is; what could not be told apart is said and never dropped.
- [M] **Materials of code that are glass** (`materials.md`): light sent through and bent by what code works out. Beside `code` it is refused with a word.
- [S] **Materials of code, cut, further** (`materials.md`): no scene under `scenes/` shows a fence or leaves cut by code, so none was looked at, traced or by raster, and neither what a view that wears one costs
  a frame nor how long its programs take to link is known; roofs over weather and particles that strike one have no test; code begun from a cut material does not carry its alpha over, as
  nodes do; and a property called `alpha` makes its code be asked for holes it has not.
- [M] **What code makes glow, aimed at** (`materials.md`): it is found by light that happens on it alone, so a small bright one is grainy where a plain one is not.
- [M] **Corners moved by code** (`materials.md`): a surface pushed out or swayed where it is drawn and where a ray meets it, alike.
- [M] **Materials of code on more than models** (`materials.md`): the covers of a terrain, decals and particles are plain ones only.
- [S] **Slang in the editor, further** (`materials.md`, `editor.md`): a text moved in the Files pane is not named where it went by those that import it; arguments are not hinted, and no name
  is gone to where it is defined.
- [S] **The debugger for scripts, further** (`script.md`, *Standing still at a mark*). Left: a variable changed while the game stands, which rhai allows in the innermost
  call alone; every mark of every file in one list; a script a scene names with a leading `./`, whose marks are not found; and a game that runs
  outside of the editor, on its own, over the network or for an agent.
- [S] **Effects on the canvas, further** (`effects.md`): the rows of what an effect offers show what the scene says and not what a game that plays or a cutscene has made of it at that moment; and an effect made of `particles` leaves out what
  they splash, which could be an emitter let go by a strike.
- [S] **Effects tried further** (`effects.md`): a colour of a `value` over the network, in a save and on a lane of a cutscene, and an effect played under each maker's upscaler; no test has them.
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
- [M] **Prefabs worked with where they stand** (`editor.md`, `scene.md`): the inspector says which file something is from and no more. Left: opening it, showing what differs from it and taking that back a field at a time, writing what differs into the prefab, and
  parting from it for good, one deed each.
- [M] **A game held still, and led on by a step** (`editor.md`): F5 plays and stops, and only a mark in a script holds. Left: a pause, one step at a time, and what a script's variables come to shown beside the entity while it plays.
- [S] **What is hidden or held in the tree, further** (`editor.md`, *Snap steps, and what is hidden or held*): something held is still sculpted, painted, posed and reshaped by its corners, and a hidden block still shows its holds; a material let go through
  something held lies on every slot of the model behind; and the hub's picture of a project leaves out what is hidden.
- [S] **Words replaced in scripts, and looked for in all of them** (`editor.md`): Ctrl+F finds in the open script alone.
- [M] **What is solid seen while a game plays** (`making.md`, `physics.md`): *Solids and joints* is off in play, and `--shows` has no such thing, so why someone is caught on a door is guessed. Drawn as `navigation` is, for whoever makes the game.
- [S] **A recording of the profiler kept in a file** (`profiling.md`): frames live in memory alone. Written in the form common viewers of traces read, to compare before and after.
- [M] **Brushes that make the shapes of land** (`terrain.md`, `editor.md`): there are raise, lower, smooth and flatten. Left: a ramp between two places, terraces, roughness, wearing down by water, a height set, and a stamp out of a picture, held to heights and slopes one chooses;
  by time and by the way gone, as strokes are.
- [M] **An agent that plays with its hands** (`mcp.md`): `play` has nobody at the keys. Left: presses said as a tape says them, and pictures at moments asked for, so that a door is walked to, opened and looked at in one call.
- [S] **What a frame costs told to an agent and on the command line** (`mcp.md`, `profiling.md`): `play` and `capture` say no time. Left: where the milliseconds went by thread and by pass, and how many entities, triangles and materials there are.
- [S] **The last late frames, and why** (`profiling.md`, `making.md`): the Profiler records only while it is seen. Left: a frame far over the usual kept with the span or the pass furthest over its own usual, told in the console and the log of whoever makes the game.
- [M] **What is heard, seen** (`sound.md`, `making.md`): which sounds play, how loud each comes, and lines to them that say what shuts them off.
- [S] **What is this, asked of a game that plays** (`making.md`): what one looks at named with its parts, what it is drawn and solid as, and what its scripts keep, outside the editor too.
- [L · deferred: whether a running editor may be reached by another program] **An agent beside the person in one editor** (`mcp.md`): it works in a process of its own and sees no unsaved deed, choice or view of theirs. Left: the open document shared,
  deeds in one row of undos, and things shown to the person.

## Input

- [S] **Rumble felt on real pads** (`platform.md`): an Xbox, a PlayStation and a Steam pad, for how strong each motor is.
  Only the kernel's virtual pads have been shaken.
- [S] **A pad's motion and light tried on real ones** (`platform.md`, *Motion*, *Light*): no PlayStation, Nintendo or Steam pad has been
  turned or lit. Only pads and motion devices made in the kernel by a test, streams made in code and lamps that are files have. To be settled by hand: whether each
  maker's pad turns the eye the way it is turned, whether the figures by which one is said to lie, to be held still and to be turned slowly hold for real
  sensors and hands, that motion is paired with its pad by cable and over Bluetooth, and that the README's udev rules let both through. A single Joy-Con held
  on its side turns the eye wrongly.
- [M] **Several at one screen, seen and met as one is** (`platform.md`, *Players*): regions follow the first player alone, minds take only
  the first for the player, and all share one picture.
- [S] **Seats, pens, input methods and the frame tried for real** (`platform.md`): a GNOME session, a tablet, two seats and an input method
  that takes letters back, and the pointer drawn by a game's picture on a sharp display and at a scale between whole ones, which the tests have only from a compositor of their own.
- [S] **Rings, strips and dials of a tablet** (`platform.md`), which are not heard.

## Sound

- [S] **A sound of several files, further** (`sound.md`): two of several files that loop do not close on one another to the sample, since a frame begins the next; `play` with several files is counted on each machine by itself, so two
  players may hear different ones for one step; and in the inspector the files of the list cannot be put in another order, nor is there an entry of its own in the Add menu for `gives_way`.
- [S] **Voices in two languages, listened to** (`sound.md`, *In the language that is spoken*): `scenes/speaks.toml` says its line in two by voices made in code. By ear, with voices of people: a line that goes over to another language in the middle, and
  one that rings on past its cue.
- [S] **Voices in languages, further** (`sound.md`, `cutscenes.md`): the Timeline does not show how far a line rings on past its cue, so whoever lays one out does not see that it runs into the next; a voice laid beside a film while it is open is heard once
  the film is opened anew; and `voices` of `project.toml`, which an export goes by, has no row in the editor's project settings.
- [S] **Layered music, listened to** (`music.md`): it is held to numbers and nobody has heard it. Cross-fades, the stinger and the sample on speakers and on headphones.
- [S] **Two ears, listened to** (`sound.md`): what headphones get is held to a sphere's numbers and has been heard by no one. To be tried with
  headphones in a socket and over Bluetooth, for whether they are known for what they are and how well ahead, behind and above are told apart.
- [S] **Echoes and doors, listened to** (`sound.md`): held to numbers and heard by no one. A door opening slowly on a steady sound, a
  clap beside a lone wall, walking along a wall, headphones, a scene of many models without a `solid`, a gate opened by its clip, a
  film on a sheet heard from the next room, and the output changed while a panel of volumes is open.
- [S] **Ears under water, listened to** (`sound.md`, *Ears under water*, *A group that is treated*): `scenes/dive.toml` is held to numbers and heard by no one. To be settled by ear on speakers and on headphones: the 900 Hz wet ears are dulled from,
  the 29.5 dB the face takes, the 0.12 s they go under in, and the telephone, the bad radio, the door and the ringing.
- [S] **Water, for minds, captions and flat scenes** (`minds.md`, `sound.md`): a voice on the bank is heard by a mind that dives, and captioned for a player who does, as if in the air, and a `fluid` of a flat scene changes nothing that is heard.
- [S] **A gate of skinned leaves** (`sound.md`): it is taken for a figure and stops nothing without a `solid`.
- [L] **Voices of those who play together** (`net.md`, `sound.md`): a microphone heard through PipeWire, only when a person has allowed it and shown while it is; packed in pure Rust, sent through the link there is, heard from where who
  speaks stands or by all, and each silenced by whoever hears them.
- [M] **Whoever joins from the editor, shown all a player is** (`editor.md`, *Several at play*, `scene.md`, *Staging*): a film over the whole screen, a pointer the game draws, colours helped and what is hidden behind what are not
  shown to them, since the renderer has these for the picture of the frame alone.
- [S] **An agent that plays with others** (`mcp.md`, `editor.md`): its tools play a scene alone, so a game for several is not tried by one.
- [S] **A sample for several** (`scene.md`, *Samples*): none of the editor's samples has persons for more than one, so *One more joins the game* is shown by no scene.
- [S] **Outages chosen in the editor** (`net.md`, *A bad network on purpose*): only `--network` says them, and the menu over who joined has the four kinds.
- [S] **A mark that stops one who joined** (`script.md`, `editor.md`): a mark in a script stops the host's scripts, and those who joined stand still with it, but none stops in a script of theirs.
- [M] **A sound led by a script** (`sound.md`): a script starts and stops one, and no more. Left: how far it is, going to a place in it and fading it over some seconds, as films have; and how many of one sound may ring at once and how soon again, so that rubble does not
  drown a voice.
- [M] **Sounds that face a way, and sounds along a river** (`sound.md`): every sound goes out alike all round from one point. Left: one quieter and duller behind, as a loudspeaker; and one heard from the nearest place of a river, a box or a curve.

## Platform

- [M] **Colour on compositors that take less.** Colour is managed only where a compositor
  takes explicit primaries and luminances, as KWin does. One that takes named primaries
  alone, or no luminances, could still be told of sRGB, Display P3 and BT.2020 pixels by
  name and of PQ by its own defaults; none is on the development machine to test against.
- [L] **More than one window.** A second window is a connection of its own, which already works. As one process with several, the seam's
  events must say which window they are of, the backend's state must part into the connection with its seats and each window's own, the
  renderer must part into the card with its pipelines and each window's swapchain and history, and the editor needs a face for each.
- [L · deferred: a Windows machine] **Windows.** A window and events backend, a sound backend,
  the swapchain's colour space described the Windows way, the upscaler DLLs loaded directly,
  and the workspace cross-checked from Linux before each push.
- [L · deferred: Windows shipped, and a Mac] **macOS**, considered after Linux and Windows: a window, events, sound and a screen reader behind the seams there are, and Vulkan over Metal by a layer. To be weighed first: what such a layer has of
  what `render.md` asks of a device, ray tracing above all, against *Probes filled without ray tracing*.
- [L · deferred: Windows shipped, and devices] **Android and iOS**, considered last: touch as a way to play and to press what a menu holds, a game that is put aside and taken up again at any moment, memory and heat of a telephone, and packages each store
  takes. The editor stays on a desk. Lit by raster, so it waits for *Probes filled without ray tracing*; iOS shares its layer with macOS.
- [M · deferred: the Windows backend] **DirectStorage on Windows.** What is loaded is read through it there, batched past the
  file cache and into memory the graphics card copies from, behind the seam `laurus-asset` reads files through, so nothing above
  knows. To decide: what becomes of the digests and the LZ4 blocks of a pack (`asset.md`), which are checked and undone on the
  processor today, and whether it may write straight into memory shared with Vulkan, since it knows Direct3D 12 alone.
- [S · deferred: the Windows backend and XeLL for Vulkan] **Intel's XeLL.** The XeSS SDK (3.0.2) ships its low latency for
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

## Sample games and scenes

- [M] **The parkour game at full rate** (`scenes/parkour`): about 30 ms of the device a frame at 2560x1440 native on an RX 9070 XT,
  measured beside other work, a third of it bounced light and a fifth fog.
- [S] **The parkour game played by hand**: its feel, sounds and music judged by a person, with keys and with a pad. It has been
  finished by tapes alone.
- [M] **A sample of what no sample shows** (`scene.md`): a figure followed by an eye behind it, among a cone of light, fog in one place, a gaze, a grip, a film on a sheet, and things on a spring, a rail and a weld. Each has
  code, and most have tests, but no scene file of `scenes/` says one.

## 2D

- [S] **The edges and the room of a view that pans dragged where they are drawn** (`2d.md`): a chosen one shows them as lines and takes them by numbers alone. There are no handles for a box in the plane yet.
- [S] **A cut asked for by the host's script is one for who joined too** (`2d.md`, `net.md`): a script that hears a press or a blow runs on the host alone, and its `cut_to` is not told as a `jolt` is, so who joined sees the view go over by itself.
- [S] **A view that pans judged by hand** (`scenes/yard.toml`): its room, its lag and its look ahead were set by numbers and looked at in still pictures, never felt with keys or a pad, nor with two at one screen.
- [L] **Figures of cut-out pieces** (`2d.md`): an arm, a leg and a head as sprites that turn about their joints, posed and played by clips, blended as a model's are and bent where a picture spans two joints. Today a
  sprite's picture changes by flipbook alone, and pieces are moved one by one by a script.
- [M] **Tiles that are no squares** (`2d.md`): isometric ones, drawn in the order they stand behind one another, and hexagons, each with brushes, neighbours, solids and ways over them as squares have.
- [S] **Models, lamps and smoke in a layer that comes again are there only once** (`2d.md`): only what is flat comes round again. A second view of a split screen
  sees layers as the first does, and a solid in a layer is felt where it is written.
- [S] **A shape of many pieces made by a script makes one late frame** (`breaking.md`): cutting one into 128 takes 16 ms, where the shape is brought in.
- [S] **A flipbook that says when it is done** (`2d.md`): clips of a model have marks, and a cutscene calls `ends`; one of pictures does neither, so scripts ask every frame which picture is shown.
- [M] **Tiles turned and mirrored in a cell** (`2d.md`): a cell names a tile and no more, so a sheet carries every corner four times.
- [S] **A sprite that faces the eye in a world of three dimensions** (`2d.md`): upright or wholly, for figures and signs of pictures.
- [M] **Files of Aseprite** (`2d.md`): a sheet is an even grid and its clips are typed. Left: `.aseprite` read as it is saved, its layers laid together, its frames, tags, times and pivots taken as a sheet with clips, followed as it changes, with a target for broken input; and loose sheets
  cut along what is empty.
- [M] **Pixels of one size** (`2d.md`): `nearest` keeps texels square and the scene is drawn at the screen's size, so what is turned or scaled is not on the grid of the rest. Left: a height in pixels a scene is drawn at and enlarged from by whole numbers, a view that glides
  without shaking what it follows, first by raster.
