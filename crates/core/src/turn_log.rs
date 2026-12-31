use std::{
    fs,
    io::{self, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub fn turn_log_dir(home: &Path) -> PathBuf {
    home.join(".wakfocus/wakfu-log")
}

pub fn java_option(dir: &Path) -> String {
    let absolute = if dir.is_absolute() {
        dir.to_path_buf()
    } else {
        std::env::current_dir()
            .expect("current directory is unavailable")
            .join(dir)
    };
    format!("-Xbootclasspath/a:{}", absolute.display())
}

pub fn java_option_is_usable(dir: &Path) -> bool {
    let option = java_option(dir);
    !option.chars().any(char::is_whitespace)
}

pub fn game_dir_candidates(local_app_data: Option<&Path>) -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let _ = local_app_data;
        vec![PathBuf::from("/Applications/Ankama/Wakfu")]
    }
    #[cfg(target_os = "windows")]
    {
        let mut paths = Vec::new();
        if let Some(local) = local_app_data {
            paths.push(local.join("Ankama/Wakfu"));
        }
        paths.push(PathBuf::from(r"C:\Program Files\Ankama\Wakfu"));
        paths.push(PathBuf::from(r"C:\Program Files (x86)\Ankama\Wakfu"));
        paths
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = local_app_data;
        Vec::new()
    }
}

pub fn game_dir_in(chosen: &Path) -> Option<PathBuf> {
    [
        chosen.to_path_buf(),
        chosen.join("Wakfu"),
        chosen.join("Ankama/Wakfu"),
    ]
    .into_iter()
    .find(|dir| dir.join("log4j.properties").is_file())
}

pub fn find_game_dir(chosen: Option<&Path>, candidates: &[PathBuf]) -> Option<PathBuf> {
    chosen
        .and_then(game_dir_in)
        .or_else(|| candidates.iter().find_map(|p| game_dir_in(p)))
}

pub fn turn_log_location(home: &Path, shared: &Path, user_id: &str) -> PathBuf {
    let own = turn_log_dir(home);
    if java_option_is_usable(&own) {
        own
    } else {
        shared.join(format!("WakFocus-{user_id}"))
    }
}

// Resolve every existing component, including symlinks, while retaining missing suffixes.
fn resolve_future(path: &Path) -> io::Result<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    let mut resolved = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => (),
            Component::Prefix(prefix) => resolved.push(prefix.as_os_str()),
            Component::ParentDir => {
                resolved.pop();
            }
            other => {
                resolved.push(other.as_os_str());
                match fs::symlink_metadata(&resolved) {
                    Ok(_) => resolved = fs::canonicalize(&resolved)?,
                    Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                    Err(e) => return Err(e),
                }
            }
        }
    }
    Ok(resolved)
}

static TEMP_ID: AtomicU64 = AtomicU64::new(0);
const RESOURCE: &str = "com/ankamagames/wakfu/client/log4j.properties";

