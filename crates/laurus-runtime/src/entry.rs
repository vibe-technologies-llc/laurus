use std::{
    fmt::Write,
    fs, io,
    path::{Path, PathBuf},
};

use laurus_asset::{files, write_whole};
use laurus_platform::Icon;

use crate::{
    error::{Error, Result},
    export::{GAME, words_of},
    icon::icon_of,
    project::Opened,
    screen::APPLICATION,
};

pub const ICONS: &str = "icons";

const UNNAMED: &str = "Laurus";
const IDS_BEGIN: &str = "laurus.game.";
const NAMELESS_ID: &str = "game";
const HEX_DIGITS_TELLING_NAMES_APART: usize = 8;
const APPLICATIONS: &str = "applications";
const THEME_OF_ICONS: &str = "hicolor";
const ICONS_OF_APPLICATIONS: &str = "apps";
const KIND_OF_AN_ENTRY: &str = "desktop";
const SIDES_OF_ICONS: [u32; 13] = [16, 22, 24, 32, 36, 48, 64, 72, 96, 128, 192, 256, 512];
const SPECIAL_IN_AN_ARGUMENT: &str = " \t\n\"'\\><~|&;$*?#()`%";
const ESCAPED_IN_QUOTES: &str = "\"`$\\";
const HEADER_OF_AN_ENTRY: &str = "[Desktop Entry]\n";
const LARGEST_ENTRY_LOOKED_AT: u64 = 1 << 16;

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

pub(crate) fn id_of(name: &str) -> String {
    let words = words_of(name);
    let plain: Vec<String> = words
        .split('-')
        .map(|word| word.chars().filter(char::is_ascii_alphanumeric).collect())
        .filter(|word: &String| !word.is_empty())
        .collect();

    let is_whole = plain.join("-") == words;
    let mut last = if plain.is_empty() {
        NAMELESS_ID.to_owned()
    } else {
        plain.join("_")
    };

    if !is_whole {
        let digest = blake3::hash(words.as_bytes()).to_hex();

        write!(last, "_{}", &digest[..HEX_DIGITS_TELLING_NAMES_APART]).ok();
    }

    if last.starts_with(|letter: char| letter.is_ascii_digit()) {
        last.insert(0, '_');
    }

    format!("{IDS_BEGIN}{last}")
}

pub(crate) fn is_an_id_of_a_game(word: &str) -> bool {
    word.starts_with(IDS_BEGIN)
}

pub(crate) fn desktop_entry(
    name: &str,
    comment: Option<&str>,
    program: &Path,
    icon: &str,
) -> Result<String> {
    let text = text_of(program)?;
    let is_unnameable = text
        .chars()
        .any(|letter| letter == '=' || letter.is_control() && !"\t\n\r".contains(letter));

    if is_unnameable {
        return Err(Error::PathNoEntryCanName {
            path: program.to_owned(),
        });
    }

    let name = if name.trim().is_empty() {
        UNNAMED
    } else {
        name
    };
    let comment = comment.map(|comment| ("Comment", as_a_value(comment)));

    let mut entry = String::from(HEADER_OF_AN_ENTRY);

    for (key, value) in [
        ("Type", "Application".to_owned()),
        ("Version", "1.5".to_owned()),
        ("Name", as_a_value(name)),
    ]
    .into_iter()
    .chain(comment)
    .chain([
        ("Exec", as_a_value(&as_an_argument(text))),
        ("TryExec", as_a_value(text)),
        ("Icon", as_a_value(icon)),
        ("Terminal", "false".to_owned()),
        ("Categories", "Game;".to_owned()),
        ("StartupWMClass", APPLICATION.to_owned()),
    ]) {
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

fn pictures_of_the_icons(opened: &Opened) -> Vec<(u32, Icon)> {
    let mut icons: Vec<(u32, Icon)> = of_usual_sides(icon_of(Some(opened)))
        .into_iter()
        .map(|icon| (icon.side(), icon))
        .collect();

    icons.sort_by_key(|(side, _)| *side);

    icons
}

fn square(side: u32) -> String {
    format!("{side}x{side}")
}

pub(crate) fn icons_written(opened: &Opened, into: &Path) -> Result<Vec<PathBuf>> {
    let mut written = Vec::new();

    for (side, icon) in pictures_of_the_icons(opened) {
        let path = into.join(ICONS).join(format!("{}.png", square(side)));

        write_whole(&path, &[&encoded(&icon)?]).map_err(|source| Error::Asset { source })?;

        written.push(path);
    }

    if written.is_empty() {
        return Err(Error::NoIconToWrite {
            folder: into.to_owned(),
        });
    }

    Ok(written)
}

fn removed_if_there(path: &Path, removed: &mut Vec<PathBuf>) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => {
            removed.push(path.to_owned());

            Ok(())
        }

        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(())
        }

        Err(source) => Err(Error::RemovingTheEntry {
            path: path.to_owned(),
            source,
        }),
    }
}

fn entry_of(data_home: &Path, id: &str) -> PathBuf {
    data_home
        .join(APPLICATIONS)
        .join(format!("{id}.{KIND_OF_AN_ENTRY}"))
}

fn icon_in_the_theme(data_home: &Path, side: u32, id: &str) -> PathBuf {
    data_home
        .join(ICONS)
        .join(THEME_OF_ICONS)
        .join(square(side))
        .join(ICONS_OF_APPLICATIONS)
        .join(format!("{id}.png"))
}

