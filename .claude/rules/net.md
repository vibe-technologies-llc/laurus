---
paths:
  - "crates/laurus-net/**"
  - "crates/laurus-scene/src/wire.rs"
  - "crates/laurus-scene/src/packed.rs"
  - "crates/laurus-scene/src/mirror.rs"
  - "crates/laurus-runtime/src/net.rs"
  - "crates/laurus-runtime/src/net/**"
  - "crates/laurus-runtime/src/serving.rs"
---

# The network

`laurus-net` is the transport of a game played by several machines: one protocol for a server, a player who hosts
and a relay, over UDP, sealed from the first datagram. It knows nothing of the engine, so it is tested on loopback
with no world.

## Over the wire

- **Every datagram is one of seven kinds** (`Datagram`, `wire.rs`): `Hello`, `Cookie`, `Welcome` and `Finish` of the
  handshake, `Sealed` once met, `Opening` to open a way through a router, `Relayed` with a token around another. None
  is larger than `LARGEST_DATAGRAM`, 1200 bytes, which passes every path without being cut, and none is read past its
  length.
- **The handshake is Noise's XX** (`Noise_XX_25519_ChaChaPoly_BLAKE2s`, through `snow`): both ends learn the other's
  key, and a caller may say whose it expects (`Endpoint::calls`), leaving before anything is said if it is another's
  (`a_caller_expecting_another_key_leaves_before_anything_is_said`).
- **A first datagram costs the one called nothing.** A `Hello` without a cookie is answered with one, a keyed BLAKE3 of
  the address and the half minute, and nothing is kept (`a_caller_without_a_cookie_is_given_one_and_nothing_is_kept_of_it`);
  only one that brings it back is answered with the handshake. So a flood from addresses that are not there fills
  no memory.
- **A key is the person's** (`Key`): kept where they say, written through a temporary file, a sync and a rename
  (`Key::kept_at`), so a player is the same peer from session to session. Its private half is never shown.

## The link

- **Sealed datagrams carry frames** (`Frame`): the sequence is the nonce, what was heard is acknowledged by the
  highest sequence and 64 bits behind it, and a window of 1024 drops what was heard before
  (`a_datagram_heard_twice_is_heard_once`). What does not open is dropped and the link goes on
  (`a_datagram_altered_on_the_way_is_dropped_and_the_link_goes_on`).
- **Three channels** (`Channel`): `Unreliable`, for what is soon stale; `Sequenced`, of which only what is newer than
  the last heard is given, for where one is and what is held; `Reliable`, in order and whole, sent again after a round
  trip and a half, cut into parts of `PART_BYTES` up to `LARGEST_MESSAGE`
  (`what_must_arrive_arrives_whole_and_in_order_past_a_middle_that_drops_and_reorders`).
- **What is waited for is bounded**: parts a reader says it has are checked against their count before anything is
  made for them, no more than 1024 messages ahead are taken, and no more than four of the largest wait at once.
- **A quiet link still speaks** every quarter second, and one heard nothing of for ten seconds is let go
  (`Why::TimedOut`); one that leaves says so, and is heard to (`Why::Closed`).
- **Time is given, never read**: `turn(now)` takes in what came, sends what is due and says what happened as `Event`s,
  so tests run on a clock of their own and a frame of a game turns it once.

## Meeting

- **A rendezvous gives a host a code** (`Rendezvous`, `Code`, `lobby.rs`): six letters without those that look alike,
  any case. One who joins by it is told the host's address and key, the host the joiner's, both with a token
  (`Told::Meet`). The caller calls; the host sends `Opening`s at the caller so its router lets them in
  (`two_meet_through_a_rendezvous_by_a_code_and_then_speak_directly`).
- **Where the direct way stays shut for a second and a half, the caller calls again through the rendezvous**, which
  passes on what comes with the token between the two addresses it gave it to and nobody else. It cannot read what it
  passes: the handshake is the two ends'
  (`two_whose_direct_way_is_shut_speak_through_a_relay_that_cannot_read_them`). Its tokens go with the host, and a host
  keeps the last 64.
- **No rendezvous is ours to name.** An address of one is empty until a person sets it: `--rendezvous <address>` for a
  run, or `rendezvous = "address:port"` in `preferences.toml` for every run (`Preferences::rendezvous`,
  `rendezvous_of_this_person`; a flag wins). One that is no address is said in the log and ignored
  (`a_rendezvous_is_none_until_one_is_written_as_an_address_and_a_port`).
