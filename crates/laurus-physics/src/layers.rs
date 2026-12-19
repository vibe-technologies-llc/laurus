use rapier3d_f64::prelude::{Group, InteractionGroups, InteractionTestMode};

const MOST_NAMED: usize = 31;
const ON_NONE: Group = Group::GROUP_1;

#[derive(Debug, Default)]
pub struct Layers {
    names: Vec<String>,
}

fn named_in(text: &str) -> impl Iterator<Item = &str> {
    text.split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

fn bit(index: usize) -> Group {
    Group::from_bits_truncate(1 << (index + 1))
}

impl Layers {
    fn known(&self, name: &str) -> Option<Group> {
        self.names.iter().position(|known| known == name).map(bit)
    }

    fn told_of(&mut self, name: &str) -> Option<Group> {
        if let Some(known) = self.known(name) {
            return Some(known);
        }

        if self.names.len() >= MOST_NAMED {
            tracing::warn!(
                name,
                most = MOST_NAMED,
                "there are more layers than can be told apart; this one is as if it were not named"
            );

            return None;
        }

        self.names.push(name.to_owned());

        Some(bit(self.names.len() - 1))
    }

    pub fn of(&mut self, layer: &str, passes: &str) -> InteractionGroups {
        let is_on = named_in(layer)
            .filter_map(|name| self.told_of(name))
            .reduce(|one, other| one | other)
            .unwrap_or(ON_NONE);
        let passes = named_in(passes)
            .filter_map(|name| self.told_of(name))
            .fold(Group::NONE, |one, other| one | other);

        InteractionGroups::new(is_on, !passes, InteractionTestMode::And)
    }

    pub fn past(&self, layers: &str) -> InteractionGroups {
        let past = named_in(layers)
            .filter_map(|name| self.known(name))
            .fold(Group::NONE, |one, other| one | other);

        InteractionGroups::new(Group::ALL, !past, InteractionTestMode::And)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_meet_unless_either_passes_the_other() {
        let mut layers = Layers::default();

        let plain = layers.of("", "");
        let ghost = layers.of("ghosts", "people, ghosts");
        let person = layers.of("people", "");

        assert!(plain.test(plain));
        assert!(plain.test(ghost));
        assert!(plain.test(person));
        assert!(!ghost.test(person));
        assert!(!person.test(ghost));
        assert!(!ghost.test(ghost));
        assert!(person.test(person));
        assert!(!layers.past("ghosts").test(ghost));
        assert!(layers.past("ghosts, nobody").test(person));
    }

    #[test]
    fn a_layer_too_many_is_as_if_it_were_not_named() {
        let mut layers = Layers::default();

        for name in 0..MOST_NAMED {
            layers.of(&name.to_string(), "");
        }

        assert_eq!(layers.of("one more", ""), layers.of("", ""));
        assert_ne!(layers.of("30", ""), layers.of("", ""));
    }
}
