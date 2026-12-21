---
paths:
  - "crates/laurus-net/**"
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
- **No rendezvous is ours to name.** An address of one is empty until a person or a game sets it.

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
  saying its address and key; `--hosts [--port n]` hosts from a window and `--join <address>` joins one;
  `laurus rendezvous [--port n]` runs a `MeetingPlace`. `PORT` is 7337 unless said, and a player's key is
  `identity.key` among their settings (`key_of_this_person`).
- **Not yet**: input sent to the host and played there, what is played predicted and put right, only what is near
  each player told, and changes as binary rather than text.

## Broken input

Every reader here has a target (`fuzzed.rs`, `fuzzing.md`): datagrams and frames are read back as written or refused,
a link given frames of any bytes stays within its bounds, an endpoint given any datagram keeps at most one caller of
it and says nothing, and what a rendezvous is asked and told is read back as written.
