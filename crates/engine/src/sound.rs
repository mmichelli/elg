//! Sound on its way from the devices to the speech models.  On a computer that
//! cannot keep up it waits here: the first minutes of it in memory, the rest
//! on disk (see `disk`), so that nothing is missed and a meeting of many
//! hours does not take the computer down with it.
use crate::disk::{Disk, Part};
use std::sync::{atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}, Arc};

/// The most that waits in memory, in bytes, when the disk takes no more: two hours with both sides talking.
const MOST: usize = 512 << 20;
/// Once this much waits in memory, what comes next waits on disk: some eight minutes with both sides talking.
pub const SOON: usize = 32 << 20;
/// A recording played as fast as it is taken is not read further ahead than this.
const AHEAD: usize = 8 << 20;

/// How much is waiting, in bytes.  Once it was `full`, nothing more is taken in until half of it
/// has been listened to: one long gap in the transcript, not a word lost here and there for hours.
pub struct Waiting { now: AtomicUsize, most: usize, full: AtomicBool }
pub static WAITING: Waiting = Waiting::up_to(MOST);

impl Waiting {
    pub const fn up_to(most: usize) -> Waiting { Waiting { now: AtomicUsize::new(0), most, full: AtomicBool::new(false) } }

    /// Take in this many bytes, if there is room for them.
    fn take(&self, bytes: usize) -> bool {
        let room = if self.full.load(Relaxed) { self.most / 2 } else { self.most };
        let fits = self.now.fetch_add(bytes, Relaxed) + bytes <= room;
        if !fits { self.now.fetch_sub(bytes, Relaxed); }
        self.full.store(!fits, Relaxed);
        fits
    }
    pub fn now(&self) -> usize { self.now.load(Relaxed) }
}

/// Whether enough waits for now: whoever plays a recording need not hurry.
pub fn plenty() -> bool { WAITING.now() > AHEAD }

/// Where a block of sound is.  In 16-bit numbers, which is what the models were taught on.
enum Kept {
    /// A side that is muted, or plays nothing, takes no room.
    Silent,
    Memory(Vec<i16>),
    Disk(Arc<Part>, u64),
    /// There was no room for it.
    Lost,
}

/// A block of sound that waits.
pub struct Sound { kept: Kept, len: usize, waiting: &'static Waiting }

impl Sound {
    pub fn new(samples: &[f32]) -> Sound { Self::among(samples, &WAITING) }

    pub fn among(samples: &[f32], waiting: &'static Waiting) -> Sound {
        let len = samples.len();
        let kept = if samples.iter().all(|&s| s == 0.0) { Kept::Silent }
            else if !waiting.take(len * size_of::<i16>()) { Kept::Lost }
            else { Kept::Memory(samples.iter().map(|s| (s * 32768.0).round() as i16).collect()) };
        Sound { kept, len, waiting }
    }

    pub fn len(&self) -> usize { self.len }

    /// Every sample of it is zero: a side that is muted, or plays nothing.
    pub fn is_silent(&self) -> bool { matches!(self.kept, Kept::Silent) }

    /// The sound to listen to, or None where there was no room for it.
    pub fn heard(&self) -> Option<Vec<f32>> {
        let samples = |numbers: &mut dyn Iterator<Item = i16>| numbers.map(|s| f32::from(s) / 32768.0).collect();
        match &self.kept {
            Kept::Silent => Some(vec![0.0; self.len]),
            Kept::Memory(kept) => Some(samples(&mut kept.iter().copied())),
            Kept::Disk(part, at) => match part.read(*at, self.len * size_of::<i16>()) {
                Ok(bytes) => Some(samples(&mut bytes.as_chunks().0.iter().map(|b| i16::from_le_bytes(*b)))),
                Err(e) => { eprintln!("elg-engine: sound that waited on disk: {e}"); None }
            },
            Kept::Lost => None,
        }
    }
    /// The same, with silence for what is lost, so that time goes on.
    pub fn samples(&self) -> Vec<f32> { self.heard().unwrap_or_else(|| vec![0.0; self.len]) }

