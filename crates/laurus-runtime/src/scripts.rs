use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    sync::mpsc::Receiver,
};

use bevy_ecs::world::{Mut, World};
use laurus_asset::files;
use laurus_input::Player;
use laurus_scene::Registry;
use laurus_script::{Hook, Scripts, files_used_by};

use crate::{
    error::{Error, Result},
    roots::Roots,
    verbs::{THE_POINTER, THE_WHEEL},
    watch::{Eye, Watcher},
};

const MOST_BYTES_OF_A_SCRIPT: u64 = 1 << 20;

pub fn scripting(registry: &Registry, scripts: &Scripts) -> String {
    let mut text = String::from("a script is called with\n");

    for hook in Hook::ALL {
        writeln!(text, "  {}({})", hook.name(), hook.takes().join(", ")).ok();
    }

    text.push_str("\nand can call\n");

    for verb in scripts.verbs() {
        writeln!(text, "  {verb}").ok();
    }

    writeln!(
        text,
        "\nkeys are keys and buttons by their names, with commas between; alone, {THE_POINTER} is how far the\n\
         pointer is pushed and {THE_WHEEL} how many notches it turns, which toward and along answer"
    )
    .ok();
    writeln!(
        text,
        "\na player is a number from 1 to {}, the first having the keyboard and the mouse; whoever joins pressed a\n\
         button of a pad nobody had, and what names no player is of all of them",
        Player::LAST.number()
    )
    .ok();
    text.push_str("\nan entity has id, name, parent, children, and the parts\n");

    for part in registry.parts() {
        writeln!(text, "  {}", part.name).ok();

        for field in part.fields {
            writeln!(text, "    {field}").ok();
        }
    }

    text
}

pub struct ScriptFiles {
    roots: Roots,
    eye: Eye,
    written_again: Receiver<String>,
}

impl ScriptFiles {
    pub fn within(roots: Roots, watcher: &Watcher) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            roots,
            eye,
            written_again,
        }
    }

    fn text(&self, file: &str) -> Result<String> {
        let path = self.roots.found(file)?;
        let reading = |source| Error::ReadingAScript {
            path: path.clone(),
            source,
        };

        let bytes = files::bytes_of(&path).map_err(reading)?;

        if bytes > MOST_BYTES_OF_A_SCRIPT {
            return Err(Error::ScriptTooLarge { path, bytes });
        }

        files::read_to_string(&path).map_err(reading)
    }

    pub fn with_all_they_use<'a>(
        &self,
        files: impl IntoIterator<Item = &'a str>,
    ) -> BTreeMap<String, String> {
        let mut texts = BTreeMap::new();
        let mut reached: Vec<String> = files.into_iter().map(str::to_owned).collect();

        while let Some(file) = reached.pop() {
            if !texts.contains_key(&file)
                && let Ok(text) = self.text(&file)
            {
                reached.extend(files_used_by(&text));
                texts.insert(file, text);
            }
        }

        texts
    }

    fn bring(&self, file: &str, scripts: &mut Scripts) {
        self.eye.on(file);

        let read = self.text(file).and_then(|text| {
            scripts
                .read(file, &text)
                .map_err(|source| Error::Script { source })
        });

        match read {
            Ok(()) => tracing::info!(file, "read a script"),

            Err(error) => {
                scripts.is_missing(file);
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    file,
                    "a script is left out until it is written again"
                );
            }
        }
    }

    pub fn bring_what_is_asked_for(&mut self, world: &mut World) {
        let written_again: BTreeSet<String> = self.written_again.try_iter().collect();

        for file in &written_again {
            self.bring(file, &mut world.resource_mut::<Scripts>());
        }

        loop {
            let wanted =
                world.resource_scope(|world, scripts: Mut<'_, Scripts>| scripts.not_read(world));

            if wanted.is_empty() {
                return;
            }

            for file in &wanted {
                self.bring(file, &mut world.resource_mut::<Scripts>());
            }
        }
    }
}
