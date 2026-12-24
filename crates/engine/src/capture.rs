//! Where the audio comes from: the microphone and whatever the computer is
//! playing (the other people in the call), each as 16 kHz mono.
use crate::{Input, RATE};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use elg_core::Channel;
use std::sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc::{self, Sender}, Arc};
use std::time::{Duration, Instant};

fn name(d: &cpal::Device) -> String { d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| "unknown".into()) }

fn connect() -> cpal::Host {
    #[cfg(target_os = "linux")]
    if let Ok(h) = cpal::host_from_id(cpal::HostId::PulseAudio) { return h }
    cpal::default_host()
}

pub fn list() {
    let host = connect();
    for d in host.input_devices().into_iter().flatten() { println!("input   {}", name(&d)) }
    for d in host.output_devices().into_iter().flatten() { println!("output  {}", name(&d)) }
}

/// Turn interleaved samples at the device's rate into 16 kHz mono by
/// averaging: each output sample is the mean of the input it spans.
struct Downmix { channels: usize, step: f64, pos: f64, sum: f32, n: u32 }
impl Downmix {
    fn new(channels: usize, rate: u32) -> Self { Downmix { channels: channels.max(1), step: RATE as f64 / rate as f64, pos: 0.0, sum: 0.0, n: 0 } }
    fn push(&mut self, data: impl Iterator<Item = f32>, out: &mut Vec<f32>) {
        let mut frame = 0.0; let mut c = 0;
        for s in data {
            frame += s; c += 1;
            if c < self.channels { continue }
            self.sum += frame / self.channels as f32; self.n += 1; frame = 0.0; c = 0;
            self.pos += self.step;
            if self.pos >= 1.0 { self.pos -= 1.0; out.push(self.sum / self.n as f32); self.sum = 0.0; self.n = 0; }
        }
    }
}

/// Whether a stream that reported this gives no more sound and has to be opened again.
fn is_lost(kind: cpal::ErrorKind) -> bool {
    use cpal::ErrorKind::*;
    // A click or a thread without its priority: the sound goes on.
    !matches!(kind, Xrun | RealtimeDenied | DeviceChanged)
}

/// Listen to a device.  `lost` is set when it stops giving sound: it was unplugged, or
/// (Windows) another one took its place as the one in use.
fn open(device: &cpal::Device, loopback: bool, chan: Channel, tx: Sender<Input>, lost: Arc<AtomicBool>) -> Result<cpal::Stream, String> {
    let config = if loopback { device.default_output_config() } else { device.default_input_config() }.map_err(|e| format!("{}: {e}", name(device)))?;
    let format = config.sample_format();
    let mut mix = Downmix::new(config.channels() as usize, config.sample_rate());
    let err = move |e: cpal::Error| { eprintln!("elg-engine: audio stream: {e}"); if is_lost(e.kind()) { lost.store(true, Relaxed) } };
    macro_rules! stream { ($t:ty, $conv:expr) => {
        device.build_input_stream(config.into(), move |data: &[$t], _: &_| {
            let mut out = Vec::with_capacity(data.len() / 3 + 1);
            mix.push(data.iter().map($conv), &mut out);
            if !out.is_empty() { let _ = tx.send(Input::heard(chan, &out)); }
        }, err, None)
    } }
    let stream = match format {
        cpal::SampleFormat::F32 => stream!(f32, |s: &f32| *s),
        cpal::SampleFormat::I16 => stream!(i16, |s: &i16| *s as f32 / 32768.0),
        cpal::SampleFormat::I32 => stream!(i32, |s: &i32| *s as f32 / 2147483648.0),
        other => return Err(format!("{}: unsupported sample format {other:?}", name(device))),
    }.map_err(|e| format!("{}: {e}", name(device)))?;
    stream.play().map_err(|e| format!("{}: {e}", name(device)))?;
    Ok(stream)
}

/// A device to listen to, and whether it is an output whose sound is recorded.
struct Found { device: cpal::Device, loopback: bool }
impl Found {
    /// What tells this device from the others while the meeting goes on.
    fn id(&self) -> String { self.device.id().map_or_else(|_| name(&self.device), |id| id.to_string()) }
}

fn by_name(devices: &[cpal::Device], want: &str) -> Option<cpal::Device> {
    devices.iter().find(|d| name(d).to_lowercase().contains(&want.to_lowercase())).cloned()
}
fn inputs(host: &cpal::Host) -> Vec<cpal::Device> { host.input_devices().map(|d| d.collect()).unwrap_or_default() }

