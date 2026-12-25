//! Effortless start: notice that a call has begun.  A call app is one that
//! has the microphone open; the app then offers to take notes.  Nothing is
//! listened to for this: only the list of programs using the microphone is read.
//!
//! This file covers Linux: PulseAudio and PipeWire are asked through `pactl`, and where
//! there is none, as on a stock Ubuntu desktop, PipeWire through its own `pw-dump`.  The
//! Windows and Mac apps ask their own system the same question.
use crate::{tools, words::t};
use serde_json::Value;
use std::process::{Command, Stdio};

/// Programs that open the microphone without being a call.
const NOT_CALLS: [&str; 8] = ["elg", "pavucontrol", "gnome-control-center", "gnome-shell", "plasmashell", "pipewire", "wireplumber", "systemsettings"];

/// The program that has the microphone open, by the name it shows the user.
/// `None` when nothing has, or when this cannot be told here.
pub fn using_microphone() -> Option<String> {
    if !cfg!(target_os = "linux") { return None }
    let asked = |program: &str, args: &[&str]| {
        let out = Command::new(program).args(args).env("LC_ALL", "C").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    };
    asked("pactl", &["list", "source-outputs"]).map(|said| callers(&said)).or_else(|| asked("pw-dump", &[]).map(|said| streams(&said)))?.into_iter().next()
}

/// Whether Elg can tell here that a call has started.
pub fn can_tell() -> bool { !cfg!(target_os = "linux") || tools::have("pactl") || tools::have("pw-dump") }

/// What Settings says where it cannot, in place of an offer that would never come.
pub fn cannot_tell() -> String {
    [Some(t("Elg can't see which apps use the microphone on this computer.")), tools::to_type(tools::PACTL)].into_iter().flatten().collect::<Vec<_>>().join(" ")
}

/// The programs recording, from the output of `pactl list source-outputs`.
pub fn callers(listing: &str) -> Vec<String> {
    calls(listing.split("Source Output #").skip(1).map(|block| {
        move |key: &str| block.lines().find_map(|l| l.trim().strip_prefix(key)?.trim().strip_prefix("= ").map(|v| v.trim_matches('"').to_string()))
    }))
}

/// The same from what `pw-dump` says, for a computer that has PipeWire and no `pactl`.
/// A program that came through PipeWire's own door is named by its client, not by its stream.
pub fn streams(dump: &str) -> Vec<String> {
    let all: Vec<Value> = serde_json::from_str(dump).unwrap_or_default();
    let said = |of: &Value, key: &str| match &of["info"]["props"][key] { Value::Null => None, Value::String(text) => Some(text.clone()), other => Some(other.to_string()) };
    let recording = all.iter().filter(|o| o["type"] == "PipeWire:Interface:Node" && o["info"]["props"]["media.class"] == "Stream/Input/Audio");
    calls(recording.map(|stream| {
        let client = all.iter().find(|o| o["type"] == "PipeWire:Interface:Client" && o["id"] == stream["info"]["props"]["client.id"]);
        move |key: &str| said(stream, key).or_else(|| said(client?, key))
    }))
}

