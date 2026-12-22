use std::{
    ffi::OsStr,
    io::{self, BufRead, BufReader},
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
};

pub const SERVER_ID: &str = "@server@";

const KEEPS_WATCH: &str = r#"
exec 3<&0
in_its_place=$1
shift
to_be_counted=$1
shift
swept=
while [ "$to_be_counted" -gt 0 ]; do
    swept="$swept$1
"
    shift
    to_be_counted=$((to_be_counted - 1))
done
setsid -- env --default-signal=INT,QUIT -- "$@" 3<&- 2>/dev/null &
server=$!
{ read -r _ <&3; kill -9 -- "-$server" "$server"; } >/dev/null 2>&1 &
lifeline=$!
(echo "$server" >&2)
exec >/dev/null 2>&1
wait "$server"
kill "$lifeline"
wait "$lifeline"
kill -9 -- "-$server"
printf %s "$swept" | while IFS= read -r left; do
    case $left in
        *"$in_its_place"*) left=${left%%"$in_its_place"*}$server${left#*"$in_its_place"} ;;
    esac
    for attempt in 1 2 3 4 5 6 7 8; do
        rm -rf -- "$left" && break
    done
done
"#;

pub struct Watched {
    pub watcher: Child,
}

pub fn command(program: impl AsRef<OsStr>, swept: &[PathBuf]) -> Command {
    let mut command = Command::new("sh");

    command
        .args(["-c", KEEPS_WATCH, "watcher", SERVER_ID])
        .arg(swept.len().to_string())
        .args(swept)
        .arg(program);
    command
}

pub fn spawned(command: &mut Command) -> io::Result<(Watched, u32)> {
    let mut watched = Watched {
        watcher: command
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()?,
    };

    let says = watched
        .watcher
        .stderr
        .take()
        .ok_or(io::ErrorKind::BrokenPipe)?;
    let mut said = String::new();

    BufReader::new(says).read_line(&mut said)?;

    let server = said
        .trim()
        .parse()
        .map_err(|_| io::ErrorKind::InvalidData)?;

    Ok((watched, server))
}

impl Drop for Watched {
    fn drop(&mut self) {
        self.watcher.wait().ok();
    }
}
