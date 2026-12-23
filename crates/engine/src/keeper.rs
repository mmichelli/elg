//! Stands between the devices and the listening, so that the devices never wait
//! for a disk: while the engine is far behind, it puts what they hear away.
use crate::{disk::Disk, sound::Waiting, Input, RATE};
use elg_core::Channel;
use std::{sync::{mpsc::{self, Receiver, Sender}, OnceLock}, time::{Duration, Instant}};

/// Devices give sound in very small blocks.  What waits on disk is joined into blocks of a
/// tenth of a second: hours of it are a long list otherwise.
const BLOCK: usize = RATE as usize / 10;
/// Blocks further apart than this are not joined: a side was away in between.
const APART: Duration = Duration::from_millis(250);

/// When the listening was asked to stop: nothing said later is waited for.
pub static STOPPED: OnceLock<Instant> = OnceLock::new();

struct Keeper { disk: Disk, waiting: &'static Waiting, soon: usize, out: Sender<Input>, joined: [Option<(crate::sound::Sound, Instant)>; 2] }

impl Keeper {
    /// Hand on what was joined so far of these sides.
    fn let_go(&mut self, chan: Channel) -> bool {
        let Some((mut sound, at)) = self.joined[(chan == Channel::System) as usize].take() else { return true };
        sound.put_away(&mut self.disk);
        self.out.send(Input::Heard { chan, sound, at }).is_ok()
    }
    fn let_all_go(&mut self) -> bool { self.let_go(Channel::System) && self.let_go(Channel::Mic) }

    /// Hand this on, by way of the disk when much waits already.  False when nobody listens any more.
    fn hand_on(&mut self, input: Input) -> bool {
        let Input::Heard { chan, sound, at } = input else { return self.let_all_go() && self.out.send(input).is_ok() };
        if self.waiting.now() <= self.soon {
            let sent = self.let_all_go() && self.out.send(Input::Heard { chan, sound, at }).is_ok();
            self.disk.rest();
            return sent
        }
        for side in [Channel::System, Channel::Mic] {
            let old = self.joined[(side == Channel::System) as usize].as_ref().is_some_and(|(_, since)| at.saturating_duration_since(*since) > APART);
            if old && !self.let_go(side) { return false }
        }
        let place = (chan == Channel::System) as usize;
        let rest = match &mut self.joined[place] { Some((before, _)) => before.join(sound).err(), None => Some(sound) };
        if let Some(sound) = rest {
            if !self.let_go(chan) { return false }
            self.joined[place] = Some((sound, at));
        }
        let whole = self.joined[place].as_ref().is_some_and(|(sound, _)| sound.len() >= BLOCK);
        !whole || self.let_go(chan)
    }
}

/// Take in sound at once, whatever the engine is doing, and hand it on in order.
pub fn keep(heard: Receiver<Input>, disk: Disk, waiting: &'static Waiting, soon: usize) -> Receiver<Input> {
    let (out, listen) = mpsc::channel();
    let mut keeper = Keeper { disk, waiting, soon, out, joined: [None, None] };
    std::thread::spawn(move || {
        for input in heard {
            if matches!(input, Input::Stop) { let _ = STOPPED.set(Instant::now()); }
            if !keeper.hand_on(input) { return }
        }
        keeper.let_all_go();
    });
    listen
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::Sound;

    /// Both sides, in blocks of 10 ms as a device gives them: every sample says which it is.
    fn says(chan: Channel, n: usize) -> f32 { ((n % 9000) as f32 + 1.0) / 32768.0 * if chan == Channel::Mic { 1.0 } else { -1.0 } }

    fn play(disk: Disk, waiting: &'static Waiting, soon: usize, blocks: usize) -> Receiver<Input> {
        let (tx, rx) = mpsc::channel();
        let listen = keep(rx, disk, waiting, soon);
        let began = Instant::now();
        for i in 0..blocks {
            for chan in [Channel::System, Channel::Mic] {
                let samples: Vec<f32> = (i * 160..(i + 1) * 160).map(|n| says(chan, n)).collect();
                tx.send(Input::Heard { chan, sound: Sound::among(&samples, waiting), at: began + Duration::from_millis(10) * i as u32 }).unwrap();
            }
            // As the devices do, it gives the keeper a moment.
            if i % 50 == 0 { std::thread::sleep(Duration::from_millis(1)) }
        }
        tx.send(Input::Stop).unwrap();
        listen
    }

    #[test]
    fn an_engine_far_behind_hears_every_sample_in_order() {
        static ROOM: Waiting = Waiting::up_to(40 << 20);
        let dir = tempfile::tempdir().unwrap();
        let listen = play(Disk::with(dir.path().into(), 1 << 30, 1 << 20, 0), &ROOM, 100_000, 12_000);
        // Nothing has been listened to for two minutes of talk: it waits, and hardly any of it in memory.
        let asked = Instant::now();
        while ROOM.now() >= 200_000 && asked.elapsed() < Duration::from_secs(30) { std::thread::sleep(Duration::from_millis(10)) }
        assert!(ROOM.now() < 200_000, "{} bytes in memory", ROOM.now());
        let mut heard = [0, 0];
        let mut last = None;
        for input in listen {
            let Input::Heard { chan, sound, at } = input else { break };
            assert!(last.is_none_or(|l| at + APART >= l), "the two sides stay together");
            last = Some(at);
            let n = &mut heard[(chan == Channel::System) as usize];
            for s in sound.heard().expect("nothing is lost") { assert_eq!(s, says(chan, *n)); *n += 1 }
        }
        assert_eq!(heard, [12_000 * 160; 2]);
        assert_eq!(ROOM.now(), 0);
    }

    #[test]
    fn with_no_room_on_disk_it_waits_in_memory() {
        static ROOM: Waiting = Waiting::up_to(40 << 20);
        let dir = tempfile::tempdir().unwrap();
        let listen = play(Disk::with(dir.path().into(), 0, 1 << 20, 0), &ROOM, 100_000, 2_000);
        let mut heard = 0;
        for input in listen { let Input::Heard { sound, .. } = input else { break }; heard += sound.heard().expect("nothing is lost").len() }
        assert_eq!(heard, 2 * 2_000 * 160);
    }
}
