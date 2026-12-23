use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
};

use crate::error::{Error, Result};

pub const VOCABULARY: &str = "laurus";
const SOURCE: &str = "slang";
const MOST_FILES: usize = 64;
const MOST_BYTES_OF_A_FILE: usize = 1 << 20;
const BRING_IN_ANOTHER_FILE: [&str; 6] = [
    "import",
    "__import",
    "__include",
    "include",
    "include_next",
    "embed",
];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Word(String),
    Text(String),
    Sign(char),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Placed {
    token: Token,
    line: u32,
    opens_a_line: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    Module,
    Path,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Asked {
    named: String,
    by: By,
    line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sources {
    pub main: PathBuf,
    pub files: BTreeMap<PathBuf, String>,
}

fn tokens_of(text: &str) -> Vec<Placed> {
    let mut letters = text.chars().peekable();
    let mut tokens = Vec::new();
    let mut line = 1;
    let mut opens_a_line = true;

    while let Some(letter) = letters.next() {
        let begun = line;

        let token = match letter {
            '\n' => {
                line += 1;
                opens_a_line = true;

                continue;
            }

            '\\' if letters.peek() == Some(&'\n') => {
                letters.next();
                line += 1;

                continue;
            }

            '/' if letters.peek() == Some(&'/') => {
                while letters.next_if(|letter| *letter != '\n').is_some() {}

                continue;
            }

            '/' if letters.peek() == Some(&'*') => {
                let mut before = ' ';

                letters.next();

                for letter in letters.by_ref() {
                    line += u32::from(letter == '\n');

                    if before == '*' && letter == '/' {
                        break;
                    }

                    before = letter;
                }

                continue;
            }

            '"' | '\'' => {
                let mut held = String::new();

                while let Some(within) = letters.next_if(|within| *within != '\n') {
                    match within {
                        '\\' => held.extend(letters.next_if(|within| *within != '\n')),
                        within if within == letter => break,
                        within => held.push(within),
                    }
                }

                Token::Text(held)
            }

            letter if letter == '_' || letter.is_alphanumeric() => {
                let mut word = String::from(letter);

                while let Some(more) =
                    letters.next_if(|letter| *letter == '_' || letter.is_alphanumeric())
                {
                    word.push(more);
                }

                Token::Word(word)
            }

            letter if letter.is_whitespace() => continue,
            letter => Token::Sign(letter),
        };

        tokens.push(Placed {
            token,
            line: begun,
            opens_a_line,
        });
        opens_a_line = false;
    }

    tokens
}

fn is_the_word(placed: Option<&Placed>, words: &[&str]) -> bool {
    matches!(placed, Some(Placed { token: Token::Word(word), .. }) if words.contains(&word.as_str()))
}

fn directive_from(tokens: &[Placed]) -> &[Placed] {
    let ends = tokens
        .iter()
        .skip(1)
        .position(|placed| placed.opens_a_line)
        .map_or(tokens.len(), |at| at + 1);

    &tokens[..ends]
}

fn module_named_by(tokens: &[Placed]) -> Option<(String, By)> {
    let ends = tokens
        .iter()
        .position(|placed| placed.token == Token::Sign(';'))?;

    if let [
        Placed {
            token: Token::Text(path),
            ..
        },
    ] = &tokens[..ends]
    {
        return Some((path.clone(), By::Path));
    }

    let mut named = String::new();

    for placed in &tokens[..ends] {
        match &placed.token {
            Token::Word(word) => named.push_str(word),
            Token::Sign('.') => named.push('/'),
            Token::Sign(_) | Token::Text(_) => return None,
        }
    }

    (!named.is_empty()).then_some((named, By::Module))
}

fn asked_by(file: &Path, text: &str) -> Result<Vec<Asked>> {
    let tokens = tokens_of(text);
    let mut asked = Vec::new();
    let mut at = 0;
    let unsaid = |line| Error::BringsInWhatIsNotSaid {
        file: file.to_owned(),
        line,
    };

    while let Some(placed) = tokens.get(at) {
        let line = placed.line;

        if placed.opens_a_line && placed.token == Token::Sign('#') {
            let directive = directive_from(&tokens[at..]);

            if is_the_word(directive.get(1), &BRING_IN_ANOTHER_FILE) {
                let [
                    _,
                    _,
                    Placed {
                        token: Token::Text(path),
                        ..
                    },
                ] = directive
                else {
                    return Err(unsaid(line));
                };

                asked.push(Asked {
                    named: path.clone(),
                    by: By::Path,
                    line,
                });
            } else {
                let is_pasted = directive
                    .windows(2)
                    .any(|pair| pair.iter().all(|placed| placed.token == Token::Sign('#')));
                let brings_in = directive
                    .iter()
                    .any(|placed| is_the_word(Some(placed), &BRING_IN_ANOTHER_FILE));

                if is_pasted || brings_in {
                    return Err(unsaid(line));
                }
            }

            at += directive.len();

            continue;
        }

        if is_the_word(Some(placed), &BRING_IN_ANOTHER_FILE[..3]) {
            let (named, by) = module_named_by(&tokens[at + 1..]).ok_or_else(|| unsaid(line))?;

            asked.push(Asked { named, by, line });
        }

        at += 1;
    }

    Ok(asked)
}

fn within_the_project(folder: &Path, named: &Path) -> Option<PathBuf> {
    let mut path = PathBuf::new();

    for part in folder.join(named).components() {
        match part {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            Component::ParentDir if path.pop() => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }

    Some(path)
}

fn as_seen_from(folder: &Path, path: &Path) -> PathBuf {
    let shared = folder
        .components()
        .zip(path.components())
        .take_while(|(one, other)| one == other)
        .count();
    let up = folder
        .components()
        .skip(shared)
        .map(|_| Component::ParentDir);

    up.chain(path.components().skip(shared)).collect()
}

fn spelt(asked: &Asked) -> Vec<String> {
    match asked.by {
        By::Path => vec![asked.named.clone()],

        By::Module => [asked.named.clone(), asked.named.replace('_', "-")]
            .map(|named| format!("{named}.{SOURCE}"))
            .to_vec(),
    }
}

fn is_the_vocabulary(asked: &Asked) -> bool {
    asked.named == VOCABULARY
        || Path::new(&asked.named)
            .file_stem()
            .is_some_and(|stem| stem == VOCABULARY)
}

impl Sources {
    pub fn gathered(main: &Path, read: &dyn Fn(&Path) -> Option<Vec<u8>>) -> Result<Self> {
        let taken = |path: &Path| {
            read(path)
                .map(|bytes| {
                    let is_kept = bytes.len() <= MOST_BYTES_OF_A_FILE;

                    is_kept
                        .then(|| String::from_utf8(bytes).ok())
                        .flatten()
                        .ok_or_else(|| Error::NotAText {
                            file: path.to_owned(),
                        })
                })
                .transpose()
        };
        let text = taken(main)?.ok_or_else(|| Error::NoSuchSource {
            file: main.to_owned(),
        })?;
        let mut files = BTreeMap::new();
        let mut left = vec![(main.to_owned(), text)];

        while let Some((file, text)) = left.pop() {
            if files.contains_key(&file) {
                continue;
            }

            if files.len() == MOST_FILES {
                return Err(Error::TooManySources { most: MOST_FILES });
            }

            let folder = file.parent().unwrap_or(Path::new("")).to_owned();

            for asked in asked_by(&file, &text)? {
                if is_the_vocabulary(&asked) {
                    continue;
                }

                let mut found = None;
                let mut lies_within = false;

                for (folder, spelt) in folder
                    .ancestors()
                    .flat_map(|folder| spelt(&asked).into_iter().map(move |spelt| (folder, spelt)))
                {
                    let Some(path) = within_the_project(folder, Path::new(&spelt)) else {
                        continue;
                    };

                    lies_within = true;

                    if let Some(text) = taken(&path)? {
                        found = Some((path, text));

                        break;
                    }
                }

                left.push(found.ok_or_else(|| {
                    let (file, line, named) = (file.clone(), asked.line, asked.named);

                    if lies_within {
                        Error::BringsInWhatIsNotThere { file, line, named }
                    } else {
                        Error::BringsInWhatIsOutside { file, line, named }
                    }
                })?);
            }

            files.insert(file, text);
        }

        Ok(Self {
            main: main.to_owned(),
            files,
        })
    }

    pub fn digest(&self) -> [u8; 32] {
        let mut digest = blake3::Hasher::new();

        let folder = self.main.parent().unwrap_or(Path::new(""));
        let as_seen_from_the_main: BTreeMap<PathBuf, &String> = self
            .files
            .iter()
            .map(|(path, text)| (as_seen_from(folder, path), text))
            .collect();

        for (path, text) in as_seen_from_the_main {
            let path = path.as_os_str().as_encoded_bytes();

            digest.update(&(path.len() as u64).to_le_bytes());
            digest.update(path);
            digest.update(&(text.len() as u64).to_le_bytes());
            digest.update(text.as_bytes());
        }

        digest.update(self.main.file_name().unwrap_or_default().as_encoded_bytes());

        *digest.finalize().as_bytes()
    }

    pub(crate) fn declares(&self, words: &[&str]) -> bool {
        self.files.values().any(|text| {
            tokens_of(text).windows(words.len()).any(|tokens| {
                tokens
                    .iter()
                    .zip(words)
                    .all(|(placed, word)| is_the_word(Some(placed), &[word]))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        path::{Path, PathBuf},
    };

    use super::Sources;
    use crate::error::{Error, Result};

    fn gathered(files: &[(&str, &str)]) -> Result<Sources> {
        let held: BTreeMap<PathBuf, Vec<u8>> = files
            .iter()
            .map(|(path, text)| (PathBuf::from(path), text.as_bytes().to_vec()))
            .collect();

        Sources::gathered(Path::new(files[0].0), &|path| held.get(path).cloned())
    }

    fn names(files: &[(&str, &str)]) -> Vec<String> {
        gathered(files)
            .expect("sources that are there")
            .files
            .keys()
            .map(|path| path.display().to_string())
            .collect()
    }

    #[test]
    fn whatever_a_text_brings_in_is_gathered_with_what_that_brings_in() {
        let files = [
            (
                "looks/moss.slang",
                "import laurus;\nimport shared.noise_of;\n#include \"near.slang\"\n",
            ),
            ("shared/noise-of.slang", "import \"deep.slang\";"),
            ("shared/deep.slang", "#include \"noise-of.slang\"\n"),
            ("looks/near.slang", ""),
            ("looks/unasked.slang", ""),
        ];

        assert_eq!(
            names(&files),
            [
                "looks/moss.slang",
                "looks/near.slang",
                "shared/deep.slang",
                "shared/noise-of.slang"
            ]
        );
    }

    #[test]
    fn what_is_brought_in_is_looked_for_in_every_folder_above_the_nearest_first() {
        let files = [
            ("packs/x/looks/a.slang", "import shared.b;"),
            ("packs/x/shared/b.slang", ""),
            ("shared/b.slang", ""),
        ];

        assert_eq!(
            names(&files),
            ["packs/x/looks/a.slang", "packs/x/shared/b.slang"]
        );
        assert_eq!(
            names(&[files[0], files[2]]),
            ["packs/x/looks/a.slang", "shared/b.slang"]
        );
    }

    #[test]
    fn a_folder_moved_whole_is_the_same_sources_and_a_text_changed_or_renamed_is_not() {
        let digest = |files: &[(&str, &str)]| gathered(files).expect("sources").digest();
        let own = digest(&[
            ("looks/a.slang", "import \"../b.slang\";"),
            ("b.slang", "b"),
        ]);

        assert_eq!(
            own,
            digest(&[
                ("packs/x/looks/a.slang", "import \"../b.slang\";"),
                ("packs/x/b.slang", "b"),
            ])
        );

        for other in [
            [
                ("looks/a.slang", "import \"../b.slang\";"),
                ("b.slang", "c"),
            ],
            [
                ("looks/c.slang", "import \"../b.slang\";"),
                ("b.slang", "b"),
            ],
            [
                ("looks/a.slang", "import \"../d/b.slang\";"),
                ("d/b.slang", "b"),
            ],
        ] {
            assert_ne!(own, digest(&other));
        }
    }

    #[test]
    fn what_is_named_in_a_comment_or_a_string_is_not_brought_in() {
        let text =
            "// import gone;\n/* #include \"gone\"\n import gone; */ [Hint(\"import gone;\")]";

        assert_eq!(names(&[("a.slang", text)]), ["a.slang"]);
    }

    #[test]
    fn nothing_outside_the_project_is_brought_in() {
        for text in [
            "#include \"../secret\"",
            "import \"/etc/passwd\";",
            "\n#include \"looks/../../secret\"",
        ] {
            assert!(
                matches!(
                    gathered(&[("a.slang", text)]),
                    Err(Error::BringsInWhatIsOutside { .. })
                ),
                "{text}"
            );
        }
    }

    #[test]
    fn what_brings_in_a_file_says_which_and_by_no_macro() {
        for text in [
            "#define WHERE \"a\"\n#include WHERE",
            "#include <a>",
            "#define TAKES import b;\nTAKES",
            "#define TAKES imp\\\n##ort b;",
            "import;",
        ] {
            assert!(
                matches!(
                    gathered(&[("a.slang", text)]),
                    Err(Error::BringsInWhatIsNotSaid { .. })
                ),
                "{text}"
            );
        }
    }

    #[test]
    fn what_is_not_there_is_told_with_the_line_that_asks_for_it() {
        let found = gathered(&[("a.slang", "\n\nimport gone;\n")]);

        assert!(matches!(
            found,
            Err(Error::BringsInWhatIsNotThere { line: 3, named, .. }) if named == "gone"
        ));
    }

    #[test]
    fn a_digest_tells_every_change_of_a_text_and_of_what_it_brings_in() {
        let of = |main: &str, near: &str| {
            gathered(&[
                ("a.slang", &format!("import near;{main}")),
                ("near.slang", near),
            ])
            .expect("sources")
            .digest()
        };

        assert_eq!(of("", ""), of("", ""));
        assert_ne!(of(" ", ""), of("", ""));
        assert_ne!(of("", " "), of("", ""));
    }
}
