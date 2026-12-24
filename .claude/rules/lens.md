---
paths:
  - "crates/laurus-render/src/focusing.rs"
  - "crates/laurus-render/src/lens.rs"
  - "crates/laurus-render/src/smearing.rs"
  - "crates/laurus-render/shaders/{focused,narrowed,reached,widened,evened,dispersed,lensed}.slang"
  - "crates/laurus-render/shaders/{strode,hurried,neared,smeared}.slang"
  - "crates/laurus-render/shaders/shared/{aperture,front,smear}.slang"
  - "crates/laurus-render/tests/{lensed,smeared}.rs"
  - "crates/laurus-runtime/src/lenses.rs"
  - "scenes/lens.toml"
---

# What a camera does to a picture

A view may have a `Lens` (blur out of focus) and a `Shutter` (smear of motion). **A view asking for neither is the same picture
to the bit, with no pass of theirs.** Costs are in `render.md`, *Through a lens*.

## How a view says it

- **`aperture` is an f-number**; its length is worked out from `field` and `sensor` height (mm) (`lens_of`, `Lens::of`). The
  sensor is said because nothing else fixes metres.
- `focus` is metres ahead to a plane; `focuses_on` an entity, after dolly and turn (`kept_in_focus`), falling back to `focus`
  when gone or behind. Who should be in focus is the game's affair.
- `blades` under three is round.
- **`shutter` is seconds, not a share of a frame**, so smear is alike at any rate (film 0.02).
- Ordinary fields: scripts, lanes and shots set and ease them; focus eases by dioptres.
- Flying leaves both behind (`without_a_lens`). A flat scene has a shutter and no lens (eye a kilometre back, `2d.md`).

## A still is traced through the lens

Each frame of a still (`Effort::REFERENCE`) leaves from one lens point with sheared projection (`Leaving`), the shear in the
jitter, so no world shader knows of a lens; culling and streaming use the lens middle. A still is never smeared; a
picture of a film is (`filming.md`).

## While played it is worked out from the depth

**After `resolved` or the upscaler, before glare; the meter reads before it** (`Painter::filmed`): upscalers want sharp input,
glare scatters what came through the lens, and a pulled or disabled focus moves no exposure. Vignette, grade, grain and
interface follow; overlays are never blurred.

Depth and motion are those handed to upscalers (`fronted`, `mingled`); sky is infinite.

- One formula for still and played width (`blurredBy`), held near by
  `what_is_played_through_a_lens_is_near_what_is_traced_through_it_still_and_walked`.
- Behind and before the focus are gathered apart at half size (`dispersed`): behind takes only from what is as blurred (no bleed
  or halo), before spreads over all.
- **Every pixel of a grid in the disc is read, not rings**, or small discs come out square or spotted; up to eight steps
  (`apartOver`), odd spacing, means first (`evened`); one step for all behind.
- Under about four pixels is gathered at full size (`spreadCloseBy`); wider never (`foundWide` covers gaps), which cost 13 ms
  against 0.1.
- No disc over a twentieth of the height (`WIDEST_SHARE_OF_THE_HEIGHT`) while played; a still has no bound.
- Unknowable: what is hidden behind a blurred near edge is made from around it; mirrors and glass are as sharp as their surface.

## What is smeared

- Motion is the upscalers', half either side, so frame generation changes nothing (`upscaling.md`). A cut has none of
  the eye's.
- Passing things smear over sharp ground, followed ones stay sharp; a pixel takes its own smear and what passes before it
  (`neared`).
- **An eye's own turning smears nothing unless heeded** (`turning`), or looking about is unreadable; shot cameras and panel eyes
  heed it (`heeds_its_turning`).
- At most a tenth of the height (`LONGEST_SHARE_OF_THE_HEIGHT`). Mirrors smear as the mirror moves.

## What a person says

`DEPTH_OF_FIELD` and `MOTION_BLUR` on the `Accessibility` page win over any game, less motion removes smear, and *When turning
too* heeds own turns (`as_the_person_has_it`). Applied before drawing, so save pictures match; edits and captures are as
authored.

`scenes/lens.toml` shows it (`capture --view`, with `--walking` for played; there only the eye moves, so what a script moves is smeared in play
alone, and `--scored` closes the shutter); `scenes/arrival.toml` pulls focus.
