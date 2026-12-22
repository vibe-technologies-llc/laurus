use std::fs;

use bevy_ecs::{change_detection::Tick, component::ComponentId, entity::Entity, world::World};

const SAYS_OF_THIS_PROCESS: &str = "/proc/self/status";
const RESIDENT: &str = "VmRSS:";
const A_KILOBYTE: u64 = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldBesides {
    Motions,
    Heights,
    Sounds,
    Parts,
    Solids,
    Scripts,
    Interface,
}

impl HeldBesides {
    pub const ALL: [Self; 7] = [
        Self::Motions,
        Self::Heights,
        Self::Sounds,
        Self::Parts,
        Self::Solids,
        Self::Scripts,
        Self::Interface,
    ];
}

fn bytes_of_a_part(world: &World, part: ComponentId) -> usize {
    world
        .components()
        .get_info(part)
        .map_or(0, |info| info.layout().size() + 2 * size_of::<Tick>())
}

pub fn bytes_of_the_parts(world: &World) -> u64 {
    world
        .archetypes()
        .iter()
        .map(|kind| {
            let parts: usize = kind
                .components()
                .iter()
                .map(|part| bytes_of_a_part(world, *part))
                .sum();

            u64::from(kind.len()) * (size_of::<Entity>() + parts) as u64
        })
        .sum()
}

fn resident_in(status: &str) -> Option<u64> {
    let said = status
        .lines()
        .find_map(|line| line.strip_prefix(RESIDENT))?
        .trim()
        .strip_suffix("kB")?;

    said.trim().parse::<u64>().ok()?.checked_mul(A_KILOBYTE)
}

pub fn resident() -> Option<u64> {
    resident_in(&fs::read_to_string(SAYS_OF_THIS_PROCESS).ok()?)
}

#[cfg(test)]
mod tests {
    use bevy_ecs::{component::Component, world::World};

    use super::{bytes_of_the_parts, resident, resident_in};

    #[derive(Component)]
    struct Heavy(#[expect(dead_code, reason = "it is only weighed")] [u8; 4096]);

    #[test]
    fn what_is_resident_is_read_from_what_the_system_says_of_this_process() {
        assert_eq!(
            resident_in("VmPeak:\t 9 kB\nVmRSS:\t  2048 kB\nThreads:\t1\n"),
            Some(2 << 20)
        );
        assert_eq!(resident_in("VmRSS:\t many kB\n"), None);
        assert_eq!(resident_in("Threads:\t1\n"), None);
        assert!(resident().is_some_and(|bytes| bytes > 1 << 20));
    }

    #[test]
    fn the_parts_of_a_world_weigh_what_its_entities_were_given() {
        let mut world = World::new();

        let before = bytes_of_the_parts(&world);

        for _ in 0..64 {
            world.spawn(Heavy([0; 4096]));
        }

        let grew = bytes_of_the_parts(&world) - before;

        assert!((64 * 4096..65 * 4096).contains(&grew), "{grew}");
    }
}