- **A game asks a rendezvous through its `Net`** (`Role::HostsByCode`, `Role::JoinsByCode`): it calls the rendezvous
  as a peer of its own, apart from the players, and asks `Asked::Host` or `Asked::Join` once met. The host is told its
  `Code` and says it through `Net::says_its_code`, which the `laurus` command prints; one who joins is `Side::Seeking`
  until it is told the host's address and key, then calls it as any other, the relay as the second way. A code no
  one has is said in the log and nothing joins
  (`a_host_is_given_a_code_by_a_rendezvous_and_one_who_has_it_joins_by_it`,
  `a_code_no_one_hosts_joins_nothing_and_a_host_without_a_rendezvous_has_no_code`).

## A scene over the wire

`laurus-scene` says what changed in a scene in bytes, for the wire alone: a file stays text a diff can read.

- **It is derived from `part!`** (`Wire`, made of a `Registry`): a part is the number of its place among those
  registered, a field a bit of a mask, a value a tag and as few bytes as it can be told in and read back the same, so a
  part declared by a game is told with nothing written for it. A step of a place is some fifteen bytes
  (`one_step_of_a_place_is_told_in_a_few_bytes`).
- **Only the fields that differ are told** (`Telling`): an entity comes by its id and a number, changes by that number and
  goes by it. One that comes again by an id there is takes the place of the first
  (`what_comes_again_by_an_id_there_is_takes_its_place_and_the_first_goes_unheard`).
- **A part no plugin registered is not told**: nobody there would know what it does, and what it holds is text of any
  shape, which nothing here reads from the network.
- **Both ends must have the same parts**, which `digest` says of a registry in eight bytes: the numbers are places in it
  (`a_registry_of_other_parts_has_another_digest`).
- **It is read into what was seen, whole or not at all** (`Seen`): lengths are held against the bytes there are before
  anything is made for them, a number that is none is refused, each part is held to its own refusals, and what hangs
  from nothing, from itself or more than `DEEPEST` deep is refused with everything beside it
  (`what_hangs_from_nothing_from_itself_or_too_deep_is_refused_and_nothing_of_it_kept`).
- **A `Mirror` holds a world as it was last written** and is brought up to date from what changed since, so a
  world that stands still is not written again to be compared
  (`a_mirror_holds_the_world_and_says_only_what_stirred_in_it`).

## A world played by several

`net.rs` of `laurus-runtime` puts the transport under a game: `Net`, a resource, turns its `Endpoint` before a frame and
after it, outside the schedule, so no system has to be ordered around it, and a game without it is as it was.

- **They greet each other first** (`Greeting`): the version of the protocol (`PROTOCOL`, a whole number no release moves)
  and the digest of the parts, since a part is told by its number among them. One unlike is said by what is unlike
  (`Unlike`, `is_unlike`), told nothing of the world and let go, and its own game goes on
  (`one_whose_game_has_other_parts_is_refused_and_told_nothing_and_both_know_why`). One who never greets is let go after
  three seconds. A change to what any message says moves `PROTOCOL`. The digest says nothing of scenes or scripts.
- **The host tells each who joined twenty times a second what changed from what that one was told last** (`Teller`,
  `ToldTo`): what comes, changes and goes as the bytes of *A scene over the wire*, on the `Reliable` channel, in
  pieces that each are read whole; what the link has no room for waits and is told as it is then.
- **What is on its way is told apart, and may be lost** (`Moves`): its place to the millimetre and the hundredth of a
  degree, and for a walker what it does and how fast, on the `Unreliable` channel in some twenty bytes. As it stops, its
  exact place is told on the `Reliable` one, once, even where it was told before
  (`what_moves_is_told_as_a_move_and_said_to_rest_once_even_where_it_was_told_before`). A move too small to be seen
  waits until enough of them are.
- **What it costs**: a market of 157 things of which 36 move was 26 KB at first and 121 KB a second as text; it is 10 KB
  and 11 KB a second sealed and acknowledged, and half of that where most of it is far
  (`a_market_day_is_told_in_a_fraction_of_the_bytes_its_changes_took_as_text`).
- **Who joined shows the host's world 100 ms late** (`MILLISECONDS_BEHIND`), two tellings, on a clock led by the
  host's stamps: with any less, one datagram lost leaves nothing to go toward and what moves stands and leaps. So what others
  move goes evenly between the moments told, and lies as far in the past as the way there takes and a tenth of a
  second (`what_others_move_goes_evenly_between_the_moments_it_is_told_a_little_in_the_past`). What moves faster than
  150 m/s between two of them is put there at once.
