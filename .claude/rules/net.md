---
paths:
  - "crates/laurus-net/**"
  - "crates/laurus-scene/src/wire.rs"
  - "crates/laurus-scene/src/packed.rs"
  - "crates/laurus-scene/src/mirror.rs"
  - "crates/laurus-scene/src/form.rs"
  - "crates/laurus-scene/src/tiles/{told,here}.rs"
  - "crates/laurus-scene/src/wire/**"
  - "crates/laurus-runtime/src/net.rs"
  - "crates/laurus-runtime/src/net/**"
  - "crates/laurus-runtime/src/serving.rs"
---

# The network

`laurus-net` is the transport: one protocol for server, hosting player and relay, over UDP, sealed from the first datagram. It
knows nothing of the engine, so it is tested on loopback with no world.

## Over the wire

- Seven kinds of `Datagram` (`wire.rs`: `Hello`, `Cookie`, `Welcome`, `Finish`, `Sealed`, `Opening`, `Relayed`), none over
  `LARGEST_DATAGRAM` (1200 bytes, uncut on any path).
- The handshake is Noise XX (`snow`); a caller may require a key (`Endpoint::calls`) and leaves before saying anything.
- **A first datagram costs the one called nothing**: a cookie (BLAKE3 of address and half minute) is answered and nothing kept.
- A `Key` is the person's, written via temporary file, sync and rename (`Key::kept_at`); the private half is never shown.

## The link

- Sealed datagrams carry `Frame`s: sequence is nonce, acknowledged by highest plus 64 bits, a 1024 window drops replays; what
  does not open is dropped.
- `Channel`s: `Unreliable`; `Sequenced` (only newer); `Reliable` (ordered, resent after 1.5 round trips, `PART_BYTES` up to
  `LARGEST_MESSAGE`).
- **At most 64 datagrams of reliable in flight** (`MOST_IN_FLIGHT`), what an ack reaches: thousands at once dropped and resent
  forever.
- **A part is heard once any datagram that bore it is acknowledged, even a long given up one** (`A_LATE_ACK_IS_HEEDED_FOR`), and
  round trip is learnt from it, or far links never learn and resend forever.
- A host tells no more than `BYTES_TOLD_AHEAD` unheard (`bytes_ahead`); the rest waits, removals too, so play is never far behind
  and nothing goes before what was rehung.
- A little is resent after 150 ms whatever the distance (`LATEST_RESEND_OF_A_LITTLE`).
- Reader claims are bounded: part counts checked before allocating, 1024 messages ahead, four largest waiting.
- A quiet link speaks every 250 ms; silent 10 s is `Why::TimedOut`; a goodbye (`Why::Closed`) is said three times
  (`TIMES_A_GOODBYE_IS_SAID`), since none can repeat it.
- **Time is given, never read**: `turn(now)` yields `Event`s.

## A bad network on purpose

`Conditions` (delay, jitter, loss, duplicates) stand between `Endpoint` and socket (`Road`, `Detour`), so everything above meets
them as real; the other end is told nothing.

- An end counts what it sent, heard and lost of each (`Traffic`, `Endpoint::traffic`).
- Both sent and heard are affected, so one end suffices (round trip is twice the delay). Jitter reorders, delay alone does not.
- They go by `turn` time, released at the nearest turn, so the mean delay holds at any frame rate.
- `Outages` take everything for set spans, first after `every`; loss rarely drops six in a row, real lines do.
- Changeable live (`Net::goes_over`); `Net::goes_dead` cuts a line now for a time, taking all both ways, and it comes back; what was held comes on time. Randomness is datagram number and seed only
  (`SEED_OF_A_BAD_NETWORK`).
- Held is bounded at 4096 datagrams and 4 MB each way, strangers 64, so a flood neither fills it nor parts peers; the excess is
  lost.
- An endpoint leaving sends what it held, or the goodbye is lost. Off, datagrams go untouched.

`--network` (with `--hosts`, `--join`, `serve`) and an agent's `play` (`mcp.md`) are read by `Conditions::said`, which
takes a kind (`Conditions::KINDS`), numbers
(`delay=80,jitter=15,lost=2.5,twice=1,outage=150,every=4000`) or a kind overridden (`far,lost=0`). Refused: without a network
game, jitter past delay, delay past 2 s, loss finer than 0.1 %, outage over a minute or not under `every`.

