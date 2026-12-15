//! Finished notes.  After a meeting is saved, a small language model on this
//! computer writes its notes from what the user typed and what was said, and
//! they are put into the saved file.  The model runs in a helper program
//! (`notetaker-writer`) that ends when it is done; nothing leaves the machine.
//!
//! The model can get a detail wrong, so the file keeps what it was written
//! from: the user's own notes and the whole transcript stay underneath.
use std::{io::{Read, Write}, path::{Path, PathBuf}, process::{Child, Command, Stdio}};

const ASK: &str = "Write the notes for this meeting in Markdown. Start from my own notes: keep my headings and points and complete them with the details from the transcript, as short bullet points under a few topic headings. End with a section \"Decisions\" and a section \"Action items\", each action item starting with the name of the person who will do it. Say each thing once. Leave out small talk. Use only what was said in the transcript or written in my notes; if something was left open, say that it is open.";
const WRITTEN_BY: &str = "_Written on this computer from your notes and the transcript below._";
/// The headings the app itself puts in a saved meeting.
const OURS: [&str; 5] = ["## Notes", "## My notes", "## Summary", "## Decisions and action items", "## Transcript"];
/// Longer transcripts lose their middle before they are given to the model.
const MOST: usize = 90_000;

/// The folder with the notes model, when it has been downloaded.
pub fn model_dir(models: &Path) -> Option<PathBuf> {
    let dir = models.join("writer");
    let has = |ext: &str| std::fs::read_dir(&dir).is_ok_and(|d| d.flatten().any(|e| e.path().extension().is_some_and(|x| x == ext)));
    (has("gguf") && dir.join("tokenizer.json").exists()).then_some(dir)
}

/// The helper program, when it is installed next to the app and has its model.
pub fn command(models: &Path) -> Option<Command> {
    let exe = std::env::current_exe().ok()?;
    let writer = exe.parent()?.join(if cfg!(windows) { "notetaker-writer.exe" } else { "notetaker-writer" });
    if !writer.exists() { return None }
    let mut c = Command::new(writer);
    c.arg(model_dir(models)?);
    Some(c)
}

/// Whether notes are written by themselves for meetings in these languages.
/// The model shipped with the app writes English; when the transcriber is
/// set to languages without English, the meeting keeps its picked-out lines.
pub fn writes(languages: &[String]) -> bool {
    languages.is_empty() || languages.iter().any(|l| l == "en")
}

/// The lines of one of the app's own sections, without its heading.
fn section<'a>(saved: &'a str, heading: &str) -> Option<Vec<&'a str>> {
    let mut lines = saved.lines().skip_while(|l| *l != heading);
    lines.next()?;
    Some(lines.take_while(|l| !OURS.contains(l)).collect())
}

/// What the user typed: "My notes" once the model has written, "Notes" before.
fn own_notes(saved: &str) -> String {
    let lines = section(saved, "## My notes").or_else(|| section(saved, "## Notes")).unwrap_or_default();
    let text = lines.join("\n").trim().to_string();
    if text == "_No notes typed._" { String::new() } else { text }
}

/// What to ask the model about a saved meeting.  `None` when nothing was transcribed.
pub fn request(saved: &str) -> Option<String> {
    let said: Vec<String> = section(saved, "## Transcript")?.iter().filter(|l| l.starts_with("**")).map(|l| {
        // "**Anna** (01:32): text" -> "**Anna**: text"
        match (l.find("** ("), l.find("): ")) { (Some(a), Some(b)) if a < b => format!("{}**: {}", &l[..a], &l[b + 3..]), _ => l.to_string() }
    }).collect();
    if said.is_empty() { return None }
    let mut said = said.join("\n");
    if said.len() > MOST {
        let (mut a, mut b) = (MOST / 2, said.len() - MOST / 2);
        while !said.is_char_boundary(a) { a -= 1 }
        while !said.is_char_boundary(b) { b += 1 }
        said = format!("{}\n[...]\n{}", &said[..a], &said[b..]);
    }
    let mut head = saved.lines();
    let title = head.next().unwrap_or("").trim_start_matches("# ").to_string();
    let when = head.find(|l| !l.trim().is_empty()).unwrap_or("");
    let (date, length) = when.split_once(" · ").unwrap_or((when, ""));
    let people = crate::meeting::people_in(saved);
    let mut o = format!("{ASK}\n\nTitle: {title}\nDate: {date}\n");
    if !length.is_empty() { o.push_str(&format!("Duration: {length}\n")) }
    if !people.is_empty() { o.push_str(&format!("Participants: Me, {}\n", people.join(", "))) }
    let notes = own_notes(saved);
    if !notes.is_empty() { o.push_str(&format!("\nMy notes:\n{notes}\n")) }
    o.push_str(&format!("----------\n{said}"));
    Some(o)
}

