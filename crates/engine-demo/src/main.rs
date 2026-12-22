//! A pretend transcription engine for trying the app without a microphone.
//! It prints a scripted conversation as engine events, one line at a time.
//! Start it at a given line with `--from N` (used when a recording resumes).
//! While the transcript is looked at (`--live`, or "live on" on standard
//! input), the first words of each line are reported while it is being said.
use elg_core::{Channel::*, EngineEvent};
use std::{io::Write, thread::sleep, time::Duration};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let from: usize = args.iter().position(|a| a == "--from").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok()).unwrap_or(0);
    let fast = args.iter().any(|a| a == "--fast");
    let script = [
        (Mic, "", "Thanks for joining. Let's settle the pricing page today."),
        (System, "Speaker 1", "We want the new tiers live before the holidays."),
        (System, "Speaker 2", "The annual discount stays at two months free."),
        (Mic, "", "Does the enterprise tier keep the 12-month minimum?"),
        (System, "Speaker 1", "Good question, I am not sure."),
        (System, "Speaker 2", "I'll draft the migration email for existing customers by Friday."),
        (System, "Speaker 1", "Agreed, the new pricing tiers go live on 21 December."),
        (Mic, "", "I'll update the pricing page copy."),
    ];
    // "stop" on standard input (or the app going away): finish the line being said, then say so and end.
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let live = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(args.iter().any(|a| a == "--live")));
    let (asked, watched) = (stop.clone(), live.clone());
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            match line.trim() {
                "stop" => break,
                "live on" => watched.store(true, std::sync::atomic::Ordering::SeqCst),
                "live off" => watched.store(false, std::sync::atomic::Ordering::SeqCst),
                _ => {}
            }
        }
        asked.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    let stopped = || stop.load(std::sync::atomic::Ordering::SeqCst);
    let done = || { let mut o = std::io::stdout(); let _ = writeln!(o, "{}", serde_json::to_string(&EngineEvent::Done).unwrap()).and_then(|_| o.flush()); std::process::exit(0) };
    // The microphone is being tried: a voice that comes and goes.
    if args.iter().any(|a| a == elg_core::engine::LEVELS) {
        std::thread::spawn(|| for level in [0.2, 0.45, 0.7, 0.9, 0.55, 0.8, 0.95, 0.5, 0.3, 0.6, 0.85, 0.4, 0.7, 0.35, 0.25, 0.15].into_iter().cycle() {
            println!("{}", serde_json::to_string(&EngineEvent::Level { level }).unwrap());
            sleep(Duration::from_millis(100));
        });
    }
    let mut out = std::io::stdout();
    for (i, (chan, speaker, text)) in script.iter().enumerate().skip(from) {
        if stopped() { done() }
        let pause = Duration::from_millis(if fast { 150 } else { 2500 });
        let say = |ev: EngineEvent| { let mut o = std::io::stdout(); let _ = writeln!(o, "{}", serde_json::to_string(&ev).unwrap()).and_then(|_| o.flush()); };
        sleep(pause / 2);
        let at = 8.0 + i as f32 * 21.0;
        say(EngineEvent::Talking { chan: *chan, on: true, at, speaker: if i >= 4 { speaker.to_string() } else { String::new() } });
        if live.load(std::sync::atomic::Ordering::SeqCst) {
            let so_far = text.split_whitespace().take(4).collect::<Vec<_>>().join(" ");
            say(EngineEvent::Saying { chan: *chan, at, speaker: speaker.to_string(), text: so_far });
        }
        sleep(pause / 2);
        say(EngineEvent::Talking { chan: *chan, on: false, at: at + 3.0, speaker: String::new() });
        say(EngineEvent::Heard { chan: *chan });
        let ev = EngineEvent::Segment { at: 8.0 + i as f32 * 21.0, chan: *chan, speaker: speaker.to_string(), text: text.to_string(), lang: "en".into() };
        if writeln!(out, "{}", serde_json::to_string(&ev).unwrap()).and_then(|_| out.flush()).is_err() { return }
    }
    while !stopped() { sleep(Duration::from_millis(50)) }
    done()
}
