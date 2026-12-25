use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MicrophoneStands {
    IsOpening,
    IsOpen,
    NoServer,
    NoneIsThere,
    IsNotThere,
    IsRefused,
    IsGone,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MicrophoneNamed {
    pub name: String,
    pub said: String,
}

pub trait Microphone: Send {
    fn stands(&self) -> MicrophoneStands;

    fn hears(&mut self, passed: Duration, into: &mut Vec<f32>);
}

pub trait Microphones: Send + Sync {
    fn there(&self) -> Vec<MicrophoneNamed>;

    fn opens(&self, named: Option<&str>) -> Box<dyn Microphone>;
}

impl MicrophoneStands {
    pub const fn is_amiss(self) -> bool {
        !matches!(self, Self::IsOpening | Self::IsOpen)
    }
}
