use std::{
    fmt::Write,
    path::{Path, PathBuf},
};

use laurus_asset::write_whole;
use laurus_platform::Icon;

use crate::{
    error::{Error, Result},
    icon::icon_of,
    project::Opened,
    screen::APPLICATION,
};

pub const ICONS: &str = "icons";

const UNNAMED: &str = "Laurus";
const SIDES_OF_ICONS: [u32; 13] = [16, 22, 24, 32, 36, 48, 64, 72, 96, 128, 192, 256, 512];
const SPECIAL_IN_AN_ARGUMENT: &str = " \t\n\"'\\><~|&;$*?#()`%";
const ESCAPED_IN_QUOTES: &str = "\"`$\\";

fn text_of(path: &Path) -> Result<&str> {
    path.to_str().ok_or_else(|| Error::NotText {
        path: path.to_owned(),
    })
}

fn as_a_value(text: &str) -> String {
    let mut value = String::with_capacity(text.len());

    for letter in text.chars() {
        match letter {
            '\\' => value.push_str("\\\\"),
            '\n' => value.push_str("\\n"),
            '\t' => value.push_str("\\t"),
            '\r' => value.push_str("\\r"),
            other if other.is_control() => {}
            other => value.push(other),
        }
    }

    value
}

fn as_an_argument(path: &str) -> String {
    let doubled = path.replace('%', "%%");

    if !path.contains(|letter| SPECIAL_IN_AN_ARGUMENT.contains(letter)) {
        return doubled;
    }

    let mut argument = String::with_capacity(doubled.len() + 2);

    argument.push('"');

    for letter in doubled.chars() {
        if ESCAPED_IN_QUOTES.contains(letter) {
            argument.push('\\');
        }

        argument.push(letter);
    }

    argument.push('"');

    argument
}

pub fn desktop_entry(name: &str, program: &Path, icon: &Path) -> Result<String> {
    let program = text_of(program)?;
    let icon = text_of(icon)?;
    let name = if name.trim().is_empty() {
        UNNAMED
    } else {
        name
    };

    let mut entry = String::from("[Desktop Entry]\n");

    for (key, value) in [
        ("Type", "Application".to_owned()),
        ("Version", "1.5".to_owned()),
        ("Name", as_a_value(name)),
        ("Exec", as_a_value(&as_an_argument(program))),
        ("TryExec", as_a_value(program)),
        ("Icon", as_a_value(icon)),
        ("Terminal", "false".to_owned()),
        ("Categories", "Game;".to_owned()),
        ("StartupWMClass", APPLICATION.to_owned()),
    ] {
        writeln!(entry, "{key}={value}").ok();
    }

    Ok(entry)
}

fn straight(covered: &[[u8; 4]]) -> Vec<u8> {
    let undone = |part: u8, alpha: u8| {
        ((u32::from(part) * 255 + u32::from(alpha) / 2) / u32::from(alpha)).min(255) as u8
    };

    covered
        .iter()
        .flat_map(|&[red, green, blue, alpha]| {
            if alpha == 0 {
                [0; 4]
            } else {
                [
                    undone(red, alpha),
                    undone(green, alpha),
                    undone(blue, alpha),
                    alpha,
                ]
            }
        })
        .collect()
}

fn encoded(icon: &Icon) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();

    let mut encoder = png::Encoder::new(&mut bytes, icon.side(), icon.side());

    encoder.set_color(png::ColorType::Rgba);

    encoder
        .write_header()
        .and_then(|mut writer| {
            writer.write_image_data(&straight(icon.covered()))?;
            writer.finish()
        })
        .map_err(|source| Error::EncodingAnIcon {
            source: Box::new(source),
        })?;

    Ok(bytes)
}

fn of_usual_sides(icons: Vec<Icon>) -> Vec<Icon> {
    let usual: Vec<Icon> = icons
        .iter()
        .filter(|icon| SIDES_OF_ICONS.contains(&icon.side()))
        .cloned()
        .collect();

    if usual.is_empty() { icons } else { usual }
}

pub fn icons_written(opened: &Opened, into: &Path) -> Result<Vec<PathBuf>> {
    let icons = of_usual_sides(icon_of(Some(opened)));

    let mut written = Vec::new();

    for icon in &icons {
        let path = into.join(ICONS).join(format!("{0}x{0}.png", icon.side()));

        write_whole(&path, &[&encoded(icon)?]).map_err(|source| Error::Asset { source })?;

        written.push((icon.side(), path));
    }

    written.sort();

    if written.is_empty() {
        return Err(Error::NoIconToWrite {
            folder: into.to_owned(),
        });
    }

    Ok(written.into_iter().map(|(_, path)| path).collect())
}

