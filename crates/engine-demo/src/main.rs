//! A pretend transcription engine for trying the app without a microphone.
//! It prints a scripted conversation as engine events, one line at a time.
//! Start it at a given line with `--from N` (used when a recording resumes).
use notetaker_core::{Channel::*, EngineEvent};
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
    let mut out = std::io::stdout();
    for (i, (chan, speaker, text)) in script.iter().enumerate().skip(from) {
        let pause = Duration::from_millis(if fast { 150 } else { 2500 });
        let say = |ev: EngineEvent| { let mut o = std::io::stdout(); let _ = writeln!(o, "{}", serde_json::to_string(&ev).unwrap()).and_then(|_| o.flush()); };
        sleep(pause / 2);
        let at = 8.0 + i as f32 * 21.0;
        say(EngineEvent::Talking { chan: *chan, on: true, at, speaker: if i >= 4 { speaker.to_string() } else { String::new() } });
        sleep(pause / 2);
        say(EngineEvent::Talking { chan: *chan, on: false, at: at + 3.0, speaker: String::new() });
        let ev = EngineEvent::Segment { at: 8.0 + i as f32 * 21.0, chan: *chan, speaker: speaker.to_string(), text: text.to_string(), lang: "en".into() };
        if writeln!(out, "{}", serde_json::to_string(&ev).unwrap()).and_then(|_| out.flush()).is_err() { return }
    }
    loop { sleep(Duration::from_secs(60)) }
}