- **What the host tells has the last word there** (`Follower`): a walker told is not walked by the physics of who joined
  (`WalkedApart`), a loose body is led by what is told, what a script there moved goes back, a region neither comes nor
  goes, and what the scene of who joined began with and the host has not is gone once all has been told. Where the host is
  lost it is all let loose again and the game goes on with what was told
  (`when_the_host_is_gone_the_world_of_who_joined_goes_on_by_itself_and_they_walk_in_it`).
- **What the host tells is not trusted**: what makes no sense is refused whole, said and dropped, the game going on
  (`what_a_host_tells_in_any_bytes_is_followed_or_refused`).
- **Time is given**: `Net` counts what its game was advanced by, so a game under test runs over a middle that loses,
  delays and reorders on a clock of its own (`Middle`). A tape keeps the steps of who joined and where they were
  looked for, so a host replayed ends where it did
  (`a_host_replayed_from_its_tape_ends_where_it_did_with_who_joined_walking`). The tape of one who joined keeps what they
  did and not what they were told.
- **Scripts speak through verbs**: `hosts()`, `joined()`, `send(words)` to everyone there (to the host, from one who
  joined), and `heard()`, this frame's words, each a table of `from` (the peer's number, `()` from the host) and
  `says`. Words are at most `MOST_WORDS` bytes. In a game nobody else plays `send` is `Refusal::NotConnected`
  (`a_game_played_by_nobody_else_refuses_to_send_and_hears_nothing`).
- **`laurus serve <scene> [--port n]`** plays a scene headless through a `Scenario` at sixty steps a second (`Server`),
  saying its address and key; `--hosts [--port n]` hosts from a window and `--join <address or code>` joins one;
  `--join` is read as an address, else as a `Code` of any case, else refused
  (`a_join_is_by_an_address_or_by_a_code_in_any_case_and_by_nothing_else`); a code with no rendezvous set is refused
  and `--hosts` with none has no code
  (`what_is_wanted_becomes_a_role_by_the_rendezvous_that_is_set_and_a_code_without_one_is_refused`);
  `laurus rendezvous [--port n]` runs a `MeetingPlace`. `PORT` is 7337 unless said, and a player's key is
  `identity.key` among their settings (`key_of_this_person`).

## Only what is near is told

A world is told by nearness with nothing said of it in the scene (`telling.rs`). Near is measured from the person who
joined and from what a script leads for them; one who plays nobody is told everything.

- **What goes about by itself is told within 200 m** (`REACH`): a `walker` and a loose `body`, with all that hangs from
  them. What is in a `region` is told within the region's own `reach`.
- **What stands still is told whole from the start**, as the ground one sees far off must be there. What changes of
  it further off than 200 m waits until one nears, and is told as it is then
  (`what_changes_far_off_waits_until_one_nears_and_is_told_as_it_is_then`). What has no place is told at once.
- **The part `shared` says otherwise of one thing**: `within` is how near one must be to be told of it, over what
  it would be by itself, with all that hangs from it.
- **It comes as one nears and goes a tenth further off**, so one who stands at the edge does not see it come and go. Gone for
  them, it is there on the host. Whatever is lost, sent again or taken away, nobody lacks what is near or keeps what is gone
  (`nothing_near_is_lost_and_nothing_gone_is_kept_however_one_wanders_and_whatever_is_not_sent`).
- **Regions come on the host around whoever joined** (`AlsoLooked`), not only around its own person
  (`a_region_comes_on_the_host_as_who_joined_nears_it_and_is_told_to_them`), headless too.

## A figure lying limp

Two machines let one figure fall two ways, so how it falls is told (`limbs.rs`): where its hips are and, for each limb, how
far from them and how turned, 13 bytes a limb, 20 times a second while it falls and once more, surely, as it lies still.
Who joined shows it as late as all else, its limbs' bodies laid there (`limbs_lie_as`) so that what walks into them meets
them (`a_figure_struck_on_the_host_falls_evenly_and_lies_the_same_for_who_joined`). Nobody falls or rises there but by the
host's word; the leap of who joined, lying still, is heard by the host. A figure of more than `MOST_LIMBS`, or larger
than a message, falls on each machine by itself.

## Who joined plays

What one who joined holds is played on the host as a pad at its screen would be, under a number of its own, so a
script written for several at one screen plays over the network as it is
(`a_joiners_press_is_read_by_a_script_on_the_host_under_its_number`).

