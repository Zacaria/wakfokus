use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek};

use anyhow::{Context, Result};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};

use wakfocus_core::config::ConfigPaths;

trait AudioReader: Read + Seek + Send + Sync {}
impl<T: Read + Seek + Send + Sync> AudioReader for T {}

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
        let reader: Box<dyn AudioReader> = if paths.custom_sound.exists() {
            let file = File::open(&paths.custom_sound)
                .with_context(|| format!("unable to read {}", paths.custom_sound.display()))?;
            Box::new(BufReader::new(file))
        } else {
            Box::new(Cursor::new(self.default_sound))
        };

        let source = Decoder::new(reader)?;

        let sink = Sink::try_new(&self.handle)?;
        sink.append(source);
        sink.detach();
        Ok(())
    }
}
