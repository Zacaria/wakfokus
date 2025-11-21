use std::fs::File;
use std::io::{BufReader, Cursor, Read};
use std::path::Path;
use tracing::warn;

use anyhow::{Context, Result};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};

use wakfocus_core::config::ConfigPaths;

pub struct AudioEngine {
    _stream: OutputStream,
    handle: OutputStreamHandle,
    default_sound: &'static [u8],
}

impl AudioEngine {
    pub fn new() -> Result<Self> {
        let (stream, handle) = OutputStream::try_default()?;
        Ok(Self {
            _stream: stream,
            handle,
            default_sound: include_bytes!("../../../assets/sounds/oplata.wav"),
        })
    }

    pub fn play_notification(&self, paths: &ConfigPaths) -> Result<()> {
        let sink = Sink::try_new(&self.handle)?;
        if let Some(source) = self.try_custom_sound(paths)? {
            sink.append(source);
            sink.detach();
            return Ok(());
        }

        let source = Decoder::new(Cursor::new(self.default_sound))
            .context("failed to decode bundled notification sound")?;
        sink.append(source);
        sink.detach();
        Ok(())
    }
}

impl AudioEngine {
    fn try_custom_sound(&self, paths: &ConfigPaths) -> Result<Option<Decoder<BufReader<File>>>> {
        if !paths.custom_sound.exists() {
            return Ok(None);
        }

        if !is_riff_wave(&paths.custom_sound) {
            warn!(
                path = %paths.custom_sound.display(),
                "custom notification sound skipped: unsupported format (expected WAV)"
            );
            return Ok(None);
        }

        let file = File::open(&paths.custom_sound)
            .with_context(|| format!("unable to read {}", paths.custom_sound.display()))?;
        let reader = BufReader::new(file);

        match Decoder::new(reader) {
            Ok(source) => Ok(Some(source)),
            Err(err) => {
                warn!(
                    path = %paths.custom_sound.display(),
                    %err,
                    "custom notification sound invalid, falling back to default"
                );
                Ok(None)
            }
        }
    }
}

fn is_riff_wave(path: &Path) -> bool {
    if let Ok(mut file) = File::open(path) {
        let mut header = [0u8; 12];
        if file.read_exact(&mut header).is_ok() {
            return &header[0..4] == b"RIFF" && &header[8..12] == b"WAVE";
        }
    }
    false
}
