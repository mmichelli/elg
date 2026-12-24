//! Where sound waits when the computer is far behind and memory has better uses.
//!
//! It is not a recording: the files have no name on Mac and Linux, and on
//! Windows go when they are closed, so a crash leaves none behind.  What is
//! written is encrypted with a key that is only in memory, a new one for each
//! file, so nothing that is left on the disk can be read.  A file is gone as
//! soon as what is in it has been listened to.  There is an end to how much
//! waits here, and the disk is never filled up.
use chacha20::{cipher::{StreamCipher, StreamCipherSeek}, ChaCha20, KeyIvInit};
use std::{fs::File, io::{self, Read, Seek, SeekFrom, Write}, path::PathBuf, sync::{atomic::{AtomicU64, Ordering::Relaxed}, Arc, Mutex, PoisonError}, time::{Duration, Instant}};

/// The most that waits on disk, in bytes: over seventeen hours with both sides talking.
const MOST: u64 = 4 << 30;
/// This much of the disk is always left free.
const LEAVE_FREE: u64 = 2 << 30;
/// How large each file gets: some eight minutes with both sides talking.
const PART: u64 = 32 << 20;
/// A disk that took no more is tried again after this long.
const AGAIN: Duration = Duration::from_secs(30);

/// One of the files.  It is there for as long as sound in it waits.
pub struct Part { file: Mutex<File>, key: [u8; 32], size: u64, used: Arc<AtomicU64> }

impl Part {
    /// Encrypt what stands from `at` on, or make it readable again: with this cipher it is the same.
    fn cipher(&self, at: u64, bytes: &mut [u8]) {
        // The key is this file's own, so the number that must not be used twice with one key can always be the same.
        let mut cipher = ChaCha20::new(&self.key.into(), &[0; 12].into());
        cipher.seek(at);
        cipher.apply_keystream(bytes);
    }
    fn write(&self, at: u64, mut bytes: Vec<u8>) -> io::Result<()> {
        self.cipher(at, &mut bytes);
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        file.seek(SeekFrom::Start(at))?;
        file.write_all(&bytes)
    }
    pub fn read(&self, at: u64, len: usize) -> io::Result<Vec<u8>> {
        let mut bytes = vec![0; len];
        {
            let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
            file.seek(SeekFrom::Start(at))?;
            file.read_exact(&mut bytes)?;
        }
        self.cipher(at, &mut bytes);
        Ok(bytes)
    }
}

impl Drop for Part {
    fn drop(&mut self) { self.used.fetch_sub(self.size, Relaxed); }
}

pub struct Disk {
    dir: PathBuf, most: u64, part: u64, leave_free: u64,
    used: Arc<AtomicU64>,
    /// The file being written, and how far.
    now: Option<(Arc<Part>, u64)>,
    refused: Option<Instant>,
}

impl Disk {
    pub fn at(dir: PathBuf) -> Disk { Self::with(dir, MOST, PART, LEAVE_FREE) }
    pub fn with(dir: PathBuf, most: u64, part: u64, leave_free: u64) -> Disk {
        Disk { dir, most, part, leave_free, used: Arc::default(), now: None, refused: None }
    }

    /// Put these bytes on disk: the file they are in, and where.  None when there is no room for them.
    pub fn write(&mut self, bytes: Vec<u8>) -> Option<(Arc<Part>, u64)> {
        if self.refused.is_some_and(|t| t.elapsed() < AGAIN) { return None }
        let written = self.try_write(bytes);
        self.refused = None;
        written.map_err(|e| {
            eprintln!("elg-engine: sound cannot wait on disk: {e}");
            (self.now, self.refused) = (None, Some(Instant::now()));
        }).ok()
    }

    fn try_write(&mut self, bytes: Vec<u8>) -> io::Result<(Arc<Part>, u64)> {
        let len = bytes.len() as u64;
        let (part, at) = match self.now.take() {
            Some((part, at)) if at + len <= part.size => (part, at),
            _ => (self.another(len)?, 0),
        };
        part.write(at, bytes)?;
        self.now = Some((part.clone(), at + len));
        Ok((part, at))
    }

