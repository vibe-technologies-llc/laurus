use laurus_audio::{MOST_SPEAKERS, Seat, Speakers};
use pipewire::spa::sys;

pub const POSITION: &str = "audio.position";

const CHANNEL_OF: [(Seat, &str, u32); 10] = [
    (Seat::Alone, "MONO", sys::SPA_AUDIO_CHANNEL_MONO),
    (Seat::FrontLeft, "FL", sys::SPA_AUDIO_CHANNEL_FL),
    (Seat::FrontRight, "FR", sys::SPA_AUDIO_CHANNEL_FR),
    (Seat::Centre, "FC", sys::SPA_AUDIO_CHANNEL_FC),
    (Seat::Low, "LFE", sys::SPA_AUDIO_CHANNEL_LFE),
    (Seat::RearLeft, "RL", sys::SPA_AUDIO_CHANNEL_RL),
    (Seat::RearRight, "RR", sys::SPA_AUDIO_CHANNEL_RR),
    (Seat::SideLeft, "SL", sys::SPA_AUDIO_CHANNEL_SL),
    (Seat::SideRight, "SR", sys::SPA_AUDIO_CHANNEL_SR),
    (Seat::RearCentre, "RC", sys::SPA_AUDIO_CHANNEL_RC),
];

pub fn channel_of(seat: Seat) -> u32 {
    CHANNEL_OF
        .into_iter()
        .find(|(known, ..)| *known == seat)
        .map_or(sys::SPA_AUDIO_CHANNEL_UNKNOWN, |(_, _, channel)| channel)
}

pub fn described(positions: &str) -> Option<Speakers> {
    let seats: Vec<Seat> = positions
        .split(|part: char| !part.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(|part| {
            CHANNEL_OF
                .into_iter()
                .find(|(_, name, _)| *name == part)
                .map_or(Seat::Elsewhere, |(seat, ..)| seat)
        })
        .collect();
    let one_is_known = seats
        .iter()
        .any(|seat| !matches!(seat, Seat::Elsewhere | Seat::Low));

    (one_is_known && seats.len() <= MOST_SPEAKERS).then(|| Speakers::seated(&seats))
}

#[cfg(test)]
mod tests {
    use laurus_audio::{Seat, Speakers};

    use super::described;

    #[test]
    fn speakers_are_known_by_where_the_server_says_they_stand() {
        let around = [
            Seat::FrontLeft,
            Seat::FrontRight,
            Seat::Centre,
            Seat::Low,
            Seat::SideLeft,
            Seat::SideRight,
        ];

        assert_eq!(described("FL,FR"), Some(Speakers::default()));
        assert_eq!(
            described("[ FL, FR, FC, LFE, SL, SR ]"),
            Some(Speakers::seated(&around))
        );
        assert_eq!(described("AUX0,AUX1"), None);
        assert_eq!(described(""), None);
        assert_eq!(described(&"FL,".repeat(40)), None);
    }
}