/// The microphone to listen to right now: the one chosen in Settings, or while
/// that is not plugged in, the one the computer uses.
fn microphone(host: &cpal::Host, chosen: Option<&str>) -> Option<Found> {
    chosen.and_then(|n| by_name(&inputs(host), n)).or_else(|| host.default_input_device()).map(|device| Found { device, loopback: false })
}

/// Where what the computer plays can be heard right now.  PulseAudio and
/// PipeWire offer it as a "monitor" input; Windows and macOS (14.6 or later,
/// after the user has allowed it once) let the output device itself be recorded.
fn system_audio(host: &cpal::Host, chosen: Option<&str>) -> Option<Found> {
    let inputs = inputs(host);
    // Prefer the monitor of the output the user is listening on to any other monitor.
    let listening_on = || host.default_output_device().map(|d| format!("monitor of {}", name(&d).to_lowercase()))
        .and_then(|want| inputs.iter().find(|d| name(d).to_lowercase() == want).cloned());
    if let Some(device) = chosen.and_then(|n| by_name(&inputs, n)) { return Some(Found { device, loopback: false }) }
    if cfg!(any(target_os = "windows", target_os = "macos")) {
        let outputs = || host.output_devices().map(|d| d.collect::<Vec<_>>()).unwrap_or_default();
        if let Some(device) = chosen.and_then(|n| by_name(&outputs(), n)) { return Some(Found { device, loopback: true }) }
        if let Some(device) = by_name(&inputs, "monitor") { return Some(Found { device, loopback: false }) }
        return host.default_output_device().map(|device| Found { device, loopback: true });
    }
    listening_on().or_else(|| by_name(&inputs, "monitor")).map(|device| Found { device, loopback: false })
}

/// How often the devices are looked at.
const LOOKS: Duration = Duration::from_secs(1);
/// A device that will not open is tried again after this long, then twice as long, up to `RARELY`.
const RETRY: Duration = Duration::from_secs(1);
const RARELY: Duration = Duration::from_secs(16);

/// When to open a device: at once when another one is the one to listen to,
/// or when the open one was lost; one that would not open, less and less often.
#[derive(Default)]
struct When { tried: Option<(String, Instant, Duration)> }
impl When {
    fn due(&self, open: Option<&str>, lost: bool, wanted: &str, now: Instant) -> bool {
        if open == Some(wanted) && !lost { return false }
        self.tried.as_ref().is_none_or(|(id, at, wait)| id != wanted || now.duration_since(*at) >= *wait)
    }
    fn failed(&mut self, wanted: &str, now: Instant) {
        let wait = match &self.tried { Some((id, _, wait)) if id == wanted => (*wait * 2).min(RARELY), _ => RETRY };
        self.tried = Some((wanted.into(), now, wait));
    }
    fn opened(&mut self) { self.tried = None }
}

/// One side of the meeting: the microphone, or what the computer plays.
struct Ear {
    chan: Channel, chosen: Option<String>, tx: Sender<Input>, when: When,
    /// The device being listened to, and whether it has stopped giving sound.
    open: Option<(cpal::Stream, String)>, lost: Arc<AtomicBool>,
    /// That it cannot be listened to has been said.
    troubled: bool,
}

impl Ear {
    fn new(chan: Channel, chosen: Option<String>, tx: Sender<Input>) -> Ear {
        Ear { chan, chosen, tx, when: When::default(), open: None, lost: Arc::default(), troubled: false }
    }
    fn what(&self) -> &'static str { if self.chan == Channel::Mic { "microphone" } else { "system audio" } }

    /// Nothing is heard on this side.
    fn deaf(&self) -> bool { self.open.is_none() || self.lost.load(Relaxed) }

    /// Listen to the device that is the one to listen to now, when that is not the one open.
    fn look(&mut self, host: &cpal::Host) -> Result<(), String> {
        let find = if self.chan == Channel::Mic { microphone } else { system_audio };
        let Some(found) = find(host, self.chosen.as_deref()) else { return Err(format!("no {} found", self.what())) };
        let (id, now) = (found.id(), Instant::now());
        if !self.when.due(self.open.as_ref().map(|(_, id)| id.as_str()), self.lost.load(Relaxed), &id, now) { return Ok(()) }
        let lost = Arc::new(AtomicBool::new(false));
        match open(&found.device, found.loopback, self.chan, self.tx.clone(), lost.clone()) {
            Ok(stream) => {
                eprintln!("elg-engine: {}: {}", self.what(), name(&found.device));
                // The one before is let go only now that there is another.
                (self.open, self.lost) = (Some((stream, id)), lost);
                self.when.opened();
                Ok(())
            }
            Err(e) => { self.when.failed(&id, now); Err(e) }
        }
    }
}

