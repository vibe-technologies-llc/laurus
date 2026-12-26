use std::{
    collections::BTreeMap,
    env, fs,
    io::Read,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    process::Command,
};

use flate2::read::GzDecoder;
use laurus_runtime::{
    Error, Exported, Layout, SUMS, Shipping, Wanted, entry_installed, entry_removed, exported,
    exported_with,
};
use sha2::{Digest, Sha256};

use crate::staging::Scratch;

const PLAIN: &str =
    "laurus = \"project\"\nversion = 1\nname = \"A Game: of mine\"\nopens = \"first.toml\"\n";
const RELEASED: &str = "release = \"1.2\"\n";
const SCENE: &str = "laurus = \"scene\"\nversion = 1\n";
const EVERYTHING_SAID: &str = "summary = \"Walk <far> & \\\"fast\\\"\"\ndescription = \"\"\"\nIt's a yard.\nA small one.\n\nWith a <gate> & a wall.\"\"\"\nmade_by = \"Us & <Them>\"\nhomepage = \"https://walk.example/?a=1&b=2\"\nlicence = \"GPL-3.0-or-later\"\n";
const METAINFO: &str = "laurus.game.a_game_of_mine.metainfo.xml";
const INSTALLED_ENTRY: &str = "applications/laurus.game.a_game_of_mine.desktop";
const THE_PROGRAM: &str = "a-game-of-mine";
const BLOCK: usize = 512;

#[derive(Debug, PartialEq, Eq)]
struct Unpacked {
    permissions: u32,
    bytes: Vec<u8>,
}

fn begun(scratch: &Scratch, said: &str) -> PathBuf {
    let folder = scratch.path("project");

    fs::create_dir_all(&folder).expect("a project folder");
    fs::write(folder.join("project.toml"), format!("{PLAIN}{said}")).expect("a project");
    fs::write(folder.join("first.toml"), SCENE).expect("a scene");
    fs::write(scratch.path("program"), "a program").expect("a program");
    fs::set_permissions(scratch.path("program"), fs::Permissions::from_mode(0o755))
        .expect("its permissions");

    folder
}

fn made(scratch: &Scratch, project: &Path, into: &Path) -> Exported {
    exported(project, into, &scratch.folders(), &scratch.path("program")).expect("an export")
}

fn made_as_one_file(scratch: &Scratch, project: &Path, into: &Path) -> Exported {
    let shipping = Shipping {
        layout: Layout::Kept,
        anyway: false,
        one_file: true,
    };

    exported_with(
        project,
        into,
        &scratch.folders(),
        (&scratch.path("program"), None),
        shipping,
        &mut |_| {},
    )
    .expect("an export")
}

fn files_of(folder: &Path) -> BTreeMap<String, Unpacked> {
    let mut found = BTreeMap::new();
    let mut folders = vec![folder.to_owned()];

    while let Some(at) = folders.pop() {
        for entry in fs::read_dir(at).expect("a folder") {
            let path = entry.expect("an entry").path();

            if path.is_dir() {
                folders.push(path);

                continue;
            }

            let name = path
                .strip_prefix(folder)
                .expect("within")
                .to_str()
                .expect("text")
                .to_owned();
            let permissions = fs::metadata(&path)
                .expect("what it is")
                .permissions()
                .mode()
                & 0o777;
            let bytes = fs::read(&path).expect("a file");

            found.insert(name, Unpacked { permissions, bytes });
        }
    }

    found
}

fn number_in(field: &[u8]) -> u64 {
    let digits: String = field
        .iter()
        .copied()
        .take_while(|byte| (b'0'..=b'7').contains(byte))
        .map(char::from)
        .collect();

    u64::from_str_radix(&digits, 8).expect("a number")
}

fn unpacked(archive: &Path) -> BTreeMap<String, Unpacked> {
    let mut stream = Vec::new();

    GzDecoder::new(fs::File::open(archive).expect("the archive"))
        .read_to_end(&mut stream)
        .expect("gzip");

    let mut at = 0;
    let mut found = BTreeMap::new();

    while stream[at..at + BLOCK].iter().any(|byte| *byte != 0) {
        let header = &stream[at..at + BLOCK];
        let name: String = header[..100]
            .iter()
            .take_while(|byte| **byte != 0)
            .map(|byte| char::from(*byte))
            .collect();
        let size = usize::try_from(number_in(&header[124..136])).expect("a size");

        for owner in [&header[108..116], &header[116..124], &header[136..148]] {
            assert_eq!(number_in(owner), 0, "{name}");
        }

        assert!(header[265..329].iter().all(|byte| *byte == 0), "{name}");

        at += BLOCK;

        if header[156] == b'0' {
            let permissions = u32::try_from(number_in(&header[100..108])).expect("permissions");
            let bytes = stream[at..at + size].to_vec();

            found.insert(name, Unpacked { permissions, bytes });
        }

        at += size.div_ceil(BLOCK) * BLOCK;
    }

    found
}

