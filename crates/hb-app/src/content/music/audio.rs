use super::media_file::{active, MediaFile};
use std::path::Path;
use std::{
    fs::File,
    io::{BufWriter, Seek, SeekFrom, Write},
    sync::atomic::AtomicBool,
};

use ffmpeg_next as ff;
use maudio::data_source::sources::decoder::Decoder;
use maudio::data_source::sources::decoder::{DecoderBuilder, DecoderOps};
use maudio::engine::Engine;
use maudio::sound::Sound;

type FileDecoder = Decoder<f32, maudio::data_source::sources::decoder::Fs>;

pub(super) struct ReadyTrack {
    decoder: FileDecoder,
    pub(super) duration: f64,
    _source: MediaFile,
}
impl ReadyTrack {
    fn new(source: MediaFile, decoder: FileDecoder) -> Self {

        let duration = decoder
            .length_in_seconds()
            .ok()
            .map(f64::from)
            .unwrap_or(0.);
        Self {
            decoder,
            duration,
            _source: source,
        }
    }
}

pub(super) fn prepare(source: MediaFile, cancel: &AtomicBool) -> Result<ReadyTrack, String> {
    prepare_expected(source, cancel, None)
}

pub(super) fn prepare_expected(
    mut source: MediaFile,
    cancel: &AtomicBool,
    expected_duration: Option<f64>,
) -> Result<ReadyTrack, String> {
    active(cancel)?;
    if let Ok(decoder) = DecoderBuilder::new_f32().from_file(source.path()) {
        let track = ReadyTrack::new(source, decoder);
        let duration_mismatch = expected_duration.is_some_and(|expected| {
            expected.is_finite()
                && expected > 0.0
                && (track.duration <= 0.0
                    || track.duration + (expected * 0.03).max(3.0) < expected)
        });
        if !duration_mismatch {
            if crate::app::process_memory::enabled() {
                crate::app::process_memory::sample("audio_direct_ready");
            }
            return Ok(track);
        }

        let ReadyTrack { decoder, _source, .. } = track;
        drop(decoder);
        source = _source;
    }
    let track = convert_file(source.path(), cancel, false)?;
    if crate::app::process_memory::enabled() {
        crate::app::process_memory::sample("audio_track_ready");
    }
    Ok(track)
}

pub(super) fn opening_audio(input: &Path, cancel: &AtomicBool) -> Result<ReadyTrack, String> {
    convert_file(input, cancel, true)
}
fn convert_file(input: &Path, cancel: &AtomicBool, opening: bool) -> Result<ReadyTrack, String> {
    if crate::app::process_memory::enabled() {
        crate::app::process_memory::sample("before_ffmpeg");
    }
    crate::content::media_runtime::init()?;
    let (output, file) = MediaFile::create().map_err(|e| e.to_string())?;
    transcode(input, file, cancel, opening)?;
    if crate::app::process_memory::enabled() {
        crate::app::process_memory::sample("after_ffmpeg_transcode");
    }
    active(cancel)?;
    let decoder = DecoderBuilder::new_f32()
        .from_file(output.path())
        .map_err(|e| e.to_string())?;
    Ok(ReadyTrack::new(output, decoder))
}

const MAX_PCM: u64 = 768 * 1024 * 1024;

const OPENING_SECONDS: u64 = 90;
struct PcmFile {
    out: BufWriter<File>,
    bytes: u64,
}
impl PcmFile {
    fn new(file: File) -> Result<Self, String> {
        let mut out = BufWriter::with_capacity(64 * 1024, file);
        out.write_all(&[0; 44]).map_err(|e| e.to_string())?;
        Ok(Self { out, bytes: 0 })
    }
    fn append(&mut self, block: &[u8]) -> Result<(), String> {
        self.bytes += block.len() as u64;
        if self.bytes > MAX_PCM {
            return Err("El audio convertido supera el límite de disco".into());
        }
        self.out.write_all(block).map_err(|e| e.to_string())
    }
    fn finish(mut self, rate: u32, channels: u16) -> Result<(), String> {
        if self.bytes == 0 {
            return Err("El archivo no contiene muestras".into());
        }
        let header = wav_header(self.bytes as usize, rate, channels);
        self.out
            .seek(SeekFrom::Start(0))
            .and_then(|_| self.out.write_all(&header))
            .and_then(|_| self.out.flush())
            .map_err(|e| e.to_string())
    }
}

