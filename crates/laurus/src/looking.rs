use laurus_runtime::{
    Around, Event, Key, Nobody, OnShow, Overlay, Overseer, Oversight, Press, Result, Reveal,
};

pub struct Looking {
    shown: Option<OnShow>,
    beside: bool,
}

const fn is_looked_through(shown: OnShow) -> bool {
    !matches!(shown, OnShow::Sketches | OnShow::Solids | OnShow::Sounds)
}

fn gone_through() -> impl Iterator<Item = OnShow> {
    OnShow::all().filter(|shown| is_looked_through(*shown))
}

impl Looking {
    pub fn at(shown: Option<OnShow>) -> Self {
        Self {
            shown: shown.filter(|shown| is_looked_through(*shown)),
            beside: false,
        }
    }

    fn next(&self) -> Option<OnShow> {
        match self.shown {
            None => gone_through().next(),
            Some(shown) => gone_through().skip_while(|next| *next != shown).nth(1),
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
                Key::F3 => self.shown = self.next(),
                _ => self.shown = None,
            }

            if let Some(shown) = self.shown {
                tracing::info!(shown = shown.name(), "{}", shown.said());
            }
        }

        true
    }

    fn reveal(&self) -> Option<Reveal> {
        let reveal = self.shown?.reveal()?;

        Some(Reveal {
            from: if self.beside { 0.5 } else { 0.0 },
            ..reveal
        })
    }
}

impl Overseer for Looking {
    fn oversees(&mut self, mut around: Around<'_>) -> Result<Oversight> {
        let left: Vec<Event> = around
            .events
            .iter()
            .filter(|event| !self.hears(event))
            .cloned()
            .collect();

        if let Some(watched) = &mut around.watched {
            watched.stage.reveals(self.reveal());
            watched
                .stage
                .shows_where_one_walks(self.shown == Some(OnShow::Navigation))?;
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
    use laurus_runtime::{Event, Key, OnShow, Press};

    use super::{Looking, gone_through};

    fn pressed(key: Key) -> Event {
        Event::Key {
            key,
            press: Press::Pressed,
        }
    }

    #[test]
    fn what_is_drawn_over_the_picture_is_not_looked_through() {
        for shown in [OnShow::Sketches, OnShow::Solids, OnShow::Sounds] {
            assert_eq!(Looking::at(Some(shown)).shown, None);
        }
    }

    #[test]
    fn a_key_steps_through_every_aspect_and_back_to_the_picture() {
        let mut looking = Looking::at(None);

        for shown in gone_through() {
            assert!(looking.hears(&pressed(Key::F3)));
            assert_eq!(looking.shown, Some(shown));
            assert_eq!(looking.reveal(), shown.reveal());
        }

        assert!(looking.hears(&pressed(Key::F3)));
        assert_eq!(looking.shown, None);

        looking.hears(&pressed(Key::F3));
        looking.hears(&pressed(Key::F2));

        assert_eq!(looking.reveal().map(|reveal| reveal.from), Some(0.5));

        looking.hears(&pressed(Key::F4));

        assert_eq!(looking.shown, None);
        assert!(!looking.hears(&pressed(Key::F5)));
    }
}
