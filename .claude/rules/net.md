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
  - "crates/laurus/src/network.rs"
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
  (`what_must_arrive_arrives_whole_and_in_order_over_a_network_that_drops_and_reorders`).
- **No more than 64 datagrams of what must arrive are on their way at once** (`MOST_IN_FLIGHT`), which is what an
  acknowledgement reaches back over and what the memory a socket is given holds. The rest waits, and what is soon stale goes
  past it. With thousands at once a socket dropped most of a burst, what was heard past the 64 was never acknowledged, and it was
  all sent again and again (`many_large_messages_arrive_and_little_of_them_twice_where_a_socket_holds_few_datagrams`).
- **A part is heard once any datagram that bore it is acknowledged**, one long given up too (`A_LATE_ACK_IS_HEEDED_FOR`), and the
  round trip is learnt from that one. Forgotten as they were sent again, a way of more than 150 ms there and back was never learnt, and all
  that was ever sent was sent again for good: 620 KB in a quiet second for 90 KB once told
  (`what_must_arrive_is_sent_no_more_once_it_is_heard_however_far_the_other_is`).
- **What is not yet heard is counted** (`bytes_ahead`), and a host tells no more of its world than makes `BYTES_TOLD_AHEAD` of it:
  the rest is not even written, waits, and is told as it is once there is room, so what is played is never far behind what was told. What goes
  waits with it, or it would go from under what is hung elsewhere (`what_goes_waits_for_room_with_what_was_hung_elsewhere_before_it_went`).
- **Where little is waited for it is sent again after 150 ms however far the other is** (`LATEST_RESEND_OF_A_LITTLE`): a few datagrams said two or
  three times cost nothing, and one lost would else hold up all behind it for half a second.
- **What is waited for is bounded**: parts a reader says it has are checked against their count before anything is
  made for them, no more than 1024 messages ahead are taken, and no more than four of the largest wait at once.
- **A quiet link still speaks** every quarter second, and one heard nothing of for ten seconds is let go
  (`Why::TimedOut`); one that leaves says so, and is heard to (`Why::Closed`). Nobody is left to say it again once it is lost, so it is said
  three times at once (`TIMES_A_GOODBYE_IS_SAID`): unheard, a car drove on for those ten seconds with nobody in it
  (`a_goodbye_is_heard_though_the_network_loses_one_datagram_in_twenty`).
- **Time is given, never read**: `turn(now)` takes in what came, sends what is due and says what happened as `Event`s,
  so tests run on a clock of their own and a frame of a game turns it once.

## A bad network on purpose

Whoever makes a game plays it on one machine, where the way there takes nothing and loses nothing. `Conditions` make a network of it: a delay
each way, a jitter evenly about it, a share lost and a share that comes twice. They stand between an `Endpoint` and its socket (`Road`, `Detour`), so the
handshake, the link, its acknowledgements and all above meet them as they would a real network
(`an_endpoint_measures_the_network_it_was_given_as_it_would_a_real_one`). Nothing of it is told to the other end and nothing sent looks otherwise.

- **What is sent and what is heard is each held back, lost or doubled**, so one end set so is enough, and the way there and back is twice the
  delay. Both ends set so make it twice as bad. What a jitter lets be overtaken comes in another order; a delay alone keeps the order
  (`a_delay_keeps_the_order_and_a_jitter_does_not`).
- **It goes by the time `turn` is given**, so nothing waits and no frame is held up. What is held can go only as a turn is taken, so it goes at the turn nearest to when it is
  due, half a turn early as often as half a turn late: over many datagrams the delay is the one said at any frame rate.
- **`Outages` take all there is, for as long and as often as they say**, whatever share is lost beside them: the first begins `every` after the network was made
  worse and each lasts `each_lasts`, so a test names the very moment
  (`an_outage_takes_all_that_is_sent_or_heard_in_it_and_nothing_before_or_after`). A share loses datagrams one by one and seldom six in a row; a real line drops out whole.
- **It may be changed while it is played over** (`Net::goes_over`): what the network before it held still comes as late as it was to
  (`a_network_changed_while_it_is_played_over_still_gives_what_it_held`).
- **What befalls a datagram is by its number and a seed alone** (`the_same_seed_does_the_same_again_and_another_does_otherwise`). A game has one seed for every run (`SEED_OF_A_BAD_NETWORK`).
- **What is held is bounded**: 4096 datagrams and 4 MB each way, of which strangers have 64, so a flood neither fills it nor parts an endpoint from who it met
  (`what_is_held_is_bounded_under_a_flood_and_strangers_leave_room_for_who_is_known`,
  `strangers_who_flood_an_endpoint_made_worse_neither_fill_it_nor_part_it_from_who_it_met`). What there is no room for is lost, as in a router. A stranger is an address no peer is met
  or being met at, and the cookie it is answered with is held as its own too.
- **An endpoint that goes sends what it still held**, or a goodbye would be lost with it
  (`one_who_leaves_and_is_gone_at_once_is_still_heard_to_over_a_network_made_worse`).
- **None of it is there while it is off**: a datagram goes from and to the socket as it did
  (`a_network_left_as_it_is_sends_every_datagram_at_once_as_it_was_given`).

**`--network` says which**, beside `--hosts`, `--join` or `serve`, by a kind (`Conditions::KINDS`), by numbers as `delay=80,jitter=15,lost=2.5,twice=1,outage=150,every=4000`, or by a kind with numbers of its own
as `far,lost=0`. A game nobody else plays has no network to make worse and refuses it, as it does a jitter past its delay, a delay past two
seconds, a share finer than a tenth of a percent, and an outage of more than a minute or as long as what lies between two.

