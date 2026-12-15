//! Cleaning the microphone before it is transcribed: the far side coming
//! out of the loudspeakers is cancelled (so the others are not written down
//! twice, once as themselves and once as "Me"), and, if asked for, steady
//! background noise is turned down.  Both are done by a Rust port of the
//! audio processing in WebRTC, in 10 ms steps, with nothing kept.
//!
//! The speech model does best on the microphone as it is, so the cancelled
//! signal is used only while the computer is playing something (and for a
//! moment after); the rest of the time the microphone passes untouched.
use crate::RATE;
use sonora::{config::{EchoCanceller, HighPassFilter, NoiseSuppression}, AudioProcessing, Config, StreamConfig};

const FRAME: usize = RATE as usize / 100;

/// How long after the computer falls silent its echo may still be in the room.
const TAIL: u32 = 150;      // 10 ms steps

pub struct Cleaner { apm: AudioProcessing, played: Vec<f32>, heard: Vec<f32>, echo: bool, noise: bool, quiet: u32 }

impl Cleaner {
    /// `None` when there is nothing to do.
    pub fn new(echo: bool, noise: bool) -> Option<Self> {
        if !echo && !noise { return None }
        let config = Config {
            high_pass_filter: Some(HighPassFilter::default()),
            echo_canceller: echo.then(EchoCanceller::default),
            noise_suppression: noise.then(NoiseSuppression::default),
            ..Default::default()
        };
        let stream = StreamConfig::new(RATE, 1);
        Some(Cleaner { apm: AudioProcessing::builder().config(config).capture_config(stream).render_config(stream).build(), played: vec![], heard: vec![], echo, noise, quiet: u32::MAX })
    }

    /// What the computer is playing: the echo to look for in the microphone.
    pub fn played(&mut self, samples: &[f32]) {
        if !self.echo { return }
        self.played.extend_from_slice(samples);
        let whole = self.played.len() / FRAME * FRAME;
        let mut out = [0.0f32; FRAME];
        for frame in self.played[..whole].chunks(FRAME) {
            let loud = frame.iter().map(|x| x * x).sum::<f32>() / FRAME as f32 > 1e-5;
            self.quiet = if loud { 0 } else { self.quiet.saturating_add(1) };
            let _ = self.apm.process_render_f32(&[frame], &mut [&mut out]);
        }
        self.played.drain(..whole);
    }

    /// The microphone, cleaned.  Returns whole 10 ms steps; the rest waits for the next call.
    pub fn microphone(&mut self, samples: &[f32]) -> Vec<f32> {
        self.heard.extend_from_slice(samples);
        let whole = self.heard.len() / FRAME * FRAME;
        let mut cleaned = Vec::with_capacity(whole);
        let mut out = [0.0f32; FRAME];
        // Nothing has been played yet and no noise removal: nothing to do.
        if !self.noise && self.quiet == u32::MAX { return self.heard.drain(..whole).collect() }
        for frame in self.heard[..whole].chunks(FRAME) {
            let ok = self.apm.process_capture_f32(&[frame], &mut [&mut out]).is_ok();
            if ok && (self.noise || self.quiet < TAIL) { cleaned.extend_from_slice(&out) } else { cleaned.extend_from_slice(frame) }
        }
        self.heard.drain(..whole);
        cleaned
    }
}