fn transcode(input: &Path, output: File, cancel: &AtomicBool, opening: bool) -> Result<(), String> {

    let mut opts = ff::Dictionary::new();
    opts.set("protocol_whitelist", "file");
    opts.set(
        "format_whitelist",
        "mov,mp4,m4a,3gp,3g2,mj2,matroska,webm,ogg,aac,mp3,flac,wav",
    );
    let mut source = ff::format::input_with_dictionary(input, opts).map_err(|e| e.to_string())?;
    let stream = source
        .streams()
        .best(ff::media::Type::Audio)
        .ok_or_else(|| "el archivo no contiene audio".to_string())?;
    let stream_index = stream.index();
    let context = ff::codec::context::Context::from_parameters(stream.parameters())
        .map_err(|e| e.to_string())?;
    let mut decoder = context.decoder().audio().map_err(|e| e.to_string())?;
    let mut wav = PcmFile::new(output)?;
    let mut frame = ff::frame::Audio::empty();
    let mut pcm = ff::frame::Audio::empty();
    let mut convert: Option<ff::software::resampling::Context> = None;
    let mut capacity = 0;
    'packets: loop {
        active(cancel)?;
        let mut packet = ff::Packet::empty();
        let eof = match packet.read(&mut source) {
            Ok(()) if packet.stream() != stream_index => continue,
            Ok(()) => false,
            Err(ff::Error::Eof) => true,
            Err(_) if opening && wav.bytes > 0 => true,
            Err(e) => return Err(e.to_string()),
        };
        let submitted = if eof {
            decoder.send_eof()
        } else {
            decoder.send_packet(&packet)
        };
        if let Err(e) = submitted {
            if opening && wav.bytes > 0 {
                break;
            }
            return Err(e.to_string());
        }
        loop {
            match decoder.receive_frame(&mut frame) {
                Ok(()) => {}
                Err(
                    ff::Error::Eof
                    | ff::Error::Other {
                        errno: ff::error::EAGAIN,
                    },
                ) => break,
                Err(_) if opening && wav.bytes > 0 => break 'packets,
                Err(e) => return Err(e.to_string()),
            }
            let n = frame.samples();
            if n == 0 {
                continue;
            }
            let channels = frame.channels();
            let rate = frame.rate();
            if n > 1_048_576 || !(1..=8).contains(&channels) || !(1..=384_000).contains(&rate) {
                return Err("Formato de audio no admitido".into());
            }
            if convert.is_none() {
                let layout = frame.channel_layout();
                let layout = if layout.is_empty() {
                    ff::ChannelLayout::default(i32::from(channels))
                } else {
                    layout
                };
                convert = Some(
                    ff::software::resampling::Context::get(
                        frame.format(),
                        layout,
                        rate,
                        ff::format::Sample::I16(ff::format::sample::Type::Packed),
                        ff::ChannelLayout::default(i32::from(channels)),
                        rate,
                    )
                    .map_err(|e| e.to_string())?,
                );
            }

            if n > capacity {
                pcm = ff::frame::Audio::empty();
                capacity = n;
            }
            pcm.set_samples(capacity);
            convert
                .as_mut()
                .unwrap()
                .run(&frame, &mut pcm)
                .map_err(|e| e.to_string())?;
            write_pcm(&mut wav, &pcm)?;
            if opening
                && wav.bytes >= u64::from(rate) * u64::from(channels) * 2 * OPENING_SECONDS
            {
                break 'packets;
            }
        }
        if eof {
            break;
        }
    }
    let mut convert = convert.ok_or("El archivo no contiene muestras")?;
    loop {
        pcm.set_samples(capacity);
        let more = convert.flush(&mut pcm).map_err(|e| e.to_string())?;
        write_pcm(&mut wav, &pcm)?;
        if more.is_none() {
            break;
        }
    }
    wav.finish(
        convert.output().rate,
        convert.output().channel_layout.channels() as u16,
    )
}

fn write_pcm(wav: &mut PcmFile, frame: &ff::frame::Audio) -> Result<(), String> {
    if frame.samples() == 0 {
        return Ok(());
    }
    let len = frame.samples() * usize::from(frame.channels()) * 2;
    let data = frame.data(0).get(..len).ok_or("Bloque PCM incompleto")?;
    #[cfg(target_endian = "little")]
    {
        wav.append(data)
    }
    #[cfg(target_endian = "big")]
    {
        for s in data.chunks_exact(2) {
            wav.append(&[s[1], s[0]])?;
        }
        Ok(())
    }
}

fn wav_header(data_len: usize, rate: u32, channels: u16) -> [u8; 44] {
    let mut header = [0_u8; 44];
    header[..4].copy_from_slice(b"RIFF");
    header[4..8].copy_from_slice(&((36 + data_len) as u32).to_le_bytes());
    header[8..12].copy_from_slice(b"WAVE");
    header[12..16].copy_from_slice(b"fmt ");
    header[16..20].copy_from_slice(&16_u32.to_le_bytes());
    header[20..22].copy_from_slice(&1_u16.to_le_bytes());
    header[22..24].copy_from_slice(&channels.to_le_bytes());
    header[24..28].copy_from_slice(&rate.to_le_bytes());
    header[28..32].copy_from_slice(&(rate * channels as u32 * 2).to_le_bytes());
    header[32..34].copy_from_slice(&(channels * 2).to_le_bytes());
    header[34..36].copy_from_slice(&16_u16.to_le_bytes());
    header[36..40].copy_from_slice(b"data");
    header[40..44].copy_from_slice(&(data_len as u32).to_le_bytes());
    header
}