pub fn write_turn_log_config(source: &Path, dir: &Path) -> io::Result<bool> {
    // Read before creating anything; protect both the named and physical source parents.
    let bytes = fs::read(source)?;
    let source_file = fs::canonicalize(source)?;
    let physical_parent = source_file
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "source has no parent"))?;
    let named_parent = fs::canonicalize(
        source
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?;
    let target = dir.join(RESOURCE);
    let parent = target.parent().unwrap();
    let check = || -> io::Result<()> {
        for path in [dir, parent, target.as_path()] {
            let resolved = resolve_future(path)?;
            if resolved.starts_with(physical_parent) || resolved.starts_with(&named_parent) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "destination is inside the source directory",
                ));
            }
        }
        Ok(())
    };
    check()?;
    let output = render_turn_log_config(&bytes);
    match fs::read(&target) {
        Ok(existing) if existing == output => return Ok(false),
        Ok(_) => (),
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    fs::create_dir_all(parent)?;
    check()?;
    let (temp, mut file) = loop {
        let id = TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let temp = parent.join(format!(
            ".log4j.properties.{}.{}.tmp",
            std::process::id(),
            id
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
        {
            Ok(file) => break (temp, file),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let result = (|| {
        file.write_all(&output)?;
        drop(file);
        check()?;
        fs::rename(&temp, &target)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map(|()| true)
}

const SIZE_KEY: &[u8] = b"log4j.appender.mainLog.MaxFileSize";
const LOGGER_KEY: &[u8] = b"log4j.logger.io.netty.channel.DefaultChannelPipeline";

pub fn render_turn_log_config(source: &[u8]) -> Vec<u8> {
    let newline: &[u8] = if source.windows(2).any(|w| w == b"\r\n") {
        b"\r\n"
    } else {
        b"\n"
    };
    let mut result = Vec::new();
    let (mut size_seen, mut logger_seen) = (false, false);
    for line in source.split_inclusive(|&b| b == b'\n') {
        let content = line.strip_suffix(b"\n").unwrap_or(line);
        let content = content.strip_suffix(b"\r").unwrap_or(content);
        let ending = &line[content.len()..];
        let trimmed = content.trim_ascii_start();
        let entry = if trimmed.starts_with(b"#") || trimmed.starts_with(b"!") {
            None
        } else {
            content
                .iter()
                .position(|&b| b == b'=')
                .map(|pos| (pos, content[..pos].trim_ascii()))
        };
        match entry {
            Some((pos, key)) if key == SIZE_KEY => {
                size_seen = true;
                let value_start = pos + 1 + content[pos + 1..].len()
                    - content[pos + 1..].trim_ascii_start().len();
                result.extend_from_slice(&content[..value_start]);
                result.extend_from_slice(b"20MB");
                result.extend_from_slice(ending);
            }
            Some((pos, key)) if key == LOGGER_KEY => {
                if !logger_seen {
                    logger_seen = true;
                    let value_start = pos + 1 + content[pos + 1..].len()
                        - content[pos + 1..].trim_ascii_start().len();
                    result.extend_from_slice(&content[..value_start]);
                    result.extend_from_slice(b"DEBUG");
                    result.extend_from_slice(ending);
                }
            }
            _ => result.extend_from_slice(line),
        }
    }
    for (seen, key, value) in [
        (size_seen, SIZE_KEY, &b"20MB"[..]),
        (logger_seen, LOGGER_KEY, &b"DEBUG"[..]),
    ] {
        if !seen {
            if !result.is_empty() && !result.ends_with(b"\n") {
                result.extend_from_slice(newline);
            }
            result.extend_from_slice(key);
            result.push(b'=');
            result.extend_from_slice(value);
            result.extend_from_slice(newline);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        io::ErrorKind,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!(
                "wakfocus-turn-log-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn turn_log_appends_missing_lf_entries_without_touching_comments() {
        let source = b"!log4j.appender.mainLog.MaxFileSize=7MB\n#log4j.logger.io.netty.channel.DefaultChannelPipeline=INFO\nvalue=\xe9";
        let output = render_turn_log_config(source);
        assert_eq!(output, b"!log4j.appender.mainLog.MaxFileSize=7MB\n#log4j.logger.io.netty.channel.DefaultChannelPipeline=INFO\nvalue=\xe9\nlog4j.appender.mainLog.MaxFileSize=20MB\nlog4j.logger.io.netty.channel.DefaultChannelPipeline=DEBUG\n");
        assert_eq!(render_turn_log_config(&output), output);
    }

    #[test]
    fn selected_game_and_private_location() {
        let tmp = Temp::new();
        let game = tmp.0.join("Ankama/Wakfu");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("log4j.properties"), b"original").unwrap();
        assert_eq!(game_dir_in(&tmp.0), Some(game.clone()));
        assert_eq!(find_game_dir(Some(&tmp.0), &[]), Some(game.clone()));
        assert_eq!(
            find_game_dir(Some(&tmp.0.join("missing")), std::slice::from_ref(&game)),
            Some(game)
        );
        let shared = tmp.0.join("shared");
        assert_eq!(
            turn_log_location(&tmp.0.join("a b"), &shared, "123"),
            shared.join("WakFocus-123")
        );
    }

    #[test]
    fn turn_log_paths_and_options() {
        #[cfg(not(windows))]
        let dir = Path::new("/tmp/example");
        #[cfg(windows)]
        let dir = Path::new(r"C:\example");
        assert_eq!(turn_log_dir(dir), dir.join(".wakfocus/wakfu-log"));
        assert_eq!(
            java_option(dir),
            format!("-Xbootclasspath/a:{}", dir.display())
        );
        assert!(java_option_is_usable(dir));
        assert!(!java_option_is_usable(Path::new("/tmp/a b")));
        assert!(!java_option_is_usable(Path::new("/tmp/a\tb")));
        #[cfg(target_os = "macos")]
        assert_eq!(
            game_dir_candidates(None),
            vec![PathBuf::from("/Applications/Ankama/Wakfu")]
        );
        #[cfg(target_os = "windows")]
        assert_eq!(
            game_dir_candidates(Some(Path::new(r"C:\\Users\\Test\\AppData\\Local"))).len(),
            3
        );
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        assert!(game_dir_candidates(None).is_empty());
    }

    #[test]
    fn turn_log_write_and_unchanged_do_not_modify_source_or_mtime() {
        let tmp = Temp::new();
        let game = tmp.0.join("game");
        fs::create_dir(&game).unwrap();
        let source = game.join("log4j.properties");
        let bytes = b"# caf\xe9\nlog4j.appender.mainLog.MaxFileSize=1MB";
        fs::write(&source, bytes).unwrap();
        let dir = tmp.0.join("out");
        assert!(write_turn_log_config(&source, &dir).unwrap());
        let dest = dir.join("com/ankamagames/wakfu/client/log4j.properties");
        assert_eq!(fs::read(&dest).unwrap(), render_turn_log_config(bytes));
        let before = fs::metadata(&dest).unwrap().modified().unwrap();
        assert!(!write_turn_log_config(&source, &dir).unwrap());
        assert_eq!(fs::metadata(&dest).unwrap().modified().unwrap(), before);
        assert_eq!(fs::read(&source).unwrap(), bytes);
        fs::write(&source, b"changed").unwrap();
        assert!(write_turn_log_config(&source, &dir).unwrap());
        assert_eq!(fs::read(&dest).unwrap(), render_turn_log_config(b"changed"));
    }

    #[test]
    fn turn_log_refuses_destination_in_source_directory() {
        let tmp = Temp::new();
        let source = tmp.0.join("log4j.properties");
        fs::write(&source, b"original").unwrap();
        let dest = tmp.0.join("new/nested");
        assert_eq!(
            write_turn_log_config(&source, &dest).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
        assert!(!tmp.0.join("new").exists());
        assert_eq!(fs::read(source).unwrap(), b"original");
    }

    #[cfg(unix)]
    #[test]
    fn turn_log_refuses_symlink_into_game_directory() {
        let tmp = Temp::new();
        let game = tmp.0.join("game");
        fs::create_dir(&game).unwrap();
        let source = game.join("log4j.properties");
        fs::write(&source, b"original").unwrap();
        std::os::unix::fs::symlink(&game, tmp.0.join("alias")).unwrap();
        assert_eq!(
            write_turn_log_config(&source, &tmp.0.join("alias/new"))
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidInput
        );
        assert!(!game.join("new").exists());
    }

    #[test]
    fn turn_log_missing_source_creates_nothing() {
        let tmp = Temp::new();
        let dir = tmp.0.join("out");
        assert_eq!(
            write_turn_log_config(&tmp.0.join("missing"), &dir)
                .unwrap_err()
                .kind(),
            ErrorKind::NotFound
        );
        assert!(!dir.exists());
    }

    #[test]
    fn turn_log_renders_latin1_crlf_and_replaces_values() {
        let source = b"# caf\xe9\r\n log4j.appender.mainLog.MaxFileSize = 1MB\r\nlog4j.logger.io.netty.channel.DefaultChannelPipeline=INFO\r\nlog4j.logger.io.netty.channel.DefaultChannelPipeline=WARN";
        let expected = b"# caf\xe9\r\n log4j.appender.mainLog.MaxFileSize = 20MB\r\nlog4j.logger.io.netty.channel.DefaultChannelPipeline=DEBUG\r\n";
        assert_eq!(render_turn_log_config(source), expected);
        assert_eq!(render_turn_log_config(expected), expected);
    }
}
