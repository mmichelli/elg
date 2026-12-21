//! Cleaning the microphone before it is transcribed: the far side coming
//! out of the loudspeakers is cancelled (so the others are not written down
//! twice, once as themselves and once as "Me"), and, if asked for, steady
//! background noise is turned down.  Both are done by a Rust port of the
//! audio processing in WebRTC, in 10 ms steps, with nothing kept.
//!
//! The speech model does best on the microphone as it is, so the cancelled
//! signal is used only when it is needed: while the computer is playing
//! something (and for a moment after), and only once an echo has actually
//! been heard, which is when the loudness of the microphone rises and falls
//! in step with what is being played.  With headphones that never happens,
//! and the microphone passes untouched.
use crate::RATE;
use sonora::{config::{EchoCanceller, HighPassFilter, NoiseSuppression}, AudioProcessing, Config, StreamConfig};

const FRAME: usize = RATE as usize / 100;

/// How long after the computer falls silent its echo may still be in the room.
const TAIL: u32 = 150;      // 10 ms steps

/// How much loudness history is compared (5 s), and how long a heard echo is believed (30 s).
const HISTORY: usize = 500;
const BELIEVED: u32 = 3000;

pub struct Cleaner {
    apm: AudioProcessing, played: Vec<f32>, heard: Vec<f32>, echo: bool, noise: bool, quiet: u32,
    /// Loudness of each recent 10 ms step, of what was played and of the microphone.
    out_level: std::collections::VecDeque<f32>, mic_level: std::collections::VecDeque<f32>,
    /// Steps since an echo was last heard.
    since_echo: u32, steps: u32, out_steps: u32,
    /// The delay found at the last comparison; two in a row that agree make an echo.
    delay: Option<i32>,
}

fn level(frame: &[f32]) -> f32 { (frame.iter().map(|x| x * x).sum::<f32>() / frame.len() as f32).sqrt() }

/// When the microphone's loudness follows the loudness of what was played,
/// how many steps behind it is (a little before, as the two arrive
/// separately, up to 0.6 s after).  `None` when it does not follow.
fn follows(mic: &[f32], out: &[f32]) -> Option<i32> {
    let n = mic.len().min(out.len());
    if n < HISTORY { return None }
    let (mic, out) = (&mic[mic.len() - n..], &out[out.len() - n..]);
    if out.iter().filter(|&&x| x > 0.003).count() < n / 4 { return None }
    let span = n - 70;
    let m = &mic[60..60 + span];
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
    let mm = mean(m);
    let mv: f32 = m.iter().map(|x| (x - mm) * (x - mm)).sum();
    if mv <= 0.0 { return None }
    let mut best = (0.75, None);
    for shift in 0..=70 {
        let o = &out[shift..shift + span];
        let om = mean(o);
        let ov: f32 = o.iter().map(|x| (x - om) * (x - om)).sum();
        let both: f32 = m.iter().zip(o).map(|(a, b)| (a - mm) * (b - om)).sum();
        if ov > 0.0 && both / (mv * ov).sqrt() > best.0 { best = (both / (mv * ov).sqrt(), Some(60 - shift as i32)) }
    }
    best.1
}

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
        Some(Cleaner { apm: AudioProcessing::builder().config(config).capture_config(stream).render_config(stream).build(), played: vec![], heard: vec![], echo, noise, quiet: u32::MAX,
            out_level: Default::default(), mic_level: Default::default(), since_echo: u32::MAX, steps: 0, out_steps: 0, delay: None })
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
            self.out_level.push_back(level(frame));
            self.out_steps += 1;
            if self.out_level.len() > HISTORY + 100 { self.out_level.pop_front(); }
            let _ = self.apm.process_render_f32(&[frame], &mut [&mut out]);
        }
        self.played.drain(..whole);
    }

    /// This much of a side was not heard: its loudness is counted on from
    /// there, or the two sides would never be lined up again.
    pub fn missed(&mut self, chan: elg_core::Channel, time: std::time::Duration) {
        let steps = (time.as_millis() / 10) as u32;
        let (level, count) = if chan == elg_core::Channel::Mic { (&mut self.mic_level, &mut self.steps) } else { (&mut self.out_level, &mut self.out_steps) };
        level.clear();
        *count += steps;
        self.delay = None;
    }

    /// The microphone, cleaned.  Returns whole 10 ms steps; the rest waits for the next call.
    pub fn microphone(&mut self, samples: &[f32]) -> Vec<f32> {
        self.heard.extend_from_slice(samples);
        let whole = self.heard.len() / FRAME * FRAME;
        let mut cleaned = Vec::with_capacity(whole);
        let mut out = [0.0f32; FRAME];
        // Nothing has been played yet and no noise removal: nothing to do.
        if !self.noise && self.quiet == u32::MAX { self.steps += (whole / FRAME) as u32; return self.heard.drain(..whole).collect() }
        for frame in self.heard[..whole].chunks(FRAME) {
            let ok = self.apm.process_capture_f32(&[frame], &mut [&mut out]).is_ok();
            self.mic_level.push_back(level(frame));
            if self.mic_level.len() > HISTORY + 100 { self.mic_level.pop_front(); }
            self.steps += 1;
            self.since_echo = self.since_echo.saturating_add(1);
            if self.steps.is_multiple_of(25) && self.quiet < TAIL {
                // Line the two histories up: whichever has run ahead loses its newest steps.
                let (ahead, behind) = (self.out_steps.saturating_sub(self.steps) as usize, self.steps.saturating_sub(self.out_steps) as usize);
                let (mic, out) = (self.mic_level.make_contiguous(), self.out_level.make_contiguous());
                let delay = follows(&mic[..mic.len().saturating_sub(behind)], &out[..out.len().saturating_sub(ahead)]);
                if let (Some(a), Some(b)) = (delay, self.delay) { if (a - b).abs() <= 2 { self.since_echo = 0 } }
                self.delay = delay;
            }
            let needed = self.quiet < TAIL && self.since_echo < BELIEVED;
            if ok && (self.noise || needed) { cleaned.extend_from_slice(&out) } else { cleaned.extend_from_slice(frame) }
        }
        self.heard.drain(..whole);
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_echo_is_loudness_that_follows_what_was_played() {
        // Made-up loudness curves: bursts of differing length and height, like speech.
        let curve = |seed: u32| -> Vec<f32> {
            let (mut v, mut x) = (vec![], seed);
            while v.len() < 700 {
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                let (len, high) = (3 + (x >> 8) % 25, if (x >> 16) % 3 == 0 { 0.0 } else { ((x >> 20) % 100) as f32 / 1000.0 });
                v.extend(std::iter::repeat_n(high, len as usize));
            }
            v.truncate(700); v
        };
        let played = curve(1);
        let echo: Vec<f32> = (0..700).map(|i| if i >= 12 { played[i - 12] * 0.4 + 0.001 } else { 0.001 }).collect();
        assert_eq!(follows(&echo[190..], &played[180..]), Some(12));
        for other in 2..40 { assert_eq!(follows(&curve(other)[190..], &played[180..]), None, "curve {other}") }
        assert_eq!(follows(&vec![0.001; 510], &played[180..]), None);
    }
}
