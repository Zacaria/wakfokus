use std::collections::{BTreeMap, HashSet, VecDeque};
use std::fs::{self, File, Metadata};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::{
    file_identity, is_related_log_path, log_family_root, turns::is_network_line, LogReadBatch,
    LOG_TIMESTAMP, MAX_LINE_BYTES, MAX_READ_BATCHES_PER_EVENT, MAX_READ_BYTES, MILLIS_PER_DAY,
    PLAYER_JOIN,
};

pub struct FollowerOpening {
    pub recovery: Vec<String>,
    pub joins: Vec<String>,
    pub network_seen_recently: bool,
}

pub struct LogFollower {
    root: PathBuf,
    files: BTreeMap<(u64, u128, u64), State>,
    current: Option<PathBuf>,
}

#[derive(Clone, Default)]
struct State {
    offset: u64,
    carry: Vec<u8>,
    discarding: bool,
    // Keep the identity allocated until its saved offset is retired.
    #[cfg(not(windows))]
    _identity_handle: Option<std::sync::Arc<File>>,
}

struct Entry {
    path: PathBuf,
    metadata: Metadata,
    file: File,
}

type OpenedFile = ((u64, u128, u64), State, Vec<String>, Vec<String>, bool);

fn family(root: &Path) -> io::Result<(Vec<Entry>, bool)> {
    let parent = root
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut entries = Vec::new();
    let mut uncertain = false;
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        let path = if root.parent().is_some_and(|p| p.as_os_str().is_empty()) {
            PathBuf::from(entry.file_name())
        } else {
            entry.path()
        };
        if !is_related_log_path(root, &path) {
            continue;
        }
        match File::open(&path).and_then(|file| file.metadata().map(|metadata| (file, metadata))) {
            Ok((file, metadata)) if metadata.is_file() => entries.push(Entry {
                path,
                metadata,
                file,
            }),
            Err(_) => uncertain = true,
            _ => {}
        }
    }
    if entries.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "log family is empty or inaccessible",
        ));
    }
    entries.sort_by(|a, b| {
        a.metadata
            .modified()
            .ok()
            .cmp(&b.metadata.modified().ok())
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok((entries, uncertain))
}

fn complete_lines(bytes: &[u8]) -> Vec<String> {
    bytes
        .split(|&b| b == b'\n')
        .map(|s| String::from_utf8_lossy(s.strip_suffix(b"\r").unwrap_or(s)).into_owned())
        .collect()
}

impl LogFollower {
    /// Known files start at their end.
    pub fn open(configured_path: &Path) -> io::Result<(Self, FollowerOpening)> {
        let root = log_family_root(configured_path);
        let (entries, _) = family(&root)?;
        let mut files = BTreeMap::new();
        let mut opening = FollowerOpening {
            recovery: Vec::new(),
            joins: Vec::new(),
            network_seen_recently: false,
        };
        let mut current = None;
        let mut last_error = None;
        let mut recovery_stamp = None;
        for entry in entries {
            let result = (|| -> io::Result<OpenedFile> {
                let mut file = entry.file;
                let metadata = file.metadata()?;
                let id = file_identity(&file)?;
                let end = metadata.len();
                let mut joins = Vec::new();
                let mut reader = BufReader::new((&mut file).take(end));
                let mut line = Vec::new();
                loop {
                    line.clear();
                    if reader.read_until(b'\n', &mut line)? == 0 {
                        break;
                    }
                    if !line.ends_with(b"\n") {
                        break;
                    }
                    let text = String::from_utf8_lossy(&line);
                    if PLAYER_JOIN.is_match(&text) {
                        joins.push(text.trim_end_matches(['\n', '\r']).to_owned());
                    }
                }
                let start = end.saturating_sub(MAX_READ_BYTES as u64);
                file.seek(SeekFrom::Start(start))?;
                let mut bytes = Vec::new();
                (&mut file).take(end - start).read_to_end(&mut bytes)?;
                let data_start = if start == 0 {
                    0
                } else {
                    bytes
                        .iter()
                        .position(|b| *b == b'\n')
                        .map_or(bytes.len(), |i| i + 1)
                };
                let complete_end = bytes
                    .iter()
                    .rposition(|b| *b == b'\n')
                    .map_or(data_start, |i| i + 1)
                    .max(data_start);
                let lines = if complete_end > data_start {
                    complete_lines(&bytes[data_start..complete_end - 1])
                } else {
                    Vec::new()
                };
                let last_end = lines.iter().rposition(|s| {
                    s.contains("[FIGHT] End fight")
                        || s.contains("Combat terminé")
                        || s.contains("NetInFight Removed")
                        || s.contains("on quitte le monde")
                });
                let recovery = lines
                    .iter()
                    .enumerate()
                    .skip(last_end.map_or(0, |i| i + 1))
                    .find(|(_, s)| s.contains("CREATION DU COMBAT") || PLAYER_JOIN.is_match(s))
                    .map(|(i, _)| lines[i..].to_vec())
                    .unwrap_or_default();
                let network_start = end.saturating_sub(256 * 1024).saturating_sub(start) as usize;
                let recent = metadata
                    .modified()
                    .ok()
                    .and_then(|m| SystemTime::now().duration_since(m).ok())
                    .is_some_and(|age| age < Duration::from_secs(300));
                let network = recent
                    && String::from_utf8_lossy(&bytes[network_start.min(bytes.len())..])
                        .lines()
                        .any(is_network_line);
                let mut carry = bytes[complete_end..].to_vec();
                let discarding =
                    (start > 0 && data_start == bytes.len()) || carry.len() > MAX_LINE_BYTES;
                if discarding {
                    carry.clear();
                }
                Ok((
                    id,
                    State {
                        offset: end,
                        carry,
                        discarding,
                        #[cfg(not(windows))]
                        _identity_handle: Some(std::sync::Arc::new(file.try_clone()?)),
                    },
                    joins,
                    recovery,
                    network,
                ))
            })();
            match result {
                Ok((id, state, joins, recovery, network)) => {
                    if files.contains_key(&id) {
                        continue;
                    }
                    files.insert(id, state);
                    opening.joins.extend(joins);
                    if !recovery.is_empty() {
                        let stamp = recovery.iter().find_map(|line| timestamp(line));
                        let newer = match (stamp, recovery_stamp) {
                            (Some(a), Some(b)) => {
                                (a + MILLIS_PER_DAY - b) % MILLIS_PER_DAY < MILLIS_PER_DAY / 2
                            }
                            _ => true,
                        };
                        if newer {
                            recovery_stamp = stamp;
                            opening.recovery = recovery;
                        }
                    }
                    opening.network_seen_recently |= network;
                    current = Some(entry.path);
                }
                Err(err) => last_error = Some(err),
            }
        }
        if files.is_empty() {
            return Err(last_error.unwrap_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "no readable log files")
            }));
        }
        Ok((
            Self {
                root,
                files,
                current,
            },
            opening,
        ))
    }

    pub fn read(&mut self) -> io::Result<LogReadBatch> {
        let (entries, uncertain) = family(&self.root)?;
        let mut seen = HashSet::new();
        let mut streams = Vec::new();
        let mut dropped_data = false;
        let mut current = None;
        let mut successes = 0;
        let mut last_error = None;
        for entry in entries {
            let result = (|| -> io::Result<((u64, u128, u64), Vec<String>, bool)> {
                let mut file = entry.file;
                let metadata = file.metadata()?;
                let id = file_identity(&file)?;
                seen.insert(id);
                let mut state = self.files.get(&id).cloned().unwrap_or_default();
                if metadata.len() < state.offset {
                    state = State::default();
                }
                file.seek(SeekFrom::Start(state.offset))?;
                let mut bytes = Vec::new();
                (&mut file)
                    .take((MAX_READ_BYTES * MAX_READ_BATCHES_PER_EVENT) as u64)
                    .read_to_end(&mut bytes)?;
                state.offset += bytes.len() as u64;
                let end = file.metadata()?.len();
                let dropped = end > state.offset;
                let lines = state.consume(&bytes);
                if dropped {
                    file.seek(SeekFrom::Start(end - 1))?;
                    let mut last = [0];
                    file.read_exact(&mut last)?;
                    state.offset = end;
                    state.carry.clear();
                    state.discarding = last[0] != b'\n';
                }
                #[cfg(not(windows))]
                if state._identity_handle.is_none() {
                    state._identity_handle = Some(std::sync::Arc::new(file.try_clone()?));
                }
                self.files.insert(id, state);
                Ok((id, lines, dropped))
            })();
            match result {
                Ok((_, lines, dropped)) => {
                    successes += 1;
                    current = Some(entry.path);
                    dropped_data |= dropped;
                    streams.push(VecDeque::from(lines));
                }
                Err(err) => last_error = Some(err),
            }
        }
        if successes == 0 {
            return Err(last_error.unwrap_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "no readable log files")
            }));
        }
        if !uncertain && last_error.is_none() {
            self.files.retain(|id, _| seen.contains(id));
        }
        self.current = current;
        Ok(LogReadBatch {
            lines: merge(streams),
            dropped_data,
        })
    }

    /// File most recently written, for display.
    pub fn current_path(&self) -> Option<&Path> {
        self.current.as_deref()
    }
}

