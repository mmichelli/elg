//! Sound on its way from the devices to the speech models.  On a computer that
//! cannot keep up it waits here, in memory and nowhere else, so it is kept
//! small, and there is an end to how much of it there can be: a meeting of
//! many hours must not take the computer down with it.
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// The most that waits, in bytes: more than two hours with both sides talking.
const MOST: usize = 512 << 20;
/// A recording played as fast as it is taken is not read further ahead than this.
const AHEAD: usize = 8 << 20;

/// How much is waiting, in bytes.  Once it was `full`, nothing more is taken in until half of it
/// has been listened to: one long gap in the transcript, not a word lost here and there for hours.
pub struct Waiting { now: AtomicUsize, most: usize, full: AtomicBool }
static WAITING: Waiting = Waiting::up_to(MOST);

impl Waiting {
    const fn up_to(most: usize) -> Waiting { Waiting { now: AtomicUsize::new(0), most, full: AtomicBool::new(false) } }

    /// Take in this many bytes, if there is room for them.
    fn take(&self, bytes: usize) -> bool {
        let room = if self.full.load(Relaxed) { self.most / 2 } else { self.most };
        let fits = self.now.fetch_add(bytes, Relaxed) + bytes <= room;
        if !fits { self.now.fetch_sub(bytes, Relaxed); }
        self.full.store(!fits, Relaxed);
        fits
    }
}

/// Whether enough waits for now: whoever plays a recording need not hurry.
pub fn plenty() -> bool { WAITING.now.load(Relaxed) > AHEAD }

/// A block of sound that waits.
pub struct Sound {
    /// As 16-bit numbers, which is what the models were taught on.  Empty for silence and for what was let go.
    kept: Vec<i16>,
    len: usize,
    lost: bool,
    waiting: &'static Waiting,
}

impl Sound {
    pub fn new(samples: &[f32]) -> Sound { Self::among(samples, &WAITING) }

    fn among(samples: &[f32], waiting: &'static Waiting) -> Sound {
        let len = samples.len();
        // A side that is muted, or plays nothing, takes no room.
        if samples.iter().all(|&s| s == 0.0) { return Sound { kept: vec![], len, lost: false, waiting } }
        if !waiting.take(len * size_of::<i16>()) { return Sound { kept: vec![], len, lost: true, waiting } }
        Sound { kept: samples.iter().map(|s| (s * 32768.0).round() as i16).collect(), len, lost: false, waiting }
    }

    pub fn len(&self) -> usize { self.len }
    /// There was no room for it.
    pub fn lost(&self) -> bool { self.lost }
    /// The sound to listen to: silence where there was no room for it, so that time goes on.
    pub fn samples(&self) -> Vec<f32> {
        if self.kept.is_empty() { vec![0.0; self.len] } else { self.kept.iter().map(|&s| f32::from(s) / 32768.0).collect() }
    }
}

impl Drop for Sound {
    fn drop(&mut self) { self.waiting.now.fetch_sub(self.kept.len() * size_of::<i16>(), Relaxed); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_comes_out_as_it_went_in() {
        static ROOM: Waiting = Waiting::up_to(1000);
        let heard = [0.5, -0.25, 0.001, 1.0, -1.0];
        let sound = Sound::among(&heard, &ROOM);
        assert!(!sound.lost() && sound.len() == 5);
        for (a, b) in heard.iter().zip(sound.samples()) { assert!((a - b).abs() < 1.0 / 16000.0, "{a} {b}") }
    }

    #[test]
    fn what_there_is_no_room_for_is_let_go_and_time_goes_on() {
        static ROOM: Waiting = Waiting::up_to(32);
        let first = Sound::among(&[0.5; 12], &ROOM);
        let second = Sound::among(&[0.5; 8], &ROOM);
        assert!(!first.lost() && second.lost());
        assert_eq!(second.samples(), vec![0.0; 8]);
        // Once the first has been listened to there is room again.
        drop((first, second));
        assert!(!Sound::among(&[0.5; 8], &ROOM).lost());
        assert_eq!(ROOM.now.load(Relaxed), 0);
    }

    #[test]
    fn one_long_stretch_is_let_go_and_not_every_other_moment() {
        static ROOM: Waiting = Waiting::up_to(80);
        let block = || Sound::among(&[0.5; 10], &ROOM);
        let mut waiting: std::collections::VecDeque<Sound> = (0..4).map(|_| block()).collect();
        assert!(block().lost());
        waiting.pop_front();
        assert!(block().lost(), "room for one block is not room to go on");
        waiting.pop_front();
        waiting.pop_front();
        assert!(!block().lost(), "half of it is free again");
    }

    #[test]
    fn silence_takes_no_room() {
        static ROOM: Waiting = Waiting::up_to(20);
        let hour = Sound::among(&vec![0.0; 100_000], &ROOM);
        assert!(!hour.lost());
        assert_eq!((hour.len(), ROOM.now.load(Relaxed)), (100_000, 0));
    }
}