| Kind | Each way | Jitter | Lost | Twice |
|---|---|---|---|---|
| `none` | 0 ms | 0 ms | 0% | 0% |
| `good` | 20 ms | 3 ms | 0.1% | 0% |
| `poor` | 60 ms | 25 ms | 3% | 0.5% |
| `far` | 150 ms | 20 ms | 5% | 1% |

- The editor's settings (`NetworkChosen`: a kind as `network` and, for outages, `OUTAGE_LASTS` and `OUTAGE_EVERY` in
  words, in `preferences.toml`) apply to joined games only (hosting on one machine would
  double it); a flag wins (*Several at play* in `editor.md`).
- **Only a game being made has it** (`network_played_over`, `making.md`): an export refuses the flag and ignores the setting
  unless `making_aids`.
- It is logged as a warning. `the_engine_watches` (F7) shows per joiner the round trip (`Link::there_and_back`, median of 16,
  including up to 50 ms until the other end speaks, apart from the resend estimate) and loss over 512 numbers, newest 32 left
  out.
- Bad-network tests in `net/tests` use `FOUL` and `FAR_OFF`.

### Held at any seed

One seed says nothing of the next: what is told must hold at any.

- The suite tries what loss can show over several seeds, counted from none, never picked (`over_seeds`); a test needing a certain
  loss is a unit test.
- `LAURUS_SEED_OF_A_BAD_NETWORK=7 cargo nextest run net::tests::` replays one seed.
- `LAURUS_SEEDS_OF_A_BAD_NETWORK=100 cargo nextest run --run-ignored only every_test_of_the_network` sweeps (32 by default, about
  5 minutes). Run it when changing what is told, when or how shown.
- **A seed failure is a game fault until the bound is shown wrong; never answered by another seed.**

## Meeting

- A `Rendezvous` gives a `Code` (`lobby.rs`, six unambiguous letters, any case); it tells both ends each other's address and key
  with a token (`Told::Meet`); the caller calls, the host sends `Opening`s through its router.
- **If the direct way is shut 1.5 s the caller goes through the rendezvous**, which relays only between those two and cannot read.
  A host keeps the last 64 tokens.
- **No rendezvous is ours to name**: empty until set (`--rendezvous`, or `rendezvous` in `preferences.toml`,
  `Preferences::rendezvous`, `rendezvous_of_this_person`; flag wins).
- A game asks through its `Net` (`Role::HostsByCode`, `Role::JoinsByCode`, `Asked::Host`, `Asked::Join`, `Net::says_its_code`),
  as a peer apart; a joiner is `Side::Seeking` until told. An unknown code joins nothing.

## Hosted and joined by scripts

A menu says `host`, `host_by_code`, `join(whom)`, `go_on_alone` (`with_others.rs`); each is a `Wish`, and the session's `Meets`
(`meets.rs`) does it. `network()` says how it stands, `network_ended()` a word for why it ended (`Ended`), beside
`code_to_join_by()`, `address_to_join_by()` and `who_is_there()`.

- **Only a game a person plays in a `Session` has it** (`WithOthers::may_be_played`, off by default): captures, films,
  rehearsals, tapes, `serve` and an agent's play answer `not-to-be-had`; the editor says so in words too.
- A script names an address or a code and never a rendezvous; without one a code is `no-rendezvous`.
- **No frame waits**: keys, preferences and the socket are opened on a thread, a new try after the one given up, so its port is
  free. A try lasts `A_TRY_LASTS` (30 s) at most.
- **Hosting begins in the world as it runs**: a host nobody has joined yet is any host left alone a while.
- **The menu plays on until the host has answered.** The `Net` is held by `Meets`, not by the world; it greets and reads the
  scene's name from the digests, which are told before the world (`the_scene_of`). A failure leaves the menu untouched.
- **The scene a host names is looked for in this project alone** (`Roots::found_in_the_game`: no way out, no sources) and read to
  see that it is one before it is opened, else `no-such-scene`.
- **One connection throughout**: `Line` shares the endpoint and its clock, so what is told while the scene opens is held in order
  (`is_kept_up`; what is not `Reliable` is let go) up to `MOST_BYTES_AWAITED`, and then heard no more until taken.