- **What is sent is each step taken** (`Stepped`): its number, what is held of every action the game asked for, by name
  (`FromAfar`: held or not, how far it leans, and a count of its presses that runs on and wraps), and what their person
  wishes (`Wish`: where to, how fast, a leap, a crouch, where the eyes look). The last six go together on
  the `Sequenced` channel each frame, whole each time, so five datagrams in a row may be lost and nothing with them.
  A message fits one part: names longer than `MOST_NAME_BYTES` or past `MOST_ACTIONS` are not told, and that is said
  once.
- **The host takes them one a step, in order** (`Queued`), two waiting before the first is taken so that a late one is
  there in time, and two at once only to catch up with what was not taken: who sends faster goes no faster
  (`one_who_sends_steps_faster_than_they_pass_goes_no_faster_and_fills_no_memory`).
- **The host gives a number as one is met** (`seat_one_from_afar`): the lowest free one up to what the game asked
  for, never one a person at the host's screen has, even one whose pad is gone. Past the most, who joined is still
  told the world and plays nothing, and the host says so to them and in its log; they are given a number by their
  next press once there is room, and that press does nothing else. What is held as a number is first heard is not
  heard until it is let go. The host tells who joined their number (`plays_as`).
- **`joins` and `leaves` are called on the host for them** as for a pad, and one who leaves, or is sent away, lets go of
  everything they held; one sent away has a number again by a press
  (`who_joins_past_the_most_plays_nothing_until_one_leaves_and_they_press`). A number held from afar that no peer of
  this `Net` holds is let go, as after a scene that began with a `Net` of its own.
- **What names no player stays the host's own screen**: who joined is heard under their number alone, never in what
  everybody together holds, so the host's menus, its interface and its walk answer only those at it.
- **A script there hears none of it but in `leads`**: the game's actions are taken out of what the world of who joined is
  asked, since the host has the last word on what they would do. The window, the interface and the flight stay theirs.
- **Nothing a peer sends is trusted** (`input.rs`): a message longer than a part, more than `MOST_ACTIONS`, a name
  that is no action's word or is told twice, a flag not known, a number not finite or past `FARTHEST`, or bytes left
  over, is said and dropped and the link goes on (`broken_input_is_refused_for_what_is_wrong_with_it`). An action the
  host has not asked for in a context it is in is dropped. A wish is held to the person's own pace and leap, and to
  nothing else: that one walks where a wall is not is the host's own walk.

## What one plays moves at once

Who joined would see their own steps a round trip late. So their own machine takes them at once, by the walk the host
takes them by, and is put right where the host has it otherwise (`leading.rs`).

- **`person.player` says which player walks as someone**, 1 unless said. Who joined under a number sits in the eyes
  of the person who has it, and no script need say so; the host asks for as many players as its persons name. Nobody
  else at the host's screen walks as them.
- **Both ends move them by the same steps**: the host moves the person of one who joined once for each step it takes from
  them and not by its own clock (`walks_alone`), so after step n both have done the same, whatever was late between.
- **The host says where they stand after which step** (`Stood`), exactly, on the `Sequenced` channel. Who joined looks up
  what they had after that step; the same within a millimetre changes nothing. Else they stand where the host says, walk
  every step since again, and what is seen of it goes over a tenth of a second or so, two metres and more at once
  (`a_small_error_is_put_right_without_a_jump_and_a_large_one_at_once`). So with 100 ms and 5 % lost each way they go the
  frame they press and end where the host has them
  (`who_joined_goes_the_frame_they_press_and_ends_where_the_host_has_them`).
- **A script says what else is led by a player in `leads(player, seconds)`**: called every step for each player, hearing
  that player alone, on the host and at once on the machine of who plays. What it moves there, a place or a walker's
  wish, is theirs until two seconds after it was last moved, and is put right as a person is
  (`what_a_script_leads_by_who_plays_moves_for_them_at_once_and_ends_where_the_host_has_it`). At one screen it is a hook
  like another, so a game for several is written once. What it does that is no move (points, a sound) both do; what must
  happen once is done in another hook, or where `joined()` does not hold.
- **Not predicted**: getting into a vehicle, driving it and flying, which one who joined cannot do as a person; what is
  shoved out of the way, which moves as late as all the host tells; and what carries them while no step of theirs
  comes.

## Broken input

Every reader here has a target (`fuzzed.rs`, `fuzzing.md`): datagrams and frames are read back as written or refused,
a link given frames of any bytes stays within its bounds, an endpoint given any datagram keeps at most one caller of
it and says nothing, what a rendezvous is asked and told is read back as written, what a host tells is followed or refused
whole, and a greeting, what moves, how a figure lies, where one stands, the steps of one who joined and the number a host
tells them are read back as written or refused.