fn is_to_be_had(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

fn sum_of(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn holds(bytes: &[u8], sought: &str) -> bool {
    !sought.is_empty()
        && bytes
            .windows(sought.len())
            .any(|window| window == sought.as_bytes())
}

fn value_of<'a>(entry: &'a str, key: &str) -> &'a str {
    entry
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("{key} in {entry}"))
}

#[test]
fn an_exported_folder_holds_no_entry_that_would_break_when_moved_and_an_earlier_one_goes() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, "");
    let into = scratch.path("export");
    let earlier = into.join(format!("{THE_PROGRAM}.desktop"));

    fs::create_dir_all(&into).expect("a folder");
    fs::write(
        &earlier,
        "[Desktop Entry]\nExec=/gone/away\nStartupWMClass=laurus\n",
    )
    .expect("an earlier entry");

    let exported = made(&scratch, &project, &into);

    assert!(!earlier.exists());
    assert!(
        files_of(&into)
            .keys()
            .all(|name| !name.ends_with(".desktop"))
    );
    assert_eq!(
        exported.puts_itself_in_the_menu,
        Some(into.join(THE_PROGRAM))
    );

    fs::write(&earlier, "[Desktop Entry]\nName=of somebody else\n").expect("an entry");

    made(&scratch, &project, &into);

    assert!(earlier.exists());
}

#[test]
fn a_game_puts_itself_in_the_menu_where_it_is_and_again_mends_it_after_a_move() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, "summary = \"A walk\"\n");
    let odd = scratch.path("my games/100% $a `b` \"c\" 'd'");
    let moved = scratch.path("elsewhere now/game");
    let data_home = scratch.path("data home");

    made(&scratch, &project, &odd);

    let written = entry_installed(&odd.join(THE_PROGRAM), &data_home).expect("installed");
    let entry_path = data_home.join(INSTALLED_ENTRY);
    let entry = fs::read_to_string(&entry_path).expect("an entry");

    assert!(written.contains(&entry_path), "{written:?}");
    assert!(written.iter().all(|path| path.starts_with(&data_home)));
    assert_eq!(value_of(&entry, "Name"), "A Game: of mine");
    assert_eq!(value_of(&entry, "Comment"), "A walk");
    assert_eq!(value_of(&entry, "Icon"), "laurus.game.a_game_of_mine");
    assert!(
        value_of(&entry, "Exec").starts_with('"')
            && value_of(&entry, "Exec").contains("100%% \\\\$a \\\\`b\\\\` \\\\\"c\\\\\" 'd'"),
        "{entry}"
    );
    assert_eq!(
        value_of(&entry, "TryExec"),
        odd.join(THE_PROGRAM).to_str().expect("text")
    );
    assert!(
        data_home
            .join("icons/hicolor/256x256/apps/laurus.game.a_game_of_mine.png")
            .is_file()
    );

    fs::create_dir_all(scratch.path("elsewhere now")).expect("a folder");
    fs::rename(&odd, &moved).expect("moved");

    entry_installed(&moved.join(THE_PROGRAM), &data_home).expect("installed again");

    let mended = fs::read_to_string(&entry_path).expect("an entry");

    assert_eq!(
        value_of(&mended, "TryExec"),
        moved.join(THE_PROGRAM).to_str().expect("text")
    );

    let removed = entry_removed(&moved.join(THE_PROGRAM), &data_home).expect("removed");

    assert_eq!(removed.len(), written.len(), "{removed:?}");
    assert!(written.iter().all(|path| !path.exists()));
    assert!(
        entry_removed(&moved.join(THE_PROGRAM), &data_home)
            .expect("nothing to remove")
            .is_empty()
    );
}