fn icons_taken_out(data_home: &Path, id: &str, removed: &mut Vec<PathBuf>) -> Result<()> {
    let theme = data_home.join(ICONS).join(THEME_OF_ICONS);
    let reading = |source| Error::ReadingAFolder {
        path: theme.clone(),
        source,
    };

    let sizes = match fs::read_dir(&theme) {
        Ok(sizes) => sizes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(reading(error)),
    };
    let mut found = Vec::new();

    for size in sizes {
        found.push(
            size.map_err(reading)?
                .path()
                .join(ICONS_OF_APPLICATIONS)
                .join(format!("{id}.png")),
        );
    }

    found.sort();

    for path in found {
        removed_if_there(&path, removed)?;
    }

    Ok(())
}

fn game_beside(program: &Path) -> Result<Opened> {
    let folder = program.parent().unwrap_or(Path::new(""));
    let pack = folder.join(GAME);

    if !pack.is_file() {
        return Err(Error::NoGameBesideTheProgram {
            folder: folder.to_owned(),
        });
    }

    Opened::at(&pack)
}

pub fn entry_installed(program: &Path, data_home: &Path) -> Result<Vec<PathBuf>> {
    let opened = game_beside(program)?;
    let id = id_of(&opened.project.name);
    let icons = pictures_of_the_icons(&opened);

    let Some(&(largest, _)) = icons.last() else {
        return Err(Error::NoIconToWrite {
            folder: data_home.to_owned(),
        });
    };

    let named_by = if SIDES_OF_ICONS.contains(&largest) {
        id.clone()
    } else {
        text_of(&icon_in_the_theme(data_home, largest, &id))?.to_owned()
    };
    let entry = desktop_entry(
        &opened.project.name,
        opened.project.summary.as_deref(),
        program,
        &named_by,
    )?;

    icons_taken_out(data_home, &id, &mut Vec::new())?;

    let mut written = Vec::new();

    for (side, icon) in &icons {
        let path = icon_in_the_theme(data_home, *side, &id);

        write_whole(&path, &[&encoded(icon)?]).map_err(|source| Error::Asset { source })?;

        written.push(path);
    }

    let path = entry_of(data_home, &id);

    write_whole(&path, &[entry.as_bytes()]).map_err(|source| Error::Asset { source })?;

    written.push(path);

    Ok(written)
}

pub fn entry_removed(program: &Path, data_home: &Path) -> Result<Vec<PathBuf>> {
    let id = id_of(&game_beside(program)?.project.name);

    let mut removed = Vec::new();

    removed_if_there(&entry_of(data_home, &id), &mut removed)?;
    icons_taken_out(data_home, &id, &mut removed)?;

    Ok(removed)
}

fn is_an_entry_of_ours(path: &Path) -> bool {
    let is_small = files::bytes_of(path).is_ok_and(|bytes| bytes <= LARGEST_ENTRY_LOOKED_AT);

    is_small
        && files::read_to_string(path).is_ok_and(|entry| {
            entry.starts_with(HEADER_OF_AN_ENTRY)
                && entry
                    .lines()
                    .any(|line| line == format!("StartupWMClass={APPLICATION}"))
        })
}

pub(crate) fn entry_left_by_an_earlier_export_removed(program: &Path) -> Result<()> {
    let path = program.with_extension(KIND_OF_AN_ENTRY);

    if !is_an_entry_of_ours(&path) {
        return Ok(());
    }

    fs::remove_file(&path).map_err(|source| Error::RemovingWhatIsStale { path, source })
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, io::Cursor, path::Path};

    use laurus_platform::Icon;

    use super::{desktop_entry, encoded, id_of, straight};
    use crate::error::Error;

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

        let icon_text = icon.to_str().expect("text");

        let entry = desktop_entry("A Game: of mine", Some("100%\nfun"), program, icon_text)
            .expect("an entry");
        let keys = parsed(&entry);

        assert_eq!(keys["Type"], "Application");
        assert_eq!(keys["Name"], "A Game: of mine");
        assert_eq!(keys["Comment"], "100%\nfun");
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

        let nameless = parsed(&desktop_entry(" ", None, program, "a").expect("an entry"));
        let broken = parsed(&desktop_entry("one\ntwo\\", None, program, "a").expect("an entry"));

        assert_eq!(nameless["Name"], "Laurus");
        assert!(!nameless.contains_key("Comment"));
        assert_eq!(broken["Name"], "one\ntwo\\");
    }

    #[test]
    fn a_path_that_is_no_text_is_refused() {
        use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

        let program = Path::new(OsStr::from_bytes(b"/a/\xff"));

        assert!(desktop_entry("A", None, program, "a").is_err());
    }

    #[test]
    fn a_path_the_specification_keeps_from_an_entry_is_refused() {
        for program in ["/a=b/game", "/a\u{1}b/game"] {
            let refused = desktop_entry("A", None, Path::new(program), "a");

            assert!(
                matches!(refused, Err(Error::PathNoEntryCanName { .. })),
                "{program}"
            );
        }
    }

    #[test]
    fn a_game_has_an_id_of_plain_letters_that_tells_names_apart() {
        assert_eq!(id_of("A Game: of mine"), "laurus.game.a_game_of_mine");
        assert_eq!(id_of("2048"), "laurus.game._2048");
        assert_eq!(id_of(""), "laurus.game.game");

        for name in ["Żaba", "庭", "庭園"] {
            let id = id_of(name);

            assert!(
                id.bytes()
                    .all(|letter| letter.is_ascii_alphanumeric() || b"._".contains(&letter)),
                "{id}"
            );
        }

        assert_ne!(id_of("庭"), id_of("庭園"));
        assert_ne!(id_of("Żaba"), id_of("aba"));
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
