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

- **What the host's world becomes is what each who joined sees, told as a save is made**: every 50 ms the host takes
  the world as a `Scene` and sends each who joined the `Changes` from what that one was told last, as text on the
  `Reliable` channel. One who joins is told it all, from nothing, then only what differs. A batch larger than a message
  is halved by entities until each fits (`told_in_pieces`); a single entity larger than a message is left out and said.
- **Who joined follows it as an edited world follows its scene** (`followed`): the changes are made to what was seen,
  the entities that differ are spawned, written or taken away by their ids (`followed_by`), and the whole scene's parts
  where they changed. Only what has an `Id` is told. The game of who joined still runs; what the host says has the
  last word on what it says (`who_joins_sees_the_hosts_world_as_it_changes_and_they_hear_each_other`).
- **What the host tells is not trusted**: it is text read with the scene's own refusals, and what makes no sense is
  said and dropped, the game going on (`what_a_server_tells_in_any_text_is_followed_or_refused`).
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
- **Not yet**: what is played predicted and put right, only what is near each player told, and changes as binary
  rather than text.

## Who joined plays

What one who joined holds is played on the host as a pad at its screen would be, under a number of its own, so a
script written for several at one screen plays over the network as it is
(`a_joiners_press_is_read_by_a_script_on_the_host_under_its_number`).

- **What is sent is what the game asked for**: every action of the scripted context, by name, as one who joined holds
  it that frame (`FromAfar`: held or not, how far it leans, and a count of its presses that runs on and wraps). It goes
  on the `Sequenced` channel at most every 4 ms, whole each time, so a datagram lost costs nothing past the next, and
  a press shorter than a frame is still a press, as the count has moved. A message fits one part: names longer than
  `MOST_NAME_BYTES` or past `MOST_ACTIONS` are not told, and that is said once.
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
- **Who joined plays nothing of it in their own world**: the game's actions, and the walk's while one is on foot, are
  taken out of what their world is asked, since the host has the last word on what they would move and the walk there
  is its first player's. The window, the interface and the flight stay theirs.
- **Nothing a peer sends is trusted** (`input.rs`): a message longer than a part, more than `MOST_ACTIONS`, a name
  that is no action's word or is told twice, a flag not known, a number not finite or past `FARTHEST`, or bytes left
  over, is said and dropped and the link goes on (`broken_input_is_refused_for_what_is_wrong_with_it`). An action the
  host has not asked for in a context it is in is dropped.

## Broken input

Every reader here has a target (`fuzzed.rs`, `fuzzing.md`): datagrams and frames are read back as written or refused,
a link given frames of any bytes stays within its bounds, an endpoint given any datagram keeps at most one caller of
it and says nothing, what a rendezvous is asked and told is read back as written, and what one who joined holds and
the number a host tells them are read back as written or refused.
