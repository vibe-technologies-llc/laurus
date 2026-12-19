use laurus_runtime::{
    Around, Aspect, Event, Key, Nobody, Overlay, Overseer, Oversight, Press, Result, Reveal,
};

pub struct Looking {
    aspect: Option<Aspect>,
    beside: bool,
}

impl Looking {
    pub const fn at(aspect: Option<Aspect>) -> Self {
        Self {
            aspect,
            beside: false,
        }
    }

    fn next(&self) -> Option<Aspect> {
        match self.aspect {
            None => Aspect::ALL.first().copied(),

            Some(shown) => Aspect::ALL
                .into_iter()
                .skip_while(|aspect| *aspect != shown)
                .nth(1),
        }
    }

    fn hears(&mut self, event: &Event) -> bool {
        let Event::Key {
            key: key @ (Key::F2 | Key::F3 | Key::F4),
            press,
        } = event
        else {
            return false;
        };

        if *press == Press::Pressed {
            match key {
                Key::F2 => self.beside = !self.beside,
                Key::F3 => self.aspect = self.next(),
                _ => self.aspect = None,
            }

            if let Some(aspect) = self.aspect {
                tracing::info!(aspect = aspect.name(), "{}", aspect.said());
            }
        }

        true
    }

    fn reveal(&self) -> Option<Reveal> {
        self.aspect.map(|aspect| Reveal {
            aspect,
            from: if self.beside { 0.5 } else { 0.0 },
        })
    }
}

impl Overseer for Looking {
    fn oversees(&mut self, mut around: Around<'_>) -> Result<Oversight> {
        let left: Vec<Event> = around
            .events
            .iter()
            .filter(|event| !self.hears(event))
            .copied()
            .collect();

        if let Some(watched) = &mut around.watched {
            watched.stage.reveals(self.reveal());
        }

        Nobody.oversees(Around {
            events: &left,
            ..around
        })
    }

    fn overlay(&self) -> Option<Overlay<'_>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use laurus_runtime::{Aspect, Event, Key, Press};

    use super::Looking;

    fn pressed(key: Key) -> Event {
        Event::Key {
            key,
            press: Press::Pressed,
        }
    }

    #[test]
    fn a_key_steps_through_every_aspect_and_back_to_the_picture() {
        let mut looking = Looking::at(None);

        for aspect in Aspect::ALL {
            assert!(looking.hears(&pressed(Key::F3)));
            assert_eq!(looking.reveal().map(|reveal| reveal.aspect), Some(aspect));
        }

        assert!(looking.hears(&pressed(Key::F3)));
        assert_eq!(looking.reveal(), None);

        looking.hears(&pressed(Key::F3));
        looking.hears(&pressed(Key::F2));

        assert_eq!(looking.reveal().map(|reveal| reveal.from), Some(0.5));

        looking.hears(&pressed(Key::F4));

        assert_eq!(looking.reveal(), None);
        assert!(!looking.hears(&pressed(Key::F5)));
    }
}