/// Which of the streams that record are calls, by the name each shows the user.  Each is given as what reads one of its properties.
fn calls<P: Fn(&str) -> Option<String>>(recording: impl Iterator<Item = P>) -> Vec<String> {
    let mut found = vec![];
    for property in recording {
        let binary = property("application.process.binary").unwrap_or_default().to_lowercase();
        let name = property("application.name").or_else(|| property("node.name")).unwrap_or_default();
        // Level meters and what records the loudspeakers are not calls.
        let meter = property("media.name").is_some_and(|m| m.to_lowercase().contains("peak detect")) || property("stream.monitor").is_some_and(|v| v == "true");
        let lower = name.to_lowercase();
        if name.is_empty() || meter || NOT_CALLS.iter().any(|n| binary.contains(n) || lower.contains(n)) { continue }
        if !found.contains(&name) { found.push(name) }
    }
    found
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_call_app_recording_is_noticed_and_we_ourselves_are_not() {
        let listing = "Source Output #7\n\tDriver: protocol-native.c\n\tProperties:\n\t\tmedia.name = \"RecordStream\"\n\t\tapplication.name = \"ZOOM VoiceEngine\"\n\t\tapplication.process.binary = \"zoom\"\n\nSource Output #9\n\tProperties:\n\t\tapplication.name = \"ALSA plug-in [elg-engine]\"\n\t\tapplication.process.binary = \"elg-engine\"\n\nSource Output #11\n\tProperties:\n\t\tmedia.name = \"Peak detect\"\n\t\tapplication.name = \"Volume Control\"\n\t\tapplication.process.binary = \"something\"\n";
        assert_eq!(super::callers(listing), vec!["ZOOM VoiceEngine"]);
        assert!(super::callers("").is_empty());
    }

    /// What `pw-dump` gave on 25 December 2026 with two programs at a microphone, cut down to what
    /// is read: one that came through PulseAudio's door and one through PipeWire's own, whose
    /// program is told by its client alone.  The rest is the same in other values.
    const DUMP: &str = r#"[{"id":34,"type":"PipeWire:Interface:Node","info":{"props":{"media.class":"Audio/Source/Virtual","node.name":"fake-mic"}}},
        {"id":33,"type":"PipeWire:Interface:Client","info":{"props":{"application.name":"ZOOM VoiceEngine","application.process.binary":"pacat","application.process.id":1,"client.api":"pipewire-pulse","media.name":"ZOOM VoiceEngine"}}},
        {"id":35,"type":"PipeWire:Interface:Node","info":{"props":{"application.name":"ZOOM VoiceEngine","application.process.binary":"pacat","application.process.id":1,"client.api":"pipewire-pulse","client.id":33,"media.class":"Stream/Input/Audio","media.name":"ZOOM VoiceEngine","node.name":"ZOOM VoiceEngine","stream.is-live":true}}},
        {"id":36,"type":"PipeWire:Interface:Client","info":{"props":{"application.name":"pw-cat","application.process.binary":"pw-cat","application.process.id":1}}},
        {"id":37,"type":"PipeWire:Interface:Node","info":{"props":{"application.name":"pw-record","client.id":36,"media.class":"Stream/Input/Audio","media.name":"/dev/null","node.name":"pw-record","stream.is-live":true}}},
        {"id":40,"type":"PipeWire:Interface:Client","info":{"props":{"application.name":"elg-engine","application.process.binary":"elg-engine"}}},
        {"id":41,"type":"PipeWire:Interface:Node","info":{"props":{"client.id":40,"media.class":"Stream/Input/Audio","node.name":"alsa_capture.elg-engine"}}},
        {"id":42,"type":"PipeWire:Interface:Client","info":{"props":{"application.name":"Mutter","application.process.binary":"gnome-shell"}}},
        {"id":43,"type":"PipeWire:Interface:Node","info":{"props":{"client.id":42,"media.class":"Stream/Input/Audio","node.name":"Sound level"}}},
        {"id":44,"type":"PipeWire:Interface:Node","info":{"props":{"application.name":"Volume Control","application.process.binary":"something","media.class":"Stream/Input/Audio","media.name":"Peak detect","stream.monitor":true}}},
        {"id":45,"type":"PipeWire:Interface:Node","info":{"props":{"application.name":"Music","media.class":"Stream/Output/Audio","node.name":"Music"}}}]"#;

    #[test]
    fn without_pactl_the_same_is_read_from_what_pipewire_says() {
        assert_eq!(super::streams(DUMP), vec!["ZOOM VoiceEngine", "pw-record"]);
        assert!(super::streams("").is_empty() && super::streams("[]").is_empty() && super::streams("can't connect").is_empty());
    }
}