/// Listening goes on until this is dropped.
pub struct Listening { stop: Option<Sender<()>>, keeper: Option<std::thread::JoinHandle<()>> }
impl Drop for Listening {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(keeper) = self.keeper.take() { let _ = keeper.join(); }
    }
}

/// Start listening, and keep at it: headphones that are put on, a headset that runs
/// flat and a cable that is pulled change where the sound is while the
/// meeting goes on, and it is followed there.  An error only when there is no microphone to begin with.
pub fn start(tx: Sender<Input>, mic: Option<String>, system: Option<String>) -> Result<Listening, String> {
    let (stop, stopped) = mpsc::channel::<()>();
    let (ready, began) = mpsc::channel();
    let keeper = std::thread::spawn(move || {
        let mut host = connect();
        let mut ears = vec![Ear::new(Channel::Mic, mic, tx.clone())];
        if let Err(e) = ears[0].look(&host) { let _ = ready.send(Err(e)); return }
        if system.as_deref() == Some("off") { eprintln!("elg-engine: system audio is switched off; only the microphone is transcribed"); drop(tx) }
        else {
            let mut ear = Ear::new(Channel::System, system, tx);
            if let Err(e) = ear.look(&host) { eprintln!("elg-engine: system audio unavailable ({e}); only the microphone is transcribed until it is") }
            ears.push(ear);
        }
        let _ = ready.send(Ok(()));
        while let Err(mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(LOOKS) {
            // A sound server that was restarted takes the connection to it down with the streams.
            if ears.iter().any(|ear| ear.lost.load(Relaxed)) { host = connect() }
            for ear in &mut ears {
                match ear.look(&host) {
                    // Said when it becomes so, not every second.
                    Err(e) => if !std::mem::replace(&mut ear.troubled, true) { eprintln!("elg-engine: {}: {e}; trying again", ear.what()) },
                    Ok(()) => ear.troubled &= ear.deaf(),
                }
            }
        }
    });
    let listening = Listening { stop: Some(stop), keeper: Some(keeper) };
    began.recv().map_err(|_| "the audio devices cannot be reached".to_string())??;
    Ok(listening)
}

/// Play what was heard where the computer plays its sound, to the end.
pub fn play(samples: &[f32]) -> Result<(), String> {
    let device = connect().default_output_device().ok_or("nothing to play it on")?;
    let trouble = |e: cpal::Error| format!("{}: {e}", name(&device));
    let config = device.default_output_config().map_err(trouble)?;
    let (rate, channels) = (config.sample_rate(), config.channels().max(1) as usize);
    let sound = crate::playback::at_rate(samples, rate);
    let lasts = Duration::from_secs_f64(sound.len() as f64 / rate as f64);
    let mut sound = sound.into_iter();
    macro_rules! stream { ($t:ty, $conv:expr) => {
        device.build_output_stream(config.into(), move |out: &mut [$t], _: &_| {
            for frame in out.chunks_mut(channels) { frame.fill($conv(sound.next().unwrap_or(0.0))) }
        }, |e| eprintln!("elg-engine: playing: {e}"), None)
    } }
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => stream!(f32, |s: f32| s),
        cpal::SampleFormat::I16 => stream!(i16, |s: f32| (s * 32767.0) as i16),
        cpal::SampleFormat::I32 => stream!(i32, |s: f32| (s * 2147483647.0) as i32),
        other => return Err(format!("{}: unsupported sample format {other:?}", name(&device))),
    }.map_err(trouble)?;
    stream.play().map_err(trouble)?;
    // The device is a little behind what it is given.
    std::thread::sleep(lasts + Duration::from_millis(400));
    Ok(())
}

/// Testing: feed recordings as if they were being heard now.
pub fn play_files(tx: Sender<Input>, mic: Option<String>, system: Option<String>, paced: bool) -> Result<(), String> {
    let read = |p: Option<String>| -> Result<Vec<f32>, String> {
        let Some(p) = p else { return Ok(vec![]) };
        let (samples, rate) = crate::speech::read_wav(&p)?;
        if rate != RATE { return Err(format!("{p}: must be 16 kHz mono")) }
        Ok(samples)
    };
    replay(tx, read(mic)?, read(system)?, paced);
    Ok(())
}

