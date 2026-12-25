---
paths:
  - "crates/laurus-audio/src/talk.rs"
  - "crates/laurus-audio/src/talk/**"
  - "crates/laurus-audio/src/mouth/live.rs"
  - "crates/laurus-pipewire/src/microphone.rs"
  - "crates/laurus-runtime/src/talkover.rs"
  - "crates/laurus-runtime/src/talkover/**"
  - "crates/laurus-runtime/src/net/talk.rs"
  - "crates/laurus-runtime/src/stage/talkover.rs"
  - "crates/laurus-runtime/src/interface/menu/voices.rs"
  - "crates/laurus-editor/src/together.rs"
---

# Voices of those who play together

## Nobody is heard unasked

- **No microphone is opened until the person turns it on**, in the menu, on this machine, for this game
  (`allows_the_microphone_in`: the project's folder, so a game moved elsewhere asks again). Off by default.
- **It is open only while it is allowed, plays with somebody and may be** (`Talking::opens_or_closes`), or while one tries it.
  Turning it off, leaving, the end, and the game behind another window (`MICROPHONE_CLOSES`, on by default) close it that frame.
- **Nothing of a game turns it on or finds it**: its settings are on no `Page`, so `set_setting` and `settings` do not know them;
  the context `TALKING` is left out of `actions` and `bind`, and a project's bindings for it are put back. A script learns by
  `microphone_is_on` that it is allowed, and by `who_speaks` who speaks, no more.
- **While open it is shown** (`Indicator`): a world and an interface of its own, laid last over all, menu and editor included,
  told to a screen reader, in other words and colour while others hear (`MicrophoneShown`). Its words are the engine's English
  ones, never a game's table's, which could blank them. A made-up voice shows nothing.
- **Nothing said or heard is kept**: it passes through `Talkover` within one frame. No log, tape, film, save or crash report has a
  way to it; `TALKING` is passed over by tapes. What is logged is numbers of players and what is amiss.

## Said

- `Microphones` and `Microphone` (`laurus-audio`) are the seam; `laurus-pipewire` fills it, `MadeUpMicrophones` does in tests and
  the editor. What is amiss is a `MicrophoneStands`: the game plays on, the menu says it, and it is tried again every 5 s.
- `Speaking` cuts frames of 20 ms, passes them through the gate where the person speaks without a key, and packs them as Opus, mono,
  24 kbit/s. The gate follows the room's noise, sends two frames from before it opened and stays open 300 ms.
- `SPEAKS` is heard by `Controls` of `Talking`'s own, never entered in the game's. Typing, the console and lost focus let it go.
- Trying oneself (`tries`) loops the packed frames into one's own ears for 10 s and sends none.

## On the way

- `TALK` goes `Unreliable`: player, number of the first frame, then up to `MOST_FRAMES_OF_A_MESSAGE` frames, each by length and whether it
  ends a stretch. No frame is over `MOST_BYTES_OF_A_FRAME`; `is_a_frame` reads the header alone.
- **The host passes frames on as they came**, under the number it knows the sender by, to those who are to hear.
- `Allowance` bounds frames and bytes a second of each speaker, on both ends; what is past it is dropped and logged once.
- No redundancy is sent: neither pure-Rust coder does both ways of it. What is lost is made up and faded.
- `WHO_PLAYS` tells joiners everybody's key, for silencing by key.
- While the menu is open the game stands, but `talk_goes_on_while_the_game_stands` keeps passing voices; other events wait.
- A relay passes them as it does all else (`a_relay_lets_the_voices_of_eight_who_speak_at_once_through`).
- One who speaks costs 2.5 KB/s on average; a host of eight who all speak sends 100 KB/s for it. Packing takes under 1 % of a
  core, unpacking eight 1.5 %, and 30 % where all their lips are worked out (`what_eight_who_speak_at_once_cost`).

## Heard

- `Talkers` unpacks on the thread `laurus-voices`, never the audio's nor the frame's; `Listening` is the buffer of one
  speaker: 4 frames before it begins, up to 12 where frames come unevenly, fewer again once they come evenly. Late ones are dropped, missing ones made up
  for 5 frames and faded.
- A voice is of the group `voices`. The part `talkover` on the whole scene says who hears whom (`heard_by`), whether from the
  head of the speaker's figure (`in_the_world`) and how far (`within`). One without a figure is heard evenly. How far is
  from the listener's ears (`sound.md`), where the host passes on too.
- **The host decides who hears whom** by `mute_voice` and `voice_side`; each listener how loud, by `HowLoud` under the speaker's key in `[voices]`
  of the preferences, never by name, or silences all at once (`SILENCES_EVERYONE`).
- Lips follow the live voice (`LiveMouthing`), only where there is a mouth to move (`lips.md`).

## In the editor

The preference for a game does not count there: *Your microphone* over the host's view allows it until Stop. Whoever joined
speaks with a made-up voice from the menu over their view.
