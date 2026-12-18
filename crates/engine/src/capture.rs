//! Where the audio comes from: the microphone and whatever the computer is
//! playing (the other people in the call), each as 16 kHz mono.
use crate::{Input, RATE};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use elg_core::Channel;
use std::sync::mpsc::Sender;

fn name(d: &cpal::Device) -> String { d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| "unknown".into()) }

fn host() -> cpal::Host {
    #[cfg(target_os = "linux")]
    if let Ok(h) = cpal::host_from_id(cpal::HostId::PulseAudio) { return h }
    cpal::default_host()
}

pub fn list() {
    let host = host();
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

fn open(device: &cpal::Device, loopback: bool, chan: Channel, tx: Sender<Input>) -> Result<cpal::Stream, String> {
    let config = if loopback { device.default_output_config() } else { device.default_input_config() }.map_err(|e| format!("{}: {e}", name(device)))?;
    let format = config.sample_format();
    let mut mix = Downmix::new(config.channels() as usize, config.sample_rate());
    let err = |e| eprintln!("elg-engine: audio stream: {e}");
    macro_rules! stream { ($t:ty, $conv:expr) => {
        device.build_input_stream(config.into(), move |data: &[$t], _: &_| {
            let mut out = Vec::with_capacity(data.len() / 3 + 1);
            mix.push(data.iter().map($conv), &mut out);
            if !out.is_empty() { let _ = tx.send(Input::heard(chan, out)); }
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

/// Start listening.  The returned streams must be kept alive.
pub fn start(tx: Sender<Input>, mic: Option<String>, system: Option<String>) -> Result<Vec<cpal::Stream>, String> {
    let host = host();
    let inputs: Vec<cpal::Device> = host.input_devices().map(|d| d.collect()).unwrap_or_default();
    let by_name = |want: &str| inputs.iter().find(|d| name(d).to_lowercase().contains(&want.to_lowercase())).cloned();
    let mic_dev = match &mic { Some(n) => by_name(n), None => host.default_input_device() }.ok_or("no microphone found")?;
    eprintln!("elg-engine: microphone: {}", name(&mic_dev));
    let mut streams = vec![open(&mic_dev, false, Channel::Mic, tx.clone())?];

    // What the computer plays.  PulseAudio and PipeWire offer it as a
    // "monitor" input; Windows and macOS (14.6 or later, after the user has
    // allowed it once) let the output device itself be recorded.
    if system.as_deref() == Some("off") { eprintln!("elg-engine: system audio is switched off; only the microphone is transcribed"); return Ok(streams) }
    // Prefer the monitor of the output the user is listening on to any other monitor.
    let listening_on = host.default_output_device().map(|d| format!("monitor of {}", name(&d).to_lowercase()));
    let monitor = match &system {
        Some(n) => by_name(n),
        None => listening_on.and_then(|want| inputs.iter().find(|d| name(d).to_lowercase() == want).cloned()).or_else(|| by_name("monitor")),
    };
    let sys = match monitor {
        Some(d) => Some((d, false)),
        None if cfg!(any(target_os = "windows", target_os = "macos")) => {
            let outputs: Vec<cpal::Device> = host.output_devices().map(|d| d.collect()).unwrap_or_default();
            let named = system.as_ref().and_then(|want| outputs.iter().find(|d| name(d).to_lowercase().contains(&want.to_lowercase())).cloned());
            named.or_else(|| host.default_output_device()).map(|d| (d, true))
        }
        None => None,
    };
    match sys {
        Some((d, loopback)) => match open(&d, loopback, Channel::System, tx) {
            Ok(s) => { eprintln!("elg-engine: system audio: {}", name(&d)); streams.push(s) }
            Err(e) => eprintln!("elg-engine: system audio unavailable ({e}); only the microphone is transcribed"),
        },
        None => eprintln!("elg-engine: no system-audio source found; only the microphone is transcribed"),
    }
    Ok(streams)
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
            for (chan, data) in [(Channel::System, &s), (Channel::Mic, &m)] {
                if i < data.len() { let _ = tx.send(Input::heard(chan, data[i..(i + block).min(data.len())].to_vec())); }
            }
        }
        let _ = tx.send(Input::Stop);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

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
        let heard = |on: Channel| all.iter().map(|i| match i { Input::Heard { chan, samples, .. } if *chan == on => samples.len(), _ => 0 }).sum::<usize>();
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
