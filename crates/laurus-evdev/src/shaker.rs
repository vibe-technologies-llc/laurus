use std::{
    error,
    fs::OpenOptions,
    io,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender, channel},
    thread::Builder,
};

use evdev::{Device, FFEffect, FFEffectData, FFEffectKind, FFReplay, FFTrigger};
use laurus_platform::Rumble;

const SHAKES_A_PAD: &str = "laurus-rumble";

pub struct Shaker {
    tells: Sender<Rumble>,
}

fn strength(share: f32) -> u16 {
    (share.clamp(0.0, 1.0) * f32::from(u16::MAX)).round() as u16
}

fn effect_of(rumble: Rumble) -> FFEffectData {
    let length = rumble.lasts.min(Rumble::LONGEST).as_millis().max(1);

    FFEffectData {
        direction: 0,
        trigger: FFTrigger::default(),
        replay: FFReplay {
            length: length as u16,
            delay: 0,
        },
        kind: FFEffectKind::Rumble {
            strong_magnitude: strength(rumble.low),
            weak_magnitude: strength(rumble.high),
        },
    }
}

fn shakes(path: &Path, told: &Receiver<Rumble>) -> io::Result<()> {
    let file = OpenOptions::new().read(true).write(true).open(path)?;

    let mut device = Device::from_fd(file.into())?;
    let mut effect: Option<FFEffect> = None;

    while let Ok(first) = told.recv() {
        let rumble = told.try_iter().last().unwrap_or(first);

        if rumble.is_nothing() {
            if let Some(effect) = &mut effect {
                effect.stop()?;
            }

            continue;
        }

        let effect = match &mut effect {
            Some(effect) => {
                effect.update(effect_of(rumble))?;
                effect
            }

            None => effect.insert(device.upload_ff_effect(effect_of(rumble))?),
        };

        effect.play(1)?;
    }

    Ok(())
}

impl Shaker {
    pub fn of(path: PathBuf) -> io::Result<Self> {
        let (tells, told) = channel();

        let shaking = move || {
            if let Err(error) = shakes(&path, &told) {
                tracing::info!(
                    error = &error as &dyn error::Error,
                    device = %path.display(),
                    "a pad is played with and does not rumble"
                );
            }
        };

        Builder::new()
            .name(SHAKES_A_PAD.to_owned())
            .spawn(shaking)?;

        Ok(Self { tells })
    }

    pub fn shake(&self, rumble: Rumble) {
        self.tells.send(rumble).ok();
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use evdev::FFEffectKind;
    use laurus_platform::Rumble;

    use super::{Shaker, effect_of};

    #[test]
    fn a_pad_that_may_not_be_written_to_is_shaken_in_vain() {
        let shaker = Shaker::of(PathBuf::from("/dev/input/none-of-these")).expect("a thread");

        for _ in 0..3 {
            shaker.shake(Rumble::new(1.0, 1.0, 1.0));
        }
    }

    #[test]
    fn a_rumble_is_told_to_the_kernel_in_its_own_numbers() {
        let effect = effect_of(Rumble::new(1.0, 0.5, 0.25));

        assert_eq!(effect.replay.length, 250);
        assert_eq!(
            effect.kind,
            FFEffectKind::Rumble {
                strong_magnitude: 65_535,
                weak_magnitude: 32_768,
            }
        );
        assert_eq!(
            effect_of(Rumble::new(1.0, 1.0, 900.0)).replay.length,
            30_000
        );
        assert_eq!(effect_of(Rumble::new(1.0, 1.0, 1e-6)).replay.length, 1);
    }
}