pub struct NativeAudio {

    sound: Option<Sound>,
    track: Option<ReadyTrack>,
    engine: Engine,
    volume: f32,
    paused_at: f64,
    paused: bool,
}

impl NativeAudio {

    pub fn new() -> Result<Self, String> {
        if crate::app::process_memory::enabled() {
            crate::app::process_memory::sample("before_audio_engine");
        }
        let engine = Engine::new().map_err(|e| format!("No se pudo abrir el audio: {e}"))?;
        if crate::app::process_memory::enabled() {
            crate::app::process_memory::sample("audio_engine_ready");
        }
        Ok(Self {
            engine,
            track: None,
            sound: None,
            volume: 1.0,
            paused_at: 0.0,
            paused: false,
        })
    }

    pub fn clear(&mut self) {
        self.sound.take();
        self.track.take();
        self.paused = false;
        self.paused_at = 0.;
    }
    pub fn restart(&mut self) -> Result<(), String> {
        self.seek(0.)?;
        if let Some(sound) = &self.sound {
            sound.play_sound().map_err(|e| e.to_string())?;
        }
        self.paused = false;
        Ok(())
    }
    pub fn ended(&self) -> bool {
        !self.paused && self.sound.as_ref().is_some_and(Sound::ended)
    }
    pub(super) fn play(
        &mut self,
        track: ReadyTrack,
        start_at: f64,
        playing: bool,
    ) -> Result<(), String> {
        self.clear();
        let sound = self
            .engine
            .new_sound_from_source(&track.decoder)
            .map_err(|e| e.to_string())?;
        sound.set_volume(self.volume);
        let start_at = start_at.max(0.);
        if start_at > 0. {
            sound
                .seek_to_second(start_at as f32)
                .map_err(|e| e.to_string())?;
        }
        if playing {
            sound.play_sound().map_err(|e| e.to_string())?;
        }
        self.paused = !playing;
        self.paused_at = start_at;
        self.sound = Some(sound);
        self.track = Some(track);
        Ok(())
    }

    pub fn pause(&mut self) -> Result<(), String> {
        if let Some(sound) = &self.sound {
            if !self.paused {
                self.paused_at = Self::value(sound.cursor_seconds());
                sound
                    .stop_sound()
                    .map_err(|e| format!("No se pudo pausar: {e}"))?;
                self.paused = true;
            }
        }
        Ok(())
    }

    pub fn resume(&mut self) -> Result<(), String> {
        if let Some(sound) = &self.sound {
            if self.paused {
                sound
                    .seek_to_second(self.paused_at as f32)
                    .and_then(|_| sound.play_sound())
                    .map_err(|e| format!("No se pudo reanudar: {e}"))?;
                self.paused = false;
            }
        }
        Ok(())
    }

    pub fn seek(&mut self, seconds: f64) -> Result<(), String> {
        let target = seconds.max(0.0) as f32;
        if let Some(sound) = &self.sound {
            let restart = !self.paused && !sound.is_playing();
            sound
                .seek_to_second(target)
                .map_err(|e| format!("No se pudo buscar: {e}"))?;

            if restart {
                sound
                    .play_sound()
                    .map_err(|e| format!("No se pudo reanudar: {e}"))?;
            }
        }
        if self.paused {
            self.paused_at = seconds.max(0.0);
        }
        Ok(())
    }

    pub fn set_volume(&mut self, value: f64) {
        self.volume = value.clamp(0.0, 1.0) as f32;
        if let Some(sound) = &self.sound {
            sound.set_volume(self.volume);
        }
    }

    pub fn volume(&self) -> f64 {
        self.volume as f64
    }

    pub fn is_playing(&self) -> bool {
        !self.paused && self.sound.as_ref().is_some_and(|sound| sound.is_playing())
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn position(&self) -> f64 {
        if self.paused {
            return self.paused_at;
        }
        self.sound
            .as_ref()
            .and_then(|sound| sound.cursor_seconds().ok())
            .map(f64::from)
            .unwrap_or(self.paused_at)
    }

    pub fn duration(&self) -> f64 {
        self.track.as_ref().map_or(0., |track| track.duration)
    }

    fn value(result: maudio::MaResult<f32>) -> f64 {
        result.map(f64::from).unwrap_or(0.0)
    }
}

impl std::fmt::Debug for NativeAudio {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeAudio")
            .field("volume", &self.volume)
            .field("playing", &self.is_playing())
            .field("position", &self.position())
            .finish_non_exhaustive()
    }
}