| Kind | Each way | Jitter | Lost | Twice | What it stands for |
|---|---|---|---|---|---|
| `none` | 0 ms | 0 ms | 0% | 0% | as it is, whatever the settings say |
| `good` | 20 ms | 3 ms | 0.1% | 0% | cables at both ends, a host across a country |
| `poor` | 60 ms | 25 ms | 3% | 0.5% | a crowded wireless network or a telephone, a host on the same continent |
| `far` | 150 ms | 20 ms | 5% | 1% | a host on another continent over a line that loses much |

- **The editor remembers a kind for games that are joined** (`NETWORK`, Network among its settings, `network` in `preferences.toml`), and a flag wins over it. A game that hosts or is
  served does not go by it, for one who hosts and joins on one machine would have it twice. Whoever joins from the
  editor goes over it too, on their end alone, and it is changed there while they play (*Several at play* in `editor.md`).
- **Only a game that is made has it** (`network_played_over`, `making.md`): an export refuses the flag and passes the setting over unless its project says `making_aids`
  (`a_bad_network_is_only_for_a_game_that_is_made_whether_it_is_asked_for_or_remembered`).
- **It is said in the log as a warning**, as one who forgot it would look for a fault in the game.
- **What is measured stands with what scripts watch** (`the_engine_watches`, F7), for each who joined on the host: how long there and back, and how much was lost on the way here.
  The first is how long the answer to any datagram took, the middle one of the last sixteen (`Link::there_and_back`), so with it the wait until the other end next speaks, up to the 50 ms between two tellings. It is
  apart from the round trip that says when to send again, which hears only of what must arrive and takes a guest's few datagrams of that long to learn. Loss is counted among the last 512 numbers heard of, the newest 32 left out as they may still come.
- **Over each kind a game goes on, and what one plays moves at once**
  (`over_every_kind_of_network_the_game_goes_on_and_what_who_joined_plays_moves_at_once`). The tests of `net/tests` that play over a bad network go over this one, at `FOUL` and `FAR_OFF`; their
  `Middle` passes everything on, counts its bytes and keeps the clock.

### Held at any seed

One seed is one night on one line. What a test shows at it says nothing of the next, as a change to how many datagrams are sent meets other losses. So what is told holds at any,
and the tests say so.

- **What a loss can show is tried over several seeds in the suite** (`over_seeds`): the first of them, counted from none, and never ones picked. A test that needs a certain loss to be worth
  anything is a unit test that makes that loss.
- **`LAURUS_SEED_OF_A_BAD_NETWORK=7 cargo nextest run net::tests::` plays all of them over one seed**, which is how one that failed is looked at again.
- **`LAURUS_SEEDS_OF_A_BAD_NETWORK=100 cargo nextest run --run-ignored only every_test_of_the_network` plays every one over as many as one likes**, 32 where none are said, and says each that failed and by
  which (`every_test_of_the_network_holds_over_as_many_seeds_as_one_likes`): some five minutes for 32 on sixteen threads. Whoever changes what is told, when, or how it is shown runs it.
- **One that fails at some seed is a fault of the game until it is shown that the bound is wrong**: that it is of the host's own frames, or shorter than the way there. It is never answered by another seed.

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
- **A grid of tiles is told by its cells and never as text** (`Form`: a part as a table with its grids beside it, `Holds::grid`). A
  `Mirror` keeps the grid itself, whose blocks of 64 a side it shares with the world, so what changed is found by which blocks are
  still the same ones, and what a cell costs does not grow with the map. In a file, a save and the scene as a whole it stays text.
  - **What is told is told against the grid that one was last told** (`ToldTo` keeps it, by the blocks it shares), and it goes on
    `Reliable`, so it is there in order. The sharing does not outlive the wire: bytes name a block by how many are passed
    since the last, and in it runs of one tile and stretches of several, each by how many cells are passed
    (`cells_told_against_a_grid_are_laid_into_it_to_the_last_one`). A cell is some fifteen bytes of a message in any map
    (`a_grid_is_told_by_the_cells_that_changed_and_spelt_by_nobody`,
    `a_cell_and_a_stretch_are_told_in_a_few_bytes_however_large_the_grid_is`).
  - **One of another size**, grown or written whole by a script, is told by its size and against the old one cut or grown to it,
    so what is still where it was is not told again (`a_grid_grown_or_shrunk_keeps_what_is_within_and_hides_nothing_past_its_edges`).
    Tiles that are no grid are told as the text they are
    (`tiles_that_are_no_grid_are_told_as_they_are_written_and_a_grid_again_after_them`).
  - **What a message has no room for is told in the next ones** (`Room`, `packed_within`): 48 KB or 1024 blocks of a map at a time, block by
    block, and what was told so far is what the next is told against, as the world then has it
    (`what_there_is_no_room_for_is_told_piece_by_piece_until_the_grids_are_alike`). So a map of any size is told, where one of
    more than 200 KB of text was not told at all, and who joins is told that is all only once it is
    (`who_joins_late_has_the_whole_of_a_map_no_message_holds_once_they_are_told_the_world`,
    `a_map_painted_grown_shrunk_and_written_whole_over_a_full_link_that_loses_much_ends_as_the_host_has_it`).
  - **What is laid is bounded**, since a few bytes may say many cells: at most `MOST_BLOCKS_LAID_AT_ONCE` blocks by a message, 128 MB,
    and `MOST_BLOCKS_TOLD` in all that is seen, a size past `MOST_TILES`, a block past the last, a cell past the edge of
    its map, a tile that is none, cells for a grid never told and a grid in the scene itself are refused whole with all beside them
    (`cells_that_make_no_sense_are_refused`, `a_grid_laid_where_none_can_be_and_more_tiles_than_may_be_told_are_refused`).
  - **What it costs** (`what_it_costs_to_tell_a_guest_of_a_painted_map`), in release, written and told by the host and read and laid by who joined: a cell
    is 15 bytes in a map of 88 by 8, of 512 a side and of 4096 a side, where as text it was 1.6 KB, 585 KB and 37 MB, and a stretch of twenty by four 23. In the
    largest it takes the host 0.05 ms and them 0.05, where it took 220 and 71; in one of 512 a side 0.02 and 0.01, where it took 5.7 and 0.95. All of the largest painted
    with one tile is 25 KB, 92 ms and 40 ms over four messages, where it was 67 MB, 497 and 379. The largest comes whole in 8 MB where it is made of short runs, and one of
    512 a side in 124 KB.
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
  three seconds. A change to what any message says moves `PROTOCOL`.
