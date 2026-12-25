//! A side that gives no sound at all: every sample of it is zero, or none
//! arrives.  A microphone muted at the headset or the computer does that, a
//! call in which nothing plays, and a device that has gone.  The app is told
//! once it has lasted a while, and at the first sound after; what to make of
//! it is the app's to say, since the engine cannot tell a fault from people
//! who are listening.

use crate::RATE;

/// How long a side gives no sound before the app is told, in seconds: more
/// than the gap between one sentence of a call and the next.
const TOLD_AFTER: f32 = 10.0;

/// For how long a side has given no sound, and whether the app knows.
#[derive(Default)]
pub struct Still { samples: usize, told: bool }

impl Still {
    /// So many more samples came from the side, with `sound` in them or
    /// none.  Whether the app is to be told: that it gives no sound (true),
    /// once, or that it gives sound again (false).
    pub fn heard(&mut self, samples: usize, sound: bool) -> Option<bool> {
        if sound {
            self.samples = 0;
            return std::mem::take(&mut self.told).then_some(false);
        }
        self.samples += samples;
        self.away(0.0)
    }

    /// Nothing has come from the side for `secs`, on top of what `heard`
    /// counted.  Whether the app is to be told that it gives no sound.
    pub fn away(&mut self, secs: f32) -> Option<bool> {
        (self.secs() + secs >= TOLD_AFTER && !std::mem::replace(&mut self.told, true)).then_some(true)
    }

    /// For how long it has given no sound, of what `heard` counted, in seconds.
    pub fn secs(&self) -> f32 { self.samples as f32 / RATE as f32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: usize = RATE as usize;

    #[test]
    fn a_pause_between_two_sentences_is_not_told() {
        let mut still = Still::default();
        assert_eq!(still.heard(9 * SECOND, false), None);
        assert_eq!(still.heard(SECOND, true), None, "nothing was said of the pause, so nothing of its end");
        assert_eq!(still.heard(9 * SECOND, false), None, "counted from the last sound");
    }

    #[test]
    fn ten_seconds_with_no_sound_are_told_once_and_so_is_the_first_sound_after() {
        let mut still = Still::default();
        assert_eq!(still.heard(9 * SECOND, false), None);
        assert_eq!(still.heard(SECOND, false), Some(true));
        assert_eq!(still.secs(), 10.0);
        assert_eq!(still.heard(3600 * SECOND, false), None, "once, however long it lasts");
        assert_eq!(still.heard(160, true), Some(false));
        assert_eq!(still.heard(160, true), None);
        assert_eq!(still.secs(), 0.0);
    }

    #[test]
    fn sound_that_does_not_arrive_is_no_sound() {
        let mut still = Still::default();
        assert_eq!(still.heard(4 * SECOND, false), None);
        assert_eq!(still.away(5.9), None);
        assert_eq!(still.away(6.0), Some(true), "four seconds of zeros and six of nothing at all");
        assert_eq!(still.secs(), 4.0, "what did not arrive is counted when the side is heard from again");
        assert_eq!(still.away(60.0), None);
        // It is heard from again: first the silence that stands in for what did not come, then sound.
        assert_eq!(still.heard(60 * SECOND, false), None, "told already");
        assert_eq!(still.heard(160, true), Some(false));
    }
}