/// Feed recorded audio in blocks of a tenth of a second: as fast as it is
/// taken, or `paced`, each block when it would have been heard live.
///
/// Where the recordings end, the listening stops by itself.  Whoever plays
/// one need not guess when to ask: a `stop` timed from outside lands early
/// on a computer that was slow to start, and cuts the last words off.
fn replay(tx: Sender<Input>, m: Vec<f32>, s: Vec<f32>, paced: bool) {
    std::thread::spawn(move || {
        let block = RATE as usize / 10;
        let started = std::time::Instant::now();
        for i in (0..m.len().max(s.len())).step_by(block) {
            if paced { std::thread::sleep(std::time::Duration::from_secs_f64(i as f64 / RATE as f64).saturating_sub(started.elapsed())) }
            else { while crate::sound::plenty() { std::thread::sleep(Duration::from_millis(5)) } }
            for (chan, data) in [(Channel::System, &s), (Channel::Mic, &m)] {
                if i < data.len() { let _ = tx.send(Input::heard(chan, &data[i..(i + block).min(data.len())])); }
            }
        }
        let _ = tx.send(Input::Stop);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_device_in_use_is_followed_at_once_and_a_dead_one_opened_again() {
        let (when, now) = (When::default(), Instant::now());
        assert!(when.due(None, false, "laptop", now), "nothing is open yet");
        assert!(!when.due(Some("laptop"), false, "laptop", now));
        assert!(when.due(Some("laptop"), false, "headset", now), "headphones were put on");
        assert!(when.due(Some("laptop"), true, "laptop", now), "it stopped giving sound");
    }

    #[test]
    fn a_device_that_will_not_open_is_tried_less_and_less_often_but_another_one_at_once() {
        let (mut when, start) = (When::default(), Instant::now());
        let mut tries = vec![];
        for second in 0..60 {
            let now = start + Duration::from_secs(second);
            if when.due(None, false, "headset", now) { tries.push(second); when.failed("headset", now) }
        }
        assert_eq!(tries, [0, 1, 3, 7, 15, 31, 47]);
        assert!(when.due(None, false, "laptop", start + Duration::from_secs(48)));
        when.opened();
        assert!(when.due(None, false, "headset", start + Duration::from_secs(48)));
    }

    #[test]
    fn only_trouble_that_ends_the_sound_opens_a_device_again() {
        use cpal::ErrorKind::*;
        assert!([DeviceNotAvailable, StreamInvalidated, HostUnavailable].into_iter().all(is_lost));
        assert!(![Xrun, RealtimeDenied, DeviceChanged].into_iter().any(is_lost));
    }

    fn last_block_after(paced: bool) -> Duration {
        let (tx, rx) = std::sync::mpsc::channel();
        let started = Instant::now();
        replay(tx, vec![0.0; RATE as usize / 2], vec![], paced);
        let mut last = Duration::ZERO;
        while rx.recv_timeout(Duration::from_secs(5)).is_ok() { last = started.elapsed() }
        last
    }

    #[test]
    fn a_recording_is_played_to_its_end_and_then_stops_by_itself() {
        let (tx, rx) = std::sync::mpsc::channel();
        // Two channels of different lengths, neither a whole number of blocks.
        let (mic, system) = (RATE as usize / 4 + 7, RATE as usize / 2 + 3);
        replay(tx, vec![0.0; mic], vec![0.0; system], false);
        let all: Vec<Input> = rx.iter().collect();
        let heard = |on: Channel| all.iter().map(|i| match i { Input::Heard { chan, sound, .. } if *chan == on => sound.len(), _ => 0 }).sum::<usize>();
        assert_eq!((heard(Channel::Mic), heard(Channel::System)), (mic, system));
        // The stop comes once, after everything that was heard.
        assert!(matches!(all.last(), Some(Input::Stop)));
        assert_eq!(all.iter().filter(|i| matches!(i, Input::Stop)).count(), 1);
    }

    #[test]
    fn a_file_played_in_real_time_takes_as_long_as_it_lasts() {
        assert!(last_block_after(true) >= Duration::from_millis(400));
    }

    #[test]
    fn a_file_played_flat_out_takes_no_time() {
        assert!(last_block_after(false) < Duration::from_millis(100));
    }
}
