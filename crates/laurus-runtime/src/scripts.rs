use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

use bevy_ecs::world::World;
use laurus_scene::Registry;
use laurus_script::{Hook, Scripts};

use crate::{
    error::{Error, Result},
    stage::found,
};

const MOST_BYTES_OF_A_SCRIPT: u64 = 1 << 20;
const LOOKS_AGAIN_EVERY: Duration = Duration::from_millis(500);

pub fn scripting(registry: &Registry, scripts: &Scripts) -> String {
    let mut text = String::from("a script is called with\n");

    for hook in Hook::ALL {
        writeln!(text, "  {}({})", hook.name(), hook.takes().join(", ")).ok();
    }

    text.push_str("\nand can call\n");

    for verb in scripts.verbs() {
        writeln!(text, "  {verb}").ok();
    }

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
    roots: [PathBuf; 2],
    written: BTreeMap<String, Option<SystemTime>>,
    looked: Instant,
}

impl ScriptFiles {
    pub fn within(roots: [&Path; 2]) -> Self {
        Self {
            roots: roots.map(Path::to_owned),
            written: BTreeMap::new(),
            looked: Instant::now(),
        }
    }

    fn path(&self, file: &str) -> Result<PathBuf> {
        found(file, self.roots.each_ref().map(PathBuf::as_path))
    }

    fn when_written(&self, file: &str) -> Option<SystemTime> {
        fs::metadata(self.path(file).ok()?).ok()?.modified().ok()
    }

    fn text(&self, file: &str) -> Result<String> {
        let path = self.path(file)?;
        let reading = |source| Error::ReadingAScript {
            path: path.clone(),
            source,
        };

        let bytes = fs::metadata(&path).map_err(reading)?.len();

        if bytes > MOST_BYTES_OF_A_SCRIPT {
            return Err(Error::ScriptTooLarge { path, bytes });
        }

        fs::read_to_string(&path).map_err(reading)
    }

    fn bring(&mut self, file: String, scripts: &mut Scripts) {
        let written = self.when_written(&file);

        let read = self.text(&file).and_then(|text| {
            scripts
                .read(&file, &text)
                .map_err(|source| Error::Script { source })
        });

        match read {
            Ok(()) => tracing::info!(file, "read a script"),

            Err(error) => {
                scripts.is_missing(&file);
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    file,
                    "a script is left out until it is written again"
                );
            }
        }

        self.written.insert(file, written);
    }

    pub fn bring_what_is_asked_for(&mut self, world: &mut World) {
        let mut wanted =
            world.resource_scope(|world, scripts: bevy_ecs::world::Mut<'_, Scripts>| {
                scripts.not_read(world)
            });

        if self.looked.elapsed() >= LOOKS_AGAIN_EVERY {
            self.looked = Instant::now();
            wanted.extend(
                self.written
                    .iter()
                    .filter(|(file, written)| self.when_written(file) != **written)
                    .map(|(file, _)| file.clone()),
            );
        }

        if wanted.is_empty() {
            return;
        }

        let mut scripts = world.resource_mut::<Scripts>();

        for file in wanted {
            self.bring(file, &mut scripts);
        }
    }
}