- **Then each tells the other what its files hold** (`FilesPlayed`, `Compared`): the scene, its prefabs and its scripts by name
  and eight bytes of a digest of the text, its line ends aside. It is taken where a file is read to be played, so nothing is
  read twice, and told again as more is read (a region's prefab, a script written again), only what is new of it.
  One that both hold otherwise, or another scene, is said in words on both ends (`Differs`: "the script door.rhai is not the
  same there as here") in the log, by `Net::differs` and by the verb `differs`, until it is the same.
  **One may join all the same**: the world and what scripts do in it are the host's and are told, so a difference shows
  only in what a guest works out alone, and refusing would keep two apart over a comment in a script
  (`one_whose_script_is_an_older_one_joins_and_both_are_told_which_file_differs`,
  `two_who_play_the_same_files_are_told_that_nothing_differs`). A file only one has read is not compared, and models and
  pictures are not told of.
- **The host tells each who joined twenty times a second what changed from what that one was told last** (`Teller`,
  `ToldTo`): what comes, changes and goes as the bytes of *A scene over the wire*, on the `Reliable` channel, in
  pieces that each are read whole; what the link has no room for waits and is told as it is then.
- **What is on its way is told apart, and may be lost** (`Moves`): its place to the millimetre and the hundredth of a
  degree, and for a walker what it does, how fast, and which way the wall faces that they climb, hang from or run along
  (`Bearing`), so a figure leans off the right side
  (`who_joined_is_told_which_side_a_wall_is_on_that_another_runs_along`), on the `Unreliable` channel in some twenty bytes. As it stops, its
  exact place is told on the `Reliable` one, once, even where it was told before
  (`what_moves_is_told_as_a_move_and_said_to_rest_once_even_where_it_was_told_before`). Who leads it themselves meanwhile keeps that place for when they
  let it go, since it is not said again. A move too small to be seen
  waits until enough of them are.
- **What it costs**: a market of 157 things of which 36 move was 26 KB at first and 121 KB a second as text; it is 10 KB
  and 11 KB a second sealed and acknowledged, and half of that where most of it is far
  (`a_market_day_is_told_in_a_fraction_of_the_bytes_its_changes_took_as_text`). Of the scenes of `scenes/` with much going on, over ten seconds and sixteen seeds at `FOUL`, who plays is told
  2.7 KB a second in `rubble`, 4.6 in `smash`, 5.2 in `drive`, 5.9 in `crowd` and 7.9 in `yard`, and who only watches 0.5, 3.0, 1.8, 4.5 and 6.6
  (`what_who_joined_is_told_of_the_scenes_with_much_going_on`). Saying the time is 40 bytes of it, 230 at most for who watches a world that stands still: what is lost is made up for by how it is shown,
  and nothing on the `Unreliable` channel is said twice.
- **Who joined shows the host's world 100 ms late** (`MILLISECONDS_BEHIND`), two tellings, on a clock led by the
  host's stamps. So what others move goes evenly between the moments told, and lies as far in the past as the way there takes and a
  tenth of a second (`what_others_move_goes_evenly_between_the_moments_it_is_told_a_little_in_the_past`). What moves faster than
  150 m/s between two of them is put there at once.
  - **The time is told where nothing else is**, with where they stand at every telling to who plays and every quarter second to who only watches
    (`TELLINGS_BETWEEN_THOSE_OF_THE_TIME_ALONE`). In a world where nothing stirs the clock would else go by the one thing told, late by as much as that was held up, and all that came after
    would be shown so much later.
  - **The clock is put right a little every frame** over a second (`HostsClock`), and at once only past half a second or while it has heard the host fewer than ten times and
    finds itself late (`TIMES_HEARD_BEFORE_IT_GOES_EVENLY`): what is heard first may be what was held up longest. Put right by a share at each telling heard, everything that moves went
    a little faster in the one frame and slower in the next (`a_clock_that_is_off_is_put_right_a_little_every_frame_and_never_by_a_leap`).
- **What is told by moments goes along a `Timeline`**: places (`Path`) and the limbs of who lies limp (`Lying`) alike. The 100 ms make up for one datagram lost; two in a row, one time in 400 where one in
  twenty is lost, leave nothing to go toward. They are not made up for by showing the world later still, which everybody would pay for at every moment, but by never leaping:
  - **What is heard of no more goes on as it went for one telling**, and then stands (`what_no_more_is_heard_of_goes_on_for_one_telling_and_then_stands`). What rests goes no further than it was told.
  - **A moment heard once it is past is gone to over one telling** from where the thing is seen, never set
    (`a_moment_heard_once_it_is_past_is_gone_to_evenly_and_never_at_once`). A sure word sent again comes a round trip and a half late, which is every rest told by a datagram that is lost.
  - **What begins to be led is led there over two**, from where it lies here: a figure that goes limp by the pose it had, and what who joined shoved or led as they let it go
    (`what_is_led_here_and_let_go_is_gone_over_to_where_it_was_told`).
- **So is the sea it shows** (`Tides`, `water.md`), and tiles and storms that go by it, on the same late clock, or a boat told would ride waves that are not
  there.
- **What the host tells has the last word there** (`Follower`): a walker told is not walked by the physics of who joined
  (`WalkedApart`), a loose body is led by what is told, what a script there moved goes back, a region neither comes nor
  goes, and what the scene of who joined began with and the host has not is gone once all has been told. Where the host is
  lost it is all let loose again and the game goes on with what was told
  (`when_the_host_is_gone_the_world_of_who_joined_goes_on_by_itself_and_they_walk_in_it`).
- **What a script there writes into a part goes back too, a second after it last wrote it** (`unconfirmed.rs`,
  `MILLISECONDS_THE_HOST_IS_GIVEN_TO_SAY_THE_SAME`) where the host has it otherwise
  (`what_a_script_of_who_joined_writes_alone_goes_back_to_what_the_host_has`). The same script runs on the host, so what both
  write is seen at once and stays (`what_a_script_writes_on_both_is_seen_at_once_and_stays`). The scripts' seam notes each
  write while there is a host (`WhatScriptsWrote`): a field goes back alone, so a clip's seconds go on, and a part put on or
  taken off goes back whole. Only what is still as the script left it goes back, so what the engine or the host changed since
  is let be, and what a script writes every frame stays while it does. Till then the host's next word on that part, which
  may come many times a second as a flipbook goes on, is followed only once it says something new of what was written.
- **Tiles go back cell by cell** (`PaintedHere`), each a second after it was itself painted. What a script of theirs painted alone goes back alone, and what the host
  has painted elsewhere in the map stays (`cells_a_script_of_who_joined_paints_alone_go_back_alone_and_what_the_host_paints_meanwhile_stays`). A
  whole field would have had to be one or the other: every word of the host on any cell took back all that was painted
  here and not yet confirmed, so a trail both paint had a gap a round trip long at each telling
  (`a_trail_the_scripts_of_both_paint_never_has_a_gap_where_who_joined_sees_it`). A cell the host has spoken of since is as it
  says, one painted over again waits anew, and only blocks painted here are kept or compared. A map a script there
  gave another size stays and goes back whole (`a_map_of_another_size_stays_and_goes_back_whole`), as no cell of one is a cell of the other.
- **So does what a verb changes in a part**, as each such verb notes the fields it changed (`a_script_wrote`, `script.md`;
  `what_a_verb_changes_in_a_part_goes_back_as_what_a_script_writes_does`,
  `what_a_verb_does_on_both_stays_from_the_first_though_the_host_tells_of_that_part_all_along`). The state of a mind goes
  back even where the engine turned it since, or a word said to it here alone would turn it for good.
- **And so does what a script there does to a whole entity** (`alone.rs`, `Alone`), after the same second: the seam notes each
  as a `Deed`, and what is to go back is read out of what the host has told (`Seen`), so nothing more is told and the host
  never hears of it.
  - **One taken away comes back** with all told to be below it, by a verb or by `goes_after`; until then what the host tells of it is
    withheld, so it never flashes up where the host takes it away a moment later
    (`what_a_script_of_who_joined_takes_away_alone_comes_back_with_all_below_it`).
  - **One made under an id or brought goes** unless the host told of it too
    (`what_a_script_of_who_joined_makes_alone_goes_and_the_host_never_hears_of_it`), and what the host has elsewhere does not go with
    it (`what_hangs_from_what_goes_does_not_go_with_it_where_the_host_has_it_elsewhere`).
  - **One hung elsewhere or named anew** keeps that and its place until the host says where it hangs, or the second is over
    (`what_a_script_of_who_joined_hangs_elsewhere_or_names_alone_goes_back_to_what_the_host_has`,
    `what_scripts_of_both_take_away_hang_elsewhere_or_name_stays_so_without_a_flicker`). Where the two ways of hanging would
    make a ring, what is theirs lets go first
    (`what_both_hang_from_one_another_never_hangs_from_itself_and_ends_as_the_host_has_it`).
  - **What both bring is one thing**, and so is a mark both leave (*Marks*), though each end counts its own `brought-N` and
    the counts drift apart. Whichever came first, one of the other end from the same file within the second is it, the one hung alike and standing nearest where there are
    several (`Origin`): theirs takes the ids the host gave, and where the host's came first theirs takes its place, so what `bring`
    gave the script stays good (`what_scripts_of_both_bring_is_one_thing_from_first_to_last_though_each_counts_its_own`,
    `each_of_several_brought_on_both_is_the_one_that_stands_where_it_does`,
    `what_is_brought_for_a_moment_on_both_is_not_seen_a_second_time_when_the_host_tells_of_it`). One of theirs from another
    file that has the id the host gave is given another. `make` under an id gives what the host made under it within the second
    before and refuses it only later (`what_scripts_of_both_make_under_one_id_is_one_thing_whoever_made_it_first`).
- **What stays theirs**: all of what shows on their screen (`is_of_the_interface`), so a script may keep a score or bring a label of
  their own (`what_shows_on_the_screen_of_who_joined_alone_stays_theirs`); the walk and the person they play; a part a cutscene
  holds; and what is made with no id, which is told to nobody, each end having its own. `body` and a cutscene's own going are the
  host's by other ways. A script that keeps an entity it brought asks `exists` of it, as what the host never had is gone after the second.
- **What the host tells is not trusted**: what makes no sense is refused whole, said and dropped, the game going on
  (`what_a_host_tells_in_any_bytes_is_followed_or_refused`).
- **Time is given**: `Net` counts what its game was advanced by, so a game under test runs over a network that loses,
  delays and reorders on a clock of its own (*A bad network on purpose*). A tape keeps the steps of who joined and where they were
  looked for, so a host replayed ends where it did
  (`a_host_replayed_from_its_tape_ends_where_it_did_with_who_joined_walking`,
  `a_host_replayed_from_its_tape_ends_where_it_did_with_who_joined_driving_and_dropping_out`). The tape of one who joined keeps what they
  did and not what they were told.
- **A game is hosted for this machine alone where nobody else is meant to come** (`Role::HostsThisMachine`, `Net::on_this_machine`): bound to the loopback address
  and a port the system picks, so no other machine reaches it, and joined by who is handed its `Net` (`Net::that_joins`), which knows its address and its key. Whoever calls a loopback
  address calls from one (`whence_one_calls`). `Net::leaves` says goodbye to all that are met, and `Net::measured` says what `the_engine_watches` shows, for who draws it themselves.
- **Scripts speak through verbs**: `hosts()`, `joined()`, `send(words)` to everyone there (to the host, from one who
  joined), and `heard()`, this frame's words, each a table of `from` (the peer's number, `()` from the host) and
  `says`. Words are at most `MOST_WORDS` bytes. In a game nobody else plays `send` is `Refusal::NotConnected`
  (`a_game_played_by_nobody_else_refuses_to_send_and_hears_nothing`).
- **`laurus serve <scene> [--port n]`** plays a scene, or a project's folder by the scene it opens with
  (`a_projects_folder_is_served_by_the_scene_the_project_opens_with`), headless through a `Scenario` at sixty steps a second (`Server`), its sounds and music counted though nobody hears them (`sound.md`),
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
  (`nothing_near_is_lost_and_nothing_gone_is_kept_however_one_wanders_and_whatever_is_not_sent`), nor where the link has room for little of it.
- **Regions come on the host around whoever joined** (`AlsoLooked`), not only around its own person
  (`a_region_comes_on_the_host_as_who_joined_nears_it_and_is_told_to_them`), headless too.

## Marks

A mark a game leaves (`decals.md`) is an entity with an id, so who joined is told of it as of any other: its part, its place
beside what it hangs from, and that. It lies there where the host has it, on a wall, on a crate that tumbles and on a posed
figure (`a_mark_on_a_wall_a_crate_that_tumbles_and_a_posed_figure_is_seen_where_the_host_has_it`), and on the same piece once
what it lies on breaks (`a_mark_on_a_wall_that_breaks_hangs_from_the_same_piece_for_who_joined`).

- **On a figure it hangs from a grip, and what goes with a joint is told by its joint alone**: its place is the pose's, which each
  end works out for itself, so none is told as it moves, and a mark lies on the arm who joined sees
  (`goes_with_a_joint`).
- **One the scripts of both leave is one**, as what both bring is: of those with the same three pictures the one that hangs
  alike and lies nearest (`Likeness::Mark`). Its size and tint are not asked, as a script may draw them by chance
  (`a_mark_the_scripts_of_both_leave_is_one_from_first_to_last_though_each_counts_its_own`,
  `several_marks_left_at_once_on_both_are_each_the_one_that_lies_nearest`). One left there alone is gone after the second, and
  a grip made for it with it, once nothing hangs there any more
  (`a_mark_a_script_of_who_joined_leaves_alone_goes_and_the_host_never_hears_of_it`).
- **The host alone counts how many are too many.** That one goes is told once, as `goes` of its part; it fades there by itself and
  is gone once it has faded, whatever is heard first (`LeftToFade`), so fading costs one change and not thirty
  (`the_first_marks_fade_there_as_on_the_host_once_there_are_too_many`). Where the word that it fades is lost it is told together with the one that it is
  gone, and gone with that it would go out at once. Where the host is lost who joined counts on
  (`who_joined_counts_the_marks_themselves_once_the_host_is_gone`).
- **Who joins late is told those that live** (`who_joins_late_sees_the_marks_that_live_and_none_twice`).
- **What they cost**: a gun that leaves ten a second takes 1.2 KB of that second, sealed and acknowledged, some 120 bytes each,
  and 1.5 once as many fade and go; a hundred a second take 13
  (`a_gun_that_leaves_ten_marks_a_second_is_told_in_little_more_than_a_kilobyte_of_it`). What the link has no room for waits, as
  all does. Telling a mark by what differs from the one before it was passed over: it would save half a kilobyte a second
  at most, and let a few bytes from a host grow into many parts.

## A figure lying limp

Two machines let one figure fall two ways, so how it falls is told (`limbs.rs`): where its hips are and, for each limb, how
far from them and how turned, 13 bytes a limb, 20 times a second while it falls and once more, surely, as it lies still.
Who joined shows it as late as all else along a `Timeline`, its limbs' bodies laid there (`limbs_lie_as`) so that what walks into them meets
them (`a_figure_struck_on_the_host_falls_evenly_and_lies_the_same_for_who_joined`). Nobody falls or rises there but by the
host's word; the leap of who joined, lying still, is heard by the host. A figure of more than `MOST_LIMBS`, or larger
than a message, falls on each machine by itself.

## How others drive

The wheels of a car and the screw of a boat are no places that are told, so how it is driven is (`driven.rs`): its gear,
its engine's turns, the throttle, how far it is steered, and whether a brake holds it, some eight bytes, while any of it
changes on the `Unreliable` channel and once, surely, as it settles. Who joined works the wheels out from that and from how
far the car is seen to go (`seems_driven`, `physics.md`), as late as all else, and hears its engine by it
(`the_wheels_of_a_car_the_host_drives_turn_and_steer_for_who_joined`,
`the_screw_of_a_boat_the_host_sails_turns_for_who_joined`).

## Tracks in snow

What walks and what drives is shown there, so who joined lays its feet and its ruts themselves, where they see them. All else is told (`net/trodden.rs`):
whatever was laid before they came, once they have the world, and from then on what a loose body leaves they do not move themselves, for a body led there
touches nothing, and what treads too far off to be told of
(`who_joins_is_told_of_the_tracks_laid_in_the_snow_before_they_came`,
`a_loose_body_the_host_leads_leaves_the_track_there_that_it_leaves_here_and_no_other`,
`what_treads_too_far_off_to_be_told_there_leaves_tracks_to_be_found`).

- **A track is some thirty bytes** on the `Reliable` channel under a number of its own, told again as it grows, and laid there as late as the body that leaves it is shown.
- **No more than 256 go in a telling**, so the 4096 there may be take under a second and leave room for the rest
  (`a_great_many_tracks_are_told_a_share_at_a_time_and_each_once_unless_it_was_lost`). Who hears them keeps no more than there may be, and refuses one no
  snow would bear (`a_track_no_snow_would_bear_is_refused`).

## Jolts

A script that hears a press or a blow runs on the host alone, so who joined is told what `jolt` it made (`jolted.rs`): how hard, how long ago, and from where and how
far where it says so, some 40 bytes, once, on the `Reliable` channel. It is felt there as late as all else is shown, with the blast it goes with, and by where their own view stands
(`a_jolt_a_script_makes_on_the_host_alone_is_felt_by_who_joined_as_near_as_they_stand`).

- **One the scripts of both make is felt once**, whichever comes first: of those as hard and of the same reach made within a second the one from nearest
  (`a_jolt_the_scripts_of_both_make_is_felt_once_by_who_joined_whichever_made_it_first`,
  `as_many_jolts_as_the_host_makes_are_felt_where_some_are_made_by_both`).
- **One a script there makes alone stays theirs** (`a_jolt_a_script_of_who_joined_makes_alone_stays_theirs`), as all that shows on their screen.
- **No more is heard than can be felt**: the last 64 of the host, 16 to a message, and none that is over by the time it is told, so who joins late hears of none before.

## Voices

Each hears voices in the language of their own Settings. So that a line is over for all at one moment, who joins tells the host the language they ask for and the host tells each the languages of all, each
as it changes, on the `Reliable` channel (`voiced.rs`, kept in the world as `AlsoHeardIn`); a sound is over with the longest of them (`sound.md`,
`a_line_lasts_as_long_for_whoever_plays_together_though_each_hears_it_in_their_own_language`). A served game hears none of its own and goes by those who joined. A script on the host cannot ask what who
joined hears. A line longer in the language of who joined
rings on there as at the host, past the end of a cutscene and not past a skip
(`a_longer_line_rings_on_at_who_joined_past_the_end_of_a_cutscene_and_not_past_a_skip`).

## Cutscenes

Which cutscene plays, where it is, how fast it goes and how it was over is told on the `Reliable` channel (`rolls.rs`), ahead of
the changes of the same telling so that what it holds is known before they are heard. What it means, and who may skip, is in
`cutscenes.md`. While one plays each who joined is told of what is near its camera too, as the host's regions come for it.

## What is recorded

What a script finds with `recorded` is the host's for who joined (`recorded.rs`, `script.md`): the host tells it whole as they greet, before the
world, and then what changed of it, on the `Reliable` channel. What a script records there is passed over, since `begins` and the rest run on
both ends and only the host's count. Until the host tells it, nothing is recorded, so `begins` of who joins finds nothing. Their own record is
neither read nor written, whatever becomes of the host
(`who_joined_finds_what_the_host_recorded_and_their_own_record_stays_as_it_was`).

## Who joined plays

What one who joined holds is played on the host as a pad at its screen would be, under a number of its own, so a
script written for several at one screen plays over the network as it is
(`a_joiners_press_is_read_by_a_script_on_the_host_under_its_number`).

- **What is sent is each step taken** (`Stepped`): its number, what is held of every action the game asked for, by name
  (`FromAfar`: held or not, how far it leans, and a count of its presses that runs on and wraps), what they do (`Does`: a
  `Wish` of who walks, `Levers` of who drives, or the `Flight` of who looks from the air), and whether they got in, got out
  (`Gets`), landed, or ask to skip a cutscene. The last six go together on
  the `Sequenced` channel each frame, whole each time, so five datagrams in a row may be lost and nothing with them.
- **A step that must be heard is told until it is answered** (`must_be_heard`: one that got in or out, landed or changed gear), and not six times: it goes
  beside the last six, as little as says what it did, until the host says it took that step or one after it (`steps_answered`). What is held is said anew by
  every step after, but these happen once, and a host that missed one would put who joined back where they were. Four at most wait so
  (`MOST_TOLD_UNTIL_HEARD`), the newest. They come before the six and are taken first, so the order of steps stays the order they were taken in, and one whose neighbours are gone
  is walked from where the host last had them
  (`who_gets_in_and_out_while_all_is_lost_on_the_way_is_heard_to_once_it_is_not`, `who_lands_while_all_is_lost_on_the_way_stands_there_on_the_host_once_it_is_not`,
  `who_gets_in_and_out_again_within_one_outage_stands_beside_the_car_on_both_ends`). A queue with no room lets go of the oldest that need not be heard.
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

Who joined would see their own steps a round trip late. So their own machine takes them at once, by the walk and the
wheels the host takes them by, and is put right where the host has it otherwise (`leading.rs`, `riding.rs`, `righting.rs`).

- **`person.player` says which player walks as someone**, 1 unless said. Who joined under a number sits in the eyes
  of the person who has it, and no script need say so; the host asks for as many players as its persons name. Whoever
  has the number walks as them alone: a player at the host's screen who took it with a pad keeps it, and who joins
  after that is given the next one free.
- **A world played by several goes at one pace.** Who joined foresees their own steps by the same clock, so a host whose world
  slowed would drift from everyone in it: `slow_down` does nothing while there is a `Net` and says so by `false`, for the host and
  for who joined (`a_world_played_by_several_goes_at_one_pace_and_says_so_to_who_would_slow_it`).
- **Both ends move them by the same steps**: the host moves the person of one who joined once for each step it takes from
  them and not by its own clock (`walks_alone`), so after step n both have done the same, whatever was late between.
- **The host says where they stand after which step** (`Stood`), exactly, on the `Sequenced` channel at every telling, so one lost is made up for by the next. Who joined looks up
  what they had after that step (`Taken`); the same within a millimetre changes nothing. Else they stand where the host
  says, walk every step since again, and what is seen of it goes over a tenth of a second or so, two metres and more at once
  (`a_small_error_is_put_right_without_a_jump_and_a_large_one_at_once`). So with 100 ms and 5 % lost each way they go the
  frame they press and end where the host has them
  (`who_joined_goes_the_frame_they_press_and_ends_where_the_host_has_them`).
- **A step taken again is a step long and among what stood there then.** What the host says is heard between frames, where the clock
  tells how long the last frame was, so all that is put right is worked out with the time of a step (`as_long_as_a_step`), a walk and a
  drive alike; and a walk meets the loose things they shove where each stood at the step being walked
  again (`with_bodies_met_where_they_stood`), not where it is by now
  (`a_walk_taken_again_meets_what_was_shoved_where_it_stood_and_not_where_it_is`).
- **A script says what else is led by a player in `leads(player, seconds)`**: called every step for each player, hearing
  that player alone, on the host and at once on the machine of who plays. What it moves there, a place or a walker's
  wish, is theirs until two seconds after it was last moved, and is put right as a person is
  (`what_a_script_leads_by_who_plays_moves_for_them_at_once_and_ends_where_the_host_has_it`). At one screen it is a hook
  like another, so a game for several is written once. What it does that is no move (points, a sound) both do; what must
  happen once is done in another hook, or where `joined()` does not hold.
- **Not predicted**: what carries them while no step of theirs comes, and what they shove, with what is tied to it, beyond
  `MOST_SHOVED` things.

### Getting in, driving and flying

- **They get in and out the frame they press, and the host has the last word.** Both ends find the nearest free seat
  themselves, the host reaching a little further since a car may have gone on; `Stood` then says who sits where after each
  step, and one who sits elsewhere there is stood up or sat down as told. So of two who want one seat the first the host
  hears has it (`of_two_who_want_one_seat_the_host_says_who_has_it_and_the_other_stands_where_they_stood`).
- **What they drive is loose where they drive it.** Every loose body told is led there (`ToldLoose` keeps what it is), but
  what is theirs is let loose again and driven by the ordinary step, against what is told of all else. It is theirs from
  sitting down until two seconds after they get out, or until another drives it.
- **It is put right only past what is seen**: 3 cm, half a degree, 0.15 m/s or another gear while it goes, a millimetre once
  it rests. A tighter bound would drive it again at every telling for nothing, as two worlds of rapier with other
  neighbours differ in the last digits. Past it the vehicle alone is driven again from what the host said, over the steps not
  yet answered (`drives_again`), with what it tows, against what stands near it and the loose things the host told beside it, up to
  `MOST_STEPS_DRIVEN_AGAIN`; what is seen of it goes over a tenth of a second, turn and place, and five metres at once
  (`a_car_the_host_has_elsewhere_is_put_right_without_a_jump_while_it_is_driven`).
- **It is driven again as long as either end has it going**, and shifted only where it rests at both. A shift adds how much
  faster the host had it many steps ago, which its tyres have braked away here since; added at every telling, that shook a
  parked car up by a metre (`a_car_of_who_joined_left_against_a_crate_stays_as_still_as_the_host_has_it`).
- **What a vehicle tows is theirs with it** (`driven_and_towed_by`): all that joints tie to what they drive, one after another
  and up to `MOST_TOWED`, however far behind, so a sled on a rope goes the frame it is drawn
  (`a_sled_on_a_rope_behind_a_car_of_who_joined_goes_with_it_at_once_and_ends_where_the_host_has_it`). The host tells of it as
  often as of the vehicle. One of them off is all of them put right, each from where the host has it, by one driving again
  or one shift (`all_are_put_right_on_their_way`): a trailer's place is said from the car, so a car moved without it would pull it
  about by the joint. Easing likewise: what is seen of a trailer goes over from where it stood behind the car as it now
  stands, since the car's own easing carries it
  (`a_trailer_a_car_of_who_joined_tows_is_put_right_with_it_without_a_jump`).
- **In a flat scene it is no other** (`physics.md`, *Driven again*): it goes the frame they drive it, from the side and from above, and is driven again held
  to the plane, its place in depth as it was (`who_joined_drives_a_car_in_a_plane_at_once_and_it_ends_where_the_host_has_it`,
  `a_car_the_host_has_elsewhere_in_a_plane_is_put_right_without_a_jump_while_it_is_driven`). Shifted alone, one that had been over a hill never came to rest.
- **What it costs**: with 150 ms each way 22 steps are unanswered, 1.2 ms a time in release. A course of seven seconds with
  5 % lost needs it three times
  (`who_joined_gets_into_a_car_drives_it_at_once_and_gets_out_where_the_host_has_them`), so at the worst, off at every one of
  twenty tellings a second, it is 24 ms of each second.
- **A step the host lacks costs a car no pause**: unlike a walk it goes on by the host's clock with the hands last held, so
  a late step puts it one step ahead there, once, and it is put right once.
- **One who drops out leaves a car braked to rest** without locking a wheel, and is stood up beside it once it goes slower than
  `METRES_A_SECOND_IT_IS_SAFE_TO_STAND_UP_AT`, its handbrake on; one who comes back before then drives on
  (`who_drops_out_while_driving_leaves_the_car_slowed_to_rest_and_stands_beside_it`).
- **They fly as who plays alone does**: the view is their own, their person stands, and each step says where they look from,
  so the host tells them of what is there. They stand where they land at once, and the host puts them there
  (`who_joined_flies_sees_what_is_there_and_stands_where_they_land_at_once_and_on_the_host`). A host whose project has no
  flight hears none of it (`where_the_host_lets_nobody_fly_who_joined_lands_where_they_stood`).

### What one shoves

- **A loose body they are about to meet is theirs too**: both ends find what is near their person, their vehicle and what
  they already shove (`bodies_about`), and it is let loose where they play until two seconds after. So a crate goes as they
  meet it and ends where the host has it
  (`a_crate_who_joined_shoves_moves_as_they_meet_it_and_ends_where_the_host_has_it`,
  `a_crate_a_car_of_who_joined_runs_into_is_shoved_at_once_and_both_end_where_the_host_has_them`), and in a flat scene alike
  (`a_crate_who_joined_shoves_in_a_plane_moves_as_they_meet_it_and_both_end_where_the_host_has_them`).
- **What is tied to it by joints is theirs with it**, one after another as with what a vehicle tows, on foot as at the wheel
  (`what_is_tied_to_a_crate_who_joined_shoves_goes_as_its_rope_draws_it_and_ends_where_the_host_has_it`). Else what hangs from
  a crate would be carried along by it as if it were stuck to it. All that is met is taken first and what is tied to it after,
  up to `MOST_SHOVED` in all, so a long row is loose at its near end alone
  (`of_a_long_row_tied_together_no_more_goes_at_once_than_what_one_shoves_may_be`). Nothing is looked for or told where nothing is met.
- **It is shifted and never moved again**: how far off it was in place is added to where it is, and how far off in speed only
  where it still goes as it did then. What it has met since has changed its speed here already; added all the same, a
  crate shoved for a few seconds ran ahead and hopped
  (`a_crate_who_joined_shoves_far_neither_hops_nor_runs_ahead_as_it_is_put_right`). Playing a heap of crates again would cost
  what they touch, and would shove them twice.
- **They keep their lead over it at any frame rate**: with 100 ms and 5 % lost each way, shoved for five seconds, it is 0.18 to 0.26 m ahead of
  where the host has it at that moment at 60 and 144 frames a second, 130 to 190 ms of the way it goes, and at 30, where a frame is 5 cm of that way,
  up to 0.35 m, by which packets were lost
  (`a_crate_who_joined_shoves_stays_as_far_ahead_of_the_hosts_at_every_frame_rate`).
- **Who shoves and what they shove wait for each other, and for the host to have caught up** (`who_shoves_and_what`). While no step came, the host's crate slid on
  without them; as it then takes two at once they run into it, and each telling in between has the crate somewhere it will not stay. Put right by every one of them, a crate shoved at
  30 frames a second went to and fro by 9 cm after two datagrams in a row were lost; put right at another telling than who shoves it, it was
  pushed back twice. So neither is until the host took a step for each that passed over two tellings
  (`tells_of_what_is_shoved`), or ten have gone by, and both are then by the same one
  (`a_crate_who_joined_shoves_is_put_right_once_and_not_to_and_fro_after_an_outage`). The host's word is what it was. What a vehicle does goes by the host's
  clock and waits for nothing.
- **What rests is told eight times more seldom** than what goes, and after it, where a message has no room for all.

## Broken input

Every reader here has a target (`fuzzed.rs`, `fuzzing.md`): datagrams and frames are read back as written or refused,
a link given frames of any bytes stays within its bounds, an endpoint given any datagram keeps at most one caller of
it and says nothing, what a rendezvous is asked and told is read back as written, what a host tells is followed or refused
whole, and a greeting, what files hold, what moves, how a figure lies, how others drive, which cutscenes play, what languages voices are heard in, what jolts the view, where one stands, the steps of one who joined and the number a host
tells them are read back as written or refused.