    /// Join the block that follows to this one, if both are kept the same way.
    pub fn join(&mut self, mut next: Sound) -> Result<(), Sound> {
        match (&mut self.kept, &mut next.kept) {
            (Kept::Silent, Kept::Silent) | (Kept::Lost, Kept::Lost) => {}
            // Counted once: `next` is empty when it goes.
            (Kept::Memory(kept), Kept::Memory(more)) => kept.append(more),
            _ => return Err(next),
        }
        self.len += next.len;
        Ok(())
    }

    /// Wait on disk from now on, if there is room there; otherwise it stays in memory.
    pub fn put_away(&mut self, disk: &mut Disk) {
        let Kept::Memory(kept) = &self.kept else { return };
        let bytes: Vec<u8> = kept.iter().flat_map(|s| s.to_le_bytes()).collect();
        let Some((part, at)) = disk.write(bytes) else { return };
        self.forget();
        self.kept = Kept::Disk(part, at);
    }

    /// What it took in memory is free again.
    fn forget(&self) { if let Kept::Memory(kept) = &self.kept { self.waiting.now.fetch_sub(size_of_val(&kept[..]), Relaxed); } }
}

impl Drop for Sound {
    fn drop(&mut self) { self.forget() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_block_of_nothing_but_zeros_is_silent() {
        static ROOM: Waiting = Waiting::up_to(1 << 20);
        static NONE: Waiting = Waiting::up_to(0);
        assert!(Sound::among(&[0.0; 160], &ROOM).is_silent());
        let mut one = [0.0; 160];
        one[159] = 0.001;
        assert!(!Sound::among(&one, &ROOM).is_silent());
        assert!(!Sound::among(&one, &NONE).is_silent(), "what there was no room for was sound");
    }

    #[test]
    fn sound_comes_out_as_it_went_in() {
        static ROOM: Waiting = Waiting::up_to(1000);
        let heard = [0.5, -0.25, 0.001, 1.0, -1.0];
        let sound = Sound::among(&heard, &ROOM);
        assert_eq!(sound.len(), 5);
        for (a, b) in heard.iter().zip(sound.heard().unwrap()) { assert!((a - b).abs() < 1.0 / 16000.0, "{a} {b}") }
    }

    #[test]
    fn what_there_is_no_room_for_is_let_go_and_time_goes_on() {
        static ROOM: Waiting = Waiting::up_to(32);
        let first = Sound::among(&[0.5; 12], &ROOM);
        let second = Sound::among(&[0.5; 8], &ROOM);
        assert!(first.heard().is_some() && second.heard().is_none());
        assert_eq!(second.samples(), vec![0.0; 8]);
        // Once the first has been listened to there is room again.
        drop((first, second));
        assert!(Sound::among(&[0.5; 8], &ROOM).heard().is_some());
        assert_eq!(ROOM.now.load(Relaxed), 0);
    }

    #[test]
    fn one_long_stretch_is_let_go_and_not_every_other_moment() {
        static ROOM: Waiting = Waiting::up_to(80);
        let block = || Sound::among(&[0.5; 10], &ROOM);
        let mut waiting: std::collections::VecDeque<Sound> = (0..4).map(|_| block()).collect();
        assert!(block().heard().is_none());
        waiting.pop_front();
        assert!(block().heard().is_none(), "room for one block is not room to go on");
        waiting.pop_front();
        waiting.pop_front();
        assert!(block().heard().is_some(), "half of it is free again");
    }

    #[test]
    fn silence_takes_no_room() {
        static ROOM: Waiting = Waiting::up_to(20);
        let hour = Sound::among(&vec![0.0; 100_000], &ROOM);
        assert!(hour.heard().is_some());
        assert_eq!((hour.len(), ROOM.now.load(Relaxed)), (100_000, 0));
    }
}
