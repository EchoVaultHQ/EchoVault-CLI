//! Playback engine: rodio output plus a peak tap that drives the level meter.
use anyhow::Result;
use rodio::{DeviceSinkBuilder, Decoder, MixerDeviceSink, Player, Source};
use std::fs::File;
use std::io::BufReader;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Duration;

/// Wraps a source and publishes the peak of every ~1k samples.
struct Tap<S> {
    inner: S,
    peak: Arc<AtomicU32>,
    acc: f32,
    n: u32,
}

impl<S: Source> Iterator for Tap<S> {
    type Item = rodio::Sample;
    fn next(&mut self) -> Option<Self::Item> {
        let s = self.inner.next()?;
        self.acc = self.acc.max((s as f32).abs());
        self.n += 1;
        if self.n >= 1024 {
            self.peak.store(self.acc.to_bits(), Relaxed);
            (self.acc, self.n) = (0.0, 0);
        }
        Some(s)
    }
}

impl<S: Source> Source for Tap<S> {
    fn current_span_len(&self) -> Option<usize> { self.inner.current_span_len() }
    fn channels(&self) -> rodio::ChannelCount { self.inner.channels() }
    fn sample_rate(&self) -> rodio::SampleRate { self.inner.sample_rate() }
    fn total_duration(&self) -> Option<Duration> { self.inner.total_duration() }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> { self.inner.try_seek(pos) }
}

pub struct Audio {
    sink: MixerDeviceSink,
    player: Option<Player>,
    peak: Arc<AtomicU32>,
    pub volume: f32,
}

impl Audio {
    pub fn open() -> Result<Audio> {
        let mut sink = DeviceSinkBuilder::open_default_sink()?;
        sink.log_on_drop(false);
        Ok(Audio { sink, player: None, peak: Arc::new(AtomicU32::new(0)), volume: 0.7 })
    }

    /// Starts `path`; returns the stream's sample rate in Hz.
    pub fn play(&mut self, path: &str) -> Result<u32> {
        let src = Decoder::new(BufReader::new(File::open(path)?))?;
        let rate = src.sample_rate().get();
        let player = Player::connect_new(self.sink.mixer());
        player.set_volume(self.volume);
        player.append(Tap { inner: src, peak: self.peak.clone(), acc: 0.0, n: 0 });
        self.player = Some(player); // dropping the old player stops it
        Ok(rate)
    }

    pub fn loaded(&self) -> bool { self.player.is_some() }
    pub fn is_playing(&self) -> bool { self.player.as_ref().is_some_and(|p| !p.is_paused() && !p.empty()) }
    pub fn finished(&self) -> bool { self.player.as_ref().is_some_and(|p| p.empty()) }
    pub fn pos(&self) -> f64 { self.player.as_ref().map_or(0.0, |p| p.get_pos().as_secs_f64()) }

    pub fn toggle(&self) {
        if let Some(p) = &self.player {
            if p.is_paused() { p.play() } else { p.pause() }
        }
    }

    pub fn stop(&mut self) {
        self.player = None;
        self.peak.store(0, Relaxed);
    }

    pub fn seek(&self, secs: f64) {
        if let Some(p) = &self.player {
            let _ = p.try_seek(Duration::from_secs_f64(secs.max(0.0)));
        }
    }

    pub fn set_volume(&mut self, v: f32) {
        self.volume = v.clamp(0.0, 1.0);
        if let Some(p) = &self.player { p.set_volume(self.volume) }
    }

    /// Linear peak 0..1 of the most recent audio block, after volume.
    pub fn level(&self) -> f32 {
        if !self.is_playing() { return 0.0 }
        (f32::from_bits(self.peak.load(Relaxed)) * self.volume).clamp(0.0, 1.0)
    }
}