#[test]
fn a_program_with_no_game_beside_it_puts_nothing_in_the_menu() {
    let scratch = Scratch::with_a_scene();
    let data_home = scratch.path("data");

    begun(&scratch, "");

    for refused in [
        entry_installed(&scratch.path("program"), &data_home),
        entry_removed(&scratch.path("program"), &data_home),
    ] {
        assert!(
            matches!(refused, Err(Error::NoGameBesideTheProgram { .. })),
            "{refused:?}"
        );
    }

    assert!(!data_home.exists());
}

#[test]
fn one_file_holds_the_folder_as_it_is_and_the_same_export_gives_the_same_bytes() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, RELEASED);
    let into = scratch.path("export");
    let stem = format!("{THE_PROGRAM}-1.2-linux-{}", env::consts::ARCH);

    let one = made_as_one_file(&scratch, &project, &into)
        .one_file
        .expect("one file");
    let first = fs::read(&one.path).expect("the archive");

    assert_eq!(one.path, scratch.path(&format!("{stem}.tar.gz")));
    assert_eq!(one.bytes, first.len() as u64);

    let folder: BTreeMap<String, Unpacked> = files_of(&into)
        .into_iter()
        .map(|(name, file)| (format!("{stem}/{name}"), file))
        .collect();

    assert_eq!(unpacked(&one.path), folder);
    assert_eq!(
        folder[&format!("{stem}/{THE_PROGRAM}")].permissions & 0o111,
        0o111
    );
    assert_eq!(
        fs::read_to_string(&one.sum).expect("its sum"),
        format!("{}  {stem}.tar.gz\n", sum_of(&first))
    );

    made_as_one_file(&scratch, &project, &into);

    assert_eq!(fs::read(&one.path).expect("the archive"), first);

    let elsewhere = made_as_one_file(&scratch, &project, &scratch.path("another/place"))
        .one_file
        .expect("one file");

    assert_eq!(fs::read(elsewhere.path).expect("the archive"), first);

    if is_to_be_had("tar") {
        let out = scratch.path("by tar");

        fs::create_dir_all(&out).expect("a folder");

        let status = Command::new("tar")
            .arg("-xzf")
            .arg(&one.path)
            .arg("-C")
            .arg(&out)
            .status()
            .expect("tar runs");

        assert!(status.success());
        assert_eq!(files_of(&out), folder);
    }
}

#[test]
fn a_name_longer_than_a_header_holds_is_unpacked_whole() {
    let scratch = Scratch::with_a_scene();
    let name = "庭".repeat(50);
    let project = scratch.path("project");
    let into = scratch.path("export");

    begun(&scratch, "");
    fs::write(
        project.join("project.toml"),
        format!("laurus = \"project\"\nversion = 1\nname = \"{name}\"\nopens = \"first.toml\"\n"),
    )
    .expect("a project");

    let one = made_as_one_file(&scratch, &project, &into)
        .one_file
        .expect("one file");

    if is_to_be_had("tar") {
        let out = scratch.path("by tar");

        fs::create_dir_all(&out).expect("a folder");

        let status = Command::new("tar")
            .arg("-xzf")
            .arg(&one.path)
            .arg("-C")
            .arg(&out)
            .status()
            .expect("tar runs");
        let stem = one
            .path
            .file_name()
            .expect("a name")
            .to_str()
            .expect("text");
        let stem = stem.strip_suffix(".tar.gz").expect("its kind");

        assert!(status.success());
        assert!(stem.len() > 100);
        assert_eq!(files_of(&out.join(stem)), files_of(&into));
    }
}

#[test]
fn a_file_of_an_export_lying_in_the_project_is_not_packed_into_the_next() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, "");
    let into = project.join("built");

    let one = made_as_one_file(&scratch, &project, &into)
        .one_file
        .expect("one file");

    assert_eq!(one.path.parent(), Some(project.as_path()));

    let again = made_as_one_file(&scratch, &project, &into);
    let named = again
        .sizes
        .files()
        .iter()
        .filter(|file| file.name.contains(".tar.gz"))
        .count();

    assert_eq!(named, 0);
}

