use std::fmt;

use bevy_ecs::world::World;
use laurus_scene::{Registry, Unpacked, Wire};

use crate::mods::{MOST_MODS, ModsPlayed, Named};

pub const PROTOCOL: u32 = 23;

const LONGEST_OF_A_NAME: usize = u8::MAX as usize;
const BYTES_OF_A_DIGEST: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Greeting {
    protocol: u32,
    parts: u64,
    stay: u32,
    mods: Vec<ModTold>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ModTold {
    named: Named,
    digest: [u8; BYTES_OF_A_DIGEST],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffersIn {
    pub name: String,
    pub theirs: Option<String>,
    pub ours: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unlike {
    Protocol { theirs: u32, ours: u32 },
    Parts,
    Mods(Vec<DiffersIn>),
    Garbled,
}

impl fmt::Display for Unlike {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Protocol { theirs, ours } if theirs > ours => write!(
                formatter,
                "they play a newer release, which speaks version {theirs} where {ours} is spoken here"
            ),

            Self::Protocol { theirs, ours } => write!(
                formatter,
                "they play an older release, which speaks version {theirs} where {ours} is spoken here"
            ),

            Self::Parts => {
                formatter.write_str("their game knows other parts than this one, so it is another")
            }

            Self::Mods(differ) => {
                formatter.write_str("they play with other mods:")?;

                for DiffersIn { name, theirs, ours } in differ {
                    let release = |release: &Option<String>| match release.as_deref() {
                        None => "not played".to_owned(),
                        Some("") => "played".to_owned(),
                        Some(release) => format!("release {release}"),
                    };

                    write!(
                        formatter,
                        " {name} ({} there, {} here)",
                        release(theirs),
                        release(ours)
                    )?;
                }

                Ok(())
            }

            Self::Garbled => formatter.write_str("they greet in no way that is known here"),
        }
    }
}

fn mods_in(told: &mut Unpacked<'_>) -> Option<Vec<ModTold>> {
    let count = usize::from(told.byte().ok()?);

    if count > MOST_MODS {
        return None;
    }

    (0..count)
        .map(|_| {
            let mut text = || {
                let bytes = usize::from(told.byte().ok()?);

                str::from_utf8(told.taken(bytes).ok()?).ok()
            };

            let (name, release) = (text()?, text()?);

            Some(ModTold {
                named: Named::said(name, release)?,
                digest: told.taken(BYTES_OF_A_DIGEST).ok()?.try_into().ok()?,
            })
        })
        .collect()
}

fn differ(theirs: &[ModTold], ours: &[ModTold]) -> Vec<DiffersIn> {
    let release = |some: &[ModTold], name: &str| {
        some.iter()
            .find(|one| one.named.name == name)
            .map(|one| one.named.release.clone())
    };
    let are_in_another_order =
        theirs.len() == ours.len() && theirs.iter().all(|one| ours.contains(one));

    let mut names: Vec<&str> = theirs
        .iter()
        .filter(|one| are_in_another_order || !ours.contains(one))
        .chain(ours.iter().filter(|one| !theirs.contains(one)))
        .map(|one| one.named.name.as_str())
        .collect();

    names.sort_unstable();
    names.dedup();
    names
        .into_iter()
        .map(|name| DiffersIn {
            name: name.to_owned(),
            theirs: release(theirs, name),
            ours: release(ours, name),
        })
        .collect()
}

impl Greeting {
    pub fn of(registry: &Registry, played: Option<&ModsPlayed>) -> Self {
        let mods = played
            .map(ModsPlayed::all)
            .unwrap_or_default()
            .iter()
            .filter_map(|one| {
                Some(ModTold {
                    named: one.named.clone(),
                    digest: one.digest?,
                })
            })
            .take(MOST_MODS)
            .collect();

        Self {
            protocol: PROTOCOL,
            parts: Wire::of(registry).digest(),
            stay: 0,
            mods,
        }
    }

    pub fn of_the_game_in(world: &World) -> Self {
        Self::of(
            world.resource::<Registry>(),
            world.get_resource::<ModsPlayed>(),
        )
    }

    pub const fn in_stay(mut self, stay: u32) -> Self {
        self.stay = stay;

        self
    }

    pub fn stay_told_in(theirs: &[u8]) -> Option<u32> {
        let mut theirs = Unpacked(theirs);

        theirs.whole().ok()?;
        theirs.long().ok()?;
        theirs.whole().ok()
    }

    pub fn written(&self) -> Vec<u8> {
        let mut written = [
            self.protocol.to_le_bytes().as_slice(),
            self.parts.to_le_bytes().as_slice(),
            self.stay.to_le_bytes().as_slice(),
            &[u8::try_from(self.mods.len()).unwrap_or(u8::MAX)],
        ]
        .concat();

        for ModTold { named, digest } in &self.mods {
            for text in [&named.name, &named.release] {
                let text = &text.as_bytes()[..text.len().min(LONGEST_OF_A_NAME)];

                written.push(text.len() as u8);
                written.extend(text);
            }

            written.extend(digest);
        }

        written
    }

    pub fn unlike(&self, theirs: &[u8]) -> Option<Unlike> {
        let mut theirs = Unpacked(theirs);

        let Ok(protocol) = theirs.whole() else {
            return Some(Unlike::Garbled);
        };

        if protocol != self.protocol {
            return Some(Unlike::Protocol {
                theirs: protocol,
                ours: self.protocol,
            });
        }

        match theirs.long() {
            Ok(parts) if parts != self.parts => return Some(Unlike::Parts),
            Ok(_) => {}
            Err(_) => return Some(Unlike::Garbled),
        }

        if theirs.whole().is_err() {
            return Some(Unlike::Garbled);
        }

        let Some(theirs) = mods_in(&mut theirs) else {
            return Some(Unlike::Garbled);
        };

        (theirs != self.mods).then(|| Unlike::Mods(differ(&theirs, &self.mods)))
    }
}

#[cfg(test)]
mod tests {
    use laurus_scene::Registry;

    use super::{DiffersIn, Greeting, PROTOCOL, Unlike};
    use crate::{
        game::Game,
        mods::{ModsPlayed, Named, PlayedMod},
    };

    #[test]
    fn one_of_another_release_or_of_other_parts_is_told_apart_by_what_they_greet_with() {
        let ours = Greeting::of(Game::default().registry(), None);
        let newer = [
            (PROTOCOL + 1).to_le_bytes().as_slice(),
            b"what only that release knows",
        ]
        .concat();
        let other = Greeting::of(&Registry::default(), None).written();

        let unlike = ours.unlike(&newer);

        let later = ours.clone().in_stay(9).written();

        assert_eq!(ours.unlike(&ours.written()), None);
        assert_eq!(ours.unlike(&later), None);
        assert_eq!(Greeting::stay_told_in(&later), Some(9));
        assert_eq!(Greeting::stay_told_in(&later[..14]), None);
        assert_eq!(
            unlike,
            Some(Unlike::Protocol {
                theirs: PROTOCOL + 1,
                ours: PROTOCOL
            })
        );
        assert!(unlike.is_some_and(|unlike| unlike.to_string().contains("newer release")));
        assert_eq!(ours.unlike(&other), Some(Unlike::Parts));
        assert_eq!(ours.unlike(&[1]), Some(Unlike::Garbled));
        assert_eq!(ours.unlike(&other[..6]), Some(Unlike::Garbled));
    }

    fn played(mods: &[(&str, &str, Option<u8>)]) -> ModsPlayed {
        let mods = mods
            .iter()
            .map(|(name, release, digest)| PlayedMod {
                named: Named::said(name, release).expect("a name"),
                digest: digest.map(|digest| [digest; 32]),
                ..PlayedMod::default()
            })
            .collect();

        ModsPlayed::of(mods, Vec::new())
    }

    #[test]
    fn one_who_plays_with_other_mods_is_told_apart_by_their_names_on_either_side() {
        let registry = Registry::default();
        let greets = |mods| Greeting::of(&registry, Some(&played(mods)));

        let ours = greets(&[("Camp", "1.0", Some(1)), ("Gates", "", Some(2))]);
        let alike = greets(&[
            ("Camp", "1.0", Some(1)),
            ("New music", "3", None),
            ("Gates", "", Some(2)),
        ]);
        let theirs = greets(&[("Camp", "1.1", Some(3))]);
        let turned = greets(&[("Gates", "", Some(2)), ("Camp", "1.0", Some(1))]);
        let differs = |name: &str, theirs: Option<&str>, ours: Option<&str>| DiffersIn {
            name: name.to_owned(),
            theirs: theirs.map(str::to_owned),
            ours: ours.map(str::to_owned),
        };

        assert_eq!(ours.unlike(&alike.written()), None);
        assert_eq!(
            ours.unlike(&theirs.written()),
            Some(Unlike::Mods(vec![
                differs("Camp", Some("1.1"), Some("1.0")),
                differs("Gates", None, Some("")),
            ]))
        );
        assert_eq!(
            theirs.unlike(&ours.written()),
            Some(Unlike::Mods(vec![
                differs("Camp", Some("1.0"), Some("1.1")),
                differs("Gates", Some(""), None),
            ]))
        );
        assert!(matches!(
            ours.unlike(&turned.written()),
            Some(Unlike::Mods(differ)) if differ.len() == 2
        ));
        assert!(matches!(
            Greeting::of(&registry, None).unlike(&ours.written()),
            Some(Unlike::Mods(_))
        ));
        assert_eq!(ours.unlike(&ours.written()[..30]), Some(Unlike::Garbled));
    }
}
