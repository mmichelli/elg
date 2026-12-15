//! Effortless start: notice that a call has begun.  A call app is one that
//! has the microphone open; the app then offers to take notes.  Nothing is
//! listened to for this: only the list of programs using the microphone is read.
//!
//! This file covers Linux (PulseAudio and PipeWire, through `pactl`).  The
//! Windows and Mac apps ask their own system the same question.

/// Programs that open the microphone without being a call.
const NOT_CALLS: [&str; 8] = ["notetaker", "pavucontrol", "gnome-control-center", "gnome-shell", "plasmashell", "pipewire", "wireplumber", "systemsettings"];

/// The program that has the microphone open, by the name it shows the user.
/// `None` when nothing has, or when this cannot be told here.
pub fn using_microphone() -> Option<String> {
    if !cfg!(target_os = "linux") { return None }
    let out = std::process::Command::new("pactl").args(["list", "source-outputs"]).env("LC_ALL", "C")
        .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
    callers(&String::from_utf8_lossy(&out.stdout)).into_iter().next()
}

/// The programs recording, from the output of `pactl list source-outputs`.
pub fn callers(listing: &str) -> Vec<String> {
    let mut found = vec![];
    for block in listing.split("Source Output #").skip(1) {
        let property = |key: &str| block.lines().find_map(|l| l.trim().strip_prefix(key)?.trim().strip_prefix("= ").map(|v| v.trim_matches('"').to_string()));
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
        let listing = "Source Output #7\n\tDriver: protocol-native.c\n\tProperties:\n\t\tmedia.name = \"RecordStream\"\n\t\tapplication.name = \"ZOOM VoiceEngine\"\n\t\tapplication.process.binary = \"zoom\"\n\nSource Output #9\n\tProperties:\n\t\tapplication.name = \"ALSA plug-in [notetaker-engine]\"\n\t\tapplication.process.binary = \"notetaker-engine\"\n\nSource Output #11\n\tProperties:\n\t\tmedia.name = \"Peak detect\"\n\t\tapplication.name = \"Volume Control\"\n\t\tapplication.process.binary = \"something\"\n";
        assert_eq!(super::callers(listing), vec!["ZOOM VoiceEngine"]);
        assert!(super::callers("").is_empty());
    }
}