impl State {
    fn consume(&mut self, mut bytes: &[u8]) -> Vec<String> {
        if self.discarding {
            let Some(i) = bytes.iter().position(|b| *b == b'\n') else {
                return Vec::new();
            };
            bytes = &bytes[i + 1..];
            self.discarding = false;
        }
        self.carry.extend_from_slice(bytes);
        let mut lines = Vec::new();
        let mut start = 0;
        for (i, b) in self.carry.iter().enumerate() {
            if *b == b'\n' {
                let line = &self.carry[start..i];
                let line = line.strip_suffix(b"\r").unwrap_or(line);
                if line.len() <= MAX_LINE_BYTES {
                    lines.push(String::from_utf8_lossy(line).into_owned());
                }
                start = i + 1;
            }
        }
        self.carry.drain(..start);
        if self.carry.len() > MAX_LINE_BYTES {
            self.carry.clear();
            self.discarding = true;
        }
        lines
    }
}

fn timestamp(line: &str) -> Option<u32> {
    let c = LOG_TIMESTAMP.captures(line)?;
    let h = c[1].parse::<u32>().ok()?;
    let m = c[2].parse::<u32>().ok()?;
    let s = c[3].parse::<u32>().ok()?;
    let ms = c[4].parse::<u32>().ok()?;
    (h < 24 && m < 60 && s < 60).then_some(((h * 60 + m) * 60 + s) * 1000 + ms)
}

fn merge(mut streams: Vec<VecDeque<String>>) -> Vec<String> {
    let mut output = Vec::new();
    let mut stamps = vec![None; streams.len()];
    loop {
        let mut chosen: Option<usize> = None;
        for (i, stream) in streams.iter().enumerate() {
            let Some(line) = stream.front() else {
                continue;
            };
            let t = timestamp(line).or(stamps[i]);
            if let Some(j) = chosen {
                let other = timestamp(streams[j].front().unwrap()).or(stamps[j]);
                if let (Some(a), Some(b)) = (t, other) {
                    let delta = (a + MILLIS_PER_DAY - b) % MILLIS_PER_DAY;
                    if delta > MILLIS_PER_DAY / 2 {
                        chosen = Some(i);
                    }
                }
            } else {
                chosen = Some(i);
            }
        }
        let Some(i) = chosen else {
            break;
        };
        let line = streams[i].pop_front().unwrap();
        stamps[i] = timestamp(&line).or(stamps[i]);
        output.push(line);
        while streams[i]
            .front()
            .is_some_and(|line| timestamp(line).is_none())
        {
            output.push(streams[i].pop_front().unwrap());
        }
    }
    output
}