/// The model's text as it goes into the file: its headings one level under
/// "Notes", plain "-" bullets, and action items as tasks Obsidian can tick.
fn tidy(written: &str, title: &str) -> String {
    let (mut out, mut tasks, mut first) = (String::new(), false, true);
    for line in written.trim().lines() {
        let line = line.trim_end();
        if line.trim_start().starts_with('#') {
            let name = line.trim_start().trim_start_matches('#').trim();
            let lower = name.to_lowercase();
            // A heading that only repeats the meeting's title is left out.
            if std::mem::take(&mut first) && (lower.contains(&title.to_lowercase()) || lower.contains("meeting notes")) { continue }
            tasks = lower.starts_with("action item");
            out.push_str(&format!("### {name}\n"));
            continue;
        }
        if !line.trim().is_empty() { first = false }
        let indent = &line[..line.len() - line.trim_start().len()];
        let body = line.trim_start();
        match body.strip_prefix("* ").or_else(|| body.strip_prefix("- ")) {
            Some(point) if tasks && indent.is_empty() && !point.starts_with("[ ]") => out.push_str(&format!("- [ ] {point}\n")),
            Some(point) => out.push_str(&format!("{indent}- {point}\n")),
            None => { out.push_str(line); out.push('\n') }
        }
    }
    out.trim().to_string()
}

/// The saved meeting with the written notes in it.  The user's own notes
/// move under "My notes"; the picked-out summary lines give way to the
/// written ones; the transcript stays as it is.
pub fn place(saved: &str, written: &str) -> String {
    let title = saved.lines().next().unwrap_or("").trim_start_matches("# ");
    let head: Vec<&str> = saved.lines().take_while(|l| !OURS.contains(l)).collect();
    let mut o = format!("{}\n\n## Notes\n\n{WRITTEN_BY}\n\n{}\n", head.join("\n").trim_end(), tidy(written, title));
    let notes = own_notes(saved);
    if !notes.is_empty() { o.push_str(&format!("\n## My notes\n\n{notes}\n")) }
    if let Some(said) = section(saved, "## Transcript") { o.push_str(&format!("\n## Transcript\n\n{}\n", said.join("\n").trim())) }
    o
}

/// The decisions and action items of a saved meeting, as bullets: from the
/// written notes when there are any, else the lines the app picked out.
pub fn outcomes(saved: &str) -> Vec<String> {
    let old: Vec<String> = section(saved, "## Decisions and action items").unwrap_or_default().iter().filter(|l| l.starts_with("- ")).map(|l| l.to_string()).collect();
    if !old.is_empty() { return old }
    let (mut out, mut inside) = (vec![], false);
    for l in section(saved, "## Notes").unwrap_or_default() {
        if let Some(name) = l.strip_prefix("### ") { let n = name.to_lowercase(); inside = n.starts_with("decision") || n.starts_with("action item"); continue }
        if inside && l.starts_with("- ") { out.push(l.to_string()) }
    }
    out
}

/// What a running job reports.
pub enum Progress { More(String), Done(bool) }

/// One run of the helper program.  Dropping it stops the writing.
pub struct Job { child: Child, pub path: PathBuf, pub text: String }