- The last holder of a `Line` says goodbye, so a host that quits is heard at once (`host-left`) and not after 10 s (`lost`).
- `Kept`, players, bindings, music and saves go along as for any `go_to`.
- **Who joined goes along as the host goes to another scene** (`going.rs`), by `go_to`, starting over or loading alike. Going
  without them is `go_on_alone()` and then `go_to`. A joiner's own `go_to` is a connection made anew from that scene.
- `send(words, player)` reaches one and says whether they are there; `heard()` says which player spoke.

## Going on to another scene

- **The host keeps line, port, code, peers and their keys, seats, muted voices and sides** (`goes_elsewhere`, `GoesAlong`) and plays
  the new scene at once, waiting for nobody.
- **A stay is a number that goes up by one with each scene.** `GOES` tells it with the scene's name, `Reliable`, and a greeting
  says which the host is in (`stay_told_in`). Reliable messages are parted by these; a peer is told no world, and nothing it says
  but `TALK` and `VOICED` is taken, until it answers `ARRIVED` with the same number. Words for it are held meanwhile, `MOST_HEARD` of
  them.
- **Every kind that is not `Reliable` carries the low three bits of the stay in its kind byte** (`kind_told`, `kind_heard`), so
  what comes late from the scene before is dropped. `TALK` is of no stay.
- **A joiner stands still in the old scene**, heard and hearing, until the new one is open, and takes nothing told after `GOES`
  before then. The last `GOES` wins, and a scene opened for an earlier one is never gone over to (`is_overtaken_in`).
- A scene it does not have ends it as at joining (`no-such-scene`), one that fails to open with `not-opened`, both alone in the scene
  it was in. Digests that differ are only said.
- **Who has not arrived in `A_SCENE_IS_WAITED_FOR` (30 s) is let go**, longer than the wait for a greeting since a scene has to be
  opened. It reads `host-left`, once its scene is open.
- A scene a script of the joiner says to go to makes it a new joiner, so it is not sent back.
- The editor's guests beside it do not follow by this: they play the document as it is edited, which the name of a scene on disk
  would not give, and are begun anew (`Net::on_this_machine`).

## A scene over the wire

`laurus-scene` says changes in bytes, for the wire only; files stay text.

- **Derived from `part!`** (`Wire` of a `Registry`): part by registration number, fields by mask, values tagged and minimal, so a
  game's parts are told with nothing written.
- Only differing fields are told (`Telling`); entities by id and number; an id again replaces.
- **A tile grid is told by cells, never text** (`Form`, `Holds::grid`): a `Mirror` shares 64-block storage with the world, so
  change is found by block identity and cost does not grow with the map.
  - Told against what that peer was last told (`ToldTo`), on `Reliable`, as blocks skipped, runs and stretches. A run or
    stretch holding a turned tile is led by `TURNED_TILES_FOLLOW` and tells each cell's way; others cost what a number does.
  - A resized grid is told by size against the old one cut or grown. Non-grid tiles are text.
  - What has no room follows (`Room`, `packed_within`: 48 KB or 1024 blocks), and a joiner is told that is all only when done.
  - **Bounded**: `MOST_BLOCKS_LAID_AT_ONCE` (128 MB) a message, `MOST_BLOCKS_TOLD` in all, size past `MOST_TILES`, out-of-range
    blocks, cells or tiles, cells for an untold grid, a grid in the scene itself: the whole message is refused.
  - A cell is about 15 bytes in any map (`what_it_costs_to_tell_a_guest_of_a_painted_map`).
- An unregistered part is not told: its text of any shape is never read from the network.
- Both ends need the same parts (`digest`), since numbers are places.
- **Read whole or not at all** (`Seen`): lengths checked before allocating, non-numbers, part refusals, orphans, self-parents and
  depth past `DEEPEST` refused with all beside.
- A `Mirror` holds the world as last written, so a still world is not rewritten to compare.

## A world played by several

`Net` (`net.rs`) is a resource turning the `Endpoint` before and after a frame, outside the schedule.

- They greet first (`Greeting`): `PROTOCOL` (bump whenever any message changes), parts digest and mods played (`mods.md`). Unlike is said (`Unlike`,
  `is_unlike`), told no world and let go; no greeting in 3 s lets go.
- Then each tells digests of scene, prefabs, scripts, stories and tables it read (`FilesPlayed`, `Compared`); differences are said (`Differs`,
  `Net::differs`, verb `differs`). **One may join anyway**: the world is the host's, so refusing over a script comment would be
  wrong. Models and pictures are not compared.
