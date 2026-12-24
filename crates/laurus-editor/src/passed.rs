use laurus_platform::{Button as PointerButton, Event, Key, Press};

#[derive(Default)]
pub struct Passed {
    keys: Vec<Key>,
    buttons: Vec<PointerButton>,
}

impl Passed {
    pub fn on(
        &mut self,
        events: &[Event],
        (passes, with_escape): (bool, bool),
        ends: bool,
    ) -> Vec<Event> {
        let mut heard = Vec::new();

        for event in events {
            let is_passed = match event {
                Event::Focused(_) | Event::Resized { .. } => true,

                Event::Key { key: Key::F5, .. } => false,

                Event::Key {
                    key: Key::Escape, ..
                } => passes && with_escape,

                Event::Key {
                    key,
                    press: Press::Pressed,
                } if passes => {
                    self.keys.push(*key);

                    true
                }

                Event::PointerButton {
                    button,
                    press: Press::Pressed,
                } if passes => {
                    self.buttons.push(*button);

                    true
                }

                _ => passes,
            };

            if is_passed {
                heard.push(event.clone());
            }
        }

        if ends {
            heard.extend(self.keys.drain(..).map(|key| Event::Key {
                key,
                press: Press::Released,
            }));
            heard.extend(self.buttons.drain(..).map(|button| Event::PointerButton {
                button,
                press: Press::Released,
            }));
        }

        heard
    }
}
