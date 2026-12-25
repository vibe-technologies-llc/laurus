use std::sync::Arc;

use glam::DVec3;

use super::{at, everywhere, heard, playing, steepest, tone};
use crate::{Clip, Fade, Mixer, Piece, RATE, desk_and_mixer};

const HERTZ: f32 = 100.0;
const A_SECOND: usize = RATE as usize;

fn steady(seconds: f32) -> Arc<Clip> {
    let frames = (RATE as f32 * seconds) as usize;

    Arc::new(Clip::of(RATE, 1, vec![0.5; frames]).expect("a clip"))
}

fn faded(to: f32, over: f32) -> Fade {
    Fade { now: 1.0, to, over }
}

fn settled(clip: &Arc<Clip>) -> (crate::Desk, Mixer, crate::VoiceId) {
    let (desk, mut mixer, voice) = playing(clip, true, everywhere());

    heard(&mut mixer, A_SECOND / 4, 2);

    (desk, mixer, voice)
}

fn filled_in_blocks_of(mixer: &mut Mixer, block: usize, frames: usize) -> Vec<f32> {
    let mut samples = vec![0.0; frames * 2];

    samples
        .chunks_mut(block * 2)
        .for_each(|chunk| mixer.fill(chunk));
    samples.into_iter().step_by(2).collect()
}

#[test]
fn a_fade_goes_in_a_straight_line_for_as_long_as_it_is_said() {
    let (mut desk, mut mixer, voice) = settled(&steady(1.0));
    let loud = heard(&mut mixer, 64, 2)[0][0];

    desk.hear(voice, everywhere().faded(faded(0.0, 1.0)));

    let fading = heard(&mut mixer, A_SECOND + A_SECOND / 10, 2);

    assert!((fading[0][A_SECOND / 4] / loud - 0.75).abs() < 0.01);
    assert!((fading[0][A_SECOND / 2] / loud - 0.5).abs() < 0.01);
    assert!(fading[0][A_SECOND - 100] > 0.0);
    assert!(fading[0][A_SECOND + 100].abs() < 1e-6);
}

#[test]
fn a_fade_is_the_same_at_any_block_size() {
    let fades = |block| {
        let (mut desk, mut mixer, voice) = settled(&tone(RATE, HERTZ, 1.0));

        desk.hear(voice, everywhere().faded(faded(0.2, 0.3)));
        filled_in_blocks_of(&mut mixer, block, A_SECOND / 2)
    };
    let by_one = fades(1);

    for block in [7, 64, 480, 4096] {
        assert_eq!(by_one, fades(block), "{block}");
    }
}

#[test]
fn a_fade_cut_short_goes_on_from_where_it_stood_without_a_step() {
    let (mut desk, mut mixer, voice) = settled(&steady(1.0));
    let loud = heard(&mut mixer, 64, 2)[0][0];

    desk.hear(voice, everywhere().faded(faded(0.0, 0.5)));

    let mut all = heard(&mut mixer, A_SECOND / 4, 2)[0].clone();

    desk.hear(voice, everywhere().faded(faded(1.0, 0.0)));
    all.extend(&heard(&mut mixer, A_SECOND / 100, 2)[0]);
    desk.hear(voice, everywhere().faded(faded(0.0, 0.0)));
    all.extend(&heard(&mut mixer, A_SECOND / 10, 2)[0]);

    let steps = steepest(&[all.clone()]);

    assert!(steps < loud / 400.0, "{steps} of {loud}");
    assert!((all[A_SECOND / 4 - 1] / loud - 0.5).abs() < 0.01);
    assert!(all.last().is_some_and(|last| last.abs() < 1e-6));
}

#[test]
fn a_voice_begun_part_way_through_a_fade_begins_as_quiet() {
    let (mut desk, mut mixer) = desk_and_mixer();
    let quiet = everywhere().faded(Fade {
        now: 0.25,
        to: 0.25,
        over: 0.0,
    });

    desk.begin(&Piece::Clip(steady(1.0)), 0.0, true, quiet)
        .expect("a voice");

    let begun = heard(&mut mixer, A_SECOND / 4, 2);

    let (mut desk, mut mixer) = desk_and_mixer();

    desk.begin(&Piece::Clip(steady(1.0)), 0.0, true, everywhere())
        .expect("a voice");

    let loud = heard(&mut mixer, A_SECOND / 4, 2);
    let at_last = begun[0][A_SECOND / 4 - 1] / loud[0][A_SECOND / 4 - 1];

    assert!((at_last - 0.25).abs() < 0.01, "{at_last}");
    assert!(
        begun[0]
            .iter()
            .zip(&loud[0])
            .all(|(one, other)| one <= other)
    );
}

#[test]
fn going_to_a_place_fades_the_old_one_out_as_the_new_one_comes_in() {
    let clip = tone(RATE, HERTZ, 1.0);
    let how = at(DVec3::NEG_Z, 1.0);

    let (mut desk, mut mixer, voice) = playing(&clip, true, how);

    heard(&mut mixer, A_SECOND / 4, 2);

    let mut before = heard(&mut mixer, 1000, 2)[0].clone();

    let usual = steepest(&[before.clone()]);

    desk.leave(voice);
    desk.begin(&Piece::Clip(clip), 0.625, true, how)
        .expect("a voice");
    before.extend(&heard(&mut mixer, A_SECOND / 10, 2)[0]);

    let steps = steepest(&[before]);

    assert!(steps < usual * 1.6, "{steps} against {usual}");
}