#[test]
fn the_sums_of_an_export_hold_for_every_file_it_wrote() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, EVERYTHING_SAID);
    let into = scratch.path("export");

    let exported = made(&scratch, &project, &into);
    let files = files_of(&into);
    let sums = String::from_utf8(files[SUMS].bytes.clone()).expect("text");
    let said: BTreeMap<&str, &str> = sums
        .lines()
        .map(|line| {
            let (sum, name) = line.split_once("  ").expect("a sum and a name");

            (name, sum)
        })
        .collect();
    let held: Vec<&str> = files
        .keys()
        .map(String::as_str)
        .filter(|name| *name != SUMS)
        .collect();

    assert_eq!(said.keys().copied().collect::<Vec<_>>(), held);

    for (name, sum) in said {
        assert_eq!(sum, sum_of(&files[name].bytes), "{name}");
    }

    assert_eq!(
        exported.sizes.whole(),
        files
            .values()
            .map(|file| file.bytes.len() as u64)
            .sum::<u64>()
    );

    if is_to_be_had("sha256sum") {
        let status = Command::new("sha256sum")
            .args(["--check", "--quiet", "--strict", SUMS])
            .current_dir(&into)
            .status()
            .expect("sha256sum runs");

        assert!(status.success());
    }
}

#[test]
fn what_is_said_of_a_game_is_written_for_a_shop_with_its_signs_escaped() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, EVERYTHING_SAID);
    let into = scratch.path("export");

    let exported = made(&scratch, &project, &into);
    let metainfo = fs::read_to_string(into.join(METAINFO)).expect("metainfo");

    assert!(exported.shop_lacks.is_empty());

    for line in [
        "<component type=\"desktop-application\">",
        "  <id>laurus.game.a_game_of_mine</id>",
        "  <metadata_license>FSFAP</metadata_license>",
        "  <project_license>GPL-3.0-or-later</project_license>",
        "  <name>A Game: of mine</name>",
        "  <summary>Walk &lt;far&gt; &amp; &quot;fast&quot;</summary>",
        "    <p>It&apos;s a yard. A small one.</p>",
        "    <p>With a &lt;gate&gt; &amp; a wall.</p>",
        "    <name>Us &amp; &lt;Them&gt;</name>",
        "  <url type=\"homepage\">https://walk.example/?a=1&amp;b=2</url>",
        "  <launchable type=\"desktop-id\">laurus.game.a_game_of_mine.desktop</launchable>",
        "</component>",
    ] {
        assert!(
            metainfo.lines().any(|held| held == line),
            "{line}\n{metainfo}"
        );
    }
}

#[test]
fn a_shop_is_told_only_what_is_said_and_nothing_where_too_little_is() {
    let scratch = Scratch::with_a_scene();
    let project = begun(
        &scratch,
        "summary = \"A walk\"\ndescription = \"A yard.\"\n",
    );
    let into = scratch.path("export");

    let little = made(&scratch, &project, &into);
    let metainfo = fs::read_to_string(into.join(METAINFO)).expect("metainfo");

    assert!(little.shop_lacks.is_empty());

    for unsaid in ["project_license", "developer", "<url"] {
        assert!(!metainfo.contains(unsaid), "{unsaid}\n{metainfo}");
    }

    begun(&scratch, "made_by = \"Us\"\n");

    let short = made(&scratch, &project, &into);

    assert_eq!(short.shop_lacks, [Wanted::Summary, Wanted::Description]);
    assert!(!into.join(METAINFO).exists());

    begun(&scratch, "");

    let nothing = made(&scratch, &project, &into);

    assert!(nothing.shop_lacks.is_empty());
    assert!(!into.join(METAINFO).exists());
}

#[test]
fn nothing_an_export_writes_names_this_machine_or_whoever_is_at_it() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, EVERYTHING_SAID);
    let into = scratch.path("export");

    let one = made_as_one_file(&scratch, &project, &into)
        .one_file
        .expect("one file");

    let mut stream = Vec::new();

    GzDecoder::new(fs::File::open(&one.path).expect("the archive"))
        .read_to_end(&mut stream)
        .expect("gzip");

    let hostname = fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    let sought = [
        env::var("HOME").unwrap_or_default(),
        scratch.path("").to_str().expect("text").to_owned(),
    ];
    let text_sought = [
        env::var("USER").unwrap_or_default(),
        hostname.trim().to_owned(),
    ];
    let files = files_of(&into);

    for bytes in files.values().map(|file| &file.bytes).chain([&stream]) {
        for sought in &sought {
            assert!(!holds(bytes, sought), "{sought}");
        }
    }

    for name in [SUMS, METAINFO] {
        for sought in &text_sought {
            assert!(!holds(&files[name].bytes, sought), "{name} {sought}");
        }
    }
}
