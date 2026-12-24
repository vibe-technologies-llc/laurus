use std::collections::BTreeSet;

use laurus_scene::Id;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picked {
    pub chosen: BTreeSet<Id>,
    pub foremost: Option<Id>,
}

impl Picked {
    pub fn chooses(&mut self, id: &Id, adds: bool) -> bool {
        if !adds {
            self.chosen.clear();
        } else if self.chosen.remove(id) {
            if self.foremost.as_ref() == Some(id) {
                self.foremost = self.chosen.last().cloned();
            }

            return false;
        }

        self.chosen.insert(id.clone());
        self.foremost = Some(id.clone());

        true
    }

    pub fn chooses_all(&mut self, ids: BTreeSet<Id>, adds: bool) {
        if !adds {
            self.chosen.clear();
        }

        self.foremost = ids.first().cloned().or(self.foremost.take());
        self.chosen.extend(ids);
        self.foremost = self.foremost.take().filter(|id| self.chosen.contains(id));
    }

    pub fn chooses_nothing(&mut self) {
        self.chosen.clear();
        self.foremost = None;
    }

    pub fn is_called(&mut self, id: &Id, anew: &Id) {
        self.chosen.remove(id);
        self.chosen.insert(anew.clone());
        self.foremost = Some(anew.clone());
    }

    pub fn keeps(&mut self, is_there: impl Fn(&Id) -> bool) {
        self.chosen.retain(is_there);

        if self
            .foremost
            .as_ref()
            .is_none_or(|id| !self.chosen.contains(id))
        {
            self.foremost = self.chosen.last().cloned();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use laurus_scene::Id;

    use super::Picked;

    fn id(text: &str) -> Id {
        Id::new(text).expect("an id")
    }

    #[test]
    fn one_chosen_again_while_adding_is_let_go_and_another_becomes_the_foremost() {
        let mut picked = Picked::default();

        picked.chooses(&id("a"), false);
        picked.chooses(&id("b"), true);

        assert_eq!(picked.foremost, Some(id("b")));
        assert!(!picked.chooses(&id("b"), true));
        assert_eq!(picked.foremost, Some(id("a")));
        assert_eq!(picked.chosen, BTreeSet::from([id("a")]));
    }

    #[test]
    fn what_is_gone_is_let_go_and_what_is_called_anew_stays_chosen() {
        let mut picked = Picked::default();

        picked.chooses_all(BTreeSet::from([id("a"), id("b")]), false);
        picked.is_called(&id("a"), &id("z"));

        assert_eq!(picked.chosen, BTreeSet::from([id("b"), id("z")]));

        picked.keeps(|one| *one == id("b"));

        assert_eq!(picked.foremost, Some(id("b")));

        picked.chooses_nothing();

        assert_eq!(picked, Picked::default());
    }
}