impl Job {
    /// Start writing the notes of the saved meeting at `path`.  `tell` is
    /// called from another thread with each new piece and once at the end.
    /// `None` when there is no model, no helper or no transcript.
    pub fn start(models: &Path, path: &Path, tell: impl Fn(Progress) + Send + 'static) -> Option<Job> {
        let request = request(&std::fs::read_to_string(path).ok()?)?;
        let mut child = command(models)?.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        let mut stdin = child.stdin.take()?;
        let mut out = child.stdout.take()?;
        std::thread::spawn(move || {
            let _ = stdin.write_all(request.as_bytes());
            drop(stdin);
            let (mut buf, mut held, mut any) = ([0u8; 256], Vec::new(), false);
            while let Ok(n) = out.read(&mut buf) {
                if n == 0 { break }
                held.extend_from_slice(&buf[..n]);
                // Pass on whole characters only.
                let whole = match std::str::from_utf8(&held) { Ok(_) => held.len(), Err(e) => e.valid_up_to() };
                if whole > 0 { any = true; tell(Progress::More(String::from_utf8_lossy(&held[..whole]).into_owned())); held.drain(..whole); }
            }
            tell(Progress::Done(any));
        });
        Some(Job { child, path: path.to_path_buf(), text: String::new() })
    }

    /// Put the finished notes into the file.  The file is read again first,
    /// so edits made while the model was writing are kept.
    pub fn finish(mut self) -> std::io::Result<()> {
        let ok = self.child.wait().is_ok_and(|s| s.success());
        if !ok || self.text.trim().is_empty() { return Err(std::io::Error::other("The notes could not be written")) }
        let saved = std::fs::read_to_string(&self.path)?;
        crate::write_atomic(&self.path, place(&saved, &self.text).as_bytes())
    }
}

impl Drop for Job {
    fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAVED: &str = "# Pricing sync\n\n2026-12-15 · 3 min\n\nPeople: [[Anna]], [[Tomas]]\n\n## Notes\n\n## Pricing\n- tiers before holidays\n\n## Summary\n\n- We want the tiers live. (**Anna**, 00:29)\n\n## Decisions and action items\n\n- Decision: Two months free. (**Anna**, 00:50)\n\n## Transcript\n\n**Me** (00:08): Thanks for joining.\n\n**Anna** (00:29): We want the tiers live.\n\n";
    const WRITTEN: &str = "## Pricing Sync - Meeting Notes\n\n### Pricing\n* Tiers go live on 21 December.\n\n### Decisions\n* Two months free.\n\n### Action Items\n* **Tomas:** Draft the email by Friday.\n";

    #[test]
    fn the_model_is_asked_about_the_users_notes_and_the_transcript() {
        let r = request(SAVED).unwrap();
        assert!(r.contains("Title: Pricing sync\nDate: 2026-12-15\nDuration: 3 min\nParticipants: Me, Anna, Tomas\n"));
        assert!(r.contains("My notes:\n## Pricing\n- tiers before holidays\n----------\n**Me**: Thanks for joining.\n**Anna**: We want the tiers live."));
        assert!(!r.contains("Two months free"), "the picked-out lines are not given twice");
        assert_eq!(request("# T\n\n2026-12-15\n\n## Notes\n\nonly typed\n"), None);
    }

    #[test]
    fn written_notes_go_in_and_nothing_the_user_typed_or_said_is_lost() {
        let placed = place(SAVED, WRITTEN);
        assert!(placed.starts_with("# Pricing sync\n\n2026-12-15 · 3 min\n\nPeople: [[Anna]], [[Tomas]]\n\n## Notes\n\n_Written"));
        assert!(placed.contains("### Pricing\n- Tiers go live on 21 December.\n\n### Decisions\n- Two months free.\n\n### Action Items\n- [ ] **Tomas:** Draft the email by Friday.\n"));
        assert!(!placed.contains("Meeting Notes"));
        assert!(placed.contains("\n## My notes\n\n## Pricing\n- tiers before holidays\n"));
        assert!(placed.ends_with("## Transcript\n\n**Me** (00:08): Thanks for joining.\n\n**Anna** (00:29): We want the tiers live.\n"));
        assert!(!placed.contains("## Summary") && !placed.contains("## Decisions and action items"));
        // Writing again starts from the same notes and transcript, and replaces only what was written.
        assert_eq!(request(&placed), request(SAVED));
        assert_eq!(place(&placed, WRITTEN), placed);
        assert_eq!(crate::meeting::people_in(&placed), vec!["Anna", "Tomas"]);
        assert_eq!(outcomes(SAVED), vec!["- Decision: Two months free. (**Anna**, 00:50)"]);
        assert_eq!(outcomes(&placed), vec!["- Two months free.", "- [ ] **Tomas:** Draft the email by Friday."]);
    }
}