pub fn entry_written(opened: &Opened, into: &Path, program: &Path) -> Result<Vec<PathBuf>> {
    let mut written = icons_written(opened, into)?;

    let largest = written.last().ok_or_else(|| Error::NoIconToWrite {
        folder: into.to_owned(),
    })?;
    let entry = desktop_entry(&opened.project.name, program, largest)?;

    let path = program.with_extension("desktop");

    write_whole(&path, &[entry.as_bytes()]).map_err(|source| Error::Asset { source })?;

    written.push(path);

    Ok(written)
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, io::Cursor, path::Path};

    use laurus_platform::Icon;

    use super::{desktop_entry, encoded, straight};

    fn unescaped(value: &str) -> String {
        let mut letters = value.chars();
        let mut text = String::new();

        while let Some(letter) = letters.next() {
            if letter != '\\' {
                text.push(letter);

                continue;
            }

            match letters.next() {
                Some('n') => text.push('\n'),
                Some('t') => text.push('\t'),
                Some('r') => text.push('\r'),
                Some(other) => text.push(other),
                None => {}
            }
        }

        text
    }

    fn parsed(entry: &str) -> BTreeMap<String, String> {
        let mut lines = entry.lines();

        assert_eq!(lines.next(), Some("[Desktop Entry]"));

        lines
            .map(|line| {
                let (key, value) = line.split_once('=').expect("a key and a value");

                (key.to_owned(), unescaped(value))
            })
            .collect()
    }

    fn arguments_of(command: &str) -> Vec<String> {
        let mut letters = command.chars();
        let mut arguments = Vec::new();
        let mut current: Option<String> = None;
        let mut is_quoted = false;

        while let Some(letter) = letters.next() {
            match letter {
                '"' => {
                    is_quoted = !is_quoted;
                    current.get_or_insert_default();
                }

                '\\' if is_quoted => {
                    current
                        .get_or_insert_default()
                        .push(letters.next().expect("a letter after the backslash"));
                }

                '%' if letters.clone().next() == Some('%') => {
                    letters.next();
                    current.get_or_insert_default().push('%');
                }

                ' ' if !is_quoted => arguments.extend(current.take()),
                other => current.get_or_insert_default().push(other),
            }
        }

        arguments.extend(current);

        arguments
    }

    #[test]
    fn a_desktop_entry_names_the_program_and_icon_as_a_reader_of_the_spec_finds_them() {
        let program = Path::new("/home/me/my games/100% $fun \"1\"/a-game");
        let icon = Path::new("/home/me/my games/100% $fun \"1\"/icons/256x256.png");

        let entry = desktop_entry("A Game: of mine", program, icon).expect("an entry");
        let keys = parsed(&entry);

        assert_eq!(keys["Type"], "Application");
        assert_eq!(keys["Name"], "A Game: of mine");
        assert_eq!(keys["Terminal"], "false");
        assert_eq!(keys["Categories"], "Game;");
        assert_eq!(keys["StartupWMClass"], "laurus");
        assert_eq!(keys["TryExec"], program.to_str().expect("text"));
        assert_eq!(keys["Icon"], icon.to_str().expect("text"));
        assert_eq!(
            arguments_of(&keys["Exec"]),
            [program.to_str().expect("text")]
        );
    }

    #[test]
    fn a_name_that_says_nothing_is_the_engines_and_one_with_lines_stays_on_one() {
        let program = Path::new("/a/game");
        let icon = Path::new("/a/icon.png");

        let nameless = parsed(&desktop_entry(" ", program, icon).expect("an entry"));
        let broken = parsed(&desktop_entry("one\ntwo\\", program, icon).expect("an entry"));

        assert_eq!(nameless["Name"], "Laurus");
        assert_eq!(broken["Name"], "one\ntwo\\");
    }

    #[test]
    fn a_path_that_is_no_text_is_refused() {
        use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

        let program = Path::new(OsStr::from_bytes(b"/a/\xff"));

        assert!(desktop_entry("A", program, Path::new("/a/icon.png")).is_err());
    }

    #[test]
    fn an_icon_is_written_as_straight_colour_where_it_is_held_as_covered() {
        let covered = [[100, 50, 0, 200], [0, 0, 0, 0], [255, 255, 255, 255]];

        assert_eq!(
            straight(&covered),
            [128, 64, 0, 200, 0, 0, 0, 0, 255, 255, 255, 255]
        );

        let icon = Icon::of(1, vec![[100, 50, 0, 200]]).expect("an icon");
        let bytes = encoded(&icon).expect("a picture");
        let mut reader = png::Decoder::new(Cursor::new(bytes))
            .read_info()
            .expect("a picture");

        let mut pixels = vec![0; reader.output_buffer_size().expect("a size")];

        reader.next_frame(&mut pixels).expect("a frame");

        assert_eq!(pixels, [128, 64, 0, 200]);
    }
}
