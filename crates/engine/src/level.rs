//! How loud the microphone is, for the meter on the welcome page.
use crate::{emit, Input, RATE};
use elg_core::{Channel, EngineEvent};
use std::sync::mpsc::{self, Sender};

/// Told ten times a second.
const MOMENT: usize = RATE as usize / 10;
/// What counts as silence and as loud, in decibels below the loudest there is:
/// a quiet room is around -60, speech at a desk -35 to -20.
const QUIET: f32 = -55.0;
const LOUD: f32 = -10.0;

#[derive(Default)]
pub struct Meter { sum: f32, n: usize }
impl Meter {
    /// Take in sound, and tell the level, from 0 to 1, of each moment that is whole.
    pub fn hear(&mut self, samples: &[f32], mut tell: impl FnMut(f32)) {
        for s in samples {
            self.sum += s * s; self.n += 1;
            if self.n == MOMENT {
                let db = 10.0 * (self.sum / MOMENT as f32).max(1e-12).log10();
                tell(((db - QUIET) / (LOUD - QUIET)).clamp(0.0, 1.0));
                *self = Meter::default();
            }
        }
    }
}

/// Listen in on what goes to the engine: the sound passes through untouched, and the
/// level is told at once, also while the models are still being loaded.
pub fn tap(engine: Sender<Input>) -> Sender<Input> {
    let (tx, rx) = mpsc::channel::<Input>();
    std::thread::spawn(move || {
        let mut meter = Meter::default();
        for input in rx {
            if let Input::Heard { chan: Channel::Mic, sound, .. } = &input { meter.hear(&sound.samples(), |level| emit(&EngineEvent::Level { level })) }
            if engine.send(input).is_err() { break }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn levels(loudness: f32, len: usize) -> Vec<f32> {
        let sound: Vec<f32> = (0..len).map(|i| if i % 2 == 0 { loudness } else { -loudness }).collect();
        let (mut meter, mut told) = (Meter::default(), vec![]);
        // In blocks as a sound card gives them, not whole moments.
        for block in sound.chunks(441) { meter.hear(block, |l| told.push(l)) }
        told
    }

    #[test]
    fn a_quiet_room_is_nothing_and_speech_fills_the_meter() {
        assert_eq!(levels(0.0, RATE as usize), [0.0; 10]);
        assert_eq!(levels(0.001, MOMENT), [0.0]);
        let speech = levels(0.05, MOMENT)[0];
        assert!((0.5..0.8).contains(&speech), "{speech}");
        assert_eq!(levels(1.0, MOMENT), [1.0]);
        assert!(levels(0.5, MOMENT - 1).is_empty());
    }
}
