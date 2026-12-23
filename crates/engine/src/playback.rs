//! Hear what Elg hears: a few seconds of the microphone and of the call, taken in as in a meeting and
//! played back.  They are held in memory, never in a file, and are gone when they have been played.
use crate::{capture, Input, RATE};
use elg_core::Channel;
use std::{sync::mpsc, time::{Duration, Instant}};

/// Listen for as long as this, say what came in on each side, and play it.
pub fn hear(lasts: Duration, mic: Option<String>, system: Option<String>) -> Result<(), String> {
    let mut takes = [Channel::Mic, Channel::System].map(|chan| Take { chan, samples: vec![] });
    let with_call = system.as_deref() != Some("off");
    let (tx, rx) = mpsc::channel();
    let listening = capture::start(tx, mic, system)?;
    println!("Listening for {} seconds. Say something{}.", lasts.as_secs(), if with_call { ", and have the call or a video playing" } else { "" });
    // The microphone opens first: what came in while the call was being opened is not of these seconds.
    rx.try_iter().for_each(drop);
    let until = Instant::now() + lasts;
    while let Ok(input) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
        if let Input::Heard { chan, sound, .. } = input { takes[(chan == Channel::System) as usize].samples.extend(sound.samples()) }
    }
    // Closed before anything is played, which would come in again.
    drop(listening);
    for take in &takes[..1 + with_call as usize] {
        println!("{}", take.says());
        if take.loudest().is_some_and(|db| db.is_finite()) { capture::play(&take.samples)? }
    }
    Ok(())
}

/// Speech at a desk peaks far above this.
const VERY_QUIET: f32 = -45.0;

/// What came in on one side.
pub struct Take { pub chan: Channel, pub samples: Vec<f32> }

impl Take {
    /// How loud its loudest moment was, in decibels below the loudest there is; none when nothing came in at all.
    fn loudest(&self) -> Option<f32> {
        self.samples.iter().map(|s| s.abs()).reduce(f32::max).map(|peak| 20.0 * peak.log10())
    }
    /// What came in, in words.
    pub fn says(&self) -> String {
        let side = if self.chan == Channel::Mic { "Your microphone" } else { "The call" };
        let lasted = self.samples.len() as f32 / RATE as f32;
        match self.loudest() {
            None => format!("{side}: nothing came in"),
            Some(db) if db.is_infinite() => format!("{side}: {lasted:.1} seconds, all of it silent"),
            Some(db) => format!("{side}: {lasted:.1} seconds, {db:.0} dB at its loudest{}", if db < VERY_QUIET { ", which is very quiet" } else { "" }),
        }
    }
}

/// The sound at the rate of the device it is played on.
pub fn at_rate(samples: &[f32], rate: u32) -> Vec<f32> {
    let step = RATE as f64 / rate as f64;
    (0..(samples.len() as u64 * rate as u64 / RATE as u64) as usize).map(|i| {
        let at = i as f64 * step;
        let (before, part) = (samples[at as usize], at.fract() as f32);
        before + (samples.get(at as usize + 1).unwrap_or(&before) - before) * part
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take(chan: Channel, samples: Vec<f32>) -> Take { Take { chan, samples } }

    #[test]
    fn it_says_what_came_in_on_each_side() {
        let half = vec![0.5; RATE as usize];
        assert_eq!(take(Channel::Mic, half.clone()).says(), "Your microphone: 1.0 seconds, -6 dB at its loudest");
        assert_eq!(take(Channel::System, half).says(), "The call: 1.0 seconds, -6 dB at its loudest");
    }

    #[test]
    fn no_sound_and_only_silence_are_told_apart() {
        assert_eq!(take(Channel::Mic, vec![]).says(), "Your microphone: nothing came in");
        assert_eq!(take(Channel::Mic, vec![0.0; RATE as usize]).says(), "Your microphone: 1.0 seconds, all of it silent");
        assert!(take(Channel::Mic, vec![0.0005; RATE as usize]).says().ends_with("-66 dB at its loudest, which is very quiet"));
    }

    #[test]
    fn it_lasts_as_long_on_any_device() {
        let second: Vec<f32> = (0..RATE).map(|i| i as f32 / RATE as f32).collect();
        for rate in [8_000, 16_000, 44_100, 48_000] {
            let played = at_rate(&second, rate);
            assert_eq!(played.len(), rate as usize);
            assert!((played[rate as usize / 2] - 0.5).abs() < 0.001, "the middle is still in the middle at {rate}");
        }
        assert!(at_rate(&[], 48_000).is_empty());
    }
}