    fn another(&self, len: u64) -> io::Result<Arc<Part>> {
        let size = self.part.max(len);
        if self.used.load(Relaxed) + size > self.most { return Err(io::Error::other("as much as may wait there does")) }
        std::fs::create_dir_all(&self.dir)?;
        if fs4::available_space(&self.dir)? < self.leave_free + size { return Err(io::ErrorKind::StorageFull.into()) }
        let mut key = [0; 32];
        getrandom::fill(&mut key).map_err(io::Error::other)?;
        let file = tempfile::tempfile_in(&self.dir)?;
        self.used.fetch_add(size, Relaxed);
        Ok(Arc::new(Part { file: Mutex::new(file), key, size, used: self.used.clone() }))
    }

    /// The computer has caught up: the last file goes too, once all in it has been listened to.
    pub fn rest(&mut self) { if self.now.as_ref().is_some_and(|(part, _)| Arc::strong_count(part) == 1) { self.now = None } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_put_on_disk_comes_back_and_its_file_goes() {
        let dir = tempfile::tempdir().unwrap();
        let mut disk = Disk::with(dir.path().join("waiting"), 1000, 100, 0);
        let put: Vec<_> = (0..30u8).map(|n| disk.write(vec![n; 30]).unwrap()).collect();
        assert_eq!(disk.used.load(Relaxed), 1000);
        for (n, (part, at)) in put.iter().enumerate() { assert_eq!(part.read(*at, 30).unwrap(), vec![n as u8; 30]) }
        // Three to a file: nine of the ten files have nothing left in them.
        drop(put.into_iter().take(27).collect::<Vec<_>>());
        disk.rest();
        assert_eq!(disk.used.load(Relaxed), 0);
    }

    #[test]
    fn what_is_on_disk_cannot_be_read_without_the_key() {
        let dir = tempfile::tempdir().unwrap();
        let mut disk = Disk::with(dir.path().into(), 1000, 100, 0);
        let (part, _) = disk.write(b"what somebody said".to_vec()).unwrap();
        let mut raw = vec![];
        let mut file = part.file.lock().unwrap();
        file.seek(SeekFrom::Start(0)).unwrap();
        file.read_to_end(&mut raw).unwrap();
        assert_eq!(raw.len(), 18);
        assert_ne!(raw, b"what somebody said");
    }

    #[test]
    fn there_is_an_end_to_how_much_waits_and_the_disk_is_never_filled() {
        let dir = tempfile::tempdir().unwrap();
        let mut disk = Disk::with(dir.path().into(), 200, 100, 0);
        let first = disk.write(vec![1; 100]).unwrap();
        let _second = disk.write(vec![2; 100]).unwrap();
        assert!(disk.write(vec![3; 100]).is_none());
        // Once the first has been listened to there is room again, when it is next tried.
        drop(first);
        disk.refused = None;
        assert!(disk.write(vec![3; 100]).is_some());
        assert!(Disk::with(dir.path().into(), 200, 100, u64::MAX / 2).write(vec![1; 10]).is_none(), "the disk is nearly full");
    }

    /// Elg opened a second time clears what was left, while the first is still transcribing.
    #[test]
    fn clearing_what_was_left_does_not_touch_what_still_waits() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".tmpLeft"), "from before a power cut").unwrap();
        let mut disk = Disk::with(dir.path().into(), 1000, 100, 0);
        let (part, at) = disk.write(vec![7; 60]).unwrap();
        elg_core::engine::clear_waiting(dir.path());
        assert!(!dir.path().join(".tmpLeft").exists());
        assert_eq!(part.read(at, 60).unwrap(), vec![7; 60]);
        assert!(disk.write(vec![8; 40]).is_some());
        drop(part);
        disk.rest();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0, "listened to, so its file is gone");
    }

    /// On Windows the files have a name for as long as they are open.
    #[test]
    #[cfg(unix)]
    fn a_crash_leaves_no_file_behind() {
        let dir = tempfile::tempdir().unwrap();
        let mut disk = Disk::with(dir.path().into(), 1000, 100, 0);
        let _waits = disk.write(vec![1; 10]).unwrap();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