- The host tells each joiner 20 times a second the changes since what it was told (`Teller`, `ToldTo`), on `Reliable`, in
  self-contained pieces.
- Motion (`Moves`: mm, hundredths of a degree, walker's action, wall `Bearing` and rope with the metres held at, `Roped`) goes `Unreliable`, about 20 bytes; when it
  stops, the exact place goes `Reliable` once, even if told before. Tiny moves wait. A scene with much going on costs a joiner 3
  to 8 KB a second (`what_who_joined_is_told_of_the_scenes_with_much_going_on`).
- **Joiners show the host 100 ms late** (`MILLISECONDS_BEHIND`) on a clock led by host stamps; over 150 m/s teleports.
  - The time is told even when nothing stirs (every telling to players, every 250 ms to watchers;
    `TELLINGS_BETWEEN_THOSE_OF_THE_TIME_ALONE`), or the clock would lag.
  - `HostsClock` corrects a little every frame over a second, at once only past 500 ms or early on when late
    (`TIMES_HEARD_BEFORE_IT_GOES_EVENLY`); per telling steps made speed jitter.
- Timed things go along a `Timeline` (`Path`, `Lying`). Two lost datagrams are covered not by more delay but by never leaping:
  unheard goes on one telling then stands; a past moment is eased to over one telling; newly led is eased over two.
- **`hidden` and `resting` are told as any part**, and each machine puts its own to rest by them (`scene.md`); of what rests no motion
  is told, led or shoved. Somebody at rest keeps their number and their view, and walks again on waking.
- What players say to each other (`TALK`, `WHO_PLAYS`) is `voices.md`.
- The sea, tiles and storms (`Tides`, `water.md`) use the same late clock, or boats ride waves that are not there.
- **The host has the last word** (`Follower`): told walkers skip local physics (`WalkedApart`), loose bodies are led, script
  moves revert, regions neither come nor go, unheard scene entities go once all is told. Host lost: all is let loose and goes on.
- **What a joiner's script writes to a part alone reverts after `MILLISECONDS_THE_HOST_IS_GIVEN_TO_SAY_THE_SAME`**
  (`unconfirmed.rs`, `WhatScriptsWrote`): per field, only if still as left, so both ends' identical writes stay. Verb changes are
  noted too (`a_script_wrote`, `script.md`), mind state even after the engine turned it.
- **Tiles revert cell by cell** (`PaintedHere`), each after its own second, or a shared trail would gap a round trip at each
  telling. A resized map reverts whole.
- **Whole entities too** (`alone.rs`, `Alone`, `Deed`), read back from `Seen`, the host told nothing:
  - Removed comes back with its subtree; meanwhile host tellings of it are withheld, so no flash.
  - Made or brought goes unless the host told it too; host-elsewhere children stay.
  - Rehung or renamed reverts; where the two hangings would ring, theirs lets go first.
  - **What both bring is one thing** (`Origin`; marks too), though `brought-N` counts drift: same file within a second, hung
    alike, nearest; theirs takes host ids, or theirs replaces the host's so the script's handle stays good. `make` under an id
    returns the host's within the second.
- **What one looks through is each machine's own** (`look_through`), as the interface is, and is never told: a joiner's script
  moves their own screen and it stays; the host's moves the host's alone, a hook run there for a joiner too.
- What shows on their screen (`is_of_the_interface`), their walk and person, cutscene-held parts and id-less things stay theirs. A
  script keeping a brought entity asks `exists`.
- Host data is untrusted: nonsense is refused whole, said, dropped.
- `Net` counts advanced time. A tape keeps joiners' steps and where regions looked, so a replayed host ends the same; a joiner's
  tape keeps what they did, not what they were told.
- A game for this machine only (`Role::HostsThisMachine`, `Net::on_this_machine`, `Net::that_joins`, `whence_one_calls`) binds
  loopback; `Net::leaves`, `Net::measured`.
- Verbs: `hosts()`, `joined()`, `send` (`MOST_WORDS`; `Refusal::NotConnected` when alone), `heard()`.
- `laurus serve <scene>` is headless at 60 steps (`Server`, `Scenario`); `--hosts`, `--join` (address else `Code`, else refused),
  `laurus rendezvous` (`MeetingPlace`); `PORT` 7337; key `identity.key` (`key_of_this_person`).

## Only what is near is told

Told by nearness, from the joiner and what a script leads for them (`telling.rs`); who plays nobody gets everything.

- Walkers, loose bodies and soft ones (`soft.md`) with their subtrees within 200 m (`REACH`); region content within the region's `reach`.
- Still things are all told from the start (distant ground must be there); far changes wait until one nears; placeless at once.
- `shared` `within` overrides.
- Comes as one nears, goes a tenth farther (hysteresis). Nothing near is lost or gone kept, whatever is dropped.
- Host regions load around joiners too (`AlsoLooked`), but for those that wait for a script; one the host's script
  brought is told to a joiner within its `reach` as any. What a joiner's own script asks of a region does nothing, and
  `region_state` there says `here` or `away` by what has been told (`regions.md`).

## Marks

Game marks (`decals.md`) are entities with ids, told like any other.

- On a figure a mark hangs from a grip and only the joint is told (`goes_with_a_joint`), as each end poses itself.
- Marks both ends leave are one (`Likeness::Mark`: same pictures, same parent, nearest; not size or tint).
- **The host alone counts too many**: it tells `goes` once and each end fades itself (`LeftToFade`); a late `goes` beside removal
  still fades. Host lost, the joiner counts.
- About 120 bytes a mark. Delta-coding against the previous mark was refused: little gain, and few bytes could grow into many
  parts.

## A figure lying limp

Two machines fall differently, so the host tells hips and limbs (`limbs.rs`, 13 bytes a limb, 20 Hz, once surely at rest), laid
along a `Timeline` (`limbs_lie_as`). Joiners fall and rise only by host word. Over `MOST_LIMBS` or a message falls locally.

## How others drive

Wheels and screws are not told places: gear, revs, throttle, steer, brake are (`driven.rs`, about 8 bytes, surely as it settles);
joiners derive the rest (`seems_driven`, `physics.md`), sound too.

## Tracks in snow

Joiners lay walkers' and drivers' tracks themselves; all else is told (`net/trodden.rs`): tracks before they joined, loose-body
tracks (led bodies touch nothing) and too-far treads. About 30 bytes each on `Reliable`, at most 256 a telling, and excess or
impossible snow tracks refused.

## Jolts

Scripts hearing a press or blow run on the host, so its `jolt` is told once (`jolted.rs`), felt late with the rest by the joiner's
view. One made by both is felt once; a joiner's own stays theirs; the host keeps 64, 16 a message, none over.

## Cuts of a view

A `cut_to` asked on the host is told once (`cut_to.rs`, the view by its number, after that telling's changes), done late
with the rest by the joiner's view, and only for a view looked through there, on the screen or in a panel. One both asked
for is one cut; the host keeps 16, one message, none over (`CutsAsked`).

## Voices

Joiners tell their voice language, the host tells everyone all (`voiced.rs`, `AlsoHeardIn`), so a line ends for all with the
longest (`sound.md`). A served game goes by joiners. Scripts cannot ask what a joiner hears. A longer line rings past a cutscene's
end but not a skip.

## Cutscenes

Which, where, speed and end go `Reliable` ahead of that telling's changes (`rolls.rs`, `cutscenes.md`). Meanwhile joiners are told
of what is near its camera.

## What is recorded

`recorded` is the host's (`recorded.rs`, `script.md`): told whole at greeting before the world, then changes; joiner records are
ignored and their own is set aside, neither read nor written, until they are alone again (`is_ones_own_again`).

## Who joined plays

What a joiner holds plays on the host as a pad under a number, so same-screen scripts work.

- Each step (`Stepped`: actions by name `FromAfar`, `Does` `Wish`, `Levers` or `Flight`, `Gets`, landing, skip) is sent with the
  last six on `Sequenced`, so five losses cost nothing.
- **Once-only steps are resent until answered** (`must_be_heard`, `steps_answered`, at most `MOST_TOLD_UNTIL_HEARD`), taken
  first, keeping order. A story's answer is one (`Answered`, `story.md`), only the newest at a time. Names over `MOST_NAME_BYTES` or past `MOST_ACTIONS` are not told.
- The host takes one a step in order (`Queued`), two buffered, two at once only to catch up: faster senders go no faster.
- `seat_one_from_afar` gives the lowest free number up to the game's ask, never a host player's. Past the most they watch and get
  one by a later press. Held inputs wait for release; `plays_as`.
- `joins` and `leaves` run for them; leaving releases all.
- Nameless input stays the host screen's: host menus answer only the host.
- A joiner's scripts hear no game actions except in `leads`; window, interface and flight stay theirs.
- **`touches`, `lets_go` and `touching` are of the joiner's own machine**, from what its own steps move and what it is told: loose
  bodies are led there, so a crate meets sensors and people but not the floor it lies on, which the host alone says.
- **Peer input is untrusted** (`input.rs`): oversize, unknown, duplicate or non-finite input is dropped and the link goes on;
  wishes are held to their pace and leap.

## What one plays moves at once

Joiners step themselves with the host's walk and wheels and are corrected (`leading.rs`, `riding.rs`, `righting.rs`).

- `person.player` says which player walks as someone (1 by default); a host pad keeps its number.
- **One pace for all**: `slow_down` returns `false` with a `Net`, or predictions drift.
- **The host moves a joiner once per step taken from them** (`walks_alone`), not by its clock.
- It says where they stand after step n (`Stood`, exact, `Sequenced`; compared with `Taken`): within 1 mm nothing; else replay
  since, seen eased over about 0.1 s, past 2 m at once.
- **A replayed step is one step long** (`as_long_as_a_step`) and meets loose things where they stood then
  (`with_bodies_met_where_they_stood`).
- `leads(player, seconds)` runs for each player on host and player's machine; what it moves is theirs until 2 s after last moved.
  Effects there run on both; do once-only things elsewhere or without `joined()`.
- **A climb and a swing are foretold like any walk**: `Stood` says the rope by its number, the exact metres and which way they face it, and
  the steps since are walked again from there. The rope hangs in each machine's own steps and only its hands are told, so its tail
  may lie otherwise. A replay meets the rope's end where it is now, so one borne by something that moves is put right more often.
  Two who reach for one rope: the host's word. Who joins while another rests on a rope sees them hold nothing until they stir.
- Not predicted: what carries them without steps, and shoved things past `MOST_SHOVED`.

### Getting in, driving and flying

- They get in and out at once; the host has the last word (`Stood` says seats; first heard takes a contested seat; host reaches a
  little further).
- What they drive is loose locally from sitting until 2 s after leaving (`ToldLoose` keeps it), with all tied by joints up to
  `MOST_TOWED` (`driven_and_towed_by`), corrected together (`all_are_put_right_on_their_way`), or a joint pulls them about.
- **Corrected only past what is seen** (3 cm, 0.5 degree, 0.15 m/s or gear; 1 mm at rest), as rapier worlds differ in last
  digits. Then it is driven again from the host's state over unanswered steps (`drives_again`, `MOST_STEPS_DRIVEN_AGAIN`), eased
  over 0.1 s, past 5 m at once.
- **Drive again while either end has it going; shift only where both rest**: a shift adds speed already braked away and shook a
  parked car. In flat scenes too (held to the plane; shifting alone never rested).
- A lost step costs a car nothing: it goes by the host's clock with the last hands.
- A dropped driver's car brakes to rest and they are stood beside it below `METRES_A_SECOND_IT_IS_SAFE_TO_STAND_UP_AT`,
  handbrake on.
- Flight is the joiner's own view; the step says where they look, land at once, host puts them there; a host without flight
  ignores it.

### What one shoves

- Loose bodies about to be met are theirs too (`bodies_about`), and what joints tie to them, to `MOST_SHOVED`, until 2 s after.
- **Shifted, never driven again**: add position error, and velocity error only where unchanged since, or crates run ahead and hop.
  Replaying would shove twice.
- Lead over the host is 0.2 to 0.35 m at 30 to 144 fps with 100 ms and 5 % loss.
- **Shover and shoved are corrected by the same telling, after the host has caught up** (`who_shoves_and_what`,
  `tells_of_what_is_shoved`, ten tellings at most), else crates oscillate after outages. Vehicles do not wait.
- Resting things are told eight times more seldom, after moving ones.

## Broken input

Every reader has a target (`fuzzed.rs`, `fuzzing.md`): messages read back as written or are refused, links stay in bounds, an
endpoint keeps at most one caller and says nothing.
